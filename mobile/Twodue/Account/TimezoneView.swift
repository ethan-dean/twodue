import SwiftUI
import TwodueKit

struct TimezoneView: View {
    let selected: String
    let select: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var search = ""

    var body: some View {
        List {
            if search.isEmpty {
                Section("Your Device") { row(TimeZone.current.identifier) }
                Section("Popular") { rows(popularTimezones) }
                Section("All Timezones") { rows(allTimezones) }
            } else {
                rows(timezonesMatchingPure(search))
            }
        }
        .overlay {
            if !search.isEmpty && timezonesMatchingPure(search).isEmpty {
                ContentUnavailableView.search(text: search)
            }
        }
        .searchable(
            text: $search, placement: .navigationBarDrawer(displayMode: .always),
            prompt: "Search timezones"
        )
        .navigationTitle("Timezone")
        .navigationBarTitleDisplayMode(.inline)
    }

    private func rows(_ timezones: [String]) -> some View {
        ForEach(timezones, id: \.self) { timezone in row(timezone) }
    }

    private func row(_ timezone: String) -> some View {
        Button {
            Haptics.act()
            select(timezone)
            dismiss()
        } label: {
            HStack {
                Text(timezoneLabelPure(timezone))
                    .frame(maxWidth: .infinity, alignment: .leading)
                if timezone == selected {
                    Image(systemName: "checkmark").foregroundStyle(.tint)
                }
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(timezoneLabelPure(timezone))
        .accessibilityAddTraits(timezone == selected ? .isSelected : [])
    }
}
