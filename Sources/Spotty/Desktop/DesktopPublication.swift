import Foundation
import Observation

/// One subscription per independent stream of facts. Dropping a watch retires
/// the next callback too, even if Observation already scheduled it.
@MainActor
final class DesktopWatch {
    private let update: @MainActor () -> Void

    init(_ update: @escaping @MainActor () -> Void) {
        self.update = update
        read()
    }

    private func read() {
        withObservationTracking {
            update()
        } onChange: { [weak self] in
            // Notifications fire before the store has applied the change.
            Task { @MainActor [weak self] in self?.read() }
        }
    }
}

@MainActor
final class DesktopPublication {
    let output: DesktopOutput
    private var pending: [String: Task<Void, Never>] = [:]

    init(output: DesktopOutput) { self.output = output }

    func cancel(_ stream: String) {
        pending.removeValue(forKey: stream)?.cancel()
    }

    func reset() {
        for task in pending.values { task.cancel() }
        pending.removeAll()
    }

    func send<Value: Encodable & Sendable>(_ value: Value, as type: String, account: UInt64) {
        let event = DesktopEnvelope(account: account, type: type, data: value)
        deliver(try? event.encoded())
    }

    /// Large, immutable catalog values can be encoded off the main thread.
    /// Recheck cancellation after suspension. A replacement owns the stream.
    func replace<Value: Encodable & Sendable>(
        _ value: Value, as type: String, account: UInt64, stream: String? = nil
    ) {
        let key = stream ?? type
        let event = DesktopEnvelope(account: account, type: type, data: value)
        replace(key) { await Self.encode(event) }
    }

    @discardableResult
    func replace(_ key: String, encoding: @escaping @Sendable () async -> Data?) -> Task<Void, Never> {
        cancel(key)
        let task = Task { [weak self] in
            let data = await encoding()
            guard !Task.isCancelled, let self else { return }
            pending.removeValue(forKey: key)
            deliver(data)
        }
        pending[key] = task
        return task
    }

    @concurrent
    private static func encode<Value>(_ event: DesktopEnvelope<Value>) async -> Data? {
        guard !Task.isCancelled else { return nil }
        return try? event.encoded()
    }

    private func deliver(_ data: Data?) {
        guard let data, output.publish(data) else {
            // Do not log user-provided content, account state, or protocol bytes.
            SpottyLog.ui.error("Desktop publication could not be displayed")
            return
        }
    }
}
