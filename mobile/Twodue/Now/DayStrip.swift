import SwiftUI
import TwodueKit
import UniformTypeIdentifiers

private let cellWidth: CGFloat = 68
private let edgeWidth: CGFloat = 60
private let scrollSeconds = 0.15

struct DayStrip: View {
    let today: Day
    let selected: Day
    let centerCount: Int32
    let select: (Day) -> Void
    let drop: ([NSItemProvider], Day) -> Void
    @State private var contentStart: CGFloat = 0
    @State private var width: CGFloat = 0
    @State private var dragX: CGFloat?

    private var numbers: ClosedRange<Int32> {
        today.number - TodoStore.stripDays...today.number + TodoStore.stripDays
    }

    private var hovered: Day? {
        dragX.flatMap(day)
    }

    private var scrollDirection: Int32 {
        guard let dragX else { return 0 }
        if dragX < edgeWidth { return -1 }
        return dragX > width - edgeWidth ? 1 : 0
    }

    var body: some View {
        ScrollViewReader { proxy in
            strip
                .onAppear { proxy.scrollTo(selected.number, anchor: .center) }
                .onChange(of: selected) { _, day in
                    withAnimation { proxy.scrollTo(day.number, anchor: .center) }
                }
                .onChange(of: centerCount) {
                    withAnimation { proxy.scrollTo(selected.number, anchor: .center) }
                }
                .task(id: scrollDirection) { await scrollAtEdge(proxy) }
        }
        .frame(height: 78)
        .background(Color.background)
        .overlay(alignment: .top) { Divider() }
    }

    private var strip: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            LazyHStack(spacing: 0) {
                ForEach(numbers, id: \.self) { number in
                    let day = Day(number: number)
                    DayCell(
                        day: day,
                        isToday: day == today,
                        isSelected: day == selected,
                        isHovered: day == hovered,
                        select: { select(day) }
                    )
                }
            }
            .onGeometryChange(for: CGFloat.self) { proxy in
                proxy.frame(in: .named("strip")).minX
            } action: { start in
                contentStart = start
            }
        }
        .coordinateSpace(.named("strip"))
        .onGeometryChange(for: CGFloat.self) { proxy in
            proxy.size.width
        } action: { next in
            width = next
        }
        .onDrop(
            of: [UTType.text],
            delegate: StripDrop(
                hover: { dragX = $0 },
                drop: { providers, x in
                    dragX = nil
                    guard let day = day(x) else { return false }
                    drop(providers, day)
                    return true
                }
            ))
    }

    private func day(_ x: CGFloat) -> Day? {
        let index = Int32(((x - contentStart) / cellWidth).rounded(.down))
        let number = numbers.lowerBound + index
        return numbers.contains(number) ? Day(number: number) : nil
    }

    private func scrollAtEdge(_ proxy: ScrollViewProxy) async {
        while scrollDirection != 0, !Task.isCancelled {
            guard let center = day(width / 2) else { return }
            withAnimation(.linear(duration: scrollSeconds)) {
                proxy.scrollTo(center.number + scrollDirection, anchor: .center)
            }
            guard (try? await RealTimeSource().sleep(seconds: scrollSeconds)) != nil else { return }
        }
    }
}

private struct StripDrop: DropDelegate {
    let hover: (CGFloat?) -> Void
    let drop: ([NSItemProvider], CGFloat) -> Bool

    func dropUpdated(info: DropInfo) -> DropProposal? {
        hover(info.location.x)
        return DropProposal(operation: .move)
    }

    func dropExited(info: DropInfo) {
        hover(nil)
    }

    func performDrop(info: DropInfo) -> Bool {
        drop(info.itemProviders(for: [UTType.text]), info.location.x)
    }
}

private struct DayCell: View {
    let day: Day
    let isToday: Bool
    let isSelected: Bool
    let isHovered: Bool
    let select: () -> Void
    @Environment(AppModel.self) private var model

    private var fill: Color {
        if isSelected { return Color(model.accent) }
        if isHovered { return Color(model.accent).opacity(0.25) }
        return isToday ? Color(model.accent).opacity(0.1) : .clear
    }

    private var textColor: Color {
        isSelected ? .textPure(on: model.accent) : .primary
    }

    var body: some View {
        let name = weekdayNames[Int(day.weekday)]
        let (_, month, number) = day.parts
        Button(action: select) {
            VStack(spacing: 4) {
                Text(name.prefix(3).uppercased())
                    .font(.caption.weight(.bold))
                    .foregroundStyle(isSelected ? textColor : .secondary)
                Text("\(month)/\(number)")
                    .font(.callout.weight(.semibold))
                    .foregroundStyle(textColor)
            }
            .lineLimit(1)
            .minimumScaleFactor(0.5)
            .dynamicTypeSize(...DynamicTypeSize.xxLarge)
            .frame(width: cellWidth - 8, height: 58)
            .background(fill, in: .rect(cornerRadius: 16))
            .overlay {
                if (isToday && !isSelected) || isHovered {
                    RoundedRectangle(cornerRadius: 16)
                        .strokeBorder(Color(model.accent), lineWidth: isHovered ? 2 : 1)
                }
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .frame(width: cellWidth)
        .accessibilityLabel(
            "\(name), \(monthNames[Int(month) - 1]) \(number)\(isToday ? ", today" : "")"
        )
        .accessibilityAddTraits(isSelected ? .isSelected : [])
        .accessibilityIdentifier("day-\(day.text)")
    }
}
