import { assert } from './assert';

type Work = () => void;

const FLUSH_ROUNDS_MAX = 100;
const WATCHERS_RUN_MAX = 1_000_000;

let watching: Watcher | null = null;
let currentScope: Scope | null = null;
let watchersCreated = 0;
let pending = new Set<Watcher>();
let shown: Work[] = [];
let frame = 0;
let isFlushing = false;

const within = <T>(scope: Scope | null, watcher: Watcher | null, work: () => T): T => {
  const previousScope = currentScope;
  const previousWatcher = watching;
  currentScope = scope;
  watching = watcher;
  try {
    return work();
  } finally {
    currentScope = previousScope;
    watching = previousWatcher;
  }
};

export class Scope {
  private cleanups: Work[] = [];

  add(cleanup: Work): void {
    this.cleanups.push(cleanup);
  }

  run<T>(work: () => T): T {
    return within(this, null, work);
  }

  end(): void {
    const cleanups = this.cleanups;
    this.cleanups = [];
    for (const cleanup of cleanups) cleanup();
  }
}

export const onLeave = (cleanup: Work): void => {
  assert(currentScope !== null, 'cleanup needs a scope');
  currentScope.add(cleanup);
};

export class State<T> {
  private value: T;
  private watchers = new Set<Watcher>();

  constructor(value: T) {
    this.value = value;
  }

  read(): T {
    if (watching) {
      this.watchers.add(watching);
      watching.sources.add(this as State<unknown>);
    }
    return this.value;
  }

  write(value: T): void {
    if (Object.is(this.value, value)) return;
    this.value = value;
    for (const watcher of this.watchers) pending.add(watcher);
    if (pending.size > 0) requestFlush();
  }

  change(next: (value: T) => T): void {
    this.write(next(this.value));
  }

  forget(watcher: Watcher): void {
    this.watchers.delete(watcher);
  }
}

class Watcher {
  readonly sources = new Set<State<unknown>>();
  readonly order: number;
  isOver = false;
  private readonly work: (watcher: Watcher) => void;

  constructor(work: (watcher: Watcher) => void) {
    watchersCreated += 1;
    this.order = watchersCreated;
    this.work = work;
  }

  run(): void {
    if (!this.isOver) this.work(this);
  }

  track<T>(read: () => T): T {
    this.release();
    return within(currentScope, this, read);
  }

  release(): void {
    for (const source of this.sources) source.forget(this);
    this.sources.clear();
  }
}

export const watch = <T>(read: () => T, apply: (value: T) => void): void => {
  const scope = new Scope();
  let latest: { value: T } | null = null;
  const watcher = new Watcher(self => {
    const value = self.track(read);
    if (latest && Object.is(latest.value, value)) return;
    latest = { value };
    scope.end();
    scope.run(() => apply(value));
  });
  onLeave(() => {
    watcher.isOver = true;
    watcher.release();
    pending.delete(watcher);
    scope.end();
  });
  watcher.run();
};

export const derived = <T>(read: () => T): (() => T) => {
  let state: State<T> | null = null;
  watch(read, value => {
    if (state) state.write(value);
    else state = new State(value);
  });
  return () => state!.read();
};

export const whenShown = (work: Work): void => {
  shown.push(work);
  requestFlush();
};

const requestFlush = (): void => {
  if (frame === 0 && !isFlushing) frame = window.requestAnimationFrame(flush);
};

const takeInOrder = (waiting: Watcher[]): Watcher[] => {
  if (pending.size === 0) return waiting;
  const all = new Set([...waiting, ...pending]);
  pending = new Set();
  return [...all].sort((first, second) => second.order - first.order);
};

const runPending = (): void => {
  let waiting = takeInOrder([]);
  for (let runs = 0; waiting.length > 0; runs += 1) {
    assert(runs < WATCHERS_RUN_MAX, 'the page settles');
    waiting.pop()!.run();
    waiting = takeInOrder(waiting);
  }
};

export const flush = (): void => {
  if (isFlushing) return;
  window.cancelAnimationFrame(frame);
  frame = 0;
  isFlushing = true;
  try {
    for (let round = 0; pending.size > 0 || shown.length > 0; round += 1) {
      assert(round < FLUSH_ROUNDS_MAX, 'the page settles');
      runPending();
      const works = shown;
      shown = [];
      for (const work of works) work();
    }
  } finally {
    isFlushing = false;
  }
};
