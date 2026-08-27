import type { MonteCarloStrategySummary } from '../../types/api';
import { formatPercent } from '../../lib/utils';
import ChartFrame from '../charts/ChartFrame';
import { DefinitionTooltip } from '../ui/Help';

interface MonteCarloIntervalChartProps {
  summaries: MonteCarloStrategySummary[];
}

export default function MonteCarloIntervalChart({ summaries }: MonteCarloIntervalChartProps) {
  const values = summaries.flatMap((item) => [item.percentile_05_total_return, item.median_total_return, item.percentile_95_total_return, item.actual_total_return]);
  const min = Math.min(0, ...values);
  const max = Math.max(0, ...values);
  const span = max - min || 1;
  const position = (value: number) => `${((value - min) / span) * 100}%`;

  return (
    <ChartFrame
      title="Faixa de resultados simulados"
      subtitle="A linha vai do cenário P5 ao P95. O ponto cheio é a mediana; o contorno mostra o resultado observado."
      topic="monteCarlo"
      dataTable={
        <table className="min-w-full text-left text-xs">
          <thead><tr className="border-b border-gray-200 dark:border-gray-700"><th scope="col" className="px-2 py-2">Estratégia</th><th scope="col" className="px-2 py-2">P5</th><th scope="col" className="px-2 py-2">Mediana</th><th scope="col" className="px-2 py-2">P95</th><th scope="col" className="px-2 py-2">Observado</th></tr></thead>
          <tbody>{summaries.map((item) => <tr key={item.strategy_name} className="border-b border-gray-100 dark:border-gray-800"><th scope="row" className="px-2 py-2 font-medium">{item.strategy_name}</th><td className="px-2 py-2">{formatPercent(item.percentile_05_total_return)}</td><td className="px-2 py-2">{formatPercent(item.median_total_return)}</td><td className="px-2 py-2">{formatPercent(item.percentile_95_total_return)}</td><td className="px-2 py-2">{formatPercent(item.actual_total_return)}</td></tr>)}</tbody>
        </table>
      }
    >
      <div className="space-y-5" role="img" aria-label="Intervalos de retorno simulado por estratégia">
        <div className="relative ml-28 h-6 text-xs text-gray-500 dark:text-gray-400">
          <span className="absolute left-0">{formatPercent(min)}</span>
          <span className="absolute right-0">{formatPercent(max)}</span>
          {min < 0 && max > 0 ? <span className="absolute -translate-x-1/2" style={{ left: position(0) }}>0%</span> : null}
        </div>
        {summaries.map((item) => (
          <div key={item.strategy_name} className="grid grid-cols-[6.5rem_1fr] items-center gap-4">
            <div className="truncate text-right text-sm font-medium text-gray-700 dark:text-gray-200" title={item.strategy_name}>{item.strategy_name}</div>
            <div className="relative h-9 rounded-lg bg-gray-50 dark:bg-gray-800/70">
              {min < 0 && max > 0 ? <span className="absolute inset-y-0 w-px bg-gray-300 dark:bg-gray-600" style={{ left: position(0) }} aria-hidden="true" /> : null}
              <span className="absolute top-1/2 h-1.5 -translate-y-1/2 rounded-full bg-primary-200 dark:bg-primary-900" style={{ left: position(item.percentile_05_total_return), width: `calc(${position(item.percentile_95_total_return)} - ${position(item.percentile_05_total_return)})` }} aria-hidden="true" />
              <DefinitionTooltip label={`Mediana: ${formatPercent(item.median_total_return)}`}><button type="button" className="absolute top-1/2 h-4 w-4 -translate-x-1/2 -translate-y-1/2 rounded-full bg-primary-700 ring-2 ring-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:bg-primary-300 dark:ring-gray-900" style={{ left: position(item.median_total_return) }} aria-label={`${item.strategy_name}, mediana ${formatPercent(item.median_total_return)}`} /></DefinitionTooltip>
              <DefinitionTooltip label={`Observado: ${formatPercent(item.actual_total_return)}`}><button type="button" className="absolute top-1/2 h-5 w-5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-gray-950 bg-transparent focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:border-white" style={{ left: position(item.actual_total_return) }} aria-label={`${item.strategy_name}, resultado observado ${formatPercent(item.actual_total_return)}`} /></DefinitionTooltip>
            </div>
          </div>
        ))}
      </div>
    </ChartFrame>
  );
}
