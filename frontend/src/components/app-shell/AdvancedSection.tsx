import { lazy, Suspense, type ReactNode } from 'react';
import {
  BarChart3,
  Briefcase,
  Crosshair,
  DatabaseZap,
  FlaskConical,
  GitBranch,
  Orbit,
  SearchCode,
  TrendingUp,
  Wallet,
} from 'lucide-react';
import LoadingSpinner from '../LoadingSpinner';
import { AdvancedTool } from '../../hooks/useAppShellState';
import { ResearchWorkspacePayload } from '../../types/api';

const AllocationSection = lazy(() => import('./AllocationSection'));
const MonteCarloWorkspace = lazy(() => import('../MonteCarloWorkspace'));
const OrganizerWorkspace = lazy(() => import('../OrganizerWorkspace'));
const ProductDataWorkspace = lazy(() => import('../ProductDataWorkspace'));
const OptimizationWorkspace = lazy(() => import('../OptimizationWorkspace'));
const PairsTradingWorkspace = lazy(() => import('../PairsTradingWorkspace'));
const ResearchDrilldownPanel = lazy(() => import('../ResearchDrilldownPanel'));
const ResearchOverviewPanel = lazy(() => import('../ResearchOverviewPanel'));
const Wege3RegraAWorkspace = lazy(() => import('../Wege3RegraAWorkspace'));
const WalkForwardWorkspace = lazy(() => import('../WalkForwardWorkspace'));

interface AdvancedSectionProps {
  advancedTool: AdvancedTool;
  advancedTools: Array<{ id: AdvancedTool; label: string; badge?: string | number }>;
  onAdvancedToolChange: (tool: AdvancedTool) => void;
  selectedConfigPath?: string;
  defaultStrategies: string[];
  currentRunId?: string;
  onError: (message: string | null) => void;
  onLoadRun: (runId: string) => Promise<void> | void;
  workspaceToOpen: ResearchWorkspacePayload | null;
  onWorkspaceOpened: () => void;
  onWorkspaceSaved: () => void;
}

const TOOL_COPY: Record<
  AdvancedTool,
  {
    icon: ReactNode;
    eyebrow: string;
    description: string;
  }
> = {
  allocation: {
    icon: <Briefcase className="h-5 w-5" />,
    eyebrow: 'Planejamento',
    description: 'Monte um plano de rebalanceamento para a carteira atual.',
  },
  organizer: {
    icon: <Wallet className="h-5 w-5" />,
    eyebrow: 'Pessoal',
    description: 'Metas, carteira manual e calculadoras — fora do fluxo de comparação.',
  },
  'product-data': {
    icon: <DatabaseZap className="h-5 w-5" />,
    eyebrow: 'Administração',
    description: 'Acompanhe fontes, cobertura e atualizações dos dados de produtos.',
  },
  optimization: {
    icon: <TrendingUp className="h-5 w-5" />,
    eyebrow: 'Pesquisa',
    description: 'Varra parâmetros e veja quais combinações sobrevivem melhor.',
  },
  research: {
    icon: <SearchCode className="h-5 w-5" />,
    eyebrow: 'Contexto',
    description: 'Relacione execuções, otimizações, walk-forward e Monte Carlo num estudo guiado.',
  },
  walkforward: {
    icon: <GitBranch className="h-5 w-5" />,
    eyebrow: 'Validação',
    description: 'Recalibre janelas e teste se a estratégia se sustenta fora da amostra.',
  },
  montecarlo: {
    icon: <Orbit className="h-5 w-5" />,
    eyebrow: 'Risco',
    description: 'Simule cenários alternativos e distribua a incerteza do resultado.',
  },
  pairs: {
    icon: <BarChart3 className="h-5 w-5" />,
    eyebrow: 'Long & Short',
    description: 'Pesquise pares por cointegração em ações brasileiras.',
  },
  wege3: {
    icon: <Crosshair className="h-5 w-5" />,
    eyebrow: 'Cenário dedicado',
    description: 'Rode a regra A de grade por preço em WEGE3 com trilha completa.',
  },
  drilldown: {
    icon: <FlaskConical className="h-5 w-5" />,
    eyebrow: 'Diagnóstico',
    description: 'Abra detalhes técnicos mais profundos de execuções e experimentos.',
  },
};

