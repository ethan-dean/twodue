import { useEffect, type RefObject } from 'react';

export const useDismiss = (
  container: RefObject<HTMLElement | null>,
  isOpen: boolean,
  onDismiss: () => void
): void => {
  useEffect(() => {
    if (!isOpen) return;
    const onMouseDown = (event: MouseEvent): void => {
      if (!container.current?.contains(event.target as Node)) onDismiss();
    };
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key === 'Escape') onDismiss();
    };
    document.addEventListener('mousedown', onMouseDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('mousedown', onMouseDown);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [container, isOpen, onDismiss]);
};
