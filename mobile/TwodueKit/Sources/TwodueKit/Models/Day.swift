import Foundation

public struct Day: Hashable, Comparable, Sendable {
    public let number: Int32

    public init(number: Int32) {
        self.number = number
    }

    public init(year: Int32, month: Int32, day: Int32) {
        precondition((1...12).contains(month))
        precondition((1...31).contains(day))
        let shiftedYear = month <= 2 ? year - 1 : year
        let era = (shiftedYear >= 0 ? shiftedYear : shiftedYear - 399) / 400
        let yearOfEra = shiftedYear - era * 400
        let shiftedMonth = (month + 9) % 12
        let dayOfYear = (153 * shiftedMonth + 2) / 5 + day - 1
        let dayOfEra = yearOfEra * 365 + yearOfEra / 4 - yearOfEra / 100 + dayOfYear
        number = era * 146_097 + dayOfEra - 719_468
    }

    public init?(text: String) {
        let parts = text.split(separator: "-").compactMap { Int32($0) }
        guard text.count == 10, parts.count == 3 else { return nil }
        guard (1...12).contains(parts[1]), (1...31).contains(parts[2]) else { return nil }
        self.init(year: parts[0], month: parts[1], day: parts[2])
        guard self.text == text else { return nil }
    }

    public init(instant: Date, timezone: TimeZone) {
        let offset = Double(timezone.secondsFromGMT(for: instant))
        let seconds = instant.timeIntervalSince1970 + offset
        number = Int32((seconds / 86_400).rounded(.down))
    }

    public var parts: (year: Int32, month: Int32, day: Int32) {
        let shifted = number + 719_468
        let era = (shifted >= 0 ? shifted : shifted - 146_096) / 146_097
        let dayOfEra = shifted - era * 146_097
        let leaps = dayOfEra / 1_460 - dayOfEra / 36_524 + dayOfEra / 146_096
        let yearOfEra = (dayOfEra - leaps) / 365
        let yearStart = 365 * yearOfEra + yearOfEra / 4 - yearOfEra / 100
        let dayOfYear = dayOfEra - yearStart
        let shiftedMonth = (5 * dayOfYear + 2) / 153
        let day = dayOfYear - (153 * shiftedMonth + 2) / 5 + 1
        let month = shiftedMonth < 10 ? shiftedMonth + 3 : shiftedMonth - 9
        let year = yearOfEra + era * 400 + (month <= 2 ? 1 : 0)
        return (year, month, day)
    }

    public var text: String {
        let (year, month, day) = parts
        return "\(paddedPure(year, 4))-\(paddedPure(month, 2))-\(paddedPure(day, 2))"
    }

    public var weekday: Int32 {
        ((number + 4) % 7 + 7) % 7
    }

    public func addingPure(_ days: Int32) -> Day {
        Day(number: number + days)
    }

    public func instantPure(in timezone: TimeZone) -> Date {
        let midnight = Date(timeIntervalSince1970: Double(number) * 86_400)
        let guess = midnight.addingTimeInterval(-Double(timezone.secondsFromGMT(for: midnight)))
        return midnight.addingTimeInterval(-Double(timezone.secondsFromGMT(for: guess)))
    }

    public static func < (first: Day, second: Day) -> Bool {
        first.number < second.number
    }
}

extension Day: Codable {
    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        let text = try container.decode(String.self)
        guard let day = Day(text: text) else {
            throw DecodingError.dataCorruptedError(
                in: container, debugDescription: "\(text) is not a date")
        }
        self = day
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(text)
    }
}

func paddedPure(_ value: Int32, _ width: Int) -> String {
    precondition(value >= 0)
    let digits = String(value)
    return String(repeating: "0", count: max(0, width - digits.count)) + digits
}
