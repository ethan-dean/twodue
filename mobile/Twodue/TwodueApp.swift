import SwiftUI
import TwodueKit

@main
struct TwodueApp: App {
    @State private var model = openAppModel()

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(model)
        }
    }
}

struct RootView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.scenePhase) private var scenePhase
    @State private var wasAway = false
    @State private var network = NetworkWatch()

    var body: some View {
        ZStack {
            if let account = model.account {
                MainView()
                    .environment(account)
                    .id(ObjectIdentifier(account))
            } else {
                SignInView()
            }
        }
        .noticeBanner()
        .tint(Color(model.accent))
        .onAppear {
            applyTheme(model.theme)
            network.start { model.account?.wake() }
        }
        .onChange(of: model.theme) { _, theme in applyTheme(theme) }
        .onChange(of: scenePhase) { _, phase in
            if phase == .background { wasAway = true }
            guard phase == .active, wasAway else { return }
            wasAway = false
            model.account?.wake()
        }
    }
}
