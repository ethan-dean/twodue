enum TodoCalls {
    static func todosPure(startDate: Day, endDate: Day) -> ApiCall<Versioned<[Todo]>> {
        ApiCall(.todos, ["startDate": .day(startDate), "endDate": .day(endDate)])
    }

    static func createPure(text: String, assignedDate: Day, position: Int32) -> ApiCall<Todo> {
        ApiCall(
            .createTodo,
            [
                "text": .text(text),
                "assignedDate": .day(assignedDate),
                "position": .number(position),
            ]
        )
    }

    static func setTextPure(id: RecordId, text: String) -> ApiCall<Todo> {
        ApiCall(.updateTodoText, ["id": .id(id), "text": .text(text)])
    }

    static func setPositionPure(id: RecordId, position: Int32) -> ApiCall<Todo> {
        ApiCall(.updateTodoPosition, ["id": .id(id), "position": .number(position)])
    }

    static func setDatePure(id: RecordId, toDate: Day) -> ApiCall<Todo> {
        ApiCall(.updateTodoAssignedDate, ["id": .id(id), "toDate": .day(toDate)])
    }

    static func completePure(id: RecordId) -> ApiCall<Todo> {
        ApiCall(.completeTodo, ["id": .id(id)])
    }

    static func uncompletePure(id: RecordId) -> ApiCall<Todo> {
        ApiCall(.uncompleteTodo, ["id": .id(id)])
    }

    static func deletePure(id: RecordId, deleteAllFuture: Bool) -> ApiCall<MessageResult> {
        ApiCall(.deleteTodo, ["id": .id(id), "deleteAllFuture": .flag(deleteAllFuture)])
    }

    static func completeVirtualPure(recurringTodoId: RecordId, instanceDate: Day) -> ApiCall<Todo> {
        ApiCall(
            .completeVirtualTodo,
            ["recurringTodoId": .id(recurringTodoId), "instanceDate": .day(instanceDate)]
        )
    }

    static func setVirtualTextPure(
        recurringTodoId: RecordId, instanceDate: Day, text: String
    ) -> ApiCall<Todo> {
        ApiCall(
            .updateVirtualTodoText,
            [
                "recurringTodoId": .id(recurringTodoId),
                "instanceDate": .day(instanceDate),
                "text": .text(text),
            ]
        )
    }

    static func setVirtualPositionPure(
        recurringTodoId: RecordId, instanceDate: Day, position: Int32
    ) -> ApiCall<Todo> {
        ApiCall(
            .updateVirtualTodoPosition,
            [
                "recurringTodoId": .id(recurringTodoId),
                "instanceDate": .day(instanceDate),
                "position": .number(position),
            ]
        )
    }

    static func setVirtualDatePure(
        recurringTodoId: RecordId, instanceDate: Day, toDate: Day
    ) -> ApiCall<Todo> {
        ApiCall(
            .updateVirtualTodoAssignedDate,
            [
                "recurringTodoId": .id(recurringTodoId),
                "instanceDate": .day(instanceDate),
                "toDate": .day(toDate),
            ]
        )
    }

    static func deleteVirtualPure(
        recurringTodoId: RecordId, instanceDate: Day, deleteAllFuture: Bool
    ) -> ApiCall<MessageResult> {
        ApiCall(
            .deleteVirtualTodo,
            [
                "recurringTodoId": .id(recurringTodoId),
                "instanceDate": .day(instanceDate),
                "deleteAllFuture": .flag(deleteAllFuture),
            ]
        )
    }
}
