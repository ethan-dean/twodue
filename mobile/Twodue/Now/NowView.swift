import SwiftUI
import TwodueKit
import UniformTypeIdentifiers

enum TodoSheet: Identifiable {
    case add(Placement)
    case edit(Todo)

    var id: String {
        switch self {
        case .add: "add"
        case .edit(let todo): todo.id
        }
    }
}

struct NowView: View {
    let tapCount: Int32
    @Environment(Account.self) private var account
    @State private var sheet: TodoSheet?
    @State private var deleted: Todo?

    private var todos: TodoStore { account.todos }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                content
                DayStrip(
                    today: todos.today,
                    selected: todos.selectedDay,
                    centerCount: tapCount,
                    select: { day in Task { await todos.select(day) } },
                    drop: moveDragged
                )
            }
            .header("Now", addLabel: "Add todo") { sheet = .add(.afterUnfinished) }
        }
        .sheet(item: $sheet) { sheet in
            TodoEditor(sheet: sheet) { todo in delete(todo) }
        }
        .confirmationDialog(
            "This is a recurring todo. What would you like to do?",
            isPresented: Binding(get: { deleted != nil }, set: { if !$0 { deleted = nil } }),
            titleVisibility: .visible,
            presenting: deleted
        ) { todo in
            Button("Delete This Instance") { delete(todo, .instance) }
            Button("Delete All Future", role: .destructive) { delete(todo, .allFuture) }
        }
    }

    @ViewBuilder
    private var content: some View {
        if todos.isLoaded {
            list
        } else if let failure = todos.failure {
            LoadFailure(message: failure) { await todos.refresh() }
        } else {
            LoadingView()
        }
    }

    private var list: some View {
        GeometryReader { geometry in
            List {
                section(todos.unfinished)
                section(todos.finished)
                EmptySpace(
                    label: "Add todo",
                    rowCount: todos.unfinished.count + todos.finished.count,
                    listHeight: geometry.size.height,
                    swipe: { days in
                        Task { await todos.select(todos.selectedDay.addingPure(days)) }
                    },
                    tap: { sheet = .add(.afterUnfinished) }
                )
            }
            .plainList()
            .animation(.easeOut(duration: 0.2), value: todos.unfinished)
            .animation(.easeOut(duration: 0.2), value: todos.finished)
            .refreshable { sheet = .add(.first) }
        }
    }

    private func section(_ section: [Todo]) -> some View {
        ForEach(section) { todo in
            row(todo).onDrag { NSItemProvider(object: todo.id as NSString) }
        }
        .onMove { source, offset in
            guard let index = source.first else { return }
            reorder(section[index], to: offset)
        }
        .onInsert(of: [UTType.text]) { offset, providers in
            readDragged(providers) { id in
                guard let todo = section.first(where: { $0.id == id }) else { return }
                reorder(todo, to: offset)
            }
        }
    }

    private func row(_ todo: Todo) -> some View {
        CheckRow(
            text: todo.text,
            isChecked: todo.isCompleted,
            toggle: {
                Haptics.toggle()
                Task { await todos.setCompleted(todo, !todo.isCompleted) }
            },
            edit: { sheet = .edit(todo) },
            badges: {
                if todo.isRecurring { Badge(label: "Recurring", image: "repeat", color: .blue) }
                if todo.isRolledOver {
                    Badge(label: "Rolled over", image: "clock.arrow.circlepath", color: .orange)
                }
            }
        )
        .opacity(todo.isUnsaved ? 0.5 : 1)
        .disabled(todo.isUnsaved)
        .plainRow()
        .swipeActions(edge: .leading, allowsFullSwipe: true) {
            Button("Next day", systemImage: "arrow.right") { moveToNextDay(todo) }.tint(.blue)
        }
        .swipeActions(edge: .trailing, allowsFullSwipe: true) {
            Button("Delete", systemImage: "trash") { delete(todo) }.tint(.red)
        }
        .accessibilityAction(named: "Move to next day") { moveToNextDay(todo) }
    }

    private func reorder(_ todo: Todo, to offset: Int) {
        Haptics.act()
        Task { await todos.reorder(todo, to: offset) }
    }

    private func moveToNextDay(_ todo: Todo) {
        Haptics.act()
        Task { await todos.move(todo, to: todo.assignedDate.addingPure(1)) }
    }

    private func moveDragged(_ providers: [NSItemProvider], to day: Day) {
        readDragged(providers) { id in
            guard let todo = todos.todoPure(id), day != todo.assignedDate else { return }
            Haptics.act()
            Task { await todos.move(todo, to: day) }
        }
    }

    private func readDragged(
        _ providers: [NSItemProvider], then act: @escaping @MainActor @Sendable (String) -> Void
    ) {
        guard let provider = providers.first else { return }
        _ = provider.loadObject(ofClass: String.self) { id, _ in
            guard let id else { return }
            Task { @MainActor in act(id) }
        }
    }

    private func delete(_ todo: Todo) {
        if todo.isRecurring {
            deleted = todo
        } else {
            delete(todo, .instance)
        }
    }

    private func delete(_ todo: Todo, _ scope: DeletionScope) {
        Haptics.delete()
        Task { await todos.delete(todo, scope) }
    }
}
