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
        let saved = workspace.load(Self.recordName, SavedBook<ListBook>.self)
        ledger = Ledger(saved?.book ?? ListBook(), saved?.versions ?? [:])
        ledger.area = Area(
            partsPure: { [listsPart] + $0.items.keys.map(itemsPartPure) },
            isSamePure: isSamePartPure,
            base: { [listsPart] },
            readings: { [weak self] in self?.readings($0) ?? [] },
            onSettled: { [weak self] in self?.settled($0, $1) },
            onFailure: { [weak self] in self?.failure = failureMessagePure($0) },
            onMistake: { [weak workspace] in workspace?.showSync() }
        )
    }

    public var isLoaded: Bool { ledger.shown.lists != nil }
    public var lists: [LaterList] { ledger.shown.lists ?? [] }

    public func listPure(_ id: RecordId) -> LaterList? { lists.first { $0.id == id } }
    public func itemsPure(_ listId: RecordId) -> [LaterItem]? { ledger.shown.items[listId] }

    public func refresh() async {
        failure = nil
        ledger.readAgain()
        if let openListId { ledger.want([itemsPartPure(openListId)]) }
        await ledger.settleDown()
    }

    func receive(_ event: ListEvent) {
        let isItems = event.data.action == .itemsUpdated
        let named = event.data.listId.map(itemsPartPure)
        ledger.hear(
            News(version: event.version) { part in
                part == listsPart ? !isItems : part == named
            })
    }

    private func settled(_ book: ListBook, _ versions: Versions) {
        workspace.save(Self.recordName, SavedBook(versions: versions, book: book))
        guard let lists = book.lists, let openListId else { return }
        if !lists.contains(where: { $0.id == openListId }) { self.openListId = nil }
    }

    private func readings(_ parts: [String]) -> [Reading<ListBook>] {
        if parts.contains(listsPart) { return [listsReading()] }
        return parts.compactMap(numberPure).map(itemsReading)
    }

    private func listsReading() -> Reading<ListBook> {
        Reading(key: listsPart, parts: [listsPart]) { [workspace] in
            let answer = try await workspace.api.send(ListCalls.listsPure())
            return Answer(version: answer.version) { book in
                let ids = Set(answer.data.map(\.id))
                book.lists = answer.data
                book.items = book.items.filter { ids.contains($0.key) }
            }
        }
    }

    private func itemsReading(_ listId: RecordId) -> Reading<ListBook> {
        let part = itemsPartPure(listId)
        return Reading(key: part, parts: [part]) { [workspace] in
            let answer = try await workspace.api.send(ListCalls.itemsPure(listId: listId))
            return Answer(version: answer.version) { $0.items[listId] = answer.data }
        }
    }

    private func readItems(_ listId: RecordId) async {
        await ledger.read(itemsReading(listId)) { [weak self] error in
            self?.failure = failureMessagePure(error)
        }
    }

    @discardableResult
    private func change(
        _ part: String,
        _ apply: @escaping Transform<ListBook>,
        send: @escaping @MainActor (ApiClient, Int32) async throws -> Transform<ListBook>
    ) async -> Bool {
        let api = workspace.api
        return await workspace.attempt {
            try await ledger.change(
                Change(parts: [part], apply: apply) { _, version in
                    try await send(api, version)
                })
        }
    }
}

extension ListStore {
    public func create(_ name: String) async {
        guard let name = TextRule.listName.acceptedPure(name) else { return }
        var created: RecordId?
        await change(listsPart) { _ in
        } send: { api, version in
            let call = ListCalls.createListPure(listName: name)
            let list = try await api.edit(call, version)
            created = list.id
            return { $0.lists = sortedPure(($0.lists ?? []).filter { $0.id != list.id } + [list]) }
        }
        if let created { openListId = created }
    }

    public func rename(_ list: LaterList, _ name: String) async {
        guard let name = TextRule.listName.acceptedPure(name), name != list.listName else {
            return
        }
        await change(listsPart) {
            $0.lists?.update(list.id) { $0.listName = name }
            $0.lists = $0.lists.map(sortedPure)
        } send: { api, version in
            let call = ListCalls.renameListPure(id: list.id, listName: name)
            let renamed = try await api.edit(call, version)
            return {
                $0.lists?.replace(list.id, with: renamed)
                $0.lists = $0.lists.map(sortedPure)
            }
        }
    }

