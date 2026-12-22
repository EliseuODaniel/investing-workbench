import { CONTRACT_API_BASE_URL } from './contractApi';

export interface GrossUpRequest {
  initial_capital: number;
  holding_days: number;
  cdi_annual_pct: number;
  ipca_annual_pct: number;
  cdb_pct_cdi: number;
  lci_lca_pct_cdi: number;
  debenture_ipca_spread_pct: number;
  tesouro_selic_spread_pct: number;
  tesouro_ipca_spread_pct: number;
}

export interface GrossUpInstrumentRow {
  instrument_id: string;
  label: string;
  evidence_type: 'Produto Investível' | 'Tesouro Varejo' | 'Índice';
  tax_regime: string;
  gross_annual_rate_pct: number;
  ir_rate_pct: number;
  iof_rate_pct: number;
  gross_final_value: number;
  tax_paid_brl: number;
  net_final_value: number;
  net_profit_brl: number;
  effective_net_annual_pct: number;
  equivalent_cdb_pct_cdi: number;
  fgc_covered: boolean;
}

export interface GrossUpResponse {
  source: 'api' | 'local';
  holding_days: number;
  ir_bracket_pct: number;
  iof_pct: number;
  lci_equivalent_cdb_pct_cdi: number;
  debenture_equivalent_cdb_pct_cdi: number;
  winner_id: string;
  winner_label: string;
  rows: GrossUpInstrumentRow[];
}

export interface MarkToMarketStressRequest {
  initial_capital: number;
  real_rate_shock_bps: number;
  ipca_coupon_rate_pct: number;
  ipca_annual_pct: number;
  selic_annual_pct: number;
  modified_duration_years: number;
  holding_months: number;
}

export interface MarkToMarketAssetImpact {
  asset_id: string;
  label: string;
  duration_years: number;
  baseline_value_brl: number;
  stressed_value_brl: number;
  price_impact_pct: number;
  pnl_impact_brl: number;
}

export interface MarkToMarketStressResponse {
  source: 'api' | 'local';
  shock_bps: number;
  tesouro_ipca: MarkToMarketAssetImpact;
  tesouro_selic: MarkToMarketAssetImpact;
  spread_brl: number;
  concrete_verdict: string;
}

// Official Brazilian IOF regressive table for days 1..29 (Portaria MF 264/1999)
const IOF_TABLE_PCT: Record<number, number> = {
  1: 96, 2: 93, 3: 90, 4: 86, 5: 83, 6: 80, 7: 76, 8: 73, 9: 70, 10: 66,
  11: 63, 12: 60, 13: 56, 14: 53, 15: 50, 16: 46, 17: 43, 18: 40, 19: 36, 20: 33,
  21: 30, 22: 26, 23: 23, 24: 20, 25: 16, 26: 13, 27: 10, 28: 6, 29: 3,
};

export function getBrazilianIrRatePct(holdingDays: number): number {
  if (holdingDays <= 180) return 22.5;
  if (holdingDays <= 360) return 20.0;
  if (holdingDays <= 720) return 17.5;
  return 15.0;
}

export function getBrazilianIofRatePct(holdingDays: number): number {
  const days = Math.max(1, Math.floor(holdingDays));
  if (days >= 30) return 0;
  return IOF_TABLE_PCT[days] ?? 0;
}

