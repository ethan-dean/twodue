import XCTest

final class ListTests: PhoneTest {
    private func addItem(_ text: String) {
        tap("Add item")
        type(text + "\n", into: "Enter item text...")
        see(row(text))
    }

    private func addList(_ name: String) {
        tap("Add list")
        type(name + "\n", into: "e.g., Movies to Watch")
    }

    func testListsAndItems() async throws {
        try await signUp()
        step("creating a list")
        tap("Later")
        addList("Films")
        see(any("rename"))
        step("adding, editing and ticking items")
        for name in ["one", "two"] { addItem(name) }
        pullDown()
        type("zero\n", into: "Enter item text...")
        see(row("zero"))
        XCTAssertEqual(labels("row"), ["zero", "one", "two"])
        tap(row("one"))
        replace("one", with: "changed", in: "Enter item text...")
        tap("Save")
        tap("Mark two as done")
        see(row("two", "row-done"))
        tap("Mark two as not done")
        see(row("two"))
        swipe(row("changed"), revealing: "Delete")
        gone(row("changed"))
        step("renaming the list")
        tap(any("rename"))
        replace("Films", with: "Movies", in: "List name")
        tap("Save")
        step("refusing a duplicate name")
        tap("Later")
        see(row("Movies", "list"))
        addList("Movies")
        see(any("notice"))
        XCTAssertEqual(labels("list"), ["Movies"])
        tap("Dismiss")
        step("deleting the list")
        swipe(row("Movies", "list"), revealing: "Delete")
        tap("Delete List")
        gone(row("Movies", "list"))
    }

    func testListDeletedElsewhereCloses() async throws {
        try await signUp()
        tap("Later")
        addList("Shared")
        see(any("rename"))
        step("deleting the open list from another device")
        let lists = try await backend.send("{ laterLists { id } }")["laterLists"] as? [Json]
        let id = try idPure(lists?.first)
        try await backend.send(
            "mutation ($id: Int!) { deleteLaterList(id: $id) { message } }", ["id": id])
        gone(any("rename"))
        see(any("empty-space"))
        XCTAssertFalse(row("Shared", "list").exists)
    }
}
