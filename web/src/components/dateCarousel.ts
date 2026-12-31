import { element } from '../core/element';
import { derived, watch, whenShown } from '../core/state';
import { todoStore } from '../stores/todoStore';
import { classesPure } from '../utils/classes';
import { currentDay } from '../utils/clock';
import {
  addDaysPure,
  dateNumberPure,
  monthNamePure,
  weekdayNamePure,
  type Day,
} from '../utils/days';
import { todayButton } from './dateNavigator';

const DAYS_EACH_SIDE = 30;

const scrollToSelected = (container: HTMLElement): void => {
  const selected = container.querySelector<HTMLElement>('.date-item.selected');
  if (!selected) return;
  const left = selected.offsetLeft - container.offsetWidth / 2 + selected.offsetWidth / 2;
  container.scrollTo({ left, behavior: 'smooth' });
};

const press = (day: Day): void => {
  const moving = todoStore.moving.read();
  if (moving === null) {
    todoStore.select(day);
    return;
  }
  todoStore.moving.write(null);
  todoStore.move(moving, day);
};

const dateItem = (offset: number): HTMLElement => {
  const day = derived(() => addDaysPure(todoStore.selectedDay.read(), offset));
  const classes = (): string =>
    classesPure(
      'date-item',
      offset === 0 && 'selected',
      day() === currentDay() && 'today',
      todoStore.moving.read() !== null && 'move-mode'
    );
  return element(
    'button',
    { class: classes, on: { click: () => press(day()) } },
    element('div', { class: 'date-day' }, () => weekdayNamePure(day())),
    element('div', { class: 'date-number' }, () => String(dateNumberPure(day())))
  );
};

export const dateCarousel = (): HTMLElement => {
  const selected = (): Day => todoStore.selectedDay.read();
  const container = element(
    'div',
    { class: 'carousel-scroll-container' },
    Array.from({ length: DAYS_EACH_SIDE * 2 + 1 }, (_, index) => dateItem(index - DAYS_EACH_SIDE))
  );
  watch(selected, () => whenShown(() => scrollToSelected(container)));
  return element(
    'div',
    { class: 'mobile-date-carousel' },
    element(
      'div',
      { class: 'carousel-header' },
      element('h2', { class: 'carousel-title' }, () => monthNamePure(selected())),
      todayButton(
        'btn-today-mobile',
        () => selected() !== currentDay() && todoStore.moving.read() === null
      )
    ),
    container
  );
};
