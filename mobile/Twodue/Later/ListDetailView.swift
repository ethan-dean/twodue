import SwiftUI
import TwodueKit

enum ItemSheet: Identifiable {
    case add(Placement)
    case edit(LaterItem)
    case rename(LaterList)

    var id: String {
        switch self {
        case .add: "add"
        case .edit(let item): "edit \(item.id)"
        case .rename: "rename"
        }
    }
}

struct ListDetailView: View {
    let listId: RecordId
    @Environment(Account.self) private var account
    @State private var sheet: ItemSheet?

    private var lists: ListStore { account.lists }

    var body: some View {
        content
            .header(
                lists.listPure(listId)?.listName ?? "Later",
                rename: { sheet = lists.listPure(listId).map(ItemSheet.rename) },
                addLabel: "Add item",
                add: { sheet = .add(.afterUnfinished) }
            )
            .sheet(item: $sheet) { editor($0) }
    }

    @ViewBuilder
    private var content: some View {
        if let items = lists.itemsPure(listId) {
            GeometryReader { geometry in
                List {
                    ForEach(items) { item in row(item) }
                        .onMove { source, offset in
                            guard let index = source.first else { return }
                            reorder(items[index], to: offset)
                        }
                    EmptySpace(
                        label: "Add item",
                        rowCount: items.count,
                        listHeight: geometry.size.height,
                        tap: { sheet = .add(.afterUnfinished) }
                    )
                }
                .plainList()
                .animation(.easeOut(duration: 0.2), value: items)
                .refreshable { sheet = .add(.first) }
            }
        } else if let failure = lists.failure {
            LoadFailure(message: failure) { await lists.refresh() }
        } else {
            LoadingView()
        }
    }

    private func row(_ item: LaterItem) -> some View {
        CheckRow(
            text: item.text,
            isChecked: item.isCompleted,
            toggle: {
                Haptics.toggle()
                Task { await lists.setCompleted(listId, item, !item.isCompleted) }
            },
            edit: { sheet = .edit(item) },
            badges: {}
        )
        .opacity(item.isUnsaved ? 0.5 : 1)
        .disabled(item.isUnsaved)
        .plainRow()
        .swipeActions(edge: .trailing, allowsFullSwipe: true) {
            Button("Delete", systemImage: "trash") { delete(item) }.tint(.red)
        }
        .accessibilityAction(named: "Move up") { step(item, up: true) }
        .accessibilityAction(named: "Move down") { step(item, up: false) }
    }

    @ViewBuilder
    private func editor(_ sheet: ItemSheet) -> some View {
        switch sheet {
        case .add(let placement):
            TextSheet(
                title: "New Item", actionLabel: "Add", prompt: "Enter item text...",
                rule: .todoText
            ) { text in
                await lists.addItem(listId, text, placement)
            }
        case .edit(let item):
            TextSheet(
                title: "Edit Item", actionLabel: "Save", prompt: "Enter item text...",
                rule: .todoText, text: item.text,
                actions: SheetAction.arranging(
                    up: { step(item, up: true) },
                    down: { step(item, up: false) },
                    delete: { delete(item) }
                )
            ) { text in
                await lists.setText(listId, item, text)
            }
        case .rename(let list):
            TextSheet(
                title: "Rename List", actionLabel: "Save", prompt: "List name",
                rule: .listName, text: list.listName,
                actions: [
                    SheetAction(
                        label: "Delete List", image: "trash", role: .destructive,
                        question: "Delete \(list.listName) and everything in it?",
                        closesSheet: true
                    ) {
                        Haptics.delete()
                        Task { await lists.delete(list) }
                    }
                ]
            ) { name in
                await lists.rename(list, name)
            }
        }
    }

    private func step(_ item: LaterItem, up: Bool) {
        let items = lists.itemsPure(listId) ?? []
        guard let index = items.firstIndex(where: { $0.id == item.id }) else { return }
        guard up ? index > 0 : index < items.count - 1 else { return }
        reorder(item, to: up ? index - 1 : index + 2)
    }

    private func reorder(_ item: LaterItem, to offset: Int) {
        Haptics.act()
        Task { await lists.reorder(listId, item, to: offset) }
    }

    private func delete(_ item: LaterItem) {
        Haptics.delete()
        Task { await lists.deleteItem(listId, item) }
    }
}
