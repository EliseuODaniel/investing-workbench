//! Market data provider contracts and adapters:
//! - Yahoo Finance v8 chart API (with B3 `.SA`, BQUA39/BKXI39 FX proxy, synthetic BTC-BRL)
//! - BCB SGS API (SELIC series 11 & IPCA series 433 with publication-lag windows)
//! - Tesouro Direto Transparente CSV loader + local cache
//! - CVM fund daily report ZIP + B3 listed products/FII metadata
//! - Official B3 COTAHIST fixed-width ZIP importer

pub mod bcb_sgs;
pub mod cotahist;
pub mod cvm_b3;
pub mod tesouro;
pub mod yahoo;

use std::future::Future;
use std::pin::Pin;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::error::DataResult;

pub use bcb_sgs::{BcbSeriesSpec, BcbSgsProvider, IPCA_SERIES_ID, SELIC_SERIES_ID};
pub use cotahist::{
    CorporateActionEvent, CorporateActionLimitation, CotahistAssuranceLevel,
    CotahistAssuranceManifest, CotahistImportResult, CotahistImporter,
};
pub use cvm_b3::{B3ProductMeta, B3ProductsProvider, CvmFundProvider, CvmFundQuotaRow};
pub use tesouro::{TesouroDiretoProvider, TesouroDiretoRow};
pub use yahoo::{ProxyDisclosure, YahooFetchEnvelope, YahooFinanceProvider};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarketBar {
    pub date: NaiveDate,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderFetchRequest {
    pub series_id: String,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderFetchResult {
    pub provider: String,
    pub series_id: String,
    pub fetched_at: DateTime<Utc>,
    pub bars: Vec<MarketBar>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderHealth {
    pub provider: String,
    pub reachable: bool,
    pub message: String,
}

/// Async market data provider boundary.
pub trait MarketDataProvider: Send + Sync {
    fn provider_id(&self) -> &str;

    fn fetch_series<'a>(
        &'a self,
        request: &'a ProviderFetchRequest,
    ) -> Pin<Box<dyn Future<Output = DataResult<ProviderFetchResult>> + Send + 'a>>;
}
