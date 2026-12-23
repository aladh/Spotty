import Foundation
import SpottyRuntimeContracts

@MainActor
final class DesktopArtwork {
    private let output: DesktopOutput
    private var work: [UInt64: Task<Void, Never>] = [:]

    init(output: DesktopOutput) { self.output = output }

    func reset() {
        for task in work.values { task.cancel() }
        work.removeAll()
    }

    func request(_ request: DesktopRequest, player: PlaybackStore) -> Bool {
        let command = request.command
        guard let key = command.key, work[key] == nil, work.count < 6,
            let url = command.url, let size = command.size, [112, 512, 1024].contains(size)
        else { return false }
        let target = ArtworkRequest(url: url, maximumPixelDimension: size, accountEpoch: request.account)
        let provider = player.artworkProvider
        work[key] = Task { [weak self, weak player] in
            let asset = try? await provider.artwork(for: target)
            guard !Task.isCancelled, let self, player?.accountEpoch == request.account else { return }
            work.removeValue(forKey: key)
            output.artwork(request.account, key, asset)
        }
        return true
    }
}
