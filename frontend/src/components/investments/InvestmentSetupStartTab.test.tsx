import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import InvestmentSetupStartTab from './InvestmentSetupStartTab';

const marketExplorer = {
  title: 'Explorador de mercado',
  plain_language_summary: 'Resumo do universo para iniciar comparações.',
  category_lists: [],
  product_type_facets: [],
  risk_facets: [],
  region_facets: [],
  ranking_backlog: [],
};

const presetGroups = [
  {
    label: 'Renda fixa guiada',
    description: 'Estudos de juros e duration.',
    presets: [
      {
        preset_id: 'fixed_income_ipca_vs_cdi',
        label: 'IPCA+ vs CDI',
        description: 'Compara renda fixa por duration com inflação.',
        asset_ids: ['CDI_INDEX', 'IPCA_INDEX'],
        goal_label: 'Proteger e comparar renda fixa.',
        default_start_date: '2015-01-01',
        default_benchmark_ids: ['selic_cash'],
      },
    ],
  },
];

describe('InvestmentSetupStartTab', () => {
  it('renders guided and manual entry modes and invokes selection callbacks', async () => {
    const user = userEvent.setup();
    const onChooseGuided = vi.fn();
    const onChooseManual = vi.fn();
    const onApplyPreset = vi.fn();
    const onClearManualSelection = vi.fn();
    const onReturnToGuided = vi.fn();

    render(
      <InvestmentSetupStartTab
        entryMode="guided"
        presetGroups={presetGroups}
        selectedPresetId="fixed_income_ipca_vs_cdi"
        marketExplorer={marketExplorer}
        onChooseGuided={onChooseGuided}
        onChooseManual={onChooseManual}
        onApplyPreset={onApplyPreset}
        onClearManualSelection={onClearManualSelection}
        onReturnToGuided={onReturnToGuided}
      />
    );

    expect(screen.getByText('1. Escolha como quer começar')).toBeTruthy();
    // Banner movido para Avançado → Organizador pessoal
    expect(screen.getByText(/Ferramentas pessoais/)).toBeTruthy();
    expect(screen.getByRole('button', { name: /Organizador pessoal/ })).toBeTruthy();
    // Organizer e product plan foram removidos do passo 1
    expect(screen.queryByText('Plano pos-roadmap de dados de produto')).toBeNull();
    expect(screen.queryByText('Manifesto local de dados externos')).toBeNull();
    expect(screen.queryByText('Paridade Investidor Facil')).toBeNull();
    // Market explorer agora está atrás de disclosure
    expect(screen.getByText('Explorar mercado (opcional)')).toBeTruthy();
    expect(screen.getByRole('button', { name: /Quero um estudo pronto/i })).toBeTruthy();
    expect(screen.getByRole('button', { name: /Quero montar manualmente/i })).toBeTruthy();

    await user.click(screen.getByRole('button', { name: /Quero montar manualmente/i }));
    expect(onChooseManual).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole('button', { name: /Quero um estudo pronto/i }));
    expect(onChooseGuided).toHaveBeenCalledTimes(1);

    const presetButton = screen.getByText('IPCA+ vs CDI').closest('button');
    expect(presetButton).not.toBeNull();
    await user.click(presetButton!);
    expect(onApplyPreset).toHaveBeenCalledTimes(1);
  });

  it('navigates to organizer when banner is clicked', async () => {
    const user = userEvent.setup();
    const handler = vi.fn();
    window.addEventListener('investing-workbench:navigate-advanced-tool', handler as EventListener);

    render(
      <InvestmentSetupStartTab
        entryMode="guided"
        presetGroups={presetGroups}
        selectedPresetId="fixed_income_ipca_vs_cdi"
        marketExplorer={marketExplorer}
        onChooseGuided={vi.fn()}
        onChooseManual={vi.fn()}
        onApplyPreset={vi.fn()}
        onClearManualSelection={vi.fn()}
        onReturnToGuided={vi.fn()}
      />
    );

    await user.click(screen.getByRole('button', { name: /Organizador pessoal/ }));
    expect(handler).toHaveBeenCalledOnce();
    const detail = (handler.mock.calls[0][0] as CustomEvent).detail;
    expect(detail.tool).toBe('organizer');

    window.removeEventListener('investing-workbench:navigate-advanced-tool', handler as EventListener);
  });

  it('invokes apply preset and manual reset callbacks', async () => {
    const user = userEvent.setup();
    const onApplyPreset = vi.fn();
    const onClearManualSelection = vi.fn();
    const onReturnToGuided = vi.fn();

    render(
      <InvestmentSetupStartTab
        entryMode="manual"
        presetGroups={presetGroups}
        selectedPresetId="fixed_income_ipca_vs_cdi"
        marketExplorer={marketExplorer}
        onChooseGuided={vi.fn()}
        onChooseManual={vi.fn()}
        onApplyPreset={onApplyPreset}
        onClearManualSelection={onClearManualSelection}
        onReturnToGuided={onReturnToGuided}
      />
    );

    await user.click(screen.getByRole('button', { name: 'Limpar seleção atual' }));
    expect(onClearManualSelection).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole('button', { name: 'Voltar para estudos prontos' }));
    expect(onReturnToGuided).toHaveBeenCalledTimes(1);
  });
});
