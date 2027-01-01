public enum Limits {
    public static let textCharacters = 500
    public static let notesCharacters = 10_000
    public static let listNameCharacters = 100
    public static let routineNameCharacters = 255
    static let unsavedChanges = 100
    static let daysPerRead: Int32 = 62
    static let routinesWithRuns = 100
}

public struct TextRule: Sendable {
    public static let todoText = TextRule(charactersMax: Limits.textCharacters)
    public static let notes = TextRule(charactersMax: Limits.notesCharacters)
    public static let listName = TextRule(charactersMax: Limits.listNameCharacters)
    public static let routineName = TextRule(charactersMax: Limits.routineNameCharacters)

    public let charactersMax: Int

    public func countPure(_ text: String) -> Int {
        trimmedPure(text).unicodeScalars.count
    }

    public func isTooLongPure(_ text: String) -> Bool {
        countPure(text) > charactersMax
    }

    public func acceptedPure(_ text: String) -> String? {
        let trimmed = trimmedPure(text)
        return trimmed.isEmpty || isTooLongPure(trimmed) ? nil : trimmed
    }
}

public func trimmedPure(_ text: String) -> String {
    let start = text.drop { $0.isWhitespace }
    guard let last = start.lastIndex(where: { !$0.isWhitespace }) else { return "" }
    return String(start[...last])
}

private let keysTogetherMax = 4

public func typedPure(_ text: String, after previous: String) -> (text: String, isDone: Bool) {
    guard text.contains(where: \.isNewline) else { return (text, false) }
    let joined = text.split(whereSeparator: \.isNewline).joined(separator: " ")
    let addedCount = text.count - previous.count
    let isAtEdge = addedCount == 1 || text.last?.isNewline == true
    let isShort = (1...keysTogetherMax).contains(addedCount)
    return (joined, isShort && isAtEdge && joined.count < text.count)
}
