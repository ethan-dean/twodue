import type { Todo } from '../types';
import {
  completionChangedPure,
  insertedUnfinishedPure,
  removedPure,
  reorderedPure,
  sortedPure,
} from './ordering';

export type Todos = Map<string, Todo[]>;

export type Drop =
  | { kind: 'move'; todo: Todo; date: string }
  | { kind: 'reorder'; todo: Todo; index: number };

const DAY_PREFIX = 'day-';
const DATE_LENGTH = 10;

export const todoKeyPure = (todo: Todo): string =>
  todo.id !== null ? `todo-${todo.id}` : `virtual-${todo.recurringTodoId}-${todo.instanceDate}`;

export const dayKeyPure = (area: string, date: string): string => `${DAY_PREFIX}${area}-${date}`;

export const isSameTodoPure = (first: Todo | null, second: Todo | null): boolean => {
  if (!first || !second) return false;
  if (first.id !== null && second.id !== null) return first.id === second.id;
  return (
    first.recurringTodoId === second.recurringTodoId && first.instanceDate === second.instanceDate
  );
};

const signaturePure = (todos: Todo[]): string =>
  JSON.stringify(sortedPure(todos).map(todo => ({ ...todo, completedAt: null })));

export const changedDatePure = (
  todos: Todos,
  date: string,
  change: (list: Todo[]) => Todo[]
): Todos => new Map(todos).set(date, change(todos.get(date) ?? []));

export const fetchedPure = (todos: Todos, dates: string[], fetched: Todo[]): Todos => {
  const next = new Map(todos);
  for (const date of dates) {
    const list = fetched.filter(todo => todo.assignedDate === date);
    const current = todos.get(date);
    if (!current || signaturePure(current) !== signaturePure(list)) next.set(date, list);
  }
  return next;
};

export const addedPure = (todos: Todos, added: Todo): Todos =>
  changedDatePure(todos, added.assignedDate, list => [
    ...list.filter(todo => !isSameTodoPure(todo, added)),
    added,
  ]);

export const replacedPure = (todos: Todos, date: string, replaced: Todo, next: Todo): Todos =>
  changedDatePure(todos, date, list =>
    list.map(todo => (isSameTodoPure(todo, replaced) ? { ...next, position: todo.position } : todo))
  );

export const todoReorderedPure = (todos: Todos, moved: Todo, index: number): Todos =>
  changedDatePure(todos, moved.assignedDate, list =>
    reorderedPure(list, todo => isSameTodoPure(todo, moved), index)
  );

export const todoCompletionPure = (
  todos: Todos,
  changed: Todo,
  completedAt: string | null
): Todos =>
  changedDatePure(todos, changed.assignedDate, list =>
    completionChangedPure(list, todo => isSameTodoPure(todo, changed), completedAt)
  );

export const todoRemovedPure = (todos: Todos, removed: Todo): Todos =>
  changedDatePure(todos, removed.assignedDate, list =>
    removedPure(list, todo => isSameTodoPure(todo, removed))
  );

export const recurrenceEndedPure = (todos: Todos, removed: Todo): Todos => {
  const isRemoved = (todo: Todo): boolean =>
    isSameTodoPure(todo, removed) ||
    (todo.recurringTodoId === removed.recurringTodoId &&
      todo.instanceDate >= removed.instanceDate &&
      !todo.isCompleted);
  return new Map([...todos].map(([date, list]) => [date, removedPure(list, isRemoved)]));
};

export const todoMovedPure = (todos: Todos, moved: Todo, date: string): Todos =>
  changedDatePure(todoRemovedPure(todos, moved), date, list =>
    insertedUnfinishedPure(list, { ...moved, assignedDate: date, isRolledOver: false })
  );

export const findTodoPure = (todos: Todos, key: string | null): Todo | null =>
  [...todos.values()].flat().find(todo => todoKeyPure(todo) === key) ?? null;

export const dropPure = (todos: Todos, activeKey: string, overKey: string): Drop | null => {
  const todo = findTodoPure(todos, activeKey);
  if (!todo || activeKey === overKey) return null;
  const target = findTodoPure(todos, overKey);
  if (!target && !overKey.startsWith(DAY_PREFIX)) return null;
  const date = target ? target.assignedDate : overKey.slice(-DATE_LENGTH);
  if (date !== todo.assignedDate) return { kind: 'move', todo, date };
  if (!target || target.isCompleted !== todo.isCompleted) return null;
  const list = sortedPure(todos.get(date) ?? []);
  const ordered = [
    ...list.filter(entry => !entry.isCompleted),
    ...list.filter(entry => entry.isCompleted),
  ];
  return { kind: 'reorder', todo, index: ordered.findIndex(entry => entry === target) };
};
