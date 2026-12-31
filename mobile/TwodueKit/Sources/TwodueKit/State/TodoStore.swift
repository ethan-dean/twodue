import Foundation
import Observation

typealias TodoBook = [Day: [Todo]]

public enum Placement: Sendable {
    case first
    case afterUnfinished
}

@MainActor @Observable
public final class TodoStore {
    public static let stripDays: Int32 = 365
    private static let savedDaysBefore: Int32 = 7
    private static let savedDaysAfter: Int32 = 14
    private static let recordName = "todos"

    public private(set) var today: Day
    public private(set) var selectedDay: Day
    public private(set) var failure: String?

    private let ledger: Ledger<TodoBook>
    private let workspace: Workspace

    init(workspace: Workspace, today: Day) {
        self.workspace = workspace
        self.today = today
        selectedDay = today
        let saved = workspace.load(Self.recordName, SavedBook<[String: [Todo]]>.self)
        ledger = Ledger(bookPure(saved?.book ?? [:]), saved?.versions ?? [:])
        ledger.area = Area(
            partsPure: { $0.keys.map(\.text) },
            isSamePure: isSameDayPure,
            base: { [weak self] in self?.shownDays().map(\.text) ?? [] },
            readings: { [weak self] in self?.readings($0) ?? [] },
            onSettled: { [weak self] in self?.save($0, $1) },
            onFailure: { [weak self] in self?.failure = failureMessagePure($0) },
            onMistake: { [weak workspace] in workspace?.showSync() }
        )
    }

    public var isLoaded: Bool { ledger.shown[selectedDay] != nil }
    public var unfinished: [Todo] {
        ledger.shown[selectedDay, default: []].filter { !$0.isCompleted }
    }
    public var finished: [Todo] { ledger.shown[selectedDay, default: []].filter(\.isCompleted) }

    public func todoPure(_ id: String) -> Todo? {
        findPure(id, in: ledger.shown)
    }

    public func select(_ day: Day) async {
        guard day != selectedDay else { return }
        guard abs(day.number - today.number) <= Self.stripDays else { return }
        selectedDay = day
        failure = nil
        await read(day)
    }

    public func refresh() async {
        failure = nil
        ledger.readAgain()
        await ledger.settleDown()
    }

    func setToday(_ day: Day) async {
        guard day != today else { return }
        let isFollowing = selectedDay == today
        today = day
        if isFollowing { selectedDay = day }
        await refresh()
    }

    func receive(_ event: TodoEvent) {
        let days = Set(event.data.dates.map(\.text))
        let isEveryDay = event.type == .recurringChanged
        ledger.hear(News(version: event.version) { isEveryDay || days.contains($0) })
    }

    private var savedDays: ClosedRange<Day> {
        today.addingPure(-Self.savedDaysBefore)...today.addingPure(Self.savedDaysAfter)
    }

    private func shownDays() -> [Day] {
        let days = daysPure(savedDays)
        return days.contains(selectedDay) ? days : days + [selectedDay]
    }

    private func readings(_ parts: [String]) -> [Reading<TodoBook>] {
        let days = parts.compactMap(Day.init(text:)).sorted()
        let saved = days.filter(savedDays.contains)
        let others = days.filter { !savedDays.contains($0) }.map { reading($0...$0) }
        guard let first = saved.first, let last = saved.last else { return others }
        return [reading(first...last)] + others
    }

    private func reading(_ days: ClosedRange<Day>) -> Reading<TodoBook> {
        precondition(days.upperBound.number - days.lowerBound.number < Limits.daysPerRead)
        let key = "\(days.lowerBound.text) \(days.upperBound.text)"
        return Reading(key: key, parts: daysPure(days).map(\.text)) { [workspace, weak self] in
            let answer = try await workspace.api.send(
                TodoCalls.todosPure(startDate: days.lowerBound, endDate: days.upperBound))
            return Answer(version: answer.version) { book in
                let shown = Set(self?.shownDays() ?? [])
                let lists = Dictionary(grouping: answer.data, by: \.assignedDate)
                for day in daysPure(days) { book[day] = lists[day, default: []] }
                book = book.filter { shown.contains($0.key) }
            }
        }
    }

