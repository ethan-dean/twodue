import { element, type Child } from '../core/element';
import { region, show } from '../core/regions';
import { navigate } from '../core/router';
import type { State } from '../core/state';
import { icon } from '../icons/icon';
import { isSyncShown } from '../stores/sync';
import { classesPure } from '../utils/classes';

const TABS = [
  { label: 'Now', path: '/app' },
  { label: 'Later', path: '/later' },
  { label: 'Routines', path: '/routines' },
] as const;

export type TabPath = (typeof TABS)[number]['path'];

const WHITE = '#ffffff';

const tab = (label: string, path: TabPath, isActive: boolean): HTMLElement =>
  element(
    'button',
    {
      class: classesPure('header-tab', isActive && 'active'),
      on: { click: () => !isActive && navigate(path) },
    },
    label
  );

export const syncIcon = (): Node =>
  show(isSyncShown, () =>
    element('span', { class: 'sync-icon', role: 'status', title: 'Synced' }, icon('refresh', 16))
  );

const heading = (isSidebarOpen?: State<boolean>): HTMLElement => {
  const title = element('h1', {}, 'Todue', syncIcon());
  if (!isSidebarOpen) return title;
  const toggle = (): void => isSidebarOpen.change(isOpen => !isOpen);
  return element(
    'div',
    { class: 'header-left' },
    element(
      'button',
      { class: 'btn-hamburger', title: 'Toggle sidebar', on: { click: toggle } },
      region(
        () => isSidebarOpen.read(),
        isOpen => icon(isOpen ? 'close' : 'menu', 20, { color: WHITE })
      )
    ),
    title
  );
};

export const appHeader = (
  activePath: TabPath,
  children: Child,
  isSidebarOpen?: State<boolean>
): HTMLElement =>
  element(
    'header',
    { class: 'app-header' },
    element(
      'div',
      { class: 'header-content' },
      heading(isSidebarOpen),
      element(
        'div',
        { class: 'header-right' },
        children,
        element(
          'div',
          { class: 'header-tabs' },
          TABS.map(({ label, path }) => tab(label, path, path === activePath))
        ),
        element(
          'div',
          { class: 'user-info' },
          element(
            'button',
            { class: 'btn-account', title: 'Settings', on: { click: () => navigate('/settings') } },
            icon('user', 20, { color: WHITE })
          )
        )
      )
    )
  );
