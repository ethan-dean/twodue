import { element } from '../core/element';
import { valueOf } from '../core/events';
import { show } from '../core/regions';
import { State } from '../core/state';
import type { RoutineSchedule, ScheduleEntry } from '../types';
import { cancelButton, modal } from './modal';

const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
const DEFAULT_TIME = '08:00';

type Times = ReadonlyMap<number, string | null>;

const toggledPure = (times: Times, day: number): Times => {
  const next = new Map(times);
  if (!next.delete(day)) next.set(day, `${DEFAULT_TIME}:00`);
  return next;
};

const scheduleDay = (times: State<Times>, label: string, day: number): HTMLElement => {
  const time = (): string => times.read().get(day)?.slice(0, DEFAULT_TIME.length) ?? DEFAULT_TIME;
  const input = (event: Event): void => {
    const value = valueOf(event);
    times.change(shown => new Map(shown).set(day, value ? `${value}:00` : null));
    if (!value) (event.target as HTMLInputElement).value = DEFAULT_TIME;
  };
  const isChosen = (): boolean => times.read().has(day);
  return element(
    'div',
    { class: 'schedule-day-row' },
    element(
      'label',
      { class: 'schedule-day-toggle' },
      element('input', {
        type: 'checkbox',
        checked: isChosen,
        on: { change: () => times.change(shown => toggledPure(shown, day)) },
      }),
      element('span', { class: 'day-label' }, label)
    ),
    show(isChosen, () =>
      element('input', { type: 'time', class: 'schedule-time-input', value: time, on: { input } })
    )
  );
};

export const scheduleModal = (
  schedules: RoutineSchedule[],
  onClose: () => void,
  onSave: (entries: ScheduleEntry[]) => void
): HTMLElement => {
  const times = new State<Times>(
    new Map(schedules.map(entry => [entry.dayOfWeek, entry.promptTime]))
  );
  const save = (): void => {
    onSave([...times.read()].map(([dayOfWeek, promptTime]) => ({ dayOfWeek, promptTime })));
    onClose();
  };
  return modal(
    { title: 'Schedule Routine', class: 'schedule-modal', onClose },
    element(
      'div',
      { class: 'modal-body' },
      element(
        'p',
        { class: 'schedule-description' },
        'Select which days you want to be prompted to do this routine, and optionally set a ' +
          'specific time.'
      ),
      element(
        'div',
        { class: 'schedule-days' },
        DAYS.map((label, day) => scheduleDay(times, label, day))
      )
    ),
    element(
      'div',
      { class: 'modal-footer' },
      cancelButton(onClose),
      element('button', { class: 'btn-primary', on: { click: save } }, 'Save Schedule')
    )
  );
};
