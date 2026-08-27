import { lazy, Suspense, type ComponentProps } from 'react';
import BacktestForm from '../BacktestForm';
import BacktestJobsPanel from '../BacktestJobsPanel';
import BacktestResultsWorkspace from '../BacktestResultsWorkspace';
import DatasetManagerPanel from '../DatasetManagerPanel';
import InitialWorkspaceState from '../InitialWorkspaceState';
import LoadingSpinner from '../LoadingSpinner';
import Tabs, { TabPanel } from '../ui/Tabs';
import ErrorBanner from './ErrorBanner';
import PageHeader from '../ui/PageHeader';
import { HelpTrigger } from '../ui/Help';

const StrategyCatalogPanel = lazy(() => import('../StrategyCatalogPanel'));

interface OperateSectionProps {
  simulateTabs: ComponentProps<typeof Tabs>['tabs'];
  simulateTab: string;
  onSimulateTabChange: (tab: string) => void;
  backtestFormProps: ComponentProps<typeof BacktestForm>;
  datasetManagerProps: ComponentProps<typeof DatasetManagerPanel>;
  jobsPanelProps: ComponentProps<typeof BacktestJobsPanel>;
  resultsWorkspaceProps: ComponentProps<typeof BacktestResultsWorkspace> | null;
  isBacktestBusy: boolean;
  loadingMessage: string;
  workspaceState: 'idle' | 'loading' | 'success' | 'error';
  error: string | null;
}

export default function OperateSection({
  simulateTabs,
  simulateTab,
  onSimulateTabChange,
  backtestFormProps,
  datasetManagerProps,
  jobsPanelProps,
  resultsWorkspaceProps,
  isBacktestBusy,
  loadingMessage,
  workspaceState,
  error,
}: OperateSectionProps) {
  const showJobsPanel =
    jobsPanelProps.jobs.some((job) => job.status !== 'completed') ||
    (jobsPanelProps.activeJob !== null && jobsPanelProps.activeJob.status !== 'completed');
  const hasOutput = showJobsPanel || isBacktestBusy || workspaceState !== 'idle';

  return (
    <div
      className={`grid grid-cols-1 gap-6 ${
        hasOutput ? 'xl:grid-cols-[minmax(20rem,0.8fr)_minmax(0,1.7fr)]' : ''
      }`}
    >
      <div className={`space-y-4 ${hasOutput ? '' : 'mx-auto w-full max-w-4xl'}`}>
        <div>
          <PageHeader title="Simular estratégia" actions={<HelpTrigger topic="simulation" />} />
          <div className="mt-5">
          <Tabs
            id="simulate-tabs"
            tabs={simulateTabs}
            activeTab={simulateTab}
            onChange={onSimulateTabChange}
            ariaLabel="Seções de simulação"
          />
          </div>
        </div>

        <TabPanel tabsId="simulate-tabs" tabId="configure" activeTab={simulateTab}>
          <div className="space-y-4 pt-4">
            <BacktestForm {...backtestFormProps} />
            <details className="group rounded-xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-gray-900/60">
              <summary className="flex min-h-12 cursor-pointer list-none items-center justify-between px-4 text-sm font-medium text-gray-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:text-gray-200">
                Explorar estratégias <span className="text-xs font-normal text-gray-500">opcional</span>
              </summary>
              <div className="border-t border-gray-200 p-4 dark:border-gray-800">
                <Suspense fallback={<div className="text-sm text-gray-500">Carregando estratégias...</div>}>
                  <StrategyCatalogPanel />
                </Suspense>
              </div>
            </details>
          </div>
        </TabPanel>
        <TabPanel tabsId="simulate-tabs" tabId="datasets" activeTab={simulateTab}>
          <DatasetManagerPanel {...datasetManagerProps} />
        </TabPanel>
      </div>

      {hasOutput ? <div aria-live="polite">
        {showJobsPanel ? <BacktestJobsPanel {...jobsPanelProps} /> : null}

        {workspaceState === 'error' && error ? <ErrorBanner error={error} /> : null}

        {isBacktestBusy ? <LoadingSpinner message={loadingMessage} /> : null}

        {!isBacktestBusy && workspaceState === 'success' && resultsWorkspaceProps ? (
          <BacktestResultsWorkspace {...resultsWorkspaceProps} />
        ) : null}

        {!isBacktestBusy && workspaceState === 'idle' ? <InitialWorkspaceState /> : null}
      </div> : null}
    </div>
  );
}
