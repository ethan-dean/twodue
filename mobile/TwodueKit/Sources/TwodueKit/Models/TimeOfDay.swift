import Foundation

public struct TimeOfDay: Hashable, Comparable, Sendable {
    public static let morning = TimeOfDay(minutes: 8 * 60)
    private static let minutesPerDay: Int32 = 24 * 60

    public let minutes: Int32

    public init(minutes: Int32) {
        precondition(minutes >= 0)
        precondition(minutes < Self.minutesPerDay)
        self.minutes = minutes
    }

    public init?(text: String) {
        let parts = text.split(separator: ":").compactMap { Int32($0) }
        guard parts.count >= 2 else { return nil }
        guard (0..<24).contains(parts[0]), (0..<60).contains(parts[1]) else { return nil }
        self.init(minutes: parts[0] * 60 + parts[1])
    }

    public init(instant: Date, timezone: TimeZone) {
        let day = Day(instant: instant, timezone: timezone)
        let seconds = instant.timeIntervalSince(day.instantPure(in: timezone))
        let minutes = Int32((seconds / 60).rounded(.down))
        self.init(minutes: min(max(minutes, 0), Self.minutesPerDay - 1))
    }

    public var hour: Int32 { minutes / 60 }
    public var minute: Int32 { minutes % 60 }

    public var text: String {
        "\(paddedPure(hour, 2)):\(paddedPure(minute, 2)):00"
    }

    public var label: String {
        let hourShown = hour % 12 == 0 ? 12 : hour % 12
        return "\(hourShown):\(paddedPure(minute, 2)) \(hour < 12 ? "AM" : "PM")"
    }

    public static func < (first: TimeOfDay, second: TimeOfDay) -> Bool {
        first.minutes < second.minutes
    }
}

extension TimeOfDay: Codable {
    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        let text = try container.decode(String.self)
        guard let time = TimeOfDay(text: text) else {
            throw DecodingError.dataCorruptedError(
                in: container, debugDescription: "\(text) is not a time")
        }
        self = time
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(text)
    }
}
