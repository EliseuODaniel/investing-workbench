import { useMemo } from 'react';
import { Loader2 } from 'lucide-react';
import InteractiveSeriesChart from '../charts/InteractiveSeriesChart';
import { buildOptimizationObjectiveChart } from '../../lib/advancedCharts';
import { formatPercent } from '../../lib/utils';
import { OptimizationResultsPanelProps } from './types';

export default function OptimizationResultsPanel({
  latestExecution,
  selectedResults,
  selectedManifest,
  isLoadingSelected,
}: OptimizationResultsPanelProps) {
  const results = selectedResults ?? latestExecution;
  const optimizationChart = useMemo(() => buildOptimizationObjectiveChart(results), [results]);
  const objectiveFormatter = useMemo(() => {
    const objective = results?.objective ?? '';
    return objective.includes('return') || objective.includes('drawdown')
      ? (value: number) => formatPercent(value)
      : (value: number) => value.toFixed(4);
  }, [results?.objective]);

  if (!results && !selectedManifest) {
    return null;
  }

  return (
    <div className="rounded-lg border border-gray-200 dark:border-gray-700 p-4">
      <div className="flex items-center justify-between mb-3">
        <h4 className="text-sm font-semibold text-gray-900 dark:text-gray-100">
          Resultados da otimização
        </h4>
        {isLoadingSelected && (
          <Loader2 className="h-4 w-4 animate-spin text-gray-500 dark:text-gray-400" />
        )}
      </div>

      {selectedManifest && (
        <details className="mb-3 text-xs text-gray-500 dark:text-gray-400">
          <summary className="cursor-pointer font-medium">Detalhes técnicos da otimização</summary>
          <div className="mt-1 break-all font-mono">{selectedManifest.optimization_id} | {selectedManifest.direction} {selectedManifest.objective}</div>
        </details>
      )}

      {results && (
        <div className="space-y-4">
          {optimizationChart && (
            <InteractiveSeriesChart
              title="Leitura visual dos melhores trials"
              description="Resumo gráfico dos melhores resultados da otimização. Clique na legenda para destacar uma série."
              data={optimizationChart.data}
              xKey="label"
              series={optimizationChart.series}
              yTickFormatter={objectiveFormatter}
              tooltipValueFormatter={(value) => objectiveFormatter(value)}
              emptyText="Sem tentativas completas para gerar o gráfico da otimização."
              heightClassName="h-[18rem]"
            />
          )}

          {results.ranked_results.slice(0, 5).map((result) => (
            <div key={result.trial_id} className="rounded-md bg-gray-50 dark:bg-gray-800 px-3 py-3">
              <div className="flex items-center justify-between gap-3">
                <div>
                  <div className="text-sm font-medium text-gray-900 dark:text-gray-100">
                    {result.strategy_name}
                  </div>
                </div>
                <div className="text-right">
                  <div className="text-xs text-gray-500 dark:text-gray-400">
                    {result.objective}
                  </div>
                  <div className="text-sm font-semibold text-emerald-600 dark:text-emerald-400">
                    {result.objective.includes('drawdown')
                      ? formatPercent(result.objective_value ?? 0)
                      : (result.objective_value ?? 0).toFixed(4)}
                  </div>
                </div>
              </div>
              <details className="mt-2 text-xs text-gray-600 dark:text-gray-300">
                <summary className="cursor-pointer font-medium">Detalhes técnicos</summary>
                {result.run_id ? <div className="mt-2 break-all font-mono">ID da execução: {result.run_id}</div> : null}
                <pre className="mt-2 whitespace-pre-wrap">{JSON.stringify(result.parameters, null, 2)}</pre>
              </details>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
