import SwiftUI

struct SheetAction: Identifiable {
    let label: String
    let image: String
    var role: ButtonRole?
    var question: String?
    var closesSheet = false
    let run: () -> Void

    var id: String { label }

    static func arranging(
        up: @escaping () -> Void, down: @escaping () -> Void, delete: @escaping () -> Void
    ) -> [SheetAction] {
        [
            SheetAction(label: "Move Up", image: "arrow.up", run: up),
            SheetAction(label: "Move Down", image: "arrow.down", run: down),
            SheetAction(
                label: "Delete",
                image: "trash",
                role: .destructive,
                closesSheet: true,
                run: delete
            ),
        ]
    }
}

struct SheetActions: View {
    let actions: [SheetAction]
    @Environment(\.dismiss) private var dismiss
    @State private var asked: SheetAction?

    var body: some View {
        HStack {
            ForEach(actions) { action in
                Button(action.label, systemImage: action.image, role: action.role) {
                    if action.question == nil { run(action) } else { asked = action }
                }
            }
        }
        .buttonStyle(.bordered)
        .font(.subheadline)
        .confirmationDialog(
            asked?.question ?? "",
            isPresented: Binding(get: { asked != nil }, set: { if !$0 { asked = nil } }),
            titleVisibility: .visible,
            presenting: asked
        ) { action in
            Button(action.label, role: action.role) { run(action) }
        }
    }

    private func run(_ action: SheetAction) {
        if action.closesSheet { dismiss() }
        action.run()
    }
}
