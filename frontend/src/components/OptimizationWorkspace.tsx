import { FlaskConical } from 'lucide-react';
import OptimizationFormPanel from './optimization-workspace/OptimizationFormPanel';
import OptimizationJobsPanel from './optimization-workspace/OptimizationJobsPanel';
import OptimizationPlanPreview from './optimization-workspace/OptimizationPlanPreview';
import OptimizationResultsPanel from './optimization-workspace/OptimizationResultsPanel';
import OptimizationWorkspaceHeader from './optimization-workspace/OptimizationWorkspaceHeader';
import { OptimizationWorkspaceProps } from './optimization-workspace/types';
import { useOptimizations } from '../hooks/useOptimizations';
import EmptyState from './ui/EmptyState';
import WorkspaceLayout from './ui/WorkspaceLayout';

export default function OptimizationWorkspace({
  selectedConfigPath,
  defaultStrategies,
  onError,
}: OptimizationWorkspaceProps) {
  const {
    draft,
    plan,
    latestExecution,
    optimizations,
    selectedOptimizationId,
    selectedManifest,
    selectedResults,
    isPlanning,
    isExecuting,
    isLoadingOptimizations,
    isLoadingSelected,
    canSubmit,
    updateDraft,
    previewPlan,
    runOptimization,
    refreshOptimizations,
    loadOptimizationResults,
  } = useOptimizations(selectedConfigPath, defaultStrategies, onError);

  const hasResults = Boolean(selectedResults ?? latestExecution ?? selectedManifest);

  return (
    <WorkspaceLayout
      header={
        <OptimizationWorkspaceHeader
          isLoadingOptimizations={isLoadingOptimizations}
          onRefresh={refreshOptimizations}
        />
      }
      form={
        <>
          {!canSubmit && (
            <div className="mb-4 rounded-lg border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-800 dark:border-amber-800 dark:bg-amber-950/30 dark:text-amber-200">
              Selecione uma configuração na barra lateral antes de montar o plano de otimização.
            </div>
          )}
          <OptimizationFormPanel
            draft={draft}
            canSubmit={canSubmit}
            isPlanning={isPlanning}
            isExecuting={isExecuting}
            onUpdateDraft={updateDraft}
            onPreviewPlan={previewPlan}
            onRunOptimization={runOptimization}
          />
        </>
      }
      jobs={
        <>
          <OptimizationPlanPreview plan={plan} />
          <OptimizationJobsPanel
            optimizations={optimizations}
            selectedOptimizationId={selectedOptimizationId}
            isLoadingOptimizations={isLoadingOptimizations}
            onLoadOptimization={(optimizationId) => {
              void loadOptimizationResults(optimizationId);
            }}
          />
        </>
      }
      summary={
        hasResults ? (
          <OptimizationResultsPanel
            latestExecution={latestExecution}
            selectedResults={selectedResults}
            selectedManifest={selectedManifest}
            isLoadingSelected={isLoadingSelected}
          />
        ) : (
          <EmptyState
            icon={<FlaskConical className="h-8 w-8" />}
            title="Nenhuma otimização para exibir"
            description="Configure os parâmetros e execute uma otimização para ver os resultados aqui."
          />
        )
      }
    />
  );
}
