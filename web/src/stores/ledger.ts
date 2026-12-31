import type { State } from '../core/state';
import type { Versioned } from '../types';
import { behindPure, heardPure, lowestPure, type Versions } from './versions';

const CHANGES_WAITING_MAX = 200;
const EVENTS_HELD_MAX = 1_000;
const LOWER_ANSWERS_MAX = 5;
const READS_MAX = 50;
const BEHIND_EVERYTHING = -1;

export type Next<S> = (state: S) => S;

export interface Change<S> {
  parts: string[] | null;
  apply: Next<S>;
  send: (settled: S, version: number) => Promise<Next<S>> | null;
}

export interface Reading<S> {
  key: string;
  parts: string[];
  fetch: () => Promise<Versioned<Next<S>>>;
}

export interface News {
  version: number;
  isNamed: (part: string) => boolean;
}

export interface Area<S> {
  partsPure: (state: S) => string[];
  isSamePure: (before: S, after: S, part: string) => boolean;
  base: () => string[];
  readings: (parts: string[]) => Reading<S>[];
  onFailure: (failure: unknown) => void;
  onMistake: () => void;
}

interface Entry<S> extends Change<S> {
  resolve: () => void;
  reject: (failure: unknown) => void;
}

const ignore = (): void => undefined;

export class Ledger<S> {
  private readonly shown: State<S>;
  private readonly area: Area<S>;
  private settled: S;
  private entries: Entry<S>[] = [];
  private changesSent: Promise<void> = Promise.resolve();
  private inFlight: Promise<void> | null = null;
  private refreshing: Promise<void> | null = null;
  private versions: Versions = new Map();
  private newest = 0;
  private held: News[] = [];
  private isClosed = false;
  private readonly touched = new Set<string>();
  private readonly tickets = new Map<string, symbol>();
  private readonly lowerAnswers = new Map<string, number>();

  constructor(shown: State<S>, area: Area<S>) {
    this.shown = shown;
    this.settled = shown.read();
    this.area = area;
  }

  close(): void {
    this.isClosed = true;
  }

  isSaved(): boolean {
    return this.entries.length === 0;
  }

  settle(next: Next<S>): void {
    const parts = this.area.partsPure(this.settled);
    this.settled = next(this.settled);
    const kept = new Set(this.area.partsPure(this.settled));
    this.versions = new Map([...this.versions].filter(([part]) => kept.has(part)));
    for (const part of parts) if (!kept.has(part)) this.touched.delete(part);
    this.show();
  }

  change(change: Change<S>): Promise<void> {
    if (this.entries.length >= CHANGES_WAITING_MAX) {
      return Promise.reject(new Error('Too many unsaved changes. Please wait a moment.'));
    }
    return new Promise((resolve, reject) => {
      this.entries.push({ ...change, resolve, reject });
      this.shown.change(change.apply);
      if (this.entries.length === 1) this.changesSent = this.sendAll();
    });
  }

  async read(reading: Reading<S>, onFailure: (failure: unknown) => void): Promise<void> {
    const ticket = Symbol(reading.key);
    this.tickets.set(reading.key, ticket);
    const isWanted = (): boolean => this.tickets.get(reading.key) === ticket;
    try {
      for (let count = 0; count < READS_MAX; count += 1) {
        await this.changesSent;
        if (this.isClosed || !isWanted() || (await this.take(reading, isWanted))) break;
      }
    } catch (failure) {
      if (!this.isClosed && isWanted()) onFailure(failure);
      return;
    }
    this.refreshSoon();
  }

  want(part: string): void {
    this.touched.add(part);
    this.refreshSoon();
  }

  readAgain(): void {
    this.touch(null);
    this.refreshSoon();
  }

  hear(news: News): void {
    if (this.inFlight) {
      if (this.held.length >= EVENTS_HELD_MAX) this.held.shift();
      this.held.push(news);
      return;
    }
    this.versions = heardPure(this.versions, news.version, news.isNamed);
    this.newest = Math.max(this.newest, news.version);
    this.refreshSoon();
  }

  private async sendAll(): Promise<void> {
    while (this.entries.length > 0) {
      const entry = this.entries[0];
      try {
        await this.catchUp();
        if (this.isClosed) return;
        const sent = this.send(entry);
        this.inFlight = sent.then(ignore, ignore);
        await sent;
      } catch (failure) {
        this.inFlight = null;
        if (!this.isClosed) this.drop(failure);
        return;
      }
      this.inFlight = null;
      if (this.isClosed) return;
      this.release();
      entry.resolve();
    }
    this.refreshSoon();
  }

