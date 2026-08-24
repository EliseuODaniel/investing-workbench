import { useMemo } from 'react';
import { CalendarRange } from 'lucide-react';
import InteractiveSeriesChart from '../charts/InteractiveSeriesChart';
import { buildWalkForwardTestChart } from '../../lib/advancedCharts';
import { formatPercent } from '../../lib/utils';
import { WalkForwardSummaryPanelProps } from './types';

export default function WalkForwardSummaryPanel({
  activeResults,
  selectedManifest,
  isLoadingSelected,
}: WalkForwardSummaryPanelProps) {
  const walkForwardChart = useMemo(
    () => buildWalkForwardTestChart(activeResults),
    [activeResults]
  );

  return (
    <div className="rounded-lg border border-gray-200 dark:border-gray-700 p-4">
      <div className="flex items-center mb-3">
        <CalendarRange className="h-4 w-4 mr-2 text-sky-600 dark:text-sky-400" />
        <h4 className="text-sm font-semibold text-gray-900 dark:text-gray-100">
          Resumo da validação
        </h4>
      </div>

      {!activeResults ? (
        <p className="text-sm text-gray-500 dark:text-gray-400">
          Execute ou selecione uma tarefa persistida para inspecionar as janelas de teste.
        </p>
      ) : (
        <div className="space-y-4">
          {walkForwardChart && (
            <InteractiveSeriesChart
              title="Retorno por janela de teste"
              description="Cada linha mostra como a estratégia performou nas janelas walk-forward. Clique na legenda para destacar uma curva."
              data={walkForwardChart.data}
              xKey="label"
              series={walkForwardChart.series}
              yTickFormatter={(value) => formatPercent(value)}
              tooltipValueFormatter={(value) => formatPercent(value)}
              emptyText="Sem resultados suficientes para gerar o gráfico walk-forward."
              heightClassName="h-[18rem]"
            />
          )}

          <div className="grid grid-cols-2 gap-3 text-sm">
            <div>
              <div className="text-gray-500 dark:text-gray-400">Janelas</div>
              <div className="font-medium text-gray-900 dark:text-gray-100">
                {activeResults.window_count}
              </div>
            </div>
            <div>
              <div className="text-gray-500 dark:text-gray-400">Treino/Teste</div>
              <div className="font-medium text-gray-900 dark:text-gray-100">
                {activeResults.train_window_days}/{activeResults.test_window_days}
              </div>
            </div>
          </div>

          {selectedManifest && (
            <details className="text-xs text-gray-500 dark:text-gray-400"><summary className="cursor-pointer font-medium">Detalhes técnicos</summary><div className="mt-1 break-all font-mono">{selectedManifest.walkforward_id}</div></details>
          )}

          {isLoadingSelected && (
            <div className="text-sm text-gray-500 dark:text-gray-400">
              Carregando resultados persistidos de walk-forward...
            </div>
          )}

          <div className="space-y-3">
            {activeResults.strategy_summaries.map((summary) => (
              <div
                key={summary.strategy_name}
                className="rounded-md bg-gray-50 dark:bg-gray-800 px-3 py-3"
              >
                <div className="text-sm font-medium text-gray-900 dark:text-gray-100">
                  {summary.strategy_name}
                </div>
                <div className="mt-2 grid grid-cols-2 gap-3 text-xs text-gray-600 dark:text-gray-300">
                  <div>Retorno médio de treino: {formatPercent(summary.avg_train_total_return)}</div>
                  <div>Retorno médio de teste: {formatPercent(summary.avg_test_total_return)}</div>
                  <div>Sharpe médio de teste: {summary.avg_test_sharpe_ratio.toFixed(2)}</div>
                  <div>Pior drawdown de teste: {formatPercent(summary.worst_test_drawdown)}</div>
                </div>
              </div>
            ))}
          </div>

          <div className="space-y-2">
            {activeResults.results.slice(0, 3).map((result, index) => (
              <div
                key={`${result.window_id}-${result.strategy_name}`}
                className="rounded-md border border-gray-200 dark:border-gray-700 px-3 py-2"
              >
                <div className="text-xs font-medium text-gray-700 dark:text-gray-300">
                  Janela {index + 1} · {result.strategy_name}
                </div>
                <div className="mt-1 text-xs text-gray-500 dark:text-gray-400">
                  Teste de {new Date(result.test_start).toLocaleDateString('pt-BR')} a{' '}
                  {new Date(result.test_end).toLocaleDateString('pt-BR')}
                </div>
                <div className="mt-1 text-xs text-gray-600 dark:text-gray-300">
                  Retorno {formatPercent(result.test_metrics.total_return)} · Sharpe{' '}
                  {result.test_metrics.sharpe_ratio.toFixed(2)}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
