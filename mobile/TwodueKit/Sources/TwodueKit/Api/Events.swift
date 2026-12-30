import Foundation

struct TodoEvent: Decodable, Sendable {
    enum Kind: String, Decodable, Sendable {
        case todosChanged = "TODOS_CHANGED"
        case recurringChanged = "RECURRING_CHANGED"
    }

    struct Details: Decodable, Sendable { let date: Day? }

    let type: Kind
    let data: Details
}

struct ListEvent: Decodable, Sendable {
    enum Action: String, Decodable, Sendable {
        case listCreated = "LIST_CREATED"
        case listUpdated = "LIST_UPDATED"
        case listDeleted = "LIST_DELETED"
        case itemsUpdated = "TODOS_UPDATED"
    }

    struct Details: Decodable, Sendable {
        let listId: RecordId?
        let action: Action
    }

    let data: Details
}

struct RoutineEvent: Decodable, Sendable {
    enum Action: String, Decodable, Sendable {
        case created = "ROUTINE_CREATED"
        case updated = "ROUTINE_UPDATED"
        case deleted = "ROUTINE_DELETED"
        case runStarted = "EXECUTION_STARTED"
        case runCompleted = "EXECUTION_COMPLETED"
        case runAbandoned = "EXECUTION_ABANDONED"
        case stepCompleted = "STEP_COMPLETED"
    }

    struct Details: Decodable, Sendable {
        let routineId: RecordId?
        let action: Action
    }

    let data: Details
}

enum LiveEvent: Sendable {
    case todo(TodoEvent)
    case list(ListEvent)
    case routine(RoutineEvent)
}

enum Subscription: String, CaseIterable, Sendable {
    case todoEvents
    case laterListEvents
    case routineEvents

    var document: String {
        switch self {
        case .todoEvents: "subscription { todoEvents { type data { date } } }"
        case .laterListEvents: "subscription { laterListEvents { data { listId action } } }"
        case .routineEvents: "subscription { routineEvents { data { routineId action } } }"
        }
    }

    func eventPure(_ data: Data) throws -> LiveEvent {
        switch self {
        case .todoEvents: .todo(try payloadPure(data))
        case .laterListEvents: .list(try payloadPure(data))
        case .routineEvents: .routine(try payloadPure(data))
        }
    }

    private func payloadPure<Event: Decodable & Sendable>(_ data: Data) throws -> Event {
        let decoder = JSONDecoder()
        let errors = try decoder.decode(EventPayload<ReplyErrors>.self, from: data).payload.errors
        if let failure = errors?.first?.failure { throw failure }
        let reply = try decoder.decode(EventPayload<ReplyData>.self, from: data).payload
        return try reply.data.decode(Event.self, forKey: FieldName(stringValue: rawValue))
    }
}

private struct EventPayload<Payload: Decodable>: Decodable {
    let payload: Payload
}

struct SocketMessage: Decodable, Sendable {
    let type: String
    let id: String?
}
