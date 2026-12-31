import { element, focused } from '../core/element';
import { valueOf } from '../core/events';
import { region, show } from '../core/regions';
import { State } from '../core/state';
import { icon } from '../icons/icon';
import { classesPure } from '../utils/classes';
import { dismissOutside } from './calendar';

const POPULAR_TIMEZONES = [
  'America/New_York',
  'America/Chicago',
  'America/Denver',
  'America/Los_Angeles',
  'America/Anchorage',
  'Pacific/Honolulu',
  'Europe/London',
  'Europe/Paris',
  'Europe/Berlin',
  'Asia/Tokyo',
  'Asia/Shanghai',
  'Asia/Kolkata',
  'Australia/Sydney',
  'Pacific/Auckland',
];

const DETECTED_TIMEZONE = Intl.DateTimeFormat().resolvedOptions().timeZone;

const labelPure = (timezone: string): string => timezone.replaceAll('_', ' ');

const matchingPure = (timezones: string[], search: string): string[] =>
  timezones.filter(timezone =>
    labelPure(timezone).toLowerCase().includes(labelPure(search).toLowerCase().trim())
  );

const dropdown = (value: State<string>, onSelect: (timezone: string) => void): HTMLElement => {
  const search = new State('');
  const option = (timezone: string): HTMLElement => {
    const isSelected = value.read() === timezone;
    return element(
      'button',
      {
        type: 'button',
        class: classesPure('timezone-option', isSelected && 'selected'),
        on: { click: () => onSelect(timezone) },
      },
      element('span', {}, labelPure(timezone)),
      isSelected && icon('check', 14)
    );
  };
  const section = (label: string): HTMLElement =>
    element('div', { class: 'timezone-section-label' }, label);
  const suggestions = (): Node[] => [
    section('Detected'),
    option(DETECTED_TIMEZONE),
    section('Popular'),
    ...POPULAR_TIMEZONES.filter(timezone => timezone !== DETECTED_TIMEZONE).map(option),
  ];
  const results = (text: string): Node[] => {
    const matching = matchingPure(Intl.supportedValuesOf('timeZone'), text);
    if (matching.length > 0) return matching.map(option);
    return [element('div', { class: 'timezone-empty' }, 'No timezones found')];
  };
  const input = element('input', {
    type: 'text',
    placeholder: 'Search timezones...',
    on: { input: event => search.write(valueOf(event)) },
  });
  return element(
    'div',
    { class: 'timezone-dropdown' },
    element('div', { class: 'timezone-search' }, icon('search', 14), focused(input)),
    element(
      'div',
      { class: 'timezone-list' },
      region(
        () => search.read().trim(),
        text => (text === '' ? suggestions() : results(text))
      )
    )
  );
};

export const timezoneSelector = (
  value: State<string>,
  onChange: (timezone: string) => void
): HTMLElement => {
  const isOpen = new State(false);
  const close = (): void => isOpen.write(false);
  const select = (timezone: string): void => {
    onChange(timezone);
    close();
  };
  const container = element(
    'div',
    { class: 'timezone-selector' },
    element(
      'button',
      {
        type: 'button',
        class: 'timezone-trigger btn-secondary',
        on: { click: () => isOpen.change(isShown => !isShown) },
      },
      element('span', {}, () => labelPure(value.read())),
      icon('chevronDown', 16)
    ),
    show(
      () => isOpen.read(),
      () => {
        dismissOutside(container, close);
        return dropdown(value, select);
      }
    )
  );
  return container;
};
