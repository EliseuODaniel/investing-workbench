import { useMemo, useState } from 'react';
import {
  CartesianGrid,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import LightweightSeriesChart, {
  type LightweightSeriesConfig,
  type LightweightTradeMarker,
} from '../charts/LightweightSeriesChart';
import SeriesLegendButtons from '../charts/SeriesLegendButtons';
import { useSeriesLegendState } from '../../hooks/useSeriesLegendState';
import { EquityChartPanelProps } from './types';
import { formatCurrency, toNumber } from './utils';
import { InteractiveSeriesTooltipContent } from '../charts/InteractiveSeriesChart';
import type { ChartTooltipEntry } from '../../lib/chartTooltip';

export default function EquityChartPanel({
  results,
  benchmarks,
  visibleStrategies,
  visibleBenchmarks,
  equityData,
  getStrategyColor,
  getBenchmarkColor,
}: EquityChartPanelProps) {
  const [renderer, setRenderer] = useState<'canvas' | 'recharts'>('canvas');

  const legendItems = useMemo(() => {
    const strategyItems = Object.entries(results)
      .filter(([strategyName]) => visibleStrategies.includes(strategyName))
      .map(([strategyName]) => ({
        id: strategyName,
        label: strategyName,
        color: getStrategyColor(strategyName),
      }));

    const benchmarkItems = [
      ...(visibleBenchmarks.includes('Buy & Hold')
        ? [{ id: 'Buy & Hold', label: 'Buy & Hold', color: getBenchmarkColor('Buy & Hold') }]
        : []),
      ...Object.keys(benchmarks ?? {})
        .filter((name) => visibleBenchmarks.includes(name))
        .map((name) => ({
          id: name,
          label: name,
          color: getBenchmarkColor(name),
        })),
    ];

    return [...strategyItems, ...benchmarkItems];
  }, [benchmarks, getBenchmarkColor, getStrategyColor, results, visibleBenchmarks, visibleStrategies]);

  const { activeSeriesId, hiddenSeriesIds, toggleSeries } = useSeriesLegendState(
    legendItems.map((item) => item.id)
  );
  const hiddenSeriesSet = useMemo(() => new Set(hiddenSeriesIds), [hiddenSeriesIds]);
  const seriesById = useMemo(
    () => new Map(legendItems.map((item) => [item.id, item])),
    [legendItems]
  );

  const lwSeries = useMemo<LightweightSeriesConfig[]>(
    () =>
      legendItems.map((item) => ({
        id: item.id,
        label: item.label,
        color: item.color,
        dashed: item.id === 'Buy & Hold' || Boolean(benchmarks && item.id in benchmarks),
      })),
    [benchmarks, legendItems]
  );

  const tradeMarkers = useMemo<LightweightTradeMarker[]>(() => {
    const primaryStrategy = visibleStrategies[0];
    if (!primaryStrategy || !results[primaryStrategy]) return [];
    const trades = results[primaryStrategy].trades ?? [];
    return trades.slice(0, 120).map((trade) => {
      const isBuy = String(trade.action ?? '').toLowerCase().includes('buy') ||
        String(trade.action ?? '').toLowerCase().includes('compra');
      return {
        time: String(trade.timestamp ?? ''),
        position: isBuy ? 'belowBar' : 'aboveBar',
        color: isBuy ? '#30d158' : '#ff453a',
        shape: isBuy ? 'arrowUp' : 'arrowDown',
        text: isBuy ? 'C' : 'V',
      };
    });
  }, [results, visibleStrategies]);

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-end">
        <button
          type="button"
          onClick={() => setRenderer((prev) => (prev === 'canvas' ? 'recharts' : 'canvas'))}
          className="rounded-lg px-2.5 py-1 text-[11px] font-medium"
          style={{
            backgroundColor: 'var(--surface-2)',
            border: '1px solid var(--border)',
            color: 'var(--muted)',
          }}
        >
          {renderer === 'canvas' ? 'Canvas 60fps + Sinais' : 'Gráfico clássico'}
        </button>
      </div>

      {renderer === 'canvas' ? (
        <LightweightSeriesChart
          data={equityData as Array<Record<string, unknown>>}
          xKey="timestamp"
          series={lwSeries}
          markers={tradeMarkers}
          valueFormatter={(value) => formatCurrency(value)}
          height={384}
          ariaLabel="Curva de patrimônio do simulador com marcadores de operação"
        />
      ) : (
        <div>
          <div className="h-96">
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={equityData}>
                <CartesianGrid strokeDasharray="3 3" stroke="#e5e7eb" />
                <XAxis dataKey="date" tick={{ fontSize: 12 }} stroke="#6b7280" />
                <YAxis tick={{ fontSize: 12 }} stroke="#6b7280" tickFormatter={formatCurrency} />
                <Tooltip
                  content={({ active, label, payload }) => (
                    <InteractiveSeriesTooltipContent
                      active={active}
                      label={label}
                      payload={payload as readonly ChartTooltipEntry[]}
                      seriesById={seriesById}
                      valueFormatter={(value) => formatCurrency(toNumber(value))}
                    />
                  )}
                />

                {Object.entries(results).map(([strategyName]) =>
                  visibleStrategies.includes(strategyName) ? (
                    <Line
                      key={strategyName}
                      type="monotone"
                      dataKey={strategyName}
                      hide={hiddenSeriesSet.has(strategyName)}
                      stroke={getStrategyColor(strategyName)}
                      strokeWidth={activeSeriesId === strategyName ? 4 : 2}
                      opacity={activeSeriesId === null || activeSeriesId === strategyName ? 1 : 0.18}
                      dot={false}
                      name={strategyName}
                      connectNulls={false}
                    />
                  ) : null
                )}

                {visibleBenchmarks.includes('Buy & Hold') && (
                  <Line
                    type="monotone"
                    dataKey="Buy & Hold"
                    hide={hiddenSeriesSet.has('Buy & Hold')}
                    stroke={getBenchmarkColor('Buy & Hold')}
                    strokeWidth={activeSeriesId === 'Buy & Hold' ? 4 : 2}
                    opacity={activeSeriesId === null || activeSeriesId === 'Buy & Hold' ? 1 : 0.18}
                    strokeDasharray="5 5"
                    dot={false}
                    name="Buy & Hold"
                    connectNulls={false}
                  />
                )}

                {benchmarks &&
                  Object.entries(benchmarks).map(([name]) =>
                    visibleBenchmarks.includes(name) ? (
                      <Line
                        key={name}
                        type="monotone"
                        dataKey={name}
                        hide={hiddenSeriesSet.has(name)}
                        stroke={getBenchmarkColor(name)}
                        strokeWidth={activeSeriesId === name ? 4 : 2}
                        opacity={activeSeriesId === null || activeSeriesId === name ? 1 : 0.18}
                        strokeDasharray="5 5"
                        dot={false}
                        name={name}
                        connectNulls={false}
                      />
                    ) : null
                  )}
              </LineChart>
            </ResponsiveContainer>
          </div>

          <div className="mt-4">
            <SeriesLegendButtons
              items={legendItems}
              activeSeriesId={activeSeriesId}
              hiddenSeriesIds={hiddenSeriesIds}
              onToggle={toggleSeries}
            />
          </div>
        </div>
      )}
    </div>
  );
}
