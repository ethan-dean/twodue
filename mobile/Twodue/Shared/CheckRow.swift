import SwiftUI
import TwodueKit

struct CheckBox: View {
    let isChecked: Bool
    @Environment(AppModel.self) private var model
    @ScaledMetric private var side = 24.0

    var body: some View {
        RoundedRectangle(cornerRadius: 6)
            .strokeBorder(isChecked ? Color(model.accent) : .secondary, lineWidth: 2)
            .background(
                isChecked ? Color(model.accent) : .clear, in: .rect(cornerRadius: 6)
            )
            .overlay {
                if isChecked {
                    Image(systemName: "checkmark")
                        .font(.caption.weight(.heavy))
                        .foregroundStyle(Color.textPure(on: model.accent))
                }
            }
            .frame(width: side, height: side)
    }
}

struct CheckRow<Badges: View>: View {
    let text: String
    let isChecked: Bool
    let toggle: () -> Void
    let edit: () -> Void
    @ViewBuilder let badges: Badges

    var body: some View {
        HStack(spacing: 4) {
            Button(action: toggle) {
                CheckBox(isChecked: isChecked).padding(10)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(isChecked ? "Mark \(text) as not done" : "Mark \(text) as done")
            Button(action: edit) {
                HStack {
                    Text(text)
                        .strikethrough(isChecked)
                        .foregroundStyle(isChecked ? .secondary : .primary)
                        .multilineTextAlignment(.leading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    badges
                }
                .padding(.vertical, 10)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(text)
            .accessibilityValue(isChecked ? "Done" : "Not done")
            .accessibilityHint("Edits it")
            .accessibilityIdentifier(isChecked ? "row-done" : "row")
        }
    }
}

struct Badge: View {
    let label: String
    let image: String
    let color: Color

    var body: some View {
        Image(systemName: image)
            .font(.caption.weight(.semibold))
            .foregroundStyle(color)
            .padding(5)
            .background(color.opacity(0.18), in: .circle)
            .accessibilityLabel(label)
    }
}

struct EmptySpace: View {
    let label: String
    let rowCount: Int
    let listHeight: CGFloat
    var swipe: ((Int32) -> Void)?
    let tap: () -> Void
    @ScaledMetric private var rowHeight = 53.0

    private let heightMin = 140.0
    private let swipeMin = 40.0

    var body: some View {
        VStack(spacing: 0) {
            Spacer().frame(height: rowHeight)
            Divider()
            Spacer(minLength: 0)
        }
        .frame(height: max(heightMin, listHeight - rowHeight * CGFloat(rowCount)))
        .contentShape(.rect)
        .onTapGesture(perform: tap)
        .simultaneousGesture(
            DragGesture(minimumDistance: 20).onEnded { drag in
                let across = drag.translation.width
                guard abs(across) > swipeMin, abs(across) > 2 * abs(drag.translation.height)
                else { return }
                swipe?(across < 0 ? 1 : -1)
            }
        )
        .listRowSeparator(.hidden)
        .plainRow()
        .accessibilityElement()
        .accessibilityLabel(label)
        .accessibilityAddTraits(.isButton)
        .accessibilityIdentifier("empty-space")
        .accessibilityAction { tap() }
    }
}
