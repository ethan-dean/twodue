import { authForm, newPasswordFields } from '../components/forms';
import { Submission } from '../components/submission';
import { element } from '../core/element';
import { after } from '../core/events';
import { show } from '../core/regions';
import { link, navigate, searchParameter } from '../core/router';
import { State } from '../core/state';
import { authApi } from '../services/authApi';
import { newPasswordErrorPure } from '../utils/validation';

const REDIRECT_DELAY_MS = 2_000;

const resetForm = (token: string, onReset: () => void): Node[] => {
  const submission = new Submission();
  const password = new State('');
  const confirmation = new State('');
  const onSubmit = (): void => {
    const problem = newPasswordErrorPure(password.read(), confirmation.read());
    if (!submission.isAllowed(problem)) return;
    void submission.submit(async () => {
      await authApi.resetPassword(token, password.read());
      onReset();
    });
  };
  return [
    element('p', { class: 'instruction-text' }, 'Please enter your new password below.'),
    authForm(
      {
        class: 'reset-password-form',
        label: 'Reset Password',
        busyLabel: 'Resetting...',
        submission,
        onSubmit,
      },
      newPasswordFields({
        label: 'New Password',
        placeholder: 'Enter new password',
        confirmPlaceholder: 'Confirm new password',
        isFocused: true,
        ...{ submission, password, confirmation },
      })
    ),
    element('div', { class: 'reset-password-links' }, link('/login', {}, 'Back to Sign In')),
  ];
};

const resetSuccess = (): HTMLElement => {
  after(REDIRECT_DELAY_MS, () => navigate('/login'));
  return element(
    'div',
    { class: 'success-message' },
    element('p', {}, 'Your password has been reset successfully!'),
    element('p', {}, 'Redirecting to sign in...')
  );
};

const missingToken = (): Node[] => [
  element(
    'div',
    { class: 'error-message', role: 'alert' },
    'Invalid or missing reset token. Please request a new password reset.'
  ),
  link('/forgot-password', { class: 'btn-primary' }, 'Request New Reset Link'),
];

export const resetPasswordPage = (): HTMLElement => {
  const isReset = new State(false);
  const token = searchParameter('token');
  return element(
    'div',
    { class: 'reset-password-page' },
    element(
      'div',
      { class: 'reset-password-container' },
      element('h1', {}, 'Reset Your Password'),
      show(
        () => isReset.read(),
        resetSuccess,
        () => (token ? resetForm(token, () => isReset.write(true)) : missingToken())
      )
    )
  );
};
