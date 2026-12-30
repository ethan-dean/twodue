import { useRef } from 'react';

const LONG_PRESS_MS = 500;

export const useLongPress = (onLongPress: () => void) => {
  const timer = useRef<number | undefined>(undefined);
  const wasLong = useRef(false);

  const start = (): void => {
    wasLong.current = false;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      wasLong.current = true;
      onLongPress();
    }, LONG_PRESS_MS);
  };

  const stop = (): void => window.clearTimeout(timer.current);

  const consume = (): boolean => {
    const result = wasLong.current;
    wasLong.current = false;
    return result;
  };

  return { touch: { onTouchStart: start, onTouchEnd: stop, onTouchCancel: stop }, consume };
};