function projectInstrument(params: {
  instrument_id: string;
  label: string;
  evidence_type: GrossUpInstrumentRow['evidence_type'];
  tax_regime: string;
  gross_annual_rate_pct: number;
  initial_capital: number;
  holding_days: number;
  cdi_annual_pct: number;
  tax_exempt: boolean;
  custody_fee_annual_pct?: number;
  fgc_covered: boolean;
}): GrossUpInstrumentRow {
  const years = Math.max(1, params.holding_days) / 365;
  const effectiveGrossAnnual =
    (1 + params.gross_annual_rate_pct / 100) * (1 - (params.custody_fee_annual_pct ?? 0) / 100) - 1;
  const grossFinal = params.initial_capital * Math.pow(1 + effectiveGrossAnnual, years);
  const grossProfit = Math.max(0, grossFinal - params.initial_capital);

  const iofPct = params.tax_exempt ? 0 : getBrazilianIofRatePct(params.holding_days);
  const irPct = params.tax_exempt ? 0 : getBrazilianIrRatePct(params.holding_days);

  const iofPaid = grossProfit * (iofPct / 100);
  const taxableAfterIof = Math.max(0, grossProfit - iofPaid);
  const irPaid = taxableAfterIof * (irPct / 100);
  const taxPaid = iofPaid + irPaid;

  const netFinal = grossFinal - taxPaid;
  const netProfit = netFinal - params.initial_capital;
  const netFactor = netFinal / Math.max(1, params.initial_capital);
  const effectiveNetAnnualPct = (Math.pow(netFactor, 1 / years) - 1) * 100;

  // Equivalent taxable CDB % CDI that produces the exact same net annual rate
  const cdbIr = getBrazilianIrRatePct(params.holding_days) / 100;
  const cdbIof = getBrazilianIofRatePct(params.holding_days) / 100;
  const netRetentionFactor = Math.max(0.01, (1 - cdbIof) * (1 - cdbIr));
  const equivalentGrossAnnualPct = effectiveNetAnnualPct / netRetentionFactor;
  const equivalentCdbPctCdi =
    params.cdi_annual_pct > 0 ? (equivalentGrossAnnualPct / params.cdi_annual_pct) * 100 : 0;

  return {
    instrument_id: params.instrument_id,
    label: params.label,
    evidence_type: params.evidence_type,
    tax_regime: params.tax_regime,
    gross_annual_rate_pct: Number(params.gross_annual_rate_pct.toFixed(2)),
    ir_rate_pct: irPct,
    iof_rate_pct: iofPct,
    gross_final_value: Number(grossFinal.toFixed(2)),
    tax_paid_brl: Number(taxPaid.toFixed(2)),
    net_final_value: Number(netFinal.toFixed(2)),
    net_profit_brl: Number(netProfit.toFixed(2)),
    effective_net_annual_pct: Number(effectiveNetAnnualPct.toFixed(2)),
    equivalent_cdb_pct_cdi: Number(equivalentCdbPctCdi.toFixed(1)),
    fgc_covered: params.fgc_covered,
  };
}

