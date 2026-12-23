import AppKit
import OSLog
import SpottySessionRuntime

enum AppDisplayName {
    static let fallback = "Spotty"

    static var current: String {
        resolve(info: Bundle.main.infoDictionary)
    }

    static func resolve(info: [String: Any]?) -> String {
        guard let displayName = info?["CFBundleDisplayName"] as? String,
            !displayName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        else { return fallback }
        return displayName
    }
}

/// The signed app has exactly one scene owner. The comparison harness
/// constructs its own isolated services and does not call this entry point.
@MainActor
public func runSpottyApplication() {
    NSApplication.shared.appearance = NSAppearance(named: .darkAqua)
    guard let desktop = DesktopApplication() else {
        let alert = NSAlert()
        alert.messageText = "Spotty couldn’t open its window."
        alert.informativeText = "Reinstall the complete Spotty app and try again."
        alert.runModal()
        return
    }
    let environment = PlaybackEnvironment.live(
        openAuthorizationURL: { url in await MainActor.run { NSWorkspace.shared.open(url) } },
        lifecycle: MacSystemLifecycleEvents.shared
    )
    let feedback = TransientFeedbackPresenter(clock: environment.clock)
    let player = PlaybackStore(environment: environment, feedback: feedback)
    let updater = AppUpdater()
    let media = SystemMediaControls(player: player, output: MacSystemMediaControlsOutput())
    let host = DesktopHost(
        player: player, output: desktop.output, canUpdate: { updater.canCheckForUpdates },
        checkUpdates: { updater.checkForUpdates() },
        start: {
            media.start()
            updater.start()
        }, stop: { media.stop() })
    if !desktop.launch(host) {
        SpottyLog.lifecycle.error("The native desktop failed to launch")
    }
}
