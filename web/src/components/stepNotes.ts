import { element, focused } from '../core/element';
import { valueOf } from '../core/events';
import { show } from '../core/regions';
import { State } from '../core/state';
import { icon } from '../icons/icon';
import { classesPure } from '../utils/classes';

export interface NotesClasses {
  edit: string;
  textarea?: string;
  actions: string;
  button: string;
  display: string;
  notes: string;
}

interface StepNotes {
  notes: () => string | null;
  classes: NotesClasses;
  placeholder: string;
  rows: number;
  iconSize: number;
  isEditing?: State<boolean>;
  onSave: (notes: string | null) => void;
}

export const notesClassPure = (className: string, notes: string | null): string =>
  classesPure(className, !notes && 'placeholder');

export const notesTextPure = (notes: string | null): string => notes || 'Add notes...';

export const stepNotes = ({ notes, classes, onSave, ...rest }: StepNotes): Node => {
  const isEditing = rest.isEditing ?? new State(false);
  let draft = '';

  const begin = (): void => {
    draft = notes() ?? '';
    isEditing.write(true);
  };
  const cancel = (): void => isEditing.write(false);
  const save = (): void => {
    onSave(draft.trim() || null);
    cancel();
  };

  const button = (kind: string, label: string, click: () => void): HTMLElement =>
    element('button', { class: `${kind} ${classes.button}`, on: { click } }, label);

  const editor = (): HTMLElement => {
    const input = (event: Event): void => {
      draft = valueOf(event);
    };
    const keydown = (event: KeyboardEvent): void => {
      if (event.key === 'Escape') cancel();
    };
    const textarea = element('textarea', {
      class: classes.textarea,
      placeholder: rest.placeholder,
      rows: rest.rows,
      value: draft,
      on: { input, keydown },
    });
    return element(
      'div',
      { class: classes.edit },
      focused(textarea),
      element(
        'div',
        { class: classes.actions },
        button('btn-secondary', 'Cancel', cancel),
        button('btn-primary', 'Save', save)
      )
    );
  };

  const display = (): HTMLElement =>
    element(
      'div',
      { class: classes.display, on: { click: begin } },
      element('span', { class: () => notesClassPure(classes.notes, notes()) }, () =>
        notesTextPure(notes())
      ),
      icon('edit', rest.iconSize, { class: 'notes-edit-icon' })
    );

  return show(() => isEditing.read(), editor, display);
};
