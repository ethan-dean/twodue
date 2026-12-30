import Foundation

public struct ServerAddress: Equatable, Sendable {
    let graphql: URL
    let socket: URL

    public init?(_ text: String) {
        let base = text.hasSuffix("/") ? String(text.dropLast()) : text
        guard var parts = URLComponents(string: base), parts.host?.isEmpty == false else {
            return nil
        }
        guard parts.scheme == "http" || parts.scheme == "https" else { return nil }
        guard let graphql = URL(string: base + "/graphql") else { return nil }
        parts.scheme = parts.scheme == "https" ? "wss" : "ws"
        parts.path += "/ws"
        guard let socket = parts.url else { return nil }
        self.graphql = graphql
        self.socket = socket
    }
}
