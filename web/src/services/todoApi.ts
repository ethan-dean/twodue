import { request } from './api';
import type { Todo } from '../types';

export const todoApi = {
  getTodosForDateRange(startDate: string, endDate: string): Promise<Todo[]> {
    return request('todos', { startDate, endDate });
  },

  createTodo(text: string, assignedDate: string): Promise<Todo> {
    return request('createTodo', { text, assignedDate });
  },

  updateTodoText(id: number, text: string): Promise<Todo> {
    return request('updateTodoText', { id, text });
  },

  updateTodoPosition(id: number, position: number): Promise<Todo> {
    return request('updateTodoPosition', { id, position });
  },

  updateTodoAssignedDate(id: number, toDate: string): Promise<Todo> {
    return request('updateTodoAssignedDate', { id, toDate });
  },

  completeTodo(id: number): Promise<Todo> {
    return request('completeTodo', { id });
  },

  uncompleteTodo(id: number): Promise<Todo> {
    return request('uncompleteTodo', { id });
  },

  deleteTodo(id: number, deleteAllFuture = false): Promise<{ message: string }> {
    return request('deleteTodo', { id, deleteAllFuture });
  },

  completeVirtualTodo(recurringTodoId: number, instanceDate: string): Promise<Todo> {
    return request('completeVirtualTodo', { recurringTodoId, instanceDate });
  },

  updateVirtualTodoText(
    recurringTodoId: number,
    instanceDate: string,
    text: string
  ): Promise<Todo> {
    return request('updateVirtualTodoText', { recurringTodoId, instanceDate, text });
  },

  updateVirtualTodoPosition(
    recurringTodoId: number,
    instanceDate: string,
    position: number
  ): Promise<Todo> {
    return request('updateVirtualTodoPosition', { recurringTodoId, instanceDate, position });
  },

  updateVirtualTodoAssignedDate(
    recurringTodoId: number,
    instanceDate: string,
    toDate: string
  ): Promise<Todo> {
    return request('updateVirtualTodoAssignedDate', { recurringTodoId, instanceDate, toDate });
  },

  deleteVirtualTodo(
    recurringTodoId: number,
    instanceDate: string,
    deleteAllFuture = false
  ): Promise<{ message: string }> {
    return request('deleteVirtualTodo', { recurringTodoId, instanceDate, deleteAllFuture });
  },
};
