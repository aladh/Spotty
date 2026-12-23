import Foundation
import SpottyDomain
import SpottyRuntimeContracts

/// Value-only messages inside the application. Spotify credentials, engine handles,
/// login tokens and raw engine snapshots never enter the rendering library.
struct DesktopRequest: Decodable {
    let account: UInt64
    let revision: UInt64
    let player: UInt64
    let queue: UInt64
    let route: UInt64
    let version: String
    let command: Command

    enum Operation: String, Decodable {
        case restore, connect, cancel, logout, shutdown, update
        case load, loadAlbum, retryLibrary, artwork
        case activate, play, toggle, previous, next, `repeat`, shuffle, seek, transfer, dismiss
        case inspect, canRemove, removeQueue, enqueue, add, remove
    }

    struct Item: Decodable {
        let uri: String
        let title: String
        let subtitle: String
        let artworkURL: URL?
    }

    struct Command: Decodable {
        let op: Operation
        let request: UInt64?
        let uri: String?
        let query: String?
        let item: Item?
        let force: Bool?
        let key: UInt64?
        let url: URL?
        let size: Int?
        let source: String?
        let id: String?
        let ids: [String]?
        let restart: Bool?
        let fraction: Double?
        let open: Bool?
        let target: String?
    }

    func belongs(to session: CatalogSessionSnapshot) -> Bool {
        account == session.accountEpoch && revision == session.revision
    }

    static func read(_ bytes: Data) -> DesktopRequest? {
        guard !bytes.isEmpty, bytes.count <= 16 * 1024 * 1024 else { return nil }
        return try? JSONDecoder().decode(Self.self, from: bytes)
    }
}

/// One event per publication. Its key identifies the payload before Rust
/// starts reading even a large playlist, independent of object key order.
struct DesktopEnvelope<Payload: Encodable & Sendable>: Encodable, Sendable {
    let account: UInt64
    let event: [String: Payload]

    init(account: UInt64, type: String, data: Payload) {
        self.account = account
        event = [type: data]
    }

    func encoded() throws -> Data {
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .secondsSince1970
        encoder.outputFormatting = .withoutEscapingSlashes
        return try encoder.encode(self)
    }
}

/// All delivery functions consume their buffers synchronously.
struct DesktopOutput: Sendable {
    let publish: @Sendable (Data) -> Bool
    let artwork: @Sendable (UInt64, UInt64, ArtworkAsset?) -> Void
    let shutdown: @Sendable () -> Void
}

struct DesktopStatus: Encodable, Sendable {
    var loading = false
    var loaded = false
    var cached = false
    var error: String?
}

struct DesktopLibrary: Encodable, Sendable {
    let status: DesktopStatus
    let nodes: [PlaylistLibraryNode]
    let editable: [CatalogItem]
}

struct DesktopPage: Encodable, Sendable {
    let uri: String
    let request: UInt64
    var version = ""
    var item: CatalogItem?
    var status = DesktopStatus()
    var description = ""
    var greeting = ""
    var sections: [CatalogSection] = []
    var errors: [String: String] = [:]
    var tracks: [CatalogTrack] = []
    var editable = false
    var playCounts: [String: Int64] = [:]
    var unavailable: [String] = []
    var artists: [CatalogItem] = []
    var releaseDate = ""
    var releases: [CatalogItem] = []
    var popularReleases: [CatalogItem] = []
    var releaseKinds: [String: String] = [:]
    var releaseDates: [String: String] = [:]
    var biography = ""
    var banner: URL?
    var portrait: URL?
    var verified = false
    var listeners: Int?
    var followers: Int?

    mutating func use(_ collection: CatalogTrackCollection) {
        version = collection.version.uuidString
        tracks = collection.tracks
    }
}

struct DesktopSession: Encodable, Sendable {
    let revision: UInt64
    let phase: String
    let status: String
    let connected: Bool
    let catalog: Bool
    let reauthorize: Bool
    let canUpdate: Bool
    let canSignOut: Bool
}

struct DesktopPlayer: Encodable, Sendable {
    let token: UInt64
    let current: CatalogTrack?
    let context: String?
    let playing: Bool
    let shuffle: Bool
    let `repeat`: String
    let canStart: Bool
    let canSkip: Bool
    let canToggle: Bool
    let canSeek: Bool
    let canChangeModes: Bool
    let canTransfer: Bool
    let pending: Bool
    let refused: Bool
    let remote: String?
    let notice: String?
    let noticeId: String?
    let feedback: String?
}

struct DesktopClock: Encodable, Sendable {
    let token: UInt64
    let position: TimeInterval
    let duration: TimeInterval
}

struct DesktopDevice: Encodable, Sendable {
    let id: String
    let name: String
    let kind: String
    let active: Bool
    let local: Bool
    let ready: Bool
}

struct DesktopPanel: Encodable, Sendable {
    let version: UInt64
    let queue: [CatalogTrack]
    let queueHeadings: [String: String]
    let history: [History]
    let devices: [DesktopDevice]
    let context: CatalogItem?

    struct History: Encodable, Sendable {
        let id: String
        let uri: String
        let title: String
        let artist: String
        let artists: [CatalogItem]
        let duration: TimeInterval
        let artworkURL: URL?
        let playedAt: String
    }
}

struct DesktopEviction: Encodable, Sendable {
    let request: UInt64
    let uri: String
}
