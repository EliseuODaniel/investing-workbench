import { Dices } from 'lucide-react';
import MonteCarloFormPanel from './montecarlo-workspace/MonteCarloFormPanel';
import MonteCarloJobsPanel from './montecarlo-workspace/MonteCarloJobsPanel';
import MonteCarloSummaryPanel from './montecarlo-workspace/MonteCarloSummaryPanel';
import MonteCarloWorkspaceHeader from './montecarlo-workspace/MonteCarloWorkspaceHeader';
import { MonteCarloWorkspaceProps } from './montecarlo-workspace/types';
import { useMonteCarlo } from '../hooks/useMonteCarlo';
import EmptyState from './ui/EmptyState';
import WorkspaceLayout from './ui/WorkspaceLayout';

export default function MonteCarloWorkspace({
  selectedConfigPath,
  currentRunId,
  defaultStrategies,
  onError,
}: MonteCarloWorkspaceProps) {
  const {
    draft,
    latestExecution,
    executions,
    selectedExecutionId,
    selectedManifest,
    selectedResults,
    isExecuting,
    isLoadingExecutions,
    isLoadingSelected,
    canSubmit,
    updateDraft,
    refreshExecutions,
    runMonteCarlo,
    loadMonteCarloResults,
  } = useMonteCarlo(selectedConfigPath, currentRunId, defaultStrategies, onError);

  const activeResults = selectedResults ?? latestExecution;

  return (
    <WorkspaceLayout
      header={
        <MonteCarloWorkspaceHeader
          isLoadingExecutions={isLoadingExecutions}
          onRefresh={refreshExecutions}
        />
      }
      form={
        <>
          {!canSubmit && (
            <div className="mb-4 rounded-lg border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-800 dark:border-amber-800 dark:bg-amber-950/30 dark:text-amber-200">
              Carregue uma execução persistida ou selecione uma configuração antes de rodar a análise Monte Carlo.
            </div>
          )}
          <MonteCarloFormPanel
            draft={draft}
            currentRunId={currentRunId}
            selectedConfigPath={selectedConfigPath}
            canSubmit={canSubmit}
            isExecuting={isExecuting}
            onUpdateDraft={updateDraft}
            onRun={runMonteCarlo}
          />
        </>
      }
      jobs={
        <MonteCarloJobsPanel
          executions={executions}
          selectedExecutionId={selectedExecutionId}
          onLoadExecution={(executionId) => {
            void loadMonteCarloResults(executionId);
          }}
        />
      }
      summary={
        activeResults ? (
          <MonteCarloSummaryPanel
            activeResults={activeResults}
            selectedManifest={selectedManifest}
            isLoadingSelected={isLoadingSelected}
          />
        ) : (
          <EmptyState
            icon={<Dices className="h-8 w-8" />}
            title="Nenhuma simulação para exibir"
            description="Configure os parâmetros e execute o Monte Carlo para ver o resumo de robustez aqui."
          />
        )
      }
    />
  );
}
