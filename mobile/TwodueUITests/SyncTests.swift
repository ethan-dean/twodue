import XCTest

final class SyncTests: PhoneTest {
    func testTwoDevicesStayInStep() async throws {
        try await signUp()
        let today = try await backend.today()
        step("adding on another device")
        let id = try await backend.addTodo("from elsewhere", today)
        see(row("from elsewhere"))
        step("ticking on the phone")
        tap("Mark from elsewhere as done")
        try await eventually("the other device sees the tick") {
            try await self.backend.todos(today).first?["isCompleted"] as? Bool == true
        }
        step("deleting on another device")
        try await backend.edit("deleteTodo", "id: \(id)", returning: "message")
        gone(row("from elsewhere", "row-done"))
        step("changing while the app is in the background")
        XCUIDevice.shared.press(.home)
        _ = try await backend.addTodo("while away", today)
        app.activate()
        see(row("while away"))
    }

    func testChangeRefusedAfterAnotherDevice() async throws {
        try await signUp()
        let today = try await backend.today()
        step("opening without live events")
        launch(isNew: false, isSilent: true)
        see(any("empty-space"))
        addTodo("first")
        see(row("first"))
        step("changing something the phone does not know about")
        try await eventually("the first todo reached the server") {
            try await self.backend.todos(today).count == 1
        }
        _ = try await backend.addTodo("theirs", today)
        addTodo("dropped")
        see(any("notice"))
        XCTAssertTrue(any("notice").label.contains("modified by another request"))
        see(row("theirs"))
        gone(row("dropped"))
        tap("Dismiss")
        step("changing it again")
        addTodo("accepted")
        try await eventually("the new todo reached the server") {
            let texts = try await self.backend.todos(today).compactMap { $0["text"] as? String }
            return texts == ["first", "theirs", "accepted"]
        }
    }

    func testOffline() async throws {
        try await signUp()
        addTodo("saved")
        let today = try await backend.today()
        try await eventually("the todo reached the server") {
            try await self.backend.todos(today).count == 1
        }
        step("opening with no connection")
        launch(isNew: false, isOffline: true)
        see(row("saved"))
        see("Offline Mode")
        step("refusing a change")
        tap("Mark saved as done")
        see(any("notice"))
        see(row("saved"))
        step("connecting again")
        launch(isNew: false)
        see(row("saved"))
        gone(text("Offline Mode"))
    }
}
