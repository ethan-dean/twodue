import Foundation
import Observation

public enum Theme: String, CaseIterable, Identifiable, Sendable {
    case system = "System"
    case light = "Light"
    case dark = "Dark"

    public var id: String { rawValue }
}

@MainActor @Observable
public final class AppModel {
    private static let themeName = "theme"

    public private(set) var account: Account?
    public var theme: Theme {
        didSet {
            let stored = theme == .system ? nil : theme.rawValue
            ports.preferences.setValue(stored, Self.themeName)
        }
    }
    public let notices = Notices()

    private let address: ServerAddress
    private let ports: Ports

    public init(address: ServerAddress, ports: Ports) {
        self.address = address
        self.ports = ports
        theme = ports.preferences.value(Self.themeName).flatMap(Theme.init) ?? .system
        if let credentials = ports.vault.load() { open(credentials) }
    }

    public var accent: Accent {
        account?.user.accentColor.flatMap(Accent.init(hex:)) ?? .green
    }

    public func signIn(email: String, password: String) async throws {
        let call = AccountCalls.loginPure(email: trimmedPure(email), password: password)
        let credentials = try await visitor().send(call)
        ports.records.clear()
        ports.vault.save(credentials)
        open(credentials)
    }

    public func register(email: String, password: String, timezone: String) async throws -> String {
        let call = AccountCalls.registerPure(
            email: trimmedPure(email), password: password, timezone: timezone)
        return try await visitor().send(call).message
    }

    public func requestPasswordReset(email: String) async throws {
        let call = AccountCalls.requestPasswordResetPure(email: trimmedPure(email))
        _ = try await visitor().send(call)
    }

    public func signOut() {
        account?.close()
        account = nil
        ports.vault.clear()
        ports.records.clear()
        theme = .system
        notices.dismiss()
    }

    private func expire(_ expired: Account?) {
        guard let expired, expired === account else { return }
        signOut()
        notices.show(ApiFailure.unauthenticated.message)
    }

    private func visitor() -> ApiClient {
        ApiClient(
            address: address, http: ports.http, reachability: Reachability(), token: nil,
            onUnauthenticated: {})
    }

    private func open(_ credentials: Credentials) {
        precondition(account == nil)
        let vault = ports.vault
        weak var opened: Account?
        let account = Account(
            credentials: credentials,
            address: address,
            ports: ports,
            notices: notices,
            onUserChanged: { user in
                vault.save(Credentials(token: credentials.token, user: user))
            },
            onUnauthenticated: { [weak self] in self?.expire(opened) }
        )
        opened = account
        self.account = account
        account.open()
    }
}
