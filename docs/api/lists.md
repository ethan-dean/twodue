# lists

## Operations
All events are `LATER_LIST_CHANGED` with the action shown and the list id. An import sends one `LIST_CREATED` without an id.

| REST | GraphQL | Action | Errors |
|---|---|---|---|
| `GET /api/later-lists` | `laterLists` | | |
| `POST /api/later-lists` | `createLaterList` | `LIST_CREATED` | `A list with this name already exists` |
| `PUT /api/later-lists/{id}/name` | `updateLaterListName` | `LIST_UPDATED` | L, duplicate name |
| `DELETE /api/later-lists/{id}` | `deleteLaterList` | `LIST_DELETED` | L |
| `GET /api/later-lists/{listId}/todos` | `laterListTodos` | | L |
| `POST /api/later-lists/{listId}/todos` | `createLaterListTodo` | `TODOS_UPDATED` | L |
| `PUT /api/later-lists/{listId}/todos/{id}/text` | `updateLaterListTodoText` | `TODOS_UPDATED` | L, I |
| `PUT /api/later-lists/{listId}/todos/{id}/position` | `updateLaterListTodoPosition` | `TODOS_UPDATED` | L, I, `Todo not found in list` |
| `POST /api/later-lists/{listId}/todos/{id}/complete` | `completeLaterListTodo` | `TODOS_UPDATED` | L, I |
| `POST /api/later-lists/{listId}/todos/{id}/uncomplete` | `uncompleteLaterListTodo` | `TODOS_UPDATED` | L, I |
| `DELETE /api/later-lists/{listId}/todos/{id}` | `deleteLaterListTodo` | `TODOS_UPDATED` | L, I |

L: `List not found`, `Unauthorized access to list`. I: `Todo not found`, `Todo does not belong to this list`.

## Behaviour
- List name required (`List name is required`), unique per user. Item text required (`Text is required`).
- Reorder requires a position (`Position is required`, `Position must be non-negative`, `Position is out of range`). Limits are in `conventions.md`.
- Success messages: `List deleted successfully`, `Todo deleted successfully`. Deleting a list deletes its items.
- Lists are ordered by name, items by position.
- Creating without a position appends. With one, it is the stored 1-based position and later items shift down.
- Reorder takes a 0-based index, must be non-negative, and may cross between unfinished and finished.
- Complete moves the item to the top of the finished section, uncomplete to the bottom of the unfinished section.
- Delete renumbers from 1.
