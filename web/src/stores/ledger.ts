import { State } from '../core/state';

const CHANGES_WAITING_MAX = 200;
const READ_ATTEMPTS_MAX = 5;

export type Next<S> = (state: S) => S;

export interface Change<S> {
  apply: Next<S>;
  send: (settled: S) => Promise<Next<S>> | null;
}

export interface Reading<S, T> {
  key: string;
  fetch: () => Promise<T>;
  apply: (state: S, value: T) => S;
  onFailure: (failure: unknown) => void;
}

interface Entry<S> extends Change<S> {
  resolve: () => void;
  reject: (failure: unknown) => void;
}

export class Ledger<S> {
  readonly shown: State<S>;
  private settled: S;
  private entries: Entry<S>[] = [];
  private era = Symbol('era');
  private changesStarted = 0;
  private reads = new Map<string, symbol>();
  private postponed = new Map<string, () => Promise<void>>();

  constructor(state: S) {
    this.shown = new State(state);
    this.settled = state;
  }

  reset(state: S): void {
    this.era = Symbol('era');
    this.settled = state;
    this.entries = [];
    this.reads.clear();
    this.postponed.clear();
    this.shown.write(state);
  }

  settle(next: Next<S>): void {
    this.settled = next(this.settled);
    this.show();
  }

  isSaved(): boolean {
    return this.entries.length === 0;
  }

  change(change: Change<S>): Promise<void> {
    if (this.entries.length >= CHANGES_WAITING_MAX) {
      return Promise.reject(new Error('Too many unsaved changes. Please wait a moment.'));
    }
    this.changesStarted += 1;
    return new Promise((resolve, reject) => {
      this.entries.push({ ...change, resolve, reject });
      this.shown.change(change.apply);
      if (this.entries.length === 1) void this.sendAll();
    });
  }

  async read<T>(reading: Reading<S, T>): Promise<void> {
    const { key, fetch, apply, onFailure } = reading;
    const ticket = Symbol(key);
    this.reads.set(key, ticket);
    for (let attempt = 0; attempt < READ_ATTEMPTS_MAX; attempt += 1) {
      if (this.entries.length > 0) {
        this.postponed.set(key, () => this.read(reading));
        return;
      }
      const { changesStarted } = this;
      let value: T;
      try {
        value = await fetch();
      } catch (failure) {
        if (this.reads.get(key) === ticket) onFailure(failure);
        return;
      }
      if (this.reads.get(key) !== ticket) return;
      if (this.changesStarted !== changesStarted) continue;
      this.settle(state => apply(state, value));
      return;
    }
  }

  private async sendAll(): Promise<void> {
    const { era } = this;
    while (this.entries.length > 0) {
      const entry = this.entries[0];
      let finish = entry.resolve;
      try {
        const confirm = await entry.send(this.settled);
        if (this.era !== era) return;
        if (confirm) this.settled = confirm(entry.apply(this.settled));
      } catch (failure) {
        if (this.era !== era) return;
        finish = () => entry.reject(failure);
      }
      this.entries.shift();
      this.show();
      finish();
    }
    const postponed = [...this.postponed.values()];
    this.postponed.clear();
    for (const resume of postponed) void resume();
  }

  private show(): void {
    this.shown.write(this.entries.reduce((state, entry) => entry.apply(state), this.settled));
  }
}
