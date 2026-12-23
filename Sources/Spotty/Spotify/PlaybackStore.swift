import Foundation
import Observation
import SpottyDomain
import SpottyRuntimeContracts
import SpottySessionRuntime

typealias CurrentTrackIndicator = SpottySessionRuntime.CurrentTrackIndicator
typealias CatalogPlaybackAvailability = SpottySessionRuntime.CatalogPlaybackAvailability
typealias PlaybackSemanticProjection = SpottySessionRuntime.PlaybackSemanticProjection

/// MainActor owns observation and native interaction. Playback/account authority and all command
/// effects live in PlaybackSessionRuntime on its dedicated transition executor.
@MainActor
@Observable
final class PlaybackStore {
    typealias Phase = PlaybackSessionPhase

    @ObservationIgnored let runtime: PlaybackSessionRuntime
    private(set) var semantic = RuntimePresentation.initial.semantic
    private(set) var timeline = PlaybackTiming(anchoredAt: .distantPast)
    private(set) var playbackDuration: TimeInterval = 0
    private(set) var presentedQueueEntries: [QueueEntry] = []
    private(set) var presentedDevices: [ConnectDevice] = []
    private(set) var presentedLocalDeviceID: String?
    private(set) var presentedDefaultLocalDevice: ConnectDevice?
    private(set) var presentedCommandRoute = RuntimePresentation.initial.commandRoute
    private(set) var currentTrackIndicator = CurrentTrackIndicator()
    private(set) var playingContextURI: String?
    private(set) var catalogPlaybackAvailability = RuntimePresentation.initial.catalogPlaybackAvailability
    private(set) var requiresReauthentication = false
    private(set) var accountEpoch: UInt64 = 1
    private(set) var engineGeneration: UInt64 = 0
    private(set) var queueInspectorOrderingVersion: UInt64 = 0
    private(set) var isTearingDown = false
    private(set) var allowsCommands = true
    let thisDeviceName = "This Mac"
    let catalog: CatalogStore
    private(set) var history: [HistoryEntry] = []
    @ObservationIgnored let feedback: TransientFeedbackPresenter
    @ObservationIgnored let artworkProvider: any ArtworkProviding
    @ObservationIgnored let catalogSession: CatalogSessionAvailability
    @ObservationIgnored private var subscription: Task<Void, Never>?
    @ObservationIgnored private var lastRevision: UInt64 = 0
    @ObservationIgnored private var lastFeedbackRevision: UInt64 = 0
    @ObservationIgnored private var isApplying = false
    @ObservationIgnored private var lastMetadata: [CatalogTrack] = []
    @ObservationIgnored private var lastCatalogInputRevision: UInt64?
    @ObservationIgnored private var lastCatalogInputEpoch: UInt64?

    @ObservationIgnored private(set) var catalogLoadTask: Task<Void, Never>?

    deinit {
        subscription?.cancel()
        catalogLoadTask?.cancel()
    }

    init(environment: PlaybackEnvironment, feedback: TransientFeedbackPresenter) {
        self.feedback = feedback
        artworkProvider = environment.artwork
        runtime = SessionRuntimeActor.sync { PlaybackSessionRuntime(environment: environment) }
        let session = CatalogSessionAvailability(accountEpoch: 1, isAvailable: false)
        catalogSession = session
        catalog = CatalogStore(
            provider: environment.catalog, playlistMutations: environment.playlistMutations, session: session,
            clock: environment.clock, feedback: feedback)
        let runtime = self.runtime
        apply(SessionRuntimeActor.sync { runtime.presentation() })
        installPresentationSubscription()
    }

    /// A bounded synchronous mailbox entrance is retained for local admission and deterministic
    /// scenarios. Every operation runs off MainActor and returns before any I/O worker settles.
    @discardableResult
    func withRuntime<Value: Sendable>(
        _ operation: @SessionRuntimeActor (PlaybackSessionRuntime) -> Value
    ) -> Value {
        synchronizeCatalogMetadata()
        let runtime = runtime
        let result = SessionRuntimeActor.sync {
            let result = operation(runtime)
            runtime.publish()
            return result
        }
        apply(SessionRuntimeActor.sync { runtime.presentation() })
        return result
    }

