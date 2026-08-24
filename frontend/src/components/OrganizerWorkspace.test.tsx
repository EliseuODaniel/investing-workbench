import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { apiClient } from '../lib/api';
import OrganizerWorkspace from './OrganizerWorkspace';

vi.mock('./investments/InvestmentOrganizerParityPanel', () => ({ default: () => <div>Organizador carregado</div> }));

describe('OrganizerWorkspace', () => {
  beforeEach(() => vi.mocked(apiClient.getInvestmentCatalog).mockReset());

  it('é autossuficiente e recupera uma falha de carregamento', async () => {
    const user = userEvent.setup();
    vi.mocked(apiClient.getInvestmentCatalog)
      .mockRejectedValueOnce(new Error('network'))
      .mockResolvedValueOnce({ investor_easy_parity: { title: 'Organizador' } } as never);
    render(<OrganizerWorkspace />);
    expect(await screen.findByRole('alert')).toHaveTextContent('Não foi possível carregar');
    await user.click(screen.getByRole('button', { name: /tentar novamente/i }));
    expect(await screen.findByText('Organizador carregado')).toBeInTheDocument();
  });
});
