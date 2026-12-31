import { collectionPage, selectedIdOf, type CollectionText } from '../components/collectionPage';
import { inlineAdd } from '../components/editing';
import { dragPreview, itemRow, sortableAttributes } from '../components/itemRow';
import { sidebarList } from '../components/sidebarRows';
import { draggable } from '../core/drag';
import { element } from '../core/element';
import { each, region } from '../core/regions';
import { derived, type State, watch } from '../core/state';
import { listStore, type Item } from '../stores/listStore';
import type { LaterList } from '../types';
import { sortedPure } from '../utils/ordering';

const LAST_VIEWED_LIST_KEY = 'todue_last_viewed_list';

const TEXT: CollectionText = {
  path: '/later',
  classes: {
    page: 'later-lists-page',
    sidebar: 'lists-sidebar',
    items: 'sidebar-list-container',
    main: 'lists-main-content',
    empty: 'lists-empty-state',
  },
  title: 'Your Lists',
  addTitle: 'New list',
  sidebarEmpty: 'No lists yet',
  emptyTitle: 'Create a list to get started',
  emptyDescription: 'Organize your future tasks in lists',
  emptyButton: 'Create Your First List',
  create: {
    title: 'Create New List',
    label: 'List Name',
    placeholder: 'e.g., Movies to Watch',
    lengthMax: 100,
  },
};

const listItem = (listId: number, item: State<Item>): HTMLElement =>
  element(
    'div',
    {
      ...sortableAttributes(() => false),
      'data-drag-key': item.read().key,
      'data-drag-group': 'items',
    },
    itemRow({
      text: () => item.read().text,
      isCompleted: () => item.read().isCompleted,
      class: () => 'later-list-todo-item',
      onToggle: () => listStore.setCompleted(listId, item.read(), !item.read().isCompleted),
      onSave: text => listStore.updateText(listId, item.read(), text),
      onDelete: () => listStore.deleteItem(listId, item.read()),
    })
  );

const listItems = (id: number): HTMLElement => {
  const items = derived(() => listStore.items(id));
  const sorted = derived(() => sortedPure(items()));
  const container: HTMLElement = element(
    'div',
    { class: 'later-list-todo-list', on: { pointerdown: event => pointerdown(event) } },
    element(
      'div',
      { class: 'todo-list' },
      each(
        sorted,
        item => item.key,
        item => listItem(id, item)
      ),
      inlineAdd('Add an item...', text => listStore.createItem(id, text))
    )
  );
  const pointerdown = draggable(container, {
    closeness: () => 'centre',
    isEnabled: () => true,
    preview: key => dragPreview(sorted().find(item => item.key === key)!),
    onDrop: (activeKey, overKey) => {
      const active = sorted().find(item => item.key === activeKey);
      const index = sorted().findIndex(item => item.key === overKey);
      if (active && index !== -1 && activeKey !== overKey) {
        listStore.updatePosition(id, active, index);
      }
    },
  });
  return container;
};

const listDetail = (id: number): HTMLElement => {
  const name = (): string => listStore.lists().find(list => list.id === id)?.listName ?? '';
  return element(
    'div',
    { class: 'list-detail-container' },
    element('h2', { class: 'list-detail-title' }, name),
    listItems(id)
  );
};

export const listsPage = (): HTMLElement => {
  const lists = derived(() => listStore.lists());
  const selected = selectedIdOf(TEXT.path, LAST_VIEWED_LIST_KEY, () => lists().map(({ id }) => id));
  watch(selected, id => listStore.select(id));
  return collectionPage({
    text: TEXT,
    isEmpty: () => lists().length === 0,
    isLoading: () => listStore.isLoading.read(),
    error: () => listStore.error.read(),
    create: name => listStore.create(name),
    items: open =>
      each<LaterList>(
        lists,
        list => list.id,
        list =>
          sidebarList({
            item: () => list.read(),
            isSelected: () => selected() === list.read().id,
            onOpen: () => open(list.read().id),
          })
      ),
    main: () => region(selected, id => id !== null && listDetail(id)),
  });
};
