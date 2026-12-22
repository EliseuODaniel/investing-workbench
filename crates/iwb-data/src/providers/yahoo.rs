//! Yahoo Finance v8 chart JSON API provider with:
//! - Automatic B3 `.SA` ticker resolution (e.g. `PETR4` -> `PETR4.SA`)
//! - BDR proxy fallback (`BQUA39` -> `QUAL * USDBRL=X`, `BKXI39` -> `KXI * USDBRL=X`) with explicit disclosure
//! - Synthetic `BTC-BRL` fallback (`BTC-USD * USDBRL=X`) when direct `BTC-BRL` is unavailable

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{DataError, DataResult};
use crate::providers::{MarketBar, MarketDataProvider, ProviderFetchRequest, ProviderFetchResult};

pub const DEFAULT_YAHOO_CHART_BASE_URL: &str = "https://query1.finance.yahoo.com/v8/finance/chart";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyDisclosure {
    pub requested_symbol: String,
    pub underlying_symbol: String,
    pub fx_symbol: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YahooFetchEnvelope {
    pub result: ProviderFetchResult,
    pub resolved_symbol: String,
    pub proxy_disclosure: Option<ProxyDisclosure>,
}

#[derive(Debug, Clone)]
pub struct YahooFinanceProvider {
    client: reqwest::Client,
    base_url: String,
}

impl Default for YahooFinanceProvider {
    fn default() -> Self {
        Self::new(DEFAULT_YAHOO_CHART_BASE_URL)
    }
}

impl YahooFinanceProvider {
    pub fn new(base_url: impl Into<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent("InvestingWorkbench/2.0 (Rust)")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            client,
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }

    /// Resolve a user-facing ticker to Yahoo Finance's symbol convention.
    /// Brazilian B3 equities/ETFs/FIIs/BDRs (4 uppercase letters + 1-2 digits, e.g. `PETR4`, `BOVA11`, `BQUA39`)
    /// are automatically suffixed with `.SA`.
    pub fn resolve_yahoo_symbol(raw: &str) -> String {
        let trimmed = raw.trim().to_ascii_uppercase();
        if trimmed.contains('.') || trimmed.contains('-') || trimmed.contains('=') || trimmed.starts_with('^') {
            return trimmed;
        }
        let bytes = trimmed.as_bytes();
        let is_b3 = (bytes.len() == 5 || bytes.len() == 6)
            && bytes[..4].iter().all(|b| b.is_ascii_uppercase())
            && bytes[4..].iter().all(|b| b.is_ascii_digit());
        if is_b3 {
            format!("{trimmed}.SA")
        } else {
            trimmed
        }
    }

    /// Return proxy mapping `(underlying_usd_symbol, fx_symbol, reason)` if the ticker has a known fallback.
    pub fn proxy_spec(raw: &str) -> Option<(&'static str, &'static str, &'static str)> {
        let upper = raw.trim().to_ascii_uppercase();
        let base = upper.strip_suffix(".SA").unwrap_or(&upper);
        match base {
            "BQUA39" => Some((
                "QUAL",
                "USDBRL=X",
                "BQUA39 BDR synthesized from iShares QUAL (USD) multiplied by USDBRL=X FX rate; excludes BDR spread and local liquidity effects.",
            )),
            "BKXI39" => Some((
                "KXI",
                "USDBRL=X",
                "BKXI39 BDR synthesized from iShares KXI (USD) multiplied by USDBRL=X FX rate; excludes BDR spread and local liquidity effects.",
            )),
            "BTC-BRL" | "BTCBRL" => Some((
                "BTC-USD",
                "USDBRL=X",
                "Synthetic BTC-BRL computed as BTC-USD multiplied by USDBRL=X FX rate.",
            )),
            _ => None,
        }
    }

    /// Fetch series with full proxy disclosure metadata.
    pub async fn fetch_with_disclosure(
        &self,
        request: &ProviderFetchRequest,
    ) -> DataResult<YahooFetchEnvelope> {
        let resolved = Self::resolve_yahoo_symbol(&request.series_id);
        match self
            .fetch_chart_symbol(&resolved, request.start_date, request.end_date)
            .await
        {
            Ok(bars) if !bars.is_empty() => Ok(YahooFetchEnvelope {
                result: ProviderFetchResult {
                    provider: self.provider_id().to_string(),
                    series_id: request.series_id.clone(),
                    fetched_at: Utc::now(),
                    bars,
                },
                resolved_symbol: resolved,
                proxy_disclosure: None,
            }),
            direct_outcome => {
                if let Some((underlying, fx, reason)) = Self::proxy_spec(&request.series_id) {
                    let base_bars = self
                        .fetch_chart_symbol(underlying, request.start_date, request.end_date)
                        .await?;
                    let fx_bars = self
                        .fetch_chart_symbol(fx, request.start_date, request.end_date)
                        .await?;
                    let synthesized = synthesize_fx_bars(&base_bars, &fx_bars);
                    if synthesized.is_empty() {
                        return Err(DataError::InvalidData(format!(
                            "no overlapping dates for proxy {} * {}",
                            underlying, fx
                        )));
                    }
                    return Ok(YahooFetchEnvelope {
                        result: ProviderFetchResult {
                            provider: self.provider_id().to_string(),
                            series_id: request.series_id.clone(),
                            fetched_at: Utc::now(),
                            bars: synthesized,
                        },
                        resolved_symbol: format!("{underlying}*{fx}"),
                        proxy_disclosure: Some(ProxyDisclosure {
                            requested_symbol: request.series_id.clone(),
                            underlying_symbol: underlying.to_string(),
                            fx_symbol: fx.to_string(),
                            reason: reason.to_string(),
                        }),
                    });
                }
                match direct_outcome {
                    Err(e) => Err(e),
                    Ok(_) => Err(DataError::NotFound(format!(
                        "Yahoo Finance returned empty bars for {resolved}"
                    ))),
                }
            }
        }
    }

    async fn fetch_chart_symbol(
        &self,
        symbol: &str,
        start_date: Option<NaiveDate>,
        end_date: Option<NaiveDate>,
    ) -> DataResult<Vec<MarketBar>> {
        let period1 = start_date
            .and_then(|d| d.and_hms_opt(0, 0, 0))
            .map(|dt| dt.and_utc().timestamp())
            .unwrap_or(946_684_800); // 2000-01-01
        let period2 = end_date
            .and_then(|d| d.and_hms_opt(23, 59, 59))
            .map(|dt| dt.and_utc().timestamp())
            .unwrap_or_else(|| Utc::now().timestamp());

        let url = format!(
            "{}/{}?interval=1d&period1={}&period2={}&events=div,splits",
            self.base_url, symbol, period1, period2
        );
        let resp = self.client.get(&url).send().await?.error_for_status()?;
        let body = resp.text().await?;
        parse_yahoo_chart_json(&body)
    }
}

impl MarketDataProvider for YahooFinanceProvider {
    fn provider_id(&self) -> &str {
        "yahoo_finance"
    }

    fn fetch_series<'a>(
        &'a self,
        request: &'a ProviderFetchRequest,
    ) -> Pin<Box<dyn Future<Output = DataResult<ProviderFetchResult>> + Send + 'a>> {
        Box::pin(async move { Ok(self.fetch_with_disclosure(request).await?.result) })
    }
}