  private async send(entry: Entry<S>): Promise<void> {
    const version = lowestPure(this.versions, this.newest) + 1;
    const confirm = await entry.send(this.settled, version);
    if (this.isClosed) return;
    this.entries.shift();
    if (!confirm) {
      this.show();
      return;
    }
    const known = new Set(this.area.partsPure(this.settled));
    this.settle(state => confirm(entry.apply(state)));
    const isCurrent = (part: string): boolean => this.versions.has(part) || !known.has(part);
    const parts = this.area.partsPure(this.settled).filter(isCurrent);
    this.versions = new Map(parts.map(part => [part, version]));
    this.newest = version;
    this.touch(entry.parts);
  }

  private drop(failure: unknown): void {
    const dropped = this.entries;
    this.entries = [];
    this.show();
    this.touch(null);
    this.release();
    for (const entry of dropped) entry.reject(failure);
    this.refreshSoon();
  }

  private release(): void {
    const held = this.held;
    this.held = [];
    for (const news of held) this.hear(news);
  }

  private touch(parts: string[] | null): void {
    const loaded = this.area.partsPure(this.settled);
    const named = parts?.filter(part => loaded.includes(part));
    for (const part of named ?? [...loaded, ...this.area.base()]) this.touched.add(part);
  }

  private due(): string[] {
    const isSending = this.entries.length > 0;
    if (isSending && this.versions.size === 0) return this.area.base();
    const behind = behindPure(this.versions, this.newest);
    return isSending ? behind : [...new Set([...behind, ...this.touched])];
  }

  private async catchUp(): Promise<void> {
    for (let count = 0; count < READS_MAX; count += 1) {
      if (this.isClosed || this.due().length === 0) return;
      await this.refresh();
    }
  }

  private refreshSoon(): void {
    if (this.isClosed || this.refreshing || this.entries.length > 0) return;
    if (this.due().length === 0) return;
    this.refresh().catch(failure => {
      if (!this.isClosed) this.area.onFailure(failure);
    });
  }

  private refresh(): Promise<void> {
    this.refreshing ??= this.readDue();
    return this.refreshing;
  }

  private async readDue(): Promise<void> {
    try {
      for (let count = 0; count < READS_MAX; count += 1) {
        const parts = this.due();
        if (this.isClosed || parts.length === 0) return;
        await Promise.all(this.area.readings(parts).map(reading => this.take(reading)));
      }
    } finally {
      this.refreshing = null;
    }
  }

  private async take(reading: Reading<S>, isWanted = (): boolean => true): Promise<boolean> {
    const { newest } = this;
    const { version, data } = await reading.fetch();
    while (this.inFlight) await this.inFlight;
    if (this.isClosed || !isWanted()) return true;
    if (version < this.newest) {
      if (version >= newest) return false;
      const lowerAnswers = (this.lowerAnswers.get(reading.key) ?? 0) + 1;
      this.lowerAnswers.set(reading.key, lowerAnswers);
      if (lowerAnswers < LOWER_ANSWERS_MAX) return false;
      this.versions = new Map([...this.versions.keys()].map(part => [part, BEHIND_EVERYTHING]));
    }
    this.lowerAnswers.delete(reading.key);
    this.accept(reading.parts, version, data);
    return true;
  }

  private accept(parts: string[], version: number, next: Next<S>): void {
    const before = this.settled;
    const compared = parts.filter(part => this.versions.get(part) === version);
    this.settle(next);
    const loaded = this.area.partsPure(this.settled);
    const read = parts.filter(part => loaded.includes(part));
    this.versions = new Map([
      ...this.versions,
      ...read.map((part): [string, number] => [part, version]),
    ]);
    this.newest = version;
    for (const part of parts) this.touched.delete(part);
    const isSame = (part: string): boolean =>
      !loaded.includes(part) || this.area.isSamePure(before, this.settled, part);
    if (!compared.every(isSame)) this.area.onMistake();
  }

  private show(): void {
    if (this.isClosed) return;
    this.shown.write(this.entries.reduce((state, entry) => entry.apply(state), this.settled));
  }
}
