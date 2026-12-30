import Foundation
import Observation

struct RoutineBook: Codable, Sendable {
    var routines: [Routine]?
    var details: [RecordId: RoutineDetail] = [:]
    var runs: [RecordId: RoutineRun] = [:]
    var prompts: [RoutinePrompt] = []
}

struct AnalyticsKey: Hashable {
    let routineId: RecordId
    let month: Month
}

@MainActor @Observable
public final class RoutineStore {
    private static let recordName = "routines"

    public private(set) var failure: String?
    public private(set) var openRunId: RecordId?
    public private(set) var isPromptOpen = false
    public private(set) var isStarting = false
    public var openRoutineId: RecordId? {
        didSet { if let openRoutineId { Task { await readDetail(openRoutineId) } } }
    }

    public var openPath: [RecordId] {
        get { openRoutineId.map { [$0] } ?? [] }
        set { if newValue.last != openRoutineId { openRoutineId = newValue.last } }
    }

    private var analytics: [AnalyticsKey: RoutineAnalytics] = [:]
    private var acknowledged: Set<RecordId> = []
    private var timeOfDay: TimeOfDay
    private let ledger: Ledger<RoutineBook>
    private let workspace: Workspace

    init(workspace: Workspace, timeOfDay: TimeOfDay) {
        self.workspace = workspace
        self.timeOfDay = timeOfDay
        var book = workspace.load(Self.recordName, RoutineBook.self) ?? RoutineBook()
        book.prompts = []
        ledger = Ledger(book)
    }

    public var isLoaded: Bool { ledger.shown.routines != nil }
    public var routines: [Routine] { ledger.shown.routines ?? [] }
    public var openRun: RoutineRun? { openRunId.flatMap { ledger.shown.runs[$0] } }

    public var duePrompts: [RoutinePrompt] {
        ledger.shown.prompts.filter { ($0.scheduledTime ?? timeOfDay) <= timeOfDay }
    }

    var nextPromptTime: TimeOfDay? {
        ledger.shown.prompts.compactMap(\.scheduledTime).filter { $0 > timeOfDay }.min()
    }

    public func routinePure(_ id: RecordId) -> Routine? { routines.first { $0.id == id } }
    public func detailPure(_ id: RecordId) -> RoutineDetail? { ledger.shown.details[id] }
    public func runPure(_ id: RecordId) -> RoutineRun? { ledger.shown.runs[id] }
    public func analyticsPure(_ id: RecordId, _ month: Month) -> RoutineAnalytics? {
        analytics[AnalyticsKey(routineId: id, month: month)]
    }

    public func closePrompts() { isPromptOpen = false }
    public func closeRun() {
        openRunId = nil
        openPromptsIfDue()
    }

    func setTimeOfDay(_ time: TimeOfDay) {
        if time < timeOfDay { acknowledged = [] }
        timeOfDay = time
        openPromptsIfDue()
    }

    private func openPromptsIfDue() {
        let due = Set(duePrompts.map(\.routineId))
        if due.isEmpty { isPromptOpen = false }
        guard openRunId == nil, !due.isSubset(of: acknowledged) else { return }
        acknowledged.formUnion(due)
        isPromptOpen = true
    }

    private func change(
        _ apply: @escaping Transform<RoutineBook>,
        send: @escaping @MainActor (ApiClient) async throws -> Transform<RoutineBook>
    ) async -> Bool {
        let api = workspace.api
        return await workspace.attempt(orElse: refresh) {
            try await ledger.change(apply: apply) { _ in try await send(api) }
            workspace.save(Self.recordName, ledger.shown)
        }
    }
}

extension RoutineStore {
    public func refresh() async {
        failure = nil
        await read("routines", RoutineCalls.routinesPure()) { book, routines in
            let ids = Set(routines.map(\.id))
            book.routines = routines
            book.details = book.details.filter { ids.contains($0.key) }
            book.runs = book.runs.filter { ids.contains($0.key) }
        }
        closeMissing()
        if let openRoutineId { await readDetail(openRoutineId) }
        await readPrompts()
        for routine in routines.prefix(Limits.routinesWithRuns) {
            await readRun(routine.id)
        }
    }

    func readPrompts() async {
        await read("prompts", RoutineCalls.promptsPure()) { $0.prompts = $1 }
        openPromptsIfDue()
    }

    func receive(_ event: RoutineEvent) async {
        guard let id = event.data.routineId else { return }
        switch event.data.action {
        case .created, .updated, .deleted:
            await read("routines", RoutineCalls.routinesPure()) { $0.routines = $1 }
            closeMissing()
            if routinePure(id) != nil { await readDetail(id) }
            await readPrompts()
        case .runStarted, .stepCompleted:
            await readRun(id)
        case .runCompleted, .runAbandoned:
            analytics = analytics.filter { $0.key.routineId != id }
            await readRun(id)
            await readPrompts()
        }
    }