export function computeGrossUpLocally(req: GrossUpRequest): GrossUpResponse {
  const irPct = getBrazilianIrRatePct(req.holding_days);
  const iofPct = getBrazilianIofRatePct(req.holding_days);

  const cdbAnnual = req.cdi_annual_pct * (req.cdb_pct_cdi / 100);
  const lciAnnual = req.cdi_annual_pct * (req.lci_lca_pct_cdi / 100);
  const debentureAnnual =
    ((1 + req.ipca_annual_pct / 100) * (1 + req.debenture_ipca_spread_pct / 100) - 1) * 100;
  const tesouroSelicAnnual = req.cdi_annual_pct + req.tesouro_selic_spread_pct;
  const tesouroIpcaAnnual =
    ((1 + req.ipca_annual_pct / 100) * (1 + req.tesouro_ipca_spread_pct / 100) - 1) * 100;

  // B3 custody fee: 0.20% a.a. on Tesouro IPCA+; Tesouro Selic exempt up to R$ 10k (0.20% on excess)
  const tesouroSelicCustody = req.initial_capital > 10_000 ? 0.2 * ((req.initial_capital - 10_000) / req.initial_capital) : 0;

  const rows: GrossUpInstrumentRow[] = [
    projectInstrument({
      instrument_id: 'cdb',
      label: `CDB ${req.cdb_pct_cdi.toFixed(0)}% CDI`,
      evidence_type: 'Produto Investível',
      tax_regime: `IR ${irPct}%${iofPct > 0 ? ` + IOF ${iofPct}%` : ''}`,
      gross_annual_rate_pct: cdbAnnual,
      initial_capital: req.initial_capital,
      holding_days: req.holding_days,
      cdi_annual_pct: req.cdi_annual_pct,
      tax_exempt: false,
      fgc_covered: true,
    }),
    projectInstrument({
      instrument_id: 'lci_lca',
      label: `LCI / LCA ${req.lci_lca_pct_cdi.toFixed(0)}% CDI`,
      evidence_type: 'Produto Investível',
      tax_regime: 'Isento de IR/IOF (PF)',
      gross_annual_rate_pct: lciAnnual,
      initial_capital: req.initial_capital,
      holding_days: req.holding_days,
      cdi_annual_pct: req.cdi_annual_pct,
      tax_exempt: true,
      fgc_covered: true,
    }),
    projectInstrument({
      instrument_id: 'debenture_incentivada',
      label: `Debênture Incentivada IPCA + ${req.debenture_ipca_spread_pct.toFixed(2)}%`,
      evidence_type: 'Produto Investível',
      tax_regime: 'Isento de IR (Lei 12.431)',
      gross_annual_rate_pct: debentureAnnual,
      initial_capital: req.initial_capital,
      holding_days: req.holding_days,
      cdi_annual_pct: req.cdi_annual_pct,
      tax_exempt: true,
      fgc_covered: false,
    }),
    projectInstrument({
      instrument_id: 'tesouro_selic',
      label: `Tesouro Selic + ${req.tesouro_selic_spread_pct.toFixed(2)}%`,
      evidence_type: 'Tesouro Varejo',
      tax_regime: `IR ${irPct}% + custódia B3`,
      gross_annual_rate_pct: tesouroSelicAnnual,
      initial_capital: req.initial_capital,
      holding_days: req.holding_days,
      cdi_annual_pct: req.cdi_annual_pct,
      tax_exempt: false,
      custody_fee_annual_pct: tesouroSelicCustody,
      fgc_covered: false,
    }),
    projectInstrument({
      instrument_id: 'tesouro_ipca',
      label: `Tesouro IPCA+ ${req.tesouro_ipca_spread_pct.toFixed(2)}%`,
      evidence_type: 'Tesouro Varejo',
      tax_regime: `IR ${irPct}% + 0,20% B3`,
      gross_annual_rate_pct: tesouroIpcaAnnual,
      initial_capital: req.initial_capital,
      holding_days: req.holding_days,
      cdi_annual_pct: req.cdi_annual_pct,
      tax_exempt: false,
      custody_fee_annual_pct: 0.2,
      fgc_covered: false,
    }),
  ];

  const sorted = [...rows].sort((a, b) => b.net_final_value - a.net_final_value);
  const winner = sorted[0];
  const lciRow = rows.find((r) => r.instrument_id === 'lci_lca')!;
  const debRow = rows.find((r) => r.instrument_id === 'debenture_incentivada')!;

  return {
    source: 'local',
    holding_days: req.holding_days,
    ir_bracket_pct: irPct,
    iof_pct: iofPct,
    lci_equivalent_cdb_pct_cdi: lciRow.equivalent_cdb_pct_cdi,
    debenture_equivalent_cdb_pct_cdi: debRow.equivalent_cdb_pct_cdi,
    winner_id: winner.instrument_id,
    winner_label: winner.label,
    rows,
  };
}

