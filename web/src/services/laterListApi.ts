import { request } from './api';
import type { Versioned, LaterList, LaterListTodo } from '../types';

export const laterListApi = {
  getAllLists(): Promise<Versioned<LaterList[]>> {
    return request('laterLists');
  },

  createList(version: number, listName: string): Promise<LaterList> {
    return request('createLaterList', { version, listName });
  },

  updateListName(version: number, id: number, listName: string): Promise<LaterList> {
    return request('updateLaterListName', { version, id, listName });
  },

  deleteList(version: number, id: number): Promise<{ message: string }> {
    return request('deleteLaterList', { version, id });
  },

  getTodosForList(listId: number): Promise<Versioned<LaterListTodo[]>> {
    return request('laterListTodos', { listId });
  },

  createTodo(version: number, listId: number, text: string): Promise<LaterListTodo> {
    return request('createLaterListTodo', { version, listId, text });
  },

  updateTodoText(
    version: number,
    listId: number,
    id: number,
    text: string
  ): Promise<LaterListTodo> {
    return request('updateLaterListTodoText', { version, listId, id, text });
  },

  updateTodoPosition(
    version: number,
    listId: number,
    id: number,
    position: number
  ): Promise<LaterListTodo> {
    return request('updateLaterListTodoPosition', { version, listId, id, position });
  },

  completeTodo(version: number, listId: number, id: number): Promise<LaterListTodo> {
    return request('completeLaterListTodo', { version, listId, id });
  },

  uncompleteTodo(version: number, listId: number, id: number): Promise<LaterListTodo> {
    return request('uncompleteLaterListTodo', { version, listId, id });
  },

  deleteTodo(version: number, listId: number, id: number): Promise<{ message: string }> {
    return request('deleteLaterListTodo', { version, listId, id });
  },
};
