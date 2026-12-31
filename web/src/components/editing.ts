import { element, focused, type Child } from '../core/element';
import { Timer, valueOf } from '../core/events';
import { onLeave, State } from '../core/state';
import { icon } from '../icons/icon';

const CONFIRM_MS = 3_000;

export class InlineEdit {
  readonly isEditing = new State(false);
  private draft = '';
  private readonly value: () => string;
  private readonly save: (text: string) => void;

  constructor(value: () => string, save: (text: string) => void) {
    this.value = value;
    this.save = save;
    onLeave(() => this.cancel());
  }

  begin(): void {
    this.draft = this.value();
    this.isEditing.write(true);
  }

  cancel(): void {
    this.isEditing.write(false);
  }

  finish(): void {
    if (!this.isEditing.read()) return;
    this.isEditing.write(false);
    if (this.draft.trim() !== '' && this.draft !== this.value()) this.save(this.draft);
  }

  input(event: Event): void {
    this.draft = valueOf(event);
  }

  keydown(event: KeyboardEvent): void {
    if (event.key === 'Enter') this.finish();
    if (event.key === 'Escape') this.cancel();
  }

  initial(): string {
    return this.draft;
  }
}

export const editInput = (edit: InlineEdit, className: string): HTMLElement => {
  const input = element('input', {
    type: 'text',
    class: className,
    value: edit.initial(),
    on: {
      input: event => edit.input(event),
      focusin: () => input.select(),
      focusout: () => edit.finish(),
      keydown: event => edit.keydown(event),
      click: event => event.stopPropagation(),
    },
  });
  return focused(input);
};

export const editWithButtons = (
  edit: InlineEdit,
  className: string,
  iconSize: number
): HTMLElement =>
  element(
    'div',
    { class: className },
    focused(
      element('input', {
        type: 'text',
        value: edit.initial(),
        on: { input: event => edit.input(event), keydown: event => edit.keydown(event) },
      })
    ),
    element(
      'button',
      { class: 'btn-icon', on: { click: () => edit.finish() } },
      icon('check', iconSize)
    ),
    element(
      'button',
      { class: 'btn-icon', on: { click: () => edit.cancel() } },
      icon('close', iconSize)
    )
  );

export const add = async (
  input: HTMLInputElement,
  onAdd: (text: string) => Promise<void>
): Promise<void> => {
  const { value } = input;
  if (!value.trim()) return;
  input.value = '';
  try {
    await onAdd(value.trim());
  } catch (failure) {
    console.error('The change failed:', failure);
    if (input.value === '') input.value = value;
  }
};

export const inlineAdd = (
  placeholder: string,
  onAdd: (text: string) => Promise<void>
): HTMLElement => {
  const keydown = (event: KeyboardEvent): void => {
    if (event.key === 'Escape') input.value = '';
    if (event.key === 'Enter') void add(input, onAdd);
  };
  const input = element('input', {
    type: 'text',
    class: 'todo-add-input',
    placeholder,
    on: { keydown },
  });
  return element(
    'div',
    { class: 'todo-item inline-add-todo' },
    element('div', { class: 'todo-checkbox' }, element('div', { class: 'checkbox-placeholder' })),
    input,
    element('div', { class: 'todo-actions' })
  );
};

export const confirmButton = (
  className: string,
  title: string,
  action: () => void,
  child: Child
): HTMLElement => {
  const isConfirming = new State(false);
  const timer = new Timer();
  const press = (): void => {
    const isSure = isConfirming.read();
    isConfirming.write(!isSure);
    timer.stop();
    if (isSure) action();
    else timer.start(CONFIRM_MS, () => isConfirming.write(false));
  };
  return element(
    'button',
    {
      class: () => (isConfirming.read() ? `${className} confirm` : className),
      title: () => (isConfirming.read() ? 'Click again to confirm' : title),
      on: { click: press },
    },
    child
  );
};
