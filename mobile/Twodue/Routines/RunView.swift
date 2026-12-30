import SwiftUI
import TwodueKit

struct RunView: View {
    let routineId: RecordId
    @Environment(Account.self) private var account
    @Environment(AppModel.self) private var model
    @State private var selectedStepId: RecordId?
    @State private var notesDraft: String?
    @State private var isAbandoning = false

    private var routines: RoutineStore { account.routines }

    var body: some View {
        NavigationStack {
            content
                .accentLine()
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) {
                        Button("Close", systemImage: "chevron.left") { routines.closeRun() }
                    }
                    ToolbarItem(placement: .principal) {
                        HeaderTitle(title: routines.openRun?.routineName ?? "Loading")
                    }
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Abandon routine", systemImage: "flag.fill") { isAbandoning = true }
                            .tint(.red)
                    }
                }
        }
        .confirmationDialog(
            "Are you sure you want to abandon this routine? Your progress will be lost.",
            isPresented: $isAbandoning,
            titleVisibility: .visible
        ) {
            Button("Abandon", role: .destructive, action: abandon)
        }
    }

    @ViewBuilder
    private var content: some View {
        if let run = routines.openRun {
            VStack(spacing: 0) {
                progress(run)
                ScrollView {
                    VStack(spacing: 12) {
                        ForEach(Array(run.stepCompletions.enumerated()), id: \.element.id) {
                            index, step in card(index, step, run)
                        }
                    }
                    .padding(16)
                }
                if run.isReadyToFinish { finishButton(run) }
            }
            .animation(.easeInOut(duration: 0.2), value: run)
            .animation(.easeInOut(duration: 0.2), value: selectedStepId)
        } else {
            LoadingView()
        }
    }

    private func progress(_ run: RoutineRun) -> some View {
        let total = run.stepCompletions.count
        return VStack(spacing: 8) {
            HStack {
                Text("Progress")
                Spacer()
                Text("\(run.doneCount) of \(total)").accessibilityIdentifier("progress")
            }
            .font(.headline)
            ProgressView(value: Double(run.doneCount), total: Double(max(total, 1)))
                .scaleEffect(x: 1, y: 2)
                .accessibilityHidden(true)
        }
        .padding(16)
        .background(Color(model.accent).opacity(0.1))
    }

    private func card(_ index: Int, _ step: StepCompletion, _ run: RoutineRun) -> some View {
        let isOpen = (selectedStepId ?? run.firstPendingStepId) == step.stepId
        return Card {
            VStack(alignment: .leading, spacing: 12) {
                Button {
                    guard notesDraft == nil else { return }
                    Haptics.toggle()
                    selectedStepId = step.stepId
                } label: {
                    HStack(spacing: 12) {
                        mark(index, step.status)
                        Text(step.stepText)
                            .fontWeight(isOpen ? .bold : .regular)
                            .strikethrough(step.status != .pending)
                            .foregroundStyle(step.status == .pending ? .primary : .secondary)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(step.stepText)
                .accessibilityValue(step.status.rawValue.capitalized)
                .accessibilityIdentifier("run-step")
                if isOpen {
                    notes(step)
                    actions(step, run)
                } else if let notes = step.stepNotes {
                    Text(notes).font(.subheadline).italic().foregroundStyle(.secondary)
                }
            }
        }
        .overlay {
            if isOpen {
                RoundedRectangle(cornerRadius: 14)
                    .strokeBorder(Color(model.accent), lineWidth: 2)
            }
        }
    }

    private func mark(_ index: Int, _ status: StepStatus) -> some View {
        Group {
            switch status {
            case .pending: Text("\(index + 1)").foregroundStyle(.primary)
            case .completed:
                Image(systemName: "checkmark").foregroundStyle(Color.textPure(on: model.accent))
            case .skipped: Image(systemName: "forward.end.fill").foregroundStyle(.white)
            }
        }
        .font(.subheadline.weight(.bold))
        .frame(minWidth: 32, minHeight: 32)
        .background(markColor(status), in: .circle)
    }

    private func markColor(_ status: StepStatus) -> Color {
        switch status {
        case .pending: .gray.opacity(0.3)
        case .completed: Color(model.accent)
        case .skipped: .orange
        }
    }

    @ViewBuilder
    private func notes(_ step: StepCompletion) -> some View {
        if let notesDraft {
            EntryField(
                prompt: "Add notes for this step...",
                rule: .notes,
                text: Binding(get: { notesDraft }, set: { self.notesDraft = $0 }),
                submit: { saveNotes(step) }
            )
            HStack {
                Spacer()
                Button("Cancel") { self.notesDraft = nil }
                Button("Save") { saveNotes(step) }
                    .fontWeight(.semibold)
                    .disabled(TextRule.notes.isTooLongPure(notesDraft))
            }
        } else {
            Button {
                notesDraft = step.stepNotes ?? ""
            } label: {
                HStack {
                    Text(step.stepNotes ?? "Add notes...")
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Image(systemName: "pencil").foregroundStyle(.secondary)
                }
                .padding(12)
                .background(Color.gray.opacity(0.12), in: .rect(cornerRadius: 8))
            }
            .buttonStyle(.plain)
            .accessibilityLabel(step.stepNotes ?? "Add notes")
            .accessibilityHint("Edits the notes")
            .accessibilityIdentifier("notes")
        }
    }

    private func actions(_ step: StepCompletion, _ run: RoutineRun) -> some View {
        HStack(spacing: 12) {
            Button {
                set(step, run, .complete)
            } label: {
                Label("Complete", systemImage: "checkmark").frame(maxWidth: .infinity)
            }
            .buttonStyle(AccentButtonStyle(accent: model.accent))
            Button {
                set(step, run, .skip)
            } label: {
                Label("Skip", systemImage: "forward.end").frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
            .controlSize(.large)
            .tint(.orange)
        }
        .disabled(notesDraft != nil)
    }

    private func finishButton(_ run: RoutineRun) -> some View {
        Button {
            Haptics.act()
            Task { await routines.finish(run) }
        } label: {
            Label("Finish Routine", systemImage: "party.popper")
                .font(.title3)
                .frame(maxWidth: .infinity)
        }
        .buttonStyle(AccentButtonStyle(accent: model.accent))
        .padding(16)
    }

    private func set(_ step: StepCompletion, _ run: RoutineRun, _ action: StepAction) {
        Haptics.act()
        selectedStepId = nil
        Task { await routines.setStep(run, step.stepId, action) }
    }

    private func saveNotes(_ step: StepCompletion) {
        guard let text = notesDraft, !TextRule.notes.isTooLongPure(text) else { return }
        Haptics.act()
        notesDraft = nil
        Task { await routines.setNotes(routineId, step.stepId, from: step.stepNotes, to: text) }
    }

    private func abandon() {
        guard let run = routines.openRun else { return }
        Haptics.delete()
        Task { await routines.abandon(run) }
    }
}
