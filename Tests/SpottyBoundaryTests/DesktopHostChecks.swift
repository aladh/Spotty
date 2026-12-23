import Foundation
import SpottyDomain
import SpottyTestSupport
import Testing
@testable import SpottyCore
@testable import SpottyRuntimeTestSupport
@testable import SpottySessionRuntime

@Suite("Desktop publication and admission")
@MainActor
struct DesktopHostChecks {
    private func request(
        _ command: String, account: UInt64 = 0, revision: UInt64 = 0, route: UInt64 = 0
    ) throws -> DesktopRequest {
        let input = """
            {"account":\(account),"revision":\(revision),"route":\(route),"version":"","queue":0,"player":0,
             "command":\(command)}
            """
        return try #require(DesktopRequest.read(Data(input.utf8)))
    }

    private func output(_ counters: HarnessCounters) -> DesktopOutput {
        DesktopOutput(
            publish: { data in
                guard let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                    let event = root["event"] as? [String: [String: Any]], event.count == 1,
                    let (stream, state) = event.first
                else { return false }
                counters.record(stream)
                if let phase = state["phase"] as? String { counters.record(phase) }
                if let uri = state["uri"] as? String { counters.record(uri) }
                return true
            },
            artwork: { _, _, _ in counters.record("artwork") },
            shutdown: { counters.record("shutdown") })
    }

    @Test
    func lifecycleIsSingleShotAndRetiresActions() async throws {
        let counters = HarnessCounters()
        let player = HarnessEnvironment.makePlaybackStore(HarnessEnvironment.make())
        let host = DesktopHost(
            player: player, output: output(counters), start: { counters.record("start") },
            stop: { counters.record("stop") })
        let start = try request(#"{"op":"restore"}"#)
        #expect(host.handle(start))
        #expect(counters.count("restoring") == 1)
        #expect(counters.count("signedOut") == 0)
        #expect(
            host.handle(
                try request(
                    #"{"op":"connect"}"#, account: player.accountEpoch,
                    revision: player.catalogSession.snapshot.revision)) == false)
        #expect(host.handle(start) == false)
        try await requireEventually { counters.count("signedOut") > 0 && counters.count("panel") > 0 }
        #expect(counters.count("start") == 1)
        #expect(counters.count("player") > 0 && counters.count("clock") > 0)
        let stale = try request(#"{"op":"connect"}"#, account: player.accountEpoch + 1)
        #expect(host.handle(stale) == false)
        let stop = try request(#"{"op":"shutdown"}"#)
        #expect(host.handle(stop))
        #expect(host.handle(stop) == false)
        #expect(host.handle(start) == false)
        try await requireEventually { counters.count("shutdown") == 1 }
        #expect(counters.count("stop") == 1)
    }

    @Test
    func replacingPublicationDropsPreviousRouteEvenIfEncodingHasBegun() async throws {
        let counters = HarnessCounters()
        let publication = DesktopPublication(output: output(counters))
        let gate = HarnessSuspension()
        gate.arm()
        defer { gate.close() }
        let stale = publication.replace("catalog") {
            let old = DesktopPage(uri: "old", request: 1)
            let bytes = try? DesktopEnvelope(account: 1, type: "catalog", data: old).encoded()
            await gate.waitIfArmed()
            return bytes
        }
        try await requireEventually { gate.isWaiting }
        publication.replace(DesktopPage(uri: "current", request: 2), as: "catalog", account: 1)
        gate.resume()
        await stale.value
        try await requireEventually { counters.count("current") == 1 }
        #expect(counters.count("old") == 0)
    }

    @Test
    func routeRequiresExactSessionAndSupportedResource() async throws {
        let player = HarnessEnvironment.makePlaybackStore(HarnessEnvironment.make())
        player.catalogSession.update(accountEpoch: player.accountEpoch, isAvailable: true)
        let session = player.catalogSession.snapshot
        func route(_ uri: String) throws -> DesktopRequest {
            try request(
                #"{"op":"load","uri":"\#(uri)","request":2}"#, account: session.accountEpoch,
                revision: session.revision, route: 2)
        }
        let good = try route("spotify:playlist:abc123")
        #expect(DesktopRoute(good, player: player)?.item?.uri == "spotify:playlist:abc123")
        for bad in ["spotify:track:abc", "discography:spotify:playlist:abc", "file:///tmp/img", "spotify:artist:"] {
            let unsupported = try route(bad)
            #expect(DesktopRoute(unsupported, player: player) == nil)
        }
        player.catalogSession.update(accountEpoch: session.accountEpoch, isAvailable: false)
        player.catalogSession.update(accountEpoch: session.accountEpoch, isAvailable: true)
        #expect(DesktopRoute(good, player: player) == nil)
        await player.shutdownForTermination()
    }

    @Test
    func removalRequiresFreshUnambiguousOccurrencesInTheCurrentOrder() throws {
        func row(_ id: String, uid: String?) -> CatalogTrack {
            CatalogTrack(
                id: id, uri: "spotify:track:repeated", title: "Repeat", artist: "Artist", album: "Album",
                duration: 180, artworkURL: nil, addedAt: nil, occurrenceUID: uid)
        }
        let rows = [row("first", uid: "one"), row("second", uid: "two")]
        var page = DesktopPage(uri: "spotify:playlist:owned", request: 4, status: .init(loaded: true))
        page.editable = true
        page.tracks = rows
        let selected = try #require(DesktopSelection.resolve(["second", "first"], in: rows))
        #expect(selected.map(\.occurrenceUID) == ["two", "one"])
        #expect(DesktopSelection.removable(selected, from: page))
        #expect(DesktopSelection.resolve(["first", "first"], in: rows) == nil)
        #expect(DesktopSelection.resolve(["missing"], in: rows) == nil)
        page.status.cached = true
        #expect(DesktopSelection.removable(selected, from: page) == false)
        page.status.cached = false
        page.tracks.append(row("other", uid: "one"))
        #expect(DesktopSelection.removable([rows[0]], from: page) == false)
        #expect(DesktopSelection.removable([row("other", uid: nil)], from: page) == false)
    }

    @Test
    func artworkTintsKeepTheProviderHueAndRejectInvalidComponents() {
        #expect(DesktopApplication.rgb(.init(hue: 0, saturation: 1, brightness: 1)) == 0xff0000)
        #expect(DesktopApplication.rgb(.init(hue: 1.0 / 3, saturation: 1, brightness: 1)) == 0x00ff00)
        #expect(DesktopApplication.rgb(.init(hue: 2.0 / 3, saturation: 1, brightness: 1)) == 0x0000ff)
        #expect(DesktopApplication.rgb(.init(hue: .nan, saturation: 1, brightness: 1)) == DesktopApplication.rgb(nil))
    }
}
