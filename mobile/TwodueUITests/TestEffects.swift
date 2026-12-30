import Foundation

private let pollSeconds = 0.2

func uniqueName() -> String {
    UUID().uuidString.prefix(8).lowercased()
}

func eventually(
    _ what: String, seconds: Double = 15, _ isTrue: @MainActor () async throws -> Bool
) async throws {
    let deadline = Date().addingTimeInterval(seconds)
    while try await !isTrue() {
        guard Date() < deadline else { throw TestFailure("Never happened: \(what)") }
        try await Task.sleep(for: .seconds(pollSeconds))
    }
}

struct TestFailure: Error, CustomStringConvertible {
    let description: String

    init(_ description: String) {
        self.description = description
    }
}
