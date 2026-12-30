import SwiftUI
import TwodueKit

struct LaterView: View {
    @Environment(Account.self) private var account
    @State private var isAdding = false
    @State private var deleted: LaterList?

    private var lists: ListStore { account.lists }

    var body: some View {
        NavigationStack(path: Bindable(lists).openPath) {
            content
                .header("Later", addLabel: "Add list") { isAdding = true }
                .navigationDestination(for: RecordId.self) { ListDetailView(listId: $0) }
        }
        .sheet(isPresented: $isAdding) {
            TextSheet(
                title: "New List", actionLabel: "Add", prompt: "e.g., Movies to Watch",
                rule: .listName
            ) { name in
                await lists.create(name)
            }
        }
        .confirmationDialog(
            "Delete \(deleted?.listName ?? "this list") and everything in it?",
            isPresented: Binding(get: { deleted != nil }, set: { if !$0 { deleted = nil } }),
            titleVisibility: .visible,
            presenting: deleted
        ) { list in
            Button("Delete List", role: .destructive) {
                Haptics.delete()
                Task { await lists.delete(list) }
            }
        }
    }

    @ViewBuilder
    private var content: some View {
        if lists.isLoaded {
            GeometryReader { geometry in
                List {
                    ForEach(lists.lists) { list in row(list) }
                    EmptySpace(
                        label: "Add list",
                        rowCount: lists.lists.count,
                        listHeight: geometry.size.height,
                        tap: { isAdding = true }
                    )
                }
                .plainList()
                .animation(.easeOut(duration: 0.2), value: lists.lists)
                .refreshable { isAdding = true }
            }
        } else if let failure = lists.failure {
            LoadFailure(message: failure) { await lists.refresh() }
        } else {
            LoadingView()
        }
    }

    private func row(_ list: LaterList) -> some View {
        Button {
            lists.openListId = list.id
        } label: {
            Text(list.listName)
                .fontWeight(.medium)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.vertical, 14)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier("list")
        .plainRow()
        .swipeActions(edge: .trailing, allowsFullSwipe: true) {
            Button("Delete", systemImage: "trash") { deleted = list }.tint(.red)
        }
    }
}
