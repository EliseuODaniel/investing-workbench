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
  children,
  open = false,
}: {
  title: string;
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
    <section>
      {!comparison ? (
        <div className="mt-5 rounded-2xl border border-dashed border-gray-300 px-4 py-10 text-sm text-gray-500 dark:border-gray-700 dark:text-gray-400">
          {isLoadingCatalog
            ? 'Carregando catálogo de investimentos...'
            : 'Escolha um objetivo, confirme os ativos e rode a comparação.'}
        </div>
      ) : (
        <div className="space-y-4">
          <ResultGroup
            open
            title="Resumo"
          >
            <InvestmentHighlightsPanel highlights={comparison.highlights} resultCount={comparison.results.length} />
            <InvestmentComparisonSummaryPanel comparison={comparison} />
          </ResultGroup>

          <ResultGroup
            open
            title="Gráficos"
          >
            <InvestmentResultChartPanel chart={comparison.chart} realChart={comparison.real_chart} results={comparison.results} chartMode={chartMode} onChartModeChange={onChartModeChange} />
          </ResultGroup>

          <ResultGroup
            title="Entender o resultado"
          >
            <InvestmentResultStoriesPanel stories={comparison.result_stories} />
            <InvestmentStudyQualityPanel quality={comparison.study_quality} />
            <PortfolioObjectiveSummaryPanel summary={comparison.portfolio_objective_summary} />
            <InvestmentPortfolioContributionPanel portfolioResults={portfolioResults} />
            <InvestmentMarketRankingsPanel rankings={comparison.market_rankings} />
            <InvestmentMarketScreenersPanel screeners={comparison.market_screeners} />
          </ResultGroup>

          <ResultGroup title="Planejamento e renda fixa">
            <RetailFixedIncomeEquivalencePanel equivalence={comparison.retail_fixed_income_equivalence} />
            <InvestmentPortfolioLifecyclePanel lifecycle={comparison.portfolio_lifecycle} />
            <FixedIncomeDecisionGuidePanel guide={comparison.fixed_income_decision_guide} />
            <InvestmentFixedIncomeBacktestPanel backtest={comparison.fixed_income_backtest} />
          </ResultGroup>

          <ResultGroup
            title="Metodologia e fontes"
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
