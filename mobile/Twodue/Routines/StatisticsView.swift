import SwiftUI
import TwodueKit

private struct AnalyticsRequest: Equatable {
    let month: Month
    let isMissing: Bool
}

struct StatisticsView: View {
    let routineId: RecordId
    let today: Day
    @Environment(Account.self) private var account
    @Environment(AppModel.self) private var model
    @State private var month: Month

    init(routineId: RecordId, today: Day) {
        self.routineId = routineId
        self.today = today
        _month = State(initialValue: Month(containing: today))
    }

    private var analytics: RoutineAnalytics? {
        account.routines.analyticsPure(routineId, month)
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                if let analytics { totals(analytics) }
                calendar
                if let steps = analytics?.stepAnalytics, !steps.isEmpty { performance(steps) }
            }
            .padding(16)
        }
        .background(Color.background)
        .task(id: AnalyticsRequest(month: month, isMissing: analytics == nil)) {
            await account.routines.readAnalytics(routineId, month)
        }
    }

    private func totals(_ analytics: RoutineAnalytics) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Statistics").font(.title3.weight(.semibold))
            LazyVGrid(columns: [GridItem(spacing: 12), GridItem(spacing: 12)], spacing: 12) {
                total("Current Streak", "\(analytics.currentStreak)", "flame.fill", .orange)
                total("Longest Streak", "\(analytics.longestStreak)", "trophy.fill", .yellow)
                total(
                    "Completion Rate", "\(Int(analytics.completionRate.rounded()))%",
                    "chart.pie.fill", Color(model.accent))
                total(
                    "Total Completions", "\(analytics.totalCompletions)", "checkmark.circle.fill",
                    .blue)
            }
        }
    }

    private func total(
        _ label: String, _ value: String, _ image: String, _ color: Color
    ) -> some View {
        Card {
            VStack(spacing: 6) {
                Image(systemName: image).font(.title).foregroundStyle(color)
                Text(value).font(.title2.weight(.bold)).foregroundStyle(color)
                Text(label)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
            }
            .frame(maxWidth: .infinity)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(label)
        .accessibilityValue(value)
    }

    private var calendar: some View {
        VStack(spacing: 12) {
            HStack {
                Button("Previous month", systemImage: "chevron.left") { month = month.previous }
                Spacer()
                Text(verbatim: "\(monthNames[Int(month.month) - 1]) \(month.year)")
                    .font(.title3.weight(.semibold))
                    .accessibilityIdentifier("month")
                Spacer()
                Button("Next month", systemImage: "chevron.right") { month = month.next }
            }
            .labelStyle(.iconOnly)
            Card { grid }
            HStack(spacing: 16) {
                legend("Completed", Color(model.accent))
                legend("Abandoned", .red)
                legend("No data", .gray.opacity(0.4))
            }
            .frame(maxWidth: .infinity)
        }
    }

    private var grid: some View {
        Grid(horizontalSpacing: 0, verticalSpacing: 6) {
            GridRow {
                ForEach(weekdayNames, id: \.self) { name in
                    Text(name.prefix(1))
                        .font(.footnote.weight(.bold))
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity)
                        .accessibilityLabel(name)
                }
            }
            ForEach(Array(month.weeks.enumerated()), id: \.offset) { _, week in
                GridRow {
                    ForEach(Array(week.enumerated()), id: \.offset) { _, day in
                        if let day { cell(day) } else { Color.clear.frame(height: 36) }
                    }
                }
            }
        }
    }

    private func cell(_ day: Day) -> some View {
        let status = analytics?.statusPure(on: day)
        let isToday = day == today
        return VStack(spacing: 2) {
            Text(verbatim: "\(day.parts.day)")
                .font(.footnote.weight(isToday ? .bold : .regular))
                .foregroundStyle(isToday ? Color(model.accent) : Color.primary)
            Circle().fill(dotColor(status)).frame(width: 6, height: 6)
        }
        .frame(maxWidth: .infinity, minHeight: 36)
        .overlay {
            if isToday { Circle().strokeBorder(Color(model.accent), lineWidth: 2) }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(monthNames[Int(month.month) - 1]) \(day.parts.day)")
        .accessibilityValue(statusLabelPure(status))
    }

    private func dotColor(_ status: RunStatus?) -> Color {
        switch status {
        case .completed: Color(model.accent)
        case .abandoned: .red
        default: .clear
        }
    }

    private func statusLabelPure(_ status: RunStatus?) -> String {
        switch status {
        case .completed: "Completed"
        case .abandoned: "Abandoned"
        default: "No data"
        }
    }

    private func legend(_ label: String, _ color: Color) -> some View {
        HStack(spacing: 4) {
            Circle().fill(color).frame(width: 12, height: 12)
            Text(label).font(.caption).foregroundStyle(.secondary)
        }
    }

    private func performance(_ steps: [StepAnalytics]) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Step Performance").font(.title3.weight(.semibold))
            Card {
                VStack(alignment: .leading, spacing: 14) {
                    ForEach(steps) { step in
                        VStack(alignment: .leading, spacing: 6) {
                            Text(step.stepText)
                            ProgressView(value: step.completedShare)
                            Text("\(step.completedCount) completed • \(step.skippedCount) skipped")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                }
            }
        }
    }
}
