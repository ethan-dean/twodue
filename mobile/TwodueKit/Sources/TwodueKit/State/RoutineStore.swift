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
    private var isEnding = false
    private var timeOfDay: TimeOfDay
    private let ledger: Ledger<RoutineBook>
    private let workspace: Workspace

    init(workspace: Workspace, timeOfDay: TimeOfDay) {
        self.workspace = workspace
        self.timeOfDay = timeOfDay
        let saved = workspace.load(Self.recordName, SavedBook<RoutineBook>.self)
        var book = saved?.book ?? RoutineBook()
        book.prompts = []
        let versions = saved?.versions.filter { $0.key != promptsPart }
        ledger = Ledger(book, versions ?? [:])
        ledger.area = Area(
            partsPure: partsPure,
            isSamePure: isSamePartPure,
            base: { [routinesPart, promptsPart] },
            readings: { [weak self] in self?.readings($0) ?? [] },
            onSettled: { [weak self] in self?.settled($0, $1) },
            onFailure: { [weak self] in self?.failure = failureMessagePure($0) },
            onMistake: { [weak workspace] in workspace?.showSync() }
        )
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
        _ parts: [String],
        _ apply: @escaping Transform<RoutineBook>,
        send: @escaping @MainActor (ApiClient, Int32) async throws -> Transform<RoutineBook>
    ) async -> Bool {
        let api = workspace.api
        return await workspace.attempt {
            try await ledger.change(
                Change(parts: parts, apply: apply) { _, version in
                    try await send(api, version)
                })
        }
    }
}

extension RoutineStore {
    public func refresh() async {
        failure = nil
        ledger.readAgain()
        if let openRoutineId { ledger.want([detailPartPure(openRoutineId)]) }
        await ledger.settleDown()
    }

    func readPrompts() async {
        ledger.want([promptsPart])
        await ledger.settleDown()
    }

    func receive(_ event: RoutineEvent) {
        let (id, action) = (event.data.routineId, event.data.action)
        let isEdit = [.created, .updated, .deleted].contains(action)
        if let id, [.runCompleted, .runAbandoned].contains(action) {
            analytics = analytics.filter { $0.key.routineId != id }
        }
        ledger.hear(
            News(version: event.version) { part in
                if part == routinesPart { return isEdit }
                if part == promptsPart { return true }
                guard let id, numberPure(part) == id else { return false }
                return isEdit || part == runPartPure(id)
            })
        let isRun = !isEdit && action != .promptDismissed
        guard let id, isRun else { return }
        if !partsPure(ledger.shown).contains(runPartPure(id)) { ledger.want([runPartPure(id)]) }
    }

    public func readAnalytics(_ id: RecordId, _ month: Month) async {
        let key = AnalyticsKey(routineId: id, month: month)
        do {
            analytics[key] = try await workspace.api.send(
                RoutineCalls.analyticsPure(
                    routineId: id, startDate: month.firstDay, endDate: month.lastDay)
            ).data
        } catch {
            if analytics[key] == nil { workspace.notices.show(failureMessagePure(error)) }
        }
    }

    private func settled(_ book: RoutineBook, _ versions: Versions) {
        workspace.save(Self.recordName, SavedBook(versions: versions, book: book))
        if let routines = book.routines {
            let ids = Set(routines.map(\.id))
            if let openRoutineId, !ids.contains(openRoutineId) { self.openRoutineId = nil }
        }
        if let openRunId, !isEnding, book.runs[openRunId] == nil { closeRun() }
        openPromptsIfDue()
    }

    private func readDetail(_ id: RecordId) async {
        await ledger.read(detailReading(id)) { [weak self] error in
            self?.failure = failureMessagePure(error)
        }
    }

    private func readings(_ parts: [String]) -> [Reading<RoutineBook>] {
        if parts.contains(routinesPart) { return [routinesReading()] }
        return parts.compactMap { part in
            if part == promptsPart { return promptsReading() }
            guard let id = numberPure(part) else { return nil }
            return part == runPartPure(id) ? runReading(id) : detailReading(id)
        }
    }

    private func routinesReading() -> Reading<RoutineBook> {
        reading(routinesPart, RoutineCalls.routinesPure()) { book, routines in
            let ids = Set(routines.map(\.id))
            book.routines = routines
            book.details = book.details.filter { ids.contains($0.key) }
            book.runs = book.runs.filter { ids.contains($0.key) }
        }
    }

    private func promptsReading() -> Reading<RoutineBook> {
        reading(promptsPart, RoutineCalls.promptsPure()) { $0.prompts = $1 }
    }

