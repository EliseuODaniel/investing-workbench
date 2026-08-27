import ResultsInterpretationPanel from '../ResultsInterpretationPanel';
import Tabs, { TabPanel } from '../ui/Tabs';
import ResultsDetailsTab from './ResultsDetailsTab';
import ResultsOverviewTab from './ResultsOverviewTab';
import ResultsSummaryHero from './ResultsSummaryHero';
import TradingHistoryTab from './TradingHistoryTab';
import { ResultsTabsPanelProps } from './types';

export default function ResultsTabsPanel({
  activeTab,
  backtestRequest,
  backtestResponse,
  isLoadingArtifacts,
  latestValidRunId,
  onCopyLink,
  onCopySummary,
  onDownloadCSV,
  onDownloadHTML,
  onDownloadPNG,
  onOpenLatestValidRun,
  onSaveProject,
  onShareResults,
  onToggleAllBenchmarks,
  onToggleAllStrategies,
  onToggleBenchmarkVisibility,
  onToggleStrategyVisibility,
  runConfigSnapshot,
  runDataProfile,
  strategyNames,
  totalTradesCount,
  visibleStrategies,
  visibleBenchmarks,
  warnings,
  onSetActiveTab,
}: ResultsTabsPanelProps) {
  const tabs = [
    { id: 'summary' as const, label: 'Resumo' },
    { id: 'charts' as const, label: 'Gráficos' },
    {
      id: 'trades' as const,
      label: 'Operações',
      badge: totalTradesCount > 0 ? totalTradesCount : undefined,
    },
    {
      id: 'details' as const,
      label: 'Detalhes',
      badge: backtestResponse.run_info?.run_id ? 'Execução' : undefined,
    },
  ];

  return (
    <div className="card">
      <div className="flex flex-col gap-3 border-b border-gray-200 pb-4 dark:border-gray-700">
        <div>
          <h3 className="text-lg font-semibold text-gray-900 dark:text-gray-100">
            Área de resultados
          </h3>
          <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
            Comece pelo resumo com a leitura guiada. Gráficos, operações e detalhes ficam um passo
            abaixo quando você quiser aprofundar.
          </p>
        </div>
        <Tabs
          id="backtest-results-tabs"
          tabs={tabs}
          activeTab={activeTab}
          onChange={onSetActiveTab}
          ariaLabel="Visualizações do resultado"
        />
      </div>

      {backtestResponse.run_quality?.status === 'legacy_invalid' ? (
        <div className="mt-6 rounded-xl border border-amber-500/30 bg-amber-500/10 p-4 text-amber-50">
          <div className="text-sm font-semibold tracking-wide text-amber-200">
            Execução legada invalidada
          </div>
          <p className="mt-2 text-sm leading-6 text-amber-100">
            {backtestResponse.run_quality.message}
          </p>
          <p className="mt-2 text-xs text-amber-200/90">
            Esta execução permanece acessível para auditoria, mas não deve ser usada para comparar
            estratégias atuais.
          </p>
          <div className="mt-4 flex flex-wrap gap-3">
            {latestValidRunId && onOpenLatestValidRun ? (
              <button
                type="button"
                onClick={onOpenLatestValidRun}
                className="rounded-lg bg-amber-300 px-3 py-2 text-sm font-medium text-slate-950 transition hover:bg-amber-200"
              >
                Abrir última execução válida
              </button>
            ) : null}
            <div className="self-center text-xs text-amber-200/90">
              {latestValidRunId ? (
                <details>
                  <summary className="cursor-pointer">Detalhes técnicos</summary>
                  <code>{latestValidRunId}</code>
                </details>
              ) : (
                'Nenhuma execução válida mais recente foi encontrada no histórico.'
              )}
            </div>
          </div>
        </div>
      ) : null}

      <div className="mt-6">
        <TabPanel tabsId="backtest-results-tabs" tabId="summary" activeTab={activeTab}>
          <div className="space-y-6">
            <ResultsInterpretationPanel results={backtestResponse.results} />
            <ResultsSummaryHero
              backtestRequest={backtestRequest}
              backtestResponse={backtestResponse}
              totalTradesCount={totalTradesCount}
            />
            <ResultsOverviewTab
              backtestResponse={backtestResponse}
              visibleStrategies={visibleStrategies}
              visibleBenchmarks={visibleBenchmarks}
              mode="summary"
            />
          </div>
        </TabPanel>
        <TabPanel tabsId="backtest-results-tabs" tabId="charts" activeTab={activeTab}>
          <ResultsOverviewTab
            backtestResponse={backtestResponse}
            visibleStrategies={visibleStrategies}
            visibleBenchmarks={visibleBenchmarks}
            mode="charts"
          />
        </TabPanel>
        <TabPanel tabsId="backtest-results-tabs" tabId="trades" activeTab={activeTab}>
          <TradingHistoryTab
            backtestResponse={backtestResponse}
            totalTradesCount={totalTradesCount}
          />
        </TabPanel>
        <TabPanel tabsId="backtest-results-tabs" tabId="details" activeTab={activeTab}>
          <ResultsDetailsTab
            backtestRequest={backtestRequest}
            backtestResponse={backtestResponse}
            isLoadingArtifacts={isLoadingArtifacts}
            onCopyLink={onCopyLink}
            onCopySummary={onCopySummary}
            onDownloadCSV={onDownloadCSV}
            onDownloadHTML={onDownloadHTML}
            onDownloadPNG={onDownloadPNG}
            onSaveProject={onSaveProject}
            onShareResults={onShareResults}
            onToggleAllBenchmarks={onToggleAllBenchmarks}
            onToggleAllStrategies={onToggleAllStrategies}
            onToggleBenchmarkVisibility={onToggleBenchmarkVisibility}
            onToggleStrategyVisibility={onToggleStrategyVisibility}
            runConfigSnapshot={runConfigSnapshot}
            runDataProfile={runDataProfile}
            strategyNames={strategyNames}
            visibleBenchmarks={visibleBenchmarks}
            visibleStrategies={visibleStrategies}
            warnings={warnings}
          />
        </TabPanel>
      </div>
    </div>
  );
}
