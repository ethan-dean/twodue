enum TodoCalls {
    private static let fields = """
        id text assignedDate instanceDate recurringTodoId isCompleted isRolledOver isVirtual
        """

    static func todosPure(startDate: Day, endDate: Day) -> ApiCall<[Todo]> {
        ApiCall(
            "todos",
            """
            query ($startDate: Date, $endDate: Date) {
              todos(startDate: $startDate, endDate: $endDate) {
                \(fields)
              }
            }
            """,
            ["startDate": .day(startDate), "endDate": .day(endDate)]
        )
    }

    static func createPure(text: String, assignedDate: Day, position: Int32) -> ApiCall<Todo> {
        ApiCall(
            "createTodo",
            """
            mutation ($text: String!, $assignedDate: Date!, $position: Int!) {
              createTodo(text: $text, assignedDate: $assignedDate, position: $position) {
                \(fields)
              }
            }
            """,
            [
                "text": .text(text),
                "assignedDate": .day(assignedDate),
                "position": .number(position),
            ]
        )
    }

    static func setTextPure(id: RecordId, text: String) -> ApiCall<Todo> {
        ApiCall(
            "updateTodoText",
            """
            mutation ($id: Int!, $text: String!) {
              updateTodoText(id: $id, text: $text) {
                \(fields)
              }
            }
            """,
            ["id": .id(id), "text": .text(text)]
        )
    }

    static func setPositionPure(id: RecordId, position: Int32) -> ApiCall<Todo> {
        ApiCall(
            "updateTodoPosition",
            """
            mutation ($id: Int!, $position: Int!) {
              updateTodoPosition(id: $id, position: $position) {
                \(fields)
              }
            }
            """,
            ["id": .id(id), "position": .number(position)]
        )
    }

    static func setDatePure(id: RecordId, toDate: Day) -> ApiCall<Todo> {
        ApiCall(
            "updateTodoAssignedDate",
            """
            mutation ($id: Int!, $toDate: Date!) {
              updateTodoAssignedDate(id: $id, toDate: $toDate) {
                \(fields)
              }
            }
            """,
            ["id": .id(id), "toDate": .day(toDate)]
        )
    }

    static func completePure(id: RecordId) -> ApiCall<Todo> {
        ApiCall(
            "completeTodo",
            """
            mutation ($id: Int!) {
              completeTodo(id: $id) {
                \(fields)
              }
            }
            """,
            ["id": .id(id)]
        )
    }

    static func uncompletePure(id: RecordId) -> ApiCall<Todo> {
        ApiCall(
            "uncompleteTodo",
            """
            mutation ($id: Int!) {
              uncompleteTodo(id: $id) {
                \(fields)
              }
            }
            """,
            ["id": .id(id)]
        )
    }

    static func deletePure(id: RecordId, deleteAllFuture: Bool) -> ApiCall<MessageResult> {
        ApiCall(
            "deleteTodo",
            """
            mutation ($id: Int!, $deleteAllFuture: Boolean) {
              deleteTodo(id: $id, deleteAllFuture: $deleteAllFuture) {
                message
              }
            }
            """,
            ["id": .id(id), "deleteAllFuture": .flag(deleteAllFuture)]
        )
    }

    static func completeVirtualPure(recurringTodoId: RecordId, instanceDate: Day) -> ApiCall<Todo> {
        ApiCall(
            "completeVirtualTodo",
            """
            mutation ($recurringTodoId: Int!, $instanceDate: Date!) {
              completeVirtualTodo(recurringTodoId: $recurringTodoId, instanceDate: $instanceDate) {
                \(fields)
              }
            }
            """,
            ["recurringTodoId": .id(recurringTodoId), "instanceDate": .day(instanceDate)]
        )
    }

    static func setVirtualTextPure(
        recurringTodoId: RecordId, instanceDate: Day, text: String
    ) -> ApiCall<Todo> {
        ApiCall(
            "updateVirtualTodoText",
            """
            mutation ($recurringTodoId: Int!, $instanceDate: Date!, $text: String!) {
              updateVirtualTodoText(
                recurringTodoId: $recurringTodoId
                instanceDate: $instanceDate
                text: $text
              ) {
                \(fields)
              }
            }
            """,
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
            "updateVirtualTodoPosition",
            """
            mutation ($recurringTodoId: Int!, $instanceDate: Date!, $position: Int!) {
              updateVirtualTodoPosition(
                recurringTodoId: $recurringTodoId
                instanceDate: $instanceDate
                position: $position
              ) {
                \(fields)
              }
            }
            """,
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
            "updateVirtualTodoAssignedDate",
            """
            mutation ($recurringTodoId: Int!, $instanceDate: Date!, $toDate: Date!) {
              updateVirtualTodoAssignedDate(
                recurringTodoId: $recurringTodoId
                instanceDate: $instanceDate
                toDate: $toDate
              ) {
                \(fields)
              }
            }
            """,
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
            "deleteVirtualTodo",
            """
            mutation ($recurringTodoId: Int!, $instanceDate: Date!, $deleteAllFuture: Boolean) {
              deleteVirtualTodo(
                recurringTodoId: $recurringTodoId
                instanceDate: $instanceDate
                deleteAllFuture: $deleteAllFuture
              ) {
                message
              }
            }
            """,
            [
                "recurringTodoId": .id(recurringTodoId),
                "instanceDate": .day(instanceDate),
                "deleteAllFuture": .flag(deleteAllFuture),
            ]
        )
    }
}