    public func delete(_ list: LaterList) async {
        if openListId == list.id { openListId = nil }
        await change(listsPart) { book in
            book.lists?.removeAll { $0.id == list.id }
            book.items[list.id] = nil
        } send: { api, version in
            _ = try await api.edit(ListCalls.deleteListPure(id: list.id), version)
            return { _ in }
        }
    }

    public func addItem(_ listId: RecordId, _ text: String, _ placement: Placement) async {
        guard let text = TextRule.todoText.acceptedPure(text) else { return }
        let unsaved = LaterItem(id: workspace.nextUnsavedId(), text: text, isCompleted: false)
        let items = itemsPure(listId) ?? []
        let position = placement == .first ? 1 : Int32(items.endOfUnfinished) + 1
        await change(itemsPartPure(listId)) { book in
            if placement == .first {
                book.items[listId]?.placeFirst(unsaved)
            } else {
                book.items[listId]?.placeAfterUnfinished(unsaved)
            }
        } send: { api, version in
            let item = try await api.edit(
                ListCalls.createItemPure(listId: listId, text: text, position: position), version)
            return { $0.items[listId]?.replace(unsaved.id, with: item) }
        }
    }

    public func setText(_ listId: RecordId, _ item: LaterItem, _ text: String) async {
        guard !item.isUnsaved, let text = TextRule.todoText.acceptedPure(text), text != item.text
        else { return }
        await change(itemsPartPure(listId)) {
            $0.items[listId]?.update(item.id) { $0.text = text }
        } send: { api, version in
            let call = ListCalls.setTextPure(listId: listId, id: item.id, text: text)
            let updated = try await api.edit(call, version)
            return { $0.items[listId]?.replace(item.id, with: updated) }
        }
    }

    public func setCompleted(_ listId: RecordId, _ item: LaterItem, _ isCompleted: Bool) async {
        guard !item.isUnsaved else { return }
        await change(itemsPartPure(listId)) {
            $0.items[listId]?.setCompleted(item.id, isCompleted)
        } send: { api, version in
            let call =
                isCompleted
                ? ListCalls.completePure(listId: listId, id: item.id)
                : ListCalls.uncompletePure(listId: listId, id: item.id)
            let updated = try await api.edit(call, version)
            return { $0.items[listId]?.replace(item.id, with: updated) }
        }
    }

    public func reorder(_ listId: RecordId, _ item: LaterItem, to offset: Int) async {
        let items = itemsPure(listId) ?? []
        guard !item.isUnsaved, let source = items.firstIndex(where: { $0.id == item.id })
        else { return }
        let index = reorderedIndexPure(from: source, to: min(offset, items.count))
        guard index != source else { return }
        await change(itemsPartPure(listId)) {
            $0.items[listId]?.reorder(item.id, to: index)
        } send: { api, version in
            let call = ListCalls.setPositionPure(
                listId: listId, id: item.id, position: Int32(index))
            _ = try await api.edit(call, version)
            return { _ in }
        }
    }

    public func deleteItem(_ listId: RecordId, _ item: LaterItem) async {
        guard !item.isUnsaved else { return }
        await change(itemsPartPure(listId)) {
            $0.items[listId]?.removeAll { $0.id == item.id }
        } send: { api, version in
            _ = try await api.edit(ListCalls.deleteItemPure(listId: listId, id: item.id), version)
            return { _ in }
        }
    }
}

private func sortedPure(_ lists: [LaterList]) -> [LaterList] {
    byNamePure(lists, \.listName)
}

private let listsPart = "lists"

private func itemsPartPure(_ listId: RecordId) -> String { "items \(listId)" }

private func isSamePartPure(_ before: ListBook, _ after: ListBook, _ part: String) -> Bool {
    guard let listId = numberPure(part) else { return before.lists == after.lists }
    return before.items[listId] == after.items[listId]
}
