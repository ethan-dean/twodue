import SwiftUI
import TwodueKit

struct ScheduleSheet: View {
    let save: ([RoutineSchedule]) async -> Bool
    @Environment(\.dismiss) private var dismiss
    @State private var times: [Int32: TimeOfDay]
    @State private var isSaving = false

    init(schedules: [RoutineSchedule], save: @escaping ([RoutineSchedule]) async -> Bool) {
        self.save = save
        let times = schedules.map { ($0.dayOfWeek, $0.promptTime ?? .morning) }
        _times = State(initialValue: Dictionary(times) { first, _ in first })
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    ForEach(Int32(0)..<7, id: \.self) { weekday in day(weekday) }
                } header: {
                    HStack {
                        Text("Select days and times for routine prompts").textCase(nil)
                        Spacer()
                        Text("\(times.count)/7").accessibilityIdentifier("day-count")
                    }
                }
                Section {
                    Button("All") { selectAll() }
                    Button("None") { times = [:] }
                }
            }
            .navigationTitle("Schedule")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save", action: submit).disabled(isSaving)
                }
            }
        }
        .noticeBanner()
    }

    @ViewBuilder
    private func day(_ weekday: Int32) -> some View {
        let name = weekdayNames[Int(weekday)]
        Toggle(
            name,
            isOn: Binding(
                get: { times[weekday] != nil },
                set: { isOn in times[weekday] = isOn ? .morning : nil }
            )
        )
        .onChange(of: times[weekday] == nil) { Haptics.toggle() }
        if let time = times[weekday] {
            DatePicker(
                "Time",
                selection: Binding(
                    get: { instantPure(time) },
                    set: { times[weekday] = TimeOfDay(instant: $0, timezone: .gmt) }
                ),
                displayedComponents: .hourAndMinute
            )
            .environment(\.timeZone, .gmt)
            .accessibilityLabel("\(name) time")
        }
    }

    private func instantPure(_ time: TimeOfDay) -> Date {
        Date(timeIntervalSince1970: Double(time.minutes) * 60)
    }

    private func selectAll() {
        for weekday in Int32(0)..<7 where times[weekday] == nil {
            times[weekday] = .morning
        }
    }

    private func submit() {
        Haptics.act()
        isSaving = true
        let schedules = times.sorted { $0.key < $1.key }.map {
            RoutineSchedule(dayOfWeek: $0.key, promptTime: $0.value)
        }
        Task {
            if await save(schedules) { dismiss() }
            isSaving = false
        }
    }
}
