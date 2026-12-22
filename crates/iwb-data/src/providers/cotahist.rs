//! Official B3 COTAHIST fixed-width (245-byte) ZIP importer.
//!
//! Reads directly from `.ZIP` archives without extracting to disk, records the source archive
//! SHA-256, produces `point_in_time` / `authoritative_point_in_time` assurance manifests,
//! explicitly flags corporate-action limitations, and supports optional complementary
//! corporate-actions CSV adjustment.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Cursor, Read};
use std::path::Path;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::error::{DataError, DataResult};
use crate::hash::{sha256_bytes, sha256_file};
use crate::providers::MarketBar;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CotahistAssuranceLevel {
    PointInTime,
    AuthoritativePointInTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorporateActionLimitation {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CotahistAssuranceManifest {
    pub source_archive_name: String,
    pub source_archive_sha256: String,
    pub assurance_level: CotahistAssuranceLevel,
    pub corporate_actions_applied: bool,
    pub corporate_actions_source_sha256: Option<String>,
    pub limitations: Vec<CorporateActionLimitation>,
    pub imported_at: DateTime<Utc>,
    pub record_count: usize,
    pub tickers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorporateActionEvent {
    pub ticker: String,
    pub ex_date: NaiveDate,
    /// `"split"` (divides historical prices by `factor`) or `"dividend"` (subtracts cash or adjusts factor).
    pub action_type: String,
    pub factor: f64,
    pub cash_amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CotahistImportResult {
    pub bars_by_ticker: BTreeMap<String, Vec<MarketBar>>,
    pub manifest: CotahistAssuranceManifest,
}

pub struct CotahistImporter;

impl CotahistImporter {
    /// Import directly from a COTAHIST `.ZIP` file on disk without extracting it.
    pub fn import_zip_file(
        zip_path: impl AsRef<Path>,
        ticker_filter: Option<&[&str]>,
        corporate_actions_csv_path: Option<&Path>,
    ) -> DataResult<CotahistImportResult> {
        let path = zip_path.as_ref();
        let archive_sha256 = sha256_file(path)?;
        let archive_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("COTAHIST.ZIP")
            .to_string();

        let (corp_actions, corp_sha) = match corporate_actions_csv_path {
            Some(ca_path) => {
                let raw = std::fs::read_to_string(ca_path)?;
                let sha = sha256_file(ca_path)?;
                (parse_corporate_actions_csv(&raw)?, Some(sha))
            }
            None => (Vec::new(), None),
        };

        let file = File::open(path)?;
        Self::import_reader(
            file,
            archive_name,
            archive_sha256,
            ticker_filter,
            &corp_actions,
            corp_sha,
        )
    }

    /// Import directly from an in-memory COTAHIST `.ZIP` byte slice without touching disk.
    pub fn import_zip_bytes(
        zip_bytes: &[u8],
        archive_name: &str,
        ticker_filter: Option<&[&str]>,
        corporate_actions_csv: Option<&str>,
    ) -> DataResult<CotahistImportResult> {
        let archive_sha256 = sha256_bytes(zip_bytes);
        let (corp_actions, corp_sha) = match corporate_actions_csv {
            Some(raw) => (
                parse_corporate_actions_csv(raw)?,
                Some(sha256_bytes(raw.as_bytes())),
            ),
            None => (Vec::new(), None),
        };
        let cursor = Cursor::new(zip_bytes);
        Self::import_reader(
            cursor,
            archive_name.to_string(),
            archive_sha256,
            ticker_filter,
            &corp_actions,
            corp_sha,
        )
    }

    fn import_reader<R: Read + std::io::Seek>(
        reader: R,
        archive_name: String,
        archive_sha256: String,
        ticker_filter: Option<&[&str]>,
        corp_actions: &[CorporateActionEvent],
        corp_sha: Option<String>,
    ) -> DataResult<CotahistImportResult> {
        let mut archive = ZipArchive::new(reader)?;
        let filter_set: Option<Vec<String>> = ticker_filter.map(|slice| {
            slice
                .iter()
                .map(|s| s.trim().to_ascii_uppercase())
                .collect()
        });

        let mut bars_by_ticker: BTreeMap<String, Vec<MarketBar>> = BTreeMap::new();
        let mut total_records = 0usize;

        for idx in 0..archive.len() {
            let entry = archive.by_index(idx)?;
            if entry.is_dir() {
                continue;
            }
            let buf_reader = BufReader::new(entry);
            for line_res in buf_reader.lines() {
                let line = line_res?;
                let Some((ticker, bar)) = parse_cotahist_line(&line) else {
                    continue;
                };
                if let Some(ref allowed) = filter_set {
                    if !allowed.iter().any(|t| t == &ticker) {
                        continue;
                    }
                }
                bars_by_ticker.entry(ticker).or_default().push(bar);
                total_records += 1;
            }
        }

        for bars in bars_by_ticker.values_mut() {
            bars.sort_by_key(|b| b.date);
        }

        let applied_ca = !corp_actions.is_empty();
        if applied_ca {
            apply_corporate_actions(&mut bars_by_ticker, corp_actions);
        }

        let mut limitations = Vec::new();
        let assurance_level = if applied_ca {
            limitations.push(CorporateActionLimitation {
                code: "complementary_corporate_actions_csv".to_string(),
                message: "Adjustments applied from user-supplied complementary corporate-actions CSV; verify dividend/JCP tax conventions.".to_string(),
            });
            CotahistAssuranceLevel::AuthoritativePointInTime
        } else {
            limitations.push(CorporateActionLimitation {
                code: "unadjusted_splits_and_dividends".to_string(),
                message: "Raw B3 COTAHIST prices are nominal point-in-time quotes and do NOT include retrospective split, bonus, or dividend adjustments.".to_string(),
            });
            CotahistAssuranceLevel::PointInTime
        };

        let tickers: Vec<String> = bars_by_ticker.keys().cloned().collect();
        let manifest = CotahistAssuranceManifest {
            source_archive_name: archive_name,
            source_archive_sha256: archive_sha256,
            assurance_level,
            corporate_actions_applied: applied_ca,
            corporate_actions_source_sha256: corp_sha,
            limitations,
            imported_at: Utc::now(),
            record_count: total_records,
            tickers,
        };

        Ok(CotahistImportResult {
            bars_by_ticker,
            manifest,
        })
    }
}

/// Parse a single 245-byte official B3 COTAHIST fixed-width record (`TIPREG == "01"`).
///
/// Official B3 layout (0-indexed byte slices):
/// - `0..2`: `TIPREG` (`01` = quote record)
/// - `2..10`: `DATPRE` (`YYYYMMDD`)
/// - `10..12`: `CODBDI` (`02` standard lot, `12` FII, `14` ETF, etc.)
/// - `12..24`: `CODNEG` (ticker, right-padded with spaces)
/// - `24..27`: `TPMERC` (`010` = spot market / mercado a vista)
/// - `56..69`: `PREABE` (open * 100)
/// - `69..82`: `PREMAX` (high * 100)
/// - `82..95`: `PREMIN` (low * 100)
/// - `108..121`: `PREULT` (close * 100)
/// - `170..188`: `VOLTOT` (financial volume * 100)
pub fn parse_cotahist_line(line: &str) -> Option<(String, MarketBar)> {
    let bytes = line.as_bytes();
    if bytes.len() < 188 || &bytes[0..2] != b"01" {
        return None;
    }

    // Filter to spot market (TPMERC == "010")
    let tpmerc = std::str::from_utf8(&bytes[24..27]).ok()?.trim();
    if tpmerc != "010" {
        return None;
    }

    let date_str = std::str::from_utf8(&bytes[2..10]).ok()?;
    let date = NaiveDate::parse_from_str(date_str, "%Y%m%d").ok()?;
    let ticker = std::str::from_utf8(&bytes[12..24])
        .ok()?
        .trim()
        .to_ascii_uppercase();
    if ticker.is_empty() {
        return None;
    }

    let open = parse_fixed_cents(&bytes[56..69])?;
    let high = parse_fixed_cents(&bytes[69..82])?;
    let low = parse_fixed_cents(&bytes[82..95])?;
    let close = parse_fixed_cents(&bytes[108..121])?;
    let volume = parse_fixed_cents(&bytes[170..188]).unwrap_or(0.0);

    Some((
        ticker,
        MarketBar {
            date,
            open,
            high,
            low,
            close,
            volume,
        },
    ))
}

fn parse_fixed_cents(slice: &[u8]) -> Option<f64> {
    let s = std::str::from_utf8(slice).ok()?.trim();
    let raw: i64 = s.parse().ok()?;
    Some((raw as f64) / 100.0)
}

/// Parse complementary corporate actions CSV (`ticker,ex_date,action_type,factor,cash_amount`).
pub fn parse_corporate_actions_csv(raw_csv: &str) -> DataResult<Vec<CorporateActionEvent>> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(raw_csv.as_bytes());
    let mut events = Vec::new();
    for rec in reader.records() {
        let rec = rec?;
        if rec.len() < 4 {
            continue;
        }
        let ticker = rec[0].trim().to_ascii_uppercase();
        let ex_date = NaiveDate::parse_from_str(rec[1].trim(), "%Y-%m-%d").map_err(|e| {
            DataError::InvalidData(format!("invalid corporate action ex_date '{}': {e}", &rec[1]))
        })?;
        let action_type = rec[2].trim().to_ascii_lowercase();
        let factor = rec[3].trim().parse::<f64>().unwrap_or(1.0);
        let cash_amount = rec
            .get(4)
            .and_then(|s| s.trim().parse::<f64>().ok())
            .unwrap_or(0.0);
        events.push(CorporateActionEvent {
            ticker,
            ex_date,
            action_type,
            factor,
            cash_amount,
        });
    }
    Ok(events)
}

fn apply_corporate_actions(
    bars_by_ticker: &mut BTreeMap<String, Vec<MarketBar>>,
    events: &[CorporateActionEvent],
) {
    for ev in events {
        let Some(bars) = bars_by_ticker.get_mut(&ev.ticker) else {
            continue;
        };
        for bar in bars.iter_mut() {
            if bar.date < ev.ex_date {
                if ev.action_type == "split" && ev.factor > 0.0 {
                    bar.open /= ev.factor;
                    bar.high /= ev.factor;
                    bar.low /= ev.factor;
                    bar.close /= ev.factor;
                } else if ev.action_type == "dividend" && ev.cash_amount > 0.0 && bar.close > ev.cash_amount {
                    let ratio = (bar.close - ev.cash_amount) / bar.close;
                    bar.open *= ratio;
                    bar.high *= ratio;
                    bar.low *= ratio;
                    bar.close *= ratio;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn make_cotahist_line(
        date: &str,
        ticker: &str,
        open_c: i64,
        high_c: i64,
        low_c: i64,
        close_c: i64,
        vol_c: i64,
    ) -> String {
        let mut buf = vec![b' '; 245];
        buf[0..2].copy_from_slice(b"01");
        buf[2..10].copy_from_slice(date.as_bytes());
        buf[10..12].copy_from_slice(b"02");
        let tk = format!("{ticker:<12}");
        buf[12..24].copy_from_slice(&tk.as_bytes()[..12]);
        buf[24..27].copy_from_slice(b"010");
        buf[56..69].copy_from_slice(format!("{open_c:013}").as_bytes());
        buf[69..82].copy_from_slice(format!("{high_c:013}").as_bytes());
        buf[82..95].copy_from_slice(format!("{low_c:013}").as_bytes());
        buf[108..121].copy_from_slice(format!("{close_c:013}").as_bytes());
        buf[170..188].copy_from_slice(format!("{vol_c:018}").as_bytes());
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn imports_cotahist_zip_directly_with_assurance_and_corporate_actions() {
        let header = format!("00COTAHIST.2025{:230}", "");
        let l1 = make_cotahist_line("20250102", "PETR4", 4000, 4100, 3950, 4050, 12345600);
        let l2 = make_cotahist_line("20250103", "PETR4", 2025, 2080, 2000, 2050, 22345600);
        let trailer = format!("99COTAHIST.2025{:230}", "");
        let content = format!("{header}\n{l1}\n{l2}\n{trailer}\n");

        let mut zip_buf = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut zip_buf);
            zw.start_file("COTAHIST_A2025.TXT", SimpleFileOptions::default())
                .expect("start");
            zw.write_all(content.as_bytes()).expect("write");
            zw.finish().expect("finish");
        }

        // Without corporate actions -> point_in_time + explicit unadjusted limitation
        let raw = CotahistImporter::import_zip_bytes(
            zip_buf.get_ref(),
            "COTAHIST_A2025.ZIP",
            Some(&["PETR4"]),
            None,
        )
        .expect("import raw");
        assert_eq!(raw.manifest.assurance_level, CotahistAssuranceLevel::PointInTime);
        assert!(!raw.manifest.corporate_actions_applied);
        assert_eq!(raw.manifest.source_archive_sha256.len(), 64);
        assert!(raw
            .manifest
            .limitations
            .iter()
            .any(|l| l.code == "unadjusted_splits_and_dividends"));
        let petr = &raw.bars_by_ticker["PETR4"];
        assert_eq!(petr.len(), 2);
        assert!((petr[0].close - 40.50).abs() < 1e-9);

        // With 2:1 split corporate action on 2025-01-03 -> authoritative_point_in_time
        let ca_csv = "ticker,ex_date,action_type,factor,cash_amount\nPETR4,2025-01-03,split,2.0,0.0\n";
        let adj = CotahistImporter::import_zip_bytes(
            zip_buf.get_ref(),
            "COTAHIST_A2025.ZIP",
            Some(&["PETR4"]),
            Some(ca_csv),
        )
        .expect("import adjusted");
        assert_eq!(
            adj.manifest.assurance_level,
            CotahistAssuranceLevel::AuthoritativePointInTime
        );
        assert!(adj.manifest.corporate_actions_applied);
        assert!((adj.bars_by_ticker["PETR4"][0].close - 20.25).abs() < 1e-9);
        assert!((adj.bars_by_ticker["PETR4"][1].close - 20.50).abs() < 1e-9);
    }
}
