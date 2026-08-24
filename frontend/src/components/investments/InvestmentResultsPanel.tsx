import FixedIncomeDecisionGuidePanel from './FixedIncomeDecisionGuidePanel';
import InvestmentCacheStatusPanel from './InvestmentCacheStatusPanel';
import InvestmentComparisonSummaryPanel from './InvestmentComparisonSummaryPanel';
import InvestmentFixedIncomeBacktestPanel from './InvestmentFixedIncomeBacktestPanel';
import InvestmentHighlightsPanel from './InvestmentHighlightsPanel';
import InvestmentMethodologyPanel from './InvestmentMethodologyPanel';
import InvestmentMarketRankingsPanel from './InvestmentMarketRankingsPanel';
import InvestmentMarketScreenersPanel from './InvestmentMarketScreenersPanel';
import InvestmentPortfolioContributionPanel from './InvestmentPortfolioContributionPanel';
import InvestmentPortfolioLifecyclePanel from './InvestmentPortfolioLifecyclePanel';
import InvestmentProductRealismPanel from './InvestmentProductRealismPanel';
import InvestmentResultChartPanel, {
  type InvestmentResultChartMode,
} from './InvestmentResultChartPanel';
import InvestmentResultFootnotesPanel from './InvestmentResultFootnotesPanel';
import InvestmentResultStoriesPanel from './InvestmentResultStoriesPanel';
import InvestmentStudyQualityPanel from './InvestmentStudyQualityPanel';
import PortfolioObjectiveSummaryPanel from './PortfolioObjectiveSummaryPanel';
import RetailFixedIncomeEquivalencePanel from './RetailFixedIncomeEquivalencePanel';
import type {
  InvestmentCatalogPayload,
  InvestmentComparisonResponsePayload,
} from '../../types/api';
import type { ReactNode } from 'react';

function ResultGroup({
  title,
  description,
  children,
  open = false,
}: {
  title: string;
  description: string;
  children: ReactNode;
  open?: boolean;
}) {
  return (
    <details
      open={open}
      className="group rounded-2xl border border-gray-200 bg-gray-50/70 dark:border-gray-700 dark:bg-gray-950/30"
    >
      <summary className="cursor-pointer list-none p-4 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-blue-500">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h3 className="text-sm font-semibold text-gray-950 dark:text-gray-100">{title}</h3>
            <p className="mt-1 text-xs leading-5 text-gray-600 dark:text-gray-300">{description}</p>
          </div>
          <span aria-hidden="true" className="text-gray-500 transition group-open:rotate-180">⌄</span>
        </div>
      </summary>
      <div className="space-y-6 border-t border-gray-200 p-4 dark:border-gray-700">{children}</div>
    </details>
  );
}

interface InvestmentResultsPanelProps {
  comparison?: InvestmentComparisonResponsePayload | null;
  catalog?: InvestmentCatalogPayload | null;
  isLoadingCatalog: boolean;
  chartMode: InvestmentResultChartMode;
  onChartModeChange: (mode: InvestmentResultChartMode) => void;
}

export default function InvestmentResultsPanel({
  comparison,
  catalog,
  isLoadingCatalog,
  chartMode,
  onChartModeChange,
}: InvestmentResultsPanelProps) {
  const portfolioResults =
    comparison?.results.filter((row) => row.component_breakdown.length > 0) ?? [];

  return (
    <section className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-gray-900/60">
      <div className="text-sm font-semibold text-gray-900 dark:text-gray-100">
        Resultado didático
      </div>
      <p className="mt-2 text-sm text-gray-600 dark:text-gray-300">
        O objetivo aqui não é adivinhar o futuro. É mostrar, com um fluxo de aportes consistente,
        qual alternativa teria rendido mais, sofrido menos e preservado melhor o poder de compra.
      </p>

      {!comparison ? (
        <div className="mt-5 rounded-2xl border border-dashed border-gray-300 px-4 py-10 text-sm text-gray-500 dark:border-gray-700 dark:text-gray-400">
          {isLoadingCatalog
            ? 'Carregando catálogo de investimentos...'
            : 'Escolha um objetivo, confirme os ativos e rode a comparação.'}
        </div>
      ) : (
        <div className="mt-6 space-y-6">
          <ResultGroup
            open
            title="Resumo e decisão"
            description="Principais conclusões, qualidade do estudo e impacto na carteira."
          >
            <InvestmentHighlightsPanel highlights={comparison.highlights} resultCount={comparison.results.length} />
            <InvestmentStudyQualityPanel quality={comparison.study_quality} />
            <InvestmentResultStoriesPanel stories={comparison.result_stories} />
            <PortfolioObjectiveSummaryPanel summary={comparison.portfolio_objective_summary} />
            <InvestmentComparisonSummaryPanel comparison={comparison} />
            <InvestmentPortfolioContributionPanel portfolioResults={portfolioResults} />
          </ResultGroup>

          <ResultGroup
            title="Mercado e gráficos"
            description="Rankings, filtros e evolução histórica das alternativas."
          >
            <InvestmentMarketRankingsPanel rankings={comparison.market_rankings} />
            <InvestmentMarketScreenersPanel screeners={comparison.market_screeners} />
            <InvestmentResultChartPanel chart={comparison.chart} realChart={comparison.real_chart} chartMode={chartMode} onChartModeChange={onChartModeChange} />
          </ResultGroup>

          <ResultGroup
            title="Planejamento e renda fixa"
            description="Equivalências, ciclo da carteira e guias para decisões de renda fixa."
          >
            <RetailFixedIncomeEquivalencePanel equivalence={comparison.retail_fixed_income_equivalence} />
            <InvestmentPortfolioLifecyclePanel lifecycle={comparison.portfolio_lifecycle} />
            <FixedIncomeDecisionGuidePanel guide={comparison.fixed_income_decision_guide} />
            <InvestmentFixedIncomeBacktestPanel backtest={comparison.fixed_income_backtest} />
          </ResultGroup>

          <ResultGroup
            title="Metodologia e fontes"
            description="Premissas, realismo dos produtos, estado do cache e notas técnicas."
          >
            <InvestmentMethodologyPanel guide={comparison.methodology_guide} />
            <InvestmentProductRealismPanel realism={comparison.product_realism} />
            <InvestmentCacheStatusPanel status={comparison.cache_status} />
            <InvestmentResultFootnotesPanel warnings={comparison.warnings} sources={catalog?.sources} />
          </ResultGroup>
        </div>
      )}
    </section>
  );
}
