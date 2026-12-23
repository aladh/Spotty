import Foundation
import SpottyDomain
import SpottyRuntimeContracts

struct DesktopRoute: Sendable {
    let request: UInt64
    let session: CatalogSessionSnapshot
    let uri: String
    let query: String
    let item: CatalogItem?
    var discography: Bool { uri.hasPrefix("discography:") }

    @MainActor
    init?(_ request: DesktopRequest, player: PlaybackStore) {
        let command = request.command
        let snapshot = player.catalogSession.snapshot
        guard snapshot.isAvailable, request.belongs(to: snapshot),
            let uri = command.uri, let serial = command.request, serial == request.route
        else { return nil }
        self.request = serial
        self.uri = uri
        self.session = snapshot
        query = command.query ?? ""
        switch uri {
        case "home", "search", "liked", "albums", "artists": item = nil
        default:
            let prefix = "discography:"
            let resource = uri.hasPrefix(prefix) ? String(uri.dropFirst(prefix.count)) : uri
            guard let url = URL(string: resource), let fallback = SpotifyResourceLink.item(from: url),
                fallback.uri == resource, !uri.hasPrefix(prefix) || fallback.kind == .artist
            else { return nil }
            if let known = player.catalog.metadata.knownItem(for: resource), known.kind == fallback.kind {
                item = known
            } else if let original = command.item, original.uri == resource {
                // The display stub has no ownership or mutation authority.
                item = CatalogItem(
                    id: fallback.id, uri: resource, title: original.title, subtitle: original.subtitle,
                    artworkURL: original.artworkURL, kind: fallback.kind)
            } else {
                item = fallback
            }
        }
    }

    @MainActor
    func prepare(in catalog: CatalogStore) {
        guard let item else { return }
        switch item.kind {
        case .playlist: catalog.playlistStore.prepare(item)
        case .album: catalog.albumStore.prepare(item)
        case .artist where discography:
            catalog.discographyStore.artist.prepare(item)
            catalog.discographyStore.prepare(artistURI: item.uri)
        case .artist: catalog.artistStore.prepare(item)
        case .track, .unknown: break
        }
    }

    @MainActor
    func load(in catalog: CatalogStore, force: Bool) async {
        guard !Task.isCancelled else { return }
        switch uri {
        case "home": await catalog.homeLibrary.loadHome(force: force)
        case "liked": await catalog.homeLibrary.loadLikedTracks(force: force)
        case "artists": await catalog.homeLibrary.loadArtists(force: force)
        case "albums": await catalog.homeLibrary.loadAlbums(force: force)
        case "search":
            if force {
                await catalog.searchStore.search(query)
            } else {
                await catalog.searchStore.scheduleSearch(query)
            }
        default:
            guard let item else { return }
            switch item.kind {
            case .playlist: await catalog.playlistStore.load(item, force: force)
            case .album: await catalog.albumStore.load(item, force: force)
            case .artist where discography: await catalog.discographyStore.artist.load(item, force: force)
            case .artist: await catalog.artistStore.load(item, force: force)
            case .track, .unknown: break
            }
        }
    }
}
