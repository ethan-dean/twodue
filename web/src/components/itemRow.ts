import { element, type Child } from '../core/element';
import { once } from '../core/events';
import { show } from '../core/regions';
import { whenShown } from '../core/state';
import { icon } from '../icons/icon';
import { classesPure } from '../utils/classes';
import { editInput, InlineEdit } from './editing';

interface ItemRow {
  text: () => string;
  isCompleted: () => boolean;
  isRecurring?: () => boolean;
  isRolledOver?: () => boolean;
  class?: () => string;
  onToggle: () => void;
  onSave: (text: string) => void;
  onDelete: () => void;
  actions?: Child;
  extra?: Child;
}

const recurringIndicator = (): HTMLElement =>
  element('span', { class: 'todo-indicator', title: 'Recurring' }, icon('repeat', 14));

const rolledOverIndicator = (): HTMLElement =>
  element('span', { class: 'todo-indicator', title: 'Rolled over' }, icon('history', 14));

const checkbox = ({ isCompleted, onToggle }: ItemRow): HTMLElement => {
  const input = element('input', {
    type: 'checkbox',
    checked: isCompleted,
    on: {
      click: event => {
        if (event.detail > 1) event.preventDefault();
      },
      change: () => {
        onToggle();
        whenShown(() => {
          input.checked = isCompleted();
        });
      },
    },
  });
  return element('div', { class: 'todo-checkbox' }, input);
};

export const itemRow = (row: ItemRow): HTMLElement => {
  const { text, isCompleted, isRecurring, isRolledOver } = row;
  const edit = new InlineEdit(text, row.onSave);
  const begin = (): void => edit.begin();
  const isEditing = (): boolean => edit.isEditing.read();

  const label = (): HTMLElement =>
    element(
      'div',
      { class: 'todo-text', on: { dblclick: () => !isCompleted() && begin() } },
      text,
      isRecurring && show(isRecurring, recurringIndicator),
      isRolledOver && show(isRolledOver, rolledOverIndicator)
    );

  const editButton = show(
    () => !isEditing() && !isCompleted(),
    () =>
      element(
        'button',
        { class: 'btn-edit', title: 'Edit', on: { click: begin } },
        icon('pencil', 16)
      )
  );

  return element(
    'div',
    { class: () => classesPure('todo-item', row.class?.(), isCompleted() && 'completed') },
    checkbox(row),
    show(isEditing, () => editInput(edit, 'todo-edit-input'), label),
    element(
      'div',
      { class: 'todo-actions' },
      editButton,
      row.actions,
      element(
        'button',
        { class: 'btn-delete', title: 'Delete', on: { click: once(row.onDelete) } },
        icon('trash', 16)
      )
    ),
    row.extra
  );
};

interface Previewed {
  text: string;
  isCompleted: boolean;
  recurringTodoId?: number | null;
  isRolledOver?: boolean;
}

export const dragPreview = (item: Previewed): HTMLElement =>
  element(
    'div',
    {
      class: classesPure('todo-item drag-preview', item.isCompleted && 'completed'),
      style: { cursor: 'grabbing' },
    },
    element(
      'div',
      { class: 'todo-checkbox' },
      element('input', { type: 'checkbox', checked: item.isCompleted, readonly: true })
    ),
    element(
      'div',
      { class: 'todo-text' },
      item.text,
      item.recurringTodoId && recurringIndicator(),
      item.isRolledOver && rolledOverIndicator()
    ),
    element('div', { class: 'todo-actions' })
  );

export const sortableAttributes = (isDisabled: () => boolean) => ({
  role: 'button',
  tabindex: 0,
  'aria-disabled': () => String(isDisabled()),
  'aria-roledescription': 'sortable',
});
