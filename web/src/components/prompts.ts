import { element } from '../core/element';
import { once } from '../core/events';
import { each, region, show } from '../core/regions';
import { navigate } from '../core/router';
import { derived, State, watch } from '../core/state';
import { icon } from '../icons/icon';
import type { Step } from '../stores/routineState';
import { routineStore } from '../stores/routineStore';
import type { PendingRoutinePrompt } from '../types';
import { timeNamePure } from '../utils/days';
import { sortedPure } from '../utils/ordering';
import { modal } from './modal';

type Prompt = () => PendingRoutinePrompt;

const partialModal = (prompt: PendingRoutinePrompt, onClose: () => void): HTMLElement => {
  const { routineId, routineName } = prompt;
  const unfinished = new State<number[]>([]);
  const steps = derived(() => routineStore.state().details.get(routineId)?.steps);
  const sorted = (): Step[] => sortedPure(steps() ?? []);
  const isEmpty = (): boolean => sorted().length === 0;
  watch(
    () => steps() === undefined,
    isMissing => isMissing && routineStore.loadDetail(routineId)
  );

  const toggle = (id: number): void =>
    unfinished.change(ids => (ids.includes(id) ? ids.filter(entry => entry !== id) : [...ids, id]));
  const save = (): void => {
    const ids = sorted().map(step => step.id);
    routineStore.quickComplete(
      routineId,
      ids.filter(id => !unfinished.read().includes(id))
    );
    onClose();
  };
  const stepRow = (step: State<Step>): HTMLElement =>
    element(
      'label',
      { class: 'partial-step-item' },
      element('input', {
        type: 'checkbox',
        checked: () => !unfinished.read().includes(step.read().id),
        on: { change: () => toggle(step.read().id) },
      }),
      element('span', { class: 'partial-step-text' }, () => step.read().text)
    );

  return modal(
    { title: `${routineName} - Mark Steps`, class: 'prompt-modal', onClose },
    element(
      'div',
      { class: 'modal-body' },
      element('p', { class: 'partial-instructions' }, "Uncheck any steps you didn't complete:"),
      show(isEmpty, () => element('div', { class: 'partial-loading' }, 'Loading steps...')),
      element(
        'div',
        { class: 'partial-steps-list' },
        each(sorted, step => step.key, stepRow)
      )
    ),
    element(
      'div',
      { class: 'modal-footer' },
      element('button', { class: 'btn-secondary', on: { click: onClose } }, 'Cancel'),
      element(
        'button',
        { class: 'btn-primary', disabled: isEmpty, on: { click: save } },
        icon('check', 16),
        'Mark Done'
      )
    )
  );
};

const promptInfo = (prompt: Prompt): HTMLElement =>
  element(
    'div',
    { class: 'prompt-info' },
    element('h3', {}, () => prompt().routineName),
    element(
      'div',
      { class: 'prompt-meta' },
      element('span', {}, () => `${prompt().stepCount} steps`),
      region(
        () => prompt().scheduledTime,
        time =>
          time && [
            element('span', { class: 'separator' }, '·'),
            element('span', { class: 'scheduled-time' }, icon('clock', 14), timeNamePure(time)),
          ]
      )
    )
  );

const doneButtons = (
  isBusy: () => boolean,
  onDone: () => void,
  onPartial: () => void
): HTMLElement => {
  const isOpen = new State(false);
  const toggle = (): void => isOpen.change(isShown => !isShown);
  const menu = (): Node[] => [
    element('div', { class: 'dropdown-backdrop', on: { click: toggle } }),
    element(
      'div',
      { class: 'btn-done-menu' },
      element('button', { class: 'dropdown-item', on: { click: onPartial } }, 'Partially Done')
    ),
  ];
  return element(
    'div',
    { class: 'btn-done-group' },
    element(
      'button',
      { class: 'btn-done', disabled: isBusy, on: { click: once(onDone) } },
      icon('check', 16),
      'Already Done'
    ),
    element(
      'button',
      { class: 'btn-done-dropdown', disabled: isBusy, on: { click: toggle } },
      icon('chevronDown', 14)
    ),
    show(() => isOpen.read(), menu)
  );
};

const promptRow = (
  prompt: Prompt,
  isStarting: State<boolean>,
  onPartial: () => void
): HTMLElement => {
  const { routineId } = prompt();
  const isBusy = (): boolean => isStarting.read();
  const start = async (): Promise<void> => {
    isStarting.write(true);
    try {
      await routineStore.startExecution(routineId);
      routineStore.arePromptsOpen.write(false);
      navigate(`/routines/${routineId}/execute`);
    } catch (failure) {
      console.error('The change failed:', failure);
    } finally {
      isStarting.write(false);
    }
  };
  const later = (): void => routineStore.dismissPrompt(routineId);
  return element(
    'div',
    { class: 'prompt-item' },
    promptInfo(prompt),
    element(
      'div',
      { class: 'prompt-actions' },
      element(
        'button',
        { class: 'btn-primary', disabled: isBusy, on: { click: () => void start() } },
        icon('play', 16),
        'Start'
      ),
      doneButtons(isBusy, () => routineStore.quickComplete(routineId), onPartial),
      element(
        'button',
        { class: 'btn-secondary', disabled: isBusy, on: { click: once(later) } },
        'Later'
      )
    )
  );
};

const promptModal = (onPartial: (prompt: PendingRoutinePrompt) => void): HTMLElement => {
  const isStarting = new State(false);
  const prompts = (): PendingRoutinePrompt[] => routineStore.state().prompts;
  return modal(
    {
      title: () => `Time for Your Routine${prompts().length > 1 ? 's' : ''}`,
      class: 'prompt-modal',
      onClose: () => routineStore.arePromptsOpen.write(false),
    },
    element(
      'div',
      { class: 'modal-body' },
      element(
        'div',
        { class: 'prompt-list' },
        each<PendingRoutinePrompt>(
          prompts,
          prompt => prompt.routineId,
          prompt =>
            promptRow(
              () => prompt.read(),
              isStarting,
              () => onPartial(prompt.read())
            )
        )
      )
    )
  );
};

export const routinePrompts = (): Node => {
  const partial = new State<PendingRoutinePrompt | null>(null);
  return show(
    () => routineStore.arePromptsOpen.read() && routineStore.state().prompts.length > 0,
    () =>
      region(
        () => partial.read(),
        prompt =>
          prompt
            ? partialModal(prompt, () => partial.write(null))
            : promptModal(chosen => partial.write(chosen))
      )
  );
};
