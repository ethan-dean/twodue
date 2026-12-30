import SwiftUI
import TwodueKit

struct SettingsView: View {
    @Environment(AppModel.self) private var model
    @Environment(Account.self) private var account
    @Environment(\.dismiss) private var dismiss
    @State private var isSigningOut = false

    var body: some View {
        NavigationStack {
            Form {
                Section("Theme") {
                    Picker("Theme", selection: Bindable(model).theme) {
                        ForEach(Theme.allCases) { theme in Text(theme.rawValue).tag(theme) }
                    }
                    .pickerStyle(.inline)
                    .labelsHidden()
                }
                Section("Accent Color") { AccentPicker() }
                Section("Timezone") {
                    NavigationLink(timezoneLabelPure(account.user.timezone)) {
                        TimezoneView(selected: account.user.timezone) { timezone in
                            Task { await account.setTimezone(timezone) }
                        }
                    }
                    .accessibilityIdentifier("timezone")
                }
                Section("Account") {
                    LabeledContent("Email", value: account.user.email)
                    Button("Sign Out", role: .destructive) { isSigningOut = true }
                }
                Section("About") { LabeledContent("Version", value: versionLabel) }
            }
            .onChange(of: model.theme) { Haptics.act() }
            .navigationTitle("Settings")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
            .confirmationDialog(
                "Are you sure you want to sign out?",
                isPresented: $isSigningOut,
                titleVisibility: .visible
            ) {
                Button("Sign Out", role: .destructive) {
                    Haptics.delete()
                    model.signOut()
                }
            }
        }
        .tint(Color(model.accent))
        .noticeBanner()
    }

    private var versionLabel: String {
        let information = Bundle.main.infoDictionary
        let version = information?["CFBundleShortVersionString"] as? String ?? ""
        let build = information?["CFBundleVersion"] as? String ?? ""
        return "\(version) (\(build))"
    }
}

private let customSettleSeconds = 0.6

struct AccentPicker: View {
    @Environment(AppModel.self) private var model
    @Environment(Account.self) private var account
    @State private var custom: Color?

    private var shown: Color {
        custom ?? Color(model.accent)
    }

    private var isPreset: Bool {
        accentPresets.contains { $0.accent == model.accent }
    }

    var body: some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 44))], spacing: 12) {
            ForEach(accentPresets) { preset in swatch(preset) }
        }
        .padding(.vertical, 4)
        ColorPicker(
            isPreset ? "Custom" : "Custom (selected)",
            selection: Binding(get: { shown }, set: { custom = $0 }),
            supportsOpacity: false
        )
        .task(id: custom) { await saveCustom() }
    }

    private func swatch(_ preset: AccentPreset) -> some View {
        let isSelected = preset.accent == model.accent
        return Button {
            Haptics.act()
            custom = nil
            Task { await account.setAccent(preset.accent) }
        } label: {
            Circle()
                .fill(
                    LinearGradient(
                        stops: [
                            .init(color: Color(preset.accent), location: 0.5),
                            .init(color: Color(preset.companion), location: 0.5),
                        ],
                        startPoint: .topLeading, endPoint: .bottomTrailing)
                )
                .frame(width: 36, height: 36)
                .overlay {
                    if isSelected {
                        Image(systemName: "checkmark").fontWeight(.bold).foregroundStyle(.white)
                        Circle().strokeBorder(Color.primary, lineWidth: 2.5)
                    }
                }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(preset.name)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }

    private func saveCustom() async {
        guard let custom else { return }
        guard (try? await RealTimeSource().sleep(seconds: customSettleSeconds)) != nil else {
            return
        }
        await account.setAccent(accentPure(custom))
    }

    private func accentPure(_ color: Color) -> Accent {
        let resolved = color.resolve(in: EnvironmentValues())
        let channels = [resolved.red, resolved.green, resolved.blue].map { channel in
            UInt8((min(max(channel, 0), 1) * 255).rounded())
        }
        return Accent(red: channels[0], green: channels[1], blue: channels[2])
    }
}
