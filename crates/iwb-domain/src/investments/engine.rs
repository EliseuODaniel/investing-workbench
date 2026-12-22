use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::calendar::bvmf_sessions;
use crate::error::{DomainError, DomainResult};

use super::catalog::{find_catalog_instrument, EvidenceType};

/// A time-indexed price or equity series.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DatedSeries {
    pub dates: Vec<NaiveDate>,
    pub values: Vec<f64>,
}

impl DatedSeries {
    pub fn new(dates: Vec<NaiveDate>, values: Vec<f64>) -> DomainResult<Self> {
        if dates.len() != values.len() {
            return Err(DomainError::InvalidInput(
                "dates and values must have equal length".into(),
            ));
        }
        if dates.is_empty() {
            return Err(DomainError::InvalidInput("series cannot be empty".into()));
        }
        Ok(Self { dates, values })
    }

    pub fn len(&self) -> usize {
        self.dates.len()
    }

    pub fn is_empty(&self) -> bool {
        self.dates.is_empty()
    }

    pub fn first_date(&self) -> NaiveDate {
        self.dates[0]
    }

    pub fn last_date(&self) -> NaiveDate {
        *self.dates.last().expect("non-empty")
    }

    pub fn last_value(&self) -> f64 {
        *self.values.last().expect("non-empty")
    }
}

/// Monthly IPCA rate row `(year, month, rate)`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct IpcaMonthlyRow {
    pub year: i32,
    pub month: u32,
    pub rate: f64,
}

/// Build the equal cash-flow contribution schedule: `initial_capital` on the first session,
/// plus `monthly_contribution` on the first session of each subsequent calendar month.
pub fn build_contribution_schedule(
    dates: &[NaiveDate],
    initial_capital: f64,
    monthly_contribution: f64,
) -> BTreeMap<NaiveDate, f64> {
    let mut schedule = BTreeMap::new();
    if dates.is_empty() {
        return schedule;
    }
    let first = dates[0];
    schedule.insert(first, initial_capital);
    if monthly_contribution <= 0.0 {
        return schedule;
    }
    let mut seen = BTreeSet::new();
    seen.insert((first.year(), first.month()));
    for &dt in &dates[1..] {
        let ym = (dt.year(), dt.month());
        if seen.insert(ym) {
            *schedule.entry(dt).or_insert(0.0) += monthly_contribution;
        }
    }
    schedule
}

/// Simulate buy-and-hold with equal cash-flow aportes on a price series.
pub fn simulate_buy_and_hold_with_aportes(
    prices: &DatedSeries,
    start_date: NaiveDate,
    initial_capital: f64,
    monthly_contribution: f64,
) -> DomainResult<(DatedSeries, DatedSeries)> {
    let mut filtered_dates = Vec::new();
    let mut filtered_prices = Vec::new();
    for (&dt, &px) in prices.dates.iter().zip(prices.values.iter()) {
        if dt >= start_date {
            filtered_dates.push(dt);
            filtered_prices.push(px);
        }
    }
    if filtered_dates.is_empty() {
        return Err(DomainError::InvalidInput(
            "Nao ha sessoes disponiveis para o periodo escolhido.".into(),
        ));
    }

    let schedule =
        build_contribution_schedule(&filtered_dates, initial_capital, monthly_contribution);
    let mut units = 0.0_f64;
    let mut equity_values = Vec::with_capacity(filtered_dates.len());
    let mut flow_values = Vec::with_capacity(filtered_dates.len());

    for (&dt, &price) in filtered_dates.iter().zip(filtered_prices.iter()) {
        let flow = schedule.get(&dt).copied().unwrap_or(0.0);
        if flow > 0.0 && price > 0.0 {
            units += flow / price;
        }
        equity_values.push(units * price);
        flow_values.push(flow);
    }

    Ok((
        DatedSeries::new(filtered_dates.clone(), equity_values)?,
        DatedSeries::new(filtered_dates, flow_values)?,
    ))
}

