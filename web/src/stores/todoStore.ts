import { State } from '../core/state';
import { eventService } from '../services/eventService';
import { todoApi } from '../services/todoApi';
import { EventType, type EventMessage, type Todo, type ViewMode } from '../types';
import { addDaysPure, rangePure, today, viewDaysPure, type Day } from '../utils/days';
import { isMobileWidth } from '../utils/width';
import { Keys } from './keys';
import type { Change, Next } from './ledger';
import { Store } from './store';
import {
  addedPure,
  dropPure,
  emptiedPure,
  fetchedPure,
  findTodoPure,
  keptPure,
  newTodoPure,
  recurrenceEndedPure,
  savedPure,
  serverKeyPure,
  textChangedPure,
  todoCompletionPure,
  todoMovedPure,
  todoRemovedPure,
  todoReorderedPure,
  type ShownTodo,
  type Todos,
} from './todoState';

export const VIEW_MODES: readonly ViewMode[] = [1, 3, 5, 7];

const VIEW_MODE_KEY = 'todue_view_mode';
const STEPS_PRELOADED = 1;
const STEPS_KEPT = 2;
const NONE: ShownTodo[] = [];

interface Range {
  first: Day;
  last: Day;
}

const viewModePure = (saved: string | null, isMobile: boolean): ViewMode =>
  VIEW_MODES.find(mode => String(mode) === saved) ?? (isMobile ? 1 : 3);

const aroundPure = (selected: Day, mode: ViewMode, steps: number): Range => {
  const days = viewDaysPure(selected, mode);
  return {
    first: addDaysPure(days[0], -mode * steps),
    last: addDaysPure(days[days.length - 1], mode * steps),
  };
};

const send = {
  text: (todo: Todo, text: string): Promise<Todo> =>
    todo.id !== null
      ? todoApi.updateTodoText(todo.id, text)
      : todoApi.updateVirtualTodoText(todo.recurringTodoId!, todo.instanceDate, text),

  position: (todo: Todo, index: number): Promise<Todo> =>
    todo.id !== null
      ? todoApi.updateTodoPosition(todo.id, index)
      : todoApi.updateVirtualTodoPosition(todo.recurringTodoId!, todo.instanceDate, index),

  day: (todo: Todo, day: Day): Promise<Todo> =>
    todo.id !== null
      ? todoApi.updateTodoAssignedDate(todo.id, day)
      : todoApi.updateVirtualTodoAssignedDate(todo.recurringTodoId!, todo.instanceDate, day),

  completion: (todo: Todo): Promise<Todo> =>
    todo.id !== null
      ? todoApi.completeTodo(todo.id)
      : todoApi.completeVirtualTodo(todo.recurringTodoId!, todo.instanceDate),

  deletion: (todo: Todo, deleteAllFuture: boolean): Promise<unknown> =>
    todo.id !== null
      ? todoApi.deleteTodo(todo.id, deleteAllFuture)
      : todoApi.deleteVirtualTodo(todo.recurringTodoId!, todo.instanceDate, deleteAllFuture),
};

class TodoStore extends Store<Todos> {
  readonly selectedDay = new State<Day>(today());
  readonly viewMode = new State<ViewMode>(
    viewModePure(localStorage.getItem(VIEW_MODE_KEY), isMobileWidth())
  );
  readonly moving = new State<string | null>(null);
  private readonly keys = new Keys();
  private readonly saved = new Map<string, Todo>();
  private readonly readAt = new Map<Day, number>();
  private readsStarted = 0;

  constructor() {
    super(() => new Map());
  }

  start(): void {
    void this.readView();
  }

  listen(): void {
    const types = [EventType.TODOS_CHANGED, EventType.RECURRING_CHANGED];
    eventService.subscribe(types, message => this.receive(message));
    eventService.onResume(() => void this.readAll());
  }

  override clear(): void {
    super.clear();
    this.keys.clear();
    this.saved.clear();
    this.readAt.clear();
    this.moving.write(null);
    this.selectedDay.write(today());
  }

  visibleDays(): Day[] {
    return viewDaysPure(this.selectedDay.read(), this.viewMode.read());
  }

  todosOn(day: Day): ShownTodo[] {
    return this.ledger.shown.read().get(day) ?? NONE;
  }

  find(key: string): ShownTodo | null {
    return findTodoPure(this.ledger.shown.read(), key);
  }

  isWaiting(): boolean {
    const todos = this.ledger.shown.read();
    return this.visibleDays().some(day => !todos.has(day));
  }

  select(day: Day): void {
    if (day === this.selectedDay.read()) return;
    this.selectedDay.write(day);
    void this.readView();
  }

  setViewMode(mode: ViewMode): void {
    if (mode === this.viewMode.read()) return;
    this.viewMode.write(mode);
    localStorage.setItem(VIEW_MODE_KEY, String(mode));
    void this.readView();
  }

