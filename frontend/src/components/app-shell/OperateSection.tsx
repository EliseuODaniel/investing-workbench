import { lazy, Suspense, useState, type ComponentProps } from 'react';
import BacktestForm from '../BacktestForm';
import BacktestJobsPanel from '../BacktestJobsPanel';
import BacktestResultsWorkspace from '../BacktestResultsWorkspace';
import DatasetManagerPanel from '../DatasetManagerPanel';
import InitialWorkspaceState from '../InitialWorkspaceState';
import LoadingSpinner from '../LoadingSpinner';
import Tabs, { TabPanel } from '../ui/Tabs';
import Button from '../ui/Button';
import ErrorBanner from './ErrorBanner';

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
  const [configurationStep, setConfigurationStep] = useState<'strategy' | 'parameters'>('strategy');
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
        <div className="card">
          <div className="mb-4">
            <h2 className="text-lg font-semibold text-gray-900 dark:text-gray-100">Simular</h2>
            <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
              Primeiro escolha a configuração do estudo. Se precisar, troque a base de
              dados sem sair do fluxo principal.
            </p>
          </div>
          <Tabs
            id="simulate-tabs"
            tabs={simulateTabs}
            activeTab={simulateTab}
            onChange={onSimulateTabChange}
            ariaLabel="Seções de simulação"
          />
        </div>

        <TabPanel tabsId="simulate-tabs" tabId="configure" activeTab={simulateTab}>
          <div className="space-y-4 pt-1">
            <Tabs
              id="simulation-steps"
              tabs={[
                { id: 'strategy', label: '1. Estratégia' },
                { id: 'parameters', label: '2. Parâmetros' },
              ]}
              activeTab={configurationStep}
              onChange={(tab) => setConfigurationStep(tab as 'strategy' | 'parameters')}
              ariaLabel="Etapas da configuração do backtest"
              variant="underline"
            />
            <TabPanel tabsId="simulation-steps" tabId="strategy" activeTab={configurationStep}>
                <Suspense
                  fallback={
                    <section className="card text-sm text-gray-500 dark:text-gray-400">
                      Carregando catálogo de estratégias...
                    </section>
                  }
                >
                  <StrategyCatalogPanel />
                </Suspense>
                <div className="flex justify-end">
                  <Button onClick={() => setConfigurationStep('parameters')}>Continuar para parâmetros</Button>
                </div>
            </TabPanel>
            <TabPanel tabsId="simulation-steps" tabId="parameters" activeTab={configurationStep}>
                <Button variant="ghost" onClick={() => setConfigurationStep('strategy')}>Voltar para estratégias</Button>
                <BacktestForm {...backtestFormProps} />
            </TabPanel>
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
