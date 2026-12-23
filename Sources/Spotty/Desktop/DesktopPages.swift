import Foundation
import SpottyDomain
import SpottyRuntimeContracts

/// Pure projections of the catalog owners. All loading, retention, freshness
/// and entity enrichment decisions stay with the corresponding store.
@MainActor
enum DesktopPages {
    static func library(_ catalog: CatalogStore) -> DesktopLibrary {
        let store = catalog.homeLibrary
        var status = sectionStatus(.playlists, store)
        status.cached = store.playlistLibraryIsCached
        return DesktopLibrary(
            status: status, nodes: store.playlistLibrary,
            editable: catalog.playlistMutations.editableLibraryPlaylists)
    }

    private static func sectionStatus(
        _ section: HomeLibraryStore.Section, _ store: HomeLibraryStore
    ) -> DesktopStatus {
        DesktopStatus(
            loading: store.isLoading(section), loaded: store.loadedSections.contains(section),
            error: store.error(for: section))
    }

    static func page(_ route: DesktopRoute, catalog: CatalogStore) -> DesktopPage {
        let library = catalog.homeLibrary
        var result = DesktopPage(uri: route.uri, request: route.request, item: route.item)
        switch route.uri {
        case "home":
            result.status = sectionStatus(.home, library)
            result.greeting = library.greeting
            result.sections = library.homeSections
        case "liked":
            result.status = sectionStatus(.likedTracks, library)
            result.use(library.likedTrackCollection)
        case "albums":
            result.status = sectionStatus(.albums, library)
            result.sections = [CatalogSection(id: "albums", title: "Albums", items: library.albums)]
        case "artists":
            result.status = sectionStatus(.artists, library)
            result.sections = [CatalogSection(id: "artists", title: "Artists", items: library.artists)]
        case "search":
            search(&result, query: route.query, store: catalog.searchStore)
        default:
            if route.discography {
                artist(&result, store: catalog.discographyStore.artist)
            } else if let item = route.item {
                switch item.kind {
                case .playlist: playlist(&result, catalog: catalog, item: item)
                case .album: album(&result, store: catalog.albumStore)
                case .artist: artist(&result, store: catalog.artistStore)
                case .track, .unknown: break
                }
            }
        }
        return result
    }

    private static func search(_ page: inout DesktopPage, query: String, store: SearchStore) {
        let pending = store.isAwaitingResults(for: query)
        let current = store.isDisplayingResults(for: query)
        page.status = DesktopStatus(loading: pending || store.isSearching, loaded: current && !pending)
        guard current else { return }
        page.use(store.trackCollection)
        page.sections = [
            CatalogSection(id: "artists", title: "Artists", items: store.artists),
            CatalogSection(id: "albums", title: "Albums", items: store.albums),
            CatalogSection(id: "playlists", title: "Playlists", items: store.playlists),
        ]
        for (section, message) in store.errors {
            page.errors[section == .tracks ? "Songs" : section.rawValue.capitalized] = message
        }
    }

    private static func playlist(_ page: inout DesktopPage, catalog: CatalogStore, item: CatalogItem) {
        let store = catalog.playlistStore
        page.item = store.item ?? item
        page.use(store.trackCollection)
        page.description = store.description
        page.editable = catalog.playlistMutations.isOpenPlaylistEditable(item)
        page.status = DesktopStatus(
            loading: store.isLoading, loaded: store.hasLoadedContent, cached: store.isShowingCachedContent,
            error: store.error)
    }

    static func album(_ page: inout DesktopPage, store: AlbumDetailStore) {
        page.item = store.item ?? page.item
        page.use(store.trackCollection)
        page.releaseDate = String(store.releaseDate.prefix(4))
        page.artists = store.artists
        page.playCounts = store.playCounts.filter { $0.value >= 0 }
        page.status = DesktopStatus(
            loading: store.isLoading, loaded: store.hasLoadedContent, cached: store.isShowingCachedContent,
            error: store.error)
    }

    private static func artist(_ page: inout DesktopPage, store: ArtistDetailStore) {
        page.item = store.item ?? page.item
        page.status = DesktopStatus(
            loading: store.isLoading, loaded: store.hasLoadedContent, cached: store.isShowingCachedContent,
            error: store.error)
        page.use(store.popularTracks)
        page.releases = store.releases
        page.releaseKinds = store.releaseKinds.mapValues(\.label)
        page.releaseDates = store.releaseDates
        guard let overview = store.overview else { return }
        page.popularReleases = overview.popularReleases
        page.biography = overview.biography ?? ""
        page.banner = overview.headerArtworkURL
        page.portrait = overview.aboutArtworkURL ?? store.item?.artworkURL
        page.verified = overview.isVerified
        page.listeners = overview.monthlyListeners.flatMap { $0 >= 0 ? $0 : nil }
        page.followers = overview.followers.flatMap { $0 >= 0 ? $0 : nil }
        for fact in overview.popularTracks {
            if let count = fact.playCount, count >= 0 { page.playCounts[fact.track.uri] = count }
            if !fact.isPlayable { page.unavailable.append(fact.track.uri) }
        }
        page.sections = [
            CatalogSection(id: "featuring", title: "Featuring", items: overview.featuringPlaylists ?? []),
            CatalogSection(id: "discovered", title: "Discovered on", items: overview.discoveredOnPlaylists ?? []),
            CatalogSection(id: "playlists", title: "Artist Playlists", items: overview.artistPlaylists ?? []),
        ]
    }
}
