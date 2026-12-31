import { element } from '../core/element';
import { region } from '../core/regions';
import { link } from '../core/router';
import { State } from '../core/state';
import { icon, type IconName } from '../icons/icon';
import { theme } from '../stores/theme';
import { classesPure } from '../utils/classes';

interface Feature {
  icon: IconName;
  title: string;
  description: string;
}

const FEATURES: readonly Feature[] = [
  {
    icon: 'calendarCheck',
    title: 'Day-to-Day Todos',
    description: 'Organize your tasks by date and stay on top of what matters today.',
  },
  {
    icon: 'bookmark',
    title: 'Later Lists',
    description: 'Save ideas and tasks for later in organized, custom lists.',
  },
  {
    icon: 'listChecks',
    title: 'Step-by-Step Routines',
    description: 'Build repeatable routines and follow them with guided execution.',
  },
  {
    icon: 'refresh',
    title: 'Real-time Sync',
    description: 'Changes sync instantly across all your devices.',
  },
  {
    icon: 'smartphone',
    title: 'Web, iOS & Android',
    description: 'Use Todue anywhere — your tasks are always with you.',
  },
  {
    icon: 'arrowRight',
    title: 'Auto Rollover',
    description: 'Unfinished todos automatically move to today so nothing slips through.',
  },
  {
    icon: 'repeat',
    title: 'Recurring Tasks',
    description: 'Set tasks to repeat daily, weekly, monthly, or on your own schedule.',
  },
  {
    icon: 'barChart',
    title: 'Routine Insights',
    description: 'Track streaks, completion times, and build better habits over time.',
  },
];

const WEB_TABS = [
  { label: 'Now', key: 'now' },
  { label: 'Later', key: 'later' },
  { label: 'Routines', key: 'routines' },
];

const MOBILE_SCREENSHOTS = [
  { name: 'now', label: 'Now view' },
  { name: 'later', label: 'Later Lists' },
  { name: 'laterdetail', label: 'Later List detail' },
  { name: 'routine', label: 'Routines' },
  { name: 'routinedetail', label: 'Routine detail' },
  { name: 'routineanalytics', label: 'Routine analytics' },
];

const eyebrow = (text: string): HTMLElement => element('p', { class: 'landing-eyebrow' }, text);

const heading = (text: string): HTMLElement =>
  element('h2', { class: 'landing-section-heading' }, text);

const actions = (): HTMLElement =>
  element(
    'div',
    { class: 'landing-cta' },
    link('/register', { class: 'landing-btn landing-btn-primary' }, 'Get Started'),
    link('/login', { class: 'landing-btn landing-btn-secondary' }, 'Sign In')
  );

const hero = (): HTMLElement =>
  element(
    'div',
    { class: 'landing-hero' },
    element('div', { class: 'landing-hero-glow' }),
    element('img', {
      src: '/icon.png',
      alt: 'Todue',
      class: () =>
        classesPure('landing-icon', theme.theme.read() === 'dark' && 'landing-icon--dark'),
    }),
    element('h1', { class: 'landing-title' }, 'Todue'),
    element('p', { class: 'landing-subtitle' }, 'The open-source, self-hosted todo app.'),
    element(
      'p',
      { class: 'landing-tagline' },
      'Own your data. Host it yourself. A simple, powerful task manager built for people who ' +
        'care about privacy and control.'
    ),
    actions(),
    element(
      'a',
      {
        href: 'https://github.com/ethan-dean/todue',
        target: '_blank',
        rel: 'noopener noreferrer',
        class: 'landing-github-link',
      },
      icon('github', 16),
      'View on GitHub'
    )
  );

const webSection = (): HTMLElement => {
  const active = new State(WEB_TABS[0]);
  const tab = (entry: (typeof WEB_TABS)[number]): HTMLElement =>
    element(
      'button',
      {
        class: () =>
          classesPure('landing-web-tab', active.read() === entry && 'landing-web-tab--active'),
        on: { click: () => active.write(entry) },
      },
      entry.label
    );
  return element(
    'div',
    { class: 'landing-web-section' },
    eyebrow('Powerful on the Web'),
    heading('Everything you need'),
    element('div', { class: 'landing-web-tabs' }, WEB_TABS.map(tab)),
    element(
      'div',
      { class: 'landing-web-featured' },
      region(
        () => `/screenshots/web-${active.read().key}-${theme.theme.read()}.png`,
        src =>
          element('img', {
            src,
            alt: `Todue — ${active.read().label}`,
            class: 'landing-web-featured-img',
          })
      )
    )
  );
};

const mobileSection = (): HTMLElement =>
  element(
    'div',
    { class: 'landing-mobile-section' },
    eyebrow('Native on Mobile'),
    heading('iOS & Android'),
    element(
      'div',
      { class: 'landing-mobile-strip' },
      MOBILE_SCREENSHOTS.map(({ name, label }, index) =>
        element(
          'div',
          {
            class: classesPure(
              'landing-phone-item',
              index % 2 === 1 && 'landing-phone-item--offset'
            ),
          },
          element('img', {
            src: () => `/screenshots/mobile-${name}-${theme.theme.read()}.png`,
            alt: `Todue — ${label} on mobile`,
            class: 'landing-phone-img',
          })
        )
      )
    )
  );

const featureSection = (): HTMLElement =>
  element(
    'div',
    { class: 'landing-features-section' },
    eyebrow('Feature-packed'),
    heading('Built for real use'),
    element(
      'div',
      { class: 'landing-features' },
      FEATURES.map(feature =>
        element(
          'div',
          { class: 'landing-feature-card' },
          element('div', { class: 'landing-feature-icon-wrap' }, icon(feature.icon, 22)),
          element('h3', { class: 'landing-feature-title' }, feature.title),
          element('p', { class: 'landing-feature-desc' }, feature.description)
        )
      )
    )
  );

export const landingPage = (): HTMLElement =>
  element(
    'div',
    { class: 'landing-page' },
    hero(),
    webSection(),
    mobileSection(),
    featureSection()
  );
