import Observation

struct ListBook: Codable, Sendable {
    var lists: [LaterList]?
    var items: [RecordId: [LaterItem]] = [:]
}

@MainActor @Observable
public final class ListStore {
    private static let recordName = "lists"

    public private(set) var failure: String?
    public var openListId: RecordId? {
        didSet { if let openListId { Task { await readItems(openListId) } } }
    }

    public var openPath: [RecordId] {
        get { openListId.map { [$0] } ?? [] }
        set { if newValue.last != openListId { openListId = newValue.last } }
    }

    private let ledger: Ledger<ListBook>
    private let workspace: Workspace

    init(workspace: Workspace) {
        self.workspace = workspace
        ledger = Ledger(workspace.load(Self.recordName, ListBook.self) ?? ListBook())
    }

    public var isLoaded: Bool { ledger.shown.lists != nil }
    public var lists: [LaterList] { ledger.shown.lists ?? [] }

    public func listPure(_ id: RecordId) -> LaterList? { lists.first { $0.id == id } }
    public func itemsPure(_ listId: RecordId) -> [LaterItem]? { ledger.shown.items[listId] }

    public func refresh() async {
        failure = nil
        await ledger.read("lists") { [workspace] in
            try await workspace.api.send(ListCalls.listsPure())
        } apply: { [weak self] book, lists in
            let ids = Set(lists.map(\.id))
            book.lists = lists
            book.items = book.items.filter { ids.contains($0.key) }
            self?.closeMissing(ids)
            self?.save(book)
        } onFailure: { [weak self] error in
            self?.failure = failureMessagePure(error)
        }
        if let openListId { await readItems(openListId) }
    }

    func receive(_ event: ListEvent) async {
        switch (event.data.action, event.data.listId) {
        case (.itemsUpdated, let id?) where ledger.shown.items[id] != nil: await readItems(id)
        case (.itemsUpdated, _): break
        default: await refresh()
        }
    }

    private func closeMissing(_ ids: Set<RecordId>) {
        if let openListId, !ids.contains(openListId) { self.openListId = nil }
    }

    private func readItems(_ listId: RecordId) async {
        await ledger.read("items \(listId)") { [workspace] in
            try await workspace.api.send(ListCalls.itemsPure(listId: listId))
        } apply: { [weak self] book, items in
            book.items[listId] = items
            self?.save(book)
        } onFailure: { [weak self] error in
            self?.failure = failureMessagePure(error)
        }
    }

    private func save(_ book: ListBook) {
        workspace.save(Self.recordName, book)
    }

    @discardableResult
    private func change(
        _ apply: @escaping Transform<ListBook>,
        send: @escaping @MainActor (ApiClient) async throws -> Transform<ListBook>
    ) async -> Bool {
        let api = workspace.api
        return await workspace.attempt(orElse: refresh) {
            try await ledger.change(apply: apply) { _ in try await send(api) }
            save(ledger.shown)
        }
    }
}

extension ListStore {
    public func create(_ name: String) async {
        guard let name = TextRule.listName.acceptedPure(name) else { return }
        var created: RecordId?
        await change { _ in
        } send: { api in
            let list = try await api.send(ListCalls.createListPure(listName: name))
            created = list.id
            return { $0.lists = sortedPure(($0.lists ?? []).filter { $0.id != list.id } + [list]) }
        }
        if let created { openListId = created }
    }

    public func rename(_ list: LaterList, _ name: String) async {
        guard let name = TextRule.listName.acceptedPure(name), name != list.listName else {
            return
        }
        await change {
            $0.lists?.update(list.id) { $0.listName = name }
        } send: { api in
            let renamed = try await api.send(ListCalls.renameListPure(id: list.id, listName: name))
            return {
                $0.lists?.replace(list.id, with: renamed)
                $0.lists = $0.lists.map(sortedPure)
            }
        }
    }

    public func delete(_ list: LaterList) async {
        if openListId == list.id { openListId = nil }
        await change { book in
            book.lists?.removeAll { $0.id == list.id }
            book.items[list.id] = nil
        } send: { api in
            _ = try await api.send(ListCalls.deleteListPure(id: list.id))
            return { _ in }
        }
    }

    public func addItem(_ listId: RecordId, _ text: String, _ placement: Placement) async {
        guard let text = TextRule.todoText.acceptedPure(text) else { return }
        let unsaved = LaterItem(id: workspace.nextUnsavedId(), text: text, isCompleted: false)
        let items = itemsPure(listId) ?? []
        let position = placement == .first ? 1 : Int32(items.endOfUnfinished) + 1
        await change { book in
            if placement == .first {
                book.items[listId, default: []].placeFirst(unsaved)
            } else {
                book.items[listId, default: []].placeAfterUnfinished(unsaved)
            }
        } send: { api in
            let item = try await api.send(
                ListCalls.createItemPure(listId: listId, text: text, position: position))
            return { $0.items[listId]?.replace(unsaved.id, with: item) }
        }
    }

    public func setText(_ listId: RecordId, _ item: LaterItem, _ text: String) async {
        guard !item.isUnsaved, let text = TextRule.todoText.acceptedPure(text), text != item.text
        else { return }
        await change {
            $0.items[listId]?.update(item.id) { $0.text = text }
        } send: { api in
            let call = ListCalls.setTextPure(listId: listId, id: item.id, text: text)
            let updated = try await api.send(call)
            return { $0.items[listId]?.replace(item.id, with: updated) }
        }
    }

    public func setCompleted(_ listId: RecordId, _ item: LaterItem, _ isCompleted: Bool) async {
        guard !item.isUnsaved else { return }
        await change {
            $0.items[listId]?.setCompleted(item.id, isCompleted)
        } send: { api in
            let call =
                isCompleted
                ? ListCalls.completePure(listId: listId, id: item.id)
                : ListCalls.uncompletePure(listId: listId, id: item.id)
            let updated = try await api.send(call)
            return { $0.items[listId]?.replace(item.id, with: updated) }
        }
    }

    public func reorder(_ listId: RecordId, _ item: LaterItem, to offset: Int) async {
        let items = itemsPure(listId) ?? []
        guard !item.isUnsaved, let source = items.firstIndex(where: { $0.id == item.id })
        else { return }
        let index = reorderedIndexPure(from: source, to: min(offset, items.count))
        guard index != source else { return }
        await change {
            $0.items[listId]?.reorder(item.id, to: index)
        } send: { api in
            let call = ListCalls.setPositionPure(
                listId: listId, id: item.id, position: Int32(index))
            _ = try await api.send(call)
            return { _ in }
        }
    }

    public func deleteItem(_ listId: RecordId, _ item: LaterItem) async {
        guard !item.isUnsaved else { return }
        await change {
            $0.items[listId]?.removeAll { $0.id == item.id }
        } send: { api in
            _ = try await api.send(ListCalls.deleteItemPure(listId: listId, id: item.id))
            return { _ in }
        }
    }
}

private func sortedPure(_ lists: [LaterList]) -> [LaterList] {
    lists.sorted { $0.listName < $1.listName }
}
