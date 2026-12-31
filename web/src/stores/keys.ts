import { assert } from '../core/assert';
import type { Keyed } from '../types';

const ALIASES_MAX = 10_000;

export class Keys {
  private aliases = new Map<string, string>();
  private created = 0;

  next(): { key: string; number: number } {
    this.created += 1;
    return { key: `new-${this.created}`, number: this.created };
  }

  link(serverKey: string, key: string): void {
    if (serverKey === key) return;
    const oldest = this.aliases.keys().next().value;
    if (this.aliases.size >= ALIASES_MAX && oldest) this.aliases.delete(oldest);
    this.aliases.set(serverKey, key);
    assert(this.aliases.size <= ALIASES_MAX, 'old keys are dropped');
  }

  keyed<T>(records: T[], serverKeyPure: (record: T) => string): (T & Keyed)[] {
    const used = new Set<string>();
    return records.map(record => {
      const serverKey = serverKeyPure(record);
      const alias = this.aliases.get(serverKey) ?? serverKey;
      const key = used.has(alias) ? serverKey : alias;
      used.add(key);
      return { ...record, key };
    });
  }

  clear(): void {
    this.aliases.clear();
  }
}
