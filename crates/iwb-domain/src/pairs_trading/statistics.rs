//! Statistical helpers for cointegration-based pairs trading.
//!
//! Matches the Python reference (`statsmodels.tsa.stattools.adfuller` / `coint`,
//! MacKinnon 1994/2010 response surfaces, OLS via `nalgebra`).

use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, Normal};
use utoipa::ToSchema;

use super::models::{AdjustedOhlcvBar, OhlcvBar};

/// Simple linear regression result (`y = intercept + beta * x`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RegressionResult {
    pub beta: f64,
    pub intercept: f64,
}

/// Regression specification for the Augmented Dickey-Fuller test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AdfRegression {
    /// Constant only (`"c"`).
    Constant,
    /// No constant or trend (`"n"`).
    NoConstant,
}

/// MacKinnon (2010) finite-sample critical values for ADF / Engle-Granger tests.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AdfCriticalValues {
    pub pct_1: f64,
    pub pct_5: f64,
    pub pct_10: f64,
}

/// Output of the Augmented Dickey-Fuller unit-root test.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AdfResult {
    pub statistic: f64,
    pub p_value: f64,
    pub used_lag: usize,
    pub nobs: usize,
    pub critical_values: AdfCriticalValues,
    pub ic_best: Option<f64>,
}

/// Full cointegration and spread mean-reversion metrics for a pair `(y, x)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CointegrationResult {
    pub coint_t_stat: f64,
    pub coint_pvalue: f64,
    pub adf_stat: f64,
    pub adf_pvalue: f64,
    pub beta: f64,
    pub intercept: f64,
    pub half_life: f64,
    pub return_corr: f64,
    pub level_corr: f64,
    pub spread_history: Vec<f64>,
}

/// Selected pair orientation when testing `(A, B)` vs `(B, A)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PairOrientation {
    Ab,
    Ba,
}

impl PairOrientation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ab => "ab",
            Self::Ba => "ba",
        }
    }
}

/// Short-borrow liquidity/volatility proxy profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ShortBorrowProfile {
    pub median_notional_brl: f64,
    pub realized_vol_annual: f64,
    pub liquidity_score: f64,
    pub short_score: f64,
    pub borrow_rate_annual: f64,
    pub short_eligible: bool,
    pub margin_haircut: f64,
    pub source: String,
}

/// Parameters for `estimate_short_borrow_profile`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShortBorrowParams {
    pub min_median_notional_brl: f64,
    pub min_price: f64,
    pub base_rate_annual: f64,
    pub max_rate_annual: f64,
    pub min_short_score: f64,
    pub vol_floor: f64,
    pub vol_cap: f64,
    pub liquidity_span_multiple: f64,
}

impl Default for ShortBorrowParams {
    fn default() -> Self {
        Self {
            min_median_notional_brl: 1_000_000.0,
            min_price: 1.0,
            base_rate_annual: 0.03,
            max_rate_annual: 0.12,
            min_short_score: 0.35,
            vol_floor: 0.20,
            vol_cap: 0.80,
            liquidity_span_multiple: 25.0,
        }
    }
}

/// Stability assessment across 3 sequential sub-windows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PairStabilityResult {
    pub window_count: usize,
    pub pass_count: usize,
    pub pass_rate: f64,
    pub mean_coint_pvalue: Option<f64>,
    pub beta_dispersion: Option<f64>,
    pub half_life_dispersion: Option<f64>,
    pub return_corr_dispersion: Option<f64>,
    pub structural_break_risk: f64,
    pub stability_band: String,
    pub stability_score: f64,
}

// ---------------------------------------------------------------------------
// MacKinnon (1994, 2010) response-surface tables (matching statsmodels)
// ---------------------------------------------------------------------------

// Constant ("c"), N = 1 and N = 2
const TAU_MAX_C: [f64; 2] = [2.74, 0.92];
const TAU_MIN_C: [f64; 2] = [-18.83, -18.86];
const TAU_STAR_C: [f64; 2] = [-1.61, -2.62];
const TAU_SMALLP_C: [[f64; 3]; 2] = [
    [2.1659, 1.4412, 0.038269],
    [2.92, 1.5012, 0.039796],
];
const TAU_LARGEP_C: [[f64; 4]; 2] = [
    [1.7339, 0.93202, -0.12745, -0.010368],
    [2.1945, 0.64695, -0.29198, -0.042377],
];

