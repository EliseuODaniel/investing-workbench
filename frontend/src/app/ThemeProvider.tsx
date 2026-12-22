import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react';

export type IwbTheme = 'graphite-dark' | 'soft-graphite-light' | 'porcelain-light';

export const THEME_OPTIONS: Array<{ id: IwbTheme; label: string; shortLabel: string; isDark: boolean }> = [
  { id: 'graphite-dark', label: 'Grafite Escuro', shortLabel: 'Grafite', isDark: true },
  { id: 'soft-graphite-light', label: 'Grafite Suave', shortLabel: 'Suave', isDark: false },
  { id: 'porcelain-light', label: 'Porcelana Clara', shortLabel: 'Porcelana', isDark: false },
];

const THEME_STORAGE_KEY = 'iwb.theme';
const THEME_META_COLOR: Record<IwbTheme, string> = {
  'graphite-dark': '#09090b',
  'soft-graphite-light': '#d5d9df',
  'porcelain-light': '#f5f5f7',
};

interface ThemeContextValue {
  theme: IwbTheme;
  isDark: boolean;
  setTheme: (theme: IwbTheme) => void;
  cycleTheme: () => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

function readInitialTheme(): IwbTheme {
  if (typeof window === 'undefined') {
    return 'graphite-dark';
  }
  const stored = window.localStorage.getItem(THEME_STORAGE_KEY);
  if (
    stored === 'graphite-dark' ||
    stored === 'soft-graphite-light' ||
    stored === 'porcelain-light'
  ) {
    return stored;
  }
  const legacyDark = window.localStorage.getItem('darkMode');
  if (legacyDark === 'false') {
    return 'soft-graphite-light';
  }
  return 'graphite-dark';
}

function applyThemeToDocument(theme: IwbTheme) {
  if (typeof document === 'undefined') return;
  const isDark = theme === 'graphite-dark';
  document.documentElement.dataset.theme = theme;
  document.documentElement.classList.toggle('dark', isDark);
  const meta = document.querySelector('meta[name="theme-color"]');
  if (meta) {
    meta.setAttribute('content', THEME_META_COLOR[theme]);
  }
}

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [theme, setThemeState] = useState<IwbTheme>(readInitialTheme);

  useEffect(() => {
    applyThemeToDocument(theme);
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, theme);
      window.localStorage.setItem('darkMode', String(theme === 'graphite-dark'));
    } catch {
      // Ignore storage failures in restricted browser environments.
    }
  }, [theme]);

  const setTheme = useCallback((next: IwbTheme) => {
    setThemeState(next);
  }, []);

  const cycleTheme = useCallback(() => {
    setThemeState((current) => {
      if (current === 'graphite-dark') return 'soft-graphite-light';
      if (current === 'soft-graphite-light') return 'porcelain-light';
      return 'graphite-dark';
    });
  }, []);

  const value = useMemo<ThemeContextValue>(
    () => ({
      theme,
      isDark: theme === 'graphite-dark',
      setTheme,
      cycleTheme,
    }),
    [theme, setTheme, cycleTheme]
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (ctx) {
    return ctx;
  }
  // Safe fallback for unit tests rendering isolated components without ThemeProvider
  const fallbackTheme = readInitialTheme();
  return {
    theme: fallbackTheme,
    isDark: fallbackTheme === 'graphite-dark',
    setTheme: (next: IwbTheme) => applyThemeToDocument(next),
    cycleTheme: () => {
      const next: IwbTheme =
        fallbackTheme === 'graphite-dark'
          ? 'soft-graphite-light'
          : fallbackTheme === 'soft-graphite-light'
            ? 'porcelain-light'
            : 'graphite-dark';
      applyThemeToDocument(next);
    },
  };
}
