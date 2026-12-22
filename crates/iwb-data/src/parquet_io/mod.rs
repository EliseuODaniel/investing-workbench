use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use arrow::array::{
    Array, Date32Array, Date64Array, Float32Array, Float64Array, Int32Array, Int64Array,
    LargeStringArray, StringArray, TimestampMicrosecondArray, TimestampMillisecondArray,
    TimestampNanosecondArray, TimestampSecondArray, UInt64Array,
};
use arrow::datatypes::{DataType, Field, Schema, TimeUnit};
use arrow::record_batch::RecordBatch;
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::arrow::ArrowWriter;
use parquet::file::properties::WriterProperties;
use serde::{Deserialize, Serialize};

use crate::error::{DataError, DataResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OhlcvRow {
    pub timestamp_ms: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OhlcvFullRow {
    pub timestamp_ms: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub adj_close: Option<f64>,
    pub volume: f64,
    pub dividends: f64,
    pub stock_splits: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParquetMetadataSummary {
    pub num_rows: i64,
    pub num_row_groups: usize,
    pub column_names: Vec<String>,
}

/// Canonical Arrow schema for OHLCV market series.
pub fn ohlcv_schema() -> Arc<Schema> {
    Arc::new(Schema::new(vec![
        Field::new("timestamp_ms", DataType::Int64, false),
        Field::new("open", DataType::Float64, false),
        Field::new("high", DataType::Float64, false),
        Field::new("low", DataType::Float64, false),
        Field::new("close", DataType::Float64, false),
        Field::new("volume", DataType::Float64, false),
    ]))
}

/// Write OHLCV rows to a Parquet file using Arrow columnar encoding.
pub fn write_ohlcv_parquet(path: impl AsRef<Path>, rows: &[OhlcvRow]) -> DataResult<()> {
    let path_ref = path.as_ref();
    if let Some(parent) = path_ref.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let schema = ohlcv_schema();
    let ts = Int64Array::from_iter_values(rows.iter().map(|r| r.timestamp_ms));
    let open = Float64Array::from_iter_values(rows.iter().map(|r| r.open));
    let high = Float64Array::from_iter_values(rows.iter().map(|r| r.high));
    let low = Float64Array::from_iter_values(rows.iter().map(|r| r.low));
    let close = Float64Array::from_iter_values(rows.iter().map(|r| r.close));
    let volume = Float64Array::from_iter_values(rows.iter().map(|r| r.volume));

    let batch = RecordBatch::try_new(
        schema.clone(),
        vec![
            Arc::new(ts),
            Arc::new(open),
            Arc::new(high),
            Arc::new(low),
            Arc::new(close),
            Arc::new(volume),
        ],
    )?;

    let file = File::create(path_ref)?;
    let props = WriterProperties::builder().build();
    let mut writer = ArrowWriter::try_new(file, schema, Some(props))?;
    writer.write(&batch)?;
    writer.close()?;
    Ok(())
}

/// Read OHLCV rows from a Parquet file. Supports both the canonical `timestamp_ms` schema
/// and legacy pandas/pyarrow `data/*.parquet` files (`timestamp`/`date`/`Date`, Timestamp/Date32/Utf8).
pub fn read_ohlcv_parquet(path: impl AsRef<Path>) -> DataResult<Vec<OhlcvRow>> {
    let full = read_ohlcv_full_parquet(path)?;
    Ok(full
        .into_iter()
        .map(|r| OhlcvRow {
            timestamp_ms: r.timestamp_ms,
            open: r.open,
            high: r.high,
            low: r.low,
            close: r.close,
            volume: r.volume,
        })
        .collect())
}

/// Read full OHLCV + adjusted close + corporate actions (`Dividends`, `Stock Splits`) from Parquet.
pub fn read_ohlcv_full_parquet(path: impl AsRef<Path>) -> DataResult<Vec<OhlcvFullRow>> {
    let file = File::open(path.as_ref())?;
    let builder = ParquetRecordBatchReaderBuilder::try_new(file)?;
    let reader = builder.build()?;

    let mut out = Vec::new();
    for batch_result in reader {
        let batch = batch_result?;
        let ts_col = find_column_ci(
            &batch,
            &["timestamp_ms", "timestamp", "date", "datetime", "dt"],
        )
        .ok_or_else(|| {
            DataError::InvalidData("missing timestamp/date column in parquet".into())
        })?;
        let close_col = find_column_ci(&batch, &["close", "adj_close", "adj close", "price"])
            .ok_or_else(|| DataError::InvalidData("missing close column in parquet".into()))?;
        let adj_close_col = find_column_ci(&batch, &["adj_close", "adj close", "adjusted_close"]);
        let open_col = find_column_ci(&batch, &["open"]).unwrap_or_else(|| close_col.clone());
        let high_col = find_column_ci(&batch, &["high"]).unwrap_or_else(|| close_col.clone());
        let low_col = find_column_ci(&batch, &["low"]).unwrap_or_else(|| close_col.clone());
        let vol_col = find_column_ci(&batch, &["volume", "vol"]);
        let div_col = find_column_ci(&batch, &["dividends", "dividend"]);
        let split_col = find_column_ci(&batch, &["stock_splits", "stock splits", "splits"]);

        for i in 0..batch.num_rows() {
            let Some(timestamp_ms) = extract_timestamp_ms(ts_col.as_ref(), i)? else {
                continue;
            };
            let Some(close) = extract_f64_at(close_col.as_ref(), i)? else {
                continue;
            };
            let adj_close = adj_close_col
                .as_deref()
                .and_then(|c| extract_f64_at(c, i).ok().flatten())
                .filter(|v| v.is_finite() && *v > 0.0);
            let open = extract_f64_at(open_col.as_ref(), i)?.unwrap_or(close);
            let high = extract_f64_at(high_col.as_ref(), i)?.unwrap_or(close);
            let low = extract_f64_at(low_col.as_ref(), i)?.unwrap_or(close);
            let volume = vol_col
                .as_deref()
                .and_then(|c| extract_f64_at(c, i).ok().flatten())
                .unwrap_or(0.0);
            let dividends = div_col
                .as_deref()
                .and_then(|c| extract_f64_at(c, i).ok().flatten())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(0.0);
            let stock_splits = split_col
                .as_deref()
                .and_then(|c| extract_f64_at(c, i).ok().flatten())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(0.0);

            out.push(OhlcvFullRow {
                timestamp_ms,
                open,
                high,
                low,
                close,
                adj_close,
                volume,
                dividends,
                stock_splits,
            });
        }
    }

    Ok(out)
}

/// Inspect Parquet file metadata without loading all row groups into memory.
pub fn inspect_parquet_metadata(path: impl AsRef<Path>) -> DataResult<ParquetMetadataSummary> {
    let file = File::open(path.as_ref())?;
    let builder = ParquetRecordBatchReaderBuilder::try_new(file)?;
    let metadata = builder.metadata();
    let schema = builder.schema();

    Ok(ParquetMetadataSummary {
        num_rows: metadata.file_metadata().num_rows(),
        num_row_groups: metadata.num_row_groups(),
        column_names: schema.fields().iter().map(|f| f.name().clone()).collect(),
    })
}

/// Read OHLCV rows from a CSV file (headers: timestamp_ms/timestamp/date, open, high, low, close, volume).
pub fn read_ohlcv_csv(path: impl AsRef<Path>) -> DataResult<Vec<OhlcvRow>> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_path(path.as_ref())?;
    let headers: Vec<String> = reader
        .headers()?
        .iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();

    let ts_idx = headers
        .iter()
        .position(|h| matches!(h.as_str(), "timestamp_ms" | "timestamp" | "date" | "datetime"))
        .ok_or_else(|| DataError::InvalidData("missing date/timestamp column in CSV".into()))?;
    let close_idx = headers
        .iter()
        .position(|h| matches!(h.as_str(), "close" | "adj_close" | "price"))
        .ok_or_else(|| DataError::InvalidData("missing close column in CSV".into()))?;
    let open_idx = headers.iter().position(|h| h == "open");
    let high_idx = headers.iter().position(|h| h == "high");
    let low_idx = headers.iter().position(|h| h == "low");
    let vol_idx = headers.iter().position(|h| h == "volume" || h == "vol");

    let mut rows = Vec::new();
    for rec in reader.records() {
        let rec = rec?;
        let Some(raw_ts) = rec.get(ts_idx) else {
            continue;
        };
        let Some(timestamp_ms) = parse_timestamp_str(raw_ts) else {
            continue;
        };
        let Some(close) = rec
            .get(close_idx)
            .and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok())
        else {
            continue;
        };
        let parse_opt = |idx: Option<usize>| -> Option<f64> {
            idx.and_then(|i| rec.get(i))
                .and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok())
        };
        rows.push(OhlcvRow {
            timestamp_ms,
            open: parse_opt(open_idx).unwrap_or(close),
            high: parse_opt(high_idx).unwrap_or(close),
            low: parse_opt(low_idx).unwrap_or(close),
            close,
            volume: parse_opt(vol_idx).unwrap_or(0.0),
        });
    }
    Ok(rows)
}

