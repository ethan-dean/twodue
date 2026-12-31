import { element } from '../core/element';
import { show } from '../core/regions';
import { icon } from '../icons/icon';
import { listStore } from '../stores/listStore';
import { routineStore } from '../stores/routineStore';
import type { LaterList, Routine } from '../types';
import { classesPure } from '../utils/classes';
import { confirmButton, editInput, InlineEdit } from './editing';

interface SidebarRow<T> {
  item: () => T;
  isSelected: () => boolean;
  onOpen: () => void;
}

export const sidebarList = ({
  item: list,
  isSelected,
  onOpen,
}: SidebarRow<LaterList>): HTMLElement => {
  const { id } = list();
  const edit = new InlineEdit(
    () => list().listName,
    name => listStore.rename(id, name)
  );
  const isEditing = (): boolean => edit.isEditing.read();
  const remove = (): void => {
    const question = `Delete "${list().listName}"? This will delete all todos in this list.`;
    if (window.confirm(question)) listStore.delete(id);
  };
  const prepare = (): void => void listStore.prepare(id);
  const name = (): HTMLElement =>
    element('span', { class: 'sidebar-list-name' }, () => list().listName);
  const rename = (): HTMLElement =>
    element(
      'button',
      { class: 'btn-sidebar-action', title: 'Rename', on: { click: () => edit.begin() } },
      icon('pencil', 14)
    );
  return element(
    'div',
    {
      class: () => classesPure('sidebar-list-item', isSelected() && 'selected'),
      on: {
        click: () => !isEditing() && onOpen(),
        pointerover: prepare,
        pointerdown: prepare,
      },
    },
    show(isEditing, () => editInput(edit, 'sidebar-list-edit-input'), name),
    element(
      'div',
      { class: 'sidebar-list-actions', on: { click: event => event.stopPropagation() } },
      show(() => !isEditing(), rename),
      element(
        'button',
        { class: 'btn-sidebar-action btn-sidebar-delete', title: 'Delete', on: { click: remove } },
        icon('trash', 14)
      )
    )
  );
};

export const sidebarRoutine = ({
  item: routine,
  isSelected,
  onOpen,
}: SidebarRow<Routine>): HTMLElement => {
  const { id } = routine();
  const prepare = (): void => void routineStore.prepare(id);
  const isActive = (): boolean => Boolean(routineStore.state().executions.get(id));
  return element(
    'div',
    {
      class: () => classesPure('sidebar-routine-item', isSelected() && 'selected'),
      on: { click: onOpen, pointerover: prepare, pointerdown: prepare },
    },
    element(
      'div',
      { class: 'sidebar-routine-name-container' },
      element('span', { class: 'sidebar-routine-name' }, () => routine().name),
      show(isActive, () =>
        icon('play', 12, { class: 'sidebar-routine-active-icon', fill: 'currentColor' })
      )
    ),
    element(
      'div',
      { class: 'sidebar-routine-actions', on: { click: event => event.stopPropagation() } },
      confirmButton(
        'btn-sidebar-action btn-sidebar-delete',
        'Delete',
        () => routineStore.delete(id),
        icon('trash', 14)
      )
    )
  );
};
