//! Local market data loaders (Parquet OHLCV, SELIC daily CSV, IPCA monthly CSV, YAML configs).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use iwb_data::parquet_io::{inspect_parquet_metadata, read_ohlcv_parquet};
use iwb_domain::backtest::MarketBar;
use iwb_domain::investments::{DatedSeries, IpcaMonthlyRow};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoConfigInfo {
    pub name: String,
    pub path: String,
    pub display_name: String,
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
                    .or_else(|| item.get("name").and_then(|n| n.as_str()).map(ToOwned::to_owned))
                    .or_else(|| item.get("type").and_then(|n| n.as_str()).map(ToOwned::to_owned))
            })
            .collect();
    }
    if let Some(map) = val.get("strategies").and_then(|v| v.as_object()) {
        return map.keys().cloned().collect();
    }
    Vec::new()
}

/// Resolve a local parquet file for an asset or ticker (e.g., `BOVA11` -> `data/bova11_sa.parquet`).
pub fn resolve_asset_parquet(workspace_root: &Path, asset_id: &str) -> Option<PathBuf> {
    let data_dir = workspace_root.join("data");
    let lower = asset_id.trim().to_lowercase().replace(".sa", "");
    let candidates = [
        format!("{lower}_sa.parquet"),
        format!("{lower}.parquet"),
        format!("tmp_{lower}.parquet"),
        format!("{lower}_benchmark.parquet"),
        format!("{}_benchmark.parquet", asset_id.trim()),
    ];
    for name in candidates {
        let p = data_dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Load a daily close `DatedSeries` from a local Parquet file if available.
pub fn load_local_price_series(workspace_root: &Path, asset_id: &str) -> Option<DatedSeries> {
    let path = resolve_asset_parquet(workspace_root, asset_id)?;
    let rows = read_ohlcv_parquet(&path).ok()?;
    let mut by_date = BTreeMap::new();
    for row in rows {
        if row.close > 0.0 && row.close.is_finite() {
            if let Some(dt) = DateTime::<Utc>::from_timestamp_millis(row.timestamp_ms) {
                by_date.insert(dt.date_naive(), row.close);
            }
        }
    }
    if by_date.len() < 2 {
        return None;
    }
    let dates: Vec<NaiveDate> = by_date.keys().copied().collect();
    let values: Vec<f64> = by_date.values().copied().collect();
    DatedSeries::new(dates, values).ok()
}

/// Load OHLCV `MarketBar` series from a local Parquet path or default `data/bova11_sa.parquet`.
pub fn load_market_bars(workspace_root: &Path, path_hint: Option<&str>) -> Vec<MarketBar> {
    let resolved = path_hint
        .and_then(|hint| {
            let p = PathBuf::from(hint);
            if p.is_file() {
                Some(p)
            } else {
                let joined = workspace_root.join(hint);
                if joined.is_file() {
                    Some(joined)
                } else {
                    resolve_asset_parquet(workspace_root, hint)
                }
            }
        })
        .or_else(|| resolve_asset_parquet(workspace_root, "BOVA11"))
        .or_else(|| resolve_asset_parquet(workspace_root, "WEGE3"))
        .or_else(|| resolve_asset_parquet(workspace_root, "btc_brl"));

    if let Some(path) = resolved {
        if let Ok(rows) = read_ohlcv_parquet(&path) {
            let bars: Vec<MarketBar> = rows
                .into_iter()
                .filter_map(|r| {
                    let ts = DateTime::<Utc>::from_timestamp_millis(r.timestamp_ms)?;
                    if r.close > 0.0 && r.close.is_finite() {
                        Some(MarketBar {
                            timestamp: ts,
                            open: if r.open > 0.0 { r.open } else { r.close },
                            high: if r.high > 0.0 { r.high } else { r.close },
                            low: if r.low > 0.0 { r.low } else { r.close },
                            close: r.close,
                            volume: r.volume.max(0.0),
                            dividends: 0.0,
                            stock_splits: 0.0,
                        })
                    } else {
                        None
                    }
                })
                .collect();
            if !bars.is_empty() {
                return bars;
            }
        }
    }

    // Deterministic synthetic fallback if no local parquet is present (e.g., isolated test cwd).
    let start = NaiveDate::from_ymd_opt(2023, 1, 2).expect("date");
    let mut price = 100.0_f64;
    let mut out = Vec::with_capacity(252);
    for i in 0..252 {
        let dt = start + chrono::Duration::days(i);
        let drift = 0.0004 + 0.008 * ((i as f64) * 0.15).sin();
        let open = price;
        price = (price * (1.0 + drift)).max(1.0);
        let high = open.max(price) * 1.005;
        let low = open.min(price) * 0.995;
        let ts = dt
            .and_hms_opt(12, 0, 0)
            .expect("hms")
            .and_utc();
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
    out
}

/// Load daily SELIC rate map from `data/selic_daily.csv` (returns daily decimal factor, e.g. 0.00042).
pub fn load_selic_daily_rates(workspace_root: &Path) -> BTreeMap<NaiveDate, f64> {
    let mut map = BTreeMap::new();
    let path = workspace_root.join("data").join("selic_daily.csv");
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
            // BCB SGS 11 stores daily % (e.g. 0.043739 = 0.043739% per day)
            let daily = if raw_val > 0.5 {
                // Annualized percentage fallback
                (1.0 + raw_val / 100.0).powf(1.0 / 252.0) - 1.0
            } else {
                raw_val / 100.0
            };
            map.insert(dt, daily);
        }
    }
    map
}

/// Load monthly IPCA rows from `data/ipca_monthly.csv`, with deterministic fallback if absent.
pub fn load_ipca_monthly_rows(workspace_root: &Path) -> Vec<IpcaMonthlyRow> {
    let mut out = Vec::new();
    let path = workspace_root.join("data").join("ipca_monthly.csv");
    if let Ok(mut rdr) = csv::Reader::from_path(path) {
        for record in rdr.records().flatten() {
            let Some(d_str) = record.get(0) else {
                continue;
            };
            let Some(v_str) = record.get(1) else {
                continue;
            };
            let parsed_date = NaiveDate::parse_from_str(d_str.trim(), "%Y-%m-%d")
                .or_else(|_| NaiveDate::parse_from_str(d_str.trim(), "%d/%m/%Y"));
            if let (Ok(dt), Ok(pct)) = (parsed_date, v_str.trim().replace(',', ".").parse::<f64>()) {
                if pct.is_finite() {
                    out.push(IpcaMonthlyRow {
                        year: chrono::Datelike::year(&dt),
                        month: chrono::Datelike::month(&dt),
                        rate: pct / 100.0,
                    });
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

/// List local parquet files in `data/` as lightweight dataset summaries.
pub fn scan_local_parquet_files(workspace_root: &Path) -> Vec<(String, String, i64)> {
    let data_dir = workspace_root.join("data");
    let Ok(entries) = std::fs::read_dir(data_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("parquet") {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                let rows = inspect_parquet_metadata(&path)
                    .map(|m| m.num_rows)
                    .unwrap_or(0);
                out.push((stem.to_string(), format!("data/{stem}.parquet"), rows));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}
