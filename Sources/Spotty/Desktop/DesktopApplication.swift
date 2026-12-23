import Foundation
import SpottyRuntimeContracts

/// The only native boundary. Load the bundled renderer by absolute path.
/// Do not honor a search path, CLI argument, or a configured library URL.
@MainActor
struct DesktopApplication {
    typealias Dispatch = @convention(c) (UnsafePointer<UInt8>?, Int) -> Bool
    typealias Run = @convention(c) (Dispatch) -> Int32
    typealias Publish = @convention(c) (UnsafePointer<UInt8>?, Int) -> Bool
    typealias Artwork = @convention(c) (UInt64, UInt64, UInt32, UInt32, UInt32, UnsafePointer<UInt8>?, Int) -> Void
    typealias Shutdown = @convention(c) () -> Void

    private static var active: DesktopHost?
    private let run: Run
    let output: DesktopOutput

    init?() {
        guard let directory = Bundle.main.privateFrameworksURL,
            let handle = dlopen(directory.appendingPathComponent("libspotty_desktop.dylib").path, RTLD_NOW | RTLD_LOCAL)
        else { return nil }
        // Keep the handle open for the lifetime of the process. Native menu
        // and window resources can outlive the main event loop.
        guard let launch = dlsym(handle, "spotty_run"),
            let events = dlsym(handle, "spotty_publish"),
            let images = dlsym(handle, "spotty_artwork"),
            let finish = dlsym(handle, "spotty_did_shutdown")
        else {
            dlclose(handle)
            return nil
        }
        run = unsafeBitCast(launch, to: Run.self)
        let publish = unsafeBitCast(events, to: Publish.self)
        let artwork = unsafeBitCast(images, to: Artwork.self)
        let shutdown = unsafeBitCast(finish, to: Shutdown.self)
        output = DesktopOutput(
            publish: { data in
                data.withUnsafeBytes { publish($0.bindMemory(to: UInt8.self).baseAddress, $0.count) }
            },
            artwork: { account, key, asset in
                guard let asset, (1...1024).contains(asset.pixelWidth), (1...1024).contains(asset.pixelHeight),
                    asset.byteCount == 4 * asset.pixelWidth * asset.pixelHeight
                else {
                    artwork(account, key, 0, 0, 0, nil, 0)
                    return
                }
                let rgb = Self.rgb(asset.tint)
                asset.rgbaPixels.withUnsafeBytes { bytes in
                    artwork(
                        account, key, UInt32(asset.pixelWidth), UInt32(asset.pixelHeight), rgb,
                        bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count)
                }
            }, shutdown: { shutdown() })
    }

    func launch(_ host: DesktopHost) -> Bool {
        Self.active = host
        defer { Self.active = nil }
        return run { pointer, count in
            guard let pointer, (1...(16 * 1024 * 1024)).contains(count),
                let request = DesktopRequest.read(Data(bytes: pointer, count: count))
            else { return false }
            // Rune dispatches UI callbacks synchronously from the main loop.
            return MainActor.assumeIsolated { DesktopApplication.active?.handle(request) ?? false }
        } == 0
    }

    nonisolated static func rgb(_ tint: ArtworkTint?) -> UInt32 {
        guard let tint, (0...1).contains(tint.hue), (0...1).contains(tint.saturation),
            (0...1).contains(tint.brightness)
        else { return 0x27272b }
        func channel(_ offset: Double) -> UInt32 {
            let hue = (offset + 6 * tint.hue).truncatingRemainder(dividingBy: 6)
            let strength = max(0, min(hue, 4 - hue, 1))
            return UInt32((255 * tint.brightness * (1 - tint.saturation * strength)).rounded())
        }
        return (channel(5) << 16) | (channel(3) << 8) | channel(1)
    }
}
