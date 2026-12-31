import Observation

typealias Transform<State> = @MainActor (inout State) -> Void
typealias Versions = [String: Int32]

struct Answer<State: Sendable>: Sendable {
    let version: Int32
    let apply: Transform<State>
}

struct Reading<State: Sendable> {
    let key: String
    let parts: [String]
    let fetch: @MainActor () async throws -> Answer<State>
}

struct Change<State: Sendable> {
    let parts: [String]?
    let apply: Transform<State>
    let send: @MainActor (State, Int32) async throws -> Transform<State>
}

@MainActor
struct Area<State: Sendable> {
    let partsPure: (State) -> [String]
    let isSamePure: (State, State, String) -> Bool
    let base: () -> [String]
    let readings: ([String]) -> [Reading<State>]
    let onSettled: (State, Versions) -> Void
    let onFailure: (any Error) -> Void
    let onMistake: () -> Void
}

struct News {
    let version: Int32
    let isNamed: @MainActor (String) -> Bool
}

@MainActor @Observable
final class Ledger<State: Sendable> {
    private struct Entry {
        let change: Change<State>
        let done: CheckedContinuation<Void, any Error>
    }

    private(set) var shown: State
    var area: Area<State>?
    private var settled: State
    private var entries: [Entry] = []
    private var sending: Task<Void, Never>?
    private var inFlight: Task<Void, any Error>?
    private var refreshing: Task<Void, any Error>?
    private var versions: Versions
    private var newest: Int32
    private var held: [News] = []
    private var touched: Set<String> = []
    private var readsStarted: Int32 = 0
    private var latestReads: [String: Int32] = [:]
    private var lowerAnswers: [String: Int32] = [:]

    private let eventsHeldMax = 1000
    private let lowerAnswersMax: Int32 = 5
    private let readsMax = 50

    init(_ state: State, _ versions: Versions = [:]) {
        shown = state
        settled = state
        self.versions = versions
        newest = versions.values.max() ?? 0
    }

    func change(_ change: Change<State>) async throws {
        guard entries.count < Limits.unsavedChanges else {
            throw ApiFailure.refused("Too many unsaved changes. Please wait a moment.")
        }
        try await withCheckedThrowingContinuation { done in
            entries.append(Entry(change: change, done: done))
            change.apply(&shown)
            if sending == nil { sending = Task { await sendAll() } }
        }
    }

    func read(
        _ reading: Reading<State>, onFailure: @escaping @MainActor (any Error) -> Void
    ) async {
        readsStarted += 1
        let ticket = readsStarted
        latestReads[reading.key] = ticket
        do {
            for _ in 0..<readsMax {
                await sending?.value
                guard latestReads[reading.key] == ticket else { return }
                if try await take(reading, ticket) { break }
            }
        } catch {
            if latestReads[reading.key] == ticket { onFailure(error) }
            return
        }
        refreshSoon()
    }

    func want(_ parts: [String]) {
        touched.formUnion(parts)
        refreshSoon()
    }

    func readAgain() {
        touch(nil)
        refreshSoon()
    }

    func settleDown() async {
        await sending?.value
        _ = await refreshing?.result
    }

    func hear(_ news: News) {
        guard inFlight == nil else {
            if held.count >= eventsHeldMax { held.removeFirst() }
            held.append(news)
            return
        }
        versions = heardPure(versions, news)
        newest = max(newest, news.version)
        refreshSoon()
    }
}

extension Ledger {
    private func sendAll() async {
        while let entry = entries.first {
            do {
                try await catchUp()
                let work = Task {
                    defer { inFlight = nil }
                    try await send(entry.change)
                }
                inFlight = work
                try await work.value
            } catch {
                drop(error)
                break
            }
            release()
            entry.done.resume()
        }
        sending = nil
        refreshSoon()
    }

