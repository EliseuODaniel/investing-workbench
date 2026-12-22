import {
  BarChart3,
  Briefcase,
  Compass,
  FlaskConical,
  Home,
  Landmark,
  Library,
  Scale,
  type LucideIcon,
} from 'lucide-react';
import { NavLink } from 'react-router-dom';
import clsx from 'clsx';
import { PRIMARY_SECTION_PATHS } from '../../app/navigation';
import type { PrimarySection } from '../../hooks/useAppShellState';

interface NavigationItem {
  id: PrimarySection;
  label: string;
  badge?: string | number;
}

interface AppNavigationProps {
  items: NavigationItem[];
}

const ICONS: Record<PrimarySection, LucideIcon> = {
  home: Home,
  investments: Scale,
  'fixed-income': Landmark,
  portfolios: Briefcase,
  catalog: Compass,
  simulate: BarChart3,
  results: Library,
  advanced: FlaskConical,
};

function NavigationLink({ item, mobile = false }: { item: NavigationItem; mobile?: boolean }) {
  const Icon = ICONS[item.id];
  return (
    <NavLink
      to={PRIMARY_SECTION_PATHS[item.id]}
      end={item.id === 'home'}
      className={({ isActive }) =>
        clsx(
          'relative flex min-h-11 items-center justify-center gap-2 rounded-xl font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500',
          mobile ? 'flex-col px-1 py-1.5 text-[11px]' : 'px-3 py-2 text-sm',
          isActive
            ? 'bg-gray-900 text-white dark:bg-gray-100 dark:text-gray-900'
            : 'text-gray-600 hover:bg-gray-100 hover:text-gray-950 dark:text-gray-300 dark:hover:bg-gray-800 dark:hover:text-white'
        )
      }
    >
      <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
      <span>{item.label}</span>
      {item.badge !== undefined && Number(item.badge) > 0 ? (
        <span
          className={clsx(
            'rounded-full px-1.5 py-0.5 text-[10px] leading-none',
            mobile
              ? 'absolute right-1 top-1 bg-gray-200 text-gray-700 dark:bg-gray-700 dark:text-gray-200'
              : 'ml-1 bg-gray-200 text-gray-700 dark:bg-gray-700 dark:text-gray-200'
          )}
          aria-label={`${item.badge} itens`}
        >
          {item.badge}
        </span>
      ) : null}
    </NavLink>
  );
}

export default function AppNavigation({ items }: AppNavigationProps) {
  return (
    <>
      <nav
        aria-label="Navegação principal"
        className="sticky top-3 z-30 mb-6 hidden rounded-2xl border border-gray-200/90 bg-white/90 p-1.5 shadow-sm backdrop-blur lg:flex dark:border-gray-800 dark:bg-gray-900/90"
      >
        {items.map((item) => (
          <NavigationLink key={item.id} item={item} />
        ))}
      </nav>

      <nav
        aria-label="Navegação principal móvel"
        className="fixed inset-x-2 bottom-2 z-50 grid grid-cols-5 rounded-2xl border border-gray-200 bg-white/95 p-1 shadow-xl backdrop-blur lg:hidden dark:border-gray-700 dark:bg-gray-900/95"
      >
        {items.map((item) => (
          <NavigationLink key={item.id} item={item} mobile />
        ))}
      </nav>
    </>
  );
}
