import SwiftUI
import TwodueKit

enum Tab: Hashable {
    case now
    case later
    case routines
}

struct MainView: View {
    @Environment(Account.self) private var account
    @State private var tab = Tab.now
    @State private var nowTapCount: Int32 = 0

    private var isCovered: Bool {
        account.routines.openRunId != nil || account.routines.isPromptOpen
    }

    var body: some View {
        ZStack {
            tabs.accessibilityHidden(isCovered)
            if let routineId = account.routines.openRunId {
                RunView(routineId: routineId)
                    .background(Color.background)
                    .transition(.move(edge: .trailing))
            } else if account.routines.isPromptOpen {
                PromptsView()
                    .background(Color.background)
                    .transition(.move(edge: .trailing))
            }
        }
        .animation(.easeOut(duration: 0.3), value: isCovered)
    }

    private var tabs: some View {
        TabView(selection: Binding(get: { tab }, set: select)) {
            NowView(tapCount: nowTapCount)
                .tabItem { Label("Now", systemImage: "checklist") }
                .tag(Tab.now)
            LaterView()
                .tabItem { Label("Later", systemImage: "tray.full") }
                .tag(Tab.later)
            RoutinesView()
                .tabItem { Label("Routines", systemImage: "repeat") }
                .tag(Tab.routines)
        }
    }

    private func select(_ next: Tab) {
        guard next == tab else {
            tab = next
            return
        }
        switch next {
        case .now:
            nowTapCount += 1
            Task { await account.todos.select(account.todos.today) }
        case .later: account.lists.openListId = nil
        case .routines: account.routines.openRoutineId = nil
        }
    }
}