    private func send(_ change: Change<State>) async throws {
        let version = (versions.values.min() ?? newest) + 1
        let confirm = try await change.send(settled, version)
        entries.removeFirst()
        let known = Set(partsPure(settled))
        settle {
            change.apply(&$0)
            confirm(&$0)
        }
        let current = partsPure(settled).filter { versions[$0] != nil || !known.contains($0) }
        versions = Dictionary(uniqueKeysWithValues: current.map { ($0, version) })
        newest = version
        touch(change.parts)
        area?.onSettled(settled, versions)
    }

    private func drop(_ failure: any Error) {
        let dropped = entries
        entries = []
        refreshShown()
        touch(nil)
        release()
        for entry in dropped { entry.done.resume(throwing: failure) }
    }

    private func release() {
        let news = held
        held = []
        for item in news { hear(item) }
    }

    private func touch(_ parts: [String]?) {
        let loaded = partsPure(settled)
        let named = parts.map { $0.filter(loaded.contains) }
        touched.formUnion(named ?? loaded + (area?.base() ?? []))
    }

    private func due() -> [String] {
        let isSending = !entries.isEmpty
        if isSending && versions.isEmpty { return area?.base() ?? [] }
        let behind = Set(versions.filter { $0.value < newest }.keys)
        return (isSending ? behind : behind.union(touched)).sorted()
    }

    private func catchUp() async throws {
        for _ in 0..<readsMax where !due().isEmpty {
            try await refresh().value
        }
    }

    private func refreshSoon() {
        guard refreshing == nil, entries.isEmpty, !due().isEmpty else { return }
        let work = refresh()
        Task {
            if case .failure(let failure) = await work.result { area?.onFailure(failure) }
        }
    }

    private func refresh() -> Task<Void, any Error> {
        if let refreshing { return refreshing }
        let work = Task {
            defer { refreshing = nil }
            try await readDue()
        }
        refreshing = work
        return work
    }

    private func readDue() async throws {
        for _ in 0..<readsMax {
            let parts = due()
            guard let area, !parts.isEmpty else { return }
            for reading in area.readings(parts) { _ = try await take(reading, nil) }
        }
    }

    private func take(_ reading: Reading<State>, _ ticket: Int32?) async throws -> Bool {
        let newestBefore = newest
        let answer = try await reading.fetch()
        while let inFlight { _ = await inFlight.result }
        if let ticket, latestReads[reading.key] != ticket { return true }
        if answer.version < newest {
            guard answer.version < newestBefore else { return false }
            lowerAnswers[reading.key, default: 0] += 1
            guard lowerAnswers[reading.key, default: 0] >= lowerAnswersMax else { return false }
            versions = versions.mapValues { _ in -1 }
        }
        lowerAnswers[reading.key] = nil
        accept(reading.parts, answer)
        return true
    }

    private func accept(_ parts: [String], _ answer: Answer<State>) {
        let before = settled
        let compared = parts.filter { versions[$0] == answer.version }
        settle(answer.apply)
        let loaded = Set(partsPure(settled))
        for part in parts where loaded.contains(part) { versions[part] = answer.version }
        newest = answer.version
        touched.subtract(parts)
        area?.onSettled(settled, versions)
        guard let area else { return }
        let isSame = compared.allSatisfy {
            !loaded.contains($0) || area.isSamePure(before, settled, $0)
        }
        if !isSame { area.onMistake() }
    }

    private func settle(_ apply: Transform<State>) {
        let before = Set(partsPure(settled))
        apply(&settled)
        let kept = Set(partsPure(settled))
        versions = versions.filter { kept.contains($0.key) }
        touched.subtract(before.subtracting(kept))
        refreshShown()
    }

    private func partsPure(_ state: State) -> [String] {
        area?.partsPure(state) ?? []
    }

    private func refreshShown() {
        var next = settled
        for entry in entries { entry.change.apply(&next) }
        shown = next
    }
}

@MainActor
private func heardPure(_ versions: Versions, _ news: News) -> Versions {
    var next = versions
    for (part, version) in versions where version + 1 == news.version && !news.isNamed(part) {
        next[part] = news.version
    }
    return next
}
