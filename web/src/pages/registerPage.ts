import { authField, authForm, newPasswordFields } from '../components/forms';
import { Submission } from '../components/submission';
import { element } from '../core/element';
import { region } from '../core/regions';
import { link } from '../core/router';
import { State } from '../core/state';
import { authApi } from '../services/authApi';
import { emailErrorPure, newPasswordErrorPure } from '../utils/validation';

const registerForm = (onRegistered: (message: string) => void): HTMLElement => {
  const submission = new Submission();
  const email = new State('');
  const password = new State('');
  const confirmation = new State('');
  const onSubmit = (): void => {
    const problem =
      emailErrorPure(email.read()) || newPasswordErrorPure(password.read(), confirmation.read());
    if (!submission.isAllowed(problem)) return;
    void submission.submit(async () => {
      const timezone = Intl.DateTimeFormat().resolvedOptions().timeZone;
      const response = await authApi.register(email.read(), password.read(), timezone);
      onRegistered(response.message);
    });
  };
  return authForm(
    {
      class: 'register-form',
      label: 'Create Account',
      busyLabel: 'Creating account...',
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
    }),
    newPasswordFields({
      label: 'Password',
      placeholder: 'Enter your password',
      confirmPlaceholder: 'Confirm your password',
      ...{ submission, password, confirmation },
    })
  );
};

const registered = (message: string): HTMLElement =>
  element(
    'div',
    { class: 'success-container' },
    element('div', { class: 'success-message', role: 'alert' }, message),
    element('p', {}, 'Please check your email inbox (and spam folder) for the verification link.'),
    link('/login', { class: 'btn-primary' }, 'Go to Login')
  );

export const registerPage = (): HTMLElement => {
  const message = new State('');
  const form = (): Node[] => [
    registerForm(text => message.write(text)),
    element(
      'div',
      { class: 'register-links' },
      element('p', {}, 'Already have an account? ', link('/login', {}, 'Sign in'))
    ),
  ];
  return element(
    'div',
    { class: 'register-page' },
    element(
      'div',
      { class: 'register-container' },
      element('h1', {}, 'Create Your Todue Account'),
      region(
        () => message.read(),
        text => (text ? registered(text) : form())
      )
    )
  );
};
