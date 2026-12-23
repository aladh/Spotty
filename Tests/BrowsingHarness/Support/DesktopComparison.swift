import AppKit
import Foundation
import SwiftUI
@testable import SpottyCore
@testable import SpottySessionRuntime

/// The two launches share their signed executable, synthetic ports, payloads, timing
/// and measurements. Only the selected scene loads the renderer. The separate
/// bundle has no entitlement to contact Spotify, including over loopback.
@MainActor
final class DesktopComparison {
    private let world: BrowsingWorld
    private let artwork: URL
    let feedback: TransientFeedbackPresenter
    let player: PlaybackStore
    private static var instance: DesktopComparison?

    private init(artwork: URL) throws {
        guard let resources = Bundle.main.resourceURL else { throw BrowsingFailure.invalidScenario }
        let scenario = try BrowsingScenario.decode(Data(contentsOf: resources.appendingPathComponent("scenario.json")))
        guard scenario.mode == .playback, scenario.acceptanceScenarioID == nil else {
            throw BrowsingFailure.invalidScenario
        }
        self.artwork = artwork
        world = try BrowsingWorld(scenario: scenario, artworkDirectory: artwork)
        feedback = TransientFeedbackPresenter(clock: world)
        player = PlaybackStore(environment: world.environment, feedback: feedback)
    }

    private static func stage(_ message: String) {
        FileHandle.standardError.write(Data("Scene comparison: \(message)\n".utf8))
    }

    static func run() throws {
        stage("checking isolation")
        try BrowsingRun.verifyNetworkSandbox()
        guard CommandLine.arguments.count == 2 else { throw BrowsingFailure.invalidScenario }
        let renderer = CommandLine.arguments[1]
        stage("generating fixtures")
        let artwork = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        // Covers partial fixture creation, loader failure and a returning event loop.
        defer { try? FileManager.default.removeItem(at: artwork) }
        let comparison = try DesktopComparison(artwork: artwork)
        instance = comparison
        NSApplication.shared.appearance = NSAppearance(named: .darkAqua)
        stage("starting scene")
        switch renderer {
        case "swiftui":
            comparison.start(renderer)
            Reference.main()
        case "rune":
            guard let desktop = DesktopApplication() else { throw BrowsingFailure.checkpoint("desktop.loader") }
            let host = DesktopHost(
                player: comparison.player, output: desktop.output, start: { comparison.start(renderer) })
            guard desktop.launch(host) else { throw BrowsingFailure.checkpoint("desktop.launch") }
        default: throw BrowsingFailure.invalidScenario
        }
    }

    private struct Reference: App {
        @NSApplicationDelegateAdaptor(SpottyAppDelegate.self) private var delegate
        let comparison: DesktopComparison

        init() {
            guard let instance = DesktopComparison.instance else { fatalError("Comparison is missing") }
            comparison = instance
        }

        var body: some Scene {
            SpottyScene(player: comparison.player, feedback: comparison.feedback, appDelegate: delegate)
        }
    }

    private func start(_ renderer: String) {
        Task {
            do {
                Self.stage("waiting for a visible window and Home content")
                let window = try await ready()
                let input = Task.detached(priority: .userInitiated) { [playback = world.playback] in
                    let clock = ContinuousClock()
                    var next = clock.now
                    while !Task.isCancelled {
                        next = next.advanced(by: .milliseconds(200))
                        try await clock.sleep(until: next, tolerance: .zero)
                        playback.advance(milliseconds: 200)
                    }
                }
                defer { input.cancel() }
                try await measure(renderer, window: window, playing: false)
                guard player.canTogglePlayback else { throw BrowsingFailure.checkpoint("comparison.toggle") }
                player.togglePlayback()
                try await measure(renderer, window: window, playing: true)
                // This is a finite synthetic process. Finish the service drain
                // directly. AppKit's terminateLater would run a nested event
                // loop inside the very MainActor task needed for shutdown.
                Self.stage("draining synthetic playback")
                input.cancel()
                await player.shutdownForTermination()
                try FileManager.default.removeItem(at: artwork)
                Self.stage("complete")
                exit(EXIT_SUCCESS)
            } catch {
                try? FileManager.default.removeItem(at: artwork)
                FileHandle.standardError.write(Data("Synthetic comparison failed: \(error)\n".utf8))
                exit(3)
            }
        }
    }

    private func ready() async throws -> NSWindow {
        for _ in 0..<300 {
            if let window = NSApplication.shared.windows.first(where: { $0.isVisible && $0.canBecomeMain }),
                player.isConnected, player.hasCurrentTrack, !player.catalog.homeLibrary.homeSections.isEmpty
            {
                window.setContentSize(NSSize(width: 1220, height: 780))
                window.center()
                window.makeKeyAndOrderFront(nil)
                return window
            }
            try await ContinuousClock().sleep(for: .milliseconds(50))
        }
        throw BrowsingFailure.checkpoint("comparison.ready")
    }

    private func measure(_ renderer: String, window: NSWindow, playing: Bool) async throws {
        Self.stage(playing ? "measuring playing" : "measuring paused")
        // Allow the change to settle, then report the deltas of monotonic CPU
        // counters and memory samples for ten seconds of the same scene.
        try await ContinuousClock().sleep(for: .seconds(3))
        let started = Date()
        let clock = ContinuousClock()
        var next = clock.now
        var samples = [BrowsingSample]()
        for index in 0...20 {
            try await clock.sleep(until: next)
            guard player.isPlaying == playing, world.playback.snapshot().playing == playing,
                window.isVisible, window.occlusionState.contains(.visible)
            else { throw BrowsingFailure.checkpoint("comparison.visibility-or-playback") }
            samples.append(
                try BrowsingSample(
                    checkpoint: "\(index)", started: started, loadSeconds: 0, scroll: nil,
                    playbackSampleCount: world.playback.snapshot().positionSampleCount))
            next = next.advanced(by: .milliseconds(500))
        }
        let size = window.contentView?.bounds.size ?? .zero
        let payload = try JSONEncoder().encode(samples)
        let message =
            "SPOTTY_SAMPLE \(renderer) \(playing ? "playing" : "paused") "
            + "\(size.width)x\(size.height)@\(window.backingScaleFactor) \(String(decoding: payload, as: UTF8.self))\n"
        FileHandle.standardOutput.write(Data(message.utf8))
    }
}