export function computeMarkToMarketStressLocally(
  req: MarkToMarketStressRequest
): MarkToMarketStressResponse {
  const dy = req.real_rate_shock_bps / 10_000;
  const yearsHeld = Math.max(1, req.holding_months) / 12;

  // Baseline accrued carry before shock
  const ipcaAnnualFactor = (1 + req.ipca_annual_pct / 100) * (1 + req.ipca_coupon_rate_pct / 100);
  const ipcaBaseline = req.initial_capital * Math.pow(ipcaAnnualFactor, yearsHeld);
  const selicBaseline = req.initial_capital * Math.pow(1 + req.selic_annual_pct / 100, yearsHeld);

  // Duration + convexity approximation for zero-coupon / long IPCA+ bond
  const modDur = Math.max(0.5, req.modified_duration_years);
  const convexity = modDur * (modDur + 1);
  const rawPriceShock = -modDur * dy + 0.5 * convexity * dy * dy;
  const clampedIpcaShock = Math.max(-0.75, Math.min(1.5, rawPriceShock));
  const ipcaStressed = ipcaBaseline * (1 + clampedIpcaShock);

  // Tesouro Selic has near-zero duration (~0.04 yr for spread/LFT friction)
  const selicDur = 0.04;
  const selicShock = -selicDur * dy;
  const selicStressed = selicBaseline * (1 + selicShock);

  const ipcaImpactBrl = ipcaStressed - ipcaBaseline;
  const selicImpactBrl = selicStressed - selicBaseline;
  const spreadBrl = ipcaStressed - selicStressed;

  const absShock = Math.abs(req.real_rate_shock_bps);
  const dirLabel = req.real_rate_shock_bps > 0 ? 'alta' : req.real_rate_shock_bps < 0 ? 'queda' : 'estabilidade';
  const concreteVerdict =
    req.real_rate_shock_bps === 0
      ? `Sem choque na taxa real (0 bps), o Tesouro IPCA+ e o Tesouro Selic seguem apenas o carrego contratado em ${req.holding_months} meses.`
      : req.real_rate_shock_bps > 0
        ? `Com ${dirLabel} de +${absShock} bps na taxa real, o resgate antecipado do Tesouro IPCA+ (duration ${modDur.toFixed(1)}a) sofreria marcação a mercado de ${(clampedIpcaShock * 100).toFixed(1)}% (${ipcaImpactBrl >= 0 ? '+' : ''}R$ ${Math.round(ipcaImpactBrl).toLocaleString('pt-BR')}), enquanto o Tesouro Selic praticamente preserva o principal.`
        : `Com ${dirLabel} de -${absShock} bps na taxa real, o Tesouro IPCA+ (duration ${modDur.toFixed(1)}a) capturaria ganho de marcação a mercado de +${(clampedIpcaShock * 100).toFixed(1)}% (+R$ ${Math.round(ipcaImpactBrl).toLocaleString('pt-BR')}) acima do carrego.`;

  return {
    source: 'local',
    shock_bps: req.real_rate_shock_bps,
    tesouro_ipca: {
      asset_id: 'tesouro_ipca',
      label: `Tesouro IPCA+ (Duration ${modDur.toFixed(1)}a)`,
      duration_years: modDur,
      baseline_value_brl: Number(ipcaBaseline.toFixed(2)),
      stressed_value_brl: Number(ipcaStressed.toFixed(2)),
      price_impact_pct: Number((clampedIpcaShock * 100).toFixed(2)),
      pnl_impact_brl: Number(ipcaImpactBrl.toFixed(2)),
    },
    tesouro_selic: {
      asset_id: 'tesouro_selic',
      label: 'Tesouro Selic (Pós-fixado)',
      duration_years: selicDur,
      baseline_value_brl: Number(selicBaseline.toFixed(2)),
      stressed_value_brl: Number(selicStressed.toFixed(2)),
      price_impact_pct: Number((selicShock * 100).toFixed(2)),
      pnl_impact_brl: Number(selicImpactBrl.toFixed(2)),
    },
    spread_brl: Number(spreadBrl.toFixed(2)),
    concrete_verdict: concreteVerdict,
  };
}

function fixedIncomeEndpoint(path: string): string {
  const base = CONTRACT_API_BASE_URL.replace(/\/+$/, '');
  if (base.endsWith('/v1')) {
    return `${base}/fixed-income${path}`;
  }
  return `${base}/v1/fixed-income${path}`;
}

export async function fetchGrossUp(
  req: GrossUpRequest,
  signal?: AbortSignal
): Promise<GrossUpResponse> {
  const fallback = computeGrossUpLocally(req);
  try {
    const response = await fetch(fixedIncomeEndpoint('/gross-up'), {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: JSON.stringify(req),
      signal,
    });
    if (!response.ok) {
      return fallback;
    }
    const data = (await response.json()) as Partial<GrossUpResponse>;
    if (Array.isArray(data.rows) && data.rows.length > 0) {
      return {
        ...fallback,
        ...data,
        source: 'api',
      };
    }
    return fallback;
  } catch {
    return fallback;
  }
}

export async function fetchMarkToMarketStress(
  req: MarkToMarketStressRequest,
  signal?: AbortSignal
): Promise<MarkToMarketStressResponse> {
  const fallback = computeMarkToMarketStressLocally(req);
  try {
    const response = await fetch(fixedIncomeEndpoint('/mark-to-market-stress'), {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: JSON.stringify(req),
      signal,
    });
    if (!response.ok) {
      return fallback;
    }
    const data = (await response.json()) as Partial<MarkToMarketStressResponse>;
    if (data.tesouro_ipca && data.tesouro_selic) {
      return {
        ...fallback,
        ...data,
        source: 'api',
      };
    }
    return fallback;
  } catch {
    return fallback;
  }
}
