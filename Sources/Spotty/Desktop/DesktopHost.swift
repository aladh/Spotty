import Foundation
import SpottyDomain

/// Rune owns the scene. This adapter owns subscriptions to existing application
/// services and admits commands on the same actor as the stores.
@MainActor
final class DesktopHost {
    private let player: PlaybackStore
    private let publication: DesktopPublication
    private let catalog: DesktopCatalog
    private let artwork: DesktopArtwork
    private let canUpdate: @MainActor () -> Bool
    private let checkUpdates: @MainActor () -> Void
    private let start: @MainActor () -> Void
    private let stop: @MainActor () -> Void
    private var watches: [DesktopWatch] = []
    private var session: CatalogSessionSnapshot?
    private var identity: DesktopPlayerIdentity?
    private var token: UInt64 = 0
    private var restoring = true
    private var closing = false
    private var inspecting = false
    private var refresh: Refresh?

    init(
        player: PlaybackStore, output: DesktopOutput,
        canUpdate: @escaping @MainActor () -> Bool = { false },
        checkUpdates: @escaping @MainActor () -> Void = {},
        start: @escaping @MainActor () -> Void = {}, stop: @escaping @MainActor () -> Void = {}
    ) {
        self.player = player
        publication = DesktopPublication(output: output)
        catalog = DesktopCatalog(player: player, publication: publication)
        artwork = DesktopArtwork(output: output)
        self.canUpdate = canUpdate
        self.checkUpdates = checkUpdates
        self.start = start
        self.stop = stop
    }

    func handle(_ request: DesktopRequest) -> Bool {
        guard !closing else { return false }
        switch request.command.op {
        case .restore where watches.isEmpty: restore()
        case .shutdown: shutdown()
        case .update where canUpdate(): checkUpdates()
        case .artwork where player.accountEpoch == request.account:
            return artwork.request(request, player: player)
        default:
            let live = player.catalogSession.snapshot
            guard request.belongs(to: live), !player.isTearingDown else { return false }
            switch request.command.op {
            case .connect where !restoring: CatalogPlaybackAccess(player: player).connect()
            case .cancel: player.cancelConnect()
            case .logout where player.phase != .signedOut:
                Task { [weak self] in
                    guard let self, !closing, player.accountEpoch == request.account else { return }
                    await player.logout()
                }
            case .inspect:
                inspecting = request.command.open == true
                refreshIfNeeded()
            case .load where live.isAvailable: return catalog.load(request)
            case .loadAlbum where live.isAvailable: return catalog.loadAlbum(request)
            case .retryLibrary where live.isAvailable: catalog.retryLibrary()
            default:
                guard request.player == token, identity == DesktopPlayerIdentity(player) else { return false }
                return DesktopActions(player: player, catalog: catalog).perform(request)
            }
        }
        return true
    }

    private func restore() {
        start()
        watches = [
            DesktopWatch { [weak self] in self?.publishSession() },
            DesktopWatch { [weak self] in self?.publishPlayer() },
            DesktopWatch { [weak self] in self?.publishTime() },
            DesktopWatch { [weak self] in self?.publishPanel() },
            DesktopWatch { [weak self] in self?.publishLibrary() },
            DesktopWatch { [weak self] in self?.refreshIfNeeded() },
        ]
        Task { [weak self] in
            guard let self, !closing else { return }
            await player.restore()
            guard !closing else { return }
            restoring = false
            publishSession()
        }
    }

    private func shutdown() {
        closing = true
        watches.removeAll()
        stop()
        catalog.reset()
        artwork.reset()
        publication.reset()
        Task { [player, output = publication.output] in
            await player.shutdownForTermination()
            output.shutdown()
        }
    }

    // Observation makes no ordering guarantee between subscriptions. Announce
    // a new account before any of its data, whichever watch runs first.
    private func synchronize() {
        if session != player.catalogSession.snapshot { publishSession() }
    }

    private func publishSession() {
        let current = player.catalogSession.snapshot
        if current != session {
            if current.accountEpoch != session?.accountEpoch {
                inspecting = false
                artwork.reset()
            }
            catalog.reset()
            publication.reset()
            session = current
        }
        let state = DesktopPlayback.session(player, canUpdate: canUpdate(), restoring: restoring)
        publication.send(state, as: "session", account: current.accountEpoch)
    }

    private func publishPlayer() {
        synchronize()
        let next = DesktopPlayerIdentity(player)
        let changed = next != identity
        if changed {
            token &+= 1
            identity = next
        }
        let state = DesktopPlayback.player(player, token: token)
        publication.send(state, as: "player", account: player.accountEpoch)
        if changed { sendTime() }
    }

    private func publishTime() {
        synchronize()
        if identity == DesktopPlayerIdentity(player) {
            sendTime()
        } else {
            publishPlayer()
        }
    }

    private func sendTime() {
        publication.send(DesktopPlayback.clock(player, token: token), as: "clock", account: player.accountEpoch)
    }

    private func publishPanel() {
        synchronize()
        publication.replace(DesktopPlayback.panel(player), as: "panel", account: player.accountEpoch)
    }

    private func publishLibrary() {
        synchronize()
        publication.replace(DesktopPages.library(player.catalog), as: "library", account: player.accountEpoch)
    }

    private struct Refresh: Equatable {
        let uri: String
        let version: UInt64
        let engine: UInt64
    }

    private func refreshIfNeeded() {
        synchronize()
        let next = Refresh(
            uri: player.trackURI, version: player.queueInspectorOrderingVersion, engine: player.engineGeneration)
        guard player.isConnected && inspecting else {
            if refresh != nil { player.cancelQueueRefresh() }
            refresh = nil
            return
        }
        if refresh != next {
            refresh = next
            player.refreshQueue()
        }
    }
}