function renderAdvancedTool(
  tool: AdvancedTool,
  props: Omit<
    AdvancedSectionProps,
    'advancedTool' | 'advancedTools' | 'onAdvancedToolChange'
  >
) {
  switch (tool) {
    case 'allocation':
      return <AllocationSection onError={props.onError} />;
    case 'organizer':
      return <OrganizerWorkspace onError={props.onError} />;
    case 'product-data':
      return <ProductDataWorkspace onError={props.onError} />;
    case 'optimization':
      return (
        <OptimizationWorkspace
          selectedConfigPath={props.selectedConfigPath}
          defaultStrategies={props.defaultStrategies}
          onError={props.onError}
        />
      );
    case 'research':
      return (
        <ResearchOverviewPanel
          onError={props.onError}
          onLoadRun={props.onLoadRun}
          workspaceToOpen={props.workspaceToOpen}
          onWorkspaceOpened={props.onWorkspaceOpened}
          onWorkspaceSaved={props.onWorkspaceSaved}
        />
      );
    case 'walkforward':
      return (
        <WalkForwardWorkspace
          selectedConfigPath={props.selectedConfigPath}
          defaultStrategies={props.defaultStrategies}
          onError={props.onError}
        />
      );
    case 'montecarlo':
      return (
        <MonteCarloWorkspace
          selectedConfigPath={props.selectedConfigPath}
          currentRunId={props.currentRunId}
          defaultStrategies={props.defaultStrategies}
          onError={props.onError}
        />
      );
    case 'pairs':
      return <PairsTradingWorkspace onError={props.onError} />;
    case 'wege3':
      return <Wege3RegraAWorkspace onError={props.onError} />;
    case 'drilldown':
      return <ResearchDrilldownPanel onError={props.onError} />;
  }
}

function advancedToolFallback(label: string) {
  return <LoadingSpinner message={`Carregando ${label.toLowerCase()}...`} />;
}

export default function AdvancedSection({
  advancedTool,
  advancedTools,
  onAdvancedToolChange,
  selectedConfigPath,
  defaultStrategies,
  currentRunId,
  onError,
  onLoadRun,
  workspaceToOpen,
  onWorkspaceOpened,
  onWorkspaceSaved,
}: AdvancedSectionProps) {
  const activeCopy = TOOL_COPY[advancedTool];

  return (
    <div className="space-y-6">
      <div className="card">
        <div className="max-w-3xl">
          <h2 className="text-lg font-semibold text-gray-900 dark:text-gray-100">
            Estudos avançados
          </h2>
          <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
            Esta área separa o fluxo de pesquisa quantitativa do uso principal. Quem
            quer apenas rodar um backtest não precisa passar por estes controles.
          </p>
        </div>

        <div className="mt-5 grid gap-3 md:grid-cols-2 xl:grid-cols-4">
          {advancedTools.map((tool) => {
            const copy = TOOL_COPY[tool.id];
            const isActive = tool.id === advancedTool;
            return (
              <button
                key={tool.id}
                type="button"
                onClick={() => onAdvancedToolChange(tool.id)}
                className={`rounded-2xl border p-4 text-left transition ${
                  isActive
                    ? 'border-blue-300 bg-blue-50 dark:border-blue-700 dark:bg-blue-950/20'
                    : 'border-gray-200 bg-white hover:border-gray-300 dark:border-gray-700 dark:bg-gray-800/70 dark:hover:border-gray-600'
                }`}
              >
                <div className="flex items-center gap-3">
                  <div
                    className={`rounded-xl p-3 ${
                      isActive
                        ? 'bg-blue-100 text-blue-700 dark:bg-blue-900/50 dark:text-blue-200'
                        : 'bg-gray-100 text-gray-700 dark:bg-gray-700 dark:text-gray-200'
                    }`}
                  >
                    {copy.icon}
                  </div>
                  <div>
                    <div className="text-xs font-semibold uppercase tracking-[0.18em] text-gray-500 dark:text-gray-400">
                      {copy.eyebrow}
                    </div>
                    <div className="mt-1 text-sm font-semibold text-gray-900 dark:text-gray-100">
                      {tool.label}
                    </div>
                  </div>
                </div>
                <p className="mt-3 text-sm leading-6 text-gray-600 dark:text-gray-300">
                  {copy.description}
                </p>
              </button>
            );
          })}
        </div>
      </div>

      <div className="card">
        <div className="mb-5 max-w-3xl">
          <div className="text-xs font-semibold uppercase tracking-[0.18em] text-blue-600 dark:text-blue-300">
            Ferramenta ativa
          </div>
          <h3 className="mt-2 text-2xl font-semibold text-gray-900 dark:text-gray-100">
            {advancedTools.find((tool) => tool.id === advancedTool)?.label}
          </h3>
          <p className="mt-2 text-sm leading-6 text-gray-600 dark:text-gray-300">
            {activeCopy.description}
          </p>
        </div>

        <Suspense
          fallback={advancedToolFallback(
            advancedTools.find((tool) => tool.id === advancedTool)?.label ?? 'ferramenta'
          )}
        >
          {renderAdvancedTool(advancedTool, {
            selectedConfigPath,
            defaultStrategies,
            currentRunId,
            onError,
            onLoadRun,
            workspaceToOpen,
            onWorkspaceOpened,
            onWorkspaceSaved,
          })}
        </Suspense>
      </div>
    </div>
  );
}
