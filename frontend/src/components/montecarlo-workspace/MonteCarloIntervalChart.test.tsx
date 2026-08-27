import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import type { MonteCarloStrategySummary } from '../../types/api';
import MonteCarloIntervalChart from './MonteCarloIntervalChart';

const summary: MonteCarloStrategySummary = {
  strategy_name: 'Estratégia simples',
  trade_count: 80,
  simulation_count: 1_000,
  method: 'bootstrap',
  actual_final_equity: 12_000,
  actual_total_return: 0.2,
  actual_max_drawdown: -0.15,
  loss_probability: 0.2,
  ruin_probability: 0.01,
  percentile_05_final_equity: 8_000,
  median_final_equity: 11_000,
  percentile_95_final_equity: 16_000,
  percentile_05_total_return: -0.2,
  median_total_return: 0.1,
  percentile_95_total_return: 0.6,
  percentile_05_max_drawdown: -0.4,
  median_max_drawdown: -0.2,
  percentile_95_max_drawdown: -0.08,
  worst_final_equity: 5_000,
  best_final_equity: 21_000,
  warnings: [],
};

describe('MonteCarloIntervalChart', () => {
  it('represents simulated uncertainty as an interval and exposes exact values', () => {
    render(<MonteCarloIntervalChart summaries={[summary]} />);

    expect(screen.getByRole('img', { name: 'Intervalos de retorno simulado por estratégia' })).toBeTruthy();
    expect(screen.getByRole('button', { name: /mediana 10,00%/ })).toBeTruthy();
    expect(screen.getByRole('button', { name: /resultado observado 20,00%/ })).toBeTruthy();
    expect(screen.getByText('Ver dados do gráfico')).toBeTruthy();
  });
});
