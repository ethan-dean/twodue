import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from 'react';
import { accentColorsPure, isHexColorPure } from '../utils/colors';

type Theme = 'light' | 'dark';

interface ThemeContextType {
  theme: Theme;
  toggleTheme: () => void;
  accentColor: string;
  setAccentColor: (color: string | null) => void;
}

const DEFAULT_ACCENT = '#4CAF50';
const DARK_QUERY = '(prefers-color-scheme: dark)';

const ThemeContext = createContext<ThemeContextType | undefined>(undefined);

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
};

export const ThemeProvider: React.FC<{ children: ReactNode }> = ({ children }) => {
  const [theme, setTheme] = useState<Theme>(currentTheme);
  const [accentColor, setAccent] = useState<string>(
    () => localStorage.getItem('accentColor') ?? DEFAULT_ACCENT
  );

  useEffect(() => applyAppearance(theme, accentColor), [theme, accentColor]);

  useEffect(() => {
    const query = window.matchMedia(DARK_QUERY);
    const onChange = (): void => setTheme(currentTheme());
    query.addEventListener('change', onChange);
    return () => query.removeEventListener('change', onChange);
  }, []);

  const toggleTheme = (): void => {
    const next: Theme = theme === 'light' ? 'dark' : 'light';
    localStorage.setItem('theme', next);
    setTheme(next);
  };

  const setAccentColor = useCallback((color: string | null): void => {
    setAccent(color ?? DEFAULT_ACCENT);
    if (color) localStorage.setItem('accentColor', color);
    else localStorage.removeItem('accentColor');
  }, []);

  const value: ThemeContextType = { theme, toggleTheme, accentColor, setAccentColor };

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
};

export const useTheme = (): ThemeContextType => {
  const context = useContext(ThemeContext);
  if (context === undefined) {
    throw new Error('useTheme must be used within a ThemeProvider');
  }
  return context;
};
