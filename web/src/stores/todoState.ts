import type { Keyed, Todo } from '../types';
import type { Day } from '../utils/days';
import {
  completionChangedPure,
  insertedUnfinishedPure,
  removedPure,
  reorderedPure,
  sortedPure,
} from '../utils/ordering';
import { phrasePure } from '../utils/recurrence';

export type ShownTodo = Todo & Keyed;
export type Todos = ReadonlyMap<Day, ShownTodo[]>;

export type Drop =
  | { kind: 'move'; key: string; day: Day }
  | { kind: 'reorder'; key: string; index: number };

const DAY_PREFIX = 'day-';
const DAY_LENGTH = 10;

export const serverKeyPure = (todo: Todo): string =>
  todo.recurringTodoId !== null
    ? `instance-${todo.recurringTodoId}-${todo.instanceDate}`
    : `todo-${todo.id}`;

export const dayKeyPure = (area: string, day: Day): string => `${DAY_PREFIX}${area}-${day}`;

export const displayedPure = (list: ShownTodo[]): ShownTodo[] => {
  const sorted = sortedPure(list);
  return [...sorted.filter(todo => !todo.isCompleted), ...sorted.filter(todo => todo.isCompleted)];
};

export const findTodoPure = (todos: Todos, key: string): ShownTodo | null => {
  for (const list of todos.values()) {
    const found = list.find(todo => todo.key === key);
    if (found) return found;
  }
  return null;
};

const changedPure = (todos: Todos, day: Day, change: (list: ShownTodo[]) => ShownTodo[]): Todos => {
  const list = todos.get(day);
  return list ? new Map(todos).set(day, change(list)) : todos;
};

const changedAroundPure = (
  todos: Todos,
  key: string,
  change: (list: ShownTodo[], todo: ShownTodo) => ShownTodo[]
): Todos => {
  const todo = findTodoPure(todos, key);
  return todo ? changedPure(todos, todo.assignedDate, list => change(list, todo)) : todos;
};

const contentPure = (todo: ShownTodo): unknown[] => [
  todo.key,
  todo.text,
  todo.instanceDate,
  todo.recurringTodoId,
  todo.isCompleted,
  todo.isRolledOver,
];

const signaturePure = (list: ShownTodo[]): string =>
  JSON.stringify(sortedPure(list).map(todo => ({ ...todo, completedAt: null })));

const virtualKeysPure = (list: ShownTodo[]): string[] =>
  list.filter(todo => todo.isVirtual).map(todo => todo.key);

export const isSameDayPure = (before: Todos, after: Todos, day: Day): boolean => {
  const lists = [before.get(day) ?? [], after.get(day) ?? []];
  const virtual = new Set(lists.flatMap(virtualKeysPure));
  const [first, second] = lists.map(list => {
    const stored = displayedPure(list).filter(todo => !virtual.has(todo.key));
    return JSON.stringify(stored.map(contentPure));
  });
  return first === second;
};

export const fetchedPure = (todos: Todos, days: Day[], fetched: ShownTodo[]): Todos => {
  const next = new Map(todos);
  for (const day of days) {
    const list = fetched.filter(todo => todo.assignedDate === day);
    const current = todos.get(day);
    if (!current || signaturePure(current) !== signaturePure(list)) next.set(day, list);
  }
  return next;
};

export const emptiedPure = (todos: Todos, days: Day[]): Todos =>
  new Map([...days.map((day): [Day, ShownTodo[]] => [day, []]), ...todos]);

export const keptPure = (todos: Todos, first: Day, last: Day): Todos => {
  const isKept = (day: Day): boolean => day >= first && day <= last;
  if ([...todos.keys()].every(isKept)) return todos;
  return new Map([...todos].filter(([day]) => isKept(day)));
};

export const newTodoPure = (text: string, day: Day, today: Day, number: number): Todo => {
  const phrase = phrasePure(text);
  return {
    id: null,
    text: phrase.text,
    assignedDate: day,
    instanceDate: day,
    position: 0,
    recurringTodoId: phrase.isRecurring ? -number : null,
    isCompleted: false,
    completedAt: null,
    isRolledOver: false,
    isVirtual: phrase.isRecurring && day > today,
  };
};

