import { element } from '../core/element';
import { after } from '../core/events';
import { region } from '../core/regions';
import { link, navigate, searchParameter } from '../core/router';
import { State } from '../core/state';
import { errorMessagePure } from '../services/api';
import { authApi } from '../services/authApi';

const REDIRECT_DELAY_MS = 3_000;
const APP_LINK = 'todue://';
const IS_MOBILE = /iPhone|iPad|iPod|Android/i.test(navigator.userAgent);
const MISSING_TOKEN = 'Invalid verification link. No token provided.';
const VERIFIED = 'verified';
const VERIFYING = 'verifying';

const isAlreadyVerifiedPure = (message: string): boolean =>
  message.includes('already verified') || message.includes('already been used');

const verifying = (): HTMLElement =>
  element(
    'div',
    { class: 'verification-status' },
    element('p', {}, 'Verifying your email address...')
  );

const verified = (): HTMLElement => {
  if (IS_MOBILE) window.location.href = APP_LINK;
  else after(REDIRECT_DELAY_MS, () => navigate('/login'));
  return element(
    'div',
    { class: 'success-container' },
    element(
      'div',
      { class: 'success-message', role: 'alert' },
      'Your email has been verified successfully!'
    ),
    element('p', {}, IS_MOBILE ? 'Opening the Todue app...' : 'Redirecting to login page...'),
    link(
      '/login',
      { class: IS_MOBILE ? 'btn-secondary' : 'btn-primary' },
      IS_MOBILE ? 'Continue in browser instead' : 'Go to Login Now'
    )
  );
};

const failed = (message: string): HTMLElement =>
  element(
    'div',
    { class: 'error-container' },
    element('div', { class: 'error-message', role: 'alert' }, message),
    isAlreadyVerifiedPure(message)
      ? link('/login', { class: 'btn-primary' }, 'Go to Login')
      : element(
          'div',
          { class: 'verification-links' },
          link('/register', { class: 'btn-primary' }, 'Back to Register'),
          link('/login', { class: 'btn-secondary' }, 'Go to Login')
        )
  );

export const emailVerificationPage = (): HTMLElement => {
  const token = searchParameter('token');
  const status = new State(token ? VERIFYING : MISSING_TOKEN);
  if (token) {
    authApi
      .verifyEmail(token)
      .then(() => status.write(VERIFIED))
      .catch(failure => status.write(errorMessagePure(failure)));
  }
  return element(
    'div',
    { class: 'email-verification-page' },
    element(
      'div',
      { class: 'verification-container' },
      element('h1', {}, 'Email Verification'),
      region(
        () => status.read(),
        shown => {
          if (shown === VERIFYING) return verifying();
          return shown === VERIFIED ? verified() : failed(shown);
        }
      )
    )
  );
};
