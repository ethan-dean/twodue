import { useEffect, useState } from 'react';

const CONFIRM_TIMEOUT_MS = 3_000;

export const useConfirm = (action: () => void) => {
  const [isConfirming, setIsConfirming] = useState(false);

  useEffect(() => {
    if (!isConfirming) return;
    const timer = setTimeout(() => setIsConfirming(false), CONFIRM_TIMEOUT_MS);
    return () => clearTimeout(timer);
  }, [isConfirming]);

  const press = (): void => {
    setIsConfirming(!isConfirming);
    if (isConfirming) action();
  };

  return { isConfirming, press };
};
