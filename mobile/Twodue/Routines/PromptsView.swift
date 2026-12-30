import SwiftUI
import TwodueKit

struct PromptsView: View {
    @Environment(Account.self) private var account
    @Environment(AppModel.self) private var model
    @State private var partial: RoutinePrompt?
    @State private var busyIds: Set<RecordId> = []

    private var routines: RoutineStore { account.routines }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 12) {
                    ForEach(routines.duePrompts) { prompt in card(prompt) }
                }
                .padding(16)
            }
            .accentLine()
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button("Close", systemImage: "chevron.left") { routines.closePrompts() }
                }
                ToolbarItem(placement: .principal) {
                    HeaderTitle(
                        title: routines.duePrompts.count > 1
                            ? "Scheduled Routines" : "Scheduled Routine")
                }
            }
        }
        .sheet(item: $partial) { prompt in
            PartialSheet(prompt: prompt) { stepIds in
                await routines.quickComplete(prompt.routineId, stepIds)
            }
        }
    }

    private func card(_ prompt: RoutinePrompt) -> some View {
        Card {
            VStack(alignment: .leading, spacing: 14) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(prompt.routineName).font(.headline)
                    HStack(spacing: 4) {
                        Text(stepCountPure(prompt.stepCount))
                        if let time = prompt.scheduledTime {
                            Text("·")
                            Label(time.label, systemImage: "clock")
                        }
                    }
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                }
                Grid(horizontalSpacing: 10, verticalSpacing: 10) {
                    GridRow {
                        startButton(prompt)
                        choice(prompt, "Done", "checkmark") {
                            await routines.quickComplete(prompt.routineId, [])
                        }
                    }
                    GridRow {
                        choice(prompt, "Partially Done", "checklist") { partial = prompt }
                        choice(prompt, "Later", "clock.arrow.circlepath") {
                            await routines.dismissPrompt(prompt.routineId)
                        }
                    }
                }
            }
            .disabled(busyIds.contains(prompt.id) || routines.isStarting)
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("prompt")
    }

    private func startButton(_ prompt: RoutinePrompt) -> some View {
        Button {
            Haptics.act()
            Task { await routines.start(prompt.routineId) }
        } label: {
            Label(
                routines.runPure(prompt.routineId) == nil ? "Start" : "Continue",
                systemImage: "play.fill"
            )
            .frame(maxWidth: .infinity)
        }
        .buttonStyle(AccentButtonStyle(accent: model.accent))
    }

    private func choice(
        _ prompt: RoutinePrompt,
        _ label: String,
        _ image: String,
        _ action: @escaping () async -> Void
    ) -> some View {
        Button {
            Haptics.act()
            busyIds.insert(prompt.id)
            Task {
                await action()
                busyIds.remove(prompt.id)
            }
        } label: {
            Label(label, systemImage: image).frame(maxWidth: .infinity)
        }
        .buttonStyle(.bordered)
        .controlSize(.large)
    }
}

struct PartialSheet: View {
    let prompt: RoutinePrompt
    let save: ([RecordId]) async -> Void
    @Environment(Account.self) private var account
    @Environment(\.dismiss) private var dismiss
    @State private var steps: [RoutineStep]?
    @State private var checkedIds: Set<RecordId> = []

    var body: some View {
        NavigationStack {
            Group {
                if let steps {
                    Form {
                        Section("Uncheck any steps you didn't complete") {
                            ForEach(steps) { step in row(step) }
                        }
                    }
                } else {
                    LoadingView()
                }
            }
            .navigationTitle(prompt.routineName)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Mark Done", action: submit).disabled(checkedIds.isEmpty)
                }
            }
        }
        .task {
            guard let loaded = await account.routines.loadSteps(prompt.routineId) else {
                dismiss()
                return
            }
            steps = loaded
            checkedIds = Set(loaded.map(\.id))
        }
    }

    private func row(_ step: RoutineStep) -> some View {
        let isChecked = checkedIds.contains(step.id)
        return Button {
            Haptics.toggle()
            if isChecked { checkedIds.remove(step.id) } else { checkedIds.insert(step.id) }
        } label: {
            HStack(spacing: 12) {
                CheckBox(isChecked: isChecked)
                Text(step.text).frame(maxWidth: .infinity, alignment: .leading)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(step.text)
        .accessibilityAddTraits(isChecked ? .isSelected : [])
    }

    private func submit() {
        guard let steps, !checkedIds.isEmpty else { return }
        Haptics.act()
        dismiss()
        let completed = steps.map(\.id).filter { checkedIds.contains($0) }
        Task { await save(completed) }
    }
}
