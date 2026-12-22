import { useMemo, useState } from 'react';
import ChartFrame from '../charts/ChartFrame';
import InteractiveSeriesChart from '../charts/InteractiveSeriesChart';
import LightweightSeriesChart from '../charts/LightweightSeriesChart';
import { formatCurrency, formatDate } from '../../lib/utils';
import Tabs from '../ui/Tabs';
import type { InvestmentComparisonChartPayload, InvestmentComparisonResultPayload } from '../../types/api';
import InvestmentRiskReturnChart from './InvestmentRiskReturnChart';
import InvestmentDrawdownChart from './InvestmentDrawdownChart';

export type InvestmentResultChartMode = 'nominal' | 'real';

interface InvestmentResultChartPanelProps {
  chart: InvestmentComparisonChartPayload;
  realChart: InvestmentComparisonChartPayload;
  chartMode: InvestmentResultChartMode;
  onChartModeChange: (mode: InvestmentResultChartMode) => void;
  results: InvestmentComparisonResultPayload[];
}

export default function InvestmentResultChartPanel({
  chart,
  realChart,
  chartMode,
  onChartModeChange,
  results,
}: InvestmentResultChartPanelProps) {
  const [view, setView] = useState<'wealth' | 'risk' | 'drawdown'>('wealth');
  const [renderer, setRenderer] = useState<'canvas' | 'recharts'>('canvas');
  const currentChart = chartMode === 'real' ? realChart : chart;
  const colors = useMemo(() => new Map(chart.series.map((item) => [item.id, item.color])), [chart.series]);

  const lwSeries = useMemo(
    () =>
      currentChart.series.map((s) => ({
        id: s.id,
        label: s.label,
        color: s.color,
        dashed: s.id === currentChart.reference_series_id,
      })),
    [currentChart.reference_series_id, currentChart.series]
  );

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <Tabs
          id="investment-chart-views"
          tabs={[
            { id: 'wealth', label: 'Patrimônio' },
            { id: 'risk', label: 'Risco × retorno' },
            { id: 'drawdown', label: 'Quedas' },
          ]}
          activeTab={view}
          onChange={setView}
          ariaLabel="Gráficos da comparação"
          variant="underline"
        />

        {view === 'wealth' ? (
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => onChartModeChange('nominal')}
              className="rounded-lg px-3 py-1.5 text-xs font-medium transition"
              style={
                chartMode === 'nominal'
                  ? {
                      backgroundColor: 'var(--accent-soft)',
                      color: 'var(--accent)',
                      border: '1px solid var(--accent-ring)',
                    }
                  : {
                      backgroundColor: 'var(--surface-2)',
                      color: 'var(--text-soft)',
                      border: '1px solid var(--border)',
                    }
              }
            >
              Visão nominal
            </button>
            <button
              type="button"
              onClick={() => onChartModeChange('real')}
              className="rounded-lg px-3 py-1.5 text-xs font-medium transition"
              style={
                chartMode === 'real'
                  ? {
                      backgroundColor: 'var(--accent-soft)',
                      color: 'var(--accent)',
                      border: '1px solid var(--accent-ring)',
                    }
                  : {
                      backgroundColor: 'var(--surface-2)',
                      color: 'var(--text-soft)',
                      border: '1px solid var(--border)',
                    }
              }
            >
              Ajustado pelo IPCA
            </button>
            <button
              type="button"
              onClick={() => setRenderer((prev) => (prev === 'canvas' ? 'recharts' : 'canvas'))}
              className="rounded-lg px-2.5 py-1.5 text-[11px] font-medium"
              style={{
                backgroundColor: 'var(--surface-2)',
                color: 'var(--muted)',
                border: '1px solid var(--border)',
              }}
              title="Alternar entre Canvas 60fps (TradingView) e filtro de janela Recharts"
            >
              {renderer === 'canvas' ? 'Canvas 60fps' : 'Filtro de datas'}
            </button>
          </div>
        ) : null}
      </div>

      {view === 'wealth' ? (
        renderer === 'canvas' ? (
          <ChartFrame
            title={
              chartMode === 'real'
                ? 'Evolução do patrimônio em poder de compra'
                : 'Evolução do patrimônio'
            }
            subtitle={
              chartMode === 'real'
                ? 'Poder de compra constante (ajustado pelo IPCA). Passe o cursor ou dê zoom com o scroll.'
                : 'Mesmo fluxo de caixa aplicado em cada alternativa. Linha tracejada representa a SELIC.'
            }
            topic="wealthChart"
          >
            <LightweightSeriesChart
              data={currentChart.points as Array<Record<string, unknown>>}
              xKey="date"
              series={lwSeries}
              valueFormatter={(value) => formatCurrency(value)}
              height={380}
              ariaLabel="Gráfico 60fps de evolução do patrimônio"
            />
          </ChartFrame>
        ) : (
          <InteractiveSeriesChart
            title={
              chartMode === 'real'
                ? 'Evolucao do patrimonio em poder de compra'
                : 'Evolucao do patrimonio'
            }
            description={
              chartMode === 'real'
                ? 'Cada linha mostra quanto o mesmo fluxo de dinheiro teria valido em poder de compra do inicio do periodo.'
                : 'Cada linha mostra quanto o mesmo fluxo de dinheiro teria virado em cada alternativa. A linha tracejada representa a SELIC.'
            }
            data={currentChart.points}
            xKey="date"
            series={currentChart.series}
            referenceSeriesId={currentChart.reference_series_id}
            xTickFormatter={(value) => formatDate(String(value))}
            yTickFormatter={(value) => formatCurrency(value)}
            tooltipLabelFormatter={(value) => formatDate(String(value))}
            tooltipValueFormatter={(value) => formatCurrency(value)}
            heightClassName="h-[28rem]"
            enableDateFilter
            rebaseOnDateFilter
            helpTopic="wealthChart"
          />
        )
      ) : null}
      {view === 'risk' ? <InvestmentRiskReturnChart results={results} colors={colors} /> : null}
      {view === 'drawdown' ? <InvestmentDrawdownChart chart={chart} /> : null}
    </div>
  );
}
