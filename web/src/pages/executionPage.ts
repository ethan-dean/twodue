import { executionSteps } from '../components/executionSteps';
import { syncIcon } from '../components/header';
import { errorBanner, loading } from '../components/status';
import { element, type Child } from '../core/element';
import { once } from '../core/events';
import { region, show } from '../core/regions';
import { navigate } from '../core/router';
import { derived, watch } from '../core/state';
import { icon } from '../icons/icon';
import { routineStore } from '../stores/routineStore';
import type { RoutineCompletion } from '../types';

type Execution = () => RoutineCompletion;

const donePure = ({ completedSteps, skippedSteps }: RoutineCompletion): number =>
  completedSteps + skippedSteps;

const progress = (execution: Execution): HTMLElement =>
  element(
    'div',
    { class: 'execution-progress' },
    element(
      'div',
      { class: 'progress-bar' },
      element('div', {
        class: 'progress-fill',
        style: { width: () => `${(donePure(execution()) / execution().totalSteps) * 100}%` },
      })
    ),
    element(
      'span',
      { class: 'progress-text' },
      () => String(donePure(execution())),
      ' of ',
      () => String(execution().totalSteps),
      ' steps'
    )
  );

const allDone = (execution: Execution): HTMLElement =>
  element(
    'div',
    { class: 'all-done-container' },
    element(
      'div',
      { class: 'all-done-message' },
      icon('check', 48, { class: 'done-icon' }),
      element('h2', {}, 'All steps complete!'),
      element(
        'p',
        {},
        () => String(execution().completedSteps),
        ' completed, ',
        () => String(execution().skippedSteps),
        ' skipped'
      )
    ),
    element(
      'button',
      {
        class: 'btn-finish',
        on: { click: once(() => routineStore.finishExecution(execution())) },
      },
      'Finish Routine'
    )
  );

const executionHeader = (
  routineId: number,
  title: string | (() => string),
  action?: Child
): HTMLElement =>
  element(
    'header',
    { class: 'execution-header' },
    element(
      'button',
      { class: 'btn-back', on: { click: () => navigate(`/routines/${routineId}`) } },
      icon('arrowLeft', 20)
    ),
    element('h1', {}, title, syncIcon()),
    action
  );

const running = (routineId: number, execution: Execution): Child[] => {
  const abandon = element(
    'button',
    {
      class: 'btn-icon btn-abandon',
      title: 'Abandon routine',
      on: { click: () => routineStore.abandonExecution(execution()) },
    },
    icon('flag', 20, { color: 'var(--color-danger, #e53e3e)' })
  );
  const isDone = (): boolean =>
    execution().stepCompletions.every(step => step.status !== 'PENDING');
  return [
    executionHeader(routineId, () => execution().routineName, abandon),
    errorBanner(() => routineStore.error.read()),
    progress(execution),
    element(
      'main',
      { class: 'execution-content' },
      executionSteps(execution),
      show(isDone, () => allDone(execution))
    ),
  ];
};

const waiting = (routineId: number): Child[] => [
  executionHeader(routineId, 'Loading...'),
  errorBanner(() => routineStore.error.read()),
  element('main', { class: 'execution-content' }, loading('Loading execution...')),
];

export const executionPage = (routineId: number): HTMLElement => {
  const execution = derived(() => routineStore.state().executions.get(routineId));
  watch(
    () => execution() === undefined,
    isUnknown => isUnknown && void routineStore.loadExecution(routineId)
  );
  watch(
    () => routineStore.state().details.has(routineId),
    isKnown => !isKnown && routineStore.loadDetail(routineId)
  );
  watch(
    () => execution() === null,
    isOver => isOver && navigate(`/routines/${routineId}`, true)
  );
  const content = (): Child => {
    let latest = execution()!;
    const current = (): RoutineCompletion => {
      latest = execution() ?? latest;
      return latest;
    };
    return running(routineId, current);
  };
  return element(
    'div',
    { class: 'routine-execution-page' },
    region(
      () => Boolean(execution()),
      isRunning => (isRunning ? content() : waiting(routineId))
    )
  );
};
