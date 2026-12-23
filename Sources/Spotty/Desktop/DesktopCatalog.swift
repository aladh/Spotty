import Foundation
import SpottyDomain
import SpottyRuntimeContracts

/// Owns only the subscriptions and tasks for the visible route. CatalogStore
/// continues to own retained content and its session-scoped read lifetimes.
@MainActor
final class DesktopCatalog {
    private let player: PlaybackStore
    private let publication: DesktopPublication
    private var route: DesktopRoute?
    private var watch: DesktopWatch?
    private var task: Task<Void, Never>?
    private var libraryTask: Task<Void, Never>?
    private var children: [String: DesktopWatch] = [:]
    private var loads: [String: Task<Void, Never>] = [:]

    init(player: PlaybackStore, publication: DesktopPublication) {
        self.player = player
        self.publication = publication
    }

    func reset() {
        libraryTask?.cancel()
        libraryTask = nil
        retirePage()
    }

    private func retirePage() {
        task?.cancel()
        task = nil
        route = nil
        watch = nil
        publication.cancel("catalog")
        for work in loads.values { work.cancel() }
        loads.removeAll()
        for uri in children.keys { publication.cancel(uri) }
        children.removeAll()
    }

    func load(_ request: DesktopRequest) -> Bool {
        guard let next = DesktopRoute(request, player: player),
            route.map({ $0.request < next.request }) ?? true
        else { return false }
        retirePage()
        route = next
        next.prepare(in: player.catalog)
        watch = DesktopWatch { [weak self] in
            guard let self, self.current(next) else { return }
            let page = DesktopPages.page(next, catalog: self.player.catalog)
            self.publication.replace(page, as: "catalog", account: next.session.accountEpoch)
        }
        task = Task { [weak self, catalog = player.catalog] in
            guard self?.current(next) == true else { return }
            await next.load(in: catalog, force: request.command.force == true)
        }
        return true
    }

    func retryLibrary() {
        let snapshot = player.catalogSession.snapshot
        guard snapshot.isAvailable else { return }
        libraryTask?.cancel()
        libraryTask = Task { [weak player] in
            guard let player, !Task.isCancelled, snapshot == player.catalogSession.snapshot else { return }
            await player.catalog.homeLibrary.loadPlaylists(force: true)
        }
    }

    // Every Spotify release has an album resource, including singles, EPs
    // and compilations. The artist's releaseKinds only classify the filters.
    func loadAlbum(_ request: DesktopRequest) -> Bool {
        guard let route, current(route), route.discography, let artist = route.item,
            request.command.request == route.request, let uri = request.command.item?.uri,
            let item = player.catalog.discographyStore.artist.releases.first(where: {
                $0.uri == uri && $0.kind == .album
            })
        else { return false }
        if loads[uri] != nil { return true }
        let store = player.catalog.discographyStore
        loads[uri] = Task { [weak self] in
            guard self?.current(route) == true, !Task.isCancelled else { return }
            await store.load(item, artistURI: artist.uri)
            guard let self, !Task.isCancelled, current(route) else { return }
            loads.removeValue(forKey: uri)
            observeAlbum(uri, route: route)
        }
        return true
    }

    private func observeAlbum(_ uri: String, route: DesktopRoute) {
        let store = player.catalog.discographyStore
        let account = route.session.accountEpoch
        for key in Array(children.keys) where store.albums[key] == nil {
            children.removeValue(forKey: key)
            publication.cancel(key)
            publication.send(DesktopEviction(request: route.request, uri: key), as: "evictAlbum", account: account)
        }
        guard let detail = store.albums[uri] else {
            publication.send(DesktopEviction(request: route.request, uri: uri), as: "evictAlbum", account: account)
            return
        }
        children[uri] = DesktopWatch { [weak self, weak detail] in
            guard let self, let detail, self.current(route) else { return }
            var page = DesktopPage(uri: uri, request: route.request)
            DesktopPages.album(&page, store: detail)
            self.publication.replace(page, as: "album", account: account, stream: uri)
        }
    }

    private func current(_ route: DesktopRoute) -> Bool {
        route.session == player.catalogSession.snapshot && self.route?.request == route.request
    }

    /// Re-read the current store immediately before dispatch, even if Rune
    /// has not received the latest metadata or membership publication yet.
    func page(for request: DesktopRequest) -> DesktopPage? {
        guard let route, current(route), request.route == route.request else { return nil }
        var page: DesktopPage
        if let source = request.command.source, source.hasPrefix("spotify:album:") {
            guard route.discography, let detail = player.catalog.discographyStore.albums[source] else { return nil }
            page = DesktopPage(uri: source, request: route.request)
            DesktopPages.album(&page, store: detail)
        } else {
            page = DesktopPages.page(route, catalog: player.catalog)
        }
        guard request.version == page.version else { return nil }
        return page
    }

    func item(for request: DesktopRequest) -> CatalogItem? {
        guard let uri = request.command.item?.uri else { return nil }
        if let playlist = player.catalog.homeLibrary.currentPlaylists.first(where: { $0.uri == uri }) {
            return playlist
        }
        guard let page = page(for: request) else { return nil }
        if let item = page.item, item.uri == uri { return item }
        for section in page.sections {
            if let item = section.items.first(where: { $0.uri == uri }) { return item }
        }
        return page.releases.first(where: { $0.uri == uri }) ?? page.popularReleases.first(where: { $0.uri == uri })
    }
}
