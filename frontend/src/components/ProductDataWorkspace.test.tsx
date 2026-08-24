import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { apiClient } from '../lib/api';
import ProductDataWorkspace from './ProductDataWorkspace';

vi.mock('./investments/InvestmentProductDataPlanPanel', () => ({
  default: () => <div>Plano administrativo carregado</div>,
}));

describe('ProductDataWorkspace', () => {
  beforeEach(() => vi.mocked(apiClient.getInvestmentCatalog).mockReset());

  it('carrega o plano sem depender de Investimentos', async () => {
    vi.mocked(apiClient.getInvestmentCatalog).mockResolvedValue({ product_data_plan: { title: 'Plano' } } as never);
    render(<ProductDataWorkspace />);
    expect(await screen.findByText('Plano administrativo carregado')).toBeInTheDocument();
  });

  it('oferece retry quando o catálogo falha', async () => {
    const user = userEvent.setup();
    vi.mocked(apiClient.getInvestmentCatalog)
      .mockRejectedValueOnce(new Error('network'))
      .mockResolvedValueOnce({ product_data_plan: { title: 'Plano' } } as never);
    render(<ProductDataWorkspace />);
    await user.click(await screen.findByRole('button', { name: /tentar novamente/i }));
    expect(await screen.findByText('Plano administrativo carregado')).toBeInTheDocument();
  });
});
