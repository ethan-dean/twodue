enum ListCalls {
    private static let fields = "id text isCompleted"

    static func listsPure() -> ApiCall<[LaterList]> {
        ApiCall(
            "laterLists",
            """
            query {
              laterLists {
                id listName
              }
            }
            """
        )
    }

    static func createListPure(listName: String) -> ApiCall<LaterList> {
        ApiCall(
            "createLaterList",
            """
            mutation ($listName: String!) {
              createLaterList(listName: $listName) {
                id listName
              }
            }
            """,
            ["listName": .text(listName)]
        )
    }

    static func renameListPure(id: RecordId, listName: String) -> ApiCall<LaterList> {
        ApiCall(
            "updateLaterListName",
            """
            mutation ($id: Int!, $listName: String!) {
              updateLaterListName(id: $id, listName: $listName) {
                id listName
              }
            }
            """,
            ["id": .id(id), "listName": .text(listName)]
        )
    }

    static func deleteListPure(id: RecordId) -> ApiCall<MessageResult> {
        ApiCall(
            "deleteLaterList",
            """
            mutation ($id: Int!) {
              deleteLaterList(id: $id) {
                message
              }
            }
            """,
            ["id": .id(id)]
        )
    }

    static func itemsPure(listId: RecordId) -> ApiCall<[LaterItem]> {
        ApiCall(
            "laterListTodos",
            """
            query ($listId: Int!) {
              laterListTodos(listId: $listId) {
                \(fields)
              }
            }
            """,
            ["listId": .id(listId)]
        )
    }

    static func createItemPure(
        listId: RecordId, text: String, position: Int32
    ) -> ApiCall<LaterItem> {
        ApiCall(
            "createLaterListTodo",
            """
            mutation ($listId: Int!, $text: String!, $position: Int) {
              createLaterListTodo(listId: $listId, text: $text, position: $position) {
                \(fields)
              }
            }
            """,
            ["listId": .id(listId), "text": .text(text), "position": .number(position)]
        )
    }

    static func setTextPure(listId: RecordId, id: RecordId, text: String) -> ApiCall<LaterItem> {
        ApiCall(
            "updateLaterListTodoText",
            """
            mutation ($listId: Int!, $id: Int!, $text: String!) {
              updateLaterListTodoText(listId: $listId, id: $id, text: $text) {
                \(fields)
              }
            }
            """,
            ["listId": .id(listId), "id": .id(id), "text": .text(text)]
        )
    }

    static func setPositionPure(
        listId: RecordId, id: RecordId, position: Int32
    ) -> ApiCall<LaterItem> {
        ApiCall(
            "updateLaterListTodoPosition",
            """
            mutation ($listId: Int!, $id: Int!, $position: Int!) {
              updateLaterListTodoPosition(listId: $listId, id: $id, position: $position) {
                \(fields)
              }
            }
            """,
            ["listId": .id(listId), "id": .id(id), "position": .number(position)]
        )
    }

    static func completePure(listId: RecordId, id: RecordId) -> ApiCall<LaterItem> {
        ApiCall(
            "completeLaterListTodo",
            """
            mutation ($listId: Int!, $id: Int!) {
              completeLaterListTodo(listId: $listId, id: $id) {
                \(fields)
              }
            }
            """,
            ["listId": .id(listId), "id": .id(id)]
        )
    }

    static func uncompletePure(listId: RecordId, id: RecordId) -> ApiCall<LaterItem> {
        ApiCall(
            "uncompleteLaterListTodo",
            """
            mutation ($listId: Int!, $id: Int!) {
              uncompleteLaterListTodo(listId: $listId, id: $id) {
                \(fields)
              }
            }
            """,
            ["listId": .id(listId), "id": .id(id)]
        )
    }

    static func deleteItemPure(listId: RecordId, id: RecordId) -> ApiCall<MessageResult> {
        ApiCall(
            "deleteLaterListTodo",
            """
            mutation ($listId: Int!, $id: Int!) {
              deleteLaterListTodo(listId: $listId, id: $id) {
                message
              }
            }
            """,
            ["listId": .id(listId), "id": .id(id)]
        )
    }
}