    public func readAnalytics(_ id: RecordId, _ month: Month) async {
        let key = AnalyticsKey(routineId: id, month: month)
        do {
            analytics[key] = try await workspace.api.send(
                RoutineCalls.analyticsPure(
                    routineId: id, startDate: month.firstDay, endDate: month.lastDay))
        } catch {
            if analytics[key] == nil { workspace.notices.show(failureMessagePure(error)) }
        }
    }

    private func closeMissing() {
        if let openRoutineId, routinePure(openRoutineId) == nil { self.openRoutineId = nil }
        if let openRunId, routinePure(openRunId) == nil { closeRun() }
    }

    private func readDetail(_ id: RecordId) async {
        await read("detail \(id)", RoutineCalls.routinePure(id: id)) { $0.details[id] = $1 }
    }

    private func readRun(_ id: RecordId) async {
        await read("run \(id)", RoutineCalls.activeRunPure(routineId: id)) { book, run in
            book.runs[id] = run
        }
        if openRunId == id, runPure(id) == nil { closeRun() }
    }

    private func read<Value: Decodable & Sendable>(
        _ key: String,
        _ call: ApiCall<Value>,
        apply: @escaping @MainActor (inout RoutineBook, Value) -> Void
    ) async {
        await ledger.read(key) { [workspace] in
            try await workspace.api.send(call)
        } apply: { [workspace] book, value in
            apply(&book, value)
            workspace.save(Self.recordName, book)
        } onFailure: { [weak self] error in
            self?.failure = failureMessagePure(error)
        }
    }
}

extension RoutineStore {
    public func create(_ name: String) async {
        guard let name = TextRule.routineName.acceptedPure(name) else { return }
        var created: RecordId?
        _ = await change { _ in
        } send: { api in
            let routine = try await api.send(RoutineCalls.createPure(name: name))
            created = routine.id
            return { book in
                let others = (book.routines ?? []).filter { $0.id != routine.id }
                book.routines = sortedPure(others + [routine])
            }
        }
        if let created { openRoutineId = created }
    }

    public func rename(_ routine: Routine, _ name: String) async {
        guard let name = TextRule.routineName.acceptedPure(name), name != routine.name else {
            return
        }
        _ = await change {
            $0.routines?.update(routine.id) { $0.name = name }
        } send: { api in
            _ = try await api.send(RoutineCalls.renamePure(id: routine.id, name: name))
            return {
                $0.routines = $0.routines.map(sortedPure)
                $0.details[routine.id]?.name = name
            }
        }
    }

    public func delete(_ routine: Routine) async {
        if openRoutineId == routine.id { openRoutineId = nil }
        _ = await change { book in
            book.routines?.removeAll { $0.id == routine.id }
            book.details[routine.id] = nil
            book.runs[routine.id] = nil
            book.prompts.removeAll { $0.routineId == routine.id }
        } send: { api in
            _ = try await api.send(RoutineCalls.deletePure(id: routine.id))
            return { _ in }
        }
    }

    public func addStep(_ routineId: RecordId, _ text: String, _ notes: String) async {
        guard let text = TextRule.todoText.acceptedPure(text) else { return }
        let notes = TextRule.notes.acceptedPure(notes)
        let unsaved = RoutineStep(id: workspace.nextUnsavedId(), text: text, notes: notes)
        _ = await change { book in
            book.details[routineId]?.steps.append(unsaved)
            book.routines?.update(routineId) { $0.stepCount += 1 }
        } send: { api in
            let step = try await api.send(
                RoutineCalls.createStepPure(routineId: routineId, text: text, notes: notes))
            return { $0.details[routineId]?.steps.replace(unsaved.id, with: step) }
        }
    }

    public func editStep(
        _ routineId: RecordId, _ step: RoutineStep, _ text: String, _ notes: String
    ) async {
        guard !step.isUnsaved, let text = TextRule.todoText.acceptedPure(text) else { return }
        if text != step.text {
            _ = await change {
                $0.details[routineId]?.steps.update(step.id) { $0.text = text }
            } send: { api in
                let call = RoutineCalls.setStepTextPure(
                    routineId: routineId, stepId: step.id, text: text)
                _ = try await api.send(call)
                return { _ in }
            }
        }
        await setNotes(routineId, step.id, from: step.notes, to: notes)
    }

    public func setNotes(
        _ routineId: RecordId, _ stepId: RecordId, from old: String?, to text: String
    ) async {
        let notes = TextRule.notes.acceptedPure(text)
        guard notes != old, !TextRule.notes.isTooLongPure(text) else { return }
        _ = await change { book in
            book.details[routineId]?.steps.update(stepId) { $0.notes = notes }
            book.runs[routineId]?.stepCompletions.update(stepId) { $0.stepNotes = notes }
        } send: { api in
            let call = RoutineCalls.setStepNotesPure(
                routineId: routineId, stepId: stepId, notes: notes)
            _ = try await api.send(call)
            return { _ in }
        }
    }

