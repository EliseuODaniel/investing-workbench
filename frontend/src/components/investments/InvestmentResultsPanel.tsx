import { useEffect, useMemo, useState } from 'react';
import { ShieldAlert, TrendingUp } from 'lucide-react';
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
import AssistantContextActions from '../assistant/AssistantContextActions';
import { useAssistant } from '../assistant/AssistantProvider';
import { formatCurrency, formatPercent } from '../../lib/utils';
import type {
  InvestmentCatalogPayload,
  InvestmentComparisonResponsePayload,
} from '../../types/api';

type ResultTabId = 'compare-tax' | 'income-retirement' | 'smart-contributions' | 'methodology';

const RESULT_TABS: Array<{ id: ResultTabId; label: string }> = [
  { id: 'compare-tax', label: 'Comparativo & Impostos' },
  { id: 'income-retirement', label: 'Renda & Aposentadoria' },
  { id: 'smart-contributions', label: 'Smart Contributions' },
  { id: 'methodology', label: 'Metodologia' },
];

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
  const [activeTab, setActiveTab] = useState<ResultTabId>('compare-tax');
  const { syncStudyContext } = useAssistant();

  const portfolioResults =
    comparison?.results.filter((row) => row.component_breakdown.length > 0) ?? [];

  const concreteVerdict = useMemo(() => {
    if (!comparison || comparison.results.length === 0) return null;
    const leader = [...comparison.results].sort((a, b) => b.final_value - a.final_value)[0];
    const lowestDd = [...comparison.results].sort(
      (a, b) => Math.abs(a.max_drawdown) - Math.abs(b.max_drawdown)
    )[0];
    const ddAbsRatio = Math.min(0.99, Math.abs(leader.max_drawdown > 1 ? leader.max_drawdown / 100 : leader.max_drawdown));
    const peakToTroughLossBrl = leader.final_value * ddAbsRatio;
    const estRecoveryMonths = Math.max(
      1,
      Math.round((ddAbsRatio / Math.max(0.03, Math.abs(leader.cagr > 1 ? leader.cagr / 100 : leader.cagr))) * 12)
    );
    return {
      leader,
      lowestDd,
      peakToTroughLossBrl,
      estRecoveryMonths,
    };
  }, [comparison]);

  useEffect(() => {
    if (!comparison) return;
    syncStudyContext({
      study_kind: 'comparison',
      surface_path: '/comparar',
      title: `Comparação (${comparison.results.map((r) => r.label).slice(0, 3).join(' vs ')})`,
      asset_ids: comparison.results.map((r) => r.instrument_id),
      metrics: {
        leader: concreteVerdict?.leader.label ?? null,
        leader_final_value_brl: concreteVerdict?.leader.final_value ?? null,
        leader_real_cagr: concreteVerdict?.leader.real_cagr ?? null,
        leader_max_drawdown: concreteVerdict?.leader.max_drawdown ?? null,
      },
      warnings: (comparison.warnings ?? []).map((msg, idx) => ({
        code: `compare_warn_${idx}`,
        message: msg,
      })),
    });
  }, [comparison, concreteVerdict, syncStudyContext]);

  return (
    <section>
      {!comparison ? (
        <div
          className="mt-5 rounded-2xl border border-dashed px-4 py-10 text-sm"
          style={{ borderColor: 'var(--border-strong)', color: 'var(--muted)' }}
        >
          {isLoadingCatalog
            ? 'Carregando catálogo de investimentos...'
            : 'Escolha um objetivo, confirme os ativos e rode a comparação.'}
        </div>
      ) : (
        <div className="space-y-5">
          {/* Concrete-First Verdict in Reais */}
          {concreteVerdict ? (
            <div className="iwb-surface rounded-2xl p-5">
              <div className="flex flex-wrap items-start justify-between gap-4">
                <div className="flex items-start gap-3">
                  <span
                    className="mt-0.5 grid h-9 w-9 shrink-0 place-items-center rounded-xl"
                    style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
                  >
                    <TrendingUp className="h-5 w-5" aria-hidden="true" />
                  </span>
                  <div>
                    <div
                      className="text-xs font-semibold uppercase tracking-wider"
                      style={{ color: 'var(--muted)' }}
                    >
                      Veredito Concreto em Reais
                    </div>
                    <h3 className="mt-1 text-base font-semibold" style={{ color: 'var(--text)' }}>
                      {concreteVerdict.leader.label} liderou com{' '}
                      <span className="kpi-value font-mono-ticker" style={{ color: 'var(--success)' }}>
                        {formatCurrency(concreteVerdict.leader.final_value)}
                      </span>{' '}
                      (real: {formatCurrency(concreteVerdict.leader.final_value_real)})
                    </h3>
                    <p className="prose-measure mt-1.5 text-sm leading-relaxed" style={{ color: 'var(--text-soft)' }}>
                      No pior momento do período, a queda máxima de{' '}
                      <strong className="font-mono-ticker">
                        {formatPercent(concreteVerdict.leader.max_drawdown)}
                      </strong>{' '}
                      equivaleu a aproximadamente{' '}
                      <strong className="font-mono-ticker" style={{ color: 'var(--danger)' }}>
                        -{formatCurrency(concreteVerdict.peakToTroughLossBrl)}
                      </strong>{' '}
                      do topo ao fundo (recuperação estimada ~{concreteVerdict.estRecoveryMonths}{' '}
                      meses). Menor drawdown no estudo:{' '}
                      <strong>{concreteVerdict.lowestDd.label}</strong> (
                      {formatPercent(concreteVerdict.lowestDd.max_drawdown)}).
                    </p>
                  </div>
                </div>

                <AssistantContextActions
                  subject={`Comparação: ${concreteVerdict.leader.label} vs ${comparison.results.length - 1} alternativas`}
                  compact
                />
              </div>
            </div>
          ) : null}

          {/* 60fps Chart Section always visible above tabs */}
          <div className="iwb-surface rounded-2xl p-4 sm:p-5">
            <InvestmentResultChartPanel
              chart={comparison.chart}
              realChart={comparison.real_chart}
              results={comparison.results}
              chartMode={chartMode}
              onChartModeChange={onChartModeChange}
            />
          </div>

          {/* Clean 4-Tab Result Hierarchy */}
          <div
            role="tablist"
            aria-label="Seções do resultado da comparação"
            className="flex flex-wrap gap-1.5 rounded-xl p-1"
            style={{ backgroundColor: 'var(--surface-2)', border: '1px solid var(--border)' }}
          >
            {RESULT_TABS.map((tab) => {
              const active = activeTab === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setActiveTab(tab.id)}
                  className="min-h-10 rounded-lg px-3.5 text-xs font-medium transition sm:text-sm"
                  style={
                    active
                      ? {
                          backgroundColor: 'var(--surface)',
                          color: 'var(--text)',
                          boxShadow: 'var(--shadow-sm)',
                        }
                      : { color: 'var(--muted)' }
                  }
                >
                  {tab.label}
                </button>
              );
            })}
          </div>

          {activeTab === 'compare-tax' ? (
            <div className="space-y-5">
              <InvestmentHighlightsPanel
                highlights={comparison.highlights}
                resultCount={comparison.results.length}
              />
              <InvestmentComparisonSummaryPanel comparison={comparison} />
              <RetailFixedIncomeEquivalencePanel
                equivalence={comparison.retail_fixed_income_equivalence}
              />
              <InvestmentResultStoriesPanel stories={comparison.result_stories} />
            </div>
          ) : null}

          {activeTab === 'income-retirement' ? (
            <div className="space-y-5">
              <InvestmentPortfolioLifecyclePanel lifecycle={comparison.portfolio_lifecycle} />
              <PortfolioObjectiveSummaryPanel summary={comparison.portfolio_objective_summary} />
              <FixedIncomeDecisionGuidePanel guide={comparison.fixed_income_decision_guide} />
              <InvestmentFixedIncomeBacktestPanel backtest={comparison.fixed_income_backtest} />
            </div>
          ) : null}

          {activeTab === 'smart-contributions' ? (
            <div className="space-y-5">
              {portfolioResults.length > 0 ? (
                <InvestmentPortfolioContributionPanel portfolioResults={portfolioResults} />
              ) : (
                <div
                  className="iwb-surface flex items-start gap-3 rounded-2xl p-5 text-sm"
                  style={{ color: 'var(--text-soft)' }}
                >
                  <ShieldAlert className="mt-0.5 h-5 w-5 shrink-0" style={{ color: 'var(--accent)' }} />
                  <p className="prose-measure">
                    Ative uma carteira composta ou carteira guiada no comparador para visualizar a
                    decomposição de aportes inteligentes (water-filling) por componente.
                  </p>
                </div>
              )}
              <InvestmentMarketRankingsPanel rankings={comparison.market_rankings} />
              <InvestmentMarketScreenersPanel screeners={comparison.market_screeners} />
            </div>
          ) : null}

          {activeTab === 'methodology' ? (
            <div className="space-y-5">
              <InvestmentStudyQualityPanel quality={comparison.study_quality} />
              <InvestmentMethodologyPanel guide={comparison.methodology_guide} />
              <InvestmentProductRealismPanel realism={comparison.product_realism} />
              <InvestmentCacheStatusPanel status={comparison.cache_status} />
              <InvestmentResultFootnotesPanel
                warnings={comparison.warnings}
                sources={catalog?.sources}
              />
            </div>
          ) : null}
        </div>
      )}
    </section>
  );
}
