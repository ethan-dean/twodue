import { element, focused, type Child } from '../core/element';
import { valueOf } from '../core/events';
import { show } from '../core/regions';
import { State } from '../core/state';
import { PASSWORD_REQUIREMENTS } from '../utils/validation';
import { alertOf } from './status';
import type { Submission } from './submission';
import '../styles/PasswordRequirements.css';

interface AuthField {
  id: string;
  label: string;
  type: 'email' | 'password';
  placeholder: string;
  autocomplete: string;
  isFocused?: boolean;
  submission: Submission;
  value: State<string>;
}

export const authField = (field: AuthField, ...children: Child[]): HTMLElement => {
  const { id, type, placeholder, autocomplete, submission, value } = field;
  const input = element('input', {
    ...{ id, type, placeholder, autocomplete },
    disabled: () => submission.isSubmitting.read(),
    on: { input: event => value.write(valueOf(event)) },
  });
  return element(
    'div',
    { class: 'form-group' },
    element('label', { for: id }, field.label),
    field.isFocused ? focused(input) : input,
    ...children
  );
};

interface AuthForm {
  class: string;
  label: string;
  busyLabel: string;
  submission: Submission;
  onSubmit: () => void;
}

export const authForm = (form: AuthForm, ...children: Child[]): HTMLElement => {
  const { submission, onSubmit } = form;
  const submit = (event: SubmitEvent): void => {
    event.preventDefault();
    onSubmit();
  };
  const isBusy = (): boolean => submission.isSubmitting.read();
  return element(
    'form',
    { class: form.class, on: { submit } },
    alertOf('error-message', () => submission.error.read()),
    ...children,
    element('button', { type: 'submit', class: 'btn-primary', disabled: isBusy }, () =>
      isBusy() ? form.busyLabel : form.label
    )
  );
};

const passwordRequirements = (password: () => string): HTMLElement =>
  element(
    'div',
    { class: 'password-requirements' },
    element('p', { class: 'requirements-title' }, 'Password must contain:'),
    element(
      'ul',
      { class: 'requirements-list' },
      PASSWORD_REQUIREMENTS.map(({ label, isMetPure }) => {
        const isMet = (): boolean => isMetPure(password());
        return element(
          'li',
          { class: () => `requirement-item ${isMet() ? 'met' : 'unmet'}` },
          element('span', { class: 'requirement-icon' }, () => (isMet() ? '✓' : '✗')),
          element('span', { class: 'requirement-text' }, label)
        );
      })
    )
  );

interface NewPassword {
  label: string;
  placeholder: string;
  confirmPlaceholder: string;
  isFocused?: boolean;
  submission: Submission;
  password: State<string>;
  confirmation: State<string>;
}

export const newPasswordFields = (fields: NewPassword): Child[] => {
  const { label, placeholder, isFocused, submission, password } = fields;
  const common = { type: 'password', autocomplete: 'new-password', submission } as const;
  return [
    authField(
      { ...common, id: 'password', label, placeholder, isFocused, value: password },
      show(
        () => password.read() !== '',
        () => passwordRequirements(() => password.read())
      )
    ),
    authField({
      ...common,
      id: 'confirmPassword',
      label: 'Confirm Password',
      placeholder: fields.confirmPlaceholder,
      value: fields.confirmation,
    }),
  ];
};
