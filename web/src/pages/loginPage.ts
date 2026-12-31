import { authField, authForm } from '../components/forms';
import { Submission } from '../components/submission';
import { element } from '../core/element';
import { link, navigate } from '../core/router';
import { State } from '../core/state';
import { session } from '../stores/session';
import { emailErrorPure } from '../utils/validation';

const loginForm = (): HTMLElement => {
  const submission = new Submission();
  const email = new State('');
  const password = new State('');
  const onSubmit = (): void => {
    const missing = password.read() ? '' : 'Password is required';
    if (!submission.isAllowed(emailErrorPure(email.read()) || missing)) return;
    void submission.submit(async () => {
      await session.login(email.read(), password.read());
      navigate('/app');
    });
  };
  return authForm(
    {
      class: 'login-form',
      label: 'Sign In',
      busyLabel: 'Signing in...',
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
    authField({
      id: 'password',
      label: 'Password',
      type: 'password',
      placeholder: 'Enter your password',
      autocomplete: 'current-password',
      submission,
      value: password,
    })
  );
};

export const loginPage = (): HTMLElement =>
  element(
    'div',
    { class: 'login-page' },
    element(
      'div',
      { class: 'login-container' },
      element('h1', {}, 'Sign In to Todue'),
      loginForm(),
      element(
        'div',
        { class: 'login-links' },
        link('/forgot-password', {}, 'Forgot password?'),
        element('p', {}, "Don't have an account? ", link('/register', {}, 'Sign up'))
      )
    )
  );