  create(text: string, day: Day): Promise<void> {
    const { key, number } = this.keys.next();
    const added = { ...newTodoPure(text, day, today(), number), key };
    return this.request({
      apply: todos => addedPure(todos, added),
      send: () => todoApi.createTodo(text, day).then(this.confirm(key)),
    });
  }

  updateText(key: string, text: string): void {
    const { number } = this.keys.next();
    this.edit(
      key,
      todos => textChangedPure(todos, key, text, number),
      todo => send.text(todo, text)
    );
  }

  updatePosition(key: string, index: number): void {
    const day = today();
    this.edit(
      key,
      todos => todoReorderedPure(todos, key, index, day),
      todo => send.position(todo, index)
    );
  }

  setCompleted(key: string, isCompleted: boolean): void {
    const completedAt = isCompleted ? new Date().toISOString() : null;
    this.edit(
      key,
      todos => todoCompletionPure(todos, key, completedAt),
      todo => (isCompleted ? send.completion(todo) : todoApi.uncompleteTodo(todo.id!))
    );
  }

  move(key: string, day: Day): void {
    if (this.find(key)?.assignedDate === day) return;
    this.edit(
      key,
      todos => todoMovedPure(todos, key, day),
      todo => send.day(todo, day)
    );
  }

  drop(activeKey: string, overKey: string): void {
    const drop = dropPure(this.ledger.shown.read(), activeKey, overKey);
    if (drop?.kind === 'move') this.move(drop.key, drop.day);
    if (drop?.kind === 'reorder') this.updatePosition(drop.key, drop.index);
  }

  delete(key: string, deleteAllFuture: boolean): void {
    const removed = deleteAllFuture ? recurrenceEndedPure : todoRemovedPure;
    const shown = this.find(key);
    this.change({
      apply: todos => removed(todos, key),
      send: settled => {
        const todo = this.latest(settled, key, shown);
        return todo && send.deletion(todo, deleteAllFuture).then(() => todos => todos);
      },
    });
  }

  protected async readAll(): Promise<void> {
    const { first, last } = this.around(STEPS_PRELOADED);
    await this.read(this.reading('view', first, last));
  }

  protected override request(change: Change<Todos>): Promise<void> {
    if (this.ledger.isSaved()) this.saved.clear();
    return super.request(change);
  }

  private edit(key: string, apply: Next<Todos>, request: (todo: Todo) => Promise<Todo>): void {
    const shown = this.find(key);
    const send: Change<Todos>['send'] = settled => {
      const todo = this.latest(settled, key, shown);
      return todo && request(todo).then(this.confirm(key));
    };
    this.change({ apply, send });
  }

  private latest(settled: Todos, key: string, shown: Todo | null): Todo | null {
    const todo = findTodoPure(settled, key) ?? this.saved.get(key) ?? shown;
    const isKnown = todo !== null && (todo.id !== null || (todo.recurringTodoId ?? 0) > 0);
    return isKnown ? todo : null;
  }

  private confirm(key: string): (saved: Todo) => Next<Todos> {
    return saved => {
      this.keys.link(serverKeyPure(saved), key);
      this.saved.set(key, saved);
      return todos => savedPure(todos, key, saved);
    };
  }

  private around(steps: number): Range {
    return aroundPure(this.selectedDay.read(), this.viewMode.read(), steps);
  }

  private reading(key: string, first: Day, last: Day) {
    let order = 0;
    return {
      key,
      fetch: () => {
        this.readsStarted += 1;
        order = this.readsStarted;
        return todoApi.getTodosForDateRange(first, last);
      },
      apply: (todos: Todos, fetched: Todo[]): Todos => {
        const days = rangePure(first, last).filter(day => (this.readAt.get(day) ?? 0) < order);
        for (const day of days) this.readAt.set(day, order);
        const keyed = this.keys.keyed(fetched, serverKeyPure);
        return this.keep(fetchedPure(todos, days, keyed));
      },
    };
  }

  private keep(todos: Todos): Todos {
    const { first, last } = this.around(STEPS_KEPT);
    for (const day of this.readAt.keys()) if (day < first || day > last) this.readAt.delete(day);
    return keptPure(todos, first, last);
  }

  private async readView(): Promise<void> {
    const days = this.visibleDays();
    const reading = this.reading('view', days[0], days[days.length - 1]);
    await this.load(() => this.read(reading, todos => emptiedPure(todos, days)));
    const { first, last } = this.around(STEPS_PRELOADED);
    const todos = this.ledger.shown.read();
    if (rangePure(first, last).every(day => todos.has(day))) return;
    await this.preload(this.reading('nearby', first, last));
  }

  private receive({ type, data }: EventMessage): void {
    if (type === EventType.RECURRING_CHANGED) void this.readAll();
    else if (data.date && this.ledger.shown.read().has(data.date)) {
      void this.read(this.reading(data.date, data.date, data.date));
    }
  }
}

export const todoStore = new TodoStore();
