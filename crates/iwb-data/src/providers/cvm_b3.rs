//! CVM fund daily report (`inf_diario_fi_YYYYMM.zip`) parser & loader
//! plus B3 listed products / FII metadata parser.

use std::io::{Cursor, Read};
use std::time::Duration;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::error::{DataError, DataResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CvmFundQuotaRow {
    pub cnpj: String,
    pub date: NaiveDate,
    pub quota_value: f64,
    pub net_worth: f64,
    pub shareholders: u64,
}

#[derive(Debug, Clone)]
pub struct CvmFundProvider {
    client: reqwest::Client,
    base_url: String,
}

impl Default for CvmFundProvider {
    fn default() -> Self {
        Self::new("https://dados.cvm.gov.br/dados/FI/DOC/INF_DIARIO/DADOS")
    }
}

impl CvmFundProvider {
    pub fn new(base_url: impl Into<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("InvestingWorkbench/2.0 (Rust)")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            client,
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }

    pub async fn fetch_monthly_zip(
        &self,
        year: i32,
        month: u32,
        cnpj_filter: Option<&str>,
    ) -> DataResult<Vec<CvmFundQuotaRow>> {
        let url = format!("{}/inf_diario_fi_{:04}{:02}.zip", self.base_url, year, month);
        let resp = self.client.get(&url).send().await?.error_for_status()?;
        let bytes = resp.bytes().await?;
        parse_cvm_daily_zip_bytes(&bytes, cnpj_filter)
    }
}

/// Parse CVM `inf_diario_fi_YYYYMM.zip` directly in memory without extracting to disk.
pub fn parse_cvm_daily_zip_bytes(
    zip_bytes: &[u8],
    cnpj_filter: Option<&str>,
) -> DataResult<Vec<CvmFundQuotaRow>> {
    let cursor = Cursor::new(zip_bytes);
    let mut archive = ZipArchive::new(cursor)?;
    let normalized_filter = cnpj_filter.map(normalize_cnpj);

    let mut out = Vec::new();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        if !file.name().to_ascii_lowercase().ends_with(".csv") {
            continue;
        }
        let mut content = String::new();
        file.read_to_string(&mut content)?;

        let mut reader = csv::ReaderBuilder::new()
            .delimiter(b';')
            .flexible(true)
            .from_reader(content.as_bytes());
        let headers: Vec<String> = reader
            .headers()?
            .iter()
            .map(|h| h.trim().to_ascii_uppercase())
            .collect();

        let cnpj_idx = headers
            .iter()
            .position(|h| h == "CNPJ_FUNDO" || h == "CNPJ_FUNDO_CLASSE")
            .ok_or_else(|| DataError::InvalidData("CVM CSV missing CNPJ_FUNDO column".into()))?;
        let dt_idx = headers
            .iter()
            .position(|h| h == "DT_COMPTC")
            .ok_or_else(|| DataError::InvalidData("CVM CSV missing DT_COMPTC column".into()))?;
        let quota_idx = headers
            .iter()
            .position(|h| h == "VL_QUOTA")
            .ok_or_else(|| DataError::InvalidData("CVM CSV missing VL_QUOTA column".into()))?;
        let nw_idx = headers.iter().position(|h| h == "VL_PATRIM_LIQ");
        let sh_idx = headers.iter().position(|h| h == "NR_COTST");

        for rec in reader.records() {
            let rec = rec?;
            let Some(raw_cnpj) = rec.get(cnpj_idx) else {
                continue;
            };
            if let Some(ref target) = normalized_filter {
                if &normalize_cnpj(raw_cnpj) != target {
                    continue;
                }
            }
            let Some(raw_dt) = rec.get(dt_idx) else {
                continue;
            };
            let Ok(date) = NaiveDate::parse_from_str(raw_dt.trim(), "%Y-%m-%d") else {
                continue;
            };
            let Some(quota_value) = rec
                .get(quota_idx)
                .and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok())
            else {
                continue;
            };
            let net_worth = nw_idx
                .and_then(|idx| rec.get(idx))
                .and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok())
                .unwrap_or(0.0);
            let shareholders = sh_idx
                .and_then(|idx| rec.get(idx))
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0);

            out.push(CvmFundQuotaRow {
                cnpj: raw_cnpj.trim().to_string(),
                date,
                quota_value,
                net_worth,
                shareholders,
            });
        }
    }

    out.sort_by_key(|r| r.date);
    Ok(out)
}

