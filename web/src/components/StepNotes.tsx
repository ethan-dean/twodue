import React, { useState } from 'react';
import { Edit2 } from 'lucide-react';
import { useBusy } from '../hooks/useBusy';

export interface NotesClasses {
  edit: string;
  textarea?: string;
  actions: string;
  button: string;
  display: string;
  notes: string;
}

interface StepNotesProps {
  notes: string | null;
  classes: NotesClasses;
  placeholder: string;
  rows: number;
  iconSize: number;
  onSave: (notes: string | null) => Promise<void>;
  onEditing?: (isEditing: boolean) => void;
}

const StepNotes: React.FC<StepNotesProps> = ({ notes, classes, onSave, onEditing, ...props }) => {
  const [draft, setDraft] = useState<string | null>(null);
  const { isBusy, run } = useBusy();

  const change = (next: string | null): void => {
    setDraft(next);
    onEditing?.(next !== null);
  };

  const save = (): Promise<void> =>
    run(async () => {
      await onSave(draft?.trim() || null);
      change(null);
    });

  if (draft === null) {
    return (
      <div className={classes.display} onClick={() => change(notes ?? '')}>
        <span className={notes ? classes.notes : `${classes.notes} placeholder`}>
          {notes || 'Add notes...'}
        </span>
        <Edit2 size={props.iconSize} className="notes-edit-icon" />
      </div>
    );
  }

  return (
    <div className={classes.edit}>
      <textarea
        className={classes.textarea}
        value={draft}
        onChange={event => change(event.target.value)}
        onKeyDown={event => event.key === 'Escape' && change(null)}
        placeholder={props.placeholder}
        rows={props.rows}
        autoFocus
      />
      <div className={classes.actions}>
        <button className={`btn-secondary ${classes.button}`} onClick={() => change(null)}>
          Cancel
        </button>
        <button className={`btn-primary ${classes.button}`} onClick={save} disabled={isBusy}>
          Save
        </button>
      </div>
    </div>
  );
};

export default StepNotes;
