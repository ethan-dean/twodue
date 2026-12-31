import Foundation
import Observation

@MainActor @Observable
public final class Reachability {
    public private(set) var isOnline = true

    func report(_ failure: ApiFailure?) {
        let isOnline = failure != .unreachable
        if self.isOnline != isOnline { self.isOnline = isOnline }
    }
}

@MainActor
final class ApiClient {
    let address: ServerAddress
    let reachability: Reachability
    private let http: any HttpTransport
    private let token: String?
    private let onUnauthenticated: @MainActor () -> Void

    init(
        address: ServerAddress,
        http: any HttpTransport,
        reachability: Reachability,
        token: String?,
        onUnauthenticated: @escaping @MainActor () -> Void
    ) {
        self.address = address
        self.http = http
        self.reachability = reachability
        self.token = token
        self.onUnauthenticated = onUnauthenticated
    }

    func send<Value: Decodable & Sendable>(_ call: ApiCall<Value>) async throws -> Value {
        do {
            let value = try await exchange(call)
            reachability.report(nil)
            return value
        } catch {
            reachability.report(error)
            if error == .unauthenticated { onUnauthenticated() }
            throw error
        }
    }

    func edit<Value: Decodable & Sendable>(
        _ call: ApiCall<Value>, _ version: Int32
    ) async throws -> Value {
        try await send(call.versionedPure(version))
    }

    private func exchange<Value: Decodable & Sendable>(
        _ call: ApiCall<Value>
    ) async throws(ApiFailure) -> Value {
        var headers = ["Content-Type": "application/json", "Accept": "application/json"]
        if let token { headers["Authorization"] = "Bearer \(token)" }
        let data: Data
        do {
            data = try await http.post(call.bodyPure(), to: address.graphql, headers: headers)
        } catch {
            throw ApiFailure.unreachable
        }
        return try replyValuePure(data, call)
    }
}
