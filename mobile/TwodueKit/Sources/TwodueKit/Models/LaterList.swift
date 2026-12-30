public struct LaterList: Codable, Hashable, Identifiable, Sendable {
    public let id: RecordId
    public var listName: String
}

public struct LaterItem: Codable, Hashable, Identifiable, Sendable {
    public let id: RecordId
    public var text: String
    public var isCompleted: Bool

    public var isUnsaved: Bool { id < 0 }
}