    private func read(_ day: Day) async {
        await ledger.read(reading(day...day)) { [weak self] error in
            self?.failure = failureMessagePure(error)
        }
    }

    private func save(_ book: TodoBook, _ versions: Versions) {
        let days = savedDays
        let kept = book.filter { days.contains($0.key) }
        let texts = Dictionary(uniqueKeysWithValues: kept.map { ($0.key.text, $0.value) })
        let keptVersions = versions.filter { texts[$0.key] != nil }
        workspace.save(Self.recordName, SavedBook(versions: keptVersions, book: texts))
    }

    private func change(
        _ days: [Day]?,
        _ apply: @escaping Transform<TodoBook>,
        send: @escaping @MainActor (TodoBook, Int32) async throws -> Transform<TodoBook>
    ) async {
        await workspace.attempt {
            try await ledger.change(
                Change(parts: days?.map(\.text), apply: apply, send: send))
        }
    }

    private func send<Value: Decodable & Sendable>(
        _ todo: Todo,
        _ book: TodoBook,
        _ version: Int32,
        stored: (RecordId) -> ApiCall<Value>,
        virtual: (RecordId, Day) -> ApiCall<Value>
    ) async throws -> Value {
        let latest = findPure(todo.id, in: book) ?? todo
        guard !latest.isUnsaved else {
            throw ApiFailure.refused("This todo has changed. Please try again.")
        }
        if let recordId = latest.recordId {
            return try await workspace.api.edit(stored(recordId), version)
        }
        guard let recurringId = latest.recurringTodoId else { throw ApiFailure.unexpected }
        return try await workspace.api.edit(
            virtual(recurringId, latest.instanceDate), version)
    }
}

extension TodoStore {
    public func add(_ text: String, _ placement: Placement) async {
        guard let text = TextRule.todoText.acceptedPure(text) else { return }
        let day = selectedDay
        let unsaved = Todo.unsavedPure(id: workspace.nextUnsavedId(), text: text, day: day)
        let position = placement == .first ? 1 : Int32(unfinished.count) + 1
        await change(recurrencePhrasePure(text) == nil ? [day] : nil) { book in
            if placement == .first {
                book[day]?.placeFirst(unsaved)
            } else {
                book[day]?.placeAfterUnfinished(unsaved)
            }
        } send: { [workspace] _, version in
            let todo = try await workspace.api.edit(
                TodoCalls.createPure(text: text, assignedDate: day, position: position), version)
            return { $0[day]?.replace(unsaved.id, with: todo) }
        }
    }

    public func setText(_ todo: Todo, _ text: String) async {
        guard let text = TextRule.todoText.acceptedPure(text), text != todo.text else { return }
        await change(recurrencePhrasePure(text) == nil ? [todo.assignedDate] : nil) {
            $0[todo.assignedDate]?.update(todo.id) { $0.text = text }
        } send: { book, version in
            let updated = try await self.send(todo, book, version) {
                TodoCalls.setTextPure(id: $0, text: text)
            } virtual: {
                TodoCalls.setVirtualTextPure(recurringTodoId: $0, instanceDate: $1, text: text)
            }
            return { $0[todo.assignedDate]?.replace(todo.id, with: updated) }
        }
    }

    public func edit(_ todo: Todo, text: String, day: Day) async {
        var moved = todo
        if day != todo.assignedDate {
            guard let result = await move(todo, to: day) else { return }
            moved = result
        }
        await setText(moved, text)
    }

    public func setCompleted(_ todo: Todo, _ isCompleted: Bool) async {
        await change([todo.assignedDate]) {
            $0[todo.assignedDate]?.setCompleted(todo.id, isCompleted)
        } send: { book, version in
            let updated = try await self.send(todo, book, version) {
                isCompleted ? TodoCalls.completePure(id: $0) : TodoCalls.uncompletePure(id: $0)
            } virtual: {
                TodoCalls.completeVirtualPure(recurringTodoId: $0, instanceDate: $1)
            }
            return { $0[todo.assignedDate]?.replace(todo.id, with: updated) }
        }
    }

