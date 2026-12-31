import { routinePrompts } from './components/prompts';
import { loading } from './components/status';
import { element, type Child } from './core/element';
import { region } from './core/regions';
import { navigate, path } from './core/router';
import { whenShown } from './core/state';
import { emailVerificationPage } from './pages/emailVerificationPage';
import { executionPage } from './pages/executionPage';
import { forgotPasswordPage } from './pages/forgotPasswordPage';
import { landingPage } from './pages/landingPage';
import { listsPage } from './pages/listsPage';
import { loginPage } from './pages/loginPage';
import { registerPage } from './pages/registerPage';
import { resetPasswordPage } from './pages/resetPasswordPage';
import { routinesPage } from './pages/routinesPage';
import { settingsPage } from './pages/settingsPage';
import { todosPage } from './pages/todosPage';
import { session } from './stores/session';

type Access = 'public' | 'landing' | 'protected';

interface Route {
  pattern: RegExp;
  access: Access;
  render: (parameter: string) => Child;
}

const ROUTES: readonly Route[] = [
  { pattern: /^\/$/, access: 'landing', render: landingPage },
  { pattern: /^\/login\/?$/i, access: 'public', render: loginPage },
  { pattern: /^\/register\/?$/i, access: 'public', render: registerPage },
  { pattern: /^\/forgot-password\/?$/i, access: 'public', render: forgotPasswordPage },
  { pattern: /^\/reset-password\/?$/i, access: 'public', render: resetPasswordPage },
  { pattern: /^\/verify-email\/?$/i, access: 'public', render: emailVerificationPage },
  { pattern: /^\/app\/?$/i, access: 'protected', render: todosPage },
  { pattern: /^\/later(?:\/[^/]+)?\/?$/i, access: 'protected', render: listsPage },
  { pattern: /^\/settings\/?$/i, access: 'protected', render: settingsPage },
  { pattern: /^\/routines(?:\/[^/]+)?\/?$/i, access: 'protected', render: routinesPage },
  {
    pattern: /^\/routines\/([^/]+)\/execute\/?$/i,
    access: 'protected',
    render: routineId => executionPage(Number(routineId)),
  },
];

const redirect = (target: string): null => {
  whenShown(() => navigate(target, true));
  return null;
};

const screenPure = (currentPath: string, isLoading: boolean, isSignedIn: boolean): string => {
  const index = ROUTES.findIndex(route => route.pattern.test(currentPath));
  if (index === -1) return 'redirect /';
  const { access, pattern } = ROUTES[index];
  if (access !== 'public' && isLoading) return 'loading';
  if (access === 'landing' && isSignedIn) return 'redirect /app';
  if (access === 'protected' && !isSignedIn) return 'redirect /';
  return `route ${index} ${pattern.exec(currentPath)?.[1] ?? ''}`;
};

const render = (screen: string): Child => {
  const [kind, target, parameter] = screen.split(' ');
  if (kind === 'loading') return loading();
  if (kind === 'redirect') return redirect(target);
  return ROUTES[Number(target)].render(parameter);
};

export const app = (): HTMLElement =>
  element(
    'div',
    { id: 'root' },
    routinePrompts(),
    region(() => screenPure(path(), session.isLoading.read(), session.isSignedIn()), render)
  );
