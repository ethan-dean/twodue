import { element, type Child } from '../core/element';
import { show } from '../core/regions';
import { navigate, path } from '../core/router';
import { derived, State, watch } from '../core/state';
import { icon } from '../icons/icon';
import { classesPure } from '../utils/classes';
import { appHeader } from './header';
import { createModal, type CreateText } from './modal';
import { errorBanner, loading } from './status';

export interface CollectionText {
  path: '/later' | '/routines';
  classes: { page: string; sidebar: string; items: string; main: string; empty: string };
  title: string;
  addTitle: string;
  sidebarEmpty: string;
  emptyTitle: string;
  emptyDescription: string;
  emptyButton: string;
  create: CreateText;
}

interface Collection {
  text: CollectionText;
  isEmpty: () => boolean;
  isLoading: () => boolean;
  error: () => string | null;
  create: (name: string) => Promise<{ id: number }>;
  items: (open: (id: number) => void) => Child;
  main: () => Child;
}

const selectedIdPure = (ids: number[], candidates: (string | null | undefined)[]): number | null =>
  candidates.map(Number).find(id => ids.includes(id)) ?? ids[0] ?? null;

const openItem = (basePath: string, id: number): void => navigate(`${basePath}/${id}`, true);

export const selectedIdOf = (
  basePath: string,
  storageKey: string,
  ids: () => number[]
): (() => number | null) => {
  const urlId = (): string | undefined => path().split('/')[2];
  const selected = derived(() =>
    selectedIdPure(ids(), [urlId(), localStorage.getItem(storageKey)])
  );
  watch(
    () => `${selected()} ${urlId()}`,
    () => {
      const id = selected();
      if (id === null) return;
      localStorage.setItem(storageKey, String(id));
      if (Number(urlId()) !== id) openItem(basePath, id);
    }
  );
  return selected;
};

const sidebar = (
  { text, isEmpty, isLoading, items }: Collection,
  isOpen: State<boolean>,
  onAdd: () => void
): Child[] => {
  const close = (): void => isOpen.write(false);
  const open = (id: number): void => {
    openItem(text.path, id);
    close();
  };
  const empty = (): Node =>
    show(
      isLoading,
      () => element('div', { class: 'sidebar-loading' }, 'Loading...'),
      () => element('div', { class: 'sidebar-empty' }, text.sidebarEmpty)
    );
  return [
    show(
      () => isOpen.read(),
      () => element('div', { class: 'sidebar-backdrop', on: { click: close } })
    ),
    element(
      'aside',
      { class: () => classesPure(text.classes.sidebar, isOpen.read() && 'open') },
      element(
        'div',
        { class: 'sidebar-header' },
        element('h2', {}, text.title),
        element(
          'button',
          { class: 'btn-sidebar-add', title: text.addTitle, on: { click: onAdd } },
          icon('plus', 18)
        )
      ),
      element(
        'div',
        { class: text.classes.items },
        show(isEmpty, empty, () => items(open))
      )
    ),
  ];
};

const emptyState = (text: CollectionText, onAdd: () => void): HTMLElement =>
  element(
    'div',
    { class: text.classes.empty },
    element('h2', {}, text.emptyTitle),
    element('p', {}, text.emptyDescription),
    element(
      'button',
      { class: 'btn-primary', on: { click: onAdd } },
      icon('plus', 18),
      text.emptyButton
    )
  );

export const collectionPage = (collection: Collection): HTMLElement => {
  const { text, isEmpty, isLoading, error, main } = collection;
  const isSidebarOpen = new State(false);
  const isCreating = new State(false);
  const onAdd = (): void => isCreating.write(true);

  const create = async (name: string): Promise<void> => {
    openItem(text.path, (await collection.create(name)).id);
    isSidebarOpen.write(false);
  };

  const empty = (): Node =>
    show(
      isLoading,
      () => loading(),
      () => emptyState(text, onAdd)
    );

  return element(
    'div',
    { class: text.classes.page },
    appHeader(text.path, null, isSidebarOpen),
    element(
      'div',
      { class: 'sidebar-layout' },
      sidebar(collection, isSidebarOpen, onAdd),
      element('main', { class: text.classes.main }, errorBanner(error), show(isEmpty, empty, main))
    ),
    show(
      () => isCreating.read(),
      () => createModal(text.create, () => isCreating.write(false), create)
    )
  );
};
