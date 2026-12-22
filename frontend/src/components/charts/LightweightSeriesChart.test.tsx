import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import LightweightSeriesChart from './LightweightSeriesChart';

vi.mock('lightweight-charts', () => ({
  ColorType: { Solid: 'solid' },
  LineStyle: { Solid: 0, Dashed: 2 },
  LineSeries: 'LineSeries',
  AreaSeries: 'AreaSeries',
  createSeriesMarkers: vi.fn(),
  createChart: vi.fn(() => ({
    addSeries: vi.fn(() => ({ setData: vi.fn() })),
    timeScale: vi.fn(() => ({ fitContent: vi.fn() })),
    applyOptions: vi.fn(),
    remove: vi.fn(),
  })),
}));

describe('LightweightSeriesChart', () => {
  const sampleData = [
    { date: '2024-01-02', BOVA11: 10000, SELIC: 10000 },
    { date: '2024-06-03', BOVA11: 11200, SELIC: 10550 },
    { date: '2024-12-30', BOVA11: 12450, SELIC: 11100 },
  ];

  const sampleSeries = [
    { id: 'BOVA11', label: 'BOVA11', color: '#0a84ff' },
    { id: 'SELIC', label: 'SELIC', color: '#30d158', dashed: true },
  ];

  it('renders interactive legend, latest values, and toggles series visibility', async () => {
    const user = userEvent.setup();
    render(
      <LightweightSeriesChart
        data={sampleData}
        series={sampleSeries}
        markers={[
          { time: '2024-06-03', position: 'belowBar', color: '#30d158', shape: 'arrowUp', text: 'C' },
        ]}
        valueFormatter={(v) => `R$ ${v}`}
      />
    );

    expect(screen.getByTestId('lightweight-chart-canvas')).toBeInTheDocument();
    const bovaBtn = screen.getByRole('button', { name: /BOVA11/i });
    expect(bovaBtn).toHaveAttribute('aria-pressed', 'true');

    await user.click(bovaBtn);
    expect(bovaBtn).toHaveAttribute('aria-pressed', 'false');
  });

  it('shows empty state when data array is empty', () => {
    render(<LightweightSeriesChart data={[]} series={sampleSeries} />);
    expect(screen.getByText(/Sem pontos suficientes/i)).toBeInTheDocument();
  });
});