    public func reorder(_ todo: Todo, to offset: Int) async {
        let section = todo.isCompleted ? finished : unfinished
        guard let source = section.firstIndex(where: { $0.id == todo.id }) else { return }
        let index = reorderedIndexPure(from: source, to: min(offset, section.count))
        guard index != source else { return }
        let position = index + (todo.isCompleted ? unfinished.count : 0)
        await change([todo.assignedDate]) { book in
            guard let list = book[todo.assignedDate] else { return }
            var sorted = list.filter { !$0.isCompleted } + list.filter(\.isCompleted)
            sorted.reorder(todo.id, to: position)
            book[todo.assignedDate] = sorted
        } send: { book, version in
            let updated = try await self.send(todo, book, version) {
                TodoCalls.setPositionPure(id: $0, position: Int32(position))
            } virtual: {
                TodoCalls.setVirtualPositionPure(
                    recurringTodoId: $0, instanceDate: $1, position: Int32(position))
            }
            return { $0[todo.assignedDate]?.replace(todo.id, with: updated) }
        }
    }

    @discardableResult
    public func move(_ todo: Todo, to day: Day) async -> Todo? {
        guard day != todo.assignedDate else { return todo }
        var result: Todo?
        await change([todo.assignedDate, day]) { book in
            guard var moved = book[todo.assignedDate]?.first(where: { $0.id == todo.id })
            else { return }
            book[todo.assignedDate]?.removeAll { $0.id == todo.id }
            moved.assignedDate = day
            moved.isRolledOver = false
            book[day]?.placeAfterUnfinished(moved)
        } send: { book, version in
            let updated = try await self.send(todo, book, version) {
                TodoCalls.setDatePure(id: $0, toDate: day)
            } virtual: {
                TodoCalls.setVirtualDatePure(
                    recurringTodoId: $0, instanceDate: $1, toDate: day)
            }
            result = updated
            return { $0[day]?.replace(todo.id, with: updated) }
        }
        return result
    }

    public func delete(_ todo: Todo, _ scope: DeletionScope) async {
        let isAllFuture = scope == .allFuture
        await change(isAllFuture ? nil : [todo.assignedDate]) { book in
            book = book.mapValues { list in
                list.filter { !isDeletedPure($0, by: todo, scope) }
            }
        } send: { book, version in
            _ = try await self.send(todo, book, version) {
                TodoCalls.deletePure(id: $0, deleteAllFuture: isAllFuture)
            } virtual: {
                TodoCalls.deleteVirtualPure(
                    recurringTodoId: $0, instanceDate: $1, deleteAllFuture: isAllFuture)
            }
            return { _ in }
        }
    }
}

private func findPure(_ id: String, in book: TodoBook) -> Todo? {
    for list in book.values {
        if let todo = list.first(where: { $0.id == id }) { return todo }
    }
    return nil
}

private func isDeletedPure(_ todo: Todo, by deleted: Todo, _ scope: DeletionScope) -> Bool {
    if todo.id == deleted.id { return true }
    guard scope == .allFuture, todo.isRecurring else { return false }
    return todo.recurringTodoId == deleted.recurringTodoId
        && todo.instanceDate >= deleted.instanceDate
        && !todo.isCompleted
}

private func bookPure(_ saved: [String: [Todo]]) -> TodoBook {
    let days = saved.compactMap { text, todos in Day(text: text).map { ($0, todos) } }
    return Dictionary(uniqueKeysWithValues: days)
}

private func daysPure(_ days: ClosedRange<Day>) -> [Day] {
    (days.lowerBound.number...days.upperBound.number).map(Day.init(number:))
}

private func isSameDayPure(_ before: TodoBook, _ after: TodoBook, _ part: String) -> Bool {
    guard let day = Day(text: part) else { return true }
    let lists = [before[day, default: []], after[day, default: []]]
    let virtual = Set(lists.joined().filter(\.isVirtual).map(\.id))
    let shown = lists.map { list in
        let stored = list.filter { !virtual.contains($0.id) }
        return (stored.filter { !$0.isCompleted } + stored.filter(\.isCompleted)).map(contentPure)
    }
    return shown[0] == shown[1]
}

private func contentPure(_ todo: Todo) -> [String] {
    [
        todo.id, todo.text, todo.recurringTodoId.map { "\($0)" } ?? "",
        "\(todo.isCompleted)", "\(todo.isRolledOver)",
    ]
}
