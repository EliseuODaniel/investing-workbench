import { useEffect, useMemo } from 'react';
import { AlertTriangle, CheckCircle2, ShieldAlert } from 'lucide-react';
import AssistantContextActions from './assistant/AssistantContextActions';
import { useAssistant } from './assistant/AssistantProvider';
import ResultsTabsPanel from './backtest-results/ResultsTabsPanel';
import { BacktestResultsWorkspaceProps } from './backtest-results/types';
import Badge, { type BadgeTone } from './ui/Badge';

function computeReadiness(
  backtestResponse: BacktestResultsWorkspaceProps['backtestResponse'],
  warnings: BacktestResultsWorkspaceProps['warnings']
): { label: string; detail: string; tone: BadgeTone } {
  const status = backtestResponse.run_quality?.status;
  if (status === 'legacy_invalid') {
    return {
      label: 'Legado / Inválido',
      detail: 'Execução anterior às garantias causais v2. Reexecute antes de tomar decisões.',
      tone: 'danger',
    };
  }
  if (warnings.length > 0 || status === 'warning') {
    return {
      label: 'Revisar Premissas',
      detail: `${warnings.length} alerta(s) metodológico(s) ou de liquidez detectado(s).`,
      tone: 'warning',
    };
  }
  return {
    label: 'Pronto para Pesquisa',
    detail: 'Execução causal next-open com custos de execução contabilizados.',
    tone: 'success',
  };
}

export default function BacktestResultsWorkspace({
  activeTab,
  backtestRequest,
  backtestResponse,
  exportContainerRef,
  isLoadingArtifacts,
  latestValidRunId,
  onCopyLink,
  onCopySummary,
  onDownloadCSV,
  onDownloadHTML,
  onDownloadPNG,
  onOpenLatestValidRun,
  onSaveProject,
  onSetActiveTab,
  onShareResults,
  onToggleAllBenchmarks,
  onToggleAllStrategies,
  onToggleBenchmarkVisibility,
  onToggleStrategyVisibility,
  runConfigSnapshot,
  runDataProfile,
  strategyNames,
  totalTradesCount,
  visibleBenchmarks,
  visibleStrategies,
  warnings,
}: BacktestResultsWorkspaceProps) {
  const { syncStudyContext } = useAssistant();
  const readiness = useMemo(
    () => computeReadiness(backtestResponse, warnings),
    [backtestResponse, warnings]
  );

  useEffect(() => {
    syncStudyContext({
      study_kind: 'backtest',
      study_id: backtestResponse.run_info?.run_id ?? null,
      surface_path: '/simular',
      title: `Backtest (${strategyNames.slice(0, 3).join(', ') || 'Estratégias'})`,
      asset_ids: strategyNames,
      date_range: {
        start: backtestResponse.data_info.start_date,
        end: backtestResponse.data_info.end_date,
      },
      metrics: {
        total_days: backtestResponse.data_info.total_days,
        total_trades: totalTradesCount,
        readiness: readiness.label,
      },
      warnings: warnings.map((item, idx) => ({
        code: item.type ?? `bt_warn_${idx}`,
        message: item.message,
      })),
    });
  }, [backtestResponse, readiness.label, strategyNames, syncStudyContext, totalTradesCount, warnings]);

  return (
    <div ref={exportContainerRef} className="space-y-5">
      {/* Research Readiness Badge Header */}
      <div className="iwb-surface flex flex-wrap items-center justify-between gap-3 rounded-2xl px-4 py-3">
        <div className="flex items-start gap-2.5">
          {readiness.tone === 'success' ? (
            <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" style={{ color: 'var(--success)' }} />
          ) : readiness.tone === 'warning' ? (
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" style={{ color: 'var(--warning)' }} />
          ) : (
            <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0" style={{ color: 'var(--danger)' }} />
          )}
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-xs font-semibold uppercase tracking-wider" style={{ color: 'var(--muted)' }}>
                Selo de Prontidão
              </span>
              <Badge tone={readiness.tone}>{readiness.label}</Badge>
            </div>
            <p className="mt-0.5 text-xs" style={{ color: 'var(--text-soft)' }}>
              {readiness.detail}
            </p>
          </div>
        </div>

        <AssistantContextActions
          subject={`Backtest ${strategyNames.join(', ')} (${totalTradesCount} operações)`}
          compact
        />
      </div>

      <ResultsTabsPanel
        activeTab={activeTab}
        backtestRequest={backtestRequest}
        backtestResponse={backtestResponse}
        isLoadingArtifacts={isLoadingArtifacts}
        latestValidRunId={latestValidRunId}
        onCopyLink={onCopyLink}
        onCopySummary={onCopySummary}
        onDownloadCSV={onDownloadCSV}
        onDownloadHTML={onDownloadHTML}
        onDownloadPNG={onDownloadPNG}
        onOpenLatestValidRun={onOpenLatestValidRun}
        onSaveProject={onSaveProject}
        onShareResults={onShareResults}
        onToggleAllBenchmarks={onToggleAllBenchmarks}
        onToggleAllStrategies={onToggleAllStrategies}
        onToggleBenchmarkVisibility={onToggleBenchmarkVisibility}
        onToggleStrategyVisibility={onToggleStrategyVisibility}
        runConfigSnapshot={runConfigSnapshot}
        runDataProfile={runDataProfile}
        strategyNames={strategyNames}
        totalTradesCount={totalTradesCount}
        visibleStrategies={visibleStrategies}
        visibleBenchmarks={visibleBenchmarks}
        warnings={warnings}
        onSetActiveTab={onSetActiveTab}
      />
    </div>
  );
}
