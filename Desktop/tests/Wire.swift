import Foundation
import SpottyDomain
import SpottyRuntimeContracts

// This executable links only the value models used by the production adapter.
// Rust generates its input. Swift emits real Codable publications as JSON Lines.
@main
enum Wire {
    static func main() throws {
        let input = FileHandle.standardInput.readDataToEndOfFile()
        let commands = try JSONDecoder().decode([DesktopRequest].self, from: input)
        let expected: [DesktopRequest.Operation] = [
            .restore, .load, .loadAlbum, .play, .add, .enqueue, .remove, .canRemove,
            .removeQueue, .artwork, .seek, .transfer, .connect, .cancel, .logout, .update, .retryLibrary, .activate,
            .toggle, .previous, .next, .repeat, .shuffle, .dismiss, .inspect, .shutdown,
        ]
        precondition(commands.map(\.command.op) == expected)
        precondition(commands.allSatisfy { $0.account == UInt64.max && $0.revision == 7 && $0.route == 5 })
        precondition(commands[1].command.force == true)
        precondition(commands[1].command.item?.artworkURL?.absoluteString == "file:///cover.jpg")
        precondition(commands[2].command.request == 5)
        precondition(commands[3].command.restart == true)
        precondition(commands[4].command.target == "spotify:playlist:another")
        precondition(commands[5...8].allSatisfy { $0.command.ids == ["second", "first"] })
        precondition(commands[9].command.size == 112)
        precondition(commands[10].command.fraction == 0.375)
        precondition(commands[11].command.id == "this-mac")

        precondition(commands[17].command.item?.uri == "spotify:playlist:one")
        precondition(commands[23].command.id == "note" && commands[24].command.open == true)

        let playlist = CatalogItem(
            id: "one", uri: "spotify:playlist:one", title: "After hours", subtitle: "Robin",
            artworkURL: URL(string: "file:///cover.jpg"), kind: .playlist)
        let artist = CatalogItem(
            id: "two", uri: "spotify:artist:two", title: "Tēa", subtitle: "Artist", artworkURL: nil, kind: .artist)
        let node = PlaylistLibraryNode(folderURI: "folder", title: "Focus", children: [.init(playlist: playlist)])
        let status = DesktopStatus(loaded: true)
        let track = CatalogTrack(
            id: "first", uri: "spotify:track:t", title: "夜 • Café", artist: artist.title, album: "Cycles",
            duration: 181.5, artworkURL: playlist.artworkURL, addedAt: Date(timeIntervalSince1970: 1_725_012_345.5),
            artists: [artist], occurrenceUID: "unique")
        try send(
            "session",
            DesktopSession(
                revision: 7, phase: "ready", status: "Connected", connected: true, catalog: true,
                reauthorize: false, canUpdate: true, canSignOut: true))
        try send("library", DesktopLibrary(status: status, nodes: [node], editable: [playlist]))
        var page = DesktopPage(uri: playlist.uri, request: 5, version: "revision", item: playlist, status: status)
        page.tracks = [track]
        page.editable = true
        page.playCounts = [track.uri: 412]
        try send("catalog", page)
        try send(
            "player",
            DesktopPlayer(
                token: 31, current: track, context: playlist.uri, playing: true, shuffle: true, repeat: "track",
                canStart: true, canSkip: true, canToggle: true, canSeek: true, canChangeModes: true,
                canTransfer: true, pending: false, refused: false, remote: nil, notice: nil, noticeId: nil,
                feedback: nil))
        try send("clock", DesktopClock(token: 31, position: 15.5, duration: 181.5))
        try send(
            "panel",
            DesktopPanel(
                version: 12, queue: [track], queueHeadings: ["first": "Next in queue"], history: [],
                devices: [
                    .init(id: "this-mac", name: "This Mac", kind: "computer", active: true, local: true, ready: false)
                ],
                context: playlist))
        var album = DesktopPage(uri: "spotify:album:3", request: 5, status: status)
        album.tracks = [track]
        try send("album", album)
        try send("evictAlbum", DesktopEviction(request: 5, uri: "spotify:album:3"))
    }

    private static func send<Value: Encodable & Sendable>(_ name: String, _ value: Value) throws {
        let data = try DesktopEnvelope(account: UInt64.max, type: name, data: value).encoded()
        print(String(decoding: data, as: UTF8.self))
    }
}
