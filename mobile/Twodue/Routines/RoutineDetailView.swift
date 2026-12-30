import SwiftUI
import TwodueKit

enum RoutineSheet: Identifiable {
    case addStep
    case editStep(RoutineStep)
    case rename(Routine)
    case schedule([RoutineSchedule])

    var id: String {
        switch self {
        case .addStep: "add"
        case .editStep(let step): "edit \(step.id)"
        case .rename: "rename"
        case .schedule: "schedule"
        }
    }
}

struct RoutineDetailView: View {
    let routineId: RecordId
    @Environment(Account.self) private var account
    @Environment(AppModel.self) private var model
    @State private var sheet: RoutineSheet?
    @State private var isShowingStatistics = false

    private var routines: RoutineStore { account.routines }

    var body: some View {
        content
            .accentLine()
            .toolbar {
                ToolbarItem(placement: .principal) {
                    HeaderTitle(
                        title: routines.routinePure(routineId)?.name ?? "Routines",
                        rename: {
                            sheet = routines.routinePure(routineId).map(RoutineSheet.rename)
                        }
                    )
                }
                ToolbarItemGroup(placement: .topBarTrailing) {
                    Button(
                        isShowingStatistics ? "Steps" : "Statistics",
                        systemImage: isShowingStatistics ? "list.bullet" : "chart.bar"
                    ) {
                        isShowingStatistics.toggle()
                    }
                    SettingsButton()
                }
            }
            .sheet(item: $sheet) { editor($0) }
    }

    @ViewBuilder
    private var content: some View {
        if isShowingStatistics {
            StatisticsView(routineId: routineId, today: account.todos.today)
        } else if let detail = routines.detailPure(routineId) {
            steps(detail)
        } else if let failure = routines.failure {
            LoadFailure(message: failure) { await routines.refresh() }
        } else {
            LoadingView()
        }
    }

    private func steps(_ detail: RoutineDetail) -> some View {
        List {
            schedule(detail).listRowSeparator(.hidden).plainRow()
            actions(detail).listRowSeparator(.hidden).plainRow()
            if detail.steps.isEmpty {
                ContentUnavailableView("No steps yet", systemImage: "list.bullet")
                    .listRowSeparator(.hidden)
                    .plainRow()
            }
            ForEach(Array(detail.steps.enumerated()), id: \.element.id) { index, step in
                row(index, step)
            }
            .onMove { source, offset in
                guard let index = source.first else { return }
                reorder(detail.steps[index], to: offset)
            }
        }
        .plainList()
        .animation(.easeOut(duration: 0.2), value: detail.steps)
        .refreshable { sheet = .addStep }
    }

    private func schedule(_ detail: RoutineDetail) -> some View {
        Button {
            Haptics.act()
            sheet = .schedule(detail.schedules)
        } label: {
            Card {
                HStack(spacing: 14) {
                    Image(systemName: "clock").font(.title3).foregroundStyle(.tint)
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Schedule")
                        Text(scheduleSummaryPure(detail.schedules))
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                    Spacer()
                    Image(systemName: "chevron.right")
                        .font(.footnote.weight(.semibold))
                        .foregroundStyle(.secondary)
                }
            }
        }
        .buttonStyle(.plain)
        .padding(.vertical, 12)
        .accessibilityIdentifier("schedule")
    }

    private func actions(_ detail: RoutineDetail) -> some View {
        HStack {
            Text("Steps").font(.headline)
            Spacer()
            Button("Add", systemImage: "plus") { sheet = .addStep }
                .buttonStyle(.borderless)
                .accessibilityLabel("Add step")
            Button {
                Haptics.act()
                Task { await routines.start(routineId) }
            } label: {
                Label(
                    routines.runPure(routineId) == nil ? "Start" : "Continue",
                    systemImage: "play.fill")
            }
            .buttonStyle(AccentButtonStyle(accent: model.accent))
            .disabled(detail.steps.isEmpty || routines.isStarting)
        }
        .padding(.bottom, 8)
    }

