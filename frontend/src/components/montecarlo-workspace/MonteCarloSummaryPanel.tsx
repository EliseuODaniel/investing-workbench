import { useMemo } from 'react';
import { AlertTriangle, ShieldAlert } from 'lucide-react';
import InteractiveSeriesChart from '../charts/InteractiveSeriesChart';
import { buildMonteCarloReturnChart } from '../../lib/advancedCharts';
import { formatCurrency, formatPercent } from '../../lib/utils';
import { MonteCarloSummaryPanelProps } from './types';

export default function MonteCarloSummaryPanel({
  activeResults,
  selectedManifest,
  isLoadingSelected,
}: MonteCarloSummaryPanelProps) {
  const monteCarloChart = useMemo(
    () => buildMonteCarloReturnChart(activeResults),
    [activeResults]
  );

  return (
    <div className="rounded-lg border border-gray-200 dark:border-gray-700 p-4">
      <div className="flex items-center mb-3">
        <ShieldAlert className="h-4 w-4 mr-2 text-rose-600 dark:text-rose-400" />
        <h4 className="text-sm font-semibold text-gray-900 dark:text-gray-100">
          Resumo de robustez
        </h4>
      </div>

      {!activeResults ? (
        <p className="text-sm text-gray-500 dark:text-gray-400">
          Execute ou selecione uma simulação de Monte Carlo para inspecionar cenários extremos.
        </p>
      ) : (
        <div className="space-y-4">
          {monteCarloChart && (
            <InteractiveSeriesChart
              title="Leitura visual da robustez"
              description="Compare o retorno real com a mediana e a faixa pessimista/otimista das simulações. Clique na legenda para destacar uma série."
              data={monteCarloChart.data}
              xKey="label"
              series={monteCarloChart.series}
              yTickFormatter={(value) => formatPercent(value)}
              tooltipValueFormatter={(value) => formatPercent(value)}
              emptyText="Sem dados suficientes para gerar o gráfico Monte Carlo."
              heightClassName="h-[18rem]"
            />
          )}

          <div className="grid grid-cols-2 gap-3 text-sm">
            <div>
              <div className="text-gray-500 dark:text-gray-400">Simulações</div>
              <div className="font-medium text-gray-900 dark:text-gray-100">
                {activeResults.simulation_count}
              </div>
            </div>
            <div>
              <div className="text-gray-500 dark:text-gray-400">Método</div>
              <div className="font-medium text-gray-900 dark:text-gray-100">
                {activeResults.method}
              </div>
            </div>
          </div>

          <details className="text-xs text-gray-500 dark:text-gray-400">
            <summary className="cursor-pointer font-medium">Detalhes técnicos</summary>
            <div className="mt-2 break-all font-mono">Execução de origem: {activeResults.source_run_id}</div>
          </details>

          {selectedManifest && selectedManifest.warnings.length > 0 && (
            <div className="rounded-md bg-amber-50 dark:bg-amber-950/30 px-3 py-2 text-xs text-amber-800 dark:text-amber-200">
              {selectedManifest.warnings.join(' | ')}
            </div>
          )}

          {isLoadingSelected && (
            <div className="text-sm text-gray-500 dark:text-gray-400">
              Carregando resultados persistidos de Monte Carlo...
            </div>
          )}

          <div className="space-y-3">
            {activeResults.strategy_summaries.map((summary) => (
              <div
                key={summary.strategy_name}
                className="rounded-md bg-gray-50 dark:bg-gray-800 px-3 py-3"
              >
                <div className="flex items-center justify-between gap-3">
                  <div className="text-sm font-medium text-gray-900 dark:text-gray-100">
                    {summary.strategy_name}
                  </div>
                  {summary.warnings.length > 0 && (
                    <AlertTriangle className="h-4 w-4 text-amber-500" />
                  )}
                </div>
                <div className="mt-2 grid grid-cols-2 gap-3 text-xs text-gray-600 dark:text-gray-300">
                  <div>Prob. de perda: {formatPercent(summary.loss_probability)}</div>
                  <div>Prob. de ruína: {formatPercent(summary.ruin_probability)}</div>
                  <div>Retorno mediano: {formatPercent(summary.median_total_return)}</div>
                  <div>Cauda de 95% do DD: {formatPercent(summary.percentile_95_max_drawdown)}</div>
                  <div>Pior patrimônio: {formatCurrency(summary.worst_final_equity)}</div>
                  <div>Melhor patrimônio: {formatCurrency(summary.best_final_equity)}</div>
                </div>
                {summary.warnings.length > 0 && (
                  <div className="mt-2 text-xs text-amber-700 dark:text-amber-300">
                    {summary.warnings.join(' | ')}
                  </div>
                )}
              </div>
            ))}
          </div>

          {activeResults.results[0] && (
            <div className="space-y-2">
              {activeResults.results[0].simulations.slice(0, 3).map((simulation) => (
                <div
                  key={simulation.simulation_number}
                  className="rounded-md border border-gray-200 dark:border-gray-700 px-3 py-2"
                >
                  <div className="text-xs font-medium text-gray-700 dark:text-gray-300">
                    Simulação {simulation.simulation_number}
                  </div>
                  <div className="mt-1 text-xs text-gray-600 dark:text-gray-300">
                    Final {formatCurrency(simulation.final_equity)} · Retorno{' '}
                    {formatPercent(simulation.total_return)} · Drawdown{' '}
                    {formatPercent(simulation.max_drawdown)}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
