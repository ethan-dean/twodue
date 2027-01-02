import SwiftUI
import TwodueKit

struct EntryField: View {
    let prompt: String
    let rule: TextRule
    @Binding var text: String
    var isFocusedFirst = true
    let submit: () -> Void
    @FocusState private var isFocused: Bool
    @State private var returnCount: Int32 = 0

    private let charactersLeftShown = 50

    private var typed: Binding<String> {
        Binding(
            get: { text },
            set: { next in
                let isDone = typedPure(next, after: text).isDone
                text = next
                if isDone { returnCount &+= 1 }
            }
        )
    }

    var body: some View {
        VStack(alignment: .trailing, spacing: 4) {
            TextField(prompt, text: typed, axis: .vertical)
                .lineLimit(1...5)
                .submitLabel(.done)
                .focused($isFocused)
                .accessibilityIdentifier(prompt)
                .padding(14)
                .background(Color.gray.opacity(0.15), in: .rect(cornerRadius: 12))
                .onChange(of: text) { previous, next in
                    let joined = typedPure(next, after: previous).text
                    if joined != next { text = joined }
                }
                .onChange(of: returnCount) {
                    text = typedPure(text, after: "").text
                    submit()
                }
            if rule.countPure(text) > rule.charactersMax - charactersLeftShown {
                Text("\(rule.countPure(text)) of \(rule.charactersMax)")
                    .font(.caption)
                    .foregroundStyle(rule.isTooLongPure(text) ? Color.red : Color.secondary)
            }
        }
        .onAppear { isFocused = isFocusedFirst }
    }
}

struct EntrySheet<Content: View>: View {
    let title: String
    let actionLabel: String
    let isAllowed: Bool
    let submit: () -> Void
    @ViewBuilder let content: Content
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) { content }
                    .padding(20)
            }
            .background(Color.background)
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(actionLabel, action: submit).disabled(!isAllowed)
                }
            }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }
}

struct TextSheet: View {
    let title: String
    let actionLabel: String
    let prompt: String
    let rule: TextRule
    @State var text = ""
    var actions: [SheetAction] = []
    let save: (String) async -> Void
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        EntrySheet(
            title: title,
            actionLabel: actionLabel,
            isAllowed: rule.acceptedPure(text) != nil,
            submit: submit
        ) {
            EntryField(prompt: prompt, rule: rule, text: $text, submit: submit)
            SheetActions(actions: actions)
        }
    }

    private func submit() {
        guard let accepted = rule.acceptedPure(text) else { return }
        Haptics.act()
        dismiss()
        Task { await save(accepted) }
    }
}
