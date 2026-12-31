extension Array where Element: Identifiable {
    mutating func placeFirst(_ element: Element) {
        insert(element, at: 0)
    }

    mutating func replace(_ id: Element.ID, with element: Element) {
        guard let index = firstIndex(where: { $0.id == id }) else { return }
        self[index] = element
    }

    mutating func update(_ id: Element.ID, _ change: (inout Element) -> Void) {
        guard let index = firstIndex(where: { $0.id == id }) else { return }
        change(&self[index])
    }

    mutating func reorder(_ id: Element.ID, to index: Int) {
        guard let from = firstIndex(where: { $0.id == id }) else { return }
        let element = remove(at: from)
        insert(element, at: Swift.min(Swift.max(index, 0), count))
    }
}

protocol Completable: Identifiable {
    var isCompleted: Bool { get set }
}

extension Todo: Completable {}
extension LaterItem: Completable {}

extension Array where Element: Completable {
    var endOfUnfinished: Int { firstIndex { $0.isCompleted } ?? count }

    mutating func placeAfterUnfinished(_ element: Element) {
        insert(element, at: endOfUnfinished)
    }

    mutating func setCompleted(_ id: Element.ID, _ isCompleted: Bool) {
        guard let from = firstIndex(where: { $0.id == id }) else { return }
        guard self[from].isCompleted != isCompleted else { return }
        var element = remove(at: from)
        element.isCompleted = isCompleted
        placeAfterUnfinished(element)
    }
}

func numberPure(_ part: String) -> RecordId? {
    part.split(separator: " ").last.flatMap { RecordId($0) }
}

public func reorderedIndexPure(from source: Int, to offset: Int) -> Int {
    precondition(source >= 0)
    precondition(offset >= 0)
    return offset > source ? offset - 1 : offset
}

func byNamePure<Element: Identifiable>(
    _ elements: [Element], _ namePure: (Element) -> String
) -> [Element] where Element.ID == RecordId {
    elements.sorted { first, second in
        let names = (namePure(first), namePure(second))
        let lowered = (names.0.lowercased(), names.1.lowercased())
        if lowered.0 != lowered.1 { return lowered.0 < lowered.1 }
        return names.0 == names.1 ? first.id < second.id : names.0 < names.1
    }
}
