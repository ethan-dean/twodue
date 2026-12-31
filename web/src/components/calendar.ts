import { element } from '../core/element';
import { listen } from '../core/events';
import { region } from '../core/regions';
import { State } from '../core/state';
import { icon } from '../icons/icon';
import { classesPure } from '../utils/classes';
import { currentDay } from '../utils/clock';
import {
  addMonthsPure,
  calendarDaysPure,
  dateNumberPure,
  isSameMonthPure,
  monthNamePure,
  type Day,
} from '../utils/days';

const WEEKDAY_LABELS = ['S', 'M', 'T', 'W', 'T', 'F', 'S'];

export const dismissOutside = (container: HTMLElement, onDismiss: () => void): void => {
  listen(document, 'mousedown', event => {
    if (!container.contains(event.target as Node)) onDismiss();
  });
  listen(document, 'keydown', event => {
    if (event.key === 'Escape') onDismiss();
  });
};

export const calendar = (selected: () => Day, onSelect: (day: Day) => void): Node[] => {
  const month = new State(selected());

  const navigation = (name: 'chevronLeft' | 'chevronRight', title: string, months: number) =>
    element(
      'button',
      {
        class: 'calendar-nav-btn',
        title,
        on: { click: () => month.change(shown => addMonthsPure(shown, months)) },
      },
      icon(name, 16)
    );

  const day = (date: Day): HTMLElement => {
    const classes = (): string =>
      classesPure(
        'calendar-day',
        !isSameMonthPure(date, month.read()) && 'calendar-day-outside',
        date === currentDay() && 'calendar-day-today',
        date === selected() && 'calendar-day-selected'
      );
    const click = (): void => onSelect(date);
    return element('button', { class: classes, on: { click } }, dateNumberPure(date));
  };

  return [
    element(
      'div',
      { class: 'calendar-header' },
      navigation('chevronLeft', 'Previous month', -1),
      element('span', { class: 'calendar-month-label' }, () => monthNamePure(month.read())),
      navigation('chevronRight', 'Next month', 1)
    ),
    element(
      'div',
      { class: 'calendar-weekdays' },
      WEEKDAY_LABELS.map(label => element('span', { class: 'calendar-weekday' }, label))
    ),
    element(
      'div',
      { class: 'calendar-grid' },
      region(
        () => month.read(),
        shown => calendarDaysPure(shown).map(day)
      )
    ),
  ];
};
