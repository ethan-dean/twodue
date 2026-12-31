import SwiftUI
import TwodueKit

struct SyncMark: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        if model.notices.isSyncShown {
            Image(systemName: "arrow.triangle.2.circlepath")
                .font(.footnote)
                .foregroundStyle(.secondary)
                .fixedSize()
                .offset(x: 24)
                .allowsHitTesting(false)
                .accessibilityLabel("Synced")
                .accessibilityIdentifier("sync")
        }
    }
}

struct HeaderTitle: View {
    let title: String
    var rename: (() -> Void)?

    var body: some View {
        name.overlay(alignment: .trailing) { SyncMark() }
    }

    @ViewBuilder private var name: some View {
        if let rename {
            Button(action: rename) {
                HStack(spacing: 4) {
                    text
                    Image(systemName: "pencil").font(.footnote.weight(.bold))
                }
            }
            .buttonStyle(.plain)
            .accessibilityLabel(title)
            .accessibilityHint("Renames it")
            .accessibilityIdentifier("rename")
        } else {
            text.accessibilityLabel(title).accessibilityAddTraits(.isHeader)
        }
    }

    private var text: some View {
        Text(title.uppercased())
            .font(.headline.weight(.heavy))
            .kerning(1.2)
            .lineLimit(1)
    }
}

struct AccentLine: ViewModifier {
    func body(content: Content) -> some View {
        content
            .safeAreaInset(edge: .top, spacing: 0) {
                VStack(spacing: 0) {
                    Rectangle().fill(.tint).frame(height: 2)
                    OfflineBanner()
                }
                .background(Color.background)
            }
            .background(Color.background)
            .navigationBarTitleDisplayMode(.inline)
            .toolbarBackground(Color.background, for: .navigationBar)
            .toolbarBackground(.visible, for: .navigationBar)
    }
}

struct SettingsButton: View {
    @State private var isOpen = false

    var body: some View {
        Button("Settings", systemImage: "line.3.horizontal") { isOpen = true }
            .sheet(isPresented: $isOpen) { SettingsView() }
    }
}

extension View {
    func accentLine() -> some View {
        modifier(AccentLine())
    }

    func header(
        _ title: String, rename: (() -> Void)? = nil, addLabel: String, add: @escaping () -> Void
    ) -> some View {
        accentLine()
            .toolbar {
                ToolbarItem(placement: .principal) { HeaderTitle(title: title, rename: rename) }
                ToolbarItemGroup(placement: .topBarTrailing) {
                    Button(addLabel, systemImage: "plus", action: add)
                    SettingsButton()
                }
            }
    }
}