    /// A rendered action belongs to the account/lifetime the desktop displayed. The runtime can
    /// advance before MainActor consumes its next snapshot, so validate that stamp at admission.
    private func performRuntimeCommand(
        checksPlaybackLifetime: Bool = true,
        reportsStale: Bool = true,
        _ operation: @SessionRuntimeActor (PlaybackSessionRuntime) -> Void
    ) {
        let epoch = accountEpoch
        let generation = engineGeneration
        let route = commandRoute
        synchronizeCatalogMetadata()
        let runtime = runtime
        // Capture the immediate presentation in the same transition as admission.
        // A local pause can start a position refresh. Its result belongs to the
        // subscription and must not replace the command's synchronous snapshot.
        let (accepted, presentation) = SessionRuntimeActor.sync {
            let accepted =
                runtime.accountEpoch == epoch
                && (!checksPlaybackLifetime
                    || (runtime.engineGeneration == generation && runtime.commandRoute == route))
            if accepted {
                operation(runtime)
                runtime.publish()
            }
            return (accepted, runtime.presentation())
        }
        apply(presentation)
        if !accepted, reportsStale {
            feedback.informational("The playback session changed. Try again.")
        }
    }

    private func synchronizeCatalogMetadata() {
        guard !isApplying, catalogSession.snapshot.isAvailable else { return }
        let snapshot = catalog.metadata.browsingMetadata
        guard snapshot.revision != lastCatalogInputRevision || snapshot.accountEpoch != lastCatalogInputEpoch else {
            return
        }
        let runtime = runtime
        if SessionRuntimeActor.sync({ runtime.acceptCatalogMetadata(snapshot) }) {
            lastCatalogInputRevision = snapshot.revision
            lastCatalogInputEpoch = snapshot.accountEpoch
        }
    }

    private func installPresentationSubscription() {
        if subscription == nil {
            let runtime = runtime
            let stream = SessionRuntimeActor.sync { runtime.presentations() }
            subscription = Task { [weak self] in
                for await value in stream {
                    guard !Task.isCancelled, let self else { return }
                    self.apply(value)
                }
            }
        }
    }

    func startLifetimeEffectsIfNeeded() {
        guard allowsCommands else { return }
        installPresentationSubscription()
        withRuntime { $0.startLifetimeEffectsIfNeeded() }
    }

    private func apply(_ value: RuntimePresentation) {
        guard value.revision >= lastRevision else { return }
        isApplying = true
        defer { isApplying = false }
        lastRevision = value.revision
        let changedAccount = accountEpoch != value.accountEpoch
        accountEpoch = value.accountEpoch
        let changedCatalogSession = catalogSession.snapshot != value.catalogSession
        catalogSession.apply(value.catalogSession)
        if changedAccount {
            catalog.reset()
            history = []
            lastMetadata = []
            lastCatalogInputRevision = nil
            lastCatalogInputEpoch = nil
        }
        if semantic != value.semantic { semantic = value.semantic }
        if timeline != value.timeline { timeline = value.timeline }
        if playbackDuration != value.timeline.duration { playbackDuration = value.timeline.duration }
        if engineGeneration != value.engineGeneration { engineGeneration = value.engineGeneration }
        if queueInspectorOrderingVersion != value.queueInspectorOrderingVersion {
            queueInspectorOrderingVersion = value.queueInspectorOrderingVersion
        }
        if requiresReauthentication != value.requiresReauthentication {
            requiresReauthentication = value.requiresReauthentication
        }
        if isTearingDown != value.isTearingDown { isTearingDown = value.isTearingDown }
        if allowsCommands != value.allowsCommands { allowsCommands = value.allowsCommands }
        if presentedQueueEntries != value.queueEntries { presentedQueueEntries = value.queueEntries }
        if presentedDevices != value.devices { presentedDevices = value.devices }
        if presentedLocalDeviceID != value.localDeviceID { presentedLocalDeviceID = value.localDeviceID }
        if presentedDefaultLocalDevice != value.defaultLocalDevice {
            presentedDefaultLocalDevice = value.defaultLocalDevice
        }
        if presentedCommandRoute != value.commandRoute { presentedCommandRoute = value.commandRoute }
        if currentTrackIndicator != value.currentTrackIndicator { currentTrackIndicator = value.currentTrackIndicator }
        if catalogPlaybackAvailability != value.catalogPlaybackAvailability {
            catalogPlaybackAvailability = value.catalogPlaybackAvailability
        }
        if playingContextURI != value.playingContextURI { playingContextURI = value.playingContextURI }
        if history != value.history { history = value.history }
        if value.catalogSession.isAvailable, lastMetadata != value.metadata {
            lastMetadata = value.metadata
            catalog.metadata.replaceTracks(value.metadata, from: .playback)
        }
        if let message = value.feedback, message.revision > lastFeedbackRevision {
            lastFeedbackRevision = message.revision
            switch message.kind {
            case .success: feedback.success(message.text)
            case .informational: feedback.informational(message.text)
            case .failure: feedback.failure(message.text)
            case .dismiss: feedback.dismiss()
            }
        }
        if changedCatalogSession {
            catalogLoadTask?.cancel()
            catalogLoadTask = nil
            if value.catalogSession.isAvailable {
                // Browsing work belongs to the desktop. The runtime only publishes readiness;
                // it never awaits UI work or retains a callback into this client.
                let session = value.catalogSession
                catalogLoadTask = Task { [weak self, catalog] in
                    guard !Task.isCancelled, self?.catalogSession.snapshot == session else { return }
                    await catalog.homeLibrary.load()
                    guard !Task.isCancelled else { return }
                    self?.synchronizeCatalogMetadata()
                }
            }
        }
    }

