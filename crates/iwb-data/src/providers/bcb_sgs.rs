//! Banco Central do Brasil (BCB) SGS API provider for SELIC daily (series 11)
//! and IPCA monthly (series 433), with source-specific live publication-lag windows.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use chrono::{Duration as ChronoDuration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{DataError, DataResult};
use crate::providers::{MarketBar, MarketDataProvider, ProviderFetchRequest, ProviderFetchResult};

pub const DEFAULT_BCB_SGS_BASE_URL: &str = "https://api.bcb.gov.br/dados/serie/bcdata.sgs";
pub const SELIC_SERIES_ID: u32 = 11;
pub const IPCA_SERIES_ID: u32 = 433;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BcbSeriesSpec {
    pub code: u32,
    pub name: &'static str,
    /// Expected maximum publication lag in calendar days before the series is considered stale.
    pub publication_lag_days: i64,
}

impl BcbSeriesSpec {
    pub fn from_series_id(series_id: &str) -> DataResult<Self> {
        let lower = series_id.trim().to_ascii_lowercase();
        match lower.as_str() {
            "11" | "selic" | "selic_daily" | "cdi" => Ok(Self {
                code: SELIC_SERIES_ID,
                name: "SELIC_DAILY",
                publication_lag_days: 3, // ~2 business days publication lag
            }),
            "433" | "ipca" | "ipca_monthly" => Ok(Self {
                code: IPCA_SERIES_ID,
                name: "IPCA_MONTHLY",
                publication_lag_days: 45, // IBGE publishes monthly IPCA ~10-15 days after month-end
            }),
            other => {
                let code = other.parse::<u32>().map_err(|_| {
                    DataError::InvalidData(format!("unsupported BCB SGS series_id: {series_id}"))
                })?;
                Ok(Self {
                    code,
                    name: "CUSTOM_SGS",
                    publication_lag_days: 7,
                })
            }
        }
    }

    /// Check whether `last_observation_date` is within the allowed publication-lag window relative to `as_of`.
    pub fn is_within_publication_lag(
        &self,
        last_observation_date: NaiveDate,
        as_of: NaiveDate,
    ) -> bool {
        let cutoff = as_of - ChronoDuration::days(self.publication_lag_days);
        last_observation_date >= cutoff
    }
}

#[derive(Debug, Clone)]
pub struct BcbSgsProvider {
    client: reqwest::Client,
    base_url: String,
}

impl Default for BcbSgsProvider {
    fn default() -> Self {
        Self::new(DEFAULT_BCB_SGS_BASE_URL)
    }
}

impl BcbSgsProvider {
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

    pub fn build_url(
        &self,
        series_code: u32,
        start_date: Option<NaiveDate>,
        end_date: Option<NaiveDate>,
    ) -> String {
        let mut url = format!("{}.{}/dados?formato=json", self.base_url, series_code);
        if let Some(s) = start_date {
            url.push_str(&format!("&dataInicial={}", s.format("%d/%m/%Y")));
        }
        if let Some(e) = end_date {
            url.push_str(&format!("&dataFinal={}", e.format("%d/%m/%Y")));
        }
        url
    }
}

impl MarketDataProvider for BcbSgsProvider {
    fn provider_id(&self) -> &str {
        "bcb_sgs"
    }

    fn fetch_series<'a>(
        &'a self,
        request: &'a ProviderFetchRequest,
    ) -> Pin<Box<dyn Future<Output = DataResult<ProviderFetchResult>> + Send + 'a>> {
        Box::pin(async move {
            let spec = BcbSeriesSpec::from_series_id(&request.series_id)?;
            let url = self.build_url(spec.code, request.start_date, request.end_date);
            let resp = self.client.get(&url).send().await?.error_for_status()?;
            let body = resp.text().await?;
            let bars = parse_bcb_sgs_json(&body)?;
            Ok(ProviderFetchResult {
                provider: self.provider_id().to_string(),
                series_id: request.series_id.clone(),
                fetched_at: Utc::now(),
                bars,
            })
        })
    }
}

#[derive(Deserialize)]
struct RawBcbPoint {
    data: String,
    valor: String,
}

/// Parse BCB SGS JSON (`[{"data":"02/01/2025","valor":"0.045513"}]`) into `MarketBar`s.
pub fn parse_bcb_sgs_json(raw_json: &str) -> DataResult<Vec<MarketBar>> {
    let points: Vec<RawBcbPoint> = serde_json::from_str(raw_json)?;
    let mut bars = Vec::with_capacity(points.len());
    for p in points {
        let date = NaiveDate::parse_from_str(p.data.trim(), "%d/%m/%Y").map_err(|e| {
            DataError::InvalidData(format!("invalid BCB date '{}': {e}", p.data))
        })?;
        let val = p
            .valor
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .map_err(|e| DataError::InvalidData(format!("invalid BCB valor '{}': {e}", p.valor)))?;
        bars.push(MarketBar {
            date,
            open: val,
            high: val,
            low: val,
            close: val,
            volume: 0.0,
        });
    }
    bars.sort_by_key(|b| b.date);
    Ok(bars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bcb_sgs_and_checks_publication_lag_windows() {
        let selic = BcbSeriesSpec::from_series_id("selic").expect("selic");
        assert_eq!(selic.code, 11);
        let ipca = BcbSeriesSpec::from_series_id("ipca").expect("ipca");
        assert_eq!(ipca.code, 433);

        let as_of = NaiveDate::from_ymd_opt(2025, 2, 10).unwrap();
        assert!(selic.is_within_publication_lag(NaiveDate::from_ymd_opt(2025, 2, 7).unwrap(), as_of));
        assert!(!selic.is_within_publication_lag(NaiveDate::from_ymd_opt(2025, 2, 1).unwrap(), as_of));
        assert!(ipca.is_within_publication_lag(NaiveDate::from_ymd_opt(2025, 1, 1).unwrap(), as_of));

        let payload = r#"[{"data":"02/01/2025","valor":"0.045513"},{"data":"03/01/2025","valor":"0,045513"}]"#;
        let bars = parse_bcb_sgs_json(payload).expect("parse bcb");
        assert_eq!(bars.len(), 2);
        assert!((bars[1].close - 0.045513).abs() < 1e-9);
    }
}
