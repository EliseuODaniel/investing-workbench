import { useState, useMemo, useEffect } from 'react';
import { History, RefreshCw, Search } from 'lucide-react';
import { RunSummary } from '../types/api';
import Button from './ui/Button';

interface RunHistoryPanelProps {
  runs: RunSummary[];
  isLoading: boolean;
  onRefresh: () => void;
  onLoadRun: (runId: string) => void;
  selectedRunIds: string[];
  onToggleCompare: (runId: string) => void;
}

function getConfigFileName(configPath: string): string {
  if (!configPath) return 'Sem configuração';
  const parts = configPath.split(/[/\\]/);
  const last = parts[parts.length - 1];
  return last || configPath;
}

export default function RunHistoryPanel({
  runs,
  isLoading,
  onRefresh,
  onLoadRun,
  selectedRunIds,
  onToggleCompare,
}: RunHistoryPanelProps) {
  const [search, setSearch] = useState('');
  const [visibleCount, setVisibleCount] = useState(8);

  const filteredRuns = useMemo(() => {
    const term = search.trim().toLowerCase();
    if (!term) return runs;
    return runs.filter((run) => {
      const runIdMatch = run.run_id.toLowerCase().includes(term);
      const configMatch = run.config_path.toLowerCase().includes(term);
      const strategyMatch = run.strategy_names.some((name) =>
        name.toLowerCase().includes(term)
      );
      return runIdMatch || configMatch || strategyMatch;
    });
  }, [runs, search]);

  useEffect(() => {
    setVisibleCount(8);
  }, [search]);

  const visibleRuns = filteredRuns.slice(0, visibleCount);
  const hasMore = filteredRuns.length > visibleCount;

  return (
    <div className="card mt-6">
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center">
          <History className="h-4 w-4 mr-2" />
          <h3 className="text-sm font-semibold text-gray-900 dark:text-gray-100">
            Resultados recentes
          </h3>
        </div>
        <button
          type="button"
          onClick={onRefresh}
          className="text-xs px-2 py-1 rounded bg-gray-100 dark:bg-gray-700 hover:bg-gray-200 dark:hover:bg-gray-600 transition-colors"
          disabled={isLoading}
        >
          <RefreshCw className="h-3 w-3 inline mr-1" />
          Atualizar
        </button>
      </div>

      {runs.length > 0 && (
        <div className="relative mb-4">
          <Search className="absolute left-2.5 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-400" />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Buscar por config, run ou estratégia"
            aria-label="Buscar no histórico"
            className="form-input pl-8 text-sm w-full"
          />
        </div>
      )}

      {runs.length === 0 ? (
        <div className="text-sm text-gray-500 dark:text-gray-400">
          Nenhum resultado salvo ainda.
        </div>
      ) : filteredRuns.length === 0 ? (
        <div className="text-sm text-gray-500 dark:text-gray-400">
          Nenhum resultado encontrado para "{search}".
        </div>
      ) : (
        <div className="space-y-3">
          {visibleRuns.map((run) => {
            const configFileName = getConfigFileName(run.config_path);
            return (
              <div
                key={run.run_id}
                className="p-3 rounded-lg border border-gray-200 dark:border-gray-700 hover:bg-gray-50 dark:hover:bg-gray-800 transition-colors"
              >
                <button type="button" onClick={() => onLoadRun(run.run_id)} className="w-full text-left">
                  <div className="text-sm font-medium text-gray-900 dark:text-gray-100 truncate" title={run.config_path}>
                    {configFileName}
                  </div>
                  {run.config_path !== configFileName && (
                    <div className="text-xs text-gray-500 dark:text-gray-400 truncate" title={run.config_path}>
                      {run.config_path}
                    </div>
                  )}
                  <div className="mt-1 flex flex-wrap items-center gap-2">
                    {run.run_quality?.status === 'legacy_invalid' ? (
                      <span className="rounded-full border border-amber-500/40 bg-amber-500/10 px-2 py-0.5 text-xs font-medium text-amber-200">
                        Legado invalido
                      </span>
                    ) : null}
                  </div>
                  <div className="text-xs text-gray-500 dark:text-gray-400 mt-1">
                    {new Date(run.created_at).toLocaleString('pt-BR')}
                  </div>
                  {run.run_quality?.status === 'legacy_invalid' ? (
                    <div className="mt-2 rounded-lg border border-amber-500/30 bg-amber-500/10 px-2 py-2 text-xs text-amber-100">
                      {run.run_quality.message}
                    </div>
                  ) : null}
                  <div className="mt-2 flex flex-wrap gap-1">
                    {run.strategy_names.slice(0, 3).map((strategy) => (
                      <span
                        key={strategy}
                        className="px-2 py-1 rounded-full text-xs bg-blue-100 dark:bg-blue-900 text-blue-800 dark:text-blue-200"
                      >
                        {strategy}
                      </span>
                    ))}
                    {run.strategy_names.length > 3 && (
                      <span className="px-2 py-1 rounded-full text-xs bg-gray-100 dark:bg-gray-700 text-gray-600 dark:text-gray-300">
                        +{run.strategy_names.length - 3}
                      </span>
                    )}
                  </div>
                </button>
                <details className="mt-3 rounded border border-gray-200 dark:border-gray-700 bg-gray-50 dark:bg-gray-800/50 px-2 py-1.5">
                  <summary className="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300 select-none">
                    Detalhes técnicos
                  </summary>
                  <div className="mt-2 space-y-1 text-xs">
                    <div className="break-all">
                      <span className="font-medium text-gray-500 dark:text-gray-400">Run ID: </span>
                      <code className="font-mono text-gray-700 dark:text-gray-300">{run.run_id}</code>
                    </div>
                    <div className="break-all">
                      <span className="font-medium text-gray-500 dark:text-gray-400">Fingerprint: </span>
                      <code className="font-mono text-gray-700 dark:text-gray-300">{run.data_fingerprint}</code>
                    </div>
                    <div className="break-all">
                      <span className="font-medium text-gray-500 dark:text-gray-400">Config: </span>
                      <code className="font-mono text-gray-700 dark:text-gray-300">{run.config_path}</code>
                    </div>
                  </div>
                </details>
                {run.run_quality?.status === 'legacy_invalid' ? (
                  <div className="mt-3 text-xs text-amber-200">
                    Comparacao desativada para runs legados invalidados.
                  </div>
                ) : (
                  <button
                    type="button"
                    onClick={() => onToggleCompare(run.run_id)}
                    className={`mt-3 text-xs px-2 py-1 rounded transition-colors ${
                      selectedRunIds.includes(run.run_id)
                        ? 'bg-emerald-100 text-emerald-800 dark:bg-emerald-900 dark:text-emerald-200'
                        : 'bg-gray-100 text-gray-700 dark:bg-gray-700 dark:text-gray-200'
                    }`}
                  >
                    {selectedRunIds.includes(run.run_id) ? 'Selecionado para comparar' : 'Comparar'}
                  </button>
                )}
              </div>
            );
          })}
          {hasMore && (
            <Button
              variant="secondary"
              size="sm"
              onClick={() => setVisibleCount((c) => c + 8)}
              className="w-full"
              aria-label="Ver mais resultados"
            >
              Ver mais ({filteredRuns.length - visibleCount} restantes)
            </Button>
          )}
          <div className="text-xs text-gray-400 text-center">
            Mostrando {visibleRuns.length} de {filteredRuns.length} {filteredRuns.length === 1 ? 'resultado' : 'resultados'}
            {search ? ` · filtro: "${search}"` : ''}
          </div>
        </div>
      )}
    </div>
  );
}
