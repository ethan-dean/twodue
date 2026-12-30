import { useRef, useState } from 'react';

export const useBusy = () => {
  const [isBusy, setIsBusy] = useState(false);
  const isRunning = useRef(false);

  const run = async (action: () => Promise<unknown>): Promise<void> => {
    if (isRunning.current) return;
    isRunning.current = true;
    setIsBusy(true);
    try {
      await action();
    } catch (error) {
      console.error('The change failed:', error);
    } finally {
      isRunning.current = false;
      setIsBusy(false);
    }
  };

  return { isBusy, run };
};
