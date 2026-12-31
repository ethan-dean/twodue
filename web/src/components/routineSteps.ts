import { draggable } from '../core/drag';
import { element } from '../core/element';
import { valueOf } from '../core/events';
import { each, show } from '../core/regions';
import { derived, State } from '../core/state';
import { icon } from '../icons/icon';
import type { Step } from '../stores/routineState';
import { routineStore } from '../stores/routineStore';
import { sortedPure } from '../utils/ordering';
import { add, confirmButton, editWithButtons, InlineEdit } from './editing';
import { notesClassPure, notesTextPure, stepNotes, type NotesClasses } from './stepNotes';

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

const stepPreview = ({ step, index }: Entry): HTMLElement =>
  element(
    'div',
    { class: 'routine-step-item drag-preview', style: { cursor: 'grabbing' } },
    element('div', { class: 'step-drag-handle' }, icon('grip', 16)),
    element('span', { class: 'step-number' }, index + 1),
    element(
      'div',
      { class: 'step-content' },
      element('span', { class: 'step-text' }, step.text),
      element(
        'div',
        { class: NOTES_CLASSES.display },
        element(
          'span',
          { class: notesClassPure(NOTES_CLASSES.notes, step.notes) },
          notesTextPure(step.notes)
        )
      )
    )
  );

const stepRow = (routineId: number, entry: State<Entry>): HTMLElement => {
  const step = (): Step => entry.read().step;
  return element(
    'div',
    {
      class: 'routine-step-item',
      'data-drag-key': step().key,
      'data-drag-group': 'steps',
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

const stepList = (routineId: number): HTMLElement => {
  const steps = derived(() => routineStore.state().details.get(routineId)?.steps);
  const entries = (): Entry[] => sortedPure(steps() ?? []).map((step, index) => ({ step, index }));
  const find = (key: string): Entry | undefined => entries().find(({ step }) => step.key === key);
  const container: HTMLElement = element(
    'div',
    { class: 'routine-steps-list', on: { pointerdown: event => pointerdown(event) } },
    each(
      entries,
      entry => entry.step.key,
      entry => stepRow(routineId, entry)
    )
  );
  const pointerdown = draggable(container, {
    closeness: () => 'centre',
    isEnabled: () => true,
    preview: key => stepPreview(find(key)!),
    onDrop: (activeKey, overKey) => {
      const active = find(activeKey);
      const over = find(overKey);
      if (!active || !over || activeKey === overKey) return;
      routineStore.updateStepPosition(routineId, active.step, over.index);
    },
  });
  return container;
};

export const routineSteps = (routineId: number): HTMLElement =>
  element(
    'section',
    { class: 'routine-steps-section' },
    element('div', { class: 'section-header' }, element('h3', {}, 'Steps')),
    stepList(routineId),
    addStep(routineId)
  );
