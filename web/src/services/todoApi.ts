import { request } from './api';
import type { Todo } from '../types';

const TODO_FIELDS = `
  id text assignedDate instanceDate position recurringTodoId isCompleted completedAt
  isRolledOver isVirtual
`;

export const todoApi = {
  getTodosForDate(date: string): Promise<Todo[]> {
    return request(
      'todos',
      `
      query ($date: Date) {
        todos(date: $date) {
          ${TODO_FIELDS}
        }
      }
    `,
      {
        date,
      }
    );
  },

  getTodosForDateRange(startDate: string, endDate: string): Promise<Todo[]> {
    return request(
      'todos',
      `
      query ($startDate: Date, $endDate: Date) {
        todos(startDate: $startDate, endDate: $endDate) {
          ${TODO_FIELDS}
        }
      }
    `,
      { startDate, endDate }
    );
  },

  createTodo(text: string, assignedDate: string): Promise<Todo> {
    return request(
      'createTodo',
      `
      mutation ($text: String!, $assignedDate: Date!) {
        createTodo(text: $text, assignedDate: $assignedDate) {
          ${TODO_FIELDS}
        }
      }
    `,
      { text, assignedDate }
    );
  },

  updateTodoText(id: number, text: string): Promise<Todo> {
    return request(
      'updateTodoText',
      `
      mutation ($id: Int!, $text: String!) {
        updateTodoText(id: $id, text: $text) {
          ${TODO_FIELDS}
        }
      }
    `,
      { id, text }
    );
  },

  updateTodoPosition(id: number, position: number): Promise<Todo> {
    return request(
      'updateTodoPosition',
      `
      mutation ($id: Int!, $position: Int!) {
        updateTodoPosition(id: $id, position: $position) {
          ${TODO_FIELDS}
        }
      }
    `,
      { id, position }
    );
  },

  updateTodoAssignedDate(id: number, toDate: string): Promise<Todo> {
    return request(
      'updateTodoAssignedDate',
      `
      mutation ($id: Int!, $toDate: Date!) {
        updateTodoAssignedDate(id: $id, toDate: $toDate) {
          ${TODO_FIELDS}
        }
      }
    `,
      { id, toDate }
    );
  },

  completeTodo(id: number): Promise<Todo> {
    return request(
      'completeTodo',
      `
      mutation ($id: Int!) {
        completeTodo(id: $id) {
          ${TODO_FIELDS}
        }
      }
    `,
      { id }
    );
  },

  uncompleteTodo(id: number): Promise<Todo> {
    return request(
      'uncompleteTodo',
      `
      mutation ($id: Int!) {
        uncompleteTodo(id: $id) {
          ${TODO_FIELDS}
        }
      }
    `,
      { id }
    );
  },

  deleteTodo(id: number, deleteAllFuture = false): Promise<{ message: string }> {
    return request(
      'deleteTodo',
      `
      mutation ($id: Int!, $deleteAllFuture: Boolean) {
        deleteTodo(id: $id, deleteAllFuture: $deleteAllFuture) {
          message
        }
      }
    `,
      { id, deleteAllFuture }
    );
  },

  completeVirtualTodo(recurringTodoId: number, instanceDate: string): Promise<Todo> {
    return request(
      'completeVirtualTodo',
      `
      mutation ($recurringTodoId: Int!, $instanceDate: Date!) {
        completeVirtualTodo(recurringTodoId: $recurringTodoId, instanceDate: $instanceDate) {
          ${TODO_FIELDS}
        }
      }
    `,
      { recurringTodoId, instanceDate }
    );
  },

  updateVirtualTodoText(
    recurringTodoId: number,
    instanceDate: string,
    text: string
  ): Promise<Todo> {
    return request(
      'updateVirtualTodoText',
      `
      mutation ($recurringTodoId: Int!, $instanceDate: Date!, $text: String!) {
        updateVirtualTodoText(
          recurringTodoId: $recurringTodoId
          instanceDate: $instanceDate
          text: $text
        ) {
          ${TODO_FIELDS}
        }
      }
    `,
      { recurringTodoId, instanceDate, text }
    );
  },

  updateVirtualTodoPosition(
    recurringTodoId: number,
    instanceDate: string,
    position: number
  ): Promise<Todo> {
    return request(
      'updateVirtualTodoPosition',
      `
      mutation ($recurringTodoId: Int!, $instanceDate: Date!, $position: Int!) {
        updateVirtualTodoPosition(
          recurringTodoId: $recurringTodoId
          instanceDate: $instanceDate
          position: $position
        ) {
          ${TODO_FIELDS}
        }
      }
    `,
      { recurringTodoId, instanceDate, position }
    );
  },

  updateVirtualTodoAssignedDate(
    recurringTodoId: number,
    instanceDate: string,
    toDate: string
  ): Promise<Todo> {
    return request(
      'updateVirtualTodoAssignedDate',
      `
      mutation ($recurringTodoId: Int!, $instanceDate: Date!, $toDate: Date!) {
        updateVirtualTodoAssignedDate(
          recurringTodoId: $recurringTodoId
          instanceDate: $instanceDate
          toDate: $toDate
        ) {
          ${TODO_FIELDS}
        }
      }
    `,
      { recurringTodoId, instanceDate, toDate }
    );
  },

  deleteVirtualTodo(
    recurringTodoId: number,
    instanceDate: string,
    deleteAllFuture = false
  ): Promise<{ message: string }> {
    return request(
      'deleteVirtualTodo',
      `
      mutation ($recurringTodoId: Int!, $instanceDate: Date!, $deleteAllFuture: Boolean) {
        deleteVirtualTodo(
          recurringTodoId: $recurringTodoId
          instanceDate: $instanceDate
          deleteAllFuture: $deleteAllFuture
        ) {
          message
        }
      }
    `,
      { recurringTodoId, instanceDate, deleteAllFuture }
    );
  },
};
