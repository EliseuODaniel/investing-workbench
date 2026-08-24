import { CalendarRange } from 'lucide-react';
import WalkForwardFormPanel from './walkforward-workspace/WalkForwardFormPanel';
import WalkForwardJobsPanel from './walkforward-workspace/WalkForwardJobsPanel';
import WalkForwardSummaryPanel from './walkforward-workspace/WalkForwardSummaryPanel';
import WalkForwardWorkspaceHeader from './walkforward-workspace/WalkForwardWorkspaceHeader';
import { WalkForwardWorkspaceProps } from './walkforward-workspace/types';
import { useWalkForward } from '../hooks/useWalkForward';
import EmptyState from './ui/EmptyState';
import WorkspaceLayout from './ui/WorkspaceLayout';

export default function WalkForwardWorkspace({
  selectedConfigPath,
  defaultStrategies,
  onError,
}: WalkForwardWorkspaceProps) {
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
    runWalkForward,
    loadWalkForwardResults,
  } = useWalkForward(selectedConfigPath, defaultStrategies, onError);

  const activeResults = selectedResults ?? latestExecution;

  return (
    <WorkspaceLayout
      header={
        <WalkForwardWorkspaceHeader
          isLoadingExecutions={isLoadingExecutions}
          onRefresh={refreshExecutions}
        />
      }
      form={
        <>
          {!canSubmit && (
            <div className="mb-4 rounded-lg border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-800 dark:border-amber-800 dark:bg-amber-950/30 dark:text-amber-200">
              Selecione uma configuração na barra lateral antes de executar a validação walk-forward.
            </div>
          )}
          <WalkForwardFormPanel
            draft={draft}
            canSubmit={canSubmit}
            isExecuting={isExecuting}
            onUpdateDraft={updateDraft}
            onRun={runWalkForward}
          />
        </>
      }
      jobs={
        <WalkForwardJobsPanel
          executions={executions}
          selectedExecutionId={selectedExecutionId}
          onLoadExecution={(executionId) => {
            void loadWalkForwardResults(executionId);
          }}
        />
      }
      summary={
        activeResults ? (
          <WalkForwardSummaryPanel
            activeResults={activeResults}
            selectedManifest={selectedManifest}
            isLoadingSelected={isLoadingSelected}
          />
        ) : (
          <EmptyState
            icon={<CalendarRange className="h-8 w-8" />}
            title="Nenhuma validação para exibir"
            description="Configure as janelas e execute o walk-forward para ver o resumo aqui."
          />
        )
      }
    />
  );
}
