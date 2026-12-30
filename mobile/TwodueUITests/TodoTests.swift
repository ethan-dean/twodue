import XCTest

final class TodoTests: PhoneTest {
    func testAddEditCompleteDelete() async throws {
        try await signUp()
        step("adding from the button, the empty space and by pulling down")
        addTodo("second")
        tap(any("empty-space"))
        type("third\n", into: "What needs to be done?")
        see(row("third"))
        pullDown()
        type("first\n", into: "What needs to be done?")
        see(row("first"))
        XCTAssertEqual(labels("row"), ["first", "second", "third"])
        step("editing")
        tap(row("second"))
        replace("second", with: "changed", in: "What needs to be done?")
        tap("Save")
        see(row("changed"))
        step("ticking and unticking")
        tap("Mark first as done")
        see(row("first", "row-done"))
        tap("Mark third as done")
        see(row("third", "row-done"))
        XCTAssertEqual(labels("row-done"), ["third", "first"])
        tap("Mark first as not done")
        see(row("first"))
        XCTAssertEqual(labels("row"), ["changed", "first"])
        step("deleting")
        swipe(row("changed"), revealing: "Delete")
        gone(row("changed"))
        let today = try await backend.today()
        try await eventually("the server has the same todos") {
            try await self.backend.todos(today).count == 2
        }
    }

    func testTooLongTextIsNotSubmitted() async throws {
        try await signUp()
        let today = try await backend.today()
        _ = try await backend.addTodo(String(repeating: "a", count: 500), today)
        step("adding a character too many")
        let long = row(String(repeating: "a", count: 500))
        tap(long)
        XCTAssertTrue(button("Save").isEnabled)
        any("What needs to be done?").typeText("b")
        see("501 of 500")
        XCTAssertFalse(button("Save").isEnabled)
    }

    func testReorder() async throws {
        try await signUp()
        for name in ["one", "two", "three"] { addTodo(name) }
        step("dragging the first row below the last")
        drag(
            row("one"),
            to: row("three").coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: 0.9)))
        try await eventually("the row moved") { self.labels("row") == ["two", "three", "one"] }
        step("moving it up in the edit sheet")
        tap(row("one"))
        tap("Move Up")
        tap("Cancel")
        try await eventually("the row moved up") { self.labels("row") == ["two", "one", "three"] }
        let today = try await backend.today()
        try await eventually("the server has the same order") {
            let texts = try await self.backend.todos(today).map { $0["text"] as? String }
            return texts == ["two", "one", "three"]
        }
    }

    func testDates() async throws {
        try await signUp()
        let today = try await backend.today()
        let tomorrow = try dayPure(today, plus: 1)
        for name in ["swiped", "dragged", "far"] { addTodo(name) }
        step("swiping a todo to the next day")
        swipe(row("swiped"), revealing: "Next day", isLeft: false)
        gone(row("swiped"))
        step("dragging a todo onto the next day")
        drag(
            row("dragged"),
            to: day(tomorrow).coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)))
        gone(row("dragged"))
        try await eventually("both are on the next day") {
            try await self.backend.todos(tomorrow).count == 2
        }
        step("dragging a todo to the edge so the dates scroll")
        let row = day(today).coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        let window = app.windows.firstMatch.frame
        let edge = row.withOffset(CGVector(dx: window.width / 2 - 30, dy: 0))
        drag(self.row("far"), to: edge, holdSeconds: 3)
        gone(self.row("far"))
        try await eventually("it is not on a day that was visible before") {
            for days in 0...3 {
                let todos = try await self.backend.todos(try dayPure(today, plus: days))
                if todos.contains(where: { $0["text"] as? String == "far" }) { return false }
            }
            return true
        }
        step("changing the day")
        any("empty-space").swipeLeft()
        see(self.row("swiped"))
        any("empty-space").swipeRight()
        gone(self.row("swiped"))
        tap(day(tomorrow))
        see(self.row("swiped"))
        tap("Now")
        gone(self.row("swiped"))
        XCTAssertTrue(day(today).isSelected)
    }

    func testRecurring() async throws {
        try await signUp()
        let today = try await backend.today()
        let tomorrow = try dayPure(today, plus: 1)
        step("detecting only what the server detects")
        tap("Add todo")
        type("water plants every 2 weeks", into: "What needs to be done?")
        XCTAssertFalse(any("recurrence").exists)
        replace("every 2 weeks", with: "every day", in: "What needs to be done?")
        see(any("recurrence"))
        tap("Add")
        see(row("water plants"))
        step("editing an instance that is not stored yet with Return")
        tap(day(tomorrow))
        tap(row("water plants"))
        see("out of its recurring series")
        replace("plants", with: "garden\n", in: "What needs to be done?")
        see(row("water garden"))
        gone(row("water plants"))
        step("deleting one instance")
        tap(day(try dayPure(today, plus: 2)))
        swipe(row("water plants"), revealing: "Delete")
        tap("Delete This Instance")
        gone(row("water plants"))
        step("deleting all future instances")
        tap(day(try dayPure(today, plus: 3)))
        swipe(row("water plants"), revealing: "Delete")
        tap("Delete All Future")
        gone(row("water plants"))
        tap(day(try dayPure(today, plus: 4)))
        see(any("empty-space"))
        XCTAssertFalse(row("water plants").exists)
        tap("Now")
        see(row("water plants"))
    }
}