fn normalize_cnpj(raw: &str) -> String {
    raw.chars().filter(|c| c.is_ascii_digit()).collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct B3ProductMeta {
    pub ticker: String,
    pub issuer_name: String,
    pub category: String,
    pub segment: Option<String>,
    pub cnpj: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct B3ProductsProvider;

impl B3ProductsProvider {
    /// Parse B3 listed products / FII metadata from a semicolon- or comma-delimited CSV.
    pub fn parse_products_csv(raw_csv: &str) -> DataResult<Vec<B3ProductMeta>> {
        let delimiter = if raw_csv.lines().next().unwrap_or("").contains(';') {
            b';'
        } else {
            b','
        };
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .flexible(true)
            .from_reader(raw_csv.as_bytes());
        let headers: Vec<String> = reader
            .headers()?
            .iter()
            .map(|h| h.trim().to_ascii_lowercase())
            .collect();

        let ticker_idx = headers
            .iter()
            .position(|h| matches!(h.as_str(), "ticker" | "codigo" | "codneg" | "symbol"))
            .ok_or_else(|| DataError::InvalidData("B3 products CSV missing ticker column".into()))?;
        let name_idx = headers
            .iter()
            .position(|h| matches!(h.as_str(), "name" | "issuer_name" | "nome" | "razao_social"));
        let cat_idx = headers
            .iter()
            .position(|h| matches!(h.as_str(), "category" | "categoria" | "tipo"));
        let seg_idx = headers
            .iter()
            .position(|h| matches!(h.as_str(), "segment" | "segmento"));
        let cnpj_idx = headers.iter().position(|h| h == "cnpj");

        let mut out = Vec::new();
        for rec in reader.records() {
            let rec = rec?;
            let Some(ticker) = rec.get(ticker_idx).map(|s| s.trim().to_ascii_uppercase()) else {
                continue;
            };
            if ticker.is_empty() {
                continue;
            }
            out.push(B3ProductMeta {
                issuer_name: name_idx
                    .and_then(|i| rec.get(i))
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| ticker.clone()),
                category: cat_idx
                    .and_then(|i| rec.get(i))
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "FII".to_string()),
                segment: seg_idx
                    .and_then(|i| rec.get(i))
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty()),
                cnpj: cnpj_idx
                    .and_then(|i| rec.get(i))
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty()),
                ticker,
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn parses_cvm_daily_zip_and_b3_fii_metadata() {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut buf);
            writer
                .start_file("inf_diario_fi_202501.csv", SimpleFileOptions::default())
                .expect("start file");
            writer
                .write_all(
                    b"CNPJ_FUNDO;DT_COMPTC;VL_TOTAL;VL_QUOTA;VL_PATRIM_LIQ;NR_COTST\n\
                      12.345.678/0001-99;2025-01-02;1000000;1.234567;995000.50;150\n\
                      99.999.999/0001-00;2025-01-02;500000;2.500000;500000.00;42\n",
                )
                .expect("write csv");
            writer.finish().expect("finish zip");
        }

        let rows = parse_cvm_daily_zip_bytes(buf.get_ref(), Some("12345678000199"))
            .expect("parse cvm zip");
        assert_eq!(rows.len(), 1);
        assert!((rows[0].quota_value - 1.234567).abs() < 1e-9);
        assert_eq!(rows[0].shareholders, 150);

        let b3_csv = "ticker;issuer_name;category;segment;cnpj\nHGLG11;CSHG Logistica;FII;Logistica;11.728.688/0001-47\n";
        let products = B3ProductsProvider::parse_products_csv(b3_csv).expect("parse b3");
        assert_eq!(products.len(), 1);
        assert_eq!(products[0].ticker, "HGLG11");
        assert_eq!(products[0].segment.as_deref(), Some("Logistica"));
    }
}
