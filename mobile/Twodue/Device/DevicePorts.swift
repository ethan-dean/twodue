import Foundation
import Network
import TwodueKit
import UIKit

struct StoredPreferences: Preferences {
    func value(_ name: String) -> String? {
        UserDefaults.standard.string(forKey: name)
    }

    func setValue(_ value: String?, _ name: String) {
        UserDefaults.standard.set(value, forKey: name)
    }
}

var isUnderTest: Bool {
    #if DEBUG
        return ProcessInfo.processInfo.environment["TWODUE_UNDER_TEST"] != nil
    #else
        return false
    #endif
}

private struct SilentSocket: Socket {
    func send(_ text: String) async throws {}
    func receive() async throws -> String {
        let nothing = AsyncStream<Void> { _ in }
        for await _ in nothing {}
        throw CancellationError()
    }
    func close() {}
}

private struct SilentSockets: SocketTransport {
    func open(_ url: URL, subprotocol: String) -> any Socket { SilentSocket() }
}

private func socketTransport() -> any SocketTransport {
    #if DEBUG
        let environment = ProcessInfo.processInfo.environment
        if environment["TWODUE_SILENT_SOCKETS"] != nil { return SilentSockets() }
    #endif
    return UrlSessionSockets()
}

@MainActor
func openAppModel() -> AppModel {
    let ports = Ports(
        time: RealTimeSource(),
        http: UrlSessionHttp(),
        sockets: socketTransport(),
        vault: KeychainVault(),
        records: FileRecords(folder: URL.applicationSupportDirectory.appending(path: "records")),
        preferences: StoredPreferences()
    )
    #if DEBUG
        if ProcessInfo.processInfo.arguments.contains("-reset") {
            AppModel(address: serverAddress(), ports: ports).signOut()
        }
    #endif
    return AppModel(address: serverAddress(), ports: ports)
}

private func serverAddress() -> ServerAddress {
    var text = Bundle.main.object(forInfoDictionaryKey: "ServerAddress") as? String ?? ""
    #if DEBUG
        text = ProcessInfo.processInfo.environment["TWODUE_SERVER"] ?? text
    #endif
    guard let address = ServerAddress(text) else {
        preconditionFailure("SERVER_ADDRESS is not an http address: \(text)")
    }
    return address
}

@MainActor
final class NetworkWatch {
    private let monitor = NWPathMonitor()
    private var wasConnected = true

    func start(onConnected: @escaping @MainActor () -> Void) {
        monitor.pathUpdateHandler = { [weak self] path in
            let isConnected = path.status == .satisfied
            Task { @MainActor in
                guard let self else { return }
                if isConnected && !self.wasConnected { onConnected() }
                self.wasConnected = isConnected
            }
        }
        monitor.start(queue: .main)
    }
}

@MainActor
enum Haptics {
    static func toggle() { play(.light) }
    static func act() { play(.medium) }
    static func delete() { play(.heavy) }

    private static func play(_ style: UIImpactFeedbackGenerator.FeedbackStyle) {
        UIImpactFeedbackGenerator(style: style).impactOccurred()
    }
}

@MainActor
func applyTheme(_ theme: Theme) {
    let style: UIUserInterfaceStyle =
        switch theme {
        case .system: .unspecified
        case .light: .light
        case .dark: .dark
        }
    for scene in UIApplication.shared.connectedScenes {
        guard let scene = scene as? UIWindowScene else { continue }
        for window in scene.windows { window.overrideUserInterfaceStyle = style }
    }
}