/// Write OHLCV rows to a canonical CSV file.
pub fn write_ohlcv_csv(path: impl AsRef<Path>, rows: &[OhlcvRow]) -> DataResult<()> {
    let path_ref = path.as_ref();
    if let Some(parent) = path_ref.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut writer = csv::Writer::from_path(path_ref)?;
    writer.write_record(["timestamp_ms", "open", "high", "low", "close", "volume"])?;
    for r in rows {
        writer.write_record([
            r.timestamp_ms.to_string(),
            r.open.to_string(),
            r.high.to_string(),
            r.low.to_string(),
            r.close.to_string(),
            r.volume.to_string(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn find_column_ci(batch: &RecordBatch, candidates: &[&str]) -> Option<Arc<dyn Array>> {
    let schema = batch.schema();
    for cand in candidates {
        for (idx, field) in schema.fields().iter().enumerate() {
            if field.name().eq_ignore_ascii_case(cand) {
                return Some(batch.column(idx).clone());
            }
        }
    }
    None
}

fn extract_timestamp_ms(col: &dyn Array, idx: usize) -> DataResult<Option<i64>> {
    if col.is_null(idx) {
        return Ok(None);
    }
    match col.data_type() {
        DataType::Int64 => {
            let a = col
                .as_any()
                .downcast_ref::<Int64Array>()
                .ok_or_else(|| DataError::InvalidData("expected Int64Array".into()))?;
            Ok(Some(a.value(idx)))
        }
        DataType::Timestamp(TimeUnit::Second, _) => {
            let a = col.as_any().downcast_ref::<TimestampSecondArray>().unwrap();
            Ok(Some(a.value(idx) * 1_000))
        }
        DataType::Timestamp(TimeUnit::Millisecond, _) => {
            let a = col
                .as_any()
                .downcast_ref::<TimestampMillisecondArray>()
                .unwrap();
            Ok(Some(a.value(idx)))
        }
        DataType::Timestamp(TimeUnit::Microsecond, _) => {
            let a = col
                .as_any()
                .downcast_ref::<TimestampMicrosecondArray>()
                .unwrap();
            Ok(Some(a.value(idx) / 1_000))
        }
        DataType::Timestamp(TimeUnit::Nanosecond, _) => {
            let a = col
                .as_any()
                .downcast_ref::<TimestampNanosecondArray>()
                .unwrap();
            Ok(Some(a.value(idx) / 1_000_000))
        }
        DataType::Date32 => {
            let a = col.as_any().downcast_ref::<Date32Array>().unwrap();
            Ok(Some(i64::from(a.value(idx)) * 86_400_000))
        }
        DataType::Date64 => {
            let a = col.as_any().downcast_ref::<Date64Array>().unwrap();
            Ok(Some(a.value(idx)))
        }
        DataType::Utf8 => {
            let a = col.as_any().downcast_ref::<StringArray>().unwrap();
            Ok(parse_timestamp_str(a.value(idx)))
        }
        DataType::LargeUtf8 => {
            let a = col.as_any().downcast_ref::<LargeStringArray>().unwrap();
            Ok(parse_timestamp_str(a.value(idx)))
        }
        other => Err(DataError::InvalidData(format!(
            "unsupported timestamp column type: {other:?}"
        ))),
    }
}

fn extract_f64_at(col: &dyn Array, idx: usize) -> DataResult<Option<f64>> {
    if col.is_null(idx) {
        return Ok(None);
    }
    let val = match col.data_type() {
        DataType::Float64 => col
            .as_any()
            .downcast_ref::<Float64Array>()
            .unwrap()
            .value(idx),
        DataType::Float32 => f64::from(
            col.as_any()
                .downcast_ref::<Float32Array>()
                .unwrap()
                .value(idx),
        ),
        DataType::Int64 => col
            .as_any()
            .downcast_ref::<Int64Array>()
            .unwrap()
            .value(idx) as f64,
        DataType::Int32 => f64::from(
            col.as_any()
                .downcast_ref::<Int32Array>()
                .unwrap()
                .value(idx),
        ),
        DataType::UInt64 => col
            .as_any()
            .downcast_ref::<UInt64Array>()
            .unwrap()
            .value(idx) as f64,
        other => {
            return Err(DataError::InvalidData(format!(
                "unsupported numeric column type: {other:?}"
            )));
        }
    };
    if val.is_finite() {
        Ok(Some(val))
    } else {
        Ok(None)
    }
}

pub(crate) fn parse_timestamp_str(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if let Ok(ms) = trimmed.parse::<i64>() {
        return Some(ms);
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt.with_timezone(&Utc).timestamp_millis());
    }
    if let Ok(ndt) = NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S") {
        return Some(ndt.and_utc().timestamp_millis());
    }
    if let Ok(nd) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        return nd
            .and_hms_opt(0, 0, 0)
            .map(|dt| dt.and_utc().timestamp_millis());
    }
    if let Ok(nd) = NaiveDate::parse_from_str(trimmed, "%d/%m/%Y") {
        return nd
            .and_hms_opt(0, 0, 0)
            .map(|dt| dt.and_utc().timestamp_millis());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parquet_ohlcv_round_trip() {
        let tmp_dir =
            std::env::temp_dir().join(format!("iwb_parquet_test_{}", uuid::Uuid::new_v4()));
        let file_path = tmp_dir.join("sample.parquet");
        let rows = vec![
            OhlcvRow {
                timestamp_ms: 1_704_067_200_000,
                open: 100.0,
                high: 105.0,
                low: 99.5,
                close: 104.25,
                volume: 12345.0,
            },
            OhlcvRow {
                timestamp_ms: 1_704_153_600_000,
                open: 104.25,
                high: 106.0,
                low: 102.0,
                close: 105.5,
                volume: 9876.0,
            },
        ];

        write_ohlcv_parquet(&file_path, &rows).expect("write parquet");
        let meta = inspect_parquet_metadata(&file_path).expect("inspect metadata");
        assert_eq!(meta.num_rows, 2);
        assert_eq!(meta.column_names.len(), 6);

        let loaded = read_ohlcv_parquet(&file_path).expect("read parquet");
        assert_eq!(loaded, rows);

        let csv_path = tmp_dir.join("sample.csv");
        write_ohlcv_csv(&csv_path, &rows).expect("write csv");
        let from_csv = read_ohlcv_csv(&csv_path).expect("read csv");
        assert_eq!(from_csv, rows);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn reads_existing_workspace_parquet_if_present() {
        let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("data")
            .join("abev3_sa.parquet");
        if sample.is_file() {
            let rows = read_ohlcv_parquet(&sample).expect("read real abev3_sa.parquet");
            assert!(!rows.is_empty(), "expected non-empty rows from abev3_sa.parquet");
            assert!(rows[0].close > 0.0);
        }
    }
}
