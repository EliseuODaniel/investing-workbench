import { Activity, AlertTriangle, Search, Sparkles } from 'lucide-react';
import { DEPTH_MODE_OPTIONS, type DepthMode } from '../../app/navigation';
import { useSystemStatus } from '../../hooks/useSystemStatus';
import { useAssistant } from '../assistant/AssistantProvider';
import DarkModeToggle from '../DarkModeToggle';

interface AppTopbarProps {
  depthMode: DepthMode;
  onDepthModeChange: (mode: DepthMode) => void;
  onOpenCommandPalette: () => void;
}

export default function AppTopbar({
  depthMode,
  onDepthModeChange,
  onOpenCommandPalette,
}: AppTopbarProps) {
  const { status, isLoading, isStale, error } = useSystemStatus();
  const { dockMode, setDockMode } = useAssistant();

  const isDegraded = error !== null || status?.status === 'degraded' || isStale;
  const statusLabel = isLoading
    ? 'Verificando...'
    : isDegraded
      ? 'Dados com alerta'
      : 'Dados atualizados';

  return (
    <header
      className="iwb-glass sticky top-0 z-40 flex h-14 items-center justify-between gap-3 border-b px-4 lg:px-6"
    >
      {/* Left: Mobile Brand + Depth Mode Selector */}
      <div className="flex min-w-0 items-center gap-3">
        <div className="flex items-center gap-2 lg:hidden">
          <div
            className="grid h-8 w-8 shrink-0 place-items-center rounded-lg text-xs font-bold text-white"
            style={{ backgroundColor: 'var(--accent)' }}
          >
            IW
          </div>
          <span className="truncate text-sm font-semibold" style={{ color: 'var(--text)' }}>
            Investing Workbench
          </span>
        </div>

        <div
          role="group"
          aria-label="Modo de profundidade"
          className="hidden items-center rounded-xl p-0.5 sm:inline-flex"
          style={{ backgroundColor: 'var(--surface-2)', border: '1px solid var(--border)' }}
        >
          {DEPTH_MODE_OPTIONS.map((opt) => {
            const active = depthMode === opt.id;
            return (
              <button
                key={opt.id}
                type="button"
                aria-pressed={active}
                title={opt.description}
                onClick={() => onDepthModeChange(opt.id)}
                className="rounded-lg px-2.5 py-1 text-xs font-medium transition"
                style={
                  active
                    ? {
                        backgroundColor: 'var(--surface)',
                        color: 'var(--text)',
                        boxShadow: 'var(--shadow-sm)',
                      }
                    : { color: 'var(--muted)' }
                }
              >
                {opt.label}
              </button>
            );
          })}
        </div>
      </div>

      {/* Right: Command Palette, Freshness, Theme, Assistant */}
      <div className="flex shrink-0 items-center gap-1.5 sm:gap-2">
        <button
          type="button"
          onClick={onOpenCommandPalette}
          aria-label="Abrir busca rápida (Ctrl+K)"
          className="inline-flex h-9 items-center gap-2 rounded-xl px-2.5 text-xs font-medium transition hover:opacity-90 sm:px-3"
          style={{
            backgroundColor: 'var(--surface-2)',
            border: '1px solid var(--border)',
            color: 'var(--muted)',
          }}
        >
          <Search className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
          <span className="hidden md:inline">Buscar telas ou ativos...</span>
          <kbd
            className="hidden rounded px-1.5 py-0.5 font-mono text-[10px] sm:inline"
            style={{ backgroundColor: 'var(--surface)', color: 'var(--text-soft)' }}
          >
            Ctrl+K
          </kbd>
        </button>

        {/* Subtle Data Freshness Indicator */}
        <div
          className="hidden items-center gap-1.5 rounded-xl px-2.5 py-1.5 text-xs xl:flex"
          style={{ backgroundColor: 'var(--surface-2)', color: 'var(--text-soft)' }}
          title={error ?? 'Status operacional dos dados locais'}
        >
          {isDegraded ? (
            <AlertTriangle className="h-3.5 w-3.5" style={{ color: 'var(--warning)' }} />
          ) : (
            <Activity className="h-3.5 w-3.5" style={{ color: 'var(--success)' }} />
          )}
          <span>{statusLabel}</span>
        </div>

        <DarkModeToggle />

        <button
          type="button"
          onClick={() => setDockMode(dockMode === 'closed' ? 'docked' : 'closed')}
          aria-expanded={dockMode !== 'closed'}
          aria-label="Alternar Assistente IA (Ctrl+J)"
          className="inline-flex h-9 items-center gap-1.5 rounded-xl px-3 text-xs font-semibold text-white transition hover:opacity-90"
          style={{ backgroundColor: 'var(--accent)' }}
        >
          <Sparkles className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
          <span className="hidden sm:inline">Assistente</span>
        </button>
      </div>
    </header>
  );
}