/// Simulate the SELIC daily proxy over canonical B3 (BVMF) sessions.
pub fn simulate_selic_proxy(
    start_date: NaiveDate,
    end_date: NaiveDate,
    initial_capital: f64,
    monthly_contribution: f64,
    daily_rate_fn: impl Fn(NaiveDate) -> f64,
) -> DomainResult<(DatedSeries, DatedSeries)> {
    let sessions = bvmf_sessions(start_date, end_date);
    if sessions.is_empty() {
        return Err(DomainError::InvalidInput(
            "Nao ha dias uteis para o periodo solicitado.".into(),
        ));
    }
    let schedule = build_contribution_schedule(&sessions, initial_capital, monthly_contribution);
    let mut equity = 0.0_f64;
    let mut equity_values = Vec::with_capacity(sessions.len());
    let mut flow_values = Vec::with_capacity(sessions.len());

    for &dt in &sessions {
        let flow = schedule.get(&dt).copied().unwrap_or(0.0);
        if flow > 0.0 {
            equity += flow;
        }
        let daily_rate = daily_rate_fn(dt);
        equity *= 1.0 + daily_rate;
        equity_values.push(equity);
        flow_values.push(flow);
    }

    Ok((
        DatedSeries::new(sessions.clone(), equity_values)?,
        DatedSeries::new(sessions, flow_values)?,
    ))
}

/// Build the cumulative IPCA inflation factor curve over B3 (BVMF) sessions.
pub fn build_inflation_curve(
    start_date: NaiveDate,
    end_date: NaiveDate,
    ipca_rows: &[IpcaMonthlyRow],
    fallback_monthly_rate: f64,
) -> DomainResult<DatedSeries> {
    let sessions = bvmf_sessions(start_date, end_date);
    if sessions.is_empty() {
        return Err(DomainError::InvalidInput(
            "Nao ha dias uteis para construir a curva de IPCA.".into(),
        ));
    }
    let mut month_lengths: BTreeMap<(i32, u32), usize> = BTreeMap::new();
    for &dt in &sessions {
        *month_lengths.entry((dt.year(), dt.month())).or_insert(0) += 1;
    }

    let lookup_rate = |year: i32, month: u32| -> f64 {
        ipca_rows
            .iter()
            .rev()
            .find(|r| r.year == year && r.month == month)
            .map(|r| r.rate)
            .unwrap_or(fallback_monthly_rate)
    };

    let mut price = 1.0_f64;
    let mut values = Vec::with_capacity(sessions.len());
    for &dt in &sessions {
        let monthly_rate = lookup_rate(dt.year(), dt.month());
        let bdays = month_lengths[&(dt.year(), dt.month())] as f64;
        let daily_inf = (1.0 + monthly_rate).powf(1.0 / bdays) - 1.0;
        price *= 1.0 + daily_inf;
        values.push(price);
    }
    DatedSeries::new(sessions, values)
}

/// Deflate a nominal curve by aligning `inflation_curve` (ffill/bfill) to `curve.dates`.
pub fn deflate_curve(curve: &DatedSeries, inflation: &DatedSeries) -> DatedSeries {
    let inf_map: BTreeMap<NaiveDate, f64> = inflation
        .dates
        .iter()
        .copied()
        .zip(inflation.values.iter().copied())
        .collect();
    let first_inf = inflation.values.first().copied().unwrap_or(1.0);

    let mut deflated = Vec::with_capacity(curve.len());
    for (&dt, &val) in curve.dates.iter().zip(curve.values.iter()) {
        // Forward-fill from latest inflation date <= dt, else backfill from first_inf.
        let factor = inf_map
            .range(..=dt)
            .next_back()
            .map(|(_, &v)| v)
            .unwrap_or(first_inf);
        let safe_factor = if factor > 0.0 { factor } else { 1.0 };
        deflated.push(val / safe_factor);
    }
    DatedSeries {
        dates: curve.dates.clone(),
        values: deflated,
    }
}

