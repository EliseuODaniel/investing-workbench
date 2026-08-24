import { describe, expect, it } from 'vitest';
import { BENCHMARK_AMBER_HIGH_CONTRAST, STRATEGY_PALETTE } from './chartSeries';
import { toTradeTimestamp } from '../components/charts-tabbed/utils';

describe('paleta de gráficos', () => {
  it('mantém 12 cores de estratégia sem repetição', () => {
    expect(STRATEGY_PALETTE).toHaveLength(12);
    expect(new Set(STRATEGY_PALETTE).size).toBe(12);
  });

  it('usa o âmbar legível definido para benchmarks', () => {
    expect(BENCHMARK_AMBER_HIGH_CONTRAST).toBe('#d97706');
  });
});

describe('datas de negociações', () => {
  it('converte datas válidas e descarta valores inválidos', () => {
    expect(toTradeTimestamp('2025-01-02')).toBe(Date.parse('2025-01-02'));
    expect(toTradeTimestamp('data-inválida')).toBeNull();
  });
});
