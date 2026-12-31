enum RoutineCalls {
    static func routinesPure() -> ApiCall<Versioned<[Routine]>> {
        ApiCall(.routines)
    }

    static func routinePure(id: RecordId) -> ApiCall<Versioned<RoutineDetail>> {
        ApiCall(.routine, ["id": .id(id)])
    }

    static func createPure(name: String) -> ApiCall<Routine> {
        ApiCall(.createRoutine, ["name": .text(name)])
    }

    static func renamePure(id: RecordId, name: String) -> ApiCall<Routine> {
        ApiCall(.updateRoutineName, ["id": .id(id), "name": .text(name)])
    }

    static func deletePure(id: RecordId) -> ApiCall<MessageResult> {
        ApiCall(.deleteRoutine, ["id": .id(id)])
    }

    static func createStepPure(
        routineId: RecordId, text: String, notes: String?
    ) -> ApiCall<RoutineStep> {
        ApiCall(
            .createRoutineStep,
            ["routineId": .id(routineId), "text": .text(text), "notes": .optional(notes)]
        )
    }

    static func setStepTextPure(
        routineId: RecordId, stepId: RecordId, text: String
    ) -> ApiCall<RoutineStep> {
        ApiCall(
            .updateRoutineStepText,
            ["routineId": .id(routineId), "stepId": .id(stepId), "text": .text(text)]
        )
    }

    static func setStepNotesPure(
        routineId: RecordId, stepId: RecordId, notes: String?
    ) -> ApiCall<RoutineStep> {
        ApiCall(
            .updateRoutineStepNotes,
            ["routineId": .id(routineId), "stepId": .id(stepId), "notes": .optional(notes)]
        )
    }

    static func setStepPositionPure(
        routineId: RecordId, stepId: RecordId, position: Int32
    ) -> ApiCall<RoutineStep> {
        ApiCall(
            .updateRoutineStepPosition,
            ["routineId": .id(routineId), "stepId": .id(stepId), "position": .number(position)]
        )
    }

    static func deleteStepPure(routineId: RecordId, stepId: RecordId) -> ApiCall<MessageResult> {
        ApiCall(.deleteRoutineStep, ["routineId": .id(routineId), "stepId": .id(stepId)])
    }

    static func setSchedulesPure(
        routineId: RecordId, schedules: [RoutineSchedule]
    ) -> ApiCall<[RoutineSchedule]> {
        ApiCall(
            .setRoutineSchedules,
            ["routineId": .id(routineId), "schedules": .schedules(schedules)]
        )
    }

    static func promptsPure() -> ApiCall<Versioned<[RoutinePrompt]>> {
        ApiCall(.pendingRoutinePrompts)
    }

    static func dismissPromptPure(routineId: RecordId) -> ApiCall<MessageResult> {
        ApiCall(.dismissRoutinePrompt, ["routineId": .id(routineId)])
    }

    static func quickCompletePure(
        routineId: RecordId, completedStepIds: [RecordId]
    ) -> ApiCall<RoutineRun> {
        ApiCall(
            .quickCompleteRoutine,
            ["routineId": .id(routineId), "completedStepIds": .numbers(completedStepIds)]
        )
    }

    static func startPure(routineId: RecordId) -> ApiCall<RoutineRun> {
        ApiCall(.startRoutine, ["routineId": .id(routineId)])
    }

    static func activeRunPure(routineId: RecordId) -> ApiCall<Versioned<RoutineRun?>> {
        ApiCall(.activeRoutineExecution, ["routineId": .id(routineId)])
    }

    static func completeStepPure(
        completionId: RecordId, stepId: RecordId, action: String
    ) -> ApiCall<StepCompletion> {
        ApiCall(
            .completeRoutineStep,
            ["completionId": .id(completionId), "stepId": .id(stepId), "action": .text(action)]
        )
    }

    static func finishPure(completionId: RecordId) -> ApiCall<RoutineRun> {
        ApiCall(.finishRoutineExecution, ["completionId": .id(completionId)])
    }

    static func abandonPure(completionId: RecordId) -> ApiCall<RoutineRun> {
        ApiCall(.abandonRoutineExecution, ["completionId": .id(completionId)])
    }

    static func analyticsPure(
        routineId: RecordId, startDate: Day, endDate: Day
    ) -> ApiCall<Versioned<RoutineAnalytics>> {
        ApiCall(
            .routineAnalytics,
            ["routineId": .id(routineId), "startDate": .day(startDate), "endDate": .day(endDate)]
        )
    }
}
