import Dispatch
import Foundation

public struct FileRecords: RecordStore {
    private let folder: URL
    private let queue = DispatchQueue(label: "twodue.records")

    public init(folder: URL) {
        precondition(folder.isFileURL)
        self.folder = folder
    }

    public func load(_ name: String) -> Data? {
        queue.sync { try? Data(contentsOf: file(name)) }
    }

    public func save(_ name: String, _ data: Data) {
        queue.async {
            do {
                try FileManager.default.createDirectory(
                    at: folder, withIntermediateDirectories: true)
                try data.write(to: file(name), options: .atomic)
            } catch {
                try? FileManager.default.removeItem(at: file(name))
            }
        }
    }

    public func clear() {
        queue.sync { try? FileManager.default.removeItem(at: folder) }
    }

    private func file(_ name: String) -> URL {
        folder.appendingPathComponent(name + ".json")
    }
}
