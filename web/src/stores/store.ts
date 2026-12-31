import { State } from '../core/state';
import { errorMessagePure } from '../services/api';
import { Ledger, type Change, type Next, type Reading } from './ledger';

type Fetch<S, T> = Omit<Reading<S, T>, 'onFailure'>;

export abstract class Store<S> {
  readonly error = new State<string | null>(null);
  readonly isLoading = new State(false);
  protected readonly ledger: Ledger<S>;
  private readonly emptyPure: () => S;

  constructor(emptyPure: () => S) {
    this.emptyPure = emptyPure;
    this.ledger = new Ledger(emptyPure());
  }

  clear(): void {
    this.ledger.reset(this.emptyPure());
    this.error.write(null);
    this.isLoading.write(false);
  }

  protected abstract readAll(): Promise<void>;

  protected async load(reading: () => Promise<void>): Promise<void> {
    this.isLoading.write(true);
    this.error.write(null);
    await reading();
    this.isLoading.write(false);
  }

  protected read<T>(reading: Fetch<S, T>, fallback?: Next<S>): Promise<void> {
    const onFailure = (failure: unknown): void => {
      if (fallback) this.ledger.settle(fallback);
      this.error.write(errorMessagePure(failure));
      console.error('Failed to load:', failure);
    };
    return this.ledger.read({ ...reading, onFailure });
  }

  protected preload<T>(reading: Fetch<S, T>): Promise<void> {
    return this.ledger.read({ ...reading, onFailure: () => undefined });
  }

  protected async request(change: Change<S>): Promise<void> {
    this.error.write(null);
    try {
      await this.ledger.change(change);
    } catch (failure) {
      const message = errorMessagePure(failure);
      void this.readAll();
      this.error.write(message);
      throw new Error(message);
    }
  }

  protected change(change: Change<S>): void {
    this.request(change).catch(failure => console.error('The change failed:', failure));
  }
}
