import { request } from './api';
import type { LaterList, LaterListTodo } from '../types';

export const laterListApi = {
  getAllLists(): Promise<LaterList[]> {
    return request('laterLists');
  },

  createList(listName: string): Promise<LaterList> {
    return request('createLaterList', { listName });
  },

  updateListName(id: number, listName: string): Promise<LaterList> {
    return request('updateLaterListName', { id, listName });
  },

  deleteList(id: number): Promise<{ message: string }> {
    return request('deleteLaterList', { id });
  },

  getTodosForList(listId: number): Promise<LaterListTodo[]> {
    return request('laterListTodos', { listId });
  },

  createTodo(listId: number, text: string): Promise<LaterListTodo> {
    return request('createLaterListTodo', { listId, text });
  },

  updateTodoText(listId: number, id: number, text: string): Promise<LaterListTodo> {
    return request('updateLaterListTodoText', { listId, id, text });
  },

  updateTodoPosition(listId: number, id: number, position: number): Promise<LaterListTodo> {
    return request('updateLaterListTodoPosition', { listId, id, position });
  },

  completeTodo(listId: number, id: number): Promise<LaterListTodo> {
    return request('completeLaterListTodo', { listId, id });
  },

  uncompleteTodo(listId: number, id: number): Promise<LaterListTodo> {
    return request('uncompleteLaterListTodo', { listId, id });
  },

  deleteTodo(listId: number, id: number): Promise<{ message: string }> {
    return request('deleteLaterListTodo', { listId, id });
  },
};
