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
    private let navigation = CatalogNavigation()
    private static let playlist = "spotify:playlist:synthetic0"
    let feedback: TransientFeedbackPresenter
    let player: PlaybackStore
    private static var instance: DesktopComparison?
    // The default CI screen is smaller than SwiftUI's 706-point minimum.
    // Hosted CI selects the same display mode as the GUI regression first.
    private static let target = NSSize(width: 1220, height: 780)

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
            SpottyScene(
                player: comparison.player, feedback: comparison.feedback, appDelegate: delegate,
                navigation: comparison.navigation)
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
                try await measure(renderer, window: window, scale: scale, phase: .paused)
                try togglePlayback()
                try await measure(renderer, window: window, scale: scale, phase: .playing)
                try await openPlaylist(renderer, window: window)
                try await measure(renderer, window: window, scale: scale, phase: .playlistPlaying)
                try togglePlayback()
                try await measure(renderer, window: window, scale: scale, phase: .playlistPaused)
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
                } else if window.screen?.visibleFrame.contains(window.frame) != true {
                    stable = 0
                    window.center()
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

    private func togglePlayback() throws {
        Self.stage("invoking the synthetic application's Playback menu")
        let main = NSApplication.shared.mainMenu
        main?.update()
        guard player.canTogglePlayback, let menu = main?.item(withTitle: "Playback")?.submenu else {
            throw BrowsingFailure.checkpoint("comparison.playback-menu")
        }
        menu.delegate?.menuNeedsUpdate?(menu)
        menu.update()
        guard let index = menu.items.firstIndex(where: { $0.title == "Play/Pause" && $0.isEnabled }) else {
            throw BrowsingFailure.checkpoint("comparison.toggle")
        }
        menu.performActionForItem(at: index)
    }

    private var playlistLoaded: Bool {
        let store = player.catalog.playlistStore
        return store.loadedURI == Self.playlist && store.error == nil && store.tracks.count == world.scenario.trackCount
    }

    private func openPlaylist(_ renderer: String, window: NSWindow) async throws {
        Self.stage("opening the fixture playlist")
        let rows = player.catalog.homeLibrary.playlistLibrary
        guard let index = rows.firstIndex(where: { $0.playlist?.uri == Self.playlist }),
            let playlist = rows[index].playlist
        else { throw BrowsingFailure.checkpoint("comparison.library") }
        if renderer == "swiftui" {
            player.catalog.playlistStore.prepare(playlist)
            navigation.select(playlist)
        } else {
            // Deliver a click only to our own sandboxed Rune window. The point is
            // on the row title after the toolbar, library heading and folder rows.
            guard let content = window.contentView else { throw BrowsingFailure.checkpoint("comparison.content") }
            let top = 56 + 54 + CGFloat(index) * 64 + 32
            let point = content.convert(
                NSPoint(x: 126, y: content.isFlipped ? top : content.bounds.height - top), to: nil)
            let timestamp = ProcessInfo.processInfo.systemUptime
            for (number, type) in [NSEvent.EventType.leftMouseDown, .leftMouseUp].enumerated() {
                guard
                    let event = NSEvent.mouseEvent(
                        with: type, location: point, modifierFlags: [], timestamp: timestamp + 0.01 * Double(number),
                        windowNumber: window.windowNumber, context: nil, eventNumber: number, clickCount: 1,
                        pressure: number == 0 ? 1 : 0)
                else { throw BrowsingFailure.checkpoint("comparison.event") }
                window.sendEvent(event)
            }
        }
        for _ in 0..<120 {
            if playlistLoaded { return }
            try await ContinuousClock().sleep(for: .milliseconds(50))
        }
        Self.stage("playlist rows=\(player.catalog.playlistStore.tracks.count)")
        throw BrowsingFailure.checkpoint("comparison.playlist")
    }

    private enum Phase: String {
        case paused, playing
        case playlistPlaying = "playlist-playing"
        case playlistPaused = "playlist-paused"

        var playing: Bool { self == .playing || self == .playlistPlaying }
        var playlist: Bool { self == .playlistPlaying || self == .playlistPaused }
    }

    private func measure(_ renderer: String, window: NSWindow, scale: CGFloat, phase: Phase) async throws {
        Self.stage("measuring \(phase.rawValue)")
        // Allow the change to settle, then report the deltas of monotonic CPU
        // counters and memory samples for ten seconds of the same scene.
        try await ContinuousClock().sleep(for: .seconds(3))
        let started = Date()
        let clock = ContinuousClock()
        var next = clock.now
        var samples = [BrowsingSample]()
        for index in 0...20 {
            try await clock.sleep(until: next)
            guard player.isPlaying == phase.playing, world.playback.snapshot().playing == phase.playing,
                playlistLoaded == phase.playlist,
                window.isVisible, window.occlusionState.contains(.visible)
            else { throw BrowsingFailure.checkpoint("comparison.visibility-or-playback") }
            guard window.contentView?.bounds.size == Self.target, window.backingScaleFactor == scale,
                window.screen?.visibleFrame.contains(window.frame) == true
            else {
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
            "SPOTTY_SAMPLE \(renderer) \(phase.rawValue) "
            + "\(size.width)x\(size.height)@\(scale) \(String(decoding: payload, as: UTF8.self))\n"
        FileHandle.standardOutput.write(Data(message.utf8))
    }
}
