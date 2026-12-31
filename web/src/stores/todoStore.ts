import { State } from '../core/state';
import { eventService } from '../services/eventService';
import { todoApi } from '../services/todoApi';
import { EventType, type EventMessage, type Todo, type ViewMode } from '../types';
import { addDaysPure, rangePure, today, viewDaysPure, type Day } from '../utils/days';
import { phrasePure } from '../utils/recurrence';
import { isMobileWidth } from '../utils/width';
import { Keys } from './keys';
import type { Change, Next, Reading } from './ledger';
import { readingPure, Store } from './store';
import {
  addedPure,
  dropPure,
  emptiedPure,
  fetchedPure,
  findTodoPure,
  isSameDayPure,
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
const DAYS_LOADED: ViewMode = 7;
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
  const days = viewDaysPure(selected, DAYS_LOADED);
  return {
    first: addDaysPure(days[0], -mode * steps),
    last: addDaysPure(days[days.length - 1], mode * steps),
  };
};

const send = {
  text: (version: number, todo: Todo, text: string): Promise<Todo> =>
    todo.id !== null
      ? todoApi.updateTodoText(version, todo.id, text)
      : todoApi.updateVirtualTodoText(version, todo.recurringTodoId!, todo.instanceDate, text),

  position: (version: number, todo: Todo, index: number): Promise<Todo> =>
    todo.id !== null
      ? todoApi.updateTodoPosition(version, todo.id, index)
      : todoApi.updateVirtualTodoPosition(version, todo.recurringTodoId!, todo.instanceDate, index),

  day: (version: number, todo: Todo, day: Day): Promise<Todo> =>
    todo.id !== null
      ? todoApi.updateTodoAssignedDate(version, todo.id, day)
      : todoApi.updateVirtualTodoAssignedDate(
          version,
          todo.recurringTodoId!,
          todo.instanceDate,
          day
        ),

  completion: (version: number, todo: Todo): Promise<Todo> =>
    todo.id !== null
      ? todoApi.completeTodo(version, todo.id)
      : todoApi.completeVirtualTodo(version, todo.recurringTodoId!, todo.instanceDate),

  deletion: (version: number, todo: Todo, deleteAllFuture: boolean): Promise<unknown> =>
    todo.id !== null
      ? todoApi.deleteTodo(version, todo.id, deleteAllFuture)
      : todoApi.deleteVirtualTodo(
          version,
          todo.recurringTodoId!,
          todo.instanceDate,
          deleteAllFuture
        ),
};

class TodoStore extends Store<Todos> {
  readonly selectedDay = new State<Day>(today());
  readonly viewMode = new State<ViewMode>(
    viewModePure(localStorage.getItem(VIEW_MODE_KEY), isMobileWidth())
  );
  readonly moving = new State<string | null>(null);
  private readonly keys = new Keys();
  private readonly saved = new Map<string, Todo>();

  constructor() {
    super(() => new Map(), {
      partsPure: todos => [...todos.keys()],
      isSamePure: isSameDayPure,
    });
  }

  start(): void {
    void this.readView();
  }

  listen(): void {
    const types = [EventType.TODOS_CHANGED, EventType.RECURRING_CHANGED];
    eventService.subscribe(types, message => this.receive(message));
    eventService.onResume(() => this.ledger.readAgain());
  }

  override clear(): void {
    super.clear();
    this.keys.clear();
    this.saved.clear();
    this.moving.write(null);
    this.selectedDay.write(today());
  }

  visibleDays(): Day[] {
    return viewDaysPure(this.selectedDay.read(), this.viewMode.read());
  }

  todosOn(day: Day): ShownTodo[] {
    return this.shown.read().get(day) ?? NONE;
  }

  find(key: string): ShownTodo | null {
    return findTodoPure(this.shown.read(), key);
  }

  isLoaded(day: Day): boolean {
    return this.shown.read().has(day);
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
    void this.preloadNearby();
  }

  create(text: string, day: Day): Promise<void> {
    const { key, number } = this.keys.next();
    const added = { ...newTodoPure(text, day, today(), number), key };
    return this.request({
      parts: phrasePure(text).isRecurring ? null : [day],
      apply: todos => addedPure(todos, added),
      send: (_, version) => todoApi.createTodo(version, text, day).then(this.confirm(key)),
    });
  }

