import { element } from '../core/element';
import { show } from '../core/regions';
import { State } from '../core/state';
import { icon, type IconName } from '../icons/icon';
import { todoStore, VIEW_MODES } from '../stores/todoStore';
import { classesPure } from '../utils/classes';
import { currentDay } from '../utils/clock';
import { addDaysPure, type Day } from '../utils/days';
import { calendar, dismissOutside } from './calendar';

const move = (days: number): void =>
  todoStore.select(addDaysPure(todoStore.selectedDay.read(), days));

const range = (): string => {
  const mode = todoStore.viewMode.read();
  return `${mode} Day${mode > 1 ? 's' : ''}`;
};

const navigation = (
  title: string | (() => string),
  name: IconName,
  days: () => number
): HTMLElement =>
  element(
    'button',
    { class: 'btn-header-nav', title, on: { click: () => move(days()) } },
    icon(name, 20)
  );

const datePicker = (): HTMLElement => {
  const isOpen = new State(false);
  const close = (): void => isOpen.write(false);
  const toggle = (): void => isOpen.change(isShown => !isShown);
  const select = (day: Day): void => {
    todoStore.select(day);
    close();
  };
  const selected = (): Day => todoStore.selectedDay.read();
  const container = element(
    'div',
    { class: 'nav-group center-group' },
    element(
      'button',
      { class: 'btn-header-calendar', title: 'Pick a date', on: { click: toggle } },
      icon('calendarDays', 18)
    ),
    show(
      () => isOpen.read(),
      () => {
        dismissOutside(container, close);
        return element('div', { class: 'calendar-picker' }, calendar(selected, select));
      }
    )
  );
  return container;
};

export const todayButton = (className: string, isShown: () => boolean): Node =>
  show(isShown, () =>
    element(
      'button',
      { class: className, on: { click: () => todoStore.select(currentDay()) } },
      'Today'
    )
  );

export const dateNavigator = (): HTMLElement => {
  const mode = (): number => todoStore.viewMode.read();
  return element(
    'div',
    { class: 'header-date-navigator' },
    todayButton('btn-header-today', () => todoStore.selectedDay.read() !== currentDay()),
    element(
      'div',
      { class: 'nav-group' },
      navigation(
        () => `Previous ${range()}`,
        'chevronsLeft',
        () => -mode()
      ),
      navigation('Previous Day', 'chevronLeft', () => -1)
    ),
    datePicker(),
    element(
      'div',
      { class: 'nav-group' },
      navigation('Next Day', 'chevronRight', () => 1),
      navigation(() => `Next ${range()}`, 'chevronsRight', mode)
    ),
    element(
      'div',
      { class: 'header-view-mode' },
      VIEW_MODES.map(days =>
        element(
          'button',
          {
            class: () => classesPure('btn-header-view', mode() === days && 'active'),
            on: { click: () => todoStore.setViewMode(days) },
          },
          days
        )
      )
    )
  );
};