/// Compute periods-per-year using median day delta (matching Python `periods_per_year`).
pub fn periods_per_year(dates: &[NaiveDate]) -> f64 {
    if dates.len() < 2 {
        return 252.0;
    }
    let mut deltas: Vec<f64> = dates
        .windows(2)
        .map(|w| (w[1] - w[0]).num_days() as f64)
        .collect();
    deltas.sort_by(|a, b| a.total_cmp(b));
    let mid = deltas.len() / 2;
    let median_delta = if deltas.len() % 2 == 1 {
        deltas[mid]
    } else {
        (deltas[mid - 1] + deltas[mid]) / 2.0
    };
    if median_delta <= 3.0 {
        252.0
    } else if median_delta <= 10.0 {
        52.0
    } else if median_delta <= 40.0 {
        12.0
    } else if median_delta <= 100.0 {
        4.0
    } else {
        (365.25 / median_delta).max(1.0)
    }
}

/// Compute time-weighted period returns: `(equity[t] - flow[t]) / equity[t-1] - 1`.
pub fn time_weighted_returns(equity: &[f64], flow: &[f64]) -> Vec<f64> {
    if equity.len() < 2 || equity.len() != flow.len() {
        return Vec::new();
    }
    let mut returns = Vec::with_capacity(equity.len() - 1);
    for t in 1..equity.len() {
        let prev = equity[t - 1];
        if prev != 0.0 && prev.is_finite() {
            let r = (equity[t] - flow[t]) / prev - 1.0;
            if r.is_finite() {
                returns.push(r);
            }
        }
    }
    returns
}

/// Concrete drawdown translation in BRL peak-to-trough and recovery months.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct DrawdownPainTranslation {
    pub max_drawdown_pct: f64,
    pub peak_value_brl: f64,
    pub trough_value_brl: f64,
    pub peak_to_trough_loss_brl: f64,
    pub peak_date: Option<NaiveDate>,
    pub trough_date: Option<NaiveDate>,
    pub recovery_date: Option<NaiveDate>,
    pub recovery_months: Option<f64>,
    pub recovered: bool,
    pub plain_language_summary: String,
}

