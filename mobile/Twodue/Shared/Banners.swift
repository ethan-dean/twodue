import SwiftUI
import TwodueKit

struct NoticeBanner: ViewModifier {
    @Environment(AppModel.self) private var model

    func body(content: Content) -> some View {
        content.overlay(alignment: .top) {
            if let message = model.notices.message {
                HStack(alignment: .top) {
                    Label(message, systemImage: "exclamationmark.circle")
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .accessibilityIdentifier("notice")
                    Button("Dismiss", systemImage: "xmark") { model.notices.dismiss() }
                        .labelStyle(.iconOnly)
                }
                .font(.subheadline)
                .foregroundStyle(.white)
                .padding(14)
                .background(Color(red: 0.72, green: 0.11, blue: 0.11), in: .rect(cornerRadius: 14))
                .padding(.horizontal, 12)
                .transition(.move(edge: .top).combined(with: .opacity))
            }
        }
        .animation(.easeOut(duration: 0.2), value: model.notices.message)
    }
}

struct OfflineBanner: View {
    @Environment(Account.self) private var account

    var body: some View {
        if !account.reachability.isOnline {
            Label("Offline Mode", systemImage: "wifi.slash")
                .font(.subheadline.weight(.medium))
                .foregroundStyle(Color(red: 0.75, green: 0.33, blue: 0))
                .frame(maxWidth: .infinity)
                .padding(.vertical, 8)
                .background(Color.orange.opacity(0.2))
        }
    }
}

struct LoadFailure: View {
    let message: String
    let retry: () async -> Void

    var body: some View {
        ContentUnavailableView {
            Label("Could not load", systemImage: "exclamationmark.triangle")
        } description: {
            Text(message)
        } actions: {
            Button("Retry") { Task { await retry() } }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color.background)
    }
}

struct LoadingView: View {
    var body: some View {
        ProgressView()
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Color.background)
    }
}

extension View {
    func noticeBanner() -> some View {
        modifier(NoticeBanner())
    }
}