/// Parse Yahoo Finance v8 `/v8/finance/chart/{symbol}` JSON payload into `MarketBar`s.
pub fn parse_yahoo_chart_json(raw_json: &str) -> DataResult<Vec<MarketBar>> {
    let parsed: YahooChartResponse = serde_json::from_str(raw_json)?;
    if let Some(err) = parsed.chart.error {
        return Err(DataError::InvalidData(format!(
            "yahoo chart error: {}",
            err.description.unwrap_or_else(|| "unknown error".into())
        )));
    }
    let result = parsed
        .chart
        .result
        .and_then(|mut v| v.pop())
        .ok_or_else(|| DataError::InvalidData("yahoo chart missing result array".into()))?;

    let timestamps = result.timestamp.unwrap_or_default();
    let quote = result
        .indicators
        .quote
        .into_iter()
        .next()
        .ok_or_else(|| DataError::InvalidData("yahoo chart missing quote indicator".into()))?;
    let adjclose = result
        .indicators
        .adjclose
        .and_then(|mut v| v.pop())
        .and_then(|a| a.adjclose);

    let mut by_date: BTreeMap<NaiveDate, MarketBar> = BTreeMap::new();
    for (i, ts) in timestamps.iter().enumerate() {
        let Some(date) = DateTime::from_timestamp(*ts, 0).map(|dt| dt.date_naive()) else {
            continue;
        };
        let raw_close = quote.close.get(i).and_then(|v| *v);
        let Some(close_val) = raw_close.filter(|v| v.is_finite() && *v > 0.0) else {
            continue;
        };
        let adj_val = adjclose
            .as_ref()
            .and_then(|a| a.get(i).and_then(|v| *v))
            .filter(|v| v.is_finite() && *v > 0.0);
        let factor = adj_val.map(|a| a / close_val).unwrap_or(1.0);

        let open = quote
            .open
            .get(i)
            .and_then(|v| *v)
            .filter(|v| v.is_finite())
            .unwrap_or(close_val)
            * factor;
        let high = quote
            .high
            .get(i)
            .and_then(|v| *v)
            .filter(|v| v.is_finite())
            .unwrap_or(close_val)
            * factor;
        let low = quote
            .low
            .get(i)
            .and_then(|v| *v)
            .filter(|v| v.is_finite())
            .unwrap_or(close_val)
            * factor;
        let close = close_val * factor;
        let volume = quote
            .volume
            .get(i)
            .and_then(|v| *v)
            .filter(|v| v.is_finite())
            .unwrap_or(0.0);

        by_date.insert(
            date,
            MarketBar {
                date,
                open,
                high,
                low,
                close,
                volume,
            },
        );
    }

    Ok(by_date.into_values().collect())
}

