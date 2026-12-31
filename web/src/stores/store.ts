import { State } from '../core/state';
import { errorMessagePure } from '../services/api';
import type { Versioned } from '../types';
import { Ledger, type Area, type Change, type Next, type Reading } from './ledger';
import { showSync } from './sync';

export const readingPure = <S, T>(
  key: string,
  parts: string[],
  fetch: () => Promise<Versioned<T>>,
  apply: (state: S, value: T) => S
): Reading<S> => ({
  key,
  parts,
  fetch: async () => {
    const { version, data } = await fetch();
    return { version, data: state => apply(state, data) };
  },
});

type Rules<S> = Pick<Area<S>, 'partsPure' | 'isSamePure'>;

export abstract class Store<S> {
  readonly error = new State<string | null>(null);
  readonly isLoading = new State(false);
  protected readonly shown: State<S>;
  protected ledger: Ledger<S>;
  private readonly emptyPure: () => S;
  private readonly area: Area<S>;

  constructor(emptyPure: () => S, rules: Rules<S>) {
    this.emptyPure = emptyPure;
    this.shown = new State(emptyPure());
    this.area = {
      ...rules,
      base: () => this.base(),
      readings: parts => this.readings(parts),
      onFailure: failure => this.report(failure),
      onMistake: showSync,
    };
    this.ledger = new Ledger(this.shown, this.area);
  }

  clear(): void {
    this.ledger.close();
    this.shown.write(this.emptyPure());
    this.ledger = new Ledger(this.shown, this.area);
    this.error.write(null);
    this.isLoading.write(false);
  }

  protected abstract base(): string[];

  protected abstract readings(parts: string[]): Reading<S>[];

  protected async load(reading: () => Promise<void>): Promise<void> {
    this.isLoading.write(true);
    this.error.write(null);
    await reading();
    this.isLoading.write(false);
  }

  protected read(reading: Reading<S>, fallback?: Next<S>): Promise<void> {
    const { ledger } = this;
    return ledger.read(reading, failure => {
      if (fallback) ledger.settle(fallback);
      this.report(failure);
    });
  }

  protected preload(reading: Reading<S>): Promise<void> {
    return this.ledger.read(reading, () => undefined);
  }

  protected async request(change: Change<S>): Promise<void> {
    this.error.write(null);
    try {
      await this.ledger.change(change);
    } catch (failure) {
      const message = errorMessagePure(failure);
      this.error.write(message);
      throw new Error(message);
    }
  }

  protected change(change: Change<S>): void {
    this.request(change).catch(failure => console.error('The change failed:', failure));
  }

  private report(failure: unknown): void {
    this.error.write(errorMessagePure(failure));
    console.error('Failed to load:', failure);
  }
}
