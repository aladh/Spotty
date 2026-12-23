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
    // Leave room for the menu bar, Dock and whichever window frame is taller
    // on the Mac runner. Measure the view, not the outer frame.
    private static let target = NSSize(width: 1220, height: 672)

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
        // A bare positional argument is a document-open request to AppKit.
        guard CommandLine.arguments.count == 3, CommandLine.arguments[1] == "-SpottyComparisonScene" else {
            throw BrowsingFailure.invalidScenario
        }
        let renderer = CommandLine.arguments[2]
        stage("generating fixtures")
        let artwork = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        // Covers partial fixture creation, loader failure and a returning event loop.
        defer { try? FileManager.default.removeItem(at: artwork) }
        let comparison = try DesktopComparison(artwork: artwork)
        instance = comparison
        stage("starting scene")
        switch renderer {
        case "swiftui":
            // SwiftUI creates the application singleton and installs its delegate.
            Reference.main()
        case "rune":
            NSApplication.shared.appearance = NSAppearance(named: .darkAqua)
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
            instance.start("swiftui")
        }

        var body: some Scene {
            SpottyScene(player: comparison.player, feedback: comparison.feedback, appDelegate: delegate)
        }
    }

    private func start(_ renderer: String) {
        Task {
            do {
                // Match BrowsingRun.start. Playback events arrive independently
                // during restoration, including while the service is paused.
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
                Self.stage("waiting for a visible window and Home content")
                let window = try await ready()
                let scale = window.backingScaleFactor
                try await measure(renderer, window: window, scale: scale, playing: false)
                guard player.canTogglePlayback else { throw BrowsingFailure.checkpoint("comparison.toggle") }
                player.togglePlayback()
                try await measure(renderer, window: window, scale: scale, playing: true)
                // This is a finite synthetic process. Finish the service drain
                // directly. AppKit's terminateLater would run a nested event
                // loop inside the very MainActor task needed for shutdown.
                Self.stage("draining synthetic playback")
                input.cancel()
                await player.shutdownForTermination()
                guard world.snapshot().mutationAttempts == 0 else {
                    throw BrowsingFailure.checkpoint("comparison.unexpected-mutation")
                }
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
        let app = NSApplication.shared
        let target = Self.target
        var selected: NSWindow?
        var stable = 0
        for _ in 0..<300 {
            // The harness runs from a terminal, without Launch Services bringing
            // the scene to the front. Present it before waiting on its .task.
            if selected == nil,
                let window = app.windows.first(where: { $0.identifier?.rawValue == "main" })
                    ?? app.windows.first(where: { $0.canBecomeMain && $0.frame.width >= 960 })
            {
                selected = window
                app.activate()
                window.setContentSize(target)
                window.center()
                window.makeKeyAndOrderFront(nil)
            }
            if let window = selected, window.isVisible, window.occlusionState.contains(.visible),
                let size = window.contentView?.bounds.size
            {
                // Native title bars can reserve different amounts of space.
                // Let both scenes finish any deferred toolbar or frame changes.
                if size != target {
                    stable = 0
                    var frame = window.frame
                    frame.size.width += target.width - size.width
                    frame.origin.y -= target.height - size.height
                    frame.size.height += target.height - size.height
                    window.setFrame(frame, display: true)
                } else {
                    stable += 1
                }
                if stable >= 3, player.isConnected, player.hasCurrentTrack, player.canTogglePlayback,
                    !player.catalog.homeLibrary.homeSections.isEmpty
                {
                    Self.stage("content=\(size) scale=\(window.backingScaleFactor) frame=\(window.frame)")
                    return window
                }
            } else {
                stable = 0
            }
            try await ContinuousClock().sleep(for: .milliseconds(50))
        }
        let windows = app.windows.map {
            "frame=\($0.frame) content=\($0.contentView?.bounds.size ?? .zero) min=\($0.minSize) "
                + "screen=\($0.screen?.visibleFrame ?? .zero) visible=\($0.isVisible) "
                + "shown=\($0.occlusionState.contains(.visible)) main=\($0.canBecomeMain)"
        }
        Self.stage(
            "windows=\(windows) active=\(app.isActive) restored=\(world.snapshot().requests["account.has-grant"] != nil)"
        )
        Self.stage(
            "connected=\(player.isConnected) track=\(player.hasCurrentTrack) controls=\(player.canTogglePlayback) "
                + "sections=\(player.catalog.homeLibrary.homeSections.count)")
        throw BrowsingFailure.checkpoint("comparison.ready")
    }

    private func measure(_ renderer: String, window: NSWindow, scale: CGFloat, playing: Bool) async throws {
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
            guard window.contentView?.bounds.size == Self.target, window.backingScaleFactor == scale else {
                throw BrowsingFailure.checkpoint("comparison.geometry")
            }
            samples.append(
                try BrowsingSample(
                    checkpoint: "\(index)", started: started, loadSeconds: 0, scroll: nil,
                    playbackSampleCount: world.playback.snapshot().positionSampleCount))
            next = next.advanced(by: .milliseconds(500))
        }
        let size = Self.target
        let payload = try JSONEncoder().encode(samples)
        let message =
            "SPOTTY_SAMPLE \(renderer) \(playing ? "playing" : "paused") "
            + "\(size.width)x\(size.height)@\(scale) \(String(decoding: payload, as: UTF8.self))\n"
        FileHandle.standardOutput.write(Data(message.utf8))
    }
}
