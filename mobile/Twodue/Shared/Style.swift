import SwiftUI
import TwodueKit

extension Color {
    static let background = Color("Background")
    static let card = Color("Card")

    init(_ accent: Accent) {
        self.init(
            .sRGB,
            red: Double(accent.red) / 255,
            green: Double(accent.green) / 255,
            blue: Double(accent.blue) / 255,
            opacity: 1
        )
    }

    static func textPure(on accent: Accent) -> Color {
        accent.isDarkTextReadable
            ? Color(red: 0.11, green: 0.11, blue: 0.12) : Color(red: 0.96, green: 0.96, blue: 0.96)
    }
}

struct AccentButtonStyle: ButtonStyle {
    let accent: Accent
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .fontWeight(.semibold)
            .foregroundStyle(isEnabled ? Color.textPure(on: accent) : Color.white)
            .padding(.vertical, 12)
            .padding(.horizontal, 16)
            .background(isEnabled ? Color(accent) : Color.gray, in: .rect(cornerRadius: 14))
            .opacity(configuration.isPressed ? 0.7 : 1)
    }
}

struct Card<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        content
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.card, in: .rect(cornerRadius: 14))
            .shadow(color: .black.opacity(0.08), radius: 2, y: 1)
    }
}

struct PlainRow: ViewModifier {
    func body(content: Content) -> some View {
        content
            .listRowBackground(Color.background)
            .listRowInsets(EdgeInsets(top: 0, leading: 16, bottom: 0, trailing: 16))
    }
}

extension View {
    func plainRow() -> some View {
        modifier(PlainRow())
    }

    func plainList() -> some View {
        listStyle(.plain)
            .scrollContentBackground(.hidden)
            .background(Color.background)
            .environment(\.defaultMinListRowHeight, 52)
    }
}
