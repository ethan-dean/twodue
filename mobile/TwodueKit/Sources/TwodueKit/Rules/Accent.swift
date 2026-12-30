import Foundation

public struct Accent: Hashable, Sendable {
    public static let green = Accent(red: 0x4C, green: 0xAF, blue: 0x50)

    public let red: UInt8
    public let green: UInt8
    public let blue: UInt8

    public init(red: UInt8, green: UInt8, blue: UInt8) {
        self.red = red
        self.green = green
        self.blue = blue
    }

    public init?(hex: String) {
        guard hex.count == 7, hex.hasPrefix("#"), hex.dropFirst().allSatisfy(\.isHexDigit),
            let value = UInt32(hex.dropFirst(), radix: 16)
        else { return nil }
        red = UInt8(value >> 16 & 0xFF)
        green = UInt8(value >> 8 & 0xFF)
        blue = UInt8(value & 0xFF)
    }

    public var hex: String {
        let digits = [red, green, blue].map { channel in
            let text = String(channel, radix: 16, uppercase: true)
            return text.count == 1 ? "0" + text : text
        }
        return "#" + digits.joined()
    }

    public var isDarkTextReadable: Bool {
        let linear = [red, green, blue].map { channel -> Double in
            let share = Double(channel) / 255
            return share <= 0.040_45 ? share / 12.92 : pow((share + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2] > 0.4
    }
}

public struct AccentPreset: Identifiable, Sendable {
    public let name: String
    public let accent: Accent
    public let companion: Accent

    public var id: String { name }

    init(_ name: String, _ accent: String, _ companion: String) {
        guard let accent = Accent(hex: accent), let companion = Accent(hex: companion) else {
            preconditionFailure("a preset is a hex colour")
        }
        self.name = name
        self.accent = accent
        self.companion = companion
    }
}

public let accentPresets = [
    AccentPreset("Green", "#4CAF50", "#81C784"),
    AccentPreset("Blue", "#2196F3", "#64B5F6"),
    AccentPreset("Purple", "#9C27B0", "#CE93D8"),
    AccentPreset("Red", "#F44336", "#EF9A9A"),
    AccentPreset("Orange", "#FF9800", "#FFCC80"),
    AccentPreset("Teal", "#009688", "#80CBC4"),
    AccentPreset("Pink", "#E91E63", "#F48FB1"),
]
