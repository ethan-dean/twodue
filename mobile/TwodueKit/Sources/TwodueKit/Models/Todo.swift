public struct Todo: Codable, Hashable, Identifiable, Sendable {
    public let recordId: RecordId?
    public var text: String
    public var assignedDate: Day
    public let instanceDate: Day
    public let recurringTodoId: RecordId?
    public var isCompleted: Bool
    public var isRolledOver: Bool
    public let isVirtual: Bool

    enum CodingKeys: String, CodingKey {
        case recordId = "id"
        case text, assignedDate, instanceDate, recurringTodoId
        case isCompleted, isRolledOver, isVirtual
    }

    public var id: String {
        if let recurringTodoId, !isUnsaved {
            return "recurring-\(recurringTodoId)-\(instanceDate.text)"
        }
        guard let recordId else { preconditionFailure("a plain todo has an id") }
        return "todo-\(recordId)"
    }

    public var isRecurring: Bool { recurringTodoId != nil }
    public var isUnsaved: Bool { recordId.map { $0 < 0 } ?? false }

    static func unsavedPure(id: RecordId, text: String, day: Day) -> Todo {
        precondition(id < 0)
        let phrase = recurrencePhrasePure(text)
        return Todo(
            recordId: id,
            text: phrase?.rest ?? text,
            assignedDate: day,
            instanceDate: day,
            recurringTodoId: phrase == nil ? nil : id,
            isCompleted: false,
            isRolledOver: false,
            isVirtual: false
        )
    }
}

public enum DeletionScope: Sendable {
    case instance
    case allFuture
}
