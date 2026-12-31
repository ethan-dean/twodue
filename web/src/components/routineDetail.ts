import { element } from '../core/element';
import { region, show } from '../core/regions';
import { navigate } from '../core/router';
import { State } from '../core/state';
import { icon } from '../icons/icon';
import type { Detail } from '../stores/routineState';
import { routineStore } from '../stores/routineStore';
import type { RoutineSchedule } from '../types';
import { classesPure } from '../utils/classes';
import { WEEKDAYS } from '../utils/days';
import { analyticsPanel } from './analytics';
import { editWithButtons, InlineEdit } from './editing';
import { routineSteps } from './routineSteps';
import { scheduleModal } from './scheduleModal';

type Routine = () => Detail;

const BUTTON_STYLE = { display: 'flex', 'align-items': 'center', gap: '0.5rem' };

const scheduleSummaryPure = (schedules: RoutineSchedule[]): string => {
  if (schedules.length === 0) return 'No schedule set';
  const prompted = schedules.filter(entry => entry.promptTime !== null);
  if (prompted.length === 0) return 'No prompts scheduled';
  if (prompted.length === WEEKDAYS.length) return 'Every day';
  return prompted.map(entry => WEEKDAYS[entry.dayOfWeek]).join(', ');
};

const routineName = (id: number, routine: Routine): Node => {
  const edit = new InlineEdit(
    () => routine().name,
    name => routineStore.rename(id, name.trim())
  );
  return show(
    () => edit.isEditing.read(),
    () => editWithButtons(edit, 'routine-name-edit', 18),
    () =>
      element(
        'div',
        { class: 'routine-name-display', on: { click: () => edit.begin() } },
        element('h2', {}, () => routine().name),
        icon('edit', 16, { class: 'edit-icon' })
      )
  );
};

const startButton = (id: number, routine: Routine): HTMLElement => {
  const isStarting = new State(false);
  const isActive = (): boolean => Boolean(routineStore.state().executions.get(id));

  const start = async (): Promise<void> => {
    isStarting.write(true);
    try {
      if (!isActive()) await routineStore.startExecution(id);
      navigate(`/routines/${id}/execute`);
    } catch (failure) {
      console.error('The change failed:', failure);
    } finally {
      isStarting.write(false);
    }
  };

  return element(
    'button',
    {
      class: 'btn-primary',
      disabled: () => isStarting.read() || (!isActive() && routine().steps.length === 0),
      on: { click: () => void start() },
    },
    region(isActive, isShown => icon('play', 18, { fill: isShown ? 'currentColor' : 'none' })),
    () => (isActive() ? 'Continue' : 'Start')
  );
};

const scheduleSection = (id: number, routine: Routine): HTMLElement => {
  const isOpen = new State(false);
  const edit = element(
    'button',
    { class: 'btn-secondary', style: BUTTON_STYLE, on: { click: () => isOpen.write(true) } },
    icon('clock', 16),
    'Edit Schedule'
  );
  return element(
    'section',
    { class: 'routine-schedule-section' },
    element('div', { class: 'section-header' }, element('h3', {}, 'Schedule'), edit),
    element('p', { class: 'schedule-summary' }, () => scheduleSummaryPure(routine().schedules)),
    show(
      () => isOpen.read(),
      () =>
        scheduleModal(
          routine().schedules,
          () => isOpen.write(false),
          entries => routineStore.setSchedules(id, entries)
        )
    )
  );
};

export const routineDetail = (id: number): HTMLElement => {
  let latest = routineStore.state().details.get(id)!;
  const routine = (): Detail => {
    latest = routineStore.state().details.get(id) ?? latest;
    return latest;
  };
  const isAnalyticsOpen = new State(false);
  const analyticsButton = element(
    'button',
    {
      class: () => classesPure('btn-analytics-toggle', isAnalyticsOpen.read() && 'active'),
      title: 'Toggle analytics',
      on: { click: () => isAnalyticsOpen.change(isOpen => !isOpen) },
    },
    icon('barChart', 18)
  );
  return element(
    'div',
    { class: 'routine-detail-container' },
    element(
      'div',
      { class: 'routine-detail-header-inline' },
      routineName(id, routine),
      element('div', { class: 'routine-detail-actions' }, analyticsButton, startButton(id, routine))
    ),
    show(
      () => isAnalyticsOpen.read(),
      () => analyticsPanel(id)
    ),
    scheduleSection(id, routine),
    routineSteps(id)
  );
};
