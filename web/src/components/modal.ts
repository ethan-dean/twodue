import { element, focused, type Child } from '../core/element';
import { valueOf } from '../core/events';
import { region } from '../core/regions';
import { State } from '../core/state';
import { icon } from '../icons/icon';
import { classesPure } from '../utils/classes';
import { Submission } from './submission';

interface Modal {
  title: string | (() => string);
  class?: string;
  onClose: () => void;
}

export const modal = ({ title, onClose, ...rest }: Modal, ...children: Child[]): HTMLElement =>
  element(
    'div',
    { class: 'modal-overlay', on: { click: onClose } },
    element(
      'div',
      {
        class: classesPure('modal-content', rest.class),
        on: { click: event => event.stopPropagation() },
      },
      element(
        'div',
        { class: 'modal-header' },
        element('h2', {}, title),
        element(
          'button',
          { type: 'button', class: 'btn-close', on: { click: onClose } },
          icon('close', 20)
        )
      ),
      ...children
    )
  );

export const modalError = (submission: Submission): Node =>
  region(
    () => submission.error.read(),
    error => error && element('div', { class: 'error-message' }, error)
  );

export const cancelButton = (onClose: () => void): HTMLElement =>
  element('button', { type: 'button', class: 'btn-secondary', on: { click: onClose } }, 'Cancel');

export interface CreateText {
  title: string;
  label: string;
  placeholder: string;
  lengthMax: number;
}

export const createModal = (
  text: CreateText,
  onClose: () => void,
  onCreate: (name: string) => Promise<void>
): HTMLElement => {
  const name = new State('');
  const submission = new Submission();
  const submit = (event: SubmitEvent): void => {
    event.preventDefault();
    if (!name.read().trim()) return;
    void submission.submit(async () => {
      await onCreate(name.read().trim());
      onClose();
    });
  };
  const input = element('input', {
    id: 'create-name',
    type: 'text',
    placeholder: text.placeholder,
    maxlength: text.lengthMax,
    on: {
      input: event => name.write(valueOf(event)),
      keydown: event => event.key === 'Escape' && onClose(),
    },
  });
  const label = element('label', { for: 'create-name' }, text.label);
  const create = element(
    'button',
    {
      type: 'submit',
      class: 'btn-primary',
      disabled: () => submission.isSubmitting.read() || !name.read().trim(),
    },
    () => (submission.isSubmitting.read() ? 'Creating...' : 'Create')
  );
  const field = element('div', { class: 'form-group' }, label, focused(input));
  return modal(
    { title: text.title, onClose },
    element(
      'form',
      { on: { submit } },
      element('div', { class: 'modal-body' }, modalError(submission), field),
      element('div', { class: 'modal-footer' }, cancelButton(onClose), create)
    )
  );
};
