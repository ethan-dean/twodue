import { element } from '../core/element';
import { region } from '../core/regions';

export const loading = (text = 'Loading...'): HTMLElement =>
  element(
    'div',
    { class: 'loading-container' },
    element('div', { class: 'loading-spinner' }, text)
  );

export const daySpinner = (): HTMLElement =>
  element('div', { class: 'day-loading', role: 'status', 'aria-label': 'Loading todos' });

export const alertOf = (className: string, error: () => string | null): Node =>
  region(error, text => text && element('div', { class: className, role: 'alert' }, text));

export const errorBanner = (error: () => string | null): Node => alertOf('error-banner', error);
