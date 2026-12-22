import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import AppSidebar from './components/app-shell/AppSidebar';
import AppTopbar from './components/app-shell/AppTopbar';
import CommandPalette from './components/app-shell/CommandPalette';
import ErrorBanner from './components/app-shell/ErrorBanner';
import HomeSection from './components/app-shell/HomeSection';
import AssistantDock from './components/assistant/AssistantDock';
import { useAssistant } from './components/assistant/AssistantProvider';
import LoadingSpinner from './components/LoadingSpinner';
import { useAppShellState } from './hooks/useAppShellState';
import { useBacktestJobs } from './hooks/useBacktestJobs';
import { useBacktestWorkspace } from './hooks/useBacktestWorkspace';
import { useConfigs } from './hooks/useConfigs';
import { useResearchWorkspaces } from './hooks/useResearchWorkspaces';
import { useRunComparison } from './hooks/useRunComparison';
import { useRunHistory } from './hooks/useRunHistory';
import { useRunPermalink } from './hooks/useRunPermalink';
import { loadRunAndNavigate } from './lib/appNavigation';

const AdvancedSection = lazy(() => import('./components/app-shell/AdvancedSection'));
const CatalogRankingsSection = lazy(() => import('./components/CatalogRankingsSection'));
const FixedIncomeWorkspace = lazy(() => import('./components/FixedIncomeWorkspace'));
const InvestmentsWorkspace = lazy(() => import('./components/InvestmentsWorkspace'));
const OperateSection = lazy(() => import('./components/app-shell/OperateSection'));
const PortfoliosGoalsSection = lazy(() => import('./components/PortfoliosGoalsSection'));
const ResultsSection = lazy(() => import('./components/app-shell/ResultsSection'));

function sectionFallback(message: string) {
  return (
    <div className="card">
      <LoadingSpinner message={message} />
    </div>
  );
}

