import { useState, type KeyboardEvent } from 'react';
import { useBusy } from './useBusy';

export const useInlineEdit = (value: string, save: (text: string) => Promise<void>) => {
  const [draft, setDraft] = useState<string | null>(null);
  const { isBusy, run } = useBusy();

  const finish = (): Promise<void> =>
    run(async () => {
      try {
        if (draft !== null && draft.trim() !== '' && draft !== value) await save(draft);
      } finally {
        setDraft(null);
      }
    });

  const onKeyDown = (event: KeyboardEvent<HTMLElement>): void => {
    if (event.key === 'Enter') void finish();
    if (event.key === 'Escape') setDraft(null);
  };

  return {
    isEditing: draft !== null,
    isSaving: isBusy,
    draft: draft ?? value,
    begin: () => setDraft(value),
    cancel: () => setDraft(null),
    change: setDraft,
    finish,
    onKeyDown,
  };
};

export type InlineEdit = ReturnType<typeof useInlineEdit>;
