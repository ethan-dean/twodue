import Foundation

public protocol TimeSource: Sendable {
    func now() -> Date
    func sleep(seconds: Double) async throws
}

public protocol HttpTransport: Sendable {
    func post(_ body: Data, to url: URL, headers: [String: String]) async throws -> Data
}

public protocol Socket: Sendable {
    func send(_ text: String) async throws
    func receive() async throws -> String
    func close()
}

public protocol SocketTransport: Sendable {
    func open(_ url: URL, subprotocol: String) -> any Socket
}

public protocol CredentialVault: Sendable {
    func load() -> Credentials?
    func save(_ credentials: Credentials)
    func clear()
}

public protocol RecordStore: Sendable {
    func load(_ name: String) -> Data?
    func save(_ name: String, _ data: Data)
    func clear()
}

public protocol Preferences: Sendable {
    func value(_ name: String) -> String?
    func setValue(_ value: String?, _ name: String)
}

public struct Ports: Sendable {
    public let time: any TimeSource
    public let http: any HttpTransport
    public let sockets: any SocketTransport
    public let vault: any CredentialVault
    public let records: any RecordStore
    public let preferences: any Preferences

    public init(
        time: any TimeSource,
        http: any HttpTransport,
        sockets: any SocketTransport,
        vault: any CredentialVault,
        records: any RecordStore,
        preferences: any Preferences
    ) {
        self.time = time
        self.http = http
        self.sockets = sockets
        self.vault = vault
        self.records = records
        self.preferences = preferences
    }
}
