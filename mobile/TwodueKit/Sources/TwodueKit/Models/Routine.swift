public struct Routine: Codable, Hashable, Identifiable, Sendable {
    public let id: RecordId
    public var name: String
    public var stepCount: Int32
}

public struct RoutineStep: Codable, Hashable, Identifiable, Sendable {
    public let id: RecordId
    public var text: String
    public var notes: String?

    public var isUnsaved: Bool { id < 0 }
}

public struct RoutineSchedule: Codable, Hashable, Sendable {
    public let dayOfWeek: Int32
    public let promptTime: TimeOfDay?

    public init(dayOfWeek: Int32, promptTime: TimeOfDay?) {
        precondition((0...6).contains(dayOfWeek))
        self.dayOfWeek = dayOfWeek
        self.promptTime = promptTime
    }
}

public struct RoutineDetail: Codable, Hashable, Sendable {
    public let id: RecordId
    public var name: String
    public var steps: [RoutineStep]
    public var schedules: [RoutineSchedule]
}

public struct RoutinePrompt: Codable, Hashable, Identifiable, Sendable {
    public let routineId: RecordId
    public let routineName: String
    public let stepCount: Int32
    public let scheduledTime: TimeOfDay?

    public var id: RecordId { routineId }
}

public enum StepStatus: String, Codable, Sendable {
    case pending = "PENDING"
    case completed = "COMPLETED"
    case skipped = "SKIPPED"
}

public enum StepAction: String, Sendable {
    case complete
    case skip

    var status: StepStatus { self == .complete ? .completed : .skipped }
}

public struct StepCompletion: Codable, Hashable, Identifiable, Sendable {
    public let stepId: RecordId
    public let stepText: String
    public var stepNotes: String?
    public var status: StepStatus

    public var id: RecordId { stepId }
}

public enum RunStatus: String, Codable, Sendable {
    case inProgress = "IN_PROGRESS"
    case completed = "COMPLETED"
    case abandoned = "ABANDONED"
}

public struct RoutineRun: Codable, Hashable, Identifiable, Sendable {
    public let id: RecordId
    public let routineId: RecordId
    public let routineName: String
    public let status: RunStatus
    public var stepCompletions: [StepCompletion]

    public var doneCount: Int { stepCompletions.count { $0.status != .pending } }
    public var isReadyToFinish: Bool { doneCount == stepCompletions.count }
    public var firstPendingStepId: RecordId? {
        stepCompletions.first { $0.status == .pending }?.stepId
    }
}

public struct StepAnalytics: Codable, Hashable, Identifiable, Sendable {
    public let stepId: RecordId
    public let stepText: String
    public let completedCount: Int32
    public let skippedCount: Int32

    public var id: RecordId { stepId }
    public var completedShare: Double {
        let total = completedCount + skippedCount
        return total == 0 ? 0 : Double(completedCount) / Double(total)
    }
}

public struct RoutineAnalytics: Codable, Hashable, Sendable {
    public let calendarData: [String: RunStatus]
    public let currentStreak: Int32
    public let longestStreak: Int32
    public let completionRate: Double
    public let totalCompletions: Int32
    public let stepAnalytics: [StepAnalytics]

    public func statusPure(on day: Day) -> RunStatus? {
        calendarData[day.text]
    }
}
