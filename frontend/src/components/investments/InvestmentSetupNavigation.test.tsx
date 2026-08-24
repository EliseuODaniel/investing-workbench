import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import InvestmentSetupNavigation from './InvestmentSetupNavigation';

describe('InvestmentSetupNavigation', () => {
  it('bloqueia o avanço sem comparativos e anuncia a validação', () => {
    render(<InvestmentSetupNavigation activeStep="start" assetCount={0} isBusy={false} onStepChange={vi.fn()} onRun={vi.fn()} />);
    expect(screen.getByRole('alert')).toHaveTextContent('Selecione pelo menos um comparativo');
    expect(screen.getByRole('button', { name: 'Continuar' })).toBeDisabled();
  });

  it('navega para trás e usa um único CTA final', async () => {
    const user = userEvent.setup();
    const onStepChange = vi.fn();
    const onRun = vi.fn();
    render(<InvestmentSetupNavigation activeStep="review" assetCount={3} isBusy={false} onStepChange={onStepChange} onRun={onRun} />);
    expect(screen.getAllByRole('button')).toHaveLength(2);
    await user.click(screen.getByRole('button', { name: 'Anterior' }));
    expect(onStepChange).toHaveBeenCalledWith('scenario');
    await user.click(screen.getByRole('button', { name: 'Rodar estudo' }));
    expect(onRun).toHaveBeenCalledOnce();
  });
});
