import Foundation
import SpottyDomain

/// Resolve selection IDs against the *current* source version. Preserve
/// display order and distinct occurrences of the same Spotify track.
enum DesktopSelection {
    static func resolve(_ ids: [String], in tracks: [CatalogTrack]) -> [CatalogTrack]? {
        let selected = Set(ids)
        guard !selected.isEmpty, selected.count == ids.count else { return nil }
        var byID: [String: CatalogTrack] = [:]
        for track in tracks where selected.contains(track.id) {
            guard byID.updateValue(track, forKey: track.id) == nil else { return nil }
        }
        guard byID.count == ids.count else { return nil }
        return ids.compactMap { byID[$0] }
    }

    static func removable(_ tracks: [CatalogTrack], from page: DesktopPage) -> Bool {
        guard page.editable, page.status.loaded, !page.status.loading,
            !page.status.cached, page.status.error == nil, !tracks.isEmpty
        else { return false }
        let uids = Set(tracks.compactMap(\.occurrenceUID))
        guard uids.count == tracks.count, !uids.contains("") else { return false }
        return page.tracks.lazy.filter { row in
            guard let uid = row.occurrenceUID else { return false }
            return uids.contains(uid)
        }.count == tracks.count
    }
}

@MainActor
struct DesktopActions {
    let player: PlaybackStore
    let catalog: DesktopCatalog

    func perform(_ request: DesktopRequest) -> Bool {
        let action = request.command
        switch action.op {
        case .toggle where player.canTogglePlayback: player.togglePlayback()
        case .previous where player.canSkipTrack: player.previous()
        case .next where player.canSkipTrack: player.next()
        case .shuffle where player.canStartPlayback: player.toggleShuffle()
        case .repeat where player.canStartPlayback: player.cycleRepeat()
        case .seek where DesktopPlayback.canSeek(player):
            guard let fraction = action.fraction, (0...1).contains(fraction) else { return false }
            player.seek(to: fraction)
        case .dismiss:
            guard let id = player.playbackNotice?.id, id.uuidString == action.id else { return false }
            player.dismissPlaybackNotice(id: id)
        case .transfer where player.canStartPlayback:
            guard let target = player.connectDevices.first(where: { $0.id == action.id && !$0.isActive })
            else { return false }
            player.transferPlayback(to: target)
        case .activate:
            guard let item = catalog.item(for: request) else { return false }
            let activation = CatalogPlaybackAccess(player: player).action(for: item, behavior: .activateSelection)
            guard activation.isEnabled else { return false }
            activation.perform()
        case .play: return play(request)
        case .canRemove, .removeQueue: return removeQueue(request)
        case .enqueue, .add, .remove: return mutate(request)
        default: return false
        }
        return true
    }

    private func play(_ request: DesktopRequest) -> Bool {
        let command = request.command
        guard let id = command.id, player.canStartPlayback else { return false }
        switch command.source {
        case "queue":
            let entries = player.queueNextEntries.filter { $0.id == id }
            guard request.queue == player.queueInspectorOrderingVersion, entries.count == 1,
                let entry = entries.first
            else { return false }
            player.play(uri: entry.uri)
        case "history":
            guard let entry = player.history.first(where: { $0.id == id }) else { return false }
            player.play(uri: entry.uri)
        default:
            guard let page = catalog.page(for: request),
                let track = DesktopSelection.resolve([id], in: page.tracks)?.first
            else { return false }
            let action = CatalogPlaybackAccess(player: player).action(
                for: track, behavior: command.restart == true ? .startFromBeginning : .activateSelection,
                isPlayable: !page.unavailable.contains(track.uri))
            guard action.isEnabled else { return false }
            action.perform()
        }
        return true
    }

    private func removeQueue(_ request: DesktopRequest) -> Bool {
        guard let ids = request.command.ids, !ids.isEmpty, !ids.contains("current"),
            request.queue == player.queueInspectorOrderingVersion
        else { return false }
        let selected = Set(ids)
        guard selected.count == ids.count, player.canRemoveUpcomingQueue(selectedIDs: selected) else { return false }
        if request.command.op == .removeQueue {
            player.removeUpcomingQueueOccurrences(selectedIDs: selected)
        }
        return true
    }

    private func mutate(_ request: DesktopRequest) -> Bool {
        guard player.catalogSession.isAvailable, let ids = request.command.ids,
            let page = catalog.page(for: request), let tracks = DesktopSelection.resolve(ids, in: page.tracks)
        else { return false }
        let changes = player.catalog.playlistMutations
        switch request.command.op {
        case .enqueue:
            guard player.canStartPlayback, !tracks.contains(where: { page.unavailable.contains($0.uri) })
            else { return false }
            let uris = QueueMutationSelection.addURIs(from: tracks)
            guard uris.count == tracks.count else { return false }
            player.addToQueue(uris: uris)
        case .add:
            guard let target = changes.editableLibraryPlaylists.first(where: { $0.uri == request.command.target })
            else { return false }
            changes.addTracks(tracks, to: target, accountEpoch: request.account)
        case .remove:
            guard let item = page.item, item.kind == .playlist, DesktopSelection.removable(tracks, from: page),
                changes.isOpenPlaylistEditable(item)
            else { return false }
            changes.removeOccurrences(selectedIDs: Set(ids), from: item, accountEpoch: request.account)
        default: return false
        }
        return true
    }
}