// No constant ("n"), N = 1 and N = 2
const TAU_MAX_N: [f64; 2] = [f64::INFINITY, 1.51];
const TAU_MIN_N: [f64; 2] = [-19.04, -19.62];
const TAU_STAR_N: [f64; 2] = [-1.04, -1.53];
const TAU_SMALLP_N: [[f64; 3]; 2] = [
    [0.6344, 1.2378, 0.032496],
    [1.9129, 1.3857, 0.035322],
];
const TAU_LARGEP_N: [[f64; 4]; 2] = [
    [0.4797, 0.93557, -0.06999, 0.033066],
    [1.5578, 0.8558, -0.2083, -0.033549],
];

// MacKinnon (2010) critical value polynomials in 1/T: [beta_inf, beta_1, beta_2, beta_3]
const TAU_CRIT_C: [[[f64; 4]; 3]; 2] = [
    [
        [-3.43035, -6.5393, -16.786, -79.433],
        [-2.86154, -2.8903, -4.234, -40.04],
        [-2.56677, -1.5384, -2.809, 0.0],
    ],
    [
        [-3.89644, -10.9519, -33.527, 0.0],
        [-3.33613, -6.1101, -6.823, 0.0],
        [-3.04445, -4.2412, -2.72, 0.0],
    ],
];

const TAU_CRIT_N_1: [[f64; 4]; 3] = [
    [-2.56574, -2.2358, -3.627, 0.0],
    [-1.941, -0.2686, -3.365, 31.223],
    [-1.61682, 0.2656, -2.714, 25.364],
];

fn eval_poly_ascending(coeffs: &[f64], x: f64) -> f64 {
    // Evaluates c[0] + c[1]*x + c[2]*x^2 + ...
    let mut acc = 0.0;
    for &c in coeffs.iter().rev() {
        acc = acc * x + c;
    }
    acc
}

/// MacKinnon (1994) asymptotic p-value for ADF (`num_vars = 1`) or Engle-Granger (`num_vars = 2`).
pub fn mackinnon_pvalue(test_stat: f64, regression: AdfRegression, num_vars: usize) -> f64 {
    if !test_stat.is_finite() {
        return if test_stat.is_sign_negative() {
            0.0
        } else {
            1.0
        };
    }
    let idx = num_vars.clamp(1, 2) - 1;
    let (max_stat, min_stat, star_stat) = match regression {
        AdfRegression::Constant => (TAU_MAX_C[idx], TAU_MIN_C[idx], TAU_STAR_C[idx]),
        AdfRegression::NoConstant => (TAU_MAX_N[idx], TAU_MIN_N[idx], TAU_STAR_N[idx]),
    };

    if test_stat > max_stat {
        return 1.0;
    }
    if test_stat < min_stat {
        return 0.0;
    }

    let z = if test_stat <= star_stat {
        let coeffs = match regression {
            AdfRegression::Constant => &TAU_SMALLP_C[idx][..],
            AdfRegression::NoConstant => &TAU_SMALLP_N[idx][..],
        };
        eval_poly_ascending(coeffs, test_stat)
    } else {
        let coeffs = match regression {
            AdfRegression::Constant => &TAU_LARGEP_C[idx][..],
            AdfRegression::NoConstant => &TAU_LARGEP_N[idx][..],
        };
        eval_poly_ascending(coeffs, test_stat)
    };

    Normal::standard().cdf(z)
}

/// MacKinnon (2010) finite-sample critical values at 1%, 5%, and 10%.
pub fn mackinnon_critical_values(
    num_vars: usize,
    regression: AdfRegression,
    nobs: usize,
) -> AdfCriticalValues {
    let inv_t = if nobs == 0 { 0.0 } else { 1.0 / (nobs as f64) };
    let idx = num_vars.clamp(1, 2) - 1;
    let table = match regression {
        AdfRegression::Constant => &TAU_CRIT_C[idx],
        AdfRegression::NoConstant => &TAU_CRIT_N_1,
    };
    AdfCriticalValues {
        pct_1: eval_poly_ascending(&table[0], inv_t),
        pct_5: eval_poly_ascending(&table[1], inv_t),
        pct_10: eval_poly_ascending(&table[2], inv_t),
    }
}

// ---------------------------------------------------------------------------
// Split adjustment
// ---------------------------------------------------------------------------

