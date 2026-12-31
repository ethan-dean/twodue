import { element } from '../core/element';
import { once } from '../core/events';
import { each, region } from '../core/regions';
import { derived, onLeave, State } from '../core/state';
import { icon, type IconName } from '../icons/icon';
import type { StepAction } from '../stores/routineState';
import { routineStore } from '../stores/routineStore';
import type { RoutineCompletion, RoutineStepCompletion } from '../types';
import { classesPure } from '../utils/classes';
import { stepNotes, type NotesClasses } from './stepNotes';

const NOTES_CLASSES: NotesClasses = {
  edit: 'notes-edit-section',
  textarea: 'notes-textarea',
  actions: 'notes-edit-actions',
  button: '',
  display: 'notes-display-section',
  notes: 'current-step-notes',
};

interface CurrentStep {
  execution: () => RoutineCompletion;
  stepId: number;
  isEditing: State<boolean>;
  onDone: () => void;
}

const notesOf = ({ routineId }: RoutineCompletion, step: RoutineStepCompletion): string | null => {
  const detail = routineStore.state().details.get(routineId);
  if (!detail) return step.stepNotes;
  return detail.steps.find(entry => entry.id === step.stepId)?.notes ?? null;
};

const saveNotes = ({ routineId }: RoutineCompletion, stepId: number, notes: string | null) => {
  const steps = routineStore.state().details.get(routineId)?.steps ?? [];
  const step = steps.find(entry => entry.id === stepId);
  if (step) routineStore.updateStepNotes(routineId, step, notes);
};

const currentStep = ({ execution, stepId, isEditing, onDone }: CurrentStep): HTMLElement => {
  const index = (): number =>
    execution().stepCompletions.findIndex(entry => entry.stepId === stepId);
  let latest = execution().stepCompletions[index()];
  const step = (): RoutineStepCompletion => {
    latest = execution().stepCompletions[index()] ?? latest;
    return latest;
  };
  onLeave(() => isEditing.write(false));

  const button = (action: StepAction, name: IconName, label: string): HTMLElement => {
    const finish = (): void => {
      routineStore.completeStep(execution(), stepId, action);
      onDone();
    };
    return element(
      'button',
      {
        class: `btn-${action}`,
        disabled: () => isEditing.read(),
        on: { click: once(finish) },
      },
      icon(name, 24),
      label
    );
  };

  return element(
    'div',
    { class: 'current-step-container' },
    element(
      'div',
      { class: 'current-step-number' },
      'Step ',
      () => String(index() + 1),
      ' of ',
      () => String(execution().totalSteps)
    ),
    element(
      'div',
      { class: 'current-step' },
      element('h2', { class: 'current-step-text' }, () => step().stepText),
      stepNotes({
        notes: () => notesOf(execution(), step()),
        classes: NOTES_CLASSES,
        placeholder: 'Add notes for this step...',
        rows: 3,
        iconSize: 16,
        isEditing,
        onSave: notes => saveNotes(execution(), stepId, notes),
      })
    ),
    element(
      'div',
      { class: 'current-step-actions' },
      button('complete', 'check', 'Complete'),
      button('skip', 'skipForward', 'Skip')
    )
  );
};

interface Entry {
  step: RoutineStepCompletion;
  index: number;
}

const stepRow = (
  entry: State<Entry>,
  isSelected: () => boolean,
  onSelect: () => void
): HTMLElement => {
  const status = (): string => entry.read().step.status;
  return element(
    'div',
    {
      class: () =>
        classesPure('execution-step-item', status().toLowerCase(), isSelected() && 'selected'),
      on: { click: onSelect },
    },
    element(
      'span',
      { class: 'step-status-icon' },
      region(status, shown => {
        if (shown === 'COMPLETED') return icon('check', 16);
        if (shown === 'SKIPPED') return icon('skipForward', 16);
        return element('span', { class: 'step-number' }, () => String(entry.read().index + 1));
      })
    ),
    element('span', { class: 'step-text' }, () => entry.read().step.stepText)
  );
};

export const executionSteps = (execution: () => RoutineCompletion): Node[] => {
  const chosen = new State<number | null>(null);
  const isEditing = new State(false);
  const selected = derived((): number | null => {
    const { stepCompletions } = execution();
    const step =
      stepCompletions.find(entry => entry.stepId === chosen.read()) ??
      stepCompletions.find(entry => entry.status === 'PENDING');
    return step?.stepId ?? null;
  });
  const entries = (): Entry[] =>
    execution().stepCompletions.map((step, index) => ({ step, index }));

  return [
    region(
      selected,
      stepId =>
        stepId !== null &&
        currentStep({ execution, stepId, isEditing, onDone: () => chosen.write(null) })
    ),
    element(
      'div',
      { class: 'execution-steps-list' },
      each(
        entries,
        entry => entry.step.id,
        entry => {
          const { stepId } = entry.read().step;
          return stepRow(
            entry,
            () => selected() === stepId,
            () => !isEditing.read() && chosen.write(stepId)
          );
        }
      )
    ),
  ];
};
