import { Area, AreaChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts';
import type { InvestmentComparisonChartPayload } from '../../types/api';
import { buildDrawdownSeriesFromEquity } from '../../lib/chartSeries';
import { formatDate } from '../../lib/utils';
import ChartFrame from '../charts/ChartFrame';
import { InteractiveSeriesTooltipContent } from '../charts/InteractiveSeriesChart';
import type { ChartTooltipEntry } from '../../lib/chartTooltip';

interface InvestmentDrawdownChartProps {
  chart: InvestmentComparisonChartPayload;
}

export default function InvestmentDrawdownChart({ chart }: InvestmentDrawdownChartProps) {
  const series = chart.series.filter((item) => chart.points.some((point) => typeof point[item.id] === 'number'));
  const data = buildDrawdownSeriesFromEquity(chart.points, series.map((item) => item.id));
  const definitions = new Map(series.map((item) => [`${item.id}_drawdown`, { ...item, id: `${item.id}_drawdown`, label: item.label } ]));

  if (data.length === 0 || series.length === 0) {
    return <div className="rounded-xl border border-dashed border-gray-300 p-6 text-sm text-gray-500 dark:border-gray-700">Sem dados suficientes para mostrar as quedas.</div>;
  }

  return (
    <ChartFrame
      title="Quedas desde o pico anterior"
      subtitle="A linha zero representa um novo pico. Valores abaixo dela mostram a profundidade da queda."
      topic="drawdown"
      dataTable={
        <table className="min-w-full text-left text-xs">
          <thead><tr className="border-b border-gray-200 dark:border-gray-700"><th scope="col" className="px-2 py-2">Data</th>{series.map((item) => <th key={item.id} scope="col" className="px-2 py-2">{item.label}</th>)}</tr></thead>
          <tbody>{data.slice(-60).map((row, index) => <tr key={`${String(row.date)}-${index}`} className="border-b border-gray-100 dark:border-gray-800"><th scope="row" className="whitespace-nowrap px-2 py-2 font-medium">{formatDate(String(row.date))}</th>{series.map((item) => <td key={item.id} className="px-2 py-2">{Number(row[`${item.id}_drawdown`] ?? 0).toFixed(2)}%</td>)}</tr>)}</tbody>
        </table>
      }
    >
      <div className="h-[24rem]">
        <ResponsiveContainer width="100%" height="100%">
          <AreaChart data={data} title="Quedas desde o pico anterior" desc="Evolução percentual do drawdown das alternativas ao longo do tempo.">
            <CartesianGrid strokeDasharray="3 3" opacity={0.2} />
            <XAxis dataKey="date" minTickGap={24} tick={{ fontSize: 12 }} tickFormatter={(value) => formatDate(String(value))} />
            <YAxis width={64} tick={{ fontSize: 12 }} tickFormatter={(value) => `${Number(value).toFixed(0)}%`} domain={['dataMin', 0]} />
            <Tooltip content={({ active, label, payload }) => <InteractiveSeriesTooltipContent active={active} label={label} payload={(payload as readonly ChartTooltipEntry[] | undefined) ?? []} seriesById={definitions} labelFormatter={(value) => formatDate(String(value))} valueFormatter={(value) => `${value.toFixed(2)}%`} />} />
            {series.map((item) => <Area key={item.id} type="monotone" dataKey={`${item.id}_drawdown`} name={item.label} stroke={item.color} fill={item.color} fillOpacity={0.06} strokeWidth={item.dashed ? 1.5 : 2} strokeDasharray={item.dashed ? '6 6' : undefined} dot={false} connectNulls={false} />)}
          </AreaChart>
        </ResponsiveContainer>
      </div>
    </ChartFrame>
  );
}