function App() {
  const [error, setError] = useState<string | null>(null);
  const [commandOpen, setCommandOpen] = useState(false);
  const { dockMode } = useAssistant();

  const {
    configs,
    selectedConfig,
    backtestRequest,
    handleConfigChange,
    handleRequestChange,
  } = useConfigs(setError);
  const { runs, isLoadingRuns, refreshRuns, loadRunResponse, loadRunArtifacts } =
    useRunHistory(setError);
  const {
    selectedRunIds,
    comparisonRuns,
    isLoadingComparison,
    toggleRunSelection,
    clearComparison,
  } = useRunComparison(runs, setError);
  const {
    workspaces: savedResearchWorkspaces,
    isLoading: isLoadingResearchWorkspaces,
    refresh: refreshResearchWorkspaces,
  } = useResearchWorkspaces(setError);
  const appShell = useAppShellState({
    runsCount: runs.length,
    selectedRunCount: selectedRunIds.length,
    workspaceCount: savedResearchWorkspaces.length,
  });

  // Global Ctrl+K shortcut for Command Palette
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        setCommandOpen((prev) => !prev);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const loadRunFromPermalinkRef = useRef<(runId: string) => Promise<void>>(async () => undefined);

  const { updatePermalink, copyRunUrl, shareRunUrl } = useRunPermalink({
    isReady: !isLoadingRuns,
    onLoadRun: async (runId) => {
      await loadRunFromPermalinkRef.current(runId);
    },
    onError: setError,
  });
  const workspace = useBacktestWorkspace({
    backtestRequest,
    selectedConfig,
    refreshRuns,
    loadRunResponse,
    loadRunArtifacts,
    updatePermalink,
    copyRunUrl,
    shareRunUrl,
    onError: setError,
  });
  const backtestJobs = useBacktestJobs({
    backtestRequest,
    selectedConfig,
    onLoadCompletedRun: workspace.handleLoadRun,
    refreshRuns,
    onError: setError,
  });

  useEffect(() => {
    loadRunFromPermalinkRef.current = workspace.handleLoadRun;
  }, [workspace.handleLoadRun]);

  const handleLoadRunAndNavigate = useCallback(
    async (runId: string) => {
      await loadRunAndNavigate(runId, workspace.handleLoadRun, appShell.setPrimarySection);
    },
    [workspace, appShell]
  );

  const defaultStrategies = backtestRequest.strategies ?? selectedConfig?.strategies ?? [];
  const latestValidRunId =
    runs.find((run) => run.run_quality?.status !== 'legacy_invalid')?.run_id ?? null;
  const isBacktestBusy =
    workspace.appState === 'loading' ||
    backtestJobs.isSubmittingJob ||
    backtestJobs.isActiveJobRunning;

  return (
    <div
      className="flex min-h-screen"
      style={{ backgroundColor: 'var(--bg)', color: 'var(--text)' }}
    >
      <a
        href="#conteudo-principal"
        className="fixed left-4 top-2 z-[100] -translate-y-20 rounded-md px-4 py-3 text-sm font-semibold text-white shadow-lg transition-transform focus:translate-y-0"
        style={{ backgroundColor: 'var(--accent)' }}
      >
        Pular para o conteúdo
      </a>

      <AppSidebar
        collapsed={appShell.sidebarCollapsed}
        onToggleCollapse={appShell.toggleSidebarCollapsed}
        depthMode={appShell.depthMode}
        runsCount={runs.length}
      />

      <div className="flex min-w-0 flex-1">
        <div
          className={
            dockMode === 'expanded'
              ? 'hidden min-w-0 flex-1 flex-col'
              : 'flex min-w-0 flex-1 flex-col'
          }
        >
          <AppTopbar
            depthMode={appShell.depthMode}
            onDepthModeChange={appShell.setDepthMode}
            onOpenCommandPalette={() => setCommandOpen(true)}
          />

        <main
          id="conteudo-principal"
          tabIndex={-1}
          className="mx-auto w-full max-w-[1440px] flex-1 px-4 pb-28 pt-6 outline-none sm:px-6 lg:pb-12"
        >
          {appShell.primarySection !== 'simulate' && error ? (
            <ErrorBanner error={error} dimmed />
          ) : null}

          {appShell.primarySection === 'home' && (
            <HomeSection
              runsCount={runs.length}
              workspaceCount={savedResearchWorkspaces.length}
              onOpenInvestments={() => appShell.setPrimarySection('investments')}
              onOpenFixedIncome={() => appShell.setPrimarySection('fixed-income')}
              onOpenPortfolios={() => appShell.setPrimarySection('portfolios')}
              onStartSimulation={() => appShell.setPrimarySection('simulate')}
              onOpenResults={() => appShell.setPrimarySection('results')}
              onOpenAdvanced={() => appShell.setPrimarySection('advanced')}
            />
          )}

          {appShell.primarySection === 'investments' && (
            <Suspense fallback={sectionFallback('Carregando comparador de investimentos...')}>
              <InvestmentsWorkspace onError={setError} />
            </Suspense>
          )}

          {appShell.primarySection === 'fixed-income' && (
            <Suspense fallback={sectionFallback('Carregando Renda Fixa BR...')}>
              <FixedIncomeWorkspace />
            </Suspense>
          )}

          {appShell.primarySection === 'portfolios' && (
            <Suspense fallback={sectionFallback('Carregando Carteiras & Metas...')}>
              <PortfoliosGoalsSection
                onError={setError}
                onOpenCompare={() => appShell.setPrimarySection('investments')}
              />
            </Suspense>
          )}

          {appShell.primarySection === 'catalog' && (
            <Suspense fallback={sectionFallback('Carregando Catálogo & Rankings...')}>
              <CatalogRankingsSection
                onOpenCompare={() => appShell.setPrimarySection('investments')}
                onOpenFixedIncome={() => appShell.setPrimarySection('fixed-income')}
              />
            </Suspense>
          )}

          {appShell.primarySection === 'simulate' && (
            <Suspense fallback={sectionFallback('Carregando simulador...')}>
              <OperateSection
                simulateTabs={appShell.simulateTabs}
                simulateTab={appShell.simulateTab}
                onSimulateTabChange={(tab) =>
                  appShell.setSimulateTab(tab as typeof appShell.simulateTab)
                }
                backtestFormProps={{
                  configs,
                  selectedConfig,
                  backtestRequest,
                  onConfigChange: handleConfigChange,
                  onRequestChange: handleRequestChange,
                  onRunBacktest: backtestJobs.startJob,
                  isLoading: isBacktestBusy,
                }}
                datasetManagerProps={{
                  currentCachePath: backtestRequest.cache_path,
                  onApplyDataset: (dataset) => {
                    handleRequestChange({
                      cache_path: dataset.path,
                      data_source: dataset.name,
                    });
                    setError(null);
                  },
                  onError: setError,
                }}
                jobsPanelProps={{
                  jobs: backtestJobs.jobs,
                  activeJob: backtestJobs.activeJob,
                  isLoadingJobs: backtestJobs.isLoadingJobs,
                  isCancellingJob: backtestJobs.isCancellingJob,
                  onOpenJob: backtestJobs.openJob,
                  onResumeJob: backtestJobs.resumeJob,
                  onCancelActiveJob: backtestJobs.cancelActiveJob,
                  onRefreshJobs: backtestJobs.refreshJobs,
                }}
                resultsWorkspaceProps={
                  workspace.backtestResponse
                    ? {
                        activeTab: workspace.activeTab,
                        backtestRequest,
                        backtestResponse: workspace.backtestResponse,
                        exportContainerRef: workspace.exportContainerRef,
                        isLoadingArtifacts: workspace.isLoadingArtifacts,
                        latestValidRunId,
                        onCopyLink: workspace.actions.copyRunLink,
                        onCopySummary: workspace.actions.copySummary,
                        onDownloadCSV: workspace.actions.downloadCSV,
                        onDownloadHTML: workspace.actions.downloadHTML,
                        onDownloadPNG: workspace.actions.downloadPNG,
                        onOpenLatestValidRun: latestValidRunId
                          ? () => workspace.handleLoadRun(latestValidRunId)
                          : undefined,
                        onSaveProject: workspace.actions.saveProjectBundle,
                        onSetActiveTab: workspace.setActiveTab,
                        onShareResults: workspace.actions.shareResults,
                        onToggleAllBenchmarks: workspace.visibility.toggleAllBenchmarks,
                        onToggleAllStrategies: workspace.visibility.toggleAllStrategies,
                        onToggleBenchmarkVisibility: workspace.visibility.toggleBenchmarkVisibility,
                        onToggleStrategyVisibility: workspace.visibility.toggleStrategyVisibility,
                        runConfigSnapshot: workspace.runConfigSnapshot,
                        runDataProfile: workspace.runDataProfile,
                        strategyNames: workspace.strategyNames,
                        totalTradesCount: workspace.totalTradesCount,
                        visibleBenchmarks: workspace.visibleBenchmarks,
                        visibleStrategies: workspace.visibleStrategies,
                        warnings: workspace.warnings,
                      }
                    : null
                }
                isBacktestBusy={isBacktestBusy}
                loadingMessage={
                  backtestJobs.activeJob?.progress.message || 'Executando análise de backtest...'
                }
                workspaceState={workspace.appState}
                error={error}
              />
            </Suspense>
          )}

          {appShell.primarySection === 'results' && (
            <Suspense fallback={sectionFallback('Carregando resultados...')}>
              <ResultsSection
                resultsTab={appShell.resultsTab}
                resultsTabs={appShell.resultsTabs}
                onResultsTabChange={appShell.setResultsTab}
                runs={runs}
                isLoadingRuns={isLoadingRuns}
                onRefreshRuns={refreshRuns}
                onLoadRun={handleLoadRunAndNavigate}
                selectedRunIds={selectedRunIds}
                onToggleCompare={toggleRunSelection}
                comparisonRuns={comparisonRuns}
                isLoadingComparison={isLoadingComparison}
                onClearComparison={clearComparison}
                savedResearchWorkspaces={savedResearchWorkspaces}
                isLoadingResearchWorkspaces={isLoadingResearchWorkspaces}
                onRefreshResearchWorkspaces={refreshResearchWorkspaces}
                onOpenWorkspace={appShell.openWorkspaceInResearch}
                onError={setError}
              />
            </Suspense>
          )}

          {appShell.primarySection === 'advanced' && (
            <Suspense fallback={sectionFallback('Carregando Laboratório Quant...')}>
              <AdvancedSection
                advancedTool={appShell.advancedTool}
                advancedTools={appShell.advancedTools}
                onAdvancedToolChange={appShell.setAdvancedTool}
                selectedConfigPath={selectedConfig?.path}
                defaultStrategies={defaultStrategies}
                currentRunId={workspace.backtestResponse?.run_info?.run_id}
                onError={setError}
                onLoadRun={handleLoadRunAndNavigate}
                workspaceToOpen={appShell.workspaceToOpen}
                onWorkspaceOpened={appShell.clearWorkspaceToOpen}
                onWorkspaceSaved={() => void refreshResearchWorkspaces()}
              />
            </Suspense>
          )}
        </main>
        </div>

        <AssistantDock />
      </div>

      <CommandPalette open={commandOpen} onClose={() => setCommandOpen(false)} />
    </div>
  );
}

export default App;
