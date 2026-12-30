import XCTest

final class RoutineTests: PhoneTest {
    private func addStep(_ text: String, notes: String? = nil) {
        tap("Add step")
        type(text, into: "Step text")
        if let notes { type(notes, into: "Notes (optional)") }
        tap("Add")
        see(row(text, "step"))
    }

    func testRoutineFromStartToStatistics() async throws {
        try await signUp()
        step("creating a routine with steps")
        tap("Routines")
        tap("Add routine")
        type("Morning\n", into: "Routine name")
        see("No steps yet")
        XCTAssertFalse(button("Start").isEnabled)
        addStep("Stretch", notes: "slowly")
        addStep("Coffee")
        step("setting a schedule")
        tap(any("schedule"))
        tap("All")
        see("7/7")
        tap("None")
        see("0/7")
        tap("All")
        tap("Save")
        gone(text("7/7"))
        step("running it")
        tap("Start")
        see("0 of 2")
        tap("Complete")
        see("1 of 2")
        tap(any("notes"))
        type("no sugar\n", into: "Add notes for this step...")
        see(button("no sugar"))
        tap("Skip")
        tap("Finish Routine")
        gone(any("progress"))
        step("reading the statistics")
        tap("Statistics")
        see(any("month"))
        see("Step Performance")
        see("1 completed • 0 skipped")
        see("0 completed • 1 skipped")
        tap("Previous month")
        tap("Next month")
        tap("Steps")
        step("abandoning a run")
        tap("Start")
        tap("Abandon routine")
        tap("Abandon")
        gone(any("progress"))
        step("deleting the routine")
        tap("Routines")
        swipe(row("Morning", "routine"), revealing: "Delete")
        tap("Delete Routine")
        gone(row("Morning", "routine"))
    }

    func testRunFollowsAnotherDevice() async throws {
        try await signUp()
        let id = try await backend.addRoutine("Shared", steps: ["one", "two"])
        step("starting the run on the phone")
        tap("Routines")
        tap("Start Shared")
        see("0 of 2")
        step("finishing a step elsewhere")
        let query = """
            query ($id: Int!) {
              activeRoutineExecution(routineId: $id) { id stepCompletions { stepId } }
            }
            """
        let data = try await backend.send(query, ["id": id])
        let run = data["activeRoutineExecution"] as? Json
        let runId = try idPure(run)
        let steps = run?["stepCompletions"] as? [Json] ?? []
        let stepId = try XCTUnwrap(steps.first?["stepId"] as? Int)
        try await backend.send(
            """
            mutation ($run: Int!, $step: Int!) {
              completeRoutineStep(completionId: $run, stepId: $step, action: "complete") { id }
            }
            """,
            ["run": runId, "step": stepId]
        )
        see("1 of 2")
        step("ending the run elsewhere")
        try await backend.send(
            "mutation ($run: Int!) { abandonRoutineExecution(completionId: $run) { id } }",
            ["run": runId]
        )
        gone(any("progress"))
    }

    func testPrompts() async throws {
        try await signUp()
        let first = try await backend.addRoutine("First", steps: ["a", "b"])
        let second = try await backend.addRoutine("Second", steps: ["c", "d"])
        step("showing both due routines")
        try await backend.schedulePromptNow(first)
        try await backend.schedulePromptNow(second)
        see("Scheduled Routines")
        see("First")
        see("Second")
        step("closing without dismissing")
        tap("Close")
        gone(text("Scheduled Routine"))
        launch(isNew: false)
        see("Scheduled Routines")
        step("putting one off until tomorrow")
        tap("Later")
        gone(text("Scheduled Routines"))
        see("Second")
        step("marking the other as partly done")
        tap("Partially Done")
        tap("c")
        tap("d")
        XCTAssertFalse(button("Mark Done").isEnabled)
        tap("d")
        tap("Mark Done")
        gone(text("Scheduled Routine"))
        step("checking nothing is due any more")
        launch(isNew: false)
        see(any("empty-space"))
        let prompts = try await backend.send("{ pendingRoutinePrompts { routineId } }")
        XCTAssertEqual((prompts["pendingRoutinePrompts"] as? [Json])?.count, 0)
    }
}
