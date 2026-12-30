import Observation

typealias Transform<State> = @MainActor (inout State) -> Void

@MainActor @Observable
final class Ledger<State: Sendable> {
    private struct Entry {
        let number: Int32
        let apply: Transform<State>
    }

    private(set) var shown: State
    private var settled: State
    private var entries: [Entry] = []
    private var changesStarted: Int32 = 0
    private var readsStarted: Int32 = 0
    private var latestReads: [String: Int32] = [:]
    private var postponed: [String: @MainActor () async -> Void] = [:]
    private var lastChange: Task<Void, Never>?

    private let readAttemptsMax = 5

    init(_ state: State) {
        shown = state
        settled = state
    }

    func replace(_ state: State) {
        settled = state
        refreshShown()
    }

    func change(
        apply: @escaping Transform<State>,
        send: @escaping @MainActor (State) async throws -> Transform<State>
    ) async throws {
        guard entries.count < Limits.unsavedChanges else {
            throw ApiFailure.refused("Too many unsaved changes. Please wait a moment.")
        }
        changesStarted += 1
        let entry = Entry(number: changesStarted, apply: apply)
        entries.append(entry)
        apply(&shown)
        let previous = lastChange
        let work = Task {
            await previous?.value
            defer { finish(entry) }
            let confirm = try await send(settled)
            apply(&settled)
            confirm(&settled)
        }
        lastChange = Task { _ = await work.result }
        try await work.value
    }

    func read<Value: Sendable>(
        _ key: String,
        fetch: @escaping @MainActor () async throws -> Value,
        apply: @escaping @MainActor (inout State, Value) -> Void,
        onFailure: @escaping @MainActor (any Error) -> Void
    ) async {
        readsStarted += 1
        let ticket = readsStarted
        latestReads[key] = ticket
        for _ in 0..<readAttemptsMax {
            if !entries.isEmpty {
                postponed[key] = { [weak self] in
                    await self?.read(key, fetch: fetch, apply: apply, onFailure: onFailure)
                }
                return
            }
            let changesBefore = changesStarted
            do {
                let value = try await fetch()
                guard latestReads[key] == ticket else { return }
                if changesStarted != changesBefore { continue }
                apply(&settled, value)
                refreshShown()
            } catch {
                if latestReads[key] == ticket { onFailure(error) }
            }
            return
        }
    }

    private func finish(_ entry: Entry) {
        entries.removeAll { $0.number == entry.number }
        refreshShown()
        guard entries.isEmpty else { return }
        let resumed = postponed.sorted { $0.key < $1.key }
        postponed = [:]
        for (_, resume) in resumed {
            Task { await resume() }
        }
    }

    private func refreshShown() {
        var next = settled
        for entry in entries { entry.apply(&next) }
        shown = next
    }
}