export const addedPure = (todos: Todos, added: ShownTodo): Todos =>
  changedPure(todos, added.assignedDate, list =>
    added.isVirtual ? [...list, added] : insertedUnfinishedPure(list, added)
  );

const storedPure = (list: ShownTodo[], isStored: (todo: ShownTodo) => boolean): ShownTodo[] =>
  list.map(todo => (todo.isVirtual && isStored(todo) ? { ...todo, isVirtual: false } : todo));

export const savedPure = (todos: Todos, key: string, saved: Todo): Todos =>
  changedAroundPure(todos, key, list =>
    list.map(todo => (todo.key === key ? { ...saved, key, position: todo.position } : todo))
  );

export const textChangedPure = (todos: Todos, key: string, text: string, number: number): Todos =>
  changedAroundPure(todos, key, (list, { isVirtual }) => {
    const phrase = isVirtual ? { text, isRecurring: false } : phrasePure(text);
    const recurringTodoId = phrase.isRecurring ? -number : null;
    const changed = list.map(todo =>
      todo.key === key ? { ...todo, text: phrase.text, recurringTodoId } : todo
    );
    return isVirtual ? storedPure(changed, () => true) : changed;
  });

const storesAllPure = (list: ShownTodo[], moved: ShownTodo, index: number, today: Day): boolean => {
  const virtual = list.filter(todo => todo.isVirtual && todo.key !== moved.key).length;
  if (index < virtual) return true;
  const plain = list.filter(todo => todo.recurringTodoId === null).length;
  return moved.isVirtual && moved.assignedDate > today && index <= plain;
};

export const todoReorderedPure = (todos: Todos, key: string, index: number, today: Day): Todos =>
  changedAroundPure(todos, key, (list, moved) => {
    const isAll = storesAllPure(list, moved, index, today);
    const stored = storedPure(list, todo => isAll || todo.key === key);
    return reorderedPure(stored, todo => todo.key === key, index);
  });

export const todoCompletionPure = (todos: Todos, key: string, completedAt: string | null): Todos =>
  changedAroundPure(todos, key, list =>
    completionChangedPure(
      storedPure(list, todo => todo.key === key),
      todo => todo.key === key,
      completedAt
    )
  );

export const todoRemovedPure = (todos: Todos, key: string): Todos =>
  changedAroundPure(todos, key, list => removedPure(list, todo => todo.key === key));

export const recurrenceEndedPure = (todos: Todos, key: string): Todos => {
  const removed = findTodoPure(todos, key);
  if (!removed) return todos;
  const isRemoved = (todo: ShownTodo): boolean =>
    todo.key === key ||
    (todo.recurringTodoId === removed.recurringTodoId &&
      todo.instanceDate >= removed.instanceDate &&
      !todo.isCompleted);
  return new Map([...todos].map(([day, list]) => [day, removedPure(list, isRemoved)]));
};

export const todoMovedPure = (todos: Todos, key: string, day: Day): Todos => {
  const moved = findTodoPure(todos, key);
  if (!moved || moved.assignedDate === day) return todos;
  return changedPure(todoRemovedPure(todos, key), day, list =>
    insertedUnfinishedPure(list, {
      ...moved,
      assignedDate: day,
      isRolledOver: false,
      recurringTodoId: null,
      isVirtual: false,
    })
  );
};

export const dropPure = (todos: Todos, activeKey: string, overKey: string): Drop | null => {
  const todo = findTodoPure(todos, activeKey);
  if (!todo || activeKey === overKey) return null;
  const target = findTodoPure(todos, overKey);
  if (!target && !overKey.startsWith(DAY_PREFIX)) return null;
  const day = target ? target.assignedDate : overKey.slice(-DAY_LENGTH);
  if (day !== todo.assignedDate) return { kind: 'move', key: activeKey, day };
  if (!target || target.isCompleted !== todo.isCompleted) return null;
  const index = displayedPure(todos.get(day) ?? []).findIndex(entry => entry.key === overKey);
  return { kind: 'reorder', key: activeKey, index };
};
