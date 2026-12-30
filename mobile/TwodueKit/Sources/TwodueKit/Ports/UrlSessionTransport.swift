import Foundation

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

private let requestSecondsMax = 10.0
private let socketSilentSecondsMax = 60.0
private let socketMessageBytesMax = 1 << 20

private func configurationPure(silentSecondsMax: Double) -> URLSessionConfiguration {
    let configuration = URLSessionConfiguration.ephemeral
    configuration.timeoutIntervalForRequest = silentSecondsMax
    configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
    return configuration
}

public struct UrlSessionHttp: HttpTransport {
    private let session: URLSession

    public init() {
        let configuration = configurationPure(silentSecondsMax: requestSecondsMax)
        configuration.timeoutIntervalForResource = requestSecondsMax
        session = URLSession(configuration: configuration)
    }

    public func post(_ body: Data, to url: URL, headers: [String: String]) async throws -> Data {
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.httpBody = body
        for (name, value) in headers {
            request.setValue(value, forHTTPHeaderField: name)
        }
        let (data, _) = try await session.data(for: request)
        return data
    }
}

public struct UrlSessionSockets: SocketTransport {
    private let session = URLSession(
        configuration: configurationPure(silentSecondsMax: socketSilentSecondsMax))

    public init() {}

    public func open(_ url: URL, subprotocol: String) -> any Socket {
        let task = session.webSocketTask(with: url, protocols: [subprotocol])
        task.maximumMessageSize = socketMessageBytesMax
        task.resume()
        return UrlSessionSocket(task: task)
    }
}

private struct UrlSessionSocket: Socket {
    let task: URLSessionWebSocketTask

    func send(_ text: String) async throws {
        try await task.send(.string(text))
    }

    func receive() async throws -> String {
        switch try await task.receive() {
        case .string(let text): return text
        case .data(let data): return String(decoding: data, as: UTF8.self)
        @unknown default: throw ApiFailure.unreachable
        }
    }

    func close() {
        task.cancel(with: .goingAway, reason: nil)
    }
}
