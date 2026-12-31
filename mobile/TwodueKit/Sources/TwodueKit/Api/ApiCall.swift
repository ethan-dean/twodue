import Foundation

public enum ApiFailure: Error, Equatable, Sendable {
    case unreachable
    case unauthenticated
    case refused(String)

    public var message: String {
        switch self {
        case .unreachable: "Could not reach the server. Please try again."
        case .unauthenticated: "Please sign in again."
        case .refused(let message): message
        }
    }

    static let unexpected = ApiFailure.refused("An unexpected error occurred.")
}

public func failureMessagePure(_ error: any Error) -> String {
    (error as? ApiFailure ?? .unexpected).message
}

enum Argument: Encodable, Sendable {
    case text(String)
    case number(Int32)
    case flag(Bool)
    case numbers([Int32])
    case schedules([RoutineSchedule])
    case null

    static func id(_ id: RecordId) -> Argument { .number(id) }
    static func day(_ day: Day) -> Argument { .text(day.text) }
    static func optional(_ text: String?) -> Argument { text.map(Argument.text) ?? .null }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        switch self {
        case .text(let value): try container.encode(value)
        case .number(let value): try container.encode(value)
        case .flag(let value): try container.encode(value)
        case .numbers(let value): try container.encode(value)
        case .schedules(let value): try container.encode(value)
        case .null: try container.encodeNil()
        }
    }
}

struct ApiCall<Value: Decodable & Sendable>: Sendable {
    let operation: Operation
    let variables: [String: Argument]

    init(_ operation: Operation, _ variables: [String: Argument] = [:]) {
        self.operation = operation
        self.variables = variables
    }

    func versionedPure(_ version: Int32) -> ApiCall {
        precondition(version > 0)
        precondition(variables["version"] == nil)
        return ApiCall(operation, variables.merging(["version": .number(version)]) { $1 })
    }

    func bodyPure() throws -> Data {
        try JSONEncoder().encode(
            RequestBody(extensions: OperationReference(operation), variables: variables))
    }
}

struct OperationReference: Encodable {
    let id: String

    init(_ operation: Operation) {
        id = operation.rawValue
    }
}

struct Versioned<Value: Decodable & Sendable>: Decodable, Sendable {
    let version: Int32
    let data: Value
}

private struct RequestBody: Encodable {
    let extensions: OperationReference
    let variables: [String: Argument]
}

struct FieldName: CodingKey {
    let stringValue: String
    var intValue: Int? { nil }

    init(stringValue: String) { self.stringValue = stringValue }
    init?(intValue: Int) { nil }
}

struct ReplyError: Decodable, Sendable {
    struct Extensions: Decodable, Sendable {
        let code: String?
    }

    let message: String
    let extensions: Extensions?

    var failure: ApiFailure {
        extensions?.code == "UNAUTHENTICATED" ? .unauthenticated : .refused(message)
    }
}

struct ReplyErrors: Decodable, Sendable {
    let errors: [ReplyError]?
}

struct ReplyData: Decodable {
    let data: KeyedDecodingContainer<FieldName>

    enum CodingKeys: CodingKey { case data }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        data = try container.nestedContainer(keyedBy: FieldName.self, forKey: .data)
    }
}

func replyValuePure<Value: Decodable & Sendable>(
    _ data: Data, _ call: ApiCall<Value>
) throws(ApiFailure) -> Value {
    let decoder = JSONDecoder()
    guard let reply = try? decoder.decode(ReplyErrors.self, from: data) else {
        throw ApiFailure.refused("Server error. Please try again later.")
    }
    if let failure = reply.errors?.first?.failure { throw failure }
    do {
        let container = try decoder.decode(ReplyData.self, from: data).data
        return try container.decode(Value.self, forKey: FieldName(stringValue: "\(call.operation)"))
    } catch {
        throw ApiFailure.unexpected
    }
}
