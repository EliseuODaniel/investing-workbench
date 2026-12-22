import { Contrast, Moon, Sun } from 'lucide-react';
import { THEME_OPTIONS, useTheme, type IwbTheme } from '../app/ThemeProvider';
import Button from './ui/Button';

const THEME_ICONS: Record<IwbTheme, typeof Moon> = {
  'graphite-dark': Moon,
  'soft-graphite-light': Contrast,
  'porcelain-light': Sun,
};

interface DarkModeToggleProps {
  compact?: boolean;
}

const DarkModeToggle = ({ compact = false }: DarkModeToggleProps) => {
  const { theme, cycleTheme } = useTheme();
  const current = THEME_OPTIONS.find((item) => item.id === theme) ?? THEME_OPTIONS[0];
  const Icon = THEME_ICONS[theme];

  return (
    <Button
      onClick={cycleTheme}
      variant="ghost"
      size="sm"
      className={compact ? 'h-10 w-10 px-0' : 'h-10 gap-2 px-3'}
      aria-label={`Alternar tema (atual: ${current.label})`}
      title={`Tema atual: ${current.label} — clique para alternar`}
    >
      <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
      {!compact ? <span className="hidden text-xs font-medium xl:inline">{current.shortLabel}</span> : null}
    </Button>
  );
};

export default DarkModeToggle;
