import { drawing, element } from '../core/element';
import { valueOf } from '../core/events';
import { show } from '../core/regions';
import { icon } from '../icons/icon';
import { userApi } from '../services/userApi';
import { theme } from '../stores/theme';
import { classesPure } from '../utils/classes';

const SAVE_DELAY_MS = 500;
const DEFAULT_COLOR = '#4CAF50';
const PRESET_COLORS = [
  { hex: '#4CAF50', dark: '#81C784', label: 'Green' },
  { hex: '#2196F3', dark: '#64B5F6', label: 'Blue' },
  { hex: '#9C27B0', dark: '#CE93D8', label: 'Purple' },
  { hex: '#F44336', dark: '#EF9A9A', label: 'Red' },
  { hex: '#FF9800', dark: '#FFCC80', label: 'Orange' },
  { hex: '#009688', dark: '#80CBC4', label: 'Teal' },
  { hex: '#E91E63', dark: '#F48FB1', label: 'Pink' },
];
const RAINBOW = [
  ['0%', '#F44336'],
  ['17%', '#FF9800'],
  ['33%', '#FFEB3B'],
  ['50%', '#4CAF50'],
  ['67%', '#2196F3'],
  ['83%', '#9C27B0'],
  ['100%', '#F44336'],
];

let saveTimer = 0;

const select = (hex: string): void => {
  const color = hex === DEFAULT_COLOR ? null : hex;
  theme.setAccentColor(color);
  window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(() => {
    userApi.updateAccentColor(color).catch(console.error);
  }, SAVE_DELAY_MS);
};

const presetSwatch = ({ hex, dark, label }: (typeof PRESET_COLORS)[number]): HTMLElement => {
  const clip = `clip-${hex.slice(1)}`;
  const isSelected = (): boolean => theme.accentColor.read().toLowerCase() === hex.toLowerCase();
  const circle = { cx: 16, cy: 16, r: 15 };
  return element(
    'button',
    {
      type: 'button',
      class: () => classesPure('color-swatch', isSelected() && 'selected'),
      title: label,
      on: { click: () => select(hex) },
    },
    drawing(
      'svg',
      { viewBox: '0 0 32 32', width: 32, height: 32 },
      drawing('defs', {}, drawing('clipPath', { id: clip }, drawing('circle', circle))),
      drawing(
        'g',
        { 'clip-path': `url(#${clip})` },
        drawing('circle', { ...circle, fill: dark }),
        drawing('polygon', { points: '0,0 32,0 0,32', fill: hex })
      )
    ),
    show(isSelected, () =>
      element('span', { class: 'swatch-check' }, icon('check', 14, { thickness: 3, color: '#fff' }))
    )
  );
};

const rainbowRing = (isSelected: () => boolean): SVGSVGElement => {
  const circle = { cx: 18, cy: 18 };
  const color = (): string => theme.accentColor.read();
  return drawing(
    'svg',
    { viewBox: '0 0 36 36', width: 36, height: 36 },
    drawing(
      'defs',
      {},
      drawing(
        'linearGradient',
        { id: 'rainbow-ring', gradientTransform: 'rotate(0)' },
        RAINBOW.map(([offset, stop]) => drawing('stop', { offset, 'stop-color': stop }))
      ),
      drawing(
        'clipPath',
        { id: 'clip-custom-inner' },
        drawing('circle', { ...circle, r: () => (isSelected() ? 13.5 : 14.5) })
      )
    ),
    drawing('circle', { ...circle, r: 17, fill: 'url(#rainbow-ring)' }),
    drawing(
      'g',
      { 'clip-path': 'url(#clip-custom-inner)' },
      drawing('circle', { ...circle, r: 15, fill: 'var(--swatch-custom-bg, #ccc)' }),
      show(isSelected, () => drawing('polygon', { points: '0,0 36,0 0,36', fill: color }))
    )
  );
};

const customSwatch = (): HTMLElement => {
  const isSelected = (): boolean => {
    const selected = theme.accentColor.read().toLowerCase();
    return !PRESET_COLORS.some(color => color.hex.toLowerCase() === selected);
  };
  const input = element('input', {
    type: 'color',
    value: () => theme.accentColor.read(),
    style: {
      position: 'absolute',
      opacity: '0',
      width: '0',
      height: '0',
      'pointer-events': 'none',
    },
    on: { input: event => select(valueOf(event)) },
  });
  return element(
    'button',
    {
      type: 'button',
      class: () => classesPure('color-swatch custom-swatch', isSelected() && 'selected'),
      title: 'Custom color',
      on: { click: () => input.click() },
    },
    rainbowRing(isSelected),
    element('span', { class: 'swatch-plus' }, icon('plus', 16)),
    input
  );
};

export const accentColorPicker = (): HTMLElement =>
  element('div', { class: 'accent-color-picker' }, PRESET_COLORS.map(presetSwatch), customSwatch());
