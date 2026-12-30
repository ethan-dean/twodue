import SwiftUI
import TwodueKit

struct TodoEditor: View {
    let sheet: TodoSheet
    let delete: (Todo) -> Void
    @Environment(Account.self) private var account
    @Environment(\.dismiss) private var dismiss
    @State private var text: String
    @State private var day: Day?

    init(sheet: TodoSheet, delete: @escaping (Todo) -> Void) {
        self.sheet = sheet
        self.delete = delete
        if case .edit(let todo) = sheet {
            _text = State(initialValue: todo.text)
            _day = State(initialValue: todo.assignedDate)
        } else {
            _text = State(initialValue: "")
            _day = State(initialValue: nil)
        }
    }

    private var edited: Todo? {
        if case .edit(let todo) = sheet { todo } else { nil }
    }

    private var recurrence: Recurrence? {
        edited?.isVirtual == true ? nil : recurrencePhrasePure(text)?.recurrence
    }

    var body: some View {
        EntrySheet(
            title: edited == nil ? "New Todo" : "Edit Todo",
            actionLabel: edited == nil ? "Add" : "Save",
            isAllowed: TextRule.todoText.acceptedPure(text) != nil,
            submit: submit
        ) {
            if edited?.isRecurring == true {
                Label(
                    "Changing the text or date takes this out of its recurring series.",
                    systemImage: "exclamationmark.triangle"
                )
                .font(.footnote)
                .foregroundStyle(.orange)
            }
            EntryField(
                prompt: "What needs to be done?", rule: .todoText, text: $text, submit: submit)
            if let recurrence {
                Label("Recurring: \(recurrence.rawValue)", systemImage: "repeat")
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(.blue)
                    .accessibilityIdentifier("recurrence")
            }
            if let edited {
                arrangement(edited)
            } else {
                Text(
                    "Tip: end with \"every day\", \"every week\", \"every other week\", and so on."
                )
                .font(.footnote)
                .foregroundStyle(.secondary)
            }
        }
    }

    @ViewBuilder
    private func arrangement(_ todo: Todo) -> some View {
        DatePicker(
            "Date",
            selection: Binding(
                get: { (day ?? todo.assignedDate).instantPure(in: .current) },
                set: { day = Day(instant: $0, timezone: .current) }
            ),
            displayedComponents: .date
        )
        HStack {
            Button("Move Up", systemImage: "arrow.up") { step(todo, up: true) }
            Spacer()
            Button("Move Down", systemImage: "arrow.down") { step(todo, up: false) }
            Spacer()
            Button("Delete", systemImage: "trash", role: .destructive) {
                dismiss()
                delete(todo)
            }
        }
        .buttonStyle(.bordered)
        .font(.subheadline)
    }

    private func step(_ todo: Todo, up: Bool) {
        let section = todo.isCompleted ? account.todos.finished : account.todos.unfinished
        guard let index = section.firstIndex(where: { $0.id == todo.id }) else { return }
        guard up ? index > 0 : index < section.count - 1 else { return }
        Haptics.act()
        Task { await account.todos.reorder(todo, to: up ? index - 1 : index + 2) }
    }

    private func submit() {
        guard let accepted = TextRule.todoText.acceptedPure(text) else { return }
        Haptics.act()
        dismiss()
        Task { await save(accepted) }
    }

    private func save(_ accepted: String) async {
        switch sheet {
        case .add(let placement):
            await account.todos.add(accepted, placement)
        case .edit(let todo):
            await account.todos.edit(todo, text: accepted, day: day ?? todo.assignedDate)
        }
    }
}
