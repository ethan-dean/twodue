public enum Recurrence: String, CaseIterable, Sendable {
    case daily = "Daily"
    case weekly = "Weekly"
    case biweekly = "Biweekly"
    case monthly = "Monthly"
    case yearly = "Yearly"

    var words: [String] {
        switch self {
        case .daily: ["every", "day"]
        case .weekly: ["every", "week"]
        case .biweekly: ["every", "other", "week"]
        case .monthly: ["every", "month"]
        case .yearly: ["every", "year"]
        }
    }
}

public func recurrencePhrasePure(_ text: String) -> (recurrence: Recurrence, rest: String)? {
    let words = text.split(whereSeparator: \.isWhitespace)
    for recurrence in Recurrence.allCases {
        let count = recurrence.words.count
        guard words.count >= count, let first = words.suffix(count).first else { continue }
        let isMatch = words.suffix(count).map { $0.lowercased() } == recurrence.words
        let isPreceded = first.startIndex > text.startIndex
        if isMatch && isPreceded {
            return (recurrence, trimmedPure(String(text[..<first.startIndex])))
        }
    }
    return nil
}