/// Back-adjust OHLC prices only for stock splits, preserving dividends separately.
pub fn apply_split_adjustment(bars: &[OhlcvBar]) -> Vec<AdjustedOhlcvBar> {
    let n = bars.len();
    if n == 0 {
        return Vec::new();
    }

    // future_split_factor[i] = product of split[j] for all j > i (where split == 0 treated as 1.0)
    let mut factors = vec![1.0_f64; n];
    let mut running = 1.0_f64;
    for i in (0..n).rev() {
        factors[i] = running;
        let s = bars[i].stock_splits;
        let eff = if s == 0.0 || !s.is_finite() { 1.0 } else { s };
        running *= eff;
    }

    bars.iter()
        .zip(factors.iter())
        .map(|(b, &f)| AdjustedOhlcvBar {
            date: b.date,
            open: b.open,
            high: b.high,
            low: b.low,
            close: b.close,
            adj_close: b.adj_close,
            volume: b.volume,
            dividends: b.dividends,
            stock_splits: b.stock_splits,
            open_sa: b.open / f,
            high_sa: b.high / f,
            low_sa: b.low / f,
            close_sa: b.close / f,
            split_adjustment_factor: f,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// OLS regression (via nalgebra)
// ---------------------------------------------------------------------------

struct OlsFit {
    params: Vec<f64>,
    residuals: Vec<f64>,
    r_squared: f64,
    aic: f64,
    t_values: Vec<f64>,
}

fn solve_ols_matrix(y: &[f64], x: &DMatrix<f64>) -> Option<OlsFit> {
    let n = y.len();
    let k = x.ncols();
    if n == 0 || k == 0 || n <= k {
        return None;
    }

    let y_vec = DVector::from_column_slice(y);
    let svd = x.clone().svd(true, true);
    let beta_vec = svd.solve(&y_vec, 1e-12).ok()?;
    let fitted = x * &beta_vec;
    let resid_vec = &y_vec - &fitted;
    let ssr = resid_vec.dot(&resid_vec);

    let y_mean = y.iter().sum::<f64>() / (n as f64);
    let tss: f64 = y.iter().map(|v| (v - y_mean).powi(2)).sum();
    let r_squared = if tss > 0.0 { 1.0 - ssr / tss } else { 1.0 };

    // Log-likelihood & AIC matching statsmodels OLS:
    // llf = -n/2 * (ln(2*pi) + ln(ssr/n) + 1)
    // aic = -2*llf + 2*k
    let n_f = n as f64;
    let sigma2_ml = (ssr / n_f).max(f64::MIN_POSITIVE);
    let llf = -0.5 * n_f * ((2.0 * std::f64::consts::PI).ln() + sigma2_ml.ln() + 1.0);
    let aic = -2.0 * llf + 2.0 * (k as f64);

    // Covariance matrix of parameters: s^2 * (X^T X)^{-1}
    let df_resid = (n - k) as f64;
    let s2 = ssr / df_resid;
    let xtx = x.transpose() * x;
    let xtx_inv = xtx.clone().try_inverse().or_else(|| {
        let xtx_svd = xtx.svd(true, true);
        xtx_svd.pseudo_inverse(1e-12).ok()
    })?;

    let mut t_values = Vec::with_capacity(k);
    for j in 0..k {
        let var_j = (s2 * xtx_inv[(j, j)]).max(0.0);
        let se_j = var_j.sqrt();
        let t = if se_j > 0.0 {
            beta_vec[j] / se_j
        } else if beta_vec[j] == 0.0 {
            0.0
        } else {
            f64::INFINITY * beta_vec[j].signum()
        };
        t_values.push(t);
    }

    Some(OlsFit {
        params: beta_vec.iter().copied().collect(),
        residuals: resid_vec.iter().copied().collect(),
        r_squared,
        aic,
        t_values,
    })
}

/// Fit simple OLS regression `y = intercept + beta * x` using `nalgebra`.
pub fn fit_ols(y: &[f64], x: &[f64]) -> RegressionResult {
    let aligned: Vec<(f64, f64)> = y
        .iter()
        .copied()
        .zip(x.iter().copied())
        .filter(|(yv, xv)| yv.is_finite() && xv.is_finite())
        .collect();
    let n = aligned.len();
    if n < 2 {
        return RegressionResult {
            beta: f64::NAN,
            intercept: f64::NAN,
        };
    }

    let y_vals: Vec<f64> = aligned.iter().map(|(yv, _)| *yv).collect();
    let mut design = DMatrix::zeros(n, 2);
    for (i, &(_, xv)) in aligned.iter().enumerate() {
        design[(i, 0)] = 1.0;
        design[(i, 1)] = xv;
    }

    match solve_ols_matrix(&y_vals, &design) {
        Some(fit) => RegressionResult {
            beta: fit.params[1],
            intercept: fit.params[0],
        },
        None => RegressionResult {
            beta: f64::NAN,
            intercept: f64::NAN,
        },
    }
}

// ---------------------------------------------------------------------------
// Augmented Dickey-Fuller (ADF) & Engle-Granger cointegration
// ---------------------------------------------------------------------------

/// Augmented Dickey-Fuller test matching `statsmodels.tsa.stattools.adfuller`.
pub fn adfuller(
    series: &[f64],
    regression: AdfRegression,
    max_lag: Option<usize>,
    autolag_aic: bool,
) -> AdfResult {
    let clean: Vec<f64> = series.iter().copied().filter(|v| v.is_finite()).collect();
    let n = clean.len();
    let ntrend = match regression {
        AdfRegression::Constant => 1_usize,
        AdfRegression::NoConstant => 0_usize,
    };

    if n < 4 {
        return AdfResult {
            statistic: f64::NAN,
            p_value: 1.0,
            used_lag: 0,
            nobs: 0,
            critical_values: mackinnon_critical_values(1, regression, 0),
            ic_best: None,
        };
    }

    let min_val = clean.iter().copied().fold(f64::INFINITY, f64::min);
    let max_val = clean.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if (max_val - min_val).abs() == 0.0 {
        return AdfResult {
            statistic: f64::NEG_INFINITY,
            p_value: 0.0,
            used_lag: 0,
            nobs: n - 1,
            critical_values: mackinnon_critical_values(1, regression, n - 1),
            ic_best: None,
        };
    }

    let max_allowed = (n / 2).saturating_sub(ntrend + 1);
    let computed_maxlag = match max_lag {
        Some(m) => m.min(max_allowed),
        None => {
            let schwert = (12.0 * ((n as f64) / 100.0).powf(0.25)).ceil() as usize;
            schwert.min(max_allowed)
        }
    };

    let xdiff: Vec<f64> = clean.windows(2).map(|w| w[1] - w[0]).collect();

    let (used_lag, ic_best) = if autolag_aic {
        // Build full design matrix for maxlag trimming so all candidate lags share the same nobs.
        let nobs_sel = xdiff.len().saturating_sub(computed_maxlag);
        if nobs_sel <= ntrend + 1 {
            (0_usize, None)
        } else {
            let endog: Vec<f64> = (0..nobs_sel).map(|k| xdiff[computed_maxlag + k]).collect();
            let start_cols = ntrend + 1; // [const?], x_{t-1}
            let total_cols = start_cols + computed_maxlag;
            let mut full_rhs = DMatrix::zeros(nobs_sel, total_cols);
            for k in 0..nobs_sel {
                let mut col = 0;
                if regression == AdfRegression::Constant {
                    full_rhs[(k, col)] = 1.0;
                    col += 1;
                }
                // x_{t-1} corresponds to clean[computed_maxlag + k]
                full_rhs[(k, col)] = clean[computed_maxlag + k];
                col += 1;
                for lag_i in 1..=computed_maxlag {
                    full_rhs[(k, col)] = xdiff[computed_maxlag + k - lag_i];
                    col += 1;
                }
            }

            let mut best_aic = f64::INFINITY;
            let mut best_lag = 0_usize;
            for lag in 0..=computed_maxlag {
                let ncols = start_cols + lag;
                let sub = full_rhs.columns(0, ncols).into_owned();
                if let Some(fit) = solve_ols_matrix(&endog, &sub) {
                    if fit.aic < best_aic {
                        best_aic = fit.aic;
                        best_lag = lag;
                    }
                }
            }
            (best_lag, Some(best_aic))
        }
    } else {
        (computed_maxlag, None)
    };

    // Final regression with used_lag on the full available sample (n - 1 - used_lag)
    let nobs = xdiff.len().saturating_sub(used_lag);
    let endog: Vec<f64> = (0..nobs).map(|k| xdiff[used_lag + k]).collect();
    let ncols = 1 + used_lag + ntrend;
    let mut design = DMatrix::zeros(nobs, ncols);
    for k in 0..nobs {
        // Col 0: lagged level x_{t-1}
        design[(k, 0)] = clean[used_lag + k];
        for lag_i in 1..=used_lag {
            design[(k, lag_i)] = xdiff[used_lag + k - lag_i];
        }
        if regression == AdfRegression::Constant {
            design[(k, 1 + used_lag)] = 1.0;
        }
    }

    let adf_stat = match solve_ols_matrix(&endog, &design) {
        Some(fit) => fit.t_values[0],
        None => f64::NAN,
    };
    let p_value = mackinnon_pvalue(adf_stat, regression, 1);
    let critical_values = mackinnon_critical_values(1, regression, nobs);

    AdfResult {
        statistic: adf_stat,
        p_value,
        used_lag,
        nobs,
        critical_values,
        ic_best,
    }
}

/// Engle-Granger two-step cointegration test (`trend = "c"`, `autolag = "aic"`).
///
/// Matches `statsmodels.tsa.stattools.coint(y, x)`.
pub fn engle_granger_coint(y: &[f64], x: &[f64]) -> (f64, f64, AdfCriticalValues) {
    let aligned: Vec<(f64, f64)> = y
        .iter()
        .copied()
        .zip(x.iter().copied())
        .filter(|(yv, xv)| yv.is_finite() && xv.is_finite())
        .collect();
    let n = aligned.len();
    if n < 4 {
        return (
            f64::NAN,
            1.0,
            mackinnon_critical_values(2, AdfRegression::Constant, 0),
        );
    }

    let y_vals: Vec<f64> = aligned.iter().map(|(yv, _)| *yv).collect();
    let mut design = DMatrix::zeros(n, 2);
    for (i, &(_, xv)) in aligned.iter().enumerate() {
        design[(i, 0)] = xv;
        design[(i, 1)] = 1.0;
    }

    let fit = match solve_ols_matrix(&y_vals, &design) {
        Some(f) => f,
        None => {
            return (
                f64::NAN,
                1.0,
                mackinnon_critical_values(2, AdfRegression::Constant, n - 1),
            )
        }
    };

    let coint_t_stat = if fit.r_squared < 1.0 - 100.0 * f64::EPSILON.sqrt() {
        let adf = adfuller(&fit.residuals, AdfRegression::NoConstant, None, true);
        adf.statistic
    } else {
        f64::NEG_INFINITY
    };

    let p_value = mackinnon_pvalue(coint_t_stat, AdfRegression::Constant, 2);
    let crit = mackinnon_critical_values(2, AdfRegression::Constant, n - 1);
    (coint_t_stat, p_value, crit)
}

// ---------------------------------------------------------------------------
// Half-life, correlation, z-score, cointegration analysis
// ---------------------------------------------------------------------------

/// Estimate Ornstein-Uhlenbeck mean-reversion half-life in bars.
pub fn estimate_half_life(spread: &[f64]) -> f64 {
    let clean: Vec<f64> = spread.iter().copied().filter(|v| v.is_finite()).collect();
    if clean.len() < 3 {
        return f64::INFINITY;
    }
    let delta: Vec<f64> = clean.windows(2).map(|w| w[1] - w[0]).collect();
    let lagged: Vec<f64> = clean[..clean.len() - 1].to_vec();
    let reg = fit_ols(&delta, &lagged);
    if !reg.beta.is_finite() || reg.beta >= 0.0 {
        return f64::INFINITY;
    }
    -2.0_f64.ln() / reg.beta
}

/// Pearson correlation between two equal-length slices (ignoring non-finite pairs).
pub fn pearson_corr(a: &[f64], b: &[f64]) -> f64 {
    let pairs: Vec<(f64, f64)> = a
        .iter()
        .copied()
        .zip(b.iter().copied())
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    let n = pairs.len();
    if n < 2 {
        return f64::NAN;
    }
    let mean_a = pairs.iter().map(|(x, _)| *x).sum::<f64>() / (n as f64);
    let mean_b = pairs.iter().map(|(_, y)| *y).sum::<f64>() / (n as f64);
    let mut cov = 0.0;
    let mut var_a = 0.0;
    let mut var_b = 0.0;
    for (x, y) in pairs {
        let da = x - mean_a;
        let db = y - mean_b;
        cov += da * db;
        var_a += da * da;
        var_b += db * db;
    }
    let denom = (var_a * var_b).sqrt();
    if denom <= 0.0 {
        f64::NAN
    } else {
        cov / denom
    }
}

/// Percentage change `r[i] = (s[i+1] / s[i]) - 1.0`.
pub fn pct_change(series: &[f64]) -> Vec<f64> {
    if series.len() < 2 {
        return Vec::new();
    }
    series
        .windows(2)
        .map(|w| {
            if w[0].is_finite() && w[1].is_finite() && w[0] != 0.0 {
                (w[1] / w[0]) - 1.0
            } else {
                f64::NAN
            }
        })
        .collect()
}

/// Sample standard deviation (`ddof = 1`).
pub fn sample_std(values: &[f64]) -> f64 {
    let clean: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    let n = clean.len();
    if n < 2 {
        return f64::NAN;
    }
    let mean = clean.iter().sum::<f64>() / (n as f64);
    let var = clean.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / ((n - 1) as f64);
    var.sqrt()
}

/// Population standard deviation (`ddof = 0`).
pub fn pop_std(values: &[f64]) -> f64 {
    let clean: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    let n = clean.len();
    if n == 0 {
        return f64::NAN;
    }
    let mean = clean.iter().sum::<f64>() / (n as f64);
    let var = clean.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n as f64);
    var.sqrt()
}

/// Median of finite values.
pub fn median(values: &[f64]) -> f64 {
    let mut clean: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if clean.is_empty() {
        return f64::NAN;
    }
    clean.sort_by(|a, b| a.total_cmp(b));
    let mid = clean.len() / 2;
    if clean.len() % 2 == 1 {
        clean[mid]
    } else {
        0.5 * (clean[mid - 1] + clean[mid])
    }
}

/// Full cointegration analysis of `y` regressed on `x`.
pub fn analyze_cointegration(y: &[f64], x: &[f64]) -> CointegrationResult {
    let aligned: Vec<(f64, f64)> = y
        .iter()
        .copied()
        .zip(x.iter().copied())
        .filter(|(yv, xv)| yv.is_finite() && xv.is_finite())
        .collect();
    let y_vals: Vec<f64> = aligned.iter().map(|(yv, _)| *yv).collect();
    let x_vals: Vec<f64> = aligned.iter().map(|(_, xv)| *xv).collect();

    let regression = fit_ols(&y_vals, &x_vals);
    let spread: Vec<f64> = y_vals
        .iter()
        .zip(x_vals.iter())
        .map(|(&yv, &xv)| yv - regression.beta * xv)
        .collect();

    let (coint_t_stat, coint_pvalue, _) = engle_granger_coint(&y_vals, &x_vals);
    let adf = adfuller(&spread, AdfRegression::Constant, None, true);
    let half_life = estimate_half_life(&spread);
    let return_corr = pearson_corr(&pct_change(&y_vals), &pct_change(&x_vals));
    let log_y: Vec<f64> = y_vals.iter().map(|v| v.ln()).collect();
    let log_x: Vec<f64> = x_vals.iter().map(|v| v.ln()).collect();
    let level_corr = pearson_corr(&log_y, &log_x);

    CointegrationResult {
        coint_t_stat,
        coint_pvalue,
        adf_stat: adf.statistic,
        adf_pvalue: adf.p_value,
        beta: regression.beta,
        intercept: regression.intercept,
        half_life,
        return_corr,
        level_corr,
        spread_history: spread,
    }
}

/// Evaluate both `(A, B)` and `(B, A)` orientations and select the stronger cointegrated one.
pub fn evaluate_pair_orientations(
    series_a: &[f64],
    series_b: &[f64],
) -> (PairOrientation, CointegrationResult) {
    let result_ab = analyze_cointegration(series_a, series_b);
    let result_ba = analyze_cointegration(series_b, series_a);

    let mut candidates: Vec<(PairOrientation, CointegrationResult)> = Vec::with_capacity(2);
    if result_ab.beta.is_finite() && result_ab.beta > 0.0 {
        candidates.push((PairOrientation::Ab, result_ab.clone()));
    }
    if result_ba.beta.is_finite() && result_ba.beta > 0.0 {
        candidates.push((PairOrientation::Ba, result_ba));
    }
    if candidates.is_empty() {
        return (PairOrientation::Ab, result_ab);
    }

    candidates.sort_by(|(_, a), (_, b)| {
        a.coint_pvalue
            .total_cmp(&b.coint_pvalue)
            .then_with(|| a.adf_pvalue.total_cmp(&b.adf_pvalue))
            .then_with(|| (-a.return_corr).total_cmp(&(-b.return_corr)))
    });
    candidates.remove(0)
}

/// Split `len` into `n_splits` contiguous chunks matching `numpy.array_split`.
fn array_split_ranges(len: usize, n_splits: usize) -> Vec<std::ops::Range<usize>> {
    let base = len / n_splits;
    let rem = len % n_splits;
    let mut ranges = Vec::with_capacity(n_splits);
    let mut start = 0;
    for i in 0..n_splits {
        let size = base + usize::from(i < rem);
        let end = start + size;
        if size > 0 {
            ranges.push(start..end);
        }
        start = end;
    }
    ranges
}

/// Estimate pair stability across 3 sequential sub-windows.
pub fn estimate_pair_stability(
    y: &[f64],
    x: &[f64],
    max_coint_pvalue: f64,
    min_half_life: f64,
    max_half_life: f64,
) -> PairStabilityResult {
    let aligned: Vec<(f64, f64)> = y
        .iter()
        .copied()
        .zip(x.iter().copied())
        .filter(|(yv, xv)| yv.is_finite() && xv.is_finite())
        .collect();

    if aligned.len() < 120 {
        return PairStabilityResult {
            window_count: 0,
            pass_count: 0,
            pass_rate: 0.0,
            mean_coint_pvalue: None,
            beta_dispersion: None,
            half_life_dispersion: None,
            return_corr_dispersion: None,
            structural_break_risk: 1.0,
            stability_band: "low".to_string(),
            stability_score: 0.0,
        };
    }

    let mut coint_pvalues = Vec::new();
    let mut betas = Vec::new();
    let mut half_lives = Vec::new();
    let mut return_corrs = Vec::new();
    let mut pass_count = 0_usize;
    let mut window_count = 0_usize;

    for range in array_split_ranges(aligned.len(), 3) {
        if range.len() < 40 {
            continue;
        }
        window_count += 1;
        let wy: Vec<f64> = aligned[range.clone()].iter().map(|(yv, _)| *yv).collect();
        let wx: Vec<f64> = aligned[range].iter().map(|(_, xv)| *xv).collect();
        let metrics = analyze_cointegration(&wy, &wx);
        coint_pvalues.push(metrics.coint_pvalue);
        betas.push(metrics.beta);
        half_lives.push(metrics.half_life);
        return_corrs.push(metrics.return_corr);

        let passes = metrics.beta.is_finite()
            && metrics.beta > 0.0
            && metrics.coint_pvalue <= max_coint_pvalue
            && metrics.half_life >= min_half_life
            && metrics.half_life <= max_half_life;
        if passes {
            pass_count += 1;
        }
    }

    if window_count == 0 {
        return PairStabilityResult {
            window_count: 0,
            pass_count: 0,
            pass_rate: 0.0,
            mean_coint_pvalue: None,
            beta_dispersion: None,
            half_life_dispersion: None,
            return_corr_dispersion: None,
            structural_break_risk: 1.0,
            stability_band: "low".to_string(),
            stability_score: 0.0,
        };
    }

    let finite_coint: Vec<f64> = coint_pvalues.into_iter().filter(|v| v.is_finite()).collect();
    let finite_betas: Vec<f64> = betas.into_iter().filter(|v| v.is_finite()).collect();
    let finite_hl: Vec<f64> = half_lives.into_iter().filter(|v| v.is_finite()).collect();
    let finite_rc: Vec<f64> = return_corrs.into_iter().filter(|v| v.is_finite()).collect();

    let pass_rate = (pass_count as f64) / (window_count as f64);
    let mean_coint_pvalue = if finite_coint.is_empty() {
        1.0
    } else {
        finite_coint.iter().sum::<f64>() / (finite_coint.len() as f64)
    };
    let mean_beta = if finite_betas.is_empty() {
        0.0
    } else {
        finite_betas.iter().map(|v| v.abs()).sum::<f64>() / (finite_betas.len() as f64)
    };
    let mean_hl = if finite_hl.is_empty() {
        0.0
    } else {
        finite_hl.iter().map(|v| v.abs()).sum::<f64>() / (finite_hl.len() as f64)
    };

    let beta_dispersion = if finite_betas.is_empty() {
        1.0
    } else {
        (pop_std(&finite_betas) / mean_beta.max(1e-9)).clamp(0.0, 1.0)
    };
    let half_life_dispersion = if finite_hl.is_empty() {
        1.0
    } else {
        (pop_std(&finite_hl) / mean_hl.max(1e-9)).clamp(0.0, 1.0)
    };
    let return_corr_dispersion = if finite_rc.is_empty() {
        1.0
    } else {
        (pop_std(&finite_rc) / 0.5).clamp(0.0, 1.0)
    };

    let structural_break_risk = ((0.50 * (1.0 - pass_rate))
        + (0.20 * beta_dispersion)
        + (0.20 * half_life_dispersion)
        + (0.10 * return_corr_dispersion))
        .clamp(0.0, 1.0);
    let stability_score = ((0.50 * pass_rate)
        + (0.20 * (1.0 - mean_coint_pvalue.clamp(0.0, 1.0)))
        + (0.15 * (1.0 - beta_dispersion))
        + (0.10 * (1.0 - half_life_dispersion))
        + (0.05 * (1.0 - return_corr_dispersion)))
        .clamp(0.0, 1.0);

    let stability_band = if stability_score >= 0.70 {
        "high"
    } else if stability_score >= 0.45 {
        "medium"
    } else {
        "low"
    }
    .to_string();

    PairStabilityResult {
        window_count,
        pass_count,
        pass_rate,
        mean_coint_pvalue: Some(mean_coint_pvalue),
        beta_dispersion: Some(beta_dispersion),
        half_life_dispersion: Some(half_life_dispersion),
        return_corr_dispersion: Some(return_corr_dispersion),
        structural_break_risk,
        stability_band,
        stability_score,
    }
}

/// Estimate short-borrow proxy profile from close prices and traded volume.
pub fn estimate_short_borrow_profile(
    close: &[f64],
    volume: &[f64],
    params: ShortBorrowParams,
) -> ShortBorrowProfile {
    let aligned: Vec<(f64, f64)> = close
        .iter()
        .copied()
        .zip(volume.iter().copied())
        .filter(|(c, v)| c.is_finite() && v.is_finite())
        .collect();

    if aligned.is_empty() {
        return ShortBorrowProfile {
            median_notional_brl: 0.0,
            realized_vol_annual: f64::INFINITY,
            liquidity_score: 0.0,
            short_score: 0.0,
            borrow_rate_annual: params.max_rate_annual,
            short_eligible: false,
            margin_haircut: 0.50,
            source: "proxy".to_string(),
        };
    }

    let notionals: Vec<f64> = aligned.iter().map(|(c, v)| c * v).collect();
    let closes: Vec<f64> = aligned.iter().map(|(c, _)| *c).collect();
    let median_notional = median(&notionals);
    let min_close = closes.iter().copied().fold(f64::INFINITY, f64::min);
    let raw_vol = sample_std(&pct_change(&closes)) * 252.0_f64.sqrt();
    let realized_vol = if raw_vol.is_finite() {
        raw_vol
    } else {
        params.vol_cap
    };

    let denom = params.liquidity_span_multiple.ln().max(1e-9);
    let liquidity_score = ((median_notional.max(1.0) / params.min_median_notional_brl.max(1.0))
        .ln()
        / denom)
        .clamp(0.0, 1.0);
    let vol_score =
        ((realized_vol - params.vol_floor) / (params.vol_cap - params.vol_floor).max(1e-9))
            .clamp(0.0, 1.0);
    let short_score = ((0.7 * liquidity_score) + (0.3 * (1.0 - vol_score))).clamp(0.0, 1.0);
    let borrow_rate =
        params.base_rate_annual + ((params.max_rate_annual - params.base_rate_annual) * (1.0 - short_score));
    let short_eligible = median_notional >= params.min_median_notional_brl
        && min_close >= params.min_price
        && short_score >= params.min_short_score;

    ShortBorrowProfile {
        median_notional_brl: median_notional,
        realized_vol_annual: realized_vol,
        liquidity_score,
        short_score,
        borrow_rate_annual: borrow_rate,
        short_eligible,
        margin_haircut: 0.50,
        source: "proxy".to_string(),
    }
}

/// Compute rolling z-score of `current_spread` against the trailing `window` observations.
pub fn compute_zscore(history: &[f64], current_spread: f64, window: usize) -> Option<f64> {
    let clean: Vec<f64> = history.iter().copied().filter(|v| v.is_finite()).collect();
    if clean.is_empty() {
        return None;
    }
    let tail = if clean.len() > window {
        &clean[clean.len() - window..]
    } else {
        &clean[..]
    };
    let min_required = 20_usize;
    if tail.len() < min_required {
        return None;
    }
    let std = sample_std(tail);
    if !std.is_finite() || std <= 1e-12 {
        return None;
    }
    let mean = tail.iter().sum::<f64>() / (tail.len() as f64);
    Some((current_spread - mean) / std)
}