    private func row(_ index: Int, _ step: RoutineStep) -> some View {
        Button {
            sheet = .editStep(step)
        } label: {
            HStack(spacing: 14) {
                Text("\(index + 1)")
                    .fontWeight(.semibold)
                    .foregroundStyle(Color.textPure(on: model.accent))
                    .frame(minWidth: 36, minHeight: 36)
                    .background(Color(model.accent), in: .circle)
                VStack(alignment: .leading, spacing: 2) {
                    Text(step.text)
                    if let notes = step.notes {
                        Text(notes).font(.subheadline).foregroundStyle(.secondary)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.vertical, 8)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(step.text)
        .accessibilityValue(step.notes ?? "")
        .accessibilityIdentifier("step")
        .disabled(step.isUnsaved)
        .plainRow()
        .swipeActions(edge: .trailing, allowsFullSwipe: true) {
            Button("Delete", systemImage: "trash") { delete(step) }.tint(.red)
        }
        .accessibilityAction(named: "Move up") { move(step, up: true) }
        .accessibilityAction(named: "Move down") { move(step, up: false) }
    }

    @ViewBuilder
    private func editor(_ sheet: RoutineSheet) -> some View {
        switch sheet {
        case .addStep:
            StepSheet(step: nil) { text, notes in
                await routines.addStep(routineId, text, notes)
            }
        case .editStep(let step):
            StepSheet(
                step: step,
                actions: SheetAction.arranging(
                    up: { move(step, up: true) },
                    down: { move(step, up: false) },
                    delete: { delete(step) }
                )
            ) { text, notes in
                await routines.editStep(routineId, step, text, notes)
            }
        case .rename(let routine):
            TextSheet(
                title: "Rename Routine", actionLabel: "Save", prompt: "Routine name",
                rule: .routineName, text: routine.name,
                actions: [
                    SheetAction(
                        label: "Delete Routine", image: "trash", role: .destructive,
                        question: "Delete \(routine.name), its steps and its history?",
                        closesSheet: true
                    ) {
                        Haptics.delete()
                        Task { await routines.delete(routine) }
                    }
                ]
            ) { name in
                await routines.rename(routine, name)
            }
        case .schedule(let schedules):
            ScheduleSheet(schedules: schedules) { schedules in
                await routines.setSchedules(routineId, schedules)
            }
        }
    }

    private func move(_ step: RoutineStep, up: Bool) {
        let steps = routines.detailPure(routineId)?.steps ?? []
        guard let index = steps.firstIndex(where: { $0.id == step.id }) else { return }
        guard up ? index > 0 : index < steps.count - 1 else { return }
        reorder(step, to: up ? index - 1 : index + 2)
    }

    private func reorder(_ step: RoutineStep, to offset: Int) {
        Haptics.act()
        Task { await routines.reorderStep(routineId, step, to: offset) }
    }

    private func delete(_ step: RoutineStep) {
        Haptics.delete()
        Task { await routines.deleteStep(routineId, step) }
    }
}

struct StepSheet: View {
    let step: RoutineStep?
    let actions: [SheetAction]
    let save: (String, String) async -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var text: String
    @State private var notes: String

    init(
        step: RoutineStep?, actions: [SheetAction] = [],
        save: @escaping (String, String) async -> Void
    ) {
        self.step = step
        self.actions = actions
        self.save = save
        _text = State(initialValue: step?.text ?? "")
        _notes = State(initialValue: step?.notes ?? "")
    }

    private var isAllowed: Bool {
        TextRule.todoText.acceptedPure(text) != nil && !TextRule.notes.isTooLongPure(notes)
    }

    var body: some View {
        EntrySheet(
            title: step == nil ? "New Step" : "Edit Step",
            actionLabel: step == nil ? "Add" : "Save",
            isAllowed: isAllowed,
            submit: submit
        ) {
            EntryField(prompt: "Step text", rule: .todoText, text: $text, submit: submit)
            EntryField(
                prompt: "Notes (optional)", rule: .notes, text: $notes, isFocusedFirst: false,
                submit: submit)
            SheetActions(actions: actions)
        }
    }

    private func submit() {
        guard isAllowed else { return }
        Haptics.act()
        dismiss()
        Task { await save(text, notes) }
    }
}
