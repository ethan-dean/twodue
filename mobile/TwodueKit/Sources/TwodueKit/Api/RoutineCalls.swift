enum RoutineCalls {
    static func routinesPure() -> ApiCall<[Routine]> {
        ApiCall(
            "routines",
            """
            query {
              routines {
                id name stepCount
              }
            }
            """
        )
    }

    static func routinePure(id: RecordId) -> ApiCall<RoutineDetail> {
        ApiCall(
            "routine",
            """
            query ($id: Int!) {
              routine(id: $id) {
                id name
                steps {
                  id text notes
                }
                schedules {
                  dayOfWeek promptTime
                }
              }
            }
            """,
            ["id": .id(id)]
        )
    }

    static func createPure(name: String) -> ApiCall<Routine> {
        ApiCall(
            "createRoutine",
            """
            mutation ($name: String!) {
              createRoutine(name: $name) {
                id name stepCount
              }
            }
            """,
            ["name": .text(name)]
        )
    }

    static func renamePure(id: RecordId, name: String) -> ApiCall<Routine> {
        ApiCall(
            "updateRoutineName",
            """
            mutation ($id: Int!, $name: String!) {
              updateRoutineName(id: $id, name: $name) {
                id name stepCount
              }
            }
            """,
            ["id": .id(id), "name": .text(name)]
        )
    }

    static func deletePure(id: RecordId) -> ApiCall<MessageResult> {
        ApiCall(
            "deleteRoutine",
            """
            mutation ($id: Int!) {
              deleteRoutine(id: $id) {
                message
              }
            }
            """,
            ["id": .id(id)]
        )
    }

    static func createStepPure(
        routineId: RecordId, text: String, notes: String?
    ) -> ApiCall<RoutineStep> {
        ApiCall(
            "createRoutineStep",
            """
            mutation ($routineId: Int!, $text: String!, $notes: String) {
              createRoutineStep(routineId: $routineId, text: $text, notes: $notes) {
                id text notes
              }
            }
            """,
            ["routineId": .id(routineId), "text": .text(text), "notes": .optional(notes)]
        )
    }

    static func setStepTextPure(
        routineId: RecordId, stepId: RecordId, text: String
    ) -> ApiCall<RoutineStep> {
        ApiCall(
            "updateRoutineStepText",
            """
            mutation ($routineId: Int!, $stepId: Int!, $text: String!) {
              updateRoutineStepText(routineId: $routineId, stepId: $stepId, text: $text) {
                id text notes
              }
            }
            """,
            ["routineId": .id(routineId), "stepId": .id(stepId), "text": .text(text)]
        )
    }

    static func setStepNotesPure(
        routineId: RecordId, stepId: RecordId, notes: String?
    ) -> ApiCall<RoutineStep> {
        ApiCall(
            "updateRoutineStepNotes",
            """
            mutation ($routineId: Int!, $stepId: Int!, $notes: String) {
              updateRoutineStepNotes(routineId: $routineId, stepId: $stepId, notes: $notes) {
                id text notes
              }
            }
            """,
            ["routineId": .id(routineId), "stepId": .id(stepId), "notes": .optional(notes)]
        )
    }

    static func setStepPositionPure(
        routineId: RecordId, stepId: RecordId, position: Int32
    ) -> ApiCall<RoutineStep> {
        ApiCall(
            "updateRoutineStepPosition",
            """
            mutation ($routineId: Int!, $stepId: Int!, $position: Int!) {
              updateRoutineStepPosition(
                routineId: $routineId
                stepId: $stepId
                position: $position
              ) {
                id text notes
              }
            }
            """,
            ["routineId": .id(routineId), "stepId": .id(stepId), "position": .number(position)]
        )
    }

    static func deleteStepPure(routineId: RecordId, stepId: RecordId) -> ApiCall<MessageResult> {
        ApiCall(
            "deleteRoutineStep",
            """
            mutation ($routineId: Int!, $stepId: Int!) {
              deleteRoutineStep(routineId: $routineId, stepId: $stepId) {
                message
              }
            }
            """,
            ["routineId": .id(routineId), "stepId": .id(stepId)]
        )
    }

    static func setSchedulesPure(
        routineId: RecordId, schedules: [RoutineSchedule]
    ) -> ApiCall<[RoutineSchedule]> {
        ApiCall(
            "setRoutineSchedules",
            """
            mutation ($routineId: Int!, $schedules: [RoutineScheduleInput!]) {
              setRoutineSchedules(routineId: $routineId, schedules: $schedules) {
                dayOfWeek promptTime
              }
            }
            """,
            ["routineId": .id(routineId), "schedules": .schedules(schedules)]
        )
    }

    static func promptsPure() -> ApiCall<[RoutinePrompt]> {
        ApiCall(
            "pendingRoutinePrompts",
            """
            query {
              pendingRoutinePrompts {
                routineId routineName stepCount scheduledTime
              }
            }
            """
        )
    }

    static func dismissPromptPure(routineId: RecordId) -> ApiCall<MessageResult> {
        ApiCall(
            "dismissRoutinePrompt",
            """
            mutation ($routineId: Int!) {
              dismissRoutinePrompt(routineId: $routineId) {
                message
              }
            }
            """,
            ["routineId": .id(routineId)]
        )
    }

    static func quickCompletePure(
        routineId: RecordId, completedStepIds: [RecordId]
    ) -> ApiCall<RoutineRun> {
        ApiCall(
            "quickCompleteRoutine",
            """
            mutation ($routineId: Int!, $completedStepIds: [Int!]) {
              quickCompleteRoutine(routineId: $routineId, completedStepIds: $completedStepIds) {
                id routineId routineName status
                stepCompletions {
                  stepId stepText stepNotes status
                }
              }
            }
            """,
            ["routineId": .id(routineId), "completedStepIds": .numbers(completedStepIds)]
        )
    }

    static func startPure(routineId: RecordId) -> ApiCall<RoutineRun> {
        ApiCall(
            "startRoutine",
            """
            mutation ($routineId: Int!) {
              startRoutine(routineId: $routineId) {
                id routineId routineName status
                stepCompletions {
                  stepId stepText stepNotes status
                }
              }
            }
            """,
            ["routineId": .id(routineId)]
        )
    }

    static func activeRunPure(routineId: RecordId) -> ApiCall<RoutineRun?> {
        ApiCall(
            "activeRoutineExecution",
            """
            query ($routineId: Int!) {
              activeRoutineExecution(routineId: $routineId) {
                id routineId routineName status
                stepCompletions {
                  stepId stepText stepNotes status
                }
              }
            }
            """,
            ["routineId": .id(routineId)]
        )
    }

    static func completeStepPure(
        completionId: RecordId, stepId: RecordId, action: String
    ) -> ApiCall<StepCompletion> {
        ApiCall(
            "completeRoutineStep",
            """
            mutation ($completionId: Int!, $stepId: Int!, $action: String!) {
              completeRoutineStep(completionId: $completionId, stepId: $stepId, action: $action) {
                stepId stepText stepNotes status
              }
            }
            """,
            ["completionId": .id(completionId), "stepId": .id(stepId), "action": .text(action)]
        )
    }

    static func finishPure(completionId: RecordId) -> ApiCall<RoutineRun> {
        ApiCall(
            "finishRoutineExecution",
            """
            mutation ($completionId: Int!) {
              finishRoutineExecution(completionId: $completionId) {
                id routineId routineName status
                stepCompletions {
                  stepId stepText stepNotes status
                }
              }
            }
            """,
            ["completionId": .id(completionId)]
        )
    }

    static func abandonPure(completionId: RecordId) -> ApiCall<RoutineRun> {
        ApiCall(
            "abandonRoutineExecution",
            """
            mutation ($completionId: Int!) {
              abandonRoutineExecution(completionId: $completionId) {
                id routineId routineName status
                stepCompletions {
                  stepId stepText stepNotes status
                }
              }
            }
            """,
            ["completionId": .id(completionId)]
        )
    }

    static func analyticsPure(
        routineId: RecordId, startDate: Day, endDate: Day
    ) -> ApiCall<RoutineAnalytics> {
        ApiCall(
            "routineAnalytics",
            """
            query ($routineId: Int!, $startDate: Date!, $endDate: Date!) {
              routineAnalytics(routineId: $routineId, startDate: $startDate, endDate: $endDate) {
                calendarData currentStreak longestStreak completionRate totalCompletions
                stepAnalytics {
                  stepId stepText completedCount skippedCount
                }
              }
            }
            """,
            ["routineId": .id(routineId), "startDate": .day(startDate), "endDate": .day(endDate)]
        )
    }
}
