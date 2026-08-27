import { Activity, AlertTriangle, ChevronDown, DatabaseZap, FolderKanban } from 'lucide-react';
import DarkModeToggle from '../DarkModeToggle';
import { useSystemStatus } from '../../hooks/useSystemStatus';

function statusTone(isLoading: boolean, isDegraded: boolean, hasError: boolean): string {
  if (isLoading) return 'bg-gray-400';
  if (hasError || isDegraded) return 'bg-amber-500';
  return 'bg-emerald-600 dark:bg-emerald-400';
}

export default function AppHeader() {
  const { status, isLoading, isStale, error, refresh } = useSystemStatus();
  const warningCount = status?.warnings.length ?? 0;
  const activeJobs =
    (status?.job_counts.queued ?? 0) +
    (status?.job_counts.running ?? 0) +
    (status?.pairs_job_counts.queued ?? 0) +
    (status?.pairs_job_counts.running ?? 0);
  const hasError = error !== null;
  const isDegraded = status?.status === 'degraded' || isStale;
  const statusLabel = isLoading
    ? 'Verificando sistema'
    : hasError
      ? 'Sistema indisponível'
      : isDegraded
        ? 'Sistema com alertas'
        : 'Sistema pronto';

  return (
    <header className="mb-5 flex items-center justify-between gap-4">
      <div className="min-w-0">
        <div className="flex items-center gap-3">
          <div className="grid h-10 w-10 shrink-0 place-items-center rounded-xl bg-gray-900 text-sm font-bold text-white dark:bg-gray-100 dark:text-gray-900">
            IW
          </div>
          <div className="min-w-0">
            <h1 className="truncate text-xl font-semibold tracking-tight text-gray-950 dark:text-white sm:text-2xl">
              Investing Workbench
            </h1>
            <p className="hidden truncate text-sm text-gray-500 dark:text-gray-400 sm:block">
              Compare, simule e valide decisões com premissas explícitas.
            </p>
          </div>
        </div>
      </div>

      <div className="flex shrink-0 items-center gap-1">
        <details className="group relative">
          <summary
            className="flex h-11 cursor-pointer list-none items-center gap-2 rounded-xl px-3 text-sm font-medium text-gray-600 transition hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:text-gray-300 dark:hover:bg-gray-800"
            aria-label={`Estado do sistema: ${statusLabel}`}
          >
            <span
              className={`h-2.5 w-2.5 rounded-full ${statusTone(isLoading, isDegraded, hasError)}`}
              aria-hidden="true"
            />
            <span className="hidden sm:inline">{statusLabel}</span>
            <ChevronDown className="h-4 w-4 transition group-open:rotate-180" aria-hidden="true" />
          </summary>

          <div className="absolute right-0 z-50 mt-2 w-[min(22rem,calc(100vw-2rem))] rounded-2xl border border-gray-200 bg-white p-4 text-sm shadow-xl dark:border-gray-700 dark:bg-gray-900">
            <div className="flex items-start gap-3">
              {hasError || isDegraded ? (
                <AlertTriangle className="mt-0.5 h-5 w-5 shrink-0 text-amber-600 dark:text-amber-300" />
              ) : (
                <Activity className="mt-0.5 h-5 w-5 shrink-0 text-emerald-700 dark:text-emerald-300" />
              )}
              <div>
                <div className="font-semibold text-gray-950 dark:text-white">{statusLabel}</div>
                <p className="mt-1 text-xs leading-5 text-gray-500 dark:text-gray-400">
                  {error ?? 'Diagnóstico operacional. Ele não altera os resultados das análises.'}
                </p>
              </div>
            </div>

            {status ? (
              <div className="mt-4 grid grid-cols-2 gap-2 text-xs">
                <div className="rounded-xl bg-gray-50 p-3 dark:bg-gray-800">
                  <span className="flex items-center gap-1 text-gray-500 dark:text-gray-400">
                    <FolderKanban className="h-3.5 w-3.5" /> Configurações
                  </span>
                  <strong className="mt-1 block text-base">{status.config_count}</strong>
                </div>
                <div className="rounded-xl bg-gray-50 p-3 dark:bg-gray-800">
                  <span className="flex items-center gap-1 text-gray-500 dark:text-gray-400">
                    <DatabaseZap className="h-3.5 w-3.5" /> Bases
                  </span>
                  <strong className="mt-1 block text-base">{status.dataset_count}</strong>
                </div>
                <div className="rounded-xl bg-gray-50 p-3 dark:bg-gray-800">
                  <span className="text-gray-500 dark:text-gray-400">Tarefas ativas</span>
                  <strong className="mt-1 block text-base">{activeJobs}</strong>
                </div>
                <div className="rounded-xl bg-gray-50 p-3 dark:bg-gray-800">
                  <span className="text-gray-500 dark:text-gray-400">Avisos</span>
                  <strong className="mt-1 block text-base">{warningCount}</strong>
                </div>
              </div>
            ) : null}

            <button
              type="button"
              onClick={() => void refresh()}
              className="mt-4 min-h-10 w-full rounded-xl border border-gray-200 px-3 text-sm font-medium text-gray-700 hover:bg-gray-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
            >
              Atualizar diagnóstico
            </button>
          </div>
        </details>
        <DarkModeToggle />
      </div>
    </header>
  );
}
