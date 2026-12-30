import Foundation

private let reconnectSecondsMin = 1.0
private let reconnectSecondsMax = 30.0
private let pingSeconds = 20.0

func reconnectSecondsPure(attempt: Int32) -> Double {
    precondition(attempt >= 0)
    return min(reconnectSecondsMin * Double(1 << min(attempt, 5)), reconnectSecondsMax)
}

func subscribeTextPure(_ subscription: Subscription) -> String {
    """
    {"id":"\(subscription.rawValue)","type":"subscribe",\
    "payload":{"extensions":{"id":"\(subscription.operation.rawValue)"}}}
    """
}

@MainActor
final class EventConnection {
    private let url: URL
    private let token: String
    private let sockets: any SocketTransport
    private let time: any TimeSource
    private let onReady: @MainActor () -> Void
    private let onEvent: @MainActor (LiveEvent) -> Void
    private let onUnauthenticated: @MainActor () -> Void
    private var loop: Task<Void, Never>?
    private var attempt: Int32 = 0
    private var isSilentSincePing = false

    init(
        url: URL,
        token: String,
        ports: Ports,
        onReady: @escaping @MainActor () -> Void,
        onEvent: @escaping @MainActor (LiveEvent) -> Void,
        onUnauthenticated: @escaping @MainActor () -> Void
    ) {
        precondition(!token.isEmpty)
        self.url = url
        self.token = token
        sockets = ports.sockets
        time = ports.time
        self.onReady = onReady
        self.onEvent = onEvent
        self.onUnauthenticated = onUnauthenticated
    }

    func restart() {
        stop()
        attempt = 0
        loop = Task { await keepConnected() }
    }

    func stop() {
        loop?.cancel()
        loop = nil
    }

    private func keepConnected() async {
        while !Task.isCancelled {
            do {
                try await runSession()
            } catch ApiFailure.unauthenticated {
                if !Task.isCancelled { onUnauthenticated() }
                return
            } catch {}
            let seconds = reconnectSecondsPure(attempt: attempt)
            attempt = min(attempt + 1, 100)
            try? await time.sleep(seconds: seconds)
        }
    }

    private func runSession() async throws {
        let socket = sockets.open(url, subprotocol: "graphql-transport-ws")
        isSilentSincePing = false
        let pings = Task { await keepPinging(socket) }
        defer {
            pings.cancel()
            socket.close()
        }
        try await withTaskCancellationHandler {
            try await converse(socket)
        } onCancel: {
            socket.close()
        }
    }

    private func converse(_ socket: any Socket) async throws {
        try await socket.send(
            """
            {"type":"connection_init","payload":{"Authorization":"Bearer \(token)"}}
            """)
        while !Task.isCancelled {
            let data = Data(try await socket.receive().utf8)
            guard !Task.isCancelled else { return }
            isSilentSincePing = false
            try await handle(data, socket)
        }
    }

    private func handle(_ data: Data, _ socket: any Socket) async throws {
        let message = try JSONDecoder().decode(SocketMessage.self, from: data)
        switch message.type {
        case "connection_ack":
            for subscription in Subscription.allCases {
                try await socket.send(subscribeTextPure(subscription))
            }
            attempt = 0
            onReady()
        case "ping":
            try await socket.send(#"{"type":"pong"}"#)
        case "next":
            guard let subscription = message.id.flatMap(Subscription.init) else { return }
            onEvent(try subscription.eventPure(data))
        case "error", "complete":
            throw ApiFailure.unreachable
        default:
            break
        }
    }

    private func keepPinging(_ socket: any Socket) async {
        while !Task.isCancelled {
            guard (try? await time.sleep(seconds: pingSeconds)) != nil else { return }
            if isSilentSincePing {
                socket.close()
                return
            }
            isSilentSincePing = true
            guard (try? await socket.send(#"{"type":"ping"}"#)) != nil else { return }
        }
    }
}
