import Foundation
import SpottyDomain
import SpottyRuntimeContracts

/// A transport action belongs to the exact player that rendered it. The
/// runtime still owns permits, command routing, and playback settlement.
struct DesktopPlayerIdentity: Equatable {
    let account: UInt64
    let engine: UInt64
    let engineEpoch: UInt64
    let owner: PlaybackOwner
    let route: ConnectCommandRoute
    let uri: String
    let duration: TimeInterval

    @MainActor
    init(_ player: PlaybackStore) {
        account = player.accountEpoch
        engine = player.engineGeneration
        engineEpoch = player.semantic.engineEpoch
        owner = player.semantic.owner
        route = player.commandRoute
        uri = player.trackURI
        duration = player.duration
    }
}

@MainActor
enum DesktopPlayback {
    static func session(_ player: PlaybackStore, canUpdate: Bool, restoring: Bool) -> DesktopSession {
        let phase: String =
            switch player.phase {
            case .signedOut: restoring ? "restoring" : "signedOut"
            case .authorizing: "authorizing"
            // AccountStore begins in .connecting while reading the saved grant.
            case .connecting: restoring ? "restoring" : "connecting"
            case .ready: "ready"
            case .recovering: "recovering"
            case .failed: "failed"
            }
        let snapshot = player.catalogSession.snapshot
        return DesktopSession(
            revision: snapshot.revision, phase: phase,
            status: phase == "restoring" ? "Checking saved login…" : player.statusText,
            connected: player.isConnected, catalog: snapshot.isAvailable,
            reauthorize: player.requiresReauthentication, canUpdate: canUpdate,
            canSignOut: player.phase != .signedOut && !player.isTearingDown)
    }

    static func player(_ player: PlaybackStore, token: UInt64) -> DesktopPlayer {
        let current: CatalogTrack? =
            if player.hasCurrentTrack {
                track(
                    player, id: player.trackURI, uri: player.trackURI, title: player.displayedTrackTitle,
                    artist: player.displayedArtistName, duration: player.duration, url: player.displayedArtworkURL)
            } else { nil }
        let mode: String =
            switch player.repeatMode {
            case .off: "off"
            case .context: "context"
            case .track: "track"
            }
        return DesktopPlayer(
            token: token, current: current, context: player.playingContextURI,
            playing: player.showsPauseControl, shuffle: player.isShuffleEnabled, repeat: mode,
            canStart: player.canStartPlayback, canSkip: player.canSkipTrack,
            canToggle: player.canTogglePlayback, canSeek: canSeek(player),
            canChangeModes: player.canStartPlayback, canTransfer: player.canStartPlayback,
            pending: player.isPlaybackCommandPending, refused: player.semantic.blockedResumeTarget != nil,
            remote: player.remotePlaybackBanner?.device.name,
            notice: player.playbackNotice?.message, noticeId: player.playbackNotice?.id.uuidString,
            feedback: player.feedback.message?.text)
    }

    static func canSeek(_ player: PlaybackStore) -> Bool {
        player.canStartPlayback && player.hasCurrentTrack && player.duration > 0
    }

    static func clock(_ player: PlaybackStore, token: UInt64) -> DesktopClock {
        DesktopClock(
            token: token, position: player.displayedPosition(at: Date()),
            duration: player.hasCurrentTrack ? player.duration : 0)
    }

    private static func track(
        _ player: PlaybackStore, id: String, uri: String, title: String = "Unknown track",
        artist: String = "Unknown artist", duration: TimeInterval = 0, url: URL? = nil
    ) -> CatalogTrack {
        let item = player.catalog.metadata.knownTrack(for: uri)
        return CatalogTrack(
            id: id, uri: uri, title: item?.title ?? title, artist: item?.artist ?? artist,
            album: item?.album ?? "", duration: item?.duration ?? duration,
            artworkURL: item?.artworkURL ?? url, addedAt: nil, artists: item?.artists ?? [],
            albumItem: item?.albumItem)
    }

    static func panel(_ player: PlaybackStore) -> DesktopPanel {
        let lookup = player.catalog.metadata
        let context = player.semantic.playbackContextURI.flatMap { lookup.knownItem(for: $0) }
        let queue = player.queueNextEntries.map { track(player, id: $0.id, uri: $0.uri) }
        var headings: [String: String] = [:]
        for row in player.queueNextEntries {
            if row.provider.contains("queue") {
                headings[row.id] = "Next in queue"
            } else if row.provider.contains("autoplay") {
                headings[row.id] = "Recommended"
            }
        }
        let history = player.history.map { entry in
            let item = lookup.knownTrack(for: entry.uri)
            return DesktopPanel.History(
                id: entry.id, uri: entry.uri, title: item?.title ?? entry.title,
                artist: item?.artist ?? entry.artist, artists: item?.artists ?? [],
                duration: item?.duration ?? 0, artworkURL: item?.artworkURL ?? entry.artworkURL,
                playedAt: entry.playedAt.formatted(date: .abbreviated, time: .shortened))
        }
        let active = player.activeRemoteDevice ?? player.connectDevices.first(where: \.isActive)
        let ready = active == nil ? player.defaultLocalPlaybackDevice : nil
        var devices = player.connectDevices
        if let display = active ?? ready, !devices.contains(where: { $0.id == display.id }) {
            devices.insert(display, at: 0)
        }
        return DesktopPanel(
            version: player.queueInspectorOrderingVersion, queue: queue, queueHeadings: headings, history: history,
            devices: devices.map { device in
                let local = device.id == player.localDeviceID
                return DesktopDevice(
                    id: device.id, name: local ? "This computer" : device.name, kind: device.type.lowercased(),
                    active: device.id == active?.id, local: local, ready: device.id == ready?.id)
            }, context: context)
    }
}
