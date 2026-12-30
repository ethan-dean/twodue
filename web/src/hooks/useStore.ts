import { useCallback, useState } from 'react';
import { errorMessagePure } from '../services/api';
import { useSettledReads } from './useSettledReads';

export const useStore = () => {
  const [error, setError] = useState<string | null>(null);
  const [isLoading, setIsLoading] = useState(false);

  const onReadError = useCallback((failure: unknown): void => {
    setError(errorMessagePure(failure));
    console.error('Failed to load:', failure);
  }, []);
  const { read, change } = useSettledReads(onReadError);

  const load = useCallback(async (reading: () => Promise<void>): Promise<void> => {
    setIsLoading(true);
    setError(null);
    await reading();
    setIsLoading(false);
  }, []);

  const mutate = useCallback(
    async (action: () => Promise<void>, restore?: () => Promise<void>): Promise<void> => {
      setError(null);
      try {
        await change(action);
      } catch (failure) {
        const message = errorMessagePure(failure);
        void restore?.();
        setError(message);
        throw new Error(message);
      }
    },
    [change]
  );

  return { error, isLoading, read, load, mutate };
};

export type Store = ReturnType<typeof useStore>;