    func restore() async {
        startLifetimeEffectsIfNeeded()
        let epoch = accountEpoch
        _ = await runtime.restore(expectedAccountEpoch: epoch)
        withRuntime { _ in }
    }

    func connect() { performRuntimeCommand(checksPlaybackLifetime: false) { $0.connect() } }
    func reauthorize() { performRuntimeCommand(checksPlaybackLifetime: false) { $0.reauthorize() } }
    func cancelConnect() { performRuntimeCommand(checksPlaybackLifetime: false) { $0.cancelConnect() } }
    func logout() async {
        let epoch = accountEpoch
        _ = await runtime.logout(expectedAccountEpoch: epoch)
        withRuntime { _ in }
    }
    func shutdownForTermination() async {
        catalogLoadTask?.cancel()
        await runtime.shutdownForTermination()
        withRuntime { _ in }
        subscription?.cancel()
        subscription = nil
    }

    func play(uri: String) { performRuntimeCommand { $0.play(uri: uri) } }
    func play(track: CatalogTrack) { performRuntimeCommand { $0.play(track: track) } }
    func activateTrack(_ track: CatalogTrack, isPlayable: Bool = true) {
        performRuntimeCommand { $0.activateTrack(track, isPlayable: isPlayable) }
    }
    func playPlaylist(_ item: CatalogItem) {
        let contents = catalog.playlistStore.playbackContents
        performRuntimeCommand { $0.playPlaylist(item, contents: contents) }
    }
    func activateItem(_ item: CatalogItem) {
        let contents = catalog.playlistStore.playbackContents
        performRuntimeCommand { $0.activateItem(item, contents: contents) }
    }
    func togglePlayback() { performRuntimeCommand { $0.togglePlayback() } }
    func next() { performRuntimeCommand { $0.next() } }
    func previous() { performRuntimeCommand { $0.previous() } }
    func seek(to fraction: Double) { performRuntimeCommand { $0.seek(to: fraction) } }
    func toggleShuffle() { performRuntimeCommand { $0.toggleShuffle() } }
    func cycleRepeat() { performRuntimeCommand { $0.cycleRepeat() } }
    func transferPlayback(to device: ConnectDevice) { performRuntimeCommand { $0.transferPlayback(to: device) } }
    func addToQueue(uris: [String]) { performRuntimeCommand { $0.addToQueue(uris: uris) } }
    func removeUpcomingQueueOccurrences(selectedIDs: Set<String>) {
        performRuntimeCommand { $0.removeUpcomingQueueOccurrences(selectedIDs: selectedIDs) }
    }
    func canRemoveUpcomingQueue(selectedIDs: Set<String>) -> Bool {
        let runtime = runtime
        return SessionRuntimeActor.sync { runtime.canRemoveUpcomingQueue(selectedIDs: selectedIDs) }
    }
    func refreshQueue() {
        performRuntimeCommand(checksPlaybackLifetime: false, reportsStale: false) { $0.refreshQueue() }
    }
    func refreshQueueSnapshot() {
        performRuntimeCommand(checksPlaybackLifetime: false, reportsStale: false) { $0.refreshQueueSnapshot() }
    }
    func cancelQueueRefresh() {
        performRuntimeCommand(checksPlaybackLifetime: false, reportsStale: false) { $0.cancelQueueRefresh() }
    }
    func refreshPosition() {
        performRuntimeCommand(checksPlaybackLifetime: false, reportsStale: false) { $0.refreshPosition() }
    }
    func dismissPlaybackNotice(id: UUID) {
        performRuntimeCommand(checksPlaybackLifetime: false) { $0.dismissPlaybackNotice(id: id) }
    }
}