    public func reorderStep(_ routineId: RecordId, _ step: RoutineStep, to offset: Int) async {
        let steps = detailPure(routineId)?.steps ?? []
        guard !step.isUnsaved, let source = steps.firstIndex(where: { $0.id == step.id })
        else { return }
        let index = reorderedIndexPure(from: source, to: min(offset, steps.count))
        guard index != source else { return }
        _ = await change {
            $0.details[routineId]?.steps.reorder(step.id, to: index)
        } send: {
            let call = RoutineCalls.setStepPositionPure(
                routineId: routineId, stepId: step.id, position: Int32(index))
            _ = try await $0.send(call)
            return { _ in }
        }
    }

    public func deleteStep(_ routineId: RecordId, _ step: RoutineStep) async {
        guard !step.isUnsaved else { return }
        _ = await change { book in
            book.details[routineId]?.steps.removeAll { $0.id == step.id }
            book.routines?.update(routineId) { $0.stepCount = max($0.stepCount - 1, 0) }
        } send: { api in
            _ = try await api.send(
                RoutineCalls.deleteStepPure(routineId: routineId, stepId: step.id))
            return { _ in }
        }
    }

    public func setSchedules(_ routineId: RecordId, _ schedules: [RoutineSchedule]) async -> Bool {
        precondition(schedules.count <= 7)
        let isSaved = await change {
            $0.details[routineId]?.schedules = schedules
        } send: { api in
            let saved = try await api.send(
                RoutineCalls.setSchedulesPure(routineId: routineId, schedules: schedules))
            return { $0.details[routineId]?.schedules = saved }
        }
        if isSaved { await readPrompts() }
        return isSaved
    }
}

extension RoutineStore {
    public func start(_ routineId: RecordId) async {
        guard !isStarting else { return }
        isStarting = true
        defer { isStarting = false }
        if runPure(routineId) == nil {
            let isStarted = await change { _ in
            } send: { api in
                let run = try await api.send(RoutineCalls.startPure(routineId: routineId))
                return { $0.runs[routineId] = run }
            }
            guard isStarted else { return }
        }
        isPromptOpen = false
        openRunId = routineId
        await readRun(routineId)
    }

    public func setStep(_ run: RoutineRun, _ stepId: RecordId, _ action: StepAction) async {
        let id = run.routineId
        _ = await change {
            $0.runs[id]?.stepCompletions.update(stepId) { $0.status = action.status }
        } send: { api in
            let call = RoutineCalls.completeStepPure(
                completionId: run.id, stepId: stepId, action: action.rawValue)
            let completion = try await api.send(call)
            return { $0.runs[id]?.stepCompletions.replace(stepId, with: completion) }
        }
    }

    public func finish(_ run: RoutineRun) async {
        await end(run, RoutineCalls.finishPure(completionId: run.id))
    }

    public func abandon(_ run: RoutineRun) async {
        await end(run, RoutineCalls.abandonPure(completionId: run.id))
    }

    private func end(_ run: RoutineRun, _ call: ApiCall<RoutineRun>) async {
        let isEnded = await change { _ in
        } send: { api in
            _ = try await api.send(call)
            return { $0.runs[run.routineId] = nil }
        }
        guard isEnded else { return }
        analytics = analytics.filter { $0.key.routineId != run.routineId }
        await readPrompts()
        closeRun()
    }

    public func quickComplete(_ routineId: RecordId, _ stepIds: [RecordId]) async {
        let isDone = await change { _ in
        } send: { api in
            let call = RoutineCalls.quickCompletePure(
                routineId: routineId, completedStepIds: stepIds)
            _ = try await api.send(call)
            return { book in
                book.runs[routineId] = nil
                book.prompts.removeAll { $0.routineId == routineId }
            }
        }
        guard isDone else { return }
        analytics = analytics.filter { $0.key.routineId != routineId }
        openPromptsIfDue()
    }

    public func dismissPrompt(_ routineId: RecordId) async {
        _ = await change {
            $0.prompts.removeAll { $0.routineId == routineId }
        } send: { api in
            _ = try await api.send(RoutineCalls.dismissPromptPure(routineId: routineId))
            return { _ in }
        }
        openPromptsIfDue()
    }

    public func loadSteps(_ routineId: RecordId) async -> [RoutineStep]? {
        await readDetail(routineId)
        return detailPure(routineId)?.steps
    }
}

private func sortedPure(_ routines: [Routine]) -> [Routine] {
    routines.sorted { $0.name < $1.name }
}
