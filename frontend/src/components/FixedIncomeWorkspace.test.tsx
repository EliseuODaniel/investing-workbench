import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import FixedIncomeWorkspace from './FixedIncomeWorkspace';
import {
  computeGrossUpLocally,
  computeMarkToMarketStressLocally,
  getBrazilianIofRatePct,
  getBrazilianIrRatePct,
} from '../lib/fixedIncomeApi';

describe('FixedIncomeWorkspace', () => {
  it('computes exact Brazilian IR brackets and IOF regressive rates', () => {
    expect(getBrazilianIrRatePct(100)).toBe(22.5);
    expect(getBrazilianIrRatePct(250)).toBe(20.0);
    expect(getBrazilianIrRatePct(500)).toBe(17.5);
    expect(getBrazilianIrRatePct(800)).toBe(15.0);

    expect(getBrazilianIofRatePct(1)).toBe(96);
    expect(getBrazilianIofRatePct(15)).toBe(50);
    expect(getBrazilianIofRatePct(30)).toBe(0);
  });

  it('renders Gross-Up calculator and updates equivalent CDB when switching horizon presets', async () => {
    const user = userEvent.setup();
    render(
      <MemoryRouter initialEntries={['/renda-fixa']}>
        <FixedIncomeWorkspace />
      </MemoryRouter>
    );

    expect(screen.getByText(/Renda Fixa Brasil/i)).toBeInTheDocument();
    const initialEquiv = screen.getByTestId('lci-equivalent-cdb').textContent;
    expect(initialEquiv).toContain('% CDI');

    // Switch to 180 days (IR 22.5% -> tax-exempt LCI needs higher CDB equivalent)
    await user.click(screen.getByRole('button', { name: /180 dias/i }));
    const shortEquiv = screen.getByTestId('lci-equivalent-cdb').textContent;
    expect(shortEquiv).not.toBe(initialEquiv);
  });

  it('switches to Mark-to-Market Stress Simulator and updates impact on real-rate shock slider', async () => {
    const user = userEvent.setup();
    render(
      <MemoryRouter initialEntries={['/renda-fixa']}>
        <FixedIncomeWorkspace />
      </MemoryRouter>
    );

    await user.click(screen.getByRole('tab', { name: /Estresse Marcação a Mercado/i }));
    expect(screen.getByText(/Veredito em Reais/i)).toBeInTheDocument();

    const slider = screen.getByLabelText(/Choque de taxa real em pontos-base/i);
    fireEvent.change(slider, { target: { value: '-200' } });

    expect(screen.getByTestId('mtm-shock-value').textContent).toContain('-200 bps');

    // Deterministic math sanity check
    const positiveShock = computeMarkToMarketStressLocally({
      initial_capital: 100_000,
      real_rate_shock_bps: 150,
      ipca_coupon_rate_pct: 7.0,
      ipca_annual_pct: 4.5,
      selic_annual_pct: 14.0,
      modified_duration_years: 8.5,
      holding_months: 12,
    });
    expect(positiveShock.tesouro_ipca.pnl_impact_brl).toBeLessThan(0);
    expect(Math.abs(positiveShock.tesouro_selic.pnl_impact_brl)).toBeLessThan(
      Math.abs(positiveShock.tesouro_ipca.pnl_impact_brl)
    );

    const grossUp = computeGrossUpLocally({
      initial_capital: 100_000,
      holding_days: 730,
      cdi_annual_pct: 14.25,
      ipca_annual_pct: 4.5,
      cdb_pct_cdi: 110,
      lci_lca_pct_cdi: 92,
      debenture_ipca_spread_pct: 7.2,
      tesouro_selic_spread_pct: 0.08,
      tesouro_ipca_spread_pct: 7.1,
    });
    expect(grossUp.rows.length).toBe(5);
    expect(grossUp.lci_equivalent_cdb_pct_cdi).toBeGreaterThan(100);
  });
});
