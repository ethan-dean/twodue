import { element } from '../core/element';
import { each, show } from '../core/regions';
import { derived, type State } from '../core/state';
import { displayedPure, type ShownTodo } from '../stores/todoState';
import { todoStore } from '../stores/todoStore';
import { classesPure } from '../utils/classes';
import type { Day } from '../utils/days';
import { inlineAdd } from './editing';
import { daySpinner } from './status';
import { todoRow } from './todoRow';

interface Target {
  key: string;
  moving: string;
  index: number;
  isHidden: boolean;
}

type Entry = ShownTodo | Target;

const isTargetPure = (entry: Entry): entry is Target => 'isHidden' in entry;

const sectionPure = (section: ShownTodo[], first: number, moving: string | null): Entry[] => {
  const from = section.findIndex(todo => todo.key === moving);
  if (from === -1 || moving === null) return section;
  const targetPure = (gap: number): Target => ({
    key: `target-${gap}`,
    moving,
    index: first + (gap > from ? gap - 1 : gap),
    isHidden: gap === from || gap === from + 1,
  });
  return [targetPure(0), ...section.flatMap((todo, index) => [todo, targetPure(index + 1)])];
};

const entriesPure = (todos: ShownTodo[], moving: string | null): Entry[] => {
  const displayed = displayedPure(todos);
  const unfinished = displayed.filter(todo => !todo.isCompleted);
  const finished = displayed.slice(unfinished.length);
  return [
    ...sectionPure(unfinished, 0, moving),
    ...sectionPure(finished, unfinished.length, moving),
  ];
};

const reorderTarget = (target: () => Target): HTMLElement => {
  const isHidden = (): boolean => target().isHidden;
  const select = (): void => {
    const { moving, index } = target();
    if (isHidden()) return;
    todoStore.moving.write(null);
    todoStore.updatePosition(moving, index);
  };
  return element(
    'div',
    { class: () => classesPure('reorder-target', isHidden() && 'hidden'), on: { click: select } },
    show(
      () => !isHidden(),
      () => [element('div', { class: 'reorder-button' }), element('div', { class: 'reorder-line' })]
    )
  );
};

export const todoList = (day: () => Day): HTMLElement => {
  const todos = derived(() => todoStore.todosOn(day()));
  const moving = derived(() => {
    const key = todoStore.moving.read();
    return todos().some(todo => todo.key === key) ? key : null;
  });
  const isLoading = (): boolean => !todoStore.isLoaded(day());
  const isReordering = (): boolean => moving() !== null;
  const rows = each<Entry>(
    () => entriesPure(todos(), moving()),
    entry => entry.key,
    item =>
      isTargetPure(item.read())
        ? reorderTarget(() => item.read() as Target)
        : todoRow(item as State<ShownTodo>)
  );
  const canAdd = (): boolean => !isLoading() && !isReordering();
  return element(
    'div',
    { class: 'todo-list-container' },
    element(
      'div',
      { class: () => classesPure('todo-list', isReordering() && 'reorder-mode') },
      show(isLoading, daySpinner),
      rows,
      show(canAdd, () => inlineAdd('Add a todo...', text => todoStore.create(text, day())))
    )
  );
};
