import SwiftUI
import TwodueKit

struct RoutinesView: View {
    @Environment(Account.self) private var account
    @Environment(AppModel.self) private var model
    @State private var isAdding = false
    @State private var deleted: Routine?

    private var routines: RoutineStore { account.routines }

    var body: some View {
        NavigationStack(path: Bindable(routines).openPath) {
            content
                .header("Routines", addLabel: "Add routine") { isAdding = true }
                .navigationDestination(for: RecordId.self) { RoutineDetailView(routineId: $0) }
        }
        .sheet(isPresented: $isAdding) {
            TextSheet(
                title: "New Routine", actionLabel: "Add", prompt: "Routine name",
                rule: .routineName
            ) { name in
                await routines.create(name)
            }
        }
        .confirmationDialog(
            "Delete \(deleted?.name ?? "this routine"), its steps and its history?",
            isPresented: Binding(get: { deleted != nil }, set: { if !$0 { deleted = nil } }),
            titleVisibility: .visible,
            presenting: deleted
        ) { routine in
            Button("Delete Routine", role: .destructive) {
                Haptics.delete()
                Task { await routines.delete(routine) }
            }
        }
    }

    @ViewBuilder
    private var content: some View {
        if routines.isLoaded {
            GeometryReader { geometry in
                List {
                    ForEach(routines.routines) { routine in row(routine) }
                    EmptySpace(
                        label: "Add routine",
                        rowCount: routines.routines.count,
                        listHeight: geometry.size.height,
                        tap: { isAdding = true }
                    )
                }
                .plainList()
                .animation(.easeOut(duration: 0.2), value: routines.routines)
                .refreshable { isAdding = true }
            }
        } else if let failure = routines.failure {
            LoadFailure(message: failure) { await routines.refresh() }
        } else {
            LoadingView()
        }
    }

    private func row(_ routine: Routine) -> some View {
        HStack {
            Button {
                routines.openRoutineId = routine.id
            } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text(routine.name).fontWeight(.medium)
                    Text(stepCountPure(routine.stepCount))
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.vertical, 12)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(routine.name)
            .accessibilityValue(stepCountPure(routine.stepCount))
            .accessibilityIdentifier("routine")
            startButton(routine)
        }
        .plainRow()
        .swipeActions(edge: .trailing, allowsFullSwipe: true) {
            Button("Delete", systemImage: "trash") { deleted = routine }.tint(.red)
        }
    }

    @ViewBuilder
    private func startButton(_ routine: Routine) -> some View {
        let isRunning = routines.runPure(routine.id) != nil
        if isRunning {
            Text("In Progress")
                .font(.caption.weight(.semibold))
                .padding(.horizontal, 8)
                .padding(.vertical, 4)
                .foregroundStyle(Color.textPure(on: model.accent))
                .background(Color(model.accent), in: .capsule)
        }
        Button {
            Haptics.act()
            Task { await routines.start(routine.id) }
        } label: {
            Image(systemName: isRunning ? "play.fill" : "play.circle")
                .font(.title2)
                .foregroundStyle(.tint)
                .padding(8)
        }
        .buttonStyle(.plain)
        .disabled(routines.isStarting || (routine.stepCount == 0 && !isRunning))
        .accessibilityLabel("\(isRunning ? "Continue" : "Start") \(routine.name)")
    }
}
