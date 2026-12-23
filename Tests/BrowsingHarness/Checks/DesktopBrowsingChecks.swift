import Foundation
import SpottyDomain
import SpottyTestSupport
import Synchronization
import Testing
@testable import SpottyBrowsingSupport
@testable import SpottyCore
@testable import SpottySessionRuntime

@Suite("Rune browsing service boundary")
@MainActor
struct DesktopBrowsingChecks {
    private final class Publications: Sendable {
        let counters = HarnessCounters()
        let playerToken = Mutex<UInt64>(0)

        var output: DesktopOutput {
            let counters = self.counters
            return DesktopOutput(
                publish: { bytes in
                    guard let packet = try? JSONSerialization.jsonObject(with: bytes) as? [String: Any],
                        let event = packet["event"] as? [String: [String: Any]], event.count == 1,
                        let (stream, data) = event.first
                    else { return false }
                    if stream == "player", let token = data["token"] as? UInt64 {
                        self.playerToken.withLock { $0 = token }
                    }
                    if data["catalog"] as? Bool == true { counters.record("ready") }
                    if let status = data["status"] as? [String: Any], status["loaded"] as? Bool == true,
                        let uri = data["uri"] as? String
                    {
                        if let tracks = data["tracks"] as? [[String: Any]], !tracks.isEmpty {
                            counters.record(uri)
                        }
                        if let releases = data["releases"] as? [[String: Any]], !releases.isEmpty {
                            counters.record("releases:" + uri)
                        }
                    }
                    return true
                },
                artwork: { _, _, _ in }, shutdown: { counters.record("shutdown") })
        }
    }

    @MainActor
    private struct Session {
        let world: BrowsingWorld
        let player: PlaybackStore
        let publications: Publications
        let host: DesktopHost
        var token: UInt64 { publications.playerToken.withLock { $0 } }

        func send(_ command: [String: Any], route: Int = 0, displayed: UInt64? = nil, accepted: Bool = true) throws {
            let session = player.catalogSession.snapshot
            let packet: [String: Any] = [
                "account": session.accountEpoch, "revision": session.revision, "player": displayed ?? token, "queue": 0,
                "version": "", "route": route, "command": command,
            ]
            let bytes = try JSONSerialization.data(withJSONObject: packet)
            let request = try #require(DesktopRequest.read(bytes))
            try #require(host.handle(request) == accepted)
        }
    }

    private func withHost(playback: Bool = false, exercise: (Session) async throws -> Void) async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("SpottyDesktop-\(UUID())")
        defer { try? FileManager.default.removeItem(at: root) }
        var scenario = BrowsingScenario(trackCount: 30, artworkCount: 1, artworkPixels: 64, cycles: 1)
        scenario.version = 2
        scenario.mode = playback ? .playback : .browsing
        scenario.expandedLibrary = true
        let world = try BrowsingWorld(scenario: scenario, artworkDirectory: root)
        let player = PlaybackStore(environment: world.environment, feedback: TransientFeedbackPresenter(clock: world))
        let publications = Publications()
        let host = DesktopHost(player: player, output: publications.output)
        let app = Session(world: world, player: player, publications: publications, host: host)
        try app.send(["op": "restore"])
        do {
            try await PlaybackTrace.until("desktop.ready") { publications.counters.count("ready") > 0 }
            try await exercise(app)
        } catch {
            try app.send(["op": "shutdown"])
            try await PlaybackTrace.until("desktop.shutdown") { publications.counters.count("shutdown") == 1 }
            throw error
        }
        try app.send(["op": "shutdown"])
        try await PlaybackTrace.until("desktop.shutdown") { publications.counters.count("shutdown") == 1 }
    }

    @Test
    func aReleaseFromAnArtistCanOpenWithoutStartingPlayback() async throws {
        try await withHost { app in
            let world = app.world
            let player = app.player
            let counters = app.publications.counters
            try app.send(["op": "load", "uri": "spotify:album:bad-id", "request": 1], route: 1, accepted: false)
            let artist = try #require(world.fixtures.artists.first)
            try app.send(["op": "load", "uri": artist.uri, "request": 1], route: 1)
            try await PlaybackTrace.until("desktop.artist") { counters.count(artist.uri) > 0 }
            let release = try #require(player.catalog.artistStore.releases.last)
            try app.send(["op": "load", "uri": release.uri, "request": 2], route: 2)
            try await PlaybackTrace.until("desktop.release") { counters.count(release.uri) > 0 }
            #expect(player.catalog.albumStore.item?.uri == release.uri)
            let list = "discography:" + artist.uri
            try app.send(["op": "load", "uri": list, "request": 3], route: 3)
            try await PlaybackTrace.until("desktop.discography") { counters.count("releases:" + list) > 0 }
            let store = player.catalog.discographyStore.artist
            for label in ["Album", "Single", "EP", "Compilation"] {
                let child = try #require(store.releases.first { store.releaseKinds[$0.uri]?.label == label })
                #expect(child.kind == .album)
                let item = ["uri": child.uri, "title": child.title, "subtitle": child.subtitle]
                let before = counters.count(child.uri)
                try app.send(["op": "loadAlbum", "item": item, "request": 3], route: 3)
                try await PlaybackTrace.until("desktop.child") { counters.count(child.uri) > before }
            }
            #expect(world.playback.snapshot().commandCount == 0)
            #expect(world.snapshot().mutationAttempts == 0)
        }
    }

    @Test
    func aHandoffRetiresTheDisplayedTransportControls() async throws {
        try await withHost(playback: true) { app in
            let player = app.player
            let playback = app.world.playback
            try await PlaybackTrace.until("desktop.controls") {
                app.token > 0 && player.canTogglePlayback && player.duration > 0
            }
            try app.send(["op": "toggle"])
            try await PlaybackTrace.until("desktop.play") {
                playback.snapshot().playing && player.isPlaying && player.canTogglePlayback
            }
            try app.send(["op": "toggle"])
            try await PlaybackTrace.until("desktop.pause") {
                !playback.snapshot().playing && !player.isPlaying && player.canTogglePlayback
            }
            try app.send(["op": "seek", "fraction": 0.5])
            try await PlaybackTrace.until("desktop.seek") {
                playback.snapshot().positionMS == 90_000 && player.canTogglePlayback
            }
            let remote = app.token
            playback.handoff(to: SyntheticPlayback.localID)
            try await PlaybackTrace.until("desktop.handoff") {
                app.token != remote && player.isActiveDevice && player.canTogglePlayback
            }
            let before = playback.snapshot().commandCount
            try app.send(["op": "seek", "fraction": 0.8], displayed: remote, accepted: false)
            #expect(playback.snapshot().commandCount == before)
            try app.send(["op": "seek", "fraction": 0.25])
            try await PlaybackTrace.until("desktop.local-seek") {
                playback.snapshot().positionMS == 45_000 && player.canTogglePlayback
            }
        }
    }
}
