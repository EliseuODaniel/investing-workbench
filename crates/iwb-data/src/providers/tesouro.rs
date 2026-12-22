//! Tesouro Direto Transparente CSV loader and local cache.

use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::cache::atomic_write_bytes;
use crate::error::{DataError, DataResult};

pub const DEFAULT_TESOURO_CSV_URL: &str =
    "https://www.tesourotransparente.gov.br/ckan/dataset/df56aa42-484a-4a59-8184-7676580c81e3/resource/796d2059-14e9-44e3-80c9-2d9e30b405c1/download/PrecoTaxaTesouroDireto.csv";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TesouroDiretoRow {
    pub bond_type: String,
    pub maturity_date: NaiveDate,
    pub base_date: NaiveDate,
    pub buy_rate_pct: f64,
    pub sell_rate_pct: f64,
    pub buy_price: f64,
    pub sell_price: f64,
    pub base_price: f64,
}

#[derive(Debug, Clone)]
pub struct TesouroDiretoProvider {
    client: reqwest::Client,
    csv_url: String,
    cache_path: PathBuf,
}

impl TesouroDiretoProvider {
    pub fn new(csv_url: impl Into<String>, cache_path: impl Into<PathBuf>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("InvestingWorkbench/2.0 (Rust)")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            client,
            csv_url: csv_url.into(),
            cache_path: cache_path.into(),
        }
    }

    pub fn cache_path(&self) -> &Path {
        &self.cache_path
    }

    /// Download latest Tesouro Transparente CSV and persist atomically to local cache.
    pub async fn refresh_cache(&self) -> DataResult<Vec<TesouroDiretoRow>> {
        let resp = self.client.get(&self.csv_url).send().await?.error_for_status()?;
        let bytes = resp.bytes().await?;
        let text = String::from_utf8_lossy(&bytes);
        let rows = parse_tesouro_csv(&text)?;
        atomic_write_bytes(&self.cache_path, &bytes)?;
        Ok(rows)
    }

    /// Load from local cache if available, otherwise download.
    pub async fn load_or_refresh(&self, force_download: bool) -> DataResult<Vec<TesouroDiretoRow>> {
        if !force_download && self.cache_path.is_file() {
            let text = std::fs::read_to_string(&self.cache_path)?;
            return parse_tesouro_csv(&text);
        }
        match self.refresh_cache().await {
            Ok(rows) => Ok(rows),
            Err(err) => {
                if !force_download && self.cache_path.is_file() {
                    let text = std::fs::read_to_string(&self.cache_path)?;
                    return parse_tesouro_csv(&text);
                }
                Err(err)
            }
        }
    }
}

/// Parse Tesouro Transparente semicolon-delimited CSV (`Tipo Titulo;Data Vencimento;Data Base;...`).
pub fn parse_tesouro_csv(raw_csv: &str) -> DataResult<Vec<TesouroDiretoRow>> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b';')
        .flexible(true)
        .from_reader(raw_csv.as_bytes());

    let mut rows = Vec::new();
    for rec in reader.records() {
        let rec = rec?;
        if rec.len() < 8 {
            continue;
        }
        let bond_type = rec[0].trim().to_string();
        let maturity_date = parse_br_date(&rec[1])?;
        let base_date = parse_br_date(&rec[2])?;
        rows.push(TesouroDiretoRow {
            bond_type,
            maturity_date,
            base_date,
            buy_rate_pct: parse_br_f64(&rec[3])?,
            sell_rate_pct: parse_br_f64(&rec[4])?,
            buy_price: parse_br_f64(&rec[5])?,
            sell_price: parse_br_f64(&rec[6])?,
            base_price: parse_br_f64(&rec[7])?,
        });
    }
    Ok(rows)
}

fn parse_br_date(s: &str) -> DataResult<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%d/%m/%Y")
        .or_else(|_| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d"))
        .map_err(|e| DataError::InvalidData(format!("invalid Tesouro date '{s}': {e}")))
}

fn parse_br_f64(s: &str) -> DataResult<f64> {
    let cleaned = s.trim().replace('.', "").replace(',', ".");
    // Handle standard decimal format if no comma existed
    if !s.contains(',') {
        return s
            .trim()
            .parse::<f64>()
            .map_err(|e| DataError::InvalidData(format!("invalid Tesouro number '{s}': {e}")));
    }
    cleaned
        .parse::<f64>()
        .map_err(|e| DataError::InvalidData(format!("invalid Tesouro number '{s}': {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tesouro_transparente_semicolon_csv() {
        let sample = "\
Tipo Titulo;Data Vencimento;Data Base;Taxa Compra Manha;Taxa Venda Manha;PU Compra Manha;PU Venda Manha;PU Base Manha
Tesouro IPCA+;15/05/2035;02/01/2025;7,15;7,27;2.150,45;2.125,10;2.123,80
Tesouro Selic;01/03/2029;02/01/2025;0,12;0,14;15.432,10;15.420,00;15.418,50
";
        let rows = parse_tesouro_csv(sample).expect("parse tesouro");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].bond_type, "Tesouro IPCA+");
        assert!((rows[0].buy_rate_pct - 7.15).abs() < 1e-9);
        assert!((rows[0].buy_price - 2150.45).abs() < 1e-9);
        assert_eq!(rows[1].maturity_date, NaiveDate::from_ymd_opt(2029, 3, 1).unwrap());
    }
}
