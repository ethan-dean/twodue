import { State } from '../core/state';
import { accentColorsPure, isHexColorPure } from '../utils/colors';

type Theme = 'light' | 'dark';

const DEFAULT_ACCENT = '#4CAF50';
const DARK_QUERY = '(prefers-color-scheme: dark)';

const themePure = (stored: string | null, prefersDark: boolean): Theme => {
  if (stored === 'dark' || stored === 'light') return stored;
  return prefersDark ? 'dark' : 'light';
};

const currentTheme = (): Theme =>
  themePure(localStorage.getItem('theme'), window.matchMedia(DARK_QUERY).matches);

const applyAppearance = (theme: Theme, accentColor: string): void => {
  const root = document.documentElement;
  root.classList.toggle('dark-theme', theme === 'dark');
  root.classList.toggle('light-theme', theme === 'light');
  if (!isHexColorPure(accentColor)) return;
  const colors = accentColorsPure(accentColor, theme === 'dark');
  root.style.setProperty('--color-primary', colors.primary);
  root.style.setProperty('--color-primary-hover', colors.hover);
  root.style.setProperty('--color-primary-light', colors.light);
  root.style.setProperty('--header-rgb', colors.isLight ? '0, 0, 0' : '255, 255, 255');
  root.style.setProperty('--header-active', colors.isLight ? 'black' : colors.primary);
};

class ThemeStore {
  readonly theme = new State<Theme>(currentTheme());
  readonly accentColor = new State(localStorage.getItem('accentColor') ?? DEFAULT_ACCENT);

  start(): void {
    this.show();
    window.matchMedia(DARK_QUERY).addEventListener('change', () => {
      this.theme.write(currentTheme());
      this.show();
    });
  }

  toggle(): void {
    const next = this.theme.read() === 'light' ? 'dark' : 'light';
    localStorage.setItem('theme', next);
    this.theme.write(next);
    this.show();
  }

  setAccentColor(color: string | null): void {
    this.accentColor.write(color ?? DEFAULT_ACCENT);
    if (color) localStorage.setItem('accentColor', color);
    else localStorage.removeItem('accentColor');
    this.show();
  }

  private show(): void {
    applyAppearance(this.theme.read(), this.accentColor.read());
  }
}

export const theme = new ThemeStore();
