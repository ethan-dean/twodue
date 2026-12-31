import { element } from '../core/element';
import { valueOf } from '../core/events';
import { each, show } from '../core/regions';
import { derived, State } from '../core/state';
import { icon } from '../icons/icon';
import type { Step } from '../stores/routineState';
import { routineStore } from '../stores/routineStore';
import { classesPure } from '../utils/classes';
import { sortedPure } from '../utils/ordering';
import { add, confirmButton, editWithButtons, InlineEdit } from './editing';
import { stepNotes, type NotesClasses } from './stepNotes';

const NOTES_CLASSES: NotesClasses = {
  edit: 'step-notes-edit',
  actions: 'step-notes-actions',
  button: 'btn-sm',
  display: 'step-notes-display',
  notes: 'step-notes',
};

interface Entry {
  step: Step;
  index: number;
}

const stepContent = (routineId: number, step: () => Step): HTMLElement => {
  const edit = new InlineEdit(
    () => step().text,
    text => routineStore.updateStepText(routineId, step(), text.trim())
  );
  return element(
    'div',
    { class: 'step-content' },
    show(
      () => edit.isEditing.read(),
      () => editWithButtons(edit, 'step-edit', 16),
      () =>
        element(
          'span',
          { class: 'step-text', on: { click: () => edit.begin() } },
          () => step().text
        )
    ),
    stepNotes({
      notes: () => step().notes,
      classes: NOTES_CLASSES,
      placeholder: 'Add notes...',
      rows: 2,
      iconSize: 14,
      onSave: notes => routineStore.updateStepNotes(routineId, step(), notes),
    })
  );
};

const stepRow = (
  routineId: number,
  entry: State<Entry>,
  dragged: State<Step | null>
): HTMLElement => {
  const step = (): Step => entry.read().step;
  const drop = (): void => {
    const moved = dragged.read();
    dragged.write(null);
    if (moved === null || moved.key === step().key) return;
    routineStore.updateStepPosition(routineId, moved, entry.read().index);
  };
  const isDragged = (): boolean => dragged.read()?.key === step().key;
  return element(
    'div',
    {
      class: () => classesPure('routine-step-item', isDragged() && 'dragging'),
      draggable: 'true',
      on: {
        dragstart: () => dragged.write(step()),
        dragend: () => dragged.write(null),
        dragover: event => event.preventDefault(),
        drop,
      },
    },
    element('div', { class: 'step-drag-handle' }, icon('grip', 16)),
    element('span', { class: 'step-number' }, () => String(entry.read().index + 1)),
    stepContent(routineId, step),
    confirmButton(
      'btn-icon btn-delete-step',
      'Delete step',
      () => routineStore.deleteStep(routineId, step()),
      icon('trash', 16)
    )
  );
};

const addStep = (routineId: number): HTMLElement => {
  const isEmpty = new State(true);
  const check = (): void => isEmpty.write(!input.value.trim());
  const submit = (): void => {
    void add(input, text => routineStore.createStep(routineId, text)).finally(check);
    check();
  };
  const input = element('input', {
    type: 'text',
    placeholder: 'Add a step...',
    on: {
      input: event => isEmpty.write(!valueOf(event).trim()),
      keydown: event => event.key === 'Enter' && submit(),
    },
  });
  return element(
    'div',
    { class: 'add-step-form' },
    input,
    element(
      'button',
      { class: 'btn-primary', disabled: () => isEmpty.read(), on: { click: submit } },
      icon('plus', 18),
      'Add'
    )
  );
};

export const routineSteps = (routineId: number): HTMLElement => {
  const dragged = new State<Step | null>(null);
  const steps = derived(() => routineStore.state().details.get(routineId)?.steps);
  const entries = (): Entry[] => sortedPure(steps() ?? []).map((step, index) => ({ step, index }));
  return element(
    'section',
    { class: 'routine-steps-section' },
    element('div', { class: 'section-header' }, element('h3', {}, 'Steps')),
    element(
      'div',
      { class: 'routine-steps-list' },
      each(
        entries,
        entry => entry.step.key,
        entry => stepRow(routineId, entry, dragged)
      )
    ),
    addStep(routineId)
  );
};
