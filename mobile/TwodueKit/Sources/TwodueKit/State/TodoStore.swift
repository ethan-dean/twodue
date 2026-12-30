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
        let saved = workspace.load(Self.recordName, [String: [Todo]].self) ?? [:]
        ledger = Ledger(bookPure(saved))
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
        await read(day...day)
    }

    public func refresh() async {
        failure = nil
        let days = savedDays
        await read(days)
        if !days.contains(selectedDay) { await read(selectedDay...selectedDay) }
    }

    func setToday(_ day: Day) async {
        guard day != today else { return }
        let isFollowing = selectedDay == today
        today = day
        if isFollowing { selectedDay = day }
        await refresh()
    }

    func receive(_ event: TodoEvent) async {
        switch (event.type, event.data.date) {
        case (.recurringChanged, _): await refresh()
        case (.todosChanged, let day?) where ledger.shown[day] != nil: await read(day...day)
        case (.todosChanged, _): break
        }
    }

    private var savedDays: ClosedRange<Day> {
        today.addingPure(-Self.savedDaysBefore)...today.addingPure(Self.savedDaysAfter)
    }

    private func read(_ days: ClosedRange<Day>) async {
        precondition(days.upperBound.number - days.lowerBound.number < Limits.daysPerRead)
        let keep = savedDays
        await ledger.read("\(days.lowerBound.text) \(days.upperBound.text)") { [workspace] in
            try await workspace.api.send(
                TodoCalls.todosPure(startDate: days.lowerBound, endDate: days.upperBound))
        } apply: { [weak self] book, todos in
            let isShown = { (day: Day) in keep.contains(day) || day == self?.selectedDay }
            book = book.filter { isShown($0.key) }
            let lists = Dictionary(grouping: todos, by: \.assignedDate)
            for number in days.lowerBound.number...days.upperBound.number {
                let day = Day(number: number)
                if isShown(day) { book[day] = lists[day, default: []] }
            }
            self?.save(book)
        } onFailure: { [weak self] error in
            self?.failure = failureMessagePure(error)
        }
    }

    private func save(_ book: TodoBook) {
        let days = savedDays
        let kept = book.filter { days.contains($0.key) }
        let texts = kept.map { ($0.key.text, $0.value) }
        workspace.save(Self.recordName, Dictionary(uniqueKeysWithValues: texts))
    }

    private func change(
        _ apply: @escaping Transform<TodoBook>,
        send: @escaping @MainActor (TodoBook) async throws -> Transform<TodoBook>
    ) async {
        await workspace.attempt(orElse: refresh) {
            try await ledger.change(apply: apply, send: send)
            save(ledger.shown)
        }
    }

    private func send<Value: Decodable & Sendable>(
        _ todo: Todo,
        _ book: TodoBook,
        stored: (RecordId) -> ApiCall<Value>,
        virtual: (RecordId, Day) -> ApiCall<Value>
    ) async throws -> Value {
        let latest = findPure(todo.id, in: book) ?? todo
        guard !latest.isUnsaved else {
            throw ApiFailure.refused("This todo has changed. Please try again.")
        }
        if let recordId = latest.recordId {
            return try await workspace.api.send(stored(recordId))
        }
        guard let recurringId = latest.recurringTodoId else { throw ApiFailure.unexpected }
        return try await workspace.api.send(virtual(recurringId, latest.instanceDate))
    }
}

extension TodoStore {
    public func add(_ text: String, _ placement: Placement) async {
        guard let text = TextRule.todoText.acceptedPure(text) else { return }
        let day = selectedDay
        let unsaved = Todo.unsavedPure(id: workspace.nextUnsavedId(), text: text, day: day)
        let position = placement == .first ? 1 : Int32(unfinished.count) + 1
        await change { book in
            if placement == .first {
                book[day, default: []].placeFirst(unsaved)
            } else {
                book[day, default: []].placeAfterUnfinished(unsaved)
            }
        } send: { [workspace] _ in
            let todo = try await workspace.api.send(
                TodoCalls.createPure(text: text, assignedDate: day, position: position))
            return { $0[day]?.replace(unsaved.id, with: todo) }
        }
    }

    public func setText(_ todo: Todo, _ text: String) async {
        guard let text = TextRule.todoText.acceptedPure(text), text != todo.text else { return }
        await change {
            $0[todo.assignedDate]?.update(todo.id) { $0.text = text }
        } send: { book in
            let updated = try await self.send(todo, book) {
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
        await change {
            $0[todo.assignedDate]?.setCompleted(todo.id, isCompleted)
        } send: { book in
            let updated = try await self.send(todo, book) {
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
        await change { book in
            guard let list = book[todo.assignedDate] else { return }
            var sorted = list.filter { !$0.isCompleted } + list.filter(\.isCompleted)
            sorted.reorder(todo.id, to: position)
            book[todo.assignedDate] = sorted
        } send: { book in
            let updated = try await self.send(todo, book) {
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
        await change { book in
            guard var moved = book[todo.assignedDate]?.first(where: { $0.id == todo.id })
            else { return }
            book[todo.assignedDate]?.removeAll { $0.id == todo.id }
            moved.assignedDate = day
            moved.isRolledOver = false
            book[day]?.placeAfterUnfinished(moved)
        } send: { book in
            let updated = try await self.send(todo, book) {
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
        await change { book in
            book = book.mapValues { list in
                list.filter { !isDeletedPure($0, by: todo, scope) }
            }
        } send: { book in
            _ = try await self.send(todo, book) {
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
