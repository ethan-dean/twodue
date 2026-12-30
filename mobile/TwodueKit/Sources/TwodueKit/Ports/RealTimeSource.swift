import Foundation

public struct RealTimeSource: TimeSource {
    public init() {}

    public func now() -> Date {
        Date()
    }

    public func sleep(seconds: Double) async throws {
        precondition(seconds >= 0)
        precondition(seconds <= 86_400)
        try await Task.sleep(for: .seconds(seconds))
    }
}
