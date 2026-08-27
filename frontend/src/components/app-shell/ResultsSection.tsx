import { lazy, Suspense } from 'react';
import LoadingSpinner from '../LoadingSpinner';
import RunHistoryPanel from '../RunHistoryPanel';
import SavedResearchWorkspacesPanel from '../SavedResearchWorkspacesPanel';
import Tabs, { TabPanel } from '../ui/Tabs';
import { ComparisonRun, ResearchWorkspacePayload, RunSummary } from '../../types/api';
import { ResultsTab } from '../../hooks/useAppShellState';
import PageHeader from '../ui/PageHeader';
import { HelpTrigger } from '../ui/Help';

const RunComparisonPanel = lazy(() => import('../RunComparisonPanel'));

interface ResultsSectionProps {
  resultsTab: ResultsTab;
  resultsTabs: Array<{ id: ResultsTab; label: string; badge?: string | number }>;
  onResultsTabChange: (tab: ResultsTab) => void;
  runs: RunSummary[];
  isLoadingRuns: boolean;
  onRefreshRuns: () => void;
  onLoadRun: (runId: string) => Promise<void> | void;
  selectedRunIds: string[];
  onToggleCompare: (runId: string) => void;
  comparisonRuns: ComparisonRun[];
  isLoadingComparison: boolean;
  onClearComparison: () => void;
  savedResearchWorkspaces: ResearchWorkspacePayload[];
  isLoadingResearchWorkspaces: boolean;
  onRefreshResearchWorkspaces: () => void;
  onOpenWorkspace: (workspace: ResearchWorkspacePayload) => void;
  onError: (message: string | null) => void;
}

export default function ResultsSection({
  resultsTab,
  resultsTabs,
  onResultsTabChange,
  runs,
  isLoadingRuns,
  onRefreshRuns,
  onLoadRun,
  selectedRunIds,
  onToggleCompare,
  comparisonRuns,
  isLoadingComparison,
  onClearComparison,
  savedResearchWorkspaces,
  isLoadingResearchWorkspaces,
  onRefreshResearchWorkspaces,
  onOpenWorkspace,
  onError,
}: ResultsSectionProps) {
  return (
    <div className="space-y-6">
      <div>
        <PageHeader title="Resultados" actions={<HelpTrigger topic="results" />} />
        <div className="mt-5">
          <Tabs
            id="results-tabs"
            tabs={resultsTabs}
            activeTab={resultsTab}
            onChange={onResultsTabChange}
            ariaLabel="Seções de resultados"
          />
        </div>
      </div>

      <TabPanel tabsId="results-tabs" tabId="history" activeTab={resultsTab}>
        <RunHistoryPanel
          runs={runs}
          isLoading={isLoadingRuns}
          onRefresh={onRefreshRuns}
          onLoadRun={onLoadRun}
          selectedRunIds={selectedRunIds}
          onToggleCompare={onToggleCompare}
        />
      </TabPanel>

      <TabPanel tabsId="results-tabs" tabId="compare" activeTab={resultsTab}>
        <Suspense
          fallback={
            <div className="card">
              <LoadingSpinner message="Carregando comparacao..." />
            </div>
          }
        >
          <RunComparisonPanel
            comparisonRuns={comparisonRuns}
            isLoading={isLoadingComparison}
            onClear={onClearComparison}
          />
        </Suspense>
      </TabPanel>

      <TabPanel tabsId="results-tabs" tabId="workspaces" activeTab={resultsTab}>
        <SavedResearchWorkspacesPanel
          workspaces={savedResearchWorkspaces}
          isLoading={isLoadingResearchWorkspaces}
          onRefresh={onRefreshResearchWorkspaces}
          onOpenWorkspace={onOpenWorkspace}
          onLoadRun={onLoadRun}
          onError={onError}
        />
      </TabPanel>
    </div>
  );
}
