import { request } from './api';
import type { Versioned, Todo } from '../types';

export const todoApi = {
  getTodosForDateRange(startDate: string, endDate: string): Promise<Versioned<Todo[]>> {
    return request('todos', { startDate, endDate });
  },

  createTodo(version: number, text: string, assignedDate: string): Promise<Todo> {
    return request('createTodo', { version, text, assignedDate });
  },

  updateTodoText(version: number, id: number, text: string): Promise<Todo> {
    return request('updateTodoText', { version, id, text });
  },

  updateTodoPosition(version: number, id: number, position: number): Promise<Todo> {
    return request('updateTodoPosition', { version, id, position });
  },

  updateTodoAssignedDate(version: number, id: number, toDate: string): Promise<Todo> {
    return request('updateTodoAssignedDate', { version, id, toDate });
  },

  completeTodo(version: number, id: number): Promise<Todo> {
    return request('completeTodo', { version, id });
  },

  uncompleteTodo(version: number, id: number): Promise<Todo> {
    return request('uncompleteTodo', { version, id });
  },

  deleteTodo(version: number, id: number, deleteAllFuture = false): Promise<{ message: string }> {
    return request('deleteTodo', { version, id, deleteAllFuture });
  },

  completeVirtualTodo(
    version: number,
    recurringTodoId: number,
    instanceDate: string
  ): Promise<Todo> {
    return request('completeVirtualTodo', { version, recurringTodoId, instanceDate });
  },

  updateVirtualTodoText(
    version: number,
    recurringTodoId: number,
    instanceDate: string,
    text: string
  ): Promise<Todo> {
    return request('updateVirtualTodoText', { version, recurringTodoId, instanceDate, text });
  },

  updateVirtualTodoPosition(
    version: number,
    recurringTodoId: number,
    instanceDate: string,
    position: number
  ): Promise<Todo> {
    return request('updateVirtualTodoPosition', {
      version,
      recurringTodoId,
      instanceDate,
      position,
    });
  },

  updateVirtualTodoAssignedDate(
    version: number,
    recurringTodoId: number,
    instanceDate: string,
    toDate: string
  ): Promise<Todo> {
    return request('updateVirtualTodoAssignedDate', {
      version,
      recurringTodoId,
      instanceDate,
      toDate,
    });
  },

  deleteVirtualTodo(
    version: number,
    recurringTodoId: number,
    instanceDate: string,
    deleteAllFuture = false
  ): Promise<{ message: string }> {
    return request('deleteVirtualTodo', {
      version,
      recurringTodoId,
      instanceDate,
      deleteAllFuture,
    });
  },
};
