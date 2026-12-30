public struct Month: Hashable, Sendable {
    public let year: Int32
    public let month: Int32

    public init(containing day: Day) {
        let parts = day.parts
        year = parts.year
        month = parts.month
    }

    private init(year: Int32, month: Int32) {
        precondition((1...12).contains(month))
        self.year = year
        self.month = month
    }

    public var next: Month {
        month == 12 ? Month(year: year + 1, month: 1) : Month(year: year, month: month + 1)
    }

    public var previous: Month {
        month == 1 ? Month(year: year - 1, month: 12) : Month(year: year, month: month - 1)
    }

    public var firstDay: Day { Day(year: year, month: month, day: 1) }
    public var lastDay: Day { next.firstDay.addingPure(-1) }

    public var weeks: [[Day?]] {
        let blanks = [Day?](repeating: nil, count: Int(firstDay.weekday))
        let days = (firstDay.number...lastDay.number).map { Optional(Day(number: $0)) }
        let cells = blanks + days
        return stride(from: 0, to: cells.count, by: 7).map { start in
            (start..<start + 7).map { $0 < cells.count ? cells[$0] : nil }
        }
    }
}

public let weekdayNames = [
    "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
]

public let monthNames = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
]

public func scheduleSummaryPure(_ schedules: [RoutineSchedule]) -> String {
    if schedules.isEmpty { return "No schedule set" }
    let days = schedules.filter { $0.promptTime != nil }.map(\.dayOfWeek).sorted()
    if days.isEmpty { return "No prompts scheduled" }
    if days.count == 7 { return "Every day" }
    return days.map { String(weekdayNames[Int($0)].prefix(3)) }.joined(separator: ", ")
}

public func stepCountPure(_ count: Int32) -> String {
    "\(count) \(count == 1 ? "step" : "steps")"
}
