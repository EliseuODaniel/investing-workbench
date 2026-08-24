import {
  AlertTriangle,
  BrainCircuit,
  CalendarRange,
  Dices,
  FlaskConical,
  Loader2,
  Link2,
  RefreshCw,
} from 'lucide-react';
import { useResearchDrilldown } from '../hooks/useResearchDrilldown';
import { summarizeResearchAlignment } from '../lib/researchDrilldown';
import { formatCurrency, formatPercent } from '../lib/utils';
import Button from './ui/Button';
import EmptyState from './ui/EmptyState';

interface ResearchDrilldownPanelProps {
  onError: (message: string | null) => void;
}

export default function ResearchDrilldownPanel({
  onError,
}: ResearchDrilldownPanelProps) {
  const {
    latestOptimization,
    latestWalkForward,
    latestMonteCarlo,
    optimizationResults,
    walkForwardResults,
    monteCarloResults,
    isLoading,
    refresh,
  } = useResearchDrilldown(onError);

  const alignment = summarizeResearchAlignment(
    optimizationResults,
    walkForwardResults,
    monteCarloResults
  );
  const bestTrial = optimizationResults?.ranked_results[0] ?? null;
  const walkForwardSummary = walkForwardResults?.strategy_summaries[0] ?? null;
  const monteCarloSummary = monteCarloResults?.strategy_summaries[0] ?? null;

  if (
    !isLoading &&
    !latestOptimization &&
    !latestWalkForward &&
    !latestMonteCarlo
  ) {
    return (
      <EmptyState
        icon={<FlaskConical className="h-8 w-8" />}
        title="Nenhum experimento para analisar"
        description="Execute um backtest, otimização ou walk-forward para ver a análise detalhada aqui."
        action={
          <Button onClick={() => void refresh()} variant="secondary" size="sm">
            Atualizar
          </Button>
        }
      />
    );
  }

  return (
    <div className="card">
      <div className="flex items-start justify-between gap-4 mb-4">
        <div>
          <div className="flex items-center mb-2">
            <Link2 className="h-4 w-4 mr-2 text-violet-600 dark:text-violet-400" />
            <h3 className="text-sm font-semibold text-gray-900 dark:text-gray-100">
              Análise detalhada da pesquisa
            </h3>
          </div>
          <p className="text-sm text-gray-500 dark:text-gray-400">
            Compare a otimização de retorno com o comportamento fora da amostra e o risco extremo do Monte Carlo.
          </p>
        </div>
        <Button
          type="button"
          variant="secondary"
          size="sm"
          onClick={() => void refresh()}
          disabled={isLoading}
        >
          {isLoading ? (
            <Loader2 className="h-3 w-3 animate-spin" />
          ) : (
            <RefreshCw className="h-3 w-3" />
          )}
          Atualizar
        </Button>
      </div>

      <div className="grid grid-cols-1 xl:grid-cols-4 gap-4">
        <div className="rounded-lg border border-indigo-200 dark:border-indigo-900 p-4 bg-indigo-50/40 dark:bg-indigo-950/10">
          <div className="flex items-center text-xs font-semibold uppercase tracking-wide text-indigo-600 dark:text-indigo-400 mb-2">
            <BrainCircuit className="h-3 w-3 mr-1" />
            Melhor tentativa da otimização
          </div>
          {bestTrial ? (
            <div className="space-y-2 text-sm">
              <div className="font-medium text-gray-900 dark:text-gray-100">
                {bestTrial.strategy_name}
              </div>
              <div className="text-gray-600 dark:text-gray-300">
                Objetivo: {bestTrial.objective_value?.toFixed(3) ?? 'não disponível'}
              </div>
              <details className="text-xs text-gray-500 dark:text-gray-400"><summary className="cursor-pointer">Detalhes técnicos</summary><div className="mt-1 break-all font-mono">{latestOptimization?.optimization_id}</div></details>
            </div>
          ) : (
            <div className="text-sm text-gray-500 dark:text-gray-400">Nenhum resultado de otimização.</div>
          )}
        </div>

        <div className="rounded-lg border border-sky-200 dark:border-sky-900 p-4 bg-sky-50/40 dark:bg-sky-950/10">
          <div className="flex items-center text-xs font-semibold uppercase tracking-wide text-sky-600 dark:text-sky-400 mb-2">
            <CalendarRange className="h-3 w-3 mr-1" />
            Fora da amostra
          </div>
          {walkForwardSummary ? (
            <div className="space-y-2 text-sm">
              <div className="font-medium text-gray-900 dark:text-gray-100">
                {walkForwardSummary.strategy_name}
              </div>
              <div className="text-gray-600 dark:text-gray-300">
                Retorno médio de teste: {formatPercent(walkForwardSummary.avg_test_total_return)}
              </div>
              <div className="text-gray-600 dark:text-gray-300">
                Pior drawdown: {formatPercent(walkForwardSummary.worst_test_drawdown)}
              </div>
              <details className="text-xs text-gray-500 dark:text-gray-400"><summary className="cursor-pointer">Detalhes técnicos</summary><div className="mt-1 break-all font-mono">{latestWalkForward?.walkforward_id}</div></details>
            </div>
          ) : (
            <div className="text-sm text-gray-500 dark:text-gray-400">Nenhum resultado de walk-forward.</div>
          )}
        </div>

        <div className="rounded-lg border border-rose-200 dark:border-rose-900 p-4 bg-rose-50/40 dark:bg-rose-950/10">
          <div className="flex items-center text-xs font-semibold uppercase tracking-wide text-rose-600 dark:text-rose-400 mb-2">
            <Dices className="h-3 w-3 mr-1" />
            Risco extremo
          </div>
          {monteCarloSummary ? (
            <div className="space-y-2 text-sm">
              <div className="font-medium text-gray-900 dark:text-gray-100">
                {monteCarloSummary.strategy_name}
              </div>
              <div className="text-gray-600 dark:text-gray-300">
                Probabilidade de perda: {formatPercent(monteCarloSummary.loss_probability)}
              </div>
              <div className="text-gray-600 dark:text-gray-300">
                Pior patrimônio: {formatCurrency(monteCarloSummary.worst_final_equity)}
              </div>
              <details className="text-xs text-gray-500 dark:text-gray-400"><summary className="cursor-pointer">Detalhes técnicos</summary><div className="mt-1 break-all font-mono">{latestMonteCarlo?.montecarlo_id}</div></details>
            </div>
          ) : (
            <div className="text-sm text-gray-500 dark:text-gray-400">Nenhum resultado de Monte Carlo.</div>
          )}
        </div>

        <div className="rounded-lg border border-violet-200 dark:border-violet-900 p-4 bg-violet-50/40 dark:bg-violet-950/10">
          <div className="flex items-center text-xs font-semibold uppercase tracking-wide text-violet-600 dark:text-violet-400 mb-2">
            <AlertTriangle className="h-3 w-3 mr-1" />
            Alinhamento
          </div>
          <div className="space-y-2 text-sm">
            <div className="font-medium text-gray-900 dark:text-gray-100">
              {alignment.runLinkAligned ? 'Execuções alinhadas' : 'Execuções não alinhadas'}
            </div>
            <div className="text-gray-600 dark:text-gray-300">
              Retorno médio fora da amostra: {alignment.walkForwardAvgTestReturn !== null ? formatPercent(alignment.walkForwardAvgTestReturn) : 'não disponível'}
            </div>
            <div className="text-gray-600 dark:text-gray-300">
              Probabilidade de ruína: {alignment.monteCarloRuinProbability !== null ? formatPercent(alignment.monteCarloRuinProbability) : 'não disponível'}
            </div>
            <details className="text-xs text-gray-500 dark:text-gray-400"><summary className="cursor-pointer">Detalhes técnicos</summary><div className="mt-1 break-all font-mono">{alignment.bestRunId ?? 'sem execução vinculada'}</div></details>
          </div>
        </div>
      </div>
    </div>
  );
}
