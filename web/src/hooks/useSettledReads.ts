import { useCallback, useRef } from 'react';

const READ_ATTEMPTS_MAX = 5;

interface Activity {
  changesPending: number;
  changesStarted: number;
  reads: Map<string, symbol>;
  postponed: Map<string, () => Promise<void>>;
}

export type Read = <T>(
  key: string,
  fetch: () => Promise<T>,
  apply: (value: T) => void
) => Promise<void>;

export type Change = (action: () => Promise<void>) => Promise<void>;

const newActivityPure = (): Activity => ({
  changesPending: 0,
  changesStarted: 0,
  reads: new Map(),
  postponed: new Map(),
});

export const useSettledReads = (onError: (error: unknown) => void) => {
  const activity = useRef<Activity>(null);
  activity.current ??= newActivityPure();

  const read: Read = useCallback(
    async (key, fetch, apply) => {
      const current = activity.current!;
      const ticket = Symbol(key);
      current.reads.set(key, ticket);
      for (let attempt = 0; attempt < READ_ATTEMPTS_MAX; attempt += 1) {
        if (current.changesPending > 0) {
          current.postponed.set(key, () => read(key, fetch, apply));
          return;
        }
        const changesStarted = current.changesStarted;
        try {
          const value = await fetch();
          if (current.reads.get(key) !== ticket) return;
          if (current.changesStarted !== changesStarted) continue;
          apply(value);
        } catch (error) {
          if (current.reads.get(key) === ticket) onError(error);
        }
        return;
      }
    },
    [onError]
  );

  const change: Change = useCallback(async action => {
    const current = activity.current!;
    current.changesPending += 1;
    current.changesStarted += 1;
    try {
      await action();
    } finally {
      current.changesPending -= 1;
      if (current.changesPending === 0) {
        const postponed = [...current.postponed.values()];
        current.postponed.clear();
        postponed.forEach(resume => void resume());
      }
    }
  }, []);

  return { read, change };
};
