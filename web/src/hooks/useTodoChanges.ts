import { todoApi } from '../services/todoApi';
import type { Todo } from '../types';
import { formatDateForApiPure } from '../utils/dateUtils';
import {
  addedPure,
  recurrenceEndedPure,
  replacedPure,
  todoCompletionPure,
  todoMovedPure,
  todoRemovedPure,
  todoReorderedPure,
} from '../utils/todoState';
import type { TodoData } from './useTodoData';

const sendText = (todo: Todo, text: string): Promise<Todo> =>
  todo.id !== null
    ? todoApi.updateTodoText(todo.id, text)
    : todoApi.updateVirtualTodoText(todo.recurringTodoId!, todo.instanceDate, text);

const sendPosition = (todo: Todo, index: number): Promise<Todo> =>
  todo.id !== null
    ? todoApi.updateTodoPosition(todo.id, index)
    : todoApi.updateVirtualTodoPosition(todo.recurringTodoId!, todo.instanceDate, index);

const sendDate = (todo: Todo, date: string): Promise<Todo> =>
  todo.id !== null
    ? todoApi.updateTodoAssignedDate(todo.id, date)
    : todoApi.updateVirtualTodoAssignedDate(todo.recurringTodoId!, todo.instanceDate, date);

const sendCompletion = (todo: Todo): Promise<Todo> =>
  todo.id !== null
    ? todoApi.completeTodo(todo.id)
    : todoApi.completeVirtualTodo(todo.recurringTodoId!, todo.instanceDate);

const sendDeletion = (todo: Todo, deleteAllFuture: boolean): Promise<unknown> =>
  todo.id !== null
    ? todoApi.deleteTodo(todo.id, deleteAllFuture)
    : todoApi.deleteVirtualTodo(todo.recurringTodoId!, todo.instanceDate, deleteAllFuture);

export const useTodoChanges = ({ setTodos, mutateTodos }: TodoData) => ({
  createTodo: (text: string, date: Date): Promise<void> =>
    mutateTodos(async () => {
      const created = await todoApi.createTodo(text, formatDateForApiPure(date));
      setTodos(todos => addedPure(todos, created));
    }),

  updateTodoText: (todo: Todo, text: string): Promise<void> =>
    mutateTodos(async () => {
      setTodos(todos => replacedPure(todos, todo.assignedDate, todo, { ...todo, text }));
      const updated = await sendText(todo, text);
      setTodos(todos => replacedPure(todos, todo.assignedDate, todo, updated));
    }),

  updateTodoPosition: (todo: Todo, index: number): Promise<void> =>
    mutateTodos(async () => {
      setTodos(todos => todoReorderedPure(todos, todo, index));
      const updated = await sendPosition(todo, index);
      setTodos(todos => replacedPure(todos, todo.assignedDate, todo, updated));
    }),

  completeTodo: (todo: Todo): Promise<void> =>
    mutateTodos(async () => {
      const completedAt = new Date().toISOString();
      setTodos(todos => todoCompletionPure(todos, todo, completedAt));
      const updated = await sendCompletion(todo);
      setTodos(todos => replacedPure(todos, todo.assignedDate, todo, updated));
    }),

  uncompleteTodo: (todo: Todo): Promise<void> =>
    mutateTodos(async () => {
      setTodos(todos => todoCompletionPure(todos, todo, null));
      const updated = await todoApi.uncompleteTodo(todo.id!);
      setTodos(todos => replacedPure(todos, todo.assignedDate, todo, updated));
    }),

  deleteTodo: (todo: Todo, deleteAllFuture: boolean): Promise<void> =>
    mutateTodos(async () => {
      const removed = deleteAllFuture ? recurrenceEndedPure : todoRemovedPure;
      setTodos(todos => removed(todos, todo));
      await sendDeletion(todo, deleteAllFuture);
    }),

  moveTodo: async (todo: Todo, toDate: Date): Promise<void> => {
    const date = formatDateForApiPure(toDate);
    if (date === todo.assignedDate) return;
    await mutateTodos(async () => {
      setTodos(todos => todoMovedPure(todos, todo, date));
      const updated = await sendDate(todo, date);
      setTodos(todos => replacedPure(todos, date, todo, updated));
    });
  },
});
