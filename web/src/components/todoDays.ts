import { draggable } from '../core/drag';
import { element } from '../core/element';
import { each, show } from '../core/regions';
import { derived, State } from '../core/state';
import { dayKeyPure } from '../stores/todoState';
import { todoStore } from '../stores/todoStore';
import { classesPure } from '../utils/classes';
import { dayNamePure, type Day } from '../utils/days';
import { dragPreview } from './itemRow';
import { todoList } from './todoList';

const HEADER_HEIGHT_MIN = '50px';

const singleDay = (): HTMLElement => {
  const day = (): Day => todoStore.selectedDay.read();
  return element(
    'div',
    { class: 'single-day-view' },
    element(
      'div',
      { class: 'day-header' },
      element('h3', {}, () => dayNamePure(day()))
    ),
    todoList(day)
  );
};

const dayColumn = (day: Day, target: () => Day | null): HTMLElement =>
  element(
    'div',
    {
      class: () => classesPure('day-column', target() === day && 'drop-target-active'),
      'data-drop-key': dayKeyPure('column', day),
    },
    element(
      'div',
      {
        class: 'day-header',
        style: { 'min-height': HEADER_HEIGHT_MIN },
        'data-drop-key': dayKeyPure('header', day),
      },
      element('h3', {}, dayNamePure(day))
    ),
    todoList(() => day)
  );

const targetDay = (activeKey: string | null, overKey: string | null): Day | null => {
  if (activeKey === null || overKey === null) return null;
  const over = todoStore.visibleDays().find(day => overKey.endsWith(day));
  if (over && overKey.startsWith('day-')) return over;
  const day = todoStore.find(overKey)?.assignedDate ?? null;
  return day === todoStore.find(activeKey)?.assignedDate ? null : day;
};

export const todoDays = (): HTMLElement => {
  const target = new State<Day | null>(null);
  const container: HTMLElement = element('div', {
    class: 'todos-container',
    on: { pointerdown: event => pointerdown(event) },
  });
  const isSingle = (): boolean => todoStore.viewMode.read() === 1;
  const pointerdown = draggable(container, {
    closeness: () => (isSingle() ? 'centre' : 'corners'),
    isEnabled: () => todoStore.moving.read() === null,
    preview: key => dragPreview(todoStore.find(key)!),
    onOver: (activeKey, overKey) => target.write(targetDay(activeKey, overKey)),
    onDrop: (activeKey, overKey) => todoStore.drop(activeKey, overKey),
  });
  const visible = derived(() => todoStore.visibleDays().join(' '));
  const multipleDays = (): HTMLElement =>
    element(
      'div',
      { class: 'multi-day-view', 'data-columns': () => todoStore.viewMode.read() },
      each(
        () => visible().split(' '),
        day => day,
        day => dayColumn(day.read(), () => target.read())
      )
    );
  container.append(show(isSingle, singleDay, multipleDays));
  return container;
};
