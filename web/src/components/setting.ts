import { element, type Attributes, type Child, type Live } from '../core/element';
import { classesPure } from '../utils/classes';

interface Setting {
  label: string;
  value?: () => string;
  description?: string;
  isColumn?: boolean;
}

export const settingItem = (setting: Setting, ...children: Child[]): HTMLElement => {
  const { label, value, description, isColumn } = setting;
  return element(
    'div',
    { class: classesPure('setting-item', isColumn && 'setting-item-column') },
    element(
      'div',
      { class: 'setting-info' },
      element('span', { class: 'setting-label' }, label),
      value && element('span', { class: 'setting-value' }, value),
      description && element('span', { class: 'setting-description' }, description)
    ),
    ...children
  );
};

interface SettingButton {
  class?: string;
  title?: Live<string>;
  disabled?: Live<boolean>;
  onClick: () => void;
}

export const settingButton = (
  { onClick, ...button }: SettingButton,
  ...children: Child[]
): HTMLElement => {
  const attributes: Attributes = {
    class: 'btn-secondary',
    ...button,
    style: { display: 'flex', 'align-items': 'center', gap: '0.5rem' },
    on: { click: onClick },
  };
  return element('button', attributes, ...children);
};
