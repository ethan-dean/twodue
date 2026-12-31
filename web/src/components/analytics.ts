import { element } from '../core/element';
import { region, show } from '../core/regions';
import { derived, State, watch } from '../core/state';
import { icon, type IconName } from '../icons/icon';
import { routineStore } from '../stores/routineStore';
import type { RoutineAnalytics, RoutineStepAnalytics } from '../types';
import { classesPure } from '../utils/classes';
import {
  addMonthsPure,
  dateNumberPure,
  endOfMonthPure,
  monthDaysPure,
  monthNamePure,
  startOfMonthPure,
  today,
  weekdayPure,
  WEEKDAYS,
  type Day,
} from '../utils/days';

type Analytics = () => RoutineAnalytics | undefined;

const STATUSES = [
  { status: 'COMPLETED', className: 'completed', label: 'Completed' },
  { status: 'ABANDONED', className: 'abandoned', label: 'Abandoned' },
  { status: 'IN_PROGRESS', className: 'in-progress', label: 'In Progress' },
];

const statistic = (
  name: IconName,
  className: string,
  value: () => string,
  label: string
): HTMLElement =>
  element(
    'div',
    { class: 'stat-card' },
    icon(name, 24, { class: `stat-icon ${className}` }),
    element('div', { class: 'stat-value' }, value),
    element('div', { class: 'stat-label' }, label)
  );

const statistics = (analytics: Analytics): HTMLElement =>
  element(
    'div',
    { class: 'analytics-stats' },
    statistic('flame', 'streak', () => String(analytics()?.currentStreak ?? 0), 'Current Streak'),
    statistic('award', 'best', () => String(analytics()?.longestStreak ?? 0), 'Best Streak'),
    statistic(
      'trendingUp',
      'rate',
      () => `${analytics()?.completionRate.toFixed(0) ?? 0}%`,
      'Completion Rate'
    )
  );

const calendarDay = (day: Day, status: string | undefined): HTMLElement => {
  const shown = STATUSES.find(entry => entry.status === status);
  return element(
    'div',
    { class: classesPure('calendar-day', shown?.className) },
    element('span', { class: 'day-number' }, dateNumberPure(day)),
    shown && element('span', { class: 'day-indicator' })
  );
};

const calendarGrid = (month: State<Day>, analytics: Analytics): HTMLElement => {
  const days = (): Node =>
    region(
      () => month.read(),
      shown => [
        Array.from({ length: weekdayPure(startOfMonthPure(shown)) }, () =>
          element('div', { class: 'calendar-day empty' })
        ),
        region(analytics, result =>
          monthDaysPure(shown).map(day => calendarDay(day, result?.calendarData[day]))
        ),
      ]
    );
  return element(
    'div',
    { class: 'calendar-grid' },
    element(
      'div',
      { class: 'calendar-weekdays' },
      WEEKDAYS.map(day => element('div', { class: 'weekday' }, day))
    ),
    element('div', { class: 'calendar-days' }, days())
  );
};

const calendarSection = (month: State<Day>, analytics: Analytics): HTMLElement => {
  const turn = (name: IconName, months: number): HTMLElement =>
    element(
      'button',
      {
        class: 'btn-icon',
        on: { click: () => month.change(shown => addMonthsPure(shown, months)) },
      },
      icon(name, 20)
    );
  return element(
    'section',
    { class: 'analytics-calendar' },
    element(
      'div',
      { class: 'calendar-header' },
      turn('chevronLeft', -1),
      element('h3', {}, () => monthNamePure(month.read())),
      turn('chevronRight', 1),
      element(
        'button',
        { class: 'btn-secondary btn-today', on: { click: () => month.write(today()) } },
        'Today'
      )
    ),
    calendarGrid(month, analytics),
    element(
      'div',
      { class: 'calendar-legend' },
      STATUSES.map(({ className, label }) =>
        element(
          'div',
          { class: 'legend-item' },
          element('span', { class: `legend-dot ${className}` }),
          element('span', {}, label)
        )
      )
    )
  );
};

const stepRate = (step: RoutineStepAnalytics): HTMLElement =>
  element(
    'div',
    { class: 'step-analytics-item' },
    element(
      'div',
      { class: 'step-analytics-header' },
      element('span', { class: 'step-text' }, step.stepText),
      element('span', { class: 'step-rate' }, step.completionRate.toFixed(0), '%')
    ),
    element(
      'div',
      { class: 'step-analytics-bar' },
      element('div', { class: 'bar-fill', style: { width: `${step.completionRate}%` } })
    ),
    element(
      'div',
      { class: 'step-analytics-details' },
      element('span', {}, step.completedCount, ' completed'),
      element('span', {}, step.skippedCount, ' skipped')
    )
  );

const stepRates = (analytics: Analytics): HTMLElement =>
  element(
    'section',
    { class: 'step-analytics' },
    element('h3', {}, 'Step Completion Rates'),
    element(
      'div',
      { class: 'step-analytics-list' },
      region(analytics, result => result?.stepAnalytics.map(stepRate))
    )
  );

const summaryItem = (label: string, value: () => number): HTMLElement =>
  element(
    'div',
    { class: 'summary-item' },
    element('span', { class: 'summary-label' }, label),
    element('span', { class: 'summary-value' }, () => String(value()))
  );

export const analyticsPanel = (routineId: number): HTMLElement => {
  const month = new State<Day>(today());
  const analytics = derived(() => routineStore.state().analytics.get(routineId));
  watch(
    () => startOfMonthPure(month.read()),
    first => routineStore.loadAnalytics(routineId, first, endOfMonthPure(first))
  );
  return element(
    'div',
    { class: 'routine-analytics-inline' },
    statistics(analytics),
    calendarSection(month, analytics),
    show(
      () => (analytics()?.stepAnalytics.length ?? 0) > 0,
      () => stepRates(analytics)
    ),
    element(
      'section',
      { class: 'analytics-summary' },
      element('h3', {}, 'Summary'),
      element(
        'div',
        { class: 'summary-stats' },
        summaryItem('Total Completions', () => analytics()?.totalCompletions ?? 0),
        summaryItem('Total Abandoned', () => analytics()?.totalAbandoned ?? 0)
      )
    )
  );
};