/// Compute concrete R$ peak-to-trough loss and recovery duration for an equity curve.
pub fn compute_drawdown_pain(curve: &DatedSeries) -> DrawdownPainTranslation {
    let mut running_peak = f64::NEG_INFINITY;
    let mut running_peak_date = curve.dates[0];
    let mut worst_dd = 0.0_f64;
    let mut worst_peak_val = curve.values[0];
    let mut worst_trough_val = curve.values[0];
    let mut worst_peak_date = curve.dates[0];
    let mut worst_trough_date = curve.dates[0];
    let mut worst_trough_idx = 0usize;

    for (idx, (&dt, &val)) in curve.dates.iter().zip(curve.values.iter()).enumerate() {
        if val > running_peak {
            running_peak = val;
            running_peak_date = dt;
        }
        if running_peak > 0.0 {
            let dd = val / running_peak - 1.0;
            if dd < worst_dd {
                worst_dd = dd;
                worst_peak_val = running_peak;
                worst_trough_val = val;
                worst_peak_date = running_peak_date;
                worst_trough_date = dt;
                worst_trough_idx = idx;
            }
        }
    }

    let loss_brl = (worst_peak_val - worst_trough_val).max(0.0);
    let mut recovery_date: Option<NaiveDate> = None;
    if worst_dd < 0.0 {
        for (&dt, &val) in curve.dates[worst_trough_idx..]
            .iter()
            .zip(curve.values[worst_trough_idx..].iter())
        {
            if val >= worst_peak_val {
                recovery_date = Some(dt);
                break;
            }
        }
    }
    let recovery_months =
        recovery_date.map(|rd| ((rd - worst_peak_date).num_days().max(0) as f64) / 30.4375);
    let recovered = worst_dd == 0.0 || recovery_date.is_some();

    let plain_language_summary = if worst_dd >= -1e-9 {
        "Sem queda relevante (drawdown nulo) neste recorte historico.".to_string()
    } else if let Some(m) = recovery_months {
        format!(
            "Queda maxima de {:.2}% (de R$ {:.2} para R$ {:.2}, perda de R$ {:.2} no caminho), recuperada em aproximadamente {:.1} mes(es).",
            worst_dd * 100.0,
            worst_peak_val,
            worst_trough_val,
            loss_brl,
            m
        )
    } else {
        format!(
            "Queda maxima de {:.2}% (de R$ {:.2} para R$ {:.2}, perda de R$ {:.2} no caminho), ainda sem recuperacao total ate o fim do periodo.",
            worst_dd * 100.0,
            worst_peak_val,
            worst_trough_val,
            loss_brl
        )
    };

    DrawdownPainTranslation {
        max_drawdown_pct: worst_dd * 100.0,
        peak_value_brl: worst_peak_val,
        trough_value_brl: worst_trough_val,
        peak_to_trough_loss_brl: loss_brl,
        peak_date: Some(worst_peak_date),
        trough_date: Some(worst_trough_date),
        recovery_date,
        recovery_months,
        recovered,
        plain_language_summary,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CurveSummaryMetrics {
    pub invested_total: f64,
    pub final_value: f64,
    pub net_profit: f64,
    pub time_weighted_return: f64,
    pub cagr: f64,
    pub annual_volatility: f64,
    pub max_drawdown: f64,
}

/// Summarize an equity and cash-flow curve (exact formula parity with Python `summarize_curves`).
pub fn summarize_curves(equity: &DatedSeries, flow: &DatedSeries) -> CurveSummaryMetrics {
    let invested_total: f64 = flow.values.iter().sum();
    let final_value = equity.last_value();
    let net_profit = final_value - invested_total;
    let returns = time_weighted_returns(&equity.values, &flow.values);
    let twr_total = if returns.is_empty() {
        0.0
    } else {
        returns.iter().fold(1.0_f64, |acc, &r| acc * (1.0 + r)) - 1.0
    };
    let ppy = periods_per_year(&equity.dates);
    let cagr = if !returns.is_empty() && (1.0 + twr_total) > 0.0 {
        (1.0 + twr_total).powf(ppy / returns.len() as f64) - 1.0
    } else {
        0.0
    };
    let annual_volatility = if returns.len() > 1 {
        let mean = returns.iter().sum::<f64>() / returns.len() as f64;
        let var = returns
            .iter()
            .map(|&r| {
                let d = r - mean;
                d * d
            })
            .sum::<f64>()
            / returns.len() as f64;
        var.sqrt() * ppy.sqrt()
    } else {
        0.0
    };
    let mut peak = f64::NEG_INFINITY;
    let mut max_dd = 0.0_f64;
    for &v in &equity.values {
        if v > peak {
            peak = v;
        }
        if peak > 0.0 {
            let dd = v / peak - 1.0;
            if dd < max_dd {
                max_dd = dd;
            }
        }
    }

    CurveSummaryMetrics {
        invested_total,
        final_value,
        net_profit,
        time_weighted_return: twr_total,
        cagr,
        annual_volatility,
        max_drawdown: max_dd,
    }
}

/// Full comparison result row for one instrument or benchmark.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ComparisonResultRow {
    pub instrument_id: String,
    pub label: String,
    pub category_id: String,
    pub category_label: String,
    pub source_kind: String,
    pub evidence_type: EvidenceType,
    pub risk_label: String,
    pub availability_start: NaiveDate,
    pub availability_end: NaiveDate,
    pub invested_total: f64,
    pub final_value: f64,
    pub net_profit: f64,
    pub total_return_on_invested: f64,
    pub time_weighted_return: f64,
    pub cagr: f64,
    pub annual_volatility: f64,
    pub max_drawdown: f64,
    pub drawdown_pain: DrawdownPainTranslation,
    pub invested_total_real: f64,
    pub final_value_real: f64,
    pub net_profit_real: f64,
    pub real_total_return_on_invested: f64,
    pub real_time_weighted_return: f64,
    pub real_cagr: f64,
    pub final_value_net: f64,
    pub net_profit_net: f64,
    pub cagr_net: f64,
    pub final_value_real_net: f64,
    pub net_profit_real_net: f64,
    pub real_cagr_net: f64,
    pub taxes_paid_total: f64,
    pub benchmark_gaps: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ClassSummaryRow {
    pub category_label: String,
    pub asset_count: usize,
    pub average_final_value: f64,
    pub average_cagr: f64,
    pub average_real_cagr: f64,
    pub average_max_drawdown: f64,
    pub leader_label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct InflationSummary {
    pub label: String,
    pub accumulated_rate: f64,
    pub purchasing_power_loss: f64,
    pub availability_start: NaiveDate,
    pub availability_end: NaiveDate,
    pub source_label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ComparisonHighlights {
    pub best_final_value_id: String,
    pub best_real_cagr_id: String,
    pub most_defensive_id: String,
    pub beats_selic_count: Option<usize>,
    pub beats_bova11_count: Option<usize>,
    pub beats_inflation_count: usize,
    pub insights: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartPoint {
    pub date: NaiveDate,
    pub values: BTreeMap<String, Option<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FullComparisonOutput {
    pub results: Vec<ComparisonResultRow>,
    pub benchmarks: Vec<ComparisonResultRow>,
    pub class_summary: Vec<ClassSummaryRow>,
    pub inflation: InflationSummary,
    pub highlights: ComparisonHighlights,
    pub nominal_chart: Vec<ChartPoint>,
    pub real_chart: Vec<ChartPoint>,
}

/// Build one `ComparisonResultRow` from simulated equity, flow, optional net liquidation curve, and inflation curve.
pub fn build_comparison_result_row(
    instrument_id: &str,
    equity: &DatedSeries,
    flow: &DatedSeries,
    net_equity: Option<&DatedSeries>,
    taxes_paid_total: f64,
    inflation: &DatedSeries,
) -> ComparisonResultRow {
    let meta = find_catalog_instrument(instrument_id);
    let label = meta
        .as_ref()
        .map(|m| m.label.clone())
        .unwrap_or_else(|| instrument_id.to_string());
    let category_id = meta
        .as_ref()
        .map(|m| m.category_id.clone())
        .unwrap_or_else(|| "other".to_string());
    let category_label = meta
        .as_ref()
        .map(|m| m.category_label.clone())
        .unwrap_or_else(|| "Outros".to_string());
    let source_kind = meta
        .as_ref()
        .map(|m| m.source_kind.clone())
        .unwrap_or_else(|| "listed_security".to_string());
    let evidence_type = EvidenceType::from_source_kind(&source_kind);
    let risk_label = meta
        .as_ref()
        .map(|m| m.risk_label.clone())
        .unwrap_or_else(|| "Media".to_string());

    let nom = summarize_curves(equity, flow);
    let real_eq = deflate_curve(equity, inflation);
    let real_fl = deflate_curve(flow, inflation);
    let real = summarize_curves(&real_eq, &real_fl);
    let net = net_equity.map(|ne| summarize_curves(ne, flow));
    let real_net = net_equity.map(|ne| summarize_curves(&deflate_curve(ne, inflation), &real_fl));

    let total_return_on_invested = if nom.invested_total > 0.0 {
        nom.final_value / nom.invested_total - 1.0
    } else {
        0.0
    };
    let real_total_return_on_invested = if real.invested_total > 0.0 {
        real.final_value / real.invested_total - 1.0
    } else {
        0.0
    };

    ComparisonResultRow {
        instrument_id: instrument_id.to_string(),
        label,
        category_id,
        category_label,
        source_kind,
        evidence_type,
        risk_label,
        availability_start: equity.first_date(),
        availability_end: equity.last_date(),
        invested_total: nom.invested_total,
        final_value: nom.final_value,
        net_profit: nom.net_profit,
        total_return_on_invested,
        time_weighted_return: nom.time_weighted_return,
        cagr: nom.cagr,
        annual_volatility: nom.annual_volatility,
        max_drawdown: nom.max_drawdown,
        drawdown_pain: compute_drawdown_pain(equity),
        invested_total_real: real.invested_total,
        final_value_real: real.final_value,
        net_profit_real: real.net_profit,
        real_total_return_on_invested,
        real_time_weighted_return: real.time_weighted_return,
        real_cagr: real.cagr,
        final_value_net: net.map(|m| m.final_value).unwrap_or(nom.final_value),
        net_profit_net: net.map(|m| m.net_profit).unwrap_or(nom.net_profit),
        cagr_net: net.map(|m| m.cagr).unwrap_or(nom.cagr),
        final_value_real_net: real_net.map(|m| m.final_value).unwrap_or(real.final_value),
        net_profit_real_net: real_net.map(|m| m.net_profit).unwrap_or(real.net_profit),
        real_cagr_net: real_net.map(|m| m.cagr).unwrap_or(real.cagr),
        taxes_paid_total,
        benchmark_gaps: BTreeMap::new(),
    }
}

/// Build class-level aggregation sorted by `average_final_value` descending.
pub fn build_class_summary(results: &[ComparisonResultRow]) -> Vec<ClassSummaryRow> {
    let mut grouped: HashMap<&str, Vec<&ComparisonResultRow>> = HashMap::new();
    for r in results {
        grouped
            .entry(r.category_label.as_str())
            .or_default()
            .push(r);
    }
    let mut out: Vec<ClassSummaryRow> = grouped
        .into_iter()
        .map(|(cat_label, items)| {
            let n = items.len() as f64;
            let leader = items
                .iter()
                .copied()
                .max_by(|a, b| a.final_value.total_cmp(&b.final_value))
                .expect("non-empty");
            ClassSummaryRow {
                category_label: cat_label.to_string(),
                asset_count: items.len(),
                average_final_value: items.iter().map(|i| i.final_value).sum::<f64>() / n,
                average_cagr: items.iter().map(|i| i.cagr).sum::<f64>() / n,
                average_real_cagr: items.iter().map(|i| i.real_cagr).sum::<f64>() / n,
                average_max_drawdown: items.iter().map(|i| i.max_drawdown).sum::<f64>() / n,
                leader_label: leader.label.clone(),
            }
        })
        .collect();
    out.sort_by(|a, b| b.average_final_value.total_cmp(&a.average_final_value));
    out
}

pub fn build_inflation_summary(inflation: &DatedSeries) -> InflationSummary {
    let final_factor = inflation.last_value();
    InflationSummary {
        label: "IPCA acumulado".to_string(),
        accumulated_rate: final_factor - 1.0,
        purchasing_power_loss: 1.0 - if final_factor > 0.0 { 1.0 / final_factor } else { 1.0 },
        availability_start: inflation.first_date(),
        availability_end: inflation.last_date(),
        source_label: "Banco Central do Brasil / SGS 433".to_string(),
    }
}

pub fn build_chart_points(curves: &BTreeMap<String, DatedSeries>) -> Vec<ChartPoint> {
    let mut union_dates = BTreeSet::new();
    for s in curves.values() {
        for &d in &s.dates {
            union_dates.insert(d);
        }
    }
    let maps: BTreeMap<&String, BTreeMap<NaiveDate, f64>> = curves
        .iter()
        .map(|(k, s)| {
            let m: BTreeMap<NaiveDate, f64> = s
                .dates
                .iter()
                .copied()
                .zip(s.values.iter().copied())
                .collect();
            (k, m)
        })
        .collect();

    union_dates
        .into_iter()
        .map(|dt| {
            let mut values = BTreeMap::new();
            for (k, m) in &maps {
                values.insert((*k).clone(), m.get(&dt).copied());
            }
            ChartPoint { date: dt, values }
        })
        .collect()
}

/// Compare a set of simulated asset curves against benchmark curves and an inflation curve.
pub fn assemble_comparison(
    asset_curves: &[(String, DatedSeries, DatedSeries, Option<DatedSeries>, f64)],
    benchmark_curves: &[(String, String, DatedSeries, DatedSeries)],
    inflation: &DatedSeries,
) -> DomainResult<FullComparisonOutput> {
    if asset_curves.is_empty() {
        return Err(DomainError::InvalidInput(
            "Nenhum ativo teve historico suficiente para o comparativo pedido.".into(),
        ));
    }

    let mut benchmarks: Vec<ComparisonResultRow> = benchmark_curves
        .iter()
        .map(|(bench_id, source_id, eq, fl)| {
            let mut row = build_comparison_result_row(source_id, eq, fl, None, 0.0, inflation);
            row.instrument_id = bench_id.clone();
            row
        })
        .collect();

    let mut results: Vec<ComparisonResultRow> = asset_curves
        .iter()
        .map(|(id, eq, fl, net_eq, taxes)| {
            let mut row =
                build_comparison_result_row(id, eq, fl, net_eq.as_ref(), *taxes, inflation);
            for b in &benchmarks {
                row.benchmark_gaps
                    .insert(b.instrument_id.clone(), row.final_value - b.final_value);
            }
            row
        })
        .collect();
    results.sort_by(|a, b| b.final_value.total_cmp(&a.final_value));

    let mut nominal_curves = BTreeMap::new();
    let mut real_curves = BTreeMap::new();
    for (id, eq, _, _, _) in asset_curves {
        nominal_curves.insert(id.clone(), eq.clone());
        real_curves.insert(id.clone(), deflate_curve(eq, inflation));
    }
    for (bench_id, _, eq, _) in benchmark_curves {
        nominal_curves.insert(bench_id.clone(), eq.clone());
        real_curves.insert(bench_id.clone(), deflate_curve(eq, inflation));
    }

    let class_summary = build_class_summary(&results);
    let inflation_summary = build_inflation_summary(inflation);

    let best = &results[0];
    let best_real = results
        .iter()
        .max_by(|a, b| a.real_cagr.total_cmp(&b.real_cagr))
        .expect("non-empty");
    let defensive = results
        .iter()
        .max_by(|a, b| a.max_drawdown.total_cmp(&b.max_drawdown))
        .expect("non-empty");
    let beat_inflation_count = results
        .iter()
        .filter(|r| r.final_value_real > r.invested_total_real)
        .count();

    let selic = benchmarks.iter().find(|b| b.instrument_id == "selic_cash");
    let bova11 = benchmarks.iter().find(|b| b.instrument_id == "bova11");
    let beats_selic_count = selic.map(|s| {
        results
            .iter()
            .filter(|r| r.final_value > s.final_value)
            .count()
    });
    let beats_bova11_count = bova11.map(|b| {
        results
            .iter()
            .filter(|r| r.final_value > b.final_value)
            .count()
    });

    let mut insights = vec![
        format!(
            "{} foi o melhor comparativo em valor final nominal no periodo.",
            best.label
        ),
        format!(
            "{} entregou o melhor CAGR real, ou seja, o melhor ganho de poder de compra.",
            best_real.label
        ),
        format!(
            "{} teve a queda maxima menos dolorosa entre os ativos escolhidos.",
            defensive.label
        ),
        format!(
            "{} de {} comparativos preservaram ou ampliaram poder de compra acima da inflacao.",
            beat_inflation_count,
            results.len()
        ),
    ];
    if let Some(c) = beats_selic_count {
        insights.push(format!(
            "{c} de {} investimentos terminaram acima da referencia de SELIC.",
            results.len()
        ));
    }
    if let Some(c) = beats_bova11_count {
        insights.push(format!(
            "{c} de {} investimentos superaram o BOVA11 no mesmo fluxo de aportes.",
            results.len()
        ));
    }

    // Ensure benchmarks retain deterministic order as passed in.
    let _ = &mut benchmarks;

    Ok(FullComparisonOutput {
        highlights: ComparisonHighlights {
            best_final_value_id: best.instrument_id.clone(),
            best_real_cagr_id: best_real.instrument_id.clone(),
            most_defensive_id: defensive.instrument_id.clone(),
            beats_selic_count,
            beats_bova11_count,
            beats_inflation_count: beat_inflation_count,
            insights,
        },
        results,
        benchmarks,
        class_summary,
        inflation: inflation_summary,
        nominal_chart: build_chart_points(&nominal_curves),
        real_chart: build_chart_points(&real_curves),
    })
}
