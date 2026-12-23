import Foundation
import SpottyDomain
import SpottyTestSupport
import Testing
@testable import SpottyBrowsingSupport
@testable import SpottyCore
@testable import SpottySessionRuntime

@Suite("Rune browsing service boundary")
@MainActor
struct DesktopBrowsingChecks {
    @Test
    func aReleaseFromAnArtistCanOpenWithoutStartingPlayback() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("SpottyDesktop-\(UUID())")
        defer { try? FileManager.default.removeItem(at: root) }
        var scenario = BrowsingScenario(trackCount: 30, artworkCount: 1, artworkPixels: 64, cycles: 1)
        scenario.version = 2
        scenario.mode = .browsing
        scenario.expandedLibrary = true
        let world = try BrowsingWorld(scenario: scenario, artworkDirectory: root)
        let player = PlaybackStore(environment: world.environment, feedback: TransientFeedbackPresenter(clock: world))
        let counters = HarnessCounters()
        let output = DesktopOutput(
            publish: { bytes in
                guard let packet = try? JSONSerialization.jsonObject(with: bytes) as? [String: Any],
                    let data = packet["data"] as? [String: Any]
                else { return false }
                if data["catalog"] as? Bool == true { counters.record("ready") }
                if let status = data["status"] as? [String: Any], status["loaded"] as? Bool == true,
                    let uri = data["uri"] as? String, let tracks = data["tracks"] as? [[String: Any]], !tracks.isEmpty
                {
                    counters.record(uri)
                }
                return true
            },
            artwork: { _, _, _ in }, shutdown: { counters.record("shutdown") })
        let host = DesktopHost(player: player, output: output)

        func send(_ command: [String: Any], route: Int = 0, accepted: Bool = true) throws {
            let session = player.catalogSession.snapshot
            let packet: [String: Any] = [
                "account": session.accountEpoch, "revision": session.revision, "player": 0, "queue": 0,
                "version": "", "route": route, "command": command,
            ]
            let bytes = try JSONSerialization.data(withJSONObject: packet)
            let request = try #require(DesktopRequest.read(bytes))
            try #require(host.handle(request) == accepted)
        }

        try send(["op": "restore"])
        do {
            try await PlaybackTrace.until("desktop.ready") { counters.count("ready") > 0 }
            try send(["op": "load", "uri": "spotify:album:bad-id", "request": 1], route: 1, accepted: false)
            let artist = try #require(world.fixtures.artists.first)
            try send(["op": "load", "uri": artist.uri, "request": 1], route: 1)
            try await PlaybackTrace.until("desktop.artist") { counters.count(artist.uri) > 0 }
            let release = try #require(player.catalog.artistStore.releases.last)
            try send(["op": "load", "uri": release.uri, "request": 2], route: 2)
            try await PlaybackTrace.until("desktop.release") { counters.count(release.uri) > 0 }
            #expect(player.catalog.albumStore.item?.uri == release.uri)
            #expect(world.playback.snapshot().commandCount == 0)
            #expect(world.snapshot().mutationAttempts == 0)
        } catch {
            try send(["op": "shutdown"])
            throw error
        }
        try send(["op": "shutdown"])
        try await PlaybackTrace.until("desktop.shutdown") { counters.count("shutdown") == 1 }
    }
}
