import { element } from '../core/element';
import { Timer } from '../core/events';
import { show } from '../core/regions';
import { State } from '../core/state';
import { icon } from '../icons/icon';
import type { ShownTodo } from '../stores/todoState';
import { todoStore } from '../stores/todoStore';
import { classesPure } from '../utils/classes';
import type { Day } from '../utils/days';
import { calendar, dismissOutside } from './calendar';
import { itemRow, sortableAttributes } from './itemRow';

const VIBRATION_MS = 50;
const LONG_PRESS_MS = 500;
const DELETE_QUESTION =
  'This is a recurring todo. Delete all future instances? ' +
  '(Click OK for yes, Cancel for just this one)';

const remove = ({ key, recurringTodoId }: ShownTodo): void =>
  todoStore.delete(key, recurringTodoId !== null && window.confirm(DELETE_QUESTION));

const moveControls = (todo: () => ShownTodo): { button: HTMLElement; picker: Node } => {
  const isOpen = new State(false);
  const close = (): void => isOpen.write(false);
  const move = (day: Day): void => {
    close();
    todoStore.move(todo().key, day);
  };
  const button = element(
    'button',
    {
      class: 'btn-move',
      title: 'Move to date',
      on: { click: () => isOpen.change(isShown => !isShown) },
    },
    icon('calendar', 16)
  );
  const picker = show(
    () => isOpen.read(),
    () => {
      const container = element(
        'div',
        { class: 'todo-date-picker' },
        calendar(() => todo().assignedDate, move)
      );
      dismissOutside(container, close);
      return container;
    }
  );
  return { button, picker };
};

const todoItem = (todo: () => ShownTodo): HTMLElement => {
  const { button, picker } = moveControls(todo);
  return itemRow({
    text: () => todo().text,
    isCompleted: () => todo().isCompleted,
    isRecurring: () => todo().recurringTodoId !== null,
    isRolledOver: () => todo().isRolledOver,
    class: () => classesPure(todo().isVirtual && 'virtual'),
    onToggle: () => todoStore.setCompleted(todo().key, !todo().isCompleted),
    onSave: text => todoStore.updateText(todo().key, text),
    onDelete: () => remove(todo()),
    actions: button,
    extra: picker,
  });
};

export const todoRow = (item: State<ShownTodo>): HTMLElement => {
  const todo = (): ShownTodo => item.read();
  const { key } = item.read();
  const timer = new Timer();
  let wasLong = false;
  const isMoving = (): boolean => todoStore.moving.read() === key;

  const press = (): void => {
    wasLong = false;
    timer.start(LONG_PRESS_MS, () => {
      wasLong = true;
      todoStore.moving.write(key);
      navigator.vibrate?.(VIBRATION_MS);
    });
  };
  const release = (): void => timer.stop();
  const click = (): void => {
    if (!wasLong && isMoving()) todoStore.moving.write(null);
    wasLong = false;
  };

  return element(
    'div',
    {
      class: () => (isMoving() ? 'todo-in-move-mode' : ''),
      on: { touchstart: press, touchend: release, touchcancel: release, click },
    },
    element(
      'div',
      {
        ...sortableAttributes(() => todoStore.moving.read() !== null),
        class: 'sortable-todo-wrapper',
        'data-drag-key': key,
        'data-drag-group': () =>
          `${todo().assignedDate} ${todo().isCompleted ? 'finished' : 'unfinished'}`,
      },
      todoItem(todo)
    )
  );
};
