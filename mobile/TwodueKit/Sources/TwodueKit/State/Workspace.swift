import Foundation
import Observation

@MainActor @Observable
public final class Notices {
    public private(set) var message: String?

    public func show(_ message: String) {
        precondition(!message.isEmpty)
        self.message = message
    }

    public func dismiss() {
        message = nil
    }
}

@MainActor
final class Workspace {
    let api: ApiClient
    let notices: Notices
    let time: any TimeSource
    private let records: any RecordStore
    private var isOpen = true
    private var lastUnsavedId: RecordId = 0
    var onChangeRefused: @MainActor () -> Void = {}

    init(api: ApiClient, notices: Notices, time: any TimeSource, records: any RecordStore) {
        self.api = api
        self.notices = notices
        self.time = time
        self.records = records
    }

    func close() {
        isOpen = false
    }

    func nextUnsavedId() -> RecordId {
        lastUnsavedId -= 1
        return lastUnsavedId
    }

    func load<Value: Decodable>(_ name: String, _ type: Value.Type) -> Value? {
        guard let data = records.load(name) else { return nil }
        return try? JSONDecoder().decode(type, from: data)
    }

    func save(_ name: String, _ value: some Encodable) {
        guard isOpen, let data = try? JSONEncoder().encode(value) else { return }
        records.save(name, data)
    }

    @discardableResult
    func attempt(
        orElse recover: @MainActor () async -> Void = {},
        _ action: @MainActor () async throws -> Void
    ) async -> Bool {
        guard api.reachability.isOnline else {
            notices.show("You are offline. Changes can be made once you are connected again.")
            onChangeRefused()
            return false
        }
        do {
            try await action()
            return true
        } catch {
            guard isOpen else { return false }
            notices.show(failureMessagePure(error))
            await recover()
            return false
        }
    }
}
