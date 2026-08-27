import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import BacktestForm from './BacktestForm';

vi.mock('./backtest-form/BacktestFormStepIndicator', () => ({
  default: () => null,
}));

vi.mock('./backtest-form/ConfigurationStep', () => ({
  default: ({ onNext, canProceed, blockingReason }: any) => (
    <div>
      {blockingReason ? <p>{blockingReason}</p> : null}
      <button type="button" onClick={onNext} disabled={!canProceed}>Avançar configuração</button>
    </div>
  ),
}));

vi.mock('./backtest-form/PeriodStep', () => ({
  default: ({ onNext, canProceed, blockingReason }: any) => (
    <div>
      {blockingReason ? <p>{blockingReason}</p> : null}
      <button type="button" onClick={onNext} disabled={!canProceed}>Avançar período</button>
    </div>
  ),
}));

vi.mock('./backtest-form/ReviewStep', () => ({
  default: ({ onRunBacktest, canRun, blockingReason }: any) => (
    <div>
      {blockingReason ? <p>{blockingReason}</p> : null}
      <button type="button" onClick={onRunBacktest} disabled={!canRun}>Executar</button>
    </div>
  ),
}));

const config = {
  name: 'base',
  display_name: 'Base',
  path: 'configs/base.yaml',
  strategies: ['strategy-a'],
};

const baseProps = {
  configs: [config],
  onConfigChange: vi.fn(),
  onRequestChange: vi.fn(),
  onRunBacktest: vi.fn(),
  isLoading: false,
};

describe('BacktestForm schema validation', () => {
  it('explains the first missing requirement', () => {
    render(
      <BacktestForm
        {...baseProps as any}
        selectedConfig={null}
        backtestRequest={{}}
      />
    );
    expect(screen.getByText('Selecione um perfil de configuração.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Avançar configuração' })).toBeDisabled();
  });

  it('rejects an end date before the start date', () => {
    render(
      <BacktestForm
        {...baseProps as any}
        selectedConfig={config as any}
        backtestRequest={{
          strategies: ['strategy-a'],
          start_date: '2026-08-01',
          end_date: '2026-07-01',
          initial_capital: 30_000,
        }}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Avançar configuração' }));
    expect(screen.getByText('A data final deve ser posterior à inicial.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Avançar período' })).toBeDisabled();
  });

  it('runs only after a valid draft reaches review', () => {
    const onRunBacktest = vi.fn();
    render(
      <BacktestForm
        {...baseProps as any}
        onRunBacktest={onRunBacktest}
        selectedConfig={config as any}
        backtestRequest={{
          strategies: ['strategy-a'],
          start_date: '2026-07-01',
          end_date: '2026-08-01',
          initial_capital: 30_000,
        }}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: 'Avançar configuração' }));
    fireEvent.click(screen.getByRole('button', { name: 'Avançar período' }));
    fireEvent.click(screen.getByRole('button', { name: 'Executar' }));
    expect(onRunBacktest).toHaveBeenCalledOnce();
  });
});
