import { CartesianGrid, Cell, ResponsiveContainer, Scatter, ScatterChart, Tooltip, XAxis, YAxis } from 'recharts';
import type { InvestmentComparisonResultPayload } from '../../types/api';
import { formatPercent } from '../../lib/utils';
import ChartFrame from '../charts/ChartFrame';

interface InvestmentRiskReturnChartProps {
  results: InvestmentComparisonResultPayload[];
  colors: Map<string, string>;
}

interface RiskReturnPoint {
  id: string;
  label: string;
  volatility: number;
  realReturn: number;
  drawdown: number;
  color: string;
}

export default function InvestmentRiskReturnChart({ results, colors }: InvestmentRiskReturnChartProps) {
  const points: RiskReturnPoint[] = results
    .filter((row) => Number.isFinite(row.annual_volatility) && Number.isFinite(row.real_cagr))
    .map((row) => ({
      id: row.instrument_id,
      label: row.label,
      volatility: row.annual_volatility * 100,
      realReturn: row.real_cagr * 100,
      drawdown: row.max_drawdown,
      color: colors.get(row.instrument_id) ?? '#2563eb',
    }));

  if (points.length === 0) {
    return <div className="rounded-xl border border-dashed border-gray-300 p-6 text-sm text-gray-500 dark:border-gray-700">Sem dados suficientes para comparar risco e retorno.</div>;
  }

  return (
    <ChartFrame
      title="Retorno real e volatilidade"
      subtitle="Mais à esquerda significa menor oscilação histórica. Mais acima significa maior retorno real anualizado."
      topic="riskReturn"
      dataTable={
        <table className="min-w-full text-left text-xs">
          <thead><tr className="border-b border-gray-200 dark:border-gray-700"><th scope="col" className="px-2 py-2">Alternativa</th><th scope="col" className="px-2 py-2">Volatilidade</th><th scope="col" className="px-2 py-2">CAGR real</th><th scope="col" className="px-2 py-2">Drawdown</th></tr></thead>
          <tbody>{points.map((point) => <tr key={point.id} className="border-b border-gray-100 dark:border-gray-800"><th scope="row" className="px-2 py-2 font-medium">{point.label}</th><td className="px-2 py-2">{formatPercent(point.volatility / 100)}</td><td className="px-2 py-2">{formatPercent(point.realReturn / 100)}</td><td className="px-2 py-2">{formatPercent(point.drawdown)}</td></tr>)}</tbody>
        </table>
      }
    >
      <div className="h-[24rem]">
        <ResponsiveContainer width="100%" height="100%">
          <ScatterChart margin={{ top: 12, right: 16, bottom: 20, left: 4 }} title="Retorno real e volatilidade" desc="Dispersão das alternativas por volatilidade e retorno real anualizado.">
            <CartesianGrid strokeDasharray="3 3" opacity={0.2} />
            <XAxis type="number" dataKey="volatility" name="Volatilidade" unit="%" tick={{ fontSize: 12 }} label={{ value: 'Volatilidade anual', position: 'insideBottom', offset: -12 }} />
            <YAxis type="number" dataKey="realReturn" name="CAGR real" unit="%" tick={{ fontSize: 12 }} width={64} />
            <Tooltip
              cursor={{ strokeDasharray: '3 3' }}
              content={({ active, payload }) => {
                const point = payload?.[0]?.payload as RiskReturnPoint | undefined;
                if (!active || !point) return null;
                return <div role="status" aria-live="polite" className="rounded-xl bg-gray-950 px-4 py-3 text-sm text-white shadow-xl"><strong>{point.label}</strong><div className="mt-2">Retorno real: {point.realReturn.toFixed(2)}%</div><div>Volatilidade: {point.volatility.toFixed(2)}%</div><div>Drawdown: {formatPercent(point.drawdown)}</div></div>;
              }}
            />
            <Scatter data={points}>
              {points.map((point) => <Cell key={point.id} fill={point.color} stroke={point.color} />)}
            </Scatter>
          </ScatterChart>
        </ResponsiveContainer>
      </div>
    </ChartFrame>
  );
}
