import { request } from './api';
import type { LaterList, LaterListTodo } from '../types';

const ITEM_FIELDS = 'id text isCompleted completedAt position';

export const laterListApi = {
  getAllLists(): Promise<LaterList[]> {
    return request(
      'laterLists',
      `
      query {
        laterLists {
          id listName
        }
      }
    `
    );
  },

  createList(listName: string): Promise<LaterList> {
    return request(
      'createLaterList',
      `
      mutation ($listName: String!) {
        createLaterList(listName: $listName) {
          id listName
        }
      }
    `,
      { listName }
    );
  },

  updateListName(id: number, listName: string): Promise<LaterList> {
    return request(
      'updateLaterListName',
      `
      mutation ($id: Int!, $listName: String!) {
        updateLaterListName(id: $id, listName: $listName) {
          id listName
        }
      }
    `,
      { id, listName }
    );
  },

  deleteList(id: number): Promise<{ message: string }> {
    return request(
      'deleteLaterList',
      `
      mutation ($id: Int!) {
        deleteLaterList(id: $id) {
          message
        }
      }
    `,
      { id }
    );
  },

  getTodosForList(listId: number): Promise<LaterListTodo[]> {
    return request(
      'laterListTodos',
      `
      query ($listId: Int!) {
        laterListTodos(listId: $listId) {
          ${ITEM_FIELDS}
        }
      }
    `,
      { listId }
    );
  },

  createTodo(listId: number, text: string): Promise<LaterListTodo> {
    return request(
      'createLaterListTodo',
      `
      mutation ($listId: Int!, $text: String!) {
        createLaterListTodo(listId: $listId, text: $text) {
          ${ITEM_FIELDS}
        }
      }
    `,
      { listId, text }
    );
  },

  updateTodoText(listId: number, id: number, text: string): Promise<LaterListTodo> {
    return request(
      'updateLaterListTodoText',
      `
      mutation ($listId: Int!, $id: Int!, $text: String!) {
        updateLaterListTodoText(listId: $listId, id: $id, text: $text) {
          ${ITEM_FIELDS}
        }
      }
    `,
      { listId, id, text }
    );
  },

  updateTodoPosition(listId: number, id: number, position: number): Promise<LaterListTodo> {
    return request(
      'updateLaterListTodoPosition',
      `
      mutation ($listId: Int!, $id: Int!, $position: Int!) {
        updateLaterListTodoPosition(listId: $listId, id: $id, position: $position) {
          ${ITEM_FIELDS}
        }
      }
    `,
      { listId, id, position }
    );
  },

  completeTodo(listId: number, id: number): Promise<LaterListTodo> {
    return request(
      'completeLaterListTodo',
      `
      mutation ($listId: Int!, $id: Int!) {
        completeLaterListTodo(listId: $listId, id: $id) {
          ${ITEM_FIELDS}
        }
      }
    `,
      { listId, id }
    );
  },

  uncompleteTodo(listId: number, id: number): Promise<LaterListTodo> {
    return request(
      'uncompleteLaterListTodo',
      `
      mutation ($listId: Int!, $id: Int!) {
        uncompleteLaterListTodo(listId: $listId, id: $id) {
          ${ITEM_FIELDS}
        }
      }
    `,
      { listId, id }
    );
  },

  deleteTodo(listId: number, id: number): Promise<{ message: string }> {
    return request(
      'deleteLaterListTodo',
      `
      mutation ($listId: Int!, $id: Int!) {
        deleteLaterListTodo(listId: $listId, id: $id) {
          message
        }
      }
    `,
      { listId, id }
    );
  },
};
