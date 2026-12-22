//! Local market data loaders (Parquet OHLCV + Adj Close + Corporate Actions,
//! SELIC/CDI daily CSV, IPCA monthly CSV, YAML configs, anomaly detection).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use iwb_data::parquet_io::{inspect_parquet_metadata, read_ohlcv_full_parquet};
use iwb_domain::backtest::MarketBar;
use iwb_domain::investments::{DatedSeries, IpcaMonthlyRow};
use iwb_domain::pairs_trading::OhlcvBar as PairsOhlcvBar;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoConfigInfo {
    pub name: String,
    pub path: String,
    pub display_name: String,
    pub strategies: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct BacktestConfigDefaults {
    pub initial_capital: Option<f64>,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub data_source: Option<String>,
    pub cache_path: Option<String>,
    pub fee_rate: Option<f64>,
    pub buy_slippage: Option<f64>,
    pub sell_slippage: Option<f64>,
    pub strategies: Vec<String>,
}

/// Scan `configs/*.yaml` and extract display name and configured strategies.
pub fn discover_repo_configs(workspace_root: &Path) -> Vec<RepoConfigInfo> {
    let configs_dir = workspace_root.join("configs");
    let Ok(entries) = std::fs::read_dir(&configs_dir) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !matches!(ext, "yaml" | "yml") {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(file_name);
        let display_name = stem
            .split('_')
            .map(|part| {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ");

        let strategies = parse_strategies_from_yaml(&path);
        out.push(RepoConfigInfo {
            name: stem.to_string(),
            path: format!("configs/{file_name}"),
            display_name,
            strategies,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Parse backtest defaults (`data_source`, `cache_path`, `start_date`, `end_date`, costs, strategies) from a YAML config.
pub fn parse_backtest_config_yaml(
    workspace_root: &Path,
    config_path: &str,
) -> BacktestConfigDefaults {
    let candidate = PathBuf::from(config_path);
    let path = if candidate.is_file() {
        candidate
    } else {
        workspace_root.join(config_path)
    };
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return BacktestConfigDefaults::default();
    };
    let Ok(val) = serde_yml::from_str::<serde_json::Value>(&raw) else {
        return BacktestConfigDefaults::default();
    };

    let mut defaults = BacktestConfigDefaults::default();
    if let Some(bt) = val.get("backtest").and_then(|v| v.as_object()) {
        defaults.initial_capital = bt.get("initial_capital").and_then(|v| v.as_f64());
        defaults.start_date = bt
            .get("start_date")
            .and_then(|v| v.as_str())
            .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok());
        defaults.end_date = bt
            .get("end_date")
            .and_then(|v| v.as_str())
            .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok());
        defaults.data_source = bt
            .get("data_source")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        defaults.cache_path = bt
            .get("cache_path")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        defaults.fee_rate = bt.get("fee_rate").and_then(|v| v.as_f64());
        let shared_slip = bt.get("slippage").and_then(|v| v.as_f64());
        defaults.buy_slippage = bt
            .get("buy_slippage")
            .and_then(|v| v.as_f64())
            .or(shared_slip);
        defaults.sell_slippage = bt
            .get("sell_slippage")
            .and_then(|v| v.as_f64())
            .or(shared_slip);
    }
    defaults.strategies = parse_strategies_from_yaml(&path);
    defaults
}

fn parse_strategies_from_yaml(path: &Path) -> Vec<String> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(val) = serde_yml::from_str::<serde_json::Value>(&raw) else {
        return Vec::new();
    };
    if let Some(arr) = val.get("strategies").and_then(|v| v.as_array()) {
        return arr
            .iter()
            .filter_map(|item| {
                item.as_str()
                    .map(ToOwned::to_owned)
                    .or_else(|| {
                        item.get("name")
                            .and_then(|n| n.as_str())
                            .map(ToOwned::to_owned)
                    })
                    .or_else(|| {
                        item.get("type")
                            .and_then(|n| n.as_str())
                            .map(ToOwned::to_owned)
                    })
            })
            .collect();
    }
    if let Some(map) = val.get("strategies").and_then(|v| v.as_object()) {
        return map.keys().cloned().collect();
    }
    Vec::new()
}

/// Detect data quality anomalies (upstream Yahoo flatlines >= 15 sessions or jumps > 60%).
pub fn detect_series_anomalies(asset_id: &str, dates: &[NaiveDate], values: &[f64]) -> Vec<String> {
    let mut warnings = Vec::new();
    if dates.len() != values.len() || values.len() < 2 {
        return warnings;
    }

    let mut cur_flat = 0_usize;
    let mut max_flat = 0_usize;
    let mut max_flat_start: Option<NaiveDate> = None;
    let mut max_flat_end: Option<NaiveDate> = None;
    let mut cur_flat_start = dates[0];

    let mut max_jump = 0.0_f64;
    let mut max_jump_date: Option<NaiveDate> = None;

    for i in 1..values.len() {
        let prev = values[i - 1];
        let curr = values[i];
        if prev > 0.0 && curr > 0.0 {
            if (curr - prev).abs() < 1e-9 {
                if cur_flat == 0 {
                    cur_flat_start = dates[i - 1];
                }
                cur_flat += 1;
                if cur_flat > max_flat {
                    max_flat = cur_flat;
                    max_flat_start = Some(cur_flat_start);
                    max_flat_end = Some(dates[i]);
                }
            } else {
                cur_flat = 0;
            }

            let ret = ((curr / prev) - 1.0).abs();
            if ret > max_jump {
                max_jump = ret;
                max_jump_date = Some(dates[i]);
            }
        }
    }

    if max_flat >= 15 {
        let range = match (max_flat_start, max_flat_end) {
            (Some(s), Some(e)) => format!(" ({s} a {e})"),
            _ => String::new(),
        };
        warnings.push(format!(
            "Alerta de qualidade ({asset_id}): detectados {max_flat} pregoes consecutivos com preco congelado (flatline){range}. Fonte externa pode estar corrompida."
        ));
    }
    if max_jump > 0.60 {
        let dt_str = max_jump_date
            .map(|d| format!(" em {d}"))
            .unwrap_or_default();
        warnings.push(format!(
            "Alerta de qualidade ({asset_id}): salto diario anomalo de {:.1}%{dt_str}. Verifique desdobramento ou corrupcao na fonte.",
            max_jump * 100.0
        ));
    }

    warnings
}

/// Resolve a local parquet file for an asset or ticker.
/// Searches `data/investments/` first, then `data/`.
pub fn resolve_asset_parquet(workspace_root: &Path, asset_id: &str) -> Option<PathBuf> {
    let trimmed = asset_id.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower_raw = trimmed.to_ascii_lowercase();
    let no_sa = lower_raw.strip_suffix(".sa").unwrap_or(&lower_raw);
    let sanitized = no_sa.replace('^', "").replace(['-', '='], "_");
    let slug_underscore = lower_raw.replace('^', "").replace(['.', '-', '='], "_");

    let mut names = vec![
        format!("{no_sa}.parquet"),
        format!("{no_sa}_sa.parquet"),
        format!("{sanitized}.parquet"),
        format!("{sanitized}_sa.parquet"),
        format!("{slug_underscore}.parquet"),
        format!("tmp_{no_sa}.parquet"),
        format!("tmp_{sanitized}.parquet"),
        format!("{no_sa}_benchmark.parquet"),
        format!("{trimmed}_benchmark.parquet"),
    ];
    // Handle Yahoo ^BVSP alias
    if no_sa == "ibov" || no_sa == "^bvsp" || sanitized == "bvsp" {
        names.push("bvsp.parquet".to_string());
        names.push("^bvsp.parquet".to_string());
    }
    if no_sa == "btc-brl" || sanitized == "btc_brl" || no_sa == "btcbrl" {
        names.insert(0, "btc_brl.parquet".to_string());
    }

    let search_dirs = [
        workspace_root.join("data").join("investments"),
        workspace_root.join("data"),
    ];
    for dir in &search_dirs {
        for name in &names {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn load_fixed_income_index_csv(
    workspace_root: &Path,
    asset_id: &str,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
) -> Option<DatedSeries> {
    let lower = asset_id.trim().to_ascii_lowercase();
    let fi_dir = workspace_root.join("data").join("fixed_income_indexes");
    let filename = match lower.as_str() {
        "cdi_index" | "cdi" => "cdi.csv",
        "idka_ipca_2a" => "idka_ipca_2a.csv",
        "idka_pre_2a" => "idka_pre_2a.csv",
        "ima_b" | "imab" => "ima_b.csv",
        "ima_b_5" | "imab5" => "ima_b_5.csv",
        "irf_m" | "irfm" => "irf_m.csv",
        _ => return None,
    };
    let path = fi_dir.join(filename);
    if !path.is_file() {
        return None;
    }

    let mut rdr = csv::Reader::from_path(path).ok()?;
    let second_header = rdr
        .headers()
        .ok()
        .and_then(|h| h.get(1))
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let is_daily_rate = (lower == "cdi_index" || lower == "cdi")
        && matches!(second_header.as_str(), "rate" | "daily_rate" | "pct");
    let mut by_date = BTreeMap::new();

    for rec in rdr.records().flatten() {
        let Some(d_str) = rec.get(0) else { continue };
        let Some(v_str) = rec.get(1) else { continue };
        let dt = NaiveDate::parse_from_str(d_str.trim(), "%Y-%m-%d")
            .or_else(|_| NaiveDate::parse_from_str(d_str.trim(), "%d/%m/%Y"))
            .ok();
        let val = v_str.trim().replace(',', ".").parse::<f64>().ok();
        if let (Some(dt), Some(v)) = (dt, val) {
            if !v.is_finite() {
                continue;
            }
            if let Some(s) = start_date {
                if dt < s {
                    continue;
                }
            }
            if let Some(e) = end_date {
                if dt > e {
                    continue;
                }
            }
            by_date.insert(dt, v);
        }
    }

    if by_date.len() < 2 {
        return None;
    }

    if is_daily_rate {
        let mut dates = Vec::with_capacity(by_date.len());
        let mut values = Vec::with_capacity(by_date.len());
        let mut acc = 100.0_f64;
        for (idx, (dt, raw)) in by_date.into_iter().enumerate() {
            let daily = normalize_daily_rate(raw);
            if idx > 0 {
                acc *= 1.0 + daily;
            }
            dates.push(dt);
            values.push(acc);
        }
        DatedSeries::new(dates, values).ok()
    } else {
        let dates: Vec<NaiveDate> = by_date.keys().copied().collect();
        let values: Vec<f64> = by_date.values().copied().collect();
        DatedSeries::new(dates, values).ok()
    }
}

fn load_fx_synthesized_bdr_series(
    workspace_root: &Path,
    asset_id: &str,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    use_adjusted_close: bool,
) -> Option<(DatedSeries, Vec<String>)> {
    let upper = asset_id.trim().to_ascii_uppercase();
    let (underlying, label) = match upper.as_str() {
        "BQUA39" => ("QUAL", "iShares QUAL (USD) x USDBRL=X"),
        "BKXI39" => ("KXI", "iShares KXI (USD) x USDBRL=X"),
        _ => return None,
    };

    let (base_opt, mut w1) =
        load_parquet_price_series(workspace_root, underlying, start_date, end_date, use_adjusted_close);
    let (fx_opt, w2) =
        load_parquet_price_series(workspace_root, "USDBRL=X", start_date, end_date, false);
    let (Some(base), Some(fx)) = (base_opt, fx_opt) else {
        return None;
    };
    w1.extend(w2);

    let fx_map: BTreeMap<NaiveDate, f64> = fx.dates.into_iter().zip(fx.values).collect();
    let mut dates = Vec::new();
    let mut values = Vec::new();
    for (dt, px) in base.dates.into_iter().zip(base.values) {
        if let Some((_, &fx_rate)) = fx_map.range(..=dt).next_back() {
            let brl = px * fx_rate;
            if brl.is_finite() && brl > 0.0 {
                dates.push(dt);
                values.push(brl);
            }
        }
    }
    if dates.len() < 2 {
        return None;
    }
    w1.push(format!(
        "Proxy cambial auditado ({upper}): sintetizado via {label} (nao inclui spread local nem taxa de custoria do BDR)."
    ));
    w1.extend(detect_series_anomalies(&upper, &dates, &values));
    DatedSeries::new(dates, values).ok().map(|s| (s, w1))
}

fn load_parquet_price_series(
    workspace_root: &Path,
    asset_id: &str,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    use_adjusted_close: bool,
) -> (Option<DatedSeries>, Vec<String>) {
    let Some(path) = resolve_asset_parquet(workspace_root, asset_id) else {
        return (None, Vec::new());
    };
    let Ok(rows) = read_ohlcv_full_parquet(&path) else {
        return (
            None,
            vec![format!(
                "Falha ao ler cache Parquet local para {asset_id} ({}).",
                path.display()
            )],
        );
    };

    let mut by_date = BTreeMap::new();
    for row in rows {
        let price = if use_adjusted_close {
            row.adj_close.unwrap_or(row.close)
        } else {
            row.close
        };
        if price > 0.0 && price.is_finite() {
            if let Some(dt) = DateTime::<Utc>::from_timestamp_millis(row.timestamp_ms) {
                let d = dt.date_naive();
                if let Some(s) = start_date {
                    if d < s {
                        continue;
                    }
                }
                if let Some(e) = end_date {
                    if d > e {
                        continue;
                    }
                }
                by_date.insert(d, price);
            }
        }
    }
    if by_date.len() < 2 {
        return (None, Vec::new());
    }
    let dates: Vec<NaiveDate> = by_date.keys().copied().collect();
    let values: Vec<f64> = by_date.values().copied().collect();
    let warnings = detect_series_anomalies(asset_id, &dates, &values);
    (DatedSeries::new(dates, values).ok(), warnings)
}

/// Load a daily price `DatedSeries` from local Parquet, fixed-income CSV index, or audited FX proxy,
/// sliced strictly to `start_date..=end_date`, using `Adj Close` when `use_adjusted_close` is true.
pub fn load_local_price_series(
    workspace_root: &Path,
    asset_id: &str,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    use_adjusted_close: bool,
) -> (Option<DatedSeries>, Vec<String>) {
    let (direct, warnings) =
        load_parquet_price_series(workspace_root, asset_id, start_date, end_date, use_adjusted_close);
    if direct.is_some() {
        return (direct, warnings);
    }

    if let Some((proxy_series, proxy_warnings)) =
        load_fx_synthesized_bdr_series(workspace_root, asset_id, start_date, end_date, use_adjusted_close)
    {
        return (Some(proxy_series), proxy_warnings);
    }

    if let Some(fi_series) = load_fixed_income_index_csv(workspace_root, asset_id, start_date, end_date) {
        let w = detect_series_anomalies(asset_id, &fi_series.dates, &fi_series.values);
        return (Some(fi_series), w);
    }

    (None, warnings)
}

/// Load OHLCV `MarketBar` series from a local Parquet path or ticker, preserving `dividends` & `stock_splits`
/// and slicing strictly to `start_date..=end_date`.
pub fn load_market_bars(
    workspace_root: &Path,
    path_hint: Option<&str>,
    data_source: Option<&str>,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
) -> (Vec<MarketBar>, String, Vec<String>) {
    let resolve_hint = |hint: &str| -> Option<PathBuf> {
        let p = PathBuf::from(hint);
        if p.is_file() {
            return Some(p);
        }
        let joined = workspace_root.join(hint);
        if joined.is_file() {
            return Some(joined);
        }
        resolve_asset_parquet(workspace_root, hint)
    };

    let resolved = path_hint
        .and_then(resolve_hint)
        .or_else(|| data_source.and_then(resolve_hint))
        .or_else(|| resolve_asset_parquet(workspace_root, "BOVA11"))
        .or_else(|| resolve_asset_parquet(workspace_root, "WEGE3"))
        .or_else(|| resolve_asset_parquet(workspace_root, "btc_brl"));

    if let Some(path) = resolved {
        let source_label = data_source
            .map(ToOwned::to_owned)
            .or_else(|| {
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_ascii_uppercase())
            })
            .unwrap_or_else(|| "LOCAL_PARQUET".to_string());

        if let Ok(rows) = read_ohlcv_full_parquet(&path) {
            let mut by_date: BTreeMap<NaiveDate, MarketBar> = BTreeMap::new();
            for r in rows {
                let Some(ts) = DateTime::<Utc>::from_timestamp_millis(r.timestamp_ms) else {
                    continue;
                };
                let d = ts.date_naive();
                if let Some(s) = start_date {
                    if d < s {
                        continue;
                    }
                }
                if let Some(e) = end_date {
                    if d > e {
                        continue;
                    }
                }
                if r.close > 0.0 && r.close.is_finite() {
                    by_date.insert(
                        d,
                        MarketBar {
                            timestamp: ts,
                            open: if r.open > 0.0 && r.open.is_finite() {
                                r.open
                            } else {
                                r.close
                            },
                            high: if r.high > 0.0 && r.high.is_finite() {
                                r.high
                            } else {
                                r.close
                            },
                            low: if r.low > 0.0 && r.low.is_finite() {
                                r.low
                            } else {
                                r.close
                            },
                            close: r.close,
                            volume: if r.volume.is_finite() {
                                r.volume.max(0.0)
                            } else {
                                0.0
                            },
                            dividends: r.dividends,
                            stock_splits: r.stock_splits,
                        },
                    );
                }
            }
            let bars: Vec<MarketBar> = by_date.into_values().collect();
            if !bars.is_empty() {
                let dates: Vec<NaiveDate> = bars.iter().map(|b| b.timestamp.date_naive()).collect();
                let closes: Vec<f64> = bars.iter().map(|b| b.close).collect();
                let warnings = detect_series_anomalies(&source_label, &dates, &closes);
                return (bars, source_label, warnings);
            }
        }
    }

    // Deterministic synthetic fallback only if no local parquet exists (e.g., isolated temp test cwd).
    let start = start_date.unwrap_or_else(|| NaiveDate::from_ymd_opt(2023, 1, 2).expect("date"));
    let mut price = 100.0_f64;
    let mut out = Vec::with_capacity(252);
    for i in 0..252 {
        let dt = start + chrono::Duration::days(i);
        if let Some(e) = end_date {
            if dt > e {
                break;
            }
        }
        let drift = 0.0004 + 0.008 * ((i as f64) * 0.15).sin();
        let open = price;
        price = (price * (1.0 + drift)).max(1.0);
        let high = open.max(price) * 1.005;
        let low = open.min(price) * 0.995;
        let ts = dt.and_hms_opt(12, 0, 0).expect("hms").and_utc();
        out.push(MarketBar {
            timestamp: ts,
            open,
            high,
            low,
            close: price,
            volume: 100_000.0,
            dividends: 0.0,
            stock_splits: 0.0,
        });
    }
    (
        out,
        "SYNTHETIC_FALLBACK".to_string(),
        vec!["Nenhum cache Parquet local encontrado; usando serie sintetica deterministica de fallback.".to_string()],
    )
}

/// Load `iwb_domain::pairs_trading::OhlcvBar` series for a B3 ticker from local Parquet.
pub fn load_pairs_ohlcv_bars(
    workspace_root: &Path,
    ticker: &str,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
) -> Option<Vec<PairsOhlcvBar>> {
    let path = resolve_asset_parquet(workspace_root, ticker)?;
    let rows = read_ohlcv_full_parquet(&path).ok()?;
    let mut by_date: BTreeMap<NaiveDate, PairsOhlcvBar> = BTreeMap::new();
    for r in rows {
        let Some(ts) = DateTime::<Utc>::from_timestamp_millis(r.timestamp_ms) else {
            continue;
        };
        let d = ts.date_naive();
        if let Some(s) = start_date {
            if d < s {
                continue;
            }
        }
        if let Some(e) = end_date {
            if d > e {
                continue;
            }
        }
        if r.close > 0.0 && r.close.is_finite() {
            by_date.insert(
                d,
                PairsOhlcvBar {
                    date: d,
                    open: if r.open > 0.0 && r.open.is_finite() {
                        r.open
                    } else {
                        r.close
                    },
                    high: if r.high > 0.0 && r.high.is_finite() {
                        r.high
                    } else {
                        r.close
                    },
                    low: if r.low > 0.0 && r.low.is_finite() {
                        r.low
                    } else {
                        r.close
                    },
                    close: r.close,
                    adj_close: r.adj_close.unwrap_or(r.close),
                    volume: if r.volume.is_finite() {
                        r.volume.max(0.0)
                    } else {
                        0.0
                    },
                    dividends: r.dividends,
                    stock_splits: r.stock_splits,
                },
            );
        }
    }
    if by_date.len() < 10 {
        return None;
    }
    Some(by_date.into_values().collect())
}

/// Normalize a raw daily rate value from BCB SGS / local CSV:
/// - `< 0.01`: already daily decimal factor (e.g. `0.0005166` = 0.05166%/day)
/// - `0.01..=0.5`: daily percentage (e.g. `0.05166` = 0.05166%/day -> divide by 100)
/// - `> 0.5`: annualized percentage fallback (e.g. `13.65` = 13.65%/yr)
pub fn normalize_daily_rate(raw_val: f64) -> f64 {
    if raw_val < 0.01 {
        raw_val
    } else if raw_val <= 0.5 {
        raw_val / 100.0
    } else {
        (1.0 + raw_val / 100.0).powf(1.0 / 252.0) - 1.0
    }
}

fn load_daily_rate_csv(path: &Path) -> BTreeMap<NaiveDate, f64> {
    let mut map = BTreeMap::new();
    let Ok(mut rdr) = csv::Reader::from_path(path) else {
        return map;
    };
    for record in rdr.records().flatten() {
        let Some(d_str) = record.get(0) else {
            continue;
        };
        let Some(v_str) = record.get(1) else {
            continue;
        };
        let parsed_date = NaiveDate::parse_from_str(d_str.trim(), "%Y-%m-%d")
            .or_else(|_| NaiveDate::parse_from_str(d_str.trim(), "%d/%m/%Y"));
        let Ok(dt) = parsed_date else {
            continue;
        };
        let Ok(raw_val) = v_str.trim().replace(',', ".").parse::<f64>() else {
            continue;
        };
        if raw_val.is_finite() && raw_val >= 0.0 {
            map.insert(dt, normalize_daily_rate(raw_val));
        }
    }
    map
}

/// Load daily SELIC rate map from `data/selic_daily.csv` (returns daily decimal factor, e.g. 0.0005166).
pub fn load_selic_daily_rates(workspace_root: &Path) -> BTreeMap<NaiveDate, f64> {
    load_daily_rate_csv(&workspace_root.join("data").join("selic_daily.csv"))
}

/// Load daily CDI rate map from `data/fixed_income_indexes/cdi.csv`, falling back to SELIC if absent.
/// Supports both `date,close` (accumulated index level -> daily return `c_t / c_{t-1} - 1`)
/// and `date,rate` (daily rate).
pub fn load_cdi_daily_rates(workspace_root: &Path) -> BTreeMap<NaiveDate, f64> {
    let path = workspace_root
        .join("data")
        .join("fixed_income_indexes")
        .join("cdi.csv");
    if let Ok(mut rdr) = csv::Reader::from_path(&path) {
        let second_header = rdr
            .headers()
            .ok()
            .and_then(|h| h.get(1))
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        if matches!(second_header.as_str(), "close" | "index" | "value") {
            let mut levels = BTreeMap::new();
            for rec in rdr.records().flatten() {
                let (Some(d_str), Some(v_str)) = (rec.get(0), rec.get(1)) else {
                    continue;
                };
                let parsed_date = NaiveDate::parse_from_str(d_str.trim(), "%Y-%m-%d")
                    .or_else(|_| NaiveDate::parse_from_str(d_str.trim(), "%d/%m/%Y"));
                let parsed_val = v_str.trim().replace(',', ".").parse::<f64>();
                if let (Ok(dt), Ok(v)) = (parsed_date, parsed_val) {
                    if v.is_finite() && v > 0.0 {
                        levels.insert(dt, v);
                    }
                }
            }
            let mut daily_map = BTreeMap::new();
            let mut prev: Option<f64> = None;
            for (dt, lvl) in levels {
                if let Some(p) = prev {
                    let r = (lvl / p) - 1.0;
                    if r.is_finite() && (0.0..0.05).contains(&r) {
                        daily_map.insert(dt, r);
                    }
                }
                prev = Some(lvl);
            }
            if !daily_map.is_empty() {
                return daily_map;
            }
        }
    }
    let cdi = load_daily_rate_csv(&path);
    if !cdi.is_empty() {
        cdi
    } else {
        load_selic_daily_rates(workspace_root)
    }
}

/// Load monthly IPCA rows from `data/ipca_monthly.csv` (supports 3-col `year,month,rate` decimal
/// and 2-col `date,pct` formats), with deterministic fallback only if file is absent/empty.
pub fn load_ipca_monthly_rows(workspace_root: &Path) -> Vec<IpcaMonthlyRow> {
    let mut out = Vec::new();
    let path = workspace_root.join("data").join("ipca_monthly.csv");
    if let Ok(mut rdr) = csv::ReaderBuilder::new().flexible(true).from_path(path) {
        for record in rdr.records().flatten() {
            if record.len() >= 3 {
                let y = record.get(0).and_then(|s| s.trim().parse::<i32>().ok());
                let m = record.get(1).and_then(|s| s.trim().parse::<u32>().ok());
                let r = record
                    .get(2)
                    .and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok());
                if let (Some(year), Some(month), Some(raw_rate)) = (y, m, r) {
                    if (1..=12).contains(&month) && raw_rate.is_finite() {
                        // Local CSV stores decimal monthly rate (e.g. 0.0058 = 0.58%/mo).
                        // Guard against percentage-encoded files (> 25% in a single month).
                        let rate = if raw_rate.abs() > 0.25 {
                            raw_rate / 100.0
                        } else {
                            raw_rate
                        };
                        out.push(IpcaMonthlyRow { year, month, rate });
                        continue;
                    }
                }
            }
            if record.len() >= 2 {
                let Some(d_str) = record.get(0) else {
                    continue;
                };
                let Some(v_str) = record.get(1) else {
                    continue;
                };
                let parsed_date = NaiveDate::parse_from_str(d_str.trim(), "%Y-%m-%d")
                    .or_else(|_| NaiveDate::parse_from_str(d_str.trim(), "%d/%m/%Y"));
                if let (Ok(dt), Ok(pct)) =
                    (parsed_date, v_str.trim().replace(',', ".").parse::<f64>())
                {
                    if pct.is_finite() {
                        let rate = if pct.abs() > 0.05 { pct / 100.0 } else { pct };
                        out.push(IpcaMonthlyRow {
                            year: chrono::Datelike::year(&dt),
                            month: chrono::Datelike::month(&dt),
                            rate,
                        });
                    }
                }
            }
        }
    }
    if out.is_empty() {
        for year in 2010..=2030 {
            for month in 1..=12 {
                out.push(IpcaMonthlyRow {
                    year,
                    month,
                    rate: 0.004,
                });
            }
        }
    }
    out
}

/// List local parquet files in `data/` and `data/investments/` as lightweight dataset summaries.
pub fn scan_local_parquet_files(workspace_root: &Path) -> Vec<(String, String, i64)> {
    let mut seen = BTreeMap::new();
    let dirs = [
        (workspace_root.join("data"), "data"),
        (
            workspace_root.join("data").join("investments"),
            "data/investments",
        ),
    ];
    for (dir, rel_prefix) in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("parquet") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    let rows = inspect_parquet_metadata(&path)
                        .map(|m| m.num_rows)
                        .unwrap_or(0);
                    seen.entry(stem.to_string()).or_insert((
                        format!("{rel_prefix}/{stem}.parquet"),
                        rows,
                    ));
                }
            }
        }
    }
    seen.into_iter()
        .map(|(stem, (rel, rows))| (stem, rel, rows))
        .collect()
}