    private func detailReading(_ id: RecordId) -> Reading<RoutineBook> {
        reading(detailPartPure(id), RoutineCalls.routinePure(id: id)) { $0.details[id] = $1 }
    }

    private func runReading(_ id: RecordId) -> Reading<RoutineBook> {
        reading(runPartPure(id), RoutineCalls.activeRunPure(routineId: id)) { $0.runs[id] = $1 }
    }

    private func reading<Value: Decodable & Sendable>(
        _ part: String,
        _ call: ApiCall<Versioned<Value>>,
        apply: @escaping @MainActor (inout RoutineBook, Value) -> Void
    ) -> Reading<RoutineBook> {
        Reading(key: part, parts: [part]) { [workspace] in
            let answer = try await workspace.api.send(call)
            return Answer(version: answer.version) { apply(&$0, answer.data) }
        }
    }
}

extension RoutineStore {
    public func create(_ name: String) async {
        guard let name = TextRule.routineName.acceptedPure(name) else { return }
        var created: RecordId?
        _ = await change([routinesPart]) { _ in
        } send: { api, version in
            let routine = try await api.edit(RoutineCalls.createPure(name: name), version)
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
        _ = await change(editedPure(routine.id)) {
            $0.routines?.update(routine.id) { $0.name = name }
            $0.routines = $0.routines.map(sortedPure)
            $0.details[routine.id]?.name = name
        } send: { api, version in
            _ = try await api.edit(RoutineCalls.renamePure(id: routine.id, name: name), version)
            return { _ in }
        }
    }

    public func delete(_ routine: Routine) async {
        if openRoutineId == routine.id { openRoutineId = nil }
        _ = await change([routinesPart]) { book in
            book.routines?.removeAll { $0.id == routine.id }
            book.details[routine.id] = nil
            book.runs[routine.id] = nil
            book.prompts.removeAll { $0.routineId == routine.id }
        } send: { api, version in
            _ = try await api.edit(RoutineCalls.deletePure(id: routine.id), version)
            return { _ in }
        }
    }

    public func addStep(_ routineId: RecordId, _ text: String, _ notes: String) async {
        guard let text = TextRule.todoText.acceptedPure(text) else { return }
        let notes = TextRule.notes.acceptedPure(notes)
        let unsaved = RoutineStep(id: workspace.nextUnsavedId(), text: text, notes: notes)
        _ = await change(editedPure(routineId)) { book in
            book.details[routineId]?.steps.append(unsaved)
            book.routines?.update(routineId) { $0.stepCount += 1 }
        } send: { api, version in
            let step = try await api.edit(
                RoutineCalls.createStepPure(routineId: routineId, text: text, notes: notes), version
            )
            return { $0.details[routineId]?.steps.replace(unsaved.id, with: step) }
        }
    }

    public func editStep(
        _ routineId: RecordId, _ step: RoutineStep, _ text: String, _ notes: String
    ) async {
        guard !step.isUnsaved, let text = TextRule.todoText.acceptedPure(text) else { return }
        if text != step.text {
            _ = await change(editedPure(routineId)) {
                $0.details[routineId]?.steps.update(step.id) { $0.text = text }
            } send: { api, version in
                let call = RoutineCalls.setStepTextPure(
                    routineId: routineId, stepId: step.id, text: text)
                _ = try await api.edit(call, version)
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
        _ = await change(editedPure(routineId)) { book in
            book.details[routineId]?.steps.update(stepId) { $0.notes = notes }
            book.runs[routineId]?.stepCompletions.update(stepId) { $0.stepNotes = notes }
        } send: { api, version in
            let call = RoutineCalls.setStepNotesPure(
                routineId: routineId, stepId: stepId, notes: notes)
            _ = try await api.edit(call, version)
            return { _ in }
        }
    }

    public func reorderStep(_ routineId: RecordId, _ step: RoutineStep, to offset: Int) async {
        let steps = detailPure(routineId)?.steps ?? []
        guard !step.isUnsaved, let source = steps.firstIndex(where: { $0.id == step.id })
        else { return }
        let index = reorderedIndexPure(from: source, to: min(offset, steps.count))
        guard index != source else { return }
        _ = await change(editedPure(routineId)) {
            $0.details[routineId]?.steps.reorder(step.id, to: index)
        } send: { api, version in
            let call = RoutineCalls.setStepPositionPure(
                routineId: routineId, stepId: step.id, position: Int32(index))
            _ = try await api.edit(call, version)
            return { _ in }
        }
    }

    public func deleteStep(_ routineId: RecordId, _ step: RoutineStep) async {
        guard !step.isUnsaved else { return }
        _ = await change(editedPure(routineId)) { book in
            book.details[routineId]?.steps.removeAll { $0.id == step.id }
            book.routines?.update(routineId) { $0.stepCount = max($0.stepCount - 1, 0) }
        } send: { api, version in
            _ = try await api.edit(
                RoutineCalls.deleteStepPure(routineId: routineId, stepId: step.id), version)
            return { _ in }
        }
    }

    public func setSchedules(_ routineId: RecordId, _ schedules: [RoutineSchedule]) async -> Bool {
        precondition(schedules.count <= 7)
        let isSaved = await change([detailPartPure(routineId), promptsPart]) {
            $0.details[routineId]?.schedules = schedules
        } send: { api, version in
            let saved = try await api.edit(
                RoutineCalls.setSchedulesPure(routineId: routineId, schedules: schedules), version)
            return { $0.details[routineId]?.schedules = saved }
        }
        await ledger.settleDown()
        return isSaved
    }
}

extension RoutineStore {
    public func start(_ routineId: RecordId) async {
        guard !isStarting else { return }
        isStarting = true
        defer { isStarting = false }
        if runPure(routineId) == nil {
            let isStarted = await change([promptsPart, runPartPure(routineId)]) { _ in
            } send: { api, version in
                let run = try await api.edit(RoutineCalls.startPure(routineId: routineId), version)
                return { $0.runs[routineId] = run }
            }
            guard isStarted else { return }
        }
        isPromptOpen = false
        openRunId = routineId
        await ledger.settleDown()
    }

    public func setStep(_ run: RoutineRun, _ stepId: RecordId, _ action: StepAction) async {
        let id = run.routineId
        _ = await change([runPartPure(id)]) {
            $0.runs[id]?.stepCompletions.update(stepId) { $0.status = action.status }
        } send: { api, version in
            let call = RoutineCalls.completeStepPure(
                completionId: run.id, stepId: stepId, action: action.rawValue)
            let completion = try await api.edit(call, version)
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
        isEnding = true
        defer { isEnding = false }
        let isEnded = await change([promptsPart, runPartPure(run.routineId)]) { _ in
        } send: { api, version in
            _ = try await api.edit(call, version)
            return { $0.runs[run.routineId] = nil }
        }
        guard isEnded else { return }
        analytics = analytics.filter { $0.key.routineId != run.routineId }
        await ledger.settleDown()
        closeRun()
    }

    public func quickComplete(_ routineId: RecordId, _ stepIds: [RecordId]) async {
        let isDone = await change([promptsPart, runPartPure(routineId)]) { _ in
        } send: { api, version in
            let call = RoutineCalls.quickCompletePure(
                routineId: routineId, completedStepIds: stepIds)
            _ = try await api.edit(call, version)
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
        _ = await change([promptsPart]) {
            $0.prompts.removeAll { $0.routineId == routineId }
        } send: { api, version in
            _ = try await api.edit(RoutineCalls.dismissPromptPure(routineId: routineId), version)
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
    byNamePure(routines, \.name)
}

private let routinesPart = "routines"
private let promptsPart = "prompts"

private func detailPartPure(_ id: RecordId) -> String { "detail \(id)" }
private func runPartPure(_ id: RecordId) -> String { "run \(id)" }

private func editedPure(_ id: RecordId) -> [String] {
    [routinesPart, promptsPart, detailPartPure(id), runPartPure(id)]
}

private func partsPure(_ book: RoutineBook) -> [String] {
    let first = (book.routines ?? []).prefix(Limits.routinesWithRuns).map(\.id)
    let runs = Set(first).union(book.runs.keys)
    return [routinesPart, promptsPart] + book.details.keys.map(detailPartPure)
        + runs.map(runPartPure)
}

private func isSamePartPure(_ before: RoutineBook, _ after: RoutineBook, _ part: String) -> Bool {
    if part == routinesPart { return before.routines == after.routines }
    guard let id = numberPure(part) else { return true }
    if part == detailPartPure(id) { return before.details[id] == after.details[id] }
    return isSameRunPure(before.runs[id], after.runs[id])
}

private func isSameRunPure(_ before: RoutineRun?, _ after: RoutineRun?) -> Bool {
    guard let before, let after else { return before == nil && after == nil }
    let old = before.stepCompletions.map { ($0.id, $0.status) }
    let statuses = Dictionary(uniqueKeysWithValues: old)
    let isSameStep = { (step: StepCompletion) in
        statuses[step.id].map { $0 == step.status } ?? true
    }
    return before.id == after.id && after.stepCompletions.allSatisfy(isSameStep)
}
