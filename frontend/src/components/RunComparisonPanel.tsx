import { GitCompare, Loader2, X } from 'lucide-react';
import { ComparisonRun } from '../types/api';
import { summarizeComparisonRun } from '../lib/runComparison';
import { formatPercent } from '../lib/utils';

interface RunComparisonPanelProps {
  comparisonRuns: ComparisonRun[];
  isLoading: boolean;
  onClear: () => void;
}

function getConfigFileName(configPath: string): string {
  if (!configPath) return '—';
  const parts = configPath.split(/[/\\]/);
  return parts[parts.length - 1] || configPath;
}

export default function RunComparisonPanel({
  comparisonRuns,
  isLoading,
  onClear,
}: RunComparisonPanelProps) {
  if (!isLoading && comparisonRuns.length === 0) {
    return (
      <div className="card">
        <h3 className="text-sm font-semibold text-gray-900 dark:text-gray-100">
          Comparacao de resultados
        </h3>
        <p className="mt-2 text-sm text-gray-500 dark:text-gray-400">
          Selecione pelo menos dois resultados em "Recentes" para comparar retorno,
          drawdown, Sharpe e trades lado a lado.
        </p>
      </div>
    );
  }

  const summarizedRuns = comparisonRuns.map(summarizeComparisonRun);

  const hasComparisonTable = summarizedRuns.length >= 2;

  // Compute best values for highlight
  const bestReturn = hasComparisonTable ? Math.max(...summarizedRuns.map((r) => r.bestReturn)) : null;
  const bestSharpe = hasComparisonTable ? Math.max(...summarizedRuns.map((r) => r.bestSharpe)) : null;
  // max_drawdown is negative: higher (closest to 0) is better
  const bestDrawdown =
    hasComparisonTable ? Math.max(...summarizedRuns.map((r) => r.bestDrawdown)) : null;
  const bestTrades =
    hasComparisonTable ? Math.max(...summarizedRuns.map((r) => r.totalTrades)) : null;
  const bestStrategyCount =
    hasComparisonTable ? Math.max(...summarizedRuns.map((r) => r.strategyCount)) : null;

  const cellHighlight = 'bg-emerald-100 dark:bg-emerald-900/30 text-emerald-800 dark:text-emerald-200 font-semibold';

  return (
    <div className="card">
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center">
          <GitCompare className="h-4 w-4 mr-2" />
          <h3 className="text-sm font-semibold text-gray-900 dark:text-gray-100">
            Comparacao de resultados
          </h3>
        </div>
        <button
          type="button"
          onClick={onClear}
          className="text-xs px-2 py-1 rounded bg-gray-100 dark:bg-gray-700 hover:bg-gray-200 dark:hover:bg-gray-600 transition-colors"
        >
          <X className="h-3 w-3 inline mr-1" />
          Limpar
        </button>
      </div>

      {isLoading ? (
        <div className="text-sm text-gray-500 dark:text-gray-400 flex items-center">
          <Loader2 className="h-4 w-4 mr-2 animate-spin" />
          Carregando resultados selecionados...
        </div>
      ) : (
        <>
          {hasComparisonTable && (
            <div className="mb-6 overflow-x-auto">
              <table className="min-w-full divide-y divide-gray-200 dark:divide-gray-700 text-sm border border-gray-200 dark:border-gray-700 rounded-lg overflow-hidden">
                <thead className="bg-gray-50 dark:bg-gray-800">
                  <tr>
                    <th className="px-3 py-2 text-left text-xs font-semibold text-gray-500 dark:text-gray-400 uppercase tracking-wider">
                      Métrica
                    </th>
                    {summarizedRuns.map((run) => (
                      <th
                        key={run.runId}
                        className="px-3 py-2 text-left text-xs font-medium text-gray-700 dark:text-gray-200"
                        title={run.configPath}
                      >
                        <div className="truncate max-w-[140px]">{getConfigFileName(run.configPath)}</div>
                        <div className="text-[11px] font-mono font-normal text-gray-500 dark:text-gray-400 truncate max-w-[140px]">
                          {run.runId.slice(0, 8)}
                        </div>
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody className="bg-white dark:bg-gray-900 divide-y divide-gray-200 dark:divide-gray-700">
                  <tr>
                    <td className="px-3 py-2 font-medium text-gray-900 dark:text-gray-100">Retorno</td>
                    {summarizedRuns.map((run) => {
                      const isBest = run.bestReturn === bestReturn;
                      return (
                        <td
                          key={run.runId}
                          className={`px-3 py-2 whitespace-nowrap ${isBest ? cellHighlight : 'text-gray-700 dark:text-gray-300'}`}
                        >
                          {formatPercent(run.bestReturn)}
                        </td>
                      );
                    })}
                  </tr>
                  <tr>
                    <td className="px-3 py-2 font-medium text-gray-900 dark:text-gray-100">Sharpe</td>
                    {summarizedRuns.map((run) => {
                      const isBest = run.bestSharpe === bestSharpe;
                      return (
                        <td
                          key={run.runId}
                          className={`px-3 py-2 whitespace-nowrap ${isBest ? cellHighlight : 'text-gray-700 dark:text-gray-300'}`}
                        >
                          {run.bestSharpe.toFixed(2)}
                        </td>
                      );
                    })}
                  </tr>
                  <tr>
                    <td className="px-3 py-2 font-medium text-gray-900 dark:text-gray-100">Drawdown</td>
                    {summarizedRuns.map((run) => {
                      const isBest = run.bestDrawdown === bestDrawdown;
                      return (
                        <td
                          key={run.runId}
                          className={`px-3 py-2 whitespace-nowrap ${isBest ? cellHighlight : 'text-gray-700 dark:text-gray-300'}`}
                        >
                          {formatPercent(run.bestDrawdown)}
                        </td>
                      );
                    })}
                  </tr>
                  <tr>
                    <td className="px-3 py-2 font-medium text-gray-900 dark:text-gray-100">Trades</td>
                    {summarizedRuns.map((run) => {
                      const isBest = run.totalTrades === bestTrades;
                      return (
                        <td
                          key={run.runId}
                          className={`px-3 py-2 whitespace-nowrap ${isBest ? cellHighlight : 'text-gray-700 dark:text-gray-300'}`}
                        >
                          {run.totalTrades}
                        </td>
                      );
                    })}
                  </tr>
                  <tr>
                    <td className="px-3 py-2 font-medium text-gray-900 dark:text-gray-100">Estratégias</td>
                    {summarizedRuns.map((run) => {
                      const isBest = run.strategyCount === bestStrategyCount;
                      return (
                        <td
                          key={run.runId}
                          className={`px-3 py-2 whitespace-nowrap ${isBest ? cellHighlight : 'text-gray-700 dark:text-gray-300'}`}
                        >
                          {run.strategyCount}
                        </td>
                      );
                    })}
                  </tr>
                </tbody>
              </table>
              <div className="mt-2 text-xs text-gray-500 dark:text-gray-400">
                Destaque em verde indica o melhor valor da linha.
              </div>
            </div>
          )}

          <div className="grid grid-cols-1 xl:grid-cols-3 gap-4">
            {summarizedRuns.map((run) => (
              <div
                key={run.runId}
                className="rounded-lg border border-gray-200 dark:border-gray-700 p-4 bg-white dark:bg-gray-800"
              >
                <div className="text-xs font-mono text-gray-500 dark:text-gray-400 mb-2">
                  {run.runId}
                </div>
                <div className="text-sm font-medium text-gray-900 dark:text-gray-100">
                  {run.configPath}
                </div>
                <div className="text-xs text-gray-500 dark:text-gray-400 mt-1">
                  {new Date(run.createdAt).toLocaleString('pt-BR')}
                </div>

                <div className="mt-4 grid grid-cols-2 gap-3 text-sm">
                  <div>
                    <div className="text-gray-500 dark:text-gray-400">Melhor estrategia</div>
                    <div className="font-medium text-gray-900 dark:text-gray-100">
                      {run.bestStrategyName}
                    </div>
                  </div>
                  <div>
                    <div className="text-gray-500 dark:text-gray-400">Estrategias</div>
                    <div className="font-medium text-gray-900 dark:text-gray-100">
                      {run.strategyCount}
                    </div>
                  </div>
                  <div>
                    <div className="text-gray-500 dark:text-gray-400">Melhor retorno</div>
                    <div className="font-medium text-emerald-600 dark:text-emerald-400">
                      {formatPercent(run.bestReturn)}
                    </div>
                  </div>
                  <div>
                    <div className="text-gray-500 dark:text-gray-400">Sharpe</div>
                    <div className="font-medium text-gray-900 dark:text-gray-100">
                      {run.bestSharpe.toFixed(2)}
                    </div>
                  </div>
                  <div>
                    <div className="text-gray-500 dark:text-gray-400">Max DD</div>
                    <div className="font-medium text-amber-600 dark:text-amber-400">
                      {formatPercent(run.bestDrawdown)}
                    </div>
                  </div>
                  <div>
                    <div className="text-gray-500 dark:text-gray-400">Trades</div>
                    <div className="font-medium text-gray-900 dark:text-gray-100">
                      {run.totalTrades}
                    </div>
                  </div>
                </div>

                <div className="mt-4 text-xs text-gray-500 dark:text-gray-400">
                  Data: <span className="font-mono">{run.dataFingerprint.slice(0, 12)}</span>
                </div>
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
