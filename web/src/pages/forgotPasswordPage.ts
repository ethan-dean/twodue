import { authField, authForm } from '../components/forms';
import { Submission } from '../components/submission';
import { element } from '../core/element';
import { show } from '../core/regions';
import { link } from '../core/router';
import { State } from '../core/state';
import { authApi } from '../services/authApi';
import { emailErrorPure } from '../utils/validation';

const requestForm = (onRequested: () => void): Node[] => {
  const submission = new Submission();
  const email = new State('');
  const onSubmit = (): void => {
    if (!submission.isAllowed(emailErrorPure(email.read()))) return;
    void submission.submit(async () => {
      await authApi.requestPasswordReset(email.read());
      onRequested();
    });
  };
  return [
    element(
      'p',
      { class: 'instruction-text' },
      "Enter your email address and we'll send you a link to reset your password."
    ),
    authForm(
      {
        class: 'forgot-password-form',
        label: 'Send Reset Link',
        busyLabel: 'Sending...',
        submission,
        onSubmit,
      },
      authField({
        id: 'email',
        label: 'Email',
        type: 'email',
        placeholder: 'Enter your email',
        autocomplete: 'email',
        isFocused: true,
        submission,
        value: email,
      })
    ),
    element('div', { class: 'forgot-password-links' }, link('/login', {}, 'Back to Sign In')),
  ];
};

const requested = (): HTMLElement =>
  element(
    'div',
    { class: 'success-message' },
    element(
      'p',
      {},
      'If an account exists with that email address, you will receive a password reset link ' +
        'shortly.'
    ),
    element('p', {}, 'Please check your email and follow the instructions.'),
    link('/login', { class: 'btn-primary' }, 'Return to Sign In')
  );

export const forgotPasswordPage = (): HTMLElement => {
  const isRequested = new State(false);
  return element(
    'div',
    { class: 'forgot-password-page' },
    element(
      'div',
      { class: 'forgot-password-container' },
      element('h1', {}, 'Reset Your Password'),
      show(
        () => isRequested.read(),
        requested,
        () => requestForm(() => isRequested.write(true))
      )
    )
  );
};