/// Multiply a USD-denominated series by an FX series (forward-filling the latest known FX rate
/// when an international trading day falls on a local FX holiday).
pub fn synthesize_fx_bars(base_bars: &[MarketBar], fx_bars: &[MarketBar]) -> Vec<MarketBar> {
    let fx_map: BTreeMap<NaiveDate, f64> = fx_bars.iter().map(|b| (b.date, b.close)).collect();
    let mut out = Vec::with_capacity(base_bars.len());
    for bar in base_bars {
        let fx_rate = fx_map
            .range(..=bar.date)
            .next_back()
            .map(|(_, rate)| *rate);
        if let Some(fx) = fx_rate {
            out.push(MarketBar {
                date: bar.date,
                open: bar.open * fx,
                high: bar.high * fx,
                low: bar.low * fx,
                close: bar.close * fx,
                volume: bar.volume,
            });
        }
    }
    out
}

#[derive(Deserialize)]
struct YahooChartResponse {
    chart: YahooChartBody,
}

#[derive(Deserialize)]
struct YahooChartBody {
    result: Option<Vec<YahooChartResult>>,
    error: Option<YahooChartError>,
}

#[derive(Deserialize)]
struct YahooChartError {
    description: Option<String>,
}

#[derive(Deserialize)]
struct YahooChartResult {
    timestamp: Option<Vec<i64>>,
    indicators: YahooIndicators,
}

#[derive(Deserialize)]
struct YahooIndicators {
    quote: Vec<YahooQuote>,
    adjclose: Option<Vec<YahooAdjClose>>,
}

#[derive(Deserialize)]
struct YahooQuote {
    #[serde(default)]
    open: Vec<Option<f64>>,
    #[serde(default)]
    high: Vec<Option<f64>>,
    #[serde(default)]
    low: Vec<Option<f64>>,
    #[serde(default)]
    close: Vec<Option<f64>>,
    #[serde(default)]
    volume: Vec<Option<f64>>,
}

#[derive(Deserialize)]
struct YahooAdjClose {
    adjclose: Option<Vec<Option<f64>>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_b3_tickers_and_proxy_specs() {
        assert_eq!(YahooFinanceProvider::resolve_yahoo_symbol("petr4"), "PETR4.SA");
        assert_eq!(YahooFinanceProvider::resolve_yahoo_symbol("BOVA11"), "BOVA11.SA");
        assert_eq!(YahooFinanceProvider::resolve_yahoo_symbol("BTC-BRL"), "BTC-BRL");
        assert_eq!(YahooFinanceProvider::resolve_yahoo_symbol("^BVSP"), "^BVSP");

        let (u, fx, _) = YahooFinanceProvider::proxy_spec("BQUA39").expect("bqua39 proxy");
        assert_eq!((u, fx), ("QUAL", "USDBRL=X"));
        let (u2, fx2, _) = YahooFinanceProvider::proxy_spec("BKXI39.SA").expect("bkxi39 proxy");
        assert_eq!((u2, fx2), ("KXI", "USDBRL=X"));
        let (u3, fx3, _) = YahooFinanceProvider::proxy_spec("BTC-BRL").expect("btc proxy");
        assert_eq!((u3, fx3), ("BTC-USD", "USDBRL=X"));
    }

    #[test]
    fn parses_yahoo_chart_json_and_synthesizes_fx() {
        let sample = r#"{
          "chart": {
            "result": [{
              "timestamp": [1704153600, 1704240000],
              "indicators": {
                "quote": [{
                  "open": [100.0, 102.0],
                  "high": [105.0, 106.0],
                  "low": [99.0, 101.0],
                  "close": [104.0, 105.0],
                  "volume": [1000.0, 2000.0]
                }],
                "adjclose": [{ "adjclose": [104.0, 105.0] }]
              }
            }],
            "error": null
          }
        }"#;
        let base = parse_yahoo_chart_json(sample).expect("parse yahoo");
        assert_eq!(base.len(), 2);
        assert_eq!(base[0].close, 104.0);

        let fx = vec![MarketBar {
            date: base[0].date,
            open: 5.0,
            high: 5.0,
            low: 5.0,
            close: 5.0,
            volume: 0.0,
        }];
        let synth = synthesize_fx_bars(&base, &fx);
        assert_eq!(synth.len(), 2);
        assert!((synth[0].close - 520.0).abs() < 1e-9);
        assert!((synth[1].close - 525.0).abs() < 1e-9);
    }
}
