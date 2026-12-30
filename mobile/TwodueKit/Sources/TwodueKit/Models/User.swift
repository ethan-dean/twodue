public typealias RecordId = Int32

public struct User: Codable, Equatable, Sendable {
    public let id: RecordId
    public let email: String
    public var timezone: String
    public var accentColor: String?
}

public struct Credentials: Codable, Equatable, Sendable {
    public let token: String
    public var user: User
}

struct Registration: Decodable, Sendable {
    let message: String
}

struct MessageResult: Decodable, Sendable {
    let message: String
}
