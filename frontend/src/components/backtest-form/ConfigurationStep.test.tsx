import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import ConfigurationStep from './ConfigurationStep';

describe('ConfigurationStep', () => {
  it('keeps strategy help behind the information action', async () => {
    const user = userEvent.setup();

    render(
      <ConfigurationStep
        configs={[
          {
            name: 'test',
            path: 'configs/test.yaml',
            display_name: 'Test',
            strategies: ['Simple Martingale'],
          },
        ]}
        selectedConfig={{
          name: 'test',
          path: 'configs/test.yaml',
          display_name: 'Test',
          strategies: ['Simple Martingale'],
        }}
        backtestRequest={{ strategies: [] }}
        onConfigChange={vi.fn()}
        onRequestChange={vi.fn()}
        onNext={vi.fn()}
        canProceed={false}
        isLoading={false}
      />
    );

    await user.click(screen.getByRole('button', { name: 'Info sobre Simple Martingale' }));
    expect(screen.getByText(/Faz compras em camadas nas quedas/i)).toBeTruthy();
    expect(screen.queryByText(/Escolha as estratégias com menos chute/i)).toBeNull();
  });
});
