import { accentColorPicker } from '../components/accentColorPicker';
import { dataSettings } from '../components/dataSettings';
import { syncIcon } from '../components/header';
import { settingButton, settingItem } from '../components/setting';
import { timezoneSelector } from '../components/timezoneSelector';
import { element } from '../core/element';
import { region } from '../core/regions';
import { navigate } from '../core/router';
import { State } from '../core/state';
import { icon } from '../icons/icon';
import { userApi } from '../services/userApi';
import { session } from '../stores/session';
import { theme } from '../stores/theme';

const themeSetting = (): HTMLElement => {
  const isLight = (): boolean => theme.theme.read() === 'light';
  return settingItem(
    { label: 'Theme', value: () => (isLight() ? 'Light Mode' : 'Dark Mode') },
    settingButton(
      {
        title: () => `Switch to ${isLight() ? 'dark' : 'light'} mode`,
        onClick: () => theme.toggle(),
      },
      () => (isLight() ? 'Switch to Dark ' : 'Switch to Light '),
      region(isLight, isShown => icon(isShown ? 'moon' : 'sun', 16))
    )
  );
};

const preferences = (): HTMLElement => {
  const timezone = new State(session.user()?.timezone ?? 'UTC');
  const changeTimezone = (next: string): void => {
    timezone.write(next);
    userApi
      .updateTimezone(next)
      .catch(error => console.error('Failed to update the timezone:', error));
  };
  return element(
    'div',
    { class: 'settings-group' },
    element('h3', {}, 'Preferences'),
    themeSetting(),
    settingItem({ label: 'Accent Color' }, accentColorPicker()),
    settingItem({ label: 'Timezone' }, timezoneSelector(timezone, changeTimezone))
  );
};

const account = (): HTMLElement =>
  element(
    'div',
    { class: 'settings-group' },
    element('h3', {}, 'Account'),
    settingItem(
      { label: 'Sign Out', description: 'Log out of your account on this device' },
      settingButton(
        { class: 'btn-logout', onClick: () => session.logout() },
        'Logout ',
        icon('logOut', 16)
      )
    )
  );

const settingsHeader = (): HTMLElement =>
  element(
    'header',
    { class: 'app-header' },
    element(
      'div',
      { class: 'header-content' },
      element(
        'div',
        { class: 'header-left' },
        element(
          'button',
          { class: 'btn-icon', title: 'Back to Todos', on: { click: () => navigate('/app') } },
          icon('arrowLeft', 24)
        ),
        element('h1', {}, 'Settings', syncIcon())
      )
    )
  );

export const settingsPage = (): HTMLElement => {
  const email = (): string => session.user()?.email ?? '';
  return element(
    'div',
    { class: 'settings-page' },
    settingsHeader(),
    element(
      'main',
      { class: 'app-main settings-container' },
      element(
        'div',
        { class: 'settings-card' },
        element(
          'div',
          { class: 'user-profile-section' },
          element('div', { class: 'avatar-large' }, () => email().charAt(0).toUpperCase()),
          element('h2', { class: 'user-email-large' }, email)
        ),
        preferences(),
        dataSettings(),
        account()
      )
    )
  );
};