  updateText(key: string, text: string): void {
    const { number } = this.keys.next();
    this.edit(
      key,
      phrasePure(text).isRecurring ? null : this.dayOf(key),
      todos => textChangedPure(todos, key, text, number),
      (todo, version) => send.text(version, todo, text)
    );
  }

  updatePosition(key: string, index: number): void {
    const day = today();
    this.edit(
      key,
      this.dayOf(key),
      todos => todoReorderedPure(todos, key, index, day),
      (todo, version) => send.position(version, todo, index)
    );
  }

  setCompleted(key: string, isCompleted: boolean): void {
    const completedAt = isCompleted ? new Date().toISOString() : null;
    this.edit(
      key,
      this.dayOf(key),
      todos => todoCompletionPure(todos, key, completedAt),
      (todo, version) =>
        isCompleted ? send.completion(version, todo) : todoApi.uncompleteTodo(version, todo.id!)
    );
  }

  move(key: string, day: Day): void {
    if (this.find(key)?.assignedDate === day) return;
    this.edit(
      key,
      [...this.dayOf(key), day],
      todos => todoMovedPure(todos, key, day),
      (todo, version) => send.day(version, todo, day)
    );
  }

  drop(activeKey: string, overKey: string): void {
    const drop = dropPure(this.shown.read(), activeKey, overKey);
    if (drop?.kind === 'move') this.move(drop.key, drop.day);
    if (drop?.kind === 'reorder') this.updatePosition(drop.key, drop.index);
  }

  delete(key: string, deleteAllFuture: boolean): void {
    const removed = deleteAllFuture ? recurrenceEndedPure : todoRemovedPure;
    const shown = this.find(key);
    this.change({
      parts: deleteAllFuture ? null : this.dayOf(key),
      apply: todos => removed(todos, key),
      send: (settled, version) => {
        const todo = this.latest(settled, key, shown);
        return todo && send.deletion(version, todo, deleteAllFuture).then(() => todos => todos);
      },
    });
  }

  protected base(): string[] {
    const { first, last } = this.around(STEPS_PRELOADED);
    return rangePure(first, last);
  }

  protected readings(days: string[]): Reading<Todos>[] {
    const ordered = [...days].sort();
    return [this.reading('days', ordered[0], ordered[ordered.length - 1])];
  }

  protected override request(change: Change<Todos>): Promise<void> {
    if (this.ledger.isSaved()) this.saved.clear();
    return super.request(change);
  }

  private dayOf(key: string): Day[] {
    const todo = this.find(key);
    return todo ? [todo.assignedDate] : [];
  }

  private edit(
    key: string,
    parts: Day[] | null,
    apply: Next<Todos>,
    request: (todo: Todo, version: number) => Promise<Todo>
  ): void {
    const shown = this.find(key);
    const send: Change<Todos>['send'] = (settled, version) => {
      const todo = this.latest(settled, key, shown);
      return todo && request(todo, version).then(this.confirm(key));
    };
    this.change({ parts, apply, send });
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

  private reading(key: string, first: Day, last: Day): Reading<Todos> {
    const days = rangePure(first, last);
    return readingPure(
      key,
      days,
      () => todoApi.getTodosForDateRange(first, last),
      (todos, fetched) =>
        this.keep(fetchedPure(todos, days, this.keys.keyed(fetched, serverKeyPure)))
    );
  }

  private keep(todos: Todos): Todos {
    const { first, last } = this.around(STEPS_KEPT);
    return keptPure(todos, first, last);
  }

  private async readView(): Promise<void> {
    const days = viewDaysPure(this.selectedDay.read(), DAYS_LOADED);
    const reading = this.reading('view', days[0], days[days.length - 1]);
    await this.load(() => this.read(reading, todos => emptiedPure(todos, days)));
    await this.preloadNearby();
  }

  private async preloadNearby(): Promise<void> {
    const { first, last } = this.around(STEPS_PRELOADED);
    const todos = this.shown.read();
    if (rangePure(first, last).every(day => todos.has(day))) return;
    await this.preload(this.reading('nearby', first, last));
  }

  private receive({ type, version, data }: EventMessage): void {
    const isNamed = (day: Day): boolean =>
      type === EventType.RECURRING_CHANGED || (data.dates ?? []).includes(day);
    this.ledger.hear({ version, isNamed });
  }
}

export const todoStore = new TodoStore();
