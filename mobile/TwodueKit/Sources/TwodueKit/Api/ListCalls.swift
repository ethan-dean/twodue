enum ListCalls {
    static func listsPure() -> ApiCall<Versioned<[LaterList]>> {
        ApiCall(.laterLists)
    }

    static func createListPure(listName: String) -> ApiCall<LaterList> {
        ApiCall(.createLaterList, ["listName": .text(listName)])
    }

    static func renameListPure(id: RecordId, listName: String) -> ApiCall<LaterList> {
        ApiCall(.updateLaterListName, ["id": .id(id), "listName": .text(listName)])
    }

    static func deleteListPure(id: RecordId) -> ApiCall<MessageResult> {
        ApiCall(.deleteLaterList, ["id": .id(id)])
    }

    static func itemsPure(listId: RecordId) -> ApiCall<Versioned<[LaterItem]>> {
        ApiCall(.laterListTodos, ["listId": .id(listId)])
    }

    static func createItemPure(
        listId: RecordId, text: String, position: Int32
    ) -> ApiCall<LaterItem> {
        ApiCall(
            .createLaterListTodo,
            ["listId": .id(listId), "text": .text(text), "position": .number(position)]
        )
    }

    static func setTextPure(listId: RecordId, id: RecordId, text: String) -> ApiCall<LaterItem> {
        ApiCall(
            .updateLaterListTodoText,
            ["listId": .id(listId), "id": .id(id), "text": .text(text)]
        )
    }

    static func setPositionPure(
        listId: RecordId, id: RecordId, position: Int32
    ) -> ApiCall<LaterItem> {
        ApiCall(
            .updateLaterListTodoPosition,
            ["listId": .id(listId), "id": .id(id), "position": .number(position)]
        )
    }

    static func completePure(listId: RecordId, id: RecordId) -> ApiCall<LaterItem> {
        ApiCall(.completeLaterListTodo, ["listId": .id(listId), "id": .id(id)])
    }

    static func uncompletePure(listId: RecordId, id: RecordId) -> ApiCall<LaterItem> {
        ApiCall(.uncompleteLaterListTodo, ["listId": .id(listId), "id": .id(id)])
    }

    static func deleteItemPure(listId: RecordId, id: RecordId) -> ApiCall<MessageResult> {
        ApiCall(.deleteLaterListTodo, ["listId": .id(listId), "id": .id(id)])
    }
}
