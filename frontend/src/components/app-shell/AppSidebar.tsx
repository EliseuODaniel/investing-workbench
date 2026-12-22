import { useEffect, useState } from 'react';
import {
  BarChart3,
  Briefcase,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Compass,
  DatabaseZap,
  FlaskConical,
  GitBranch,
  Home,
  Landmark,
  Library,
  Orbit,
  Scale,
  TrendingUp,
  type LucideIcon,
} from 'lucide-react';
import { NavLink } from 'react-router-dom';
import {
  PRIMARY_SECTION_PATHS,
  pathForAdvancedTool,
  type DepthMode,
} from '../../app/navigation';
import type { AdvancedTool, PrimarySection } from '../../hooks/useAppShellState';

interface SidebarItem {
  id: PrimarySection;
  label: string;
  shortLabel: string;
  icon: LucideIcon;
  badge?: number;
}

const N1_DECIDE: SidebarItem[] = [
  { id: 'home', label: 'Início', shortLabel: 'Início', icon: Home },
  { id: 'investments', label: 'Comparar', shortLabel: 'Comparar', icon: Scale },
  { id: 'fixed-income', label: 'Renda Fixa BR', shortLabel: 'Renda Fixa', icon: Landmark },
  { id: 'portfolios', label: 'Carteiras & Metas', shortLabel: 'Carteiras', icon: Briefcase },
];

const N2_EXPLORE: SidebarItem[] = [
  { id: 'catalog', label: 'Catálogo & Rankings', shortLabel: 'Catálogo', icon: Compass },
  { id: 'simulate', label: 'Simulador', shortLabel: 'Simular', icon: BarChart3 },
  { id: 'results', label: 'Histórico', shortLabel: 'Histórico', icon: Library },
];

const N3_LAB_ITEMS: Array<{ tool: AdvancedTool; label: string; icon: LucideIcon }> = [
  { tool: 'pairs', label: 'Pairs B3', icon: BarChart3 },
  { tool: 'optimization', label: 'Otimização DSR/PBO', icon: TrendingUp },
  { tool: 'walkforward', label: 'Walk-Forward', icon: GitBranch },
  { tool: 'montecarlo', label: 'Monte Carlo', icon: Orbit },
  { tool: 'product-data', label: 'Dados & COTAHIST', icon: DatabaseZap },
];

interface AppSidebarProps {
  collapsed: boolean;
  onToggleCollapse: () => void;
  depthMode: DepthMode;
  runsCount: number;
}

