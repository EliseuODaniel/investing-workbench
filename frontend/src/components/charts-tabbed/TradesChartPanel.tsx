import { useMemo } from 'react';
import {
  CartesianGrid,
  ResponsiveContainer,
  Scatter,
  ScatterChart,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import dayjs from 'dayjs';
import SeriesLegendButtons from '../charts/SeriesLegendButtons';
import { useSeriesLegendState } from '../../hooks/useSeriesLegendState';
import { TradesChartPanelProps } from './types';
import type { TradeScatterPoint } from './types';
import { formatCurrency, toTradeTimestamp } from './utils';

export default function TradesChartPanel({
  results,
  visibleStrategies,
  tradesData,
  getStrategyColor,
}: TradesChartPanelProps) {
  const legendItems = useMemo(
    () =>
      Object.keys(results)
        .filter((strategyName) => visibleStrategies.includes(strategyName))
        .map((strategyName) => ({
          id: strategyName,
          label: strategyName,
          color: getStrategyColor(strategyName),
        })),
    [getStrategyColor, results, visibleStrategies]
  );
  const { activeSeriesId, hiddenSeriesIds, toggleSeries } = useSeriesLegendState(
    legendItems.map((item) => item.id)
  );
  const hiddenSeriesSet = useMemo(() => new Set(hiddenSeriesIds), [hiddenSeriesIds]);
  const tradesByStrategy = useMemo(() => {
    const map = new Map<string, Array<Omit<TradeScatterPoint, 'timestamp'> & { timestamp: number }>>();
    for (const trade of tradesData) {
      const timestamp = toTradeTimestamp(trade.timestamp as unknown as Date | string | number);
      if (timestamp === null) continue;
      const normalizedTrade = { ...trade, timestamp };
      const arr = map.get(trade.strategy);
      if (arr) arr.push(normalizedTrade);
      else map.set(trade.strategy, [normalizedTrade]);
    }
    return map;
  }, [tradesData]);

  return (
    <div>
      <div className="h-96">
        <ResponsiveContainer width="100%" height="100%">
          <ScatterChart>
            <CartesianGrid strokeDasharray="3 3" stroke="#e5e7eb" />
            <XAxis
              dataKey="timestamp"
              tick={{ fontSize: 12 }}
              stroke="#6b7280"
              type="number"
              scale="time"
              domain={['dataMin', 'dataMax']}
              tickFormatter={(value: number | string | Date) => dayjs(value as number | string | Date).format('DD/MM/YY')}
            />
            <YAxis
              tick={{ fontSize: 12 }}
              stroke="#6b7280"
              tickFormatter={formatCurrency}
              domain={['dataMin - 1000', 'dataMax + 1000']}
            />
            <Tooltip
              cursor={{ strokeDasharray: '3 3' }}
              content={({ active, payload }) => {
                if (!active || !payload || payload.length === 0) {
                  return null;
                }

                const data = payload[0].payload as (typeof tradesData)[number];
                return (
                  <div className="rounded-xl border border-slate-700/40 bg-slate-950/95 px-4 py-3 text-sm text-slate-100 shadow-xl">
                    <p className="font-semibold" style={{ color: getStrategyColor(data.strategy) }}>{data.strategy}</p>
                    <p>{dayjs(data.timestamp as unknown as Date | number | string).format('DD/MM/YYYY')}</p>
                    <p>Preço: {formatCurrency(data.price)}</p>
                    <p>Ação: {data.action === 'BUY' ? 'Compra' : data.action === 'SELL' ? 'Venda' : data.action}</p>
                    <p>PnL: {formatCurrency(data.pnl)}</p>
                    <p>Camada: {data.layer}</p>
                  </div>
                );
              }}
            />

            {Object.entries(results).map(([strategyName]) =>
              visibleStrategies.includes(strategyName) ? (
                <Scatter
                  key={strategyName}
                  name={strategyName}
                  data={tradesByStrategy.get(strategyName) ?? []}
                  hide={hiddenSeriesSet.has(strategyName)}
                  fill={getStrategyColor(strategyName)}
                  fillOpacity={activeSeriesId === null || activeSeriesId === strategyName ? 1 : 0.18}
                />
              ) : null
            )}
          </ScatterChart>
        </ResponsiveContainer>
      </div>

      <SeriesLegendButtons
        items={legendItems}
        activeSeriesId={activeSeriesId}
        hiddenSeriesIds={hiddenSeriesIds}
        onToggle={toggleSeries}
      />
    </div>
  );
}
