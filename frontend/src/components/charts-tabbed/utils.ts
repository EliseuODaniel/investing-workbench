import { BENCHMARK_PALETTE, STRATEGY_PALETTE } from '../../lib/chartSeries';

const strategyColors = [...STRATEGY_PALETTE] as string[];

const benchmarkColors = [...BENCHMARK_PALETTE] as string[];

export function getStrategyColorFactory(strategyNames: string[]) {
  return (strategyName: string) => {
    const strategyIndex = strategyNames.indexOf(strategyName);
    const safeIndex = strategyIndex >= 0 ? strategyIndex : 0;
    return strategyColors[safeIndex % strategyColors.length];
  };
}

export function getBenchmarkColorFactory(benchmarkNames: string[]) {
  return (benchmarkName: string) => {
    if (benchmarkName === 'Buy & Hold') {
      return '#9333ea';
    }
    const benchmarkIndex = benchmarkNames.indexOf(benchmarkName);
    const safeIndex = benchmarkIndex >= 0 ? benchmarkIndex : 0;
    return benchmarkColors[safeIndex % benchmarkColors.length];
  };
}

export function formatCurrency(value: number) {
  return new Intl.NumberFormat('pt-BR', {
    style: 'currency',
    currency: 'BRL',
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(value);
}

export function formatPercent(value: number) {
  return `${(value * 100).toFixed(2)}%`;
}

export function toNumber(
  value: number | string | readonly (number | string)[] | undefined | null,
) {
  if (Array.isArray(value)) {
    return toNumber(value[0]);
  }
  if (typeof value === 'number') {
    return value;
  }
  if (typeof value === 'string') {
    const parsed = Number.parseFloat(value);
    return Number.isFinite(parsed) ? parsed : 0;
  }
  return 0;
}

export function toTradeTimestamp(value: Date | string | number): number | null {
  const timestamp = value instanceof Date ? value.getTime() : new Date(value).getTime();
  return Number.isFinite(timestamp) ? timestamp : null;
}