export default function AppSidebar({
  collapsed,
  onToggleCollapse,
  depthMode,
  runsCount,
}: AppSidebarProps) {
  const [labExpanded, setLabExpanded] = useState(depthMode === 'quant');

  useEffect(() => {
    if (depthMode === 'quant') {
      setLabExpanded(true);
    } else if (depthMode === 'investor') {
      setLabExpanded(false);
    }
  }, [depthMode]);

  return (
    <>
      {/* Desktop Collapsible Sidebar */}
      <aside
        aria-label="Navegação lateral"
        className="sticky top-0 hidden h-screen shrink-0 flex-col lg:flex"
        style={{
          width: collapsed ? 'var(--sidebar-collapsed)' : 'var(--sidebar-width)',
          backgroundColor: 'var(--bg-elevated)',
          borderRight: '1px solid var(--border)',
          transition: 'width 180ms var(--ease)',
        }}
      >
        {/* Brand */}
        <div
          className="flex h-14 items-center justify-between px-3"
          style={{ borderBottom: '1px solid var(--border)' }}
        >
          <div className="flex min-w-0 items-center gap-2.5">
            <div
              className="grid h-8 w-8 shrink-0 place-items-center rounded-lg text-xs font-bold text-white"
              style={{ backgroundColor: 'var(--accent)' }}
            >
              IW
            </div>
            {!collapsed ? (
              <div className="min-w-0">
                <div className="truncate text-sm font-semibold tracking-tight" style={{ color: 'var(--text)' }}>
                  Investing Workbench
                </div>
                <div className="truncate text-[10px] font-medium uppercase tracking-wider" style={{ color: 'var(--muted)' }}>
                  v2 · Quant &amp; BR
                </div>
              </div>
            ) : null}
          </div>

          <button
            type="button"
            onClick={onToggleCollapse}
            aria-label={collapsed ? 'Expandir barra lateral' : 'Recolher barra lateral'}
            title={collapsed ? 'Expandir barra lateral' : 'Recolher barra lateral'}
            className="grid h-7 w-7 shrink-0 place-items-center rounded-md transition hover:opacity-80"
            style={{ color: 'var(--muted)' }}
          >
            {collapsed ? <ChevronRight className="h-4 w-4" /> : <ChevronLeft className="h-4 w-4" />}
          </button>
        </div>

        {/* Navigation Groups */}
        <nav aria-label="Navegação principal" className="flex-1 space-y-5 overflow-y-auto px-2.5 py-4">
          {/* N1 Decidir */}
          <div>
            {!collapsed ? (
              <div
                className="mb-1.5 px-2.5 text-[10px] font-semibold uppercase tracking-[0.14em]"
                style={{ color: 'var(--muted)' }}
              >
                N1 · Decidir
              </div>
            ) : null}
            <ul className="space-y-1">
              {N1_DECIDE.map((item) => {
                const Icon = item.icon;
                return (
                  <li key={item.id}>
                    <NavLink
                      to={PRIMARY_SECTION_PATHS[item.id]}
                      end={item.id === 'home'}
                      title={collapsed ? item.label : undefined}
                      className="flex min-h-10 items-center gap-2.5 rounded-xl px-2.5 text-sm font-medium transition"
                      style={({ isActive }) =>
                        isActive
                          ? {
                              backgroundColor: 'var(--accent-soft)',
                              color: 'var(--accent)',
                            }
                          : { color: 'var(--text-soft)' }
                      }
                    >
                      <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
                      {!collapsed ? <span className="truncate">{item.label}</span> : null}
                    </NavLink>
                  </li>
                );
              })}
            </ul>
          </div>

          {/* N2 Explorar */}
          <div>
            {!collapsed ? (
              <div
                className="mb-1.5 px-2.5 text-[10px] font-semibold uppercase tracking-[0.14em]"
                style={{ color: 'var(--muted)' }}
              >
                N2 · Explorar
              </div>
            ) : null}
            <ul className="space-y-1">
              {N2_EXPLORE.map((item) => {
                const Icon = item.icon;
                const badgeCount = item.id === 'results' ? runsCount : 0;
                return (
                  <li key={item.id}>
                    <NavLink
                      to={PRIMARY_SECTION_PATHS[item.id]}
                      title={collapsed ? item.label : undefined}
                      className="flex min-h-10 items-center justify-between gap-2 rounded-xl px-2.5 text-sm font-medium transition"
                      style={({ isActive }) =>
                        isActive
                          ? {
                              backgroundColor: 'var(--accent-soft)',
                              color: 'var(--accent)',
                            }
                          : { color: 'var(--text-soft)' }
                      }
                    >
                      <span className="flex min-w-0 items-center gap-2.5">
                        <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
                        {!collapsed ? <span className="truncate">{item.label}</span> : null}
                      </span>
                      {!collapsed && badgeCount > 0 ? (
                        <span
                          className="kpi-value rounded-full px-1.5 py-0.5 text-[10px] font-semibold"
                          style={{ backgroundColor: 'var(--surface-2)', color: 'var(--muted)' }}
                        >
                          {badgeCount}
                        </span>
                      ) : null}
                    </NavLink>
                  </li>
                );
              })}
            </ul>
          </div>

          {/* N3 Laboratório Quant */}
          <div>
            {!collapsed ? (
              <button
                type="button"
                onClick={() => setLabExpanded((prev) => !prev)}
                aria-expanded={labExpanded}
                className="mb-1.5 flex w-full items-center justify-between px-2.5 text-[10px] font-semibold uppercase tracking-[0.14em]"
                style={{ color: 'var(--muted)' }}
              >
                <span>N3 · Laboratório Quant</span>
                <ChevronDown
                  className={`h-3.5 w-3.5 transition ${labExpanded ? 'rotate-180' : ''}`}
                />
              </button>
            ) : (
              <NavLink
                to={PRIMARY_SECTION_PATHS.advanced}
                title="Laboratório Quant"
                className="flex min-h-10 items-center justify-center rounded-xl px-2.5 text-sm font-medium"
                style={({ isActive }) =>
                  isActive
                    ? { backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }
                    : { color: 'var(--text-soft)' }
                }
              >
                <FlaskConical className="h-4 w-4 shrink-0" aria-hidden="true" />
              </NavLink>
            )}

            {!collapsed && labExpanded ? (
              <ul className="space-y-1">
                {N3_LAB_ITEMS.map((item) => {
                  const Icon = item.icon;
                  return (
                    <li key={item.tool}>
                      <NavLink
                        to={pathForAdvancedTool(item.tool)}
                        className="flex min-h-9 items-center gap-2.5 rounded-xl px-2.5 text-xs font-medium transition"
                        style={({ isActive }) =>
                          isActive
                            ? {
                                backgroundColor: 'var(--accent-soft)',
                                color: 'var(--accent)',
                              }
                            : { color: 'var(--text-soft)' }
                        }
                      >
                        <Icon className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
                        <span className="truncate">{item.label}</span>
                      </NavLink>
                    </li>
                  );
                })}
              </ul>
            ) : null}
          </div>
        </nav>
      </aside>

      {/* Fixed Mobile Bottom Navigation (390x844, >= 48px touch targets) */}
      <nav
        aria-label="Navegação principal móvel"
        className="iwb-glass fixed inset-x-2 bottom-2 z-50 grid grid-cols-5 rounded-2xl border p-1 shadow-xl lg:hidden"
      >
        {[
          N1_DECIDE[0],
          N1_DECIDE[1],
          N1_DECIDE[2],
          N1_DECIDE[3],
          N2_EXPLORE[1],
        ].map((item) => {
          const Icon = item.icon;
          return (
            <NavLink
              key={item.id}
              to={PRIMARY_SECTION_PATHS[item.id]}
              end={item.id === 'home'}
              className="flex min-h-12 flex-col items-center justify-center gap-1 rounded-xl px-1 py-1.5 text-[11px] font-medium transition"
              style={({ isActive }) =>
                isActive
                  ? {
                      backgroundColor: 'var(--accent-soft)',
                      color: 'var(--accent)',
                    }
                  : { color: 'var(--text-soft)' }
              }
            >
              <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
              <span className="truncate">{item.shortLabel}</span>
            </NavLink>
          );
        })}
      </nav>
    </>
  );
}
