import { useEffect, useMemo, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import {
  Activity,
  Calculator,
  CheckCircle2,
  Landmark,
  ShieldCheck,
  TrendingDown,
  TrendingUp,
} from 'lucide-react';
import {
  computeGrossUpLocally,
  computeMarkToMarketStressLocally,
  fetchGrossUp,
  fetchMarkToMarketStress,
  type GrossUpRequest,
  type GrossUpResponse,
  type MarkToMarketStressRequest,
  type MarkToMarketStressResponse,
} from '../lib/fixedIncomeApi';
import { formatCurrency } from '../lib/utils';
import { useAssistant } from './assistant/AssistantProvider';
import AssistantContextActions from './assistant/AssistantContextActions';
import Badge from './ui/Badge';
import Card from './ui/Card';

const HORIZON_PRESETS = [
  { label: '20 dias (IOF)', days: 20 },
  { label: '180 dias (IR 22,5%)', days: 180 },
  { label: '360 dias (IR 20%)', days: 360 },
  { label: '720 dias (IR 17,5%)', days: 720 },
  { label: '1.080 dias (IR 15%)', days: 1080 },
];

export default function FixedIncomeWorkspace() {
  const [searchParams, setSearchParams] = useSearchParams();
  const { syncStudyContext } = useAssistant();
  const [activeTab, setActiveTab] = useState<'gross-up' | 'stress'>(() =>
    searchParams.get('aba') === 'stress' ? 'stress' : 'gross-up'
  );

  useEffect(() => {
    const paramTab = searchParams.get('aba');
    if (paramTab === 'stress') {
      setActiveTab('stress');
    } else if (paramTab === 'gross-up') {
      setActiveTab('gross-up');
    }
  }, [searchParams]);

  const [grossUpReq, setGrossUpReq] = useState<GrossUpRequest>({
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

  const [stressReq, setStressReq] = useState<MarkToMarketStressRequest>({
    initial_capital: 100_000,
    real_rate_shock_bps: 150,
    ipca_coupon_rate_pct: 7.1,
    ipca_annual_pct: 4.5,
    selic_annual_pct: 14.25,
    modified_duration_years: 8.5,
    holding_months: 12,
  });

  const localGrossUp = useMemo(() => computeGrossUpLocally(grossUpReq), [grossUpReq]);
  const localStress = useMemo(() => computeMarkToMarketStressLocally(stressReq), [stressReq]);

  const [grossUpResult, setGrossUpResult] = useState<GrossUpResponse>(localGrossUp);
  const [stressResult, setStressResult] = useState<MarkToMarketStressResponse>(localStress);

  useEffect(() => {
    setGrossUpResult(localGrossUp);
    const controller = new AbortController();
    const timer = window.setTimeout(() => {
      void fetchGrossUp(grossUpReq, controller.signal).then((res) => {
        if (!controller.signal.aborted) {
          setGrossUpResult(res);
        }
      });
    }, 250);
    return () => {
      window.clearTimeout(timer);
      controller.abort();
    };
  }, [grossUpReq, localGrossUp]);

  useEffect(() => {
    setStressResult(localStress);
    const controller = new AbortController();
    const timer = window.setTimeout(() => {
      void fetchMarkToMarketStress(stressReq, controller.signal).then((res) => {
        if (!controller.signal.aborted) {
          setStressResult(res);
        }
      });
    }, 250);
    return () => {
      window.clearTimeout(timer);
      controller.abort();
    };
  }, [stressReq, localStress]);

  useEffect(() => {
    syncStudyContext({
      study_kind: 'fixed_income',
      surface_path: '/renda-fixa',
      title:
        activeTab === 'stress'
          ? `Estresse Marcação a Mercado (${stressReq.real_rate_shock_bps >= 0 ? '+' : ''}${stressReq.real_rate_shock_bps} bps)`
          : `Gross-Up Renda Fixa BR (${grossUpReq.holding_days}d · CDB ${grossUpReq.cdb_pct_cdi}% vs LCI ${grossUpReq.lci_lca_pct_cdi}%)`,
      asset_ids: ['CDB', 'LCI_LCA', 'DEBENTURE_INCENTIVADA', 'TESOURO_SELIC', 'TESOURO_IPCA'],
      metrics: {
        capital_brl: grossUpReq.initial_capital,
        holding_days: grossUpReq.holding_days,
        ir_bracket_pct: grossUpResult.ir_bracket_pct,
        lci_equiv_cdb_pct_cdi: grossUpResult.lci_equivalent_cdb_pct_cdi,
        winner: grossUpResult.winner_label,
        stress_shock_bps: stressReq.real_rate_shock_bps,
        ipca_mtm_impact_brl: stressResult.tesouro_ipca.pnl_impact_brl,
      },
      warnings: [],
    });
  }, [
    activeTab,
    grossUpReq.cdb_pct_cdi,
    grossUpReq.holding_days,
    grossUpReq.initial_capital,
    grossUpReq.lci_lca_pct_cdi,
    grossUpResult.ir_bracket_pct,
    grossUpResult.lci_equivalent_cdb_pct_cdi,
    grossUpResult.winner_label,
    stressReq.real_rate_shock_bps,
    stressResult.tesouro_ipca.pnl_impact_brl,
    syncStudyContext,
  ]);

  const setTab = (tab: 'gross-up' | 'stress') => {
    setActiveTab(tab);
    setSearchParams(tab === 'stress' ? { aba: 'stress' } : {});
  };

  return (
    <div className="min-w-0 max-w-full space-y-6">
      <header className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <div className="flex items-center gap-2">
            <Badge tone="info">Renda Fixa BR</Badge>
            <Badge tone="neutral">
              {grossUpResult.source === 'api' || stressResult.source === 'api'
                ? 'Motor Rust API'
                : 'Cálculo determinístico local'}
            </Badge>
          </div>
          <h2 className="mt-2 text-2xl font-semibold tracking-tight sm:text-3xl" style={{ color: 'var(--text)' }}>
            Renda Fixa Brasil — Gross-Up &amp; Marcação a Mercado
          </h2>
          <p className="prose-measure mt-1 text-sm" style={{ color: 'var(--muted)' }}>
            Compare taxas líquidas com IR regressivo, IOF e custódia B3, e simule o impacto de choques
            na taxa real em caso de resgate antecipado.
          </p>
        </div>

        <AssistantContextActions
          subject={
            activeTab === 'stress'
              ? `Estresse de marcação a mercado (${stressReq.real_rate_shock_bps} bps) no Tesouro IPCA+`
              : `Gross-Up Renda Fixa BR: CDB ${grossUpReq.cdb_pct_cdi}% vs LCI ${grossUpReq.lci_lca_pct_cdi}% CDI`
          }
        />
      </header>

      {/* Mode Switcher */}
      <div
        role="tablist"
        aria-label="Ferramentas de Renda Fixa BR"
        className="flex max-w-full flex-wrap gap-1 rounded-xl p-1 sm:inline-flex"
        style={{ backgroundColor: 'var(--surface-2)', border: '1px solid var(--border)' }}
      >
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === 'gross-up'}
          onClick={() => setTab('gross-up')}
          className="inline-flex min-h-10 items-center gap-2 rounded-lg px-4 text-sm font-medium transition"
          style={
            activeTab === 'gross-up'
              ? { backgroundColor: 'var(--surface)', color: 'var(--text)', boxShadow: 'var(--shadow-sm)' }
              : { color: 'var(--muted)' }
          }
        >
          <Calculator className="h-4 w-4" aria-hidden="true" />
          Calculadora Gross-Up (IR / IOF)
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === 'stress'}
          onClick={() => setTab('stress')}
          className="inline-flex min-h-10 items-center gap-2 rounded-lg px-4 text-sm font-medium transition"
          style={
            activeTab === 'stress'
              ? { backgroundColor: 'var(--surface)', color: 'var(--text)', boxShadow: 'var(--shadow-sm)' }
              : { color: 'var(--muted)' }
          }
        >
          <Activity className="h-4 w-4" aria-hidden="true" />
          Estresse Marcação a Mercado (Δbps)
        </button>
      </div>

      {activeTab === 'gross-up' ? (
        <div className="grid min-w-0 gap-6 xl:grid-cols-[minmax(19rem,0.9fr)_minmax(0,1.5fr)]">
          {/* Setup Panel */}
          <Card className="min-w-0 space-y-5 rounded-2xl p-5">
            <div className="flex items-center justify-between">
              <h3 className="text-base font-semibold" style={{ color: 'var(--text)' }}>
                Parâmetros do estudo
              </h3>
              <span className="font-mono-ticker text-xs" style={{ color: 'var(--muted)' }}>
                IR {grossUpResult.ir_bracket_pct}%{grossUpResult.iof_pct > 0 ? ` · IOF ${grossUpResult.iof_pct}%` : ''}
              </span>
            </div>

            <div className="grid gap-4 sm:grid-cols-2">
              <label className="block text-xs font-medium" style={{ color: 'var(--text-soft)' }}>
                Capital inicial (R$)
                <input
                  type="number"
                  min={1000}
                  step={5000}
                  value={grossUpReq.initial_capital}
                  onChange={(e) =>
                    setGrossUpReq((prev) => ({
                      ...prev,
                      initial_capital: Math.max(100, Number(e.target.value) || 0),
                    }))
                  }
                  className="form-input mt-1.5 font-mono-ticker"
                />
              </label>

              <label className="block text-xs font-medium" style={{ color: 'var(--text-soft)' }}>
                Prazo (dias corridos)
                <input
                  type="number"
                  min={1}
                  max={7300}
                  value={grossUpReq.holding_days}
                  onChange={(e) =>
                    setGrossUpReq((prev) => ({
                      ...prev,
                      holding_days: Math.max(1, Number(e.target.value) || 1),
                    }))
                  }
                  className="form-input mt-1.5 font-mono-ticker"
                />
              </label>
            </div>

            <div className="flex flex-wrap gap-1.5">
              {HORIZON_PRESETS.map((preset) => (
                <button
                  key={preset.days}
                  type="button"
                  onClick={() => setGrossUpReq((prev) => ({ ...prev, holding_days: preset.days }))}
                  className="rounded-lg px-2.5 py-1 text-xs font-medium transition"
                  style={
                    grossUpReq.holding_days === preset.days
                      ? {
                          backgroundColor: 'var(--accent-soft)',
                          color: 'var(--accent)',
                          border: '1px solid var(--accent-ring)',
                        }
                      : {
                          backgroundColor: 'var(--surface-2)',
                          color: 'var(--text-soft)',
                          border: '1px solid var(--border)',
                        }
                  }
                >
                  {preset.label}
                </button>
              ))}
            </div>

            <div className="grid gap-3 border-t pt-4 sm:grid-cols-2" style={{ borderColor: 'var(--border)' }}>
              <label className="block text-xs font-medium" style={{ color: 'var(--text-soft)' }}>
                CDI anual (%)
                <input
                  type="number"
                  step={0.25}
                  value={grossUpReq.cdi_annual_pct}
                  onChange={(e) =>
                    setGrossUpReq((prev) => ({ ...prev, cdi_annual_pct: Number(e.target.value) || 0 }))
                  }
                  className="form-input mt-1 font-mono-ticker"
                />
              </label>
              <label className="block text-xs font-medium" style={{ color: 'var(--text-soft)' }}>
                IPCA projetado (% a.a.)
                <input
                  type="number"
                  step={0.1}
                  value={grossUpReq.ipca_annual_pct}
                  onChange={(e) =>
                    setGrossUpReq((prev) => ({ ...prev, ipca_annual_pct: Number(e.target.value) || 0 }))
                  }
                  className="form-input mt-1 font-mono-ticker"
                />
              </label>
              <label className="block text-xs font-medium" style={{ color: 'var(--text-soft)' }}>
                CDB (% do CDI)
                <input
                  type="number"
                  step={1}
                  value={grossUpReq.cdb_pct_cdi}
                  onChange={(e) =>
                    setGrossUpReq((prev) => ({ ...prev, cdb_pct_cdi: Number(e.target.value) || 0 }))
                  }
                  className="form-input mt-1 font-mono-ticker"
                />
              </label>
              <label className="block text-xs font-medium" style={{ color: 'var(--text-soft)' }}>
                LCI / LCA (% do CDI, isenta)
                <input
                  type="number"
                  step={1}
                  value={grossUpReq.lci_lca_pct_cdi}
                  onChange={(e) =>
                    setGrossUpReq((prev) => ({ ...prev, lci_lca_pct_cdi: Number(e.target.value) || 0 }))
                  }
                  className="form-input mt-1 font-mono-ticker"
                />
              </label>
              <label className="block text-xs font-medium" style={{ color: 'var(--text-soft)' }}>
                Debênture Incentivada (IPCA + %)
                <input
                  type="number"
                  step={0.1}
                  value={grossUpReq.debenture_ipca_spread_pct}
                  onChange={(e) =>
                    setGrossUpReq((prev) => ({
                      ...prev,
                      debenture_ipca_spread_pct: Number(e.target.value) || 0,
                    }))
                  }
                  className="form-input mt-1 font-mono-ticker"
                />
              </label>
              <label className="block text-xs font-medium" style={{ color: 'var(--text-soft)' }}>
                Tesouro IPCA+ (juro real %)
                <input
                  type="number"
                  step={0.1}
                  value={grossUpReq.tesouro_ipca_spread_pct}
                  onChange={(e) =>
                    setGrossUpReq((prev) => ({
                      ...prev,
                      tesouro_ipca_spread_pct: Number(e.target.value) || 0,
                    }))
                  }
                  className="form-input mt-1 font-mono-ticker"
                />
              </label>
            </div>
          </Card>

          {/* Gross-Up Verdict & Table */}
          <div className="min-w-0 space-y-4">
            {/* Concrete-First Verdict */}
            <div className="grid gap-3 sm:grid-cols-3">
              <Card className="rounded-2xl p-4">
                <div className="text-xs font-medium" style={{ color: 'var(--muted)' }}>
                  LCI/LCA {grossUpReq.lci_lca_pct_cdi}% equivale a um CDB de
                </div>
                <div
                  className="kpi-value font-mono-ticker mt-1.5 text-2xl font-bold"
                  style={{ color: 'var(--accent)' }}
                  data-testid="lci-equivalent-cdb"
                >
                  {grossUpResult.lci_equivalent_cdb_pct_cdi.toFixed(1)}% CDI
                </div>
                <div className="mt-1 text-xs" style={{ color: 'var(--muted)' }}>
                  No prazo de {grossUpReq.holding_days} dias (IR {grossUpResult.ir_bracket_pct}%)
                </div>
              </Card>

              <Card className="rounded-2xl p-4">
                <div className="text-xs font-medium" style={{ color: 'var(--muted)' }}>
                  Debênture Incentivada equivale a
                </div>
                <div
                  className="kpi-value font-mono-ticker mt-1.5 text-2xl font-bold"
                  style={{ color: 'var(--success)' }}
                >
                  {grossUpResult.debenture_equivalent_cdb_pct_cdi.toFixed(1)}% CDI
                </div>
                <div className="mt-1 text-xs" style={{ color: 'var(--muted)' }}>
                  Isenção Lei 12.431 (sem cobertura FGC)
                </div>
              </Card>

              <Card className="rounded-2xl p-4">
                <div className="flex items-center gap-1.5 text-xs font-medium" style={{ color: 'var(--muted)' }}>
                  <CheckCircle2 className="h-3.5 w-3.5" style={{ color: 'var(--success)' }} />
                  Maior retorno líquido
                </div>
                <div className="mt-1.5 text-base font-semibold" style={{ color: 'var(--text)' }}>
                  {grossUpResult.winner_label}
                </div>
                <div className="mt-1 text-xs" style={{ color: 'var(--muted)' }}>
                  Sobre {formatCurrency(grossUpReq.initial_capital)} aplicados
                </div>
              </Card>
            </div>

            {/* Comparison Table */}
            <Card padded={false} className="min-w-0 max-w-full overflow-hidden rounded-2xl">
              <div className="w-full max-w-full overflow-x-auto">
                <table className="min-w-full text-sm">
                  <thead style={{ backgroundColor: 'var(--surface-2)', borderBottom: '1px solid var(--border)' }}>
                    <tr className="text-left text-xs uppercase tracking-wider" style={{ color: 'var(--muted)' }}>
                      <th className="px-4 py-3">Título</th>
                      <th className="px-4 py-3">Tributação</th>
                      <th className="px-4 py-3 text-right">Taxa líq. a.a.</th>
                      <th className="px-4 py-3 text-right">Equiv. CDB</th>
                      <th className="px-4 py-3 text-right">Imposto (R$)</th>
                      <th className="px-4 py-3 text-right">Valor líquido</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y" style={{ borderColor: 'var(--border)' }}>
                    {grossUpResult.rows.map((row) => {
                      const isWinner = row.instrument_id === grossUpResult.winner_id;
                      return (
                        <tr
                          key={row.instrument_id}
                          style={isWinner ? { backgroundColor: 'var(--accent-soft)' } : undefined}
                        >
                          <td className="px-4 py-3">
                            <div className="flex items-center gap-2 font-semibold" style={{ color: 'var(--text)' }}>
                              <span>{row.label}</span>
                              {row.fgc_covered ? (
                                <span
                                  className="inline-flex items-center gap-0.5 rounded px-1.5 py-0.5 text-[10px] font-medium"
                                  style={{ backgroundColor: 'var(--success-soft)', color: 'var(--success)' }}
                                  title="Elegível ao FGC até R$ 250 mil por CPF/instituição"
                                >
                                  <ShieldCheck className="h-3 w-3" /> FGC
                                </span>
                              ) : null}
                            </div>
                            <div className="mt-0.5 text-[11px]" style={{ color: 'var(--muted)' }}>
                              {row.evidence_type} · Bruto {row.gross_annual_rate_pct.toFixed(2)}% a.a.
                            </div>
                          </td>
                          <td className="px-4 py-3 text-xs" style={{ color: 'var(--text-soft)' }}>
                            {row.tax_regime}
                          </td>
                          <td className="kpi-value font-mono-ticker px-4 py-3 text-right font-semibold" style={{ color: 'var(--text)' }}>
                            {row.effective_net_annual_pct.toFixed(2)}%
                          </td>
                          <td className="kpi-value font-mono-ticker px-4 py-3 text-right" style={{ color: 'var(--accent)' }}>
                            {row.equivalent_cdb_pct_cdi.toFixed(1)}% CDI
                          </td>
                          <td className="kpi-value font-mono-ticker px-4 py-3 text-right" style={{ color: 'var(--muted)' }}>
                            {formatCurrency(row.tax_paid_brl)}
                          </td>
                          <td className="kpi-value font-mono-ticker px-4 py-3 text-right font-semibold" style={{ color: 'var(--text)' }}>
                            <div>{formatCurrency(row.net_final_value)}</div>
                            <div className="text-[11px] font-normal" style={{ color: 'var(--success)' }}>
                              +{formatCurrency(row.net_profit_brl)}
                            </div>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </Card>
          </div>
        </div>
      ) : (
        /* Mark-to-Market Early Redemption Stress Simulator */
        <div className="grid min-w-0 gap-6 xl:grid-cols-[minmax(19rem,0.9fr)_minmax(0,1.5fr)]">
          <Card className="min-w-0 space-y-5 rounded-2xl p-5">
            <div>
              <h3 className="text-base font-semibold" style={{ color: 'var(--text)' }}>
                Choque na curva de juros reais (NTN-B)
              </h3>
              <p className="mt-1 text-xs" style={{ color: 'var(--muted)' }}>
                Arraste o controle para simular abertura (+) ou fechamento (-) na taxa real de mercado
                no resgate antecipado.
              </p>
            </div>

            <div className="space-y-2">
              <div className="flex items-center justify-between text-xs font-medium">
                <span style={{ color: 'var(--text-soft)' }}>Choque de taxa real (Δbps)</span>
                <span
                  className="font-mono-ticker rounded-md px-2 py-0.5 text-sm font-bold"
                  style={{
                    backgroundColor:
                      stressReq.real_rate_shock_bps > 0
                        ? 'var(--danger-soft)'
                        : stressReq.real_rate_shock_bps < 0
                          ? 'var(--success-soft)'
                          : 'var(--surface-2)',
                    color:
                      stressReq.real_rate_shock_bps > 0
                        ? 'var(--danger)'
                        : stressReq.real_rate_shock_bps < 0
                          ? 'var(--success)'
                          : 'var(--text)',
                  }}
                  data-testid="mtm-shock-value"
                >
                  {stressReq.real_rate_shock_bps > 0 ? '+' : ''}
                  {stressReq.real_rate_shock_bps} bps ({(stressReq.real_rate_shock_bps / 100).toFixed(2)} p.p.)
                </span>
              </div>

              <input
                type="range"
                aria-label="Choque de taxa real em pontos-base"
                min={-300}
                max={300}
                step={25}
                value={stressReq.real_rate_shock_bps}
                onChange={(e) =>
                  setStressReq((prev) => ({
                    ...prev,
                    real_rate_shock_bps: Number(e.target.value),
                  }))
                }
                className="w-full accent-[var(--accent)]"
              />
              <div className="flex justify-between font-mono-ticker text-[11px]" style={{ color: 'var(--muted)' }}>
                <span>-300 bps (fechamento)</span>
                <span>0 bps</span>
                <span>+300 bps (abertura)</span>
              </div>
            </div>

            <div className="grid gap-3 border-t pt-4 sm:grid-cols-2" style={{ borderColor: 'var(--border)' }}>
              <label className="block text-xs font-medium" style={{ color: 'var(--text-soft)' }}>
                Capital investido (R$)
                <input
                  type="number"
                  min={1000}
                  step={10000}
                  value={stressReq.initial_capital}
                  onChange={(e) =>
                    setStressReq((prev) => ({
                      ...prev,
                      initial_capital: Math.max(100, Number(e.target.value) || 0),
                    }))
                  }
                  className="form-input mt-1 font-mono-ticker"
                />
              </label>

              <label className="block text-xs font-medium" style={{ color: 'var(--text-soft)' }}>
                Duration modificada (anos)
                <input
                  type="number"
                  min={1}
                  max={25}
                  step={0.5}
                  value={stressReq.modified_duration_years}
                  onChange={(e) =>
                    setStressReq((prev) => ({
                      ...prev,
                      modified_duration_years: Math.max(0.5, Number(e.target.value) || 1),
                    }))
                  }
                  className="form-input mt-1 font-mono-ticker"
                />
              </label>

              <label className="block text-xs font-medium" style={{ color: 'var(--text-soft)' }}>
                Meses até resgate antecipado
                <input
                  type="number"
                  min={1}
                  max={120}
                  value={stressReq.holding_months}
                  onChange={(e) =>
                    setStressReq((prev) => ({
                      ...prev,
                      holding_months: Math.max(1, Number(e.target.value) || 1),
                    }))
                  }
                  className="form-input mt-1 font-mono-ticker"
                />
              </label>

              <label className="block text-xs font-medium" style={{ color: 'var(--text-soft)' }}>
                Taxa contratada IPCA+ (% a.a.)
                <input
                  type="number"
                  step={0.1}
                  value={stressReq.ipca_coupon_rate_pct}
                  onChange={(e) =>
                    setStressReq((prev) => ({
                      ...prev,
                      ipca_coupon_rate_pct: Number(e.target.value) || 0,
                    }))
                  }
                  className="form-input mt-1 font-mono-ticker"
                />
              </label>
            </div>
          </Card>

          <div className="space-y-4">
            {/* Concrete-First Verdict in Reais */}
            <Card className="rounded-2xl p-5">
              <div className="flex items-start gap-3">
                <span
                  className="mt-0.5 grid h-9 w-9 shrink-0 place-items-center rounded-xl"
                  style={{
                    backgroundColor:
                      stressResult.tesouro_ipca.pnl_impact_brl < 0
                        ? 'var(--danger-soft)'
                        : 'var(--success-soft)',
                    color:
                      stressResult.tesouro_ipca.pnl_impact_brl < 0
                        ? 'var(--danger)'
                        : 'var(--success)',
                  }}
                >
                  {stressResult.tesouro_ipca.pnl_impact_brl < 0 ? (
                    <TrendingDown className="h-5 w-5" />
                  ) : (
                    <TrendingUp className="h-5 w-5" />
                  )}
                </span>
                <div>
                  <div className="text-xs font-semibold uppercase tracking-wider" style={{ color: 'var(--muted)' }}>
                    Veredito em Reais (Marcação a Mercado)
                  </div>
                  <p className="prose-measure mt-1.5 text-sm leading-relaxed" style={{ color: 'var(--text)' }}>
                    {stressResult.concrete_verdict}
                  </p>
                </div>
              </div>
            </Card>

            {/* Side-by-Side IPCA+ vs Selic */}
            <div className="grid gap-4 md:grid-cols-2">
              {[stressResult.tesouro_ipca, stressResult.tesouro_selic].map((item) => {
                const isNegative = item.pnl_impact_brl < 0;
                return (
                  <Card key={item.asset_id} className="rounded-2xl p-5">
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2">
                        <Landmark className="h-4 w-4" style={{ color: 'var(--accent)' }} />
                        <h4 className="text-sm font-semibold" style={{ color: 'var(--text)' }}>
                          {item.label}
                        </h4>
                      </div>
                      <Badge tone={item.asset_id === 'tesouro_ipca' ? 'warning' : 'success'}>
                        Dur. {item.duration_years.toFixed(2)}a
                      </Badge>
                    </div>

                    <div className="mt-4 grid grid-cols-2 gap-3 text-xs">
                      <div className="rounded-xl p-3" style={{ backgroundColor: 'var(--surface-2)' }}>
                        <div style={{ color: 'var(--muted)' }}>Sem choque (carrego)</div>
                        <div className="kpi-value font-mono-ticker mt-1 text-base font-semibold" style={{ color: 'var(--text)' }}>
                          {formatCurrency(item.baseline_value_brl)}
                        </div>
                      </div>
                      <div className="rounded-xl p-3" style={{ backgroundColor: 'var(--surface-2)' }}>
                        <div style={{ color: 'var(--muted)' }}>Com choque ({stressReq.real_rate_shock_bps} bps)</div>
                        <div
                          className="kpi-value font-mono-ticker mt-1 text-base font-semibold"
                          style={{ color: isNegative ? 'var(--danger)' : 'var(--success)' }}
                        >
                          {formatCurrency(item.stressed_value_brl)}
                        </div>
                      </div>
                    </div>

                    <div
                      className="mt-3 flex items-center justify-between rounded-xl px-3 py-2 text-xs"
                      style={{
                        backgroundColor: isNegative ? 'var(--danger-soft)' : 'var(--success-soft)',
                        color: isNegative ? 'var(--danger)' : 'var(--success)',
                      }}
                    >
                      <span>Impacto de marcação no preço</span>
                      <strong className="kpi-value font-mono-ticker">
                        {item.price_impact_pct >= 0 ? '+' : ''}
                        {item.price_impact_pct.toFixed(2)}% ({item.pnl_impact_brl >= 0 ? '+' : ''}
                        {formatCurrency(item.pnl_impact_brl)})
                      </strong>
                    </div>
                  </Card>
                );
              })}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
