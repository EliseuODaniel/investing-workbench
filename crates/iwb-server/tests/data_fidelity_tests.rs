use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use arrow::array::{Float64Array, Int64Array};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::NaiveDate;
use parquet::arrow::ArrowWriter;
use serde_json::{json, Value};
use tower::ServiceExt;

use iwb_data::Database;
use iwb_server::market_data::{
    detect_series_anomalies, load_cdi_daily_rates, load_ipca_monthly_rows, load_local_price_series,
    load_market_bars, load_selic_daily_rates, normalize_daily_rate, parse_backtest_config_yaml,
    resolve_asset_parquet,
};
use iwb_server::state::AppState;
use iwb_server::build_app;

fn make_temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "iwb_fidelity_{}_{}",
        name,
        uuid::Uuid::new_v4().simple()
    ));
    fs::create_dir_all(dir.join("data").join("investments")).expect("mkdir data/investments");
    fs::create_dir_all(dir.join("configs")).expect("mkdir configs");
    dir
}

fn write_full_parquet(
    path: &std::path::Path,
    dates: &[NaiveDate],
    closes: &[f64],
    adj_closes: &[f64],
    dividends: &[f64],
) {
    let schema = Arc::new(Schema::new(vec![
        Field::new("timestamp_ms", DataType::Int64, false),
        Field::new("Open", DataType::Float64, false),
        Field::new("High", DataType::Float64, false),
        Field::new("Low", DataType::Float64, false),
        Field::new("Close", DataType::Float64, false),
        Field::new("Adj Close", DataType::Float64, false),
        Field::new("Volume", DataType::Float64, false),
        Field::new("Dividends", DataType::Float64, false),
        Field::new("Stock Splits", DataType::Float64, false),
    ]));
    let ts: Vec<i64> = dates
        .iter()
        .map(|d| d.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp_millis())
        .collect();
    let vols = vec![1_000_000.0; dates.len()];
    let splits = vec![0.0; dates.len()];

    let batch = RecordBatch::try_new(
        schema.clone(),
        vec![
            Arc::new(Int64Array::from(ts)),
            Arc::new(Float64Array::from(closes.to_vec())),
            Arc::new(Float64Array::from(closes.to_vec())),
            Arc::new(Float64Array::from(closes.to_vec())),
            Arc::new(Float64Array::from(closes.to_vec())),
            Arc::new(Float64Array::from(adj_closes.to_vec())),
            Arc::new(Float64Array::from(vols)),
            Arc::new(Float64Array::from(dividends.to_vec())),
            Arc::new(Float64Array::from(splits)),
        ],
    )
    .expect("batch");
    let file = fs::File::create(path).expect("create parquet");
    let mut writer = ArrowWriter::try_new(file, schema, None).expect("writer");
    writer.write(&batch).expect("write");
    writer.close().expect("close");
}

#[test]
fn selic_daily_rate_normalization_handles_decimal_pct_and_annual() {
    let tmp = make_temp_dir("selic");
    fs::write(
        tmp.join("data").join("selic_daily.csv"),
        "date,rate\n2025-01-02,0.0005166\n2025-01-03,0.05166\n2025-01-06,13.65\n",
    )
    .unwrap();

    let rates = load_selic_daily_rates(&tmp);
    let d1 = NaiveDate::from_ymd_opt(2025, 1, 2).unwrap();
    let d2 = NaiveDate::from_ymd_opt(2025, 1, 3).unwrap();
    let d3 = NaiveDate::from_ymd_opt(2025, 1, 6).unwrap();

    assert!((rates[&d1] - 0.0005166).abs() < 1e-10);
    assert!((rates[&d2] - 0.0005166).abs() < 1e-10);
    assert!((rates[&d3] - normalize_daily_rate(13.65)).abs() < 1e-10);
    assert!(rates[&d3] > 0.0004 && rates[&d3] < 0.0006);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn cdi_accumulated_close_csv_loads_index_and_daily_returns_without_recompounding() {
    let tmp = make_temp_dir("cdi_acc");
    let fi_dir = tmp.join("data").join("fixed_income_indexes");
    fs::create_dir_all(&fi_dir).unwrap();
    fs::write(
        fi_dir.join("cdi.csv"),
        "date,close\n2025-01-02,100.0\n2025-01-03,100.05\n2025-01-06,100.100025\n",
    )
    .unwrap();

    let (series_opt, warnings) = load_local_price_series(&tmp, "CDI_INDEX", None, None, true);
    let series = series_opt.expect("cdi series");
    assert!(warnings.is_empty());
    assert!((series.values[0] - 100.0).abs() < 1e-9);
    assert!((series.values[2] - 100.100025).abs() < 1e-9);

    let daily = load_cdi_daily_rates(&tmp);
    let d2 = NaiveDate::from_ymd_opt(2025, 1, 3).unwrap();
    assert!((daily[&d2] - 0.0005).abs() < 1e-9);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn ipca_loader_parses_three_column_decimal_csv() {
    let tmp = make_temp_dir("ipca");
    fs::write(
        tmp.join("data").join("ipca_monthly.csv"),
        "year,month,rate\n2020,1,0.0021\n2020,2,0.0025\n2026,11,0.0039\n",
    )
    .unwrap();

    let rows = load_ipca_monthly_rows(&tmp);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].year, 2020);
    assert_eq!(rows[0].month, 1);
    assert!((rows[0].rate - 0.0021).abs() < 1e-9);
    assert_eq!(rows[2].year, 2026);
    assert_eq!(rows[2].month, 11);
    assert!((rows[2].rate - 0.0039).abs() < 1e-9);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn resolve_parquet_prefers_investments_dir_and_slices_adj_close() {
    let tmp = make_temp_dir("adj_slice");
    let dates: Vec<NaiveDate> = (0..10)
        .map(|i| NaiveDate::from_ymd_opt(2024, 1, 2 + i).unwrap())
        .collect();
    let closes = vec![100.0; 10];
    let adj_closes: Vec<f64> = (0..10).map(|i| 100.0 + (i as f64) * 5.0).collect();
    let divs = vec![0.5; 10];

    let inv_path = tmp.join("data").join("investments").join("ivvb11.parquet");
    write_full_parquet(&inv_path, &dates, &closes, &adj_closes, &divs);

    let resolved = resolve_asset_parquet(&tmp, "IVVB11").expect("resolved");
    assert_eq!(resolved, inv_path);

    let s = NaiveDate::from_ymd_opt(2024, 1, 4).unwrap();
    let e = NaiveDate::from_ymd_opt(2024, 1, 8).unwrap();
    let (series_opt, warnings) = load_local_price_series(&tmp, "IVVB11", Some(s), Some(e), true);
    let series = series_opt.expect("series");
    assert!(warnings.is_empty());
    assert_eq!(series.first_date(), s);
    assert_eq!(series.last_date(), e);
    assert_eq!(series.len(), 5);
    assert!((series.values[0] - 110.0).abs() < 1e-9);
    assert!((series.values[4] - 130.0).abs() < 1e-9);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn anomaly_detector_flags_flatline_and_extreme_jump() {
    let dates: Vec<NaiveDate> = (0..25)
        .map(|i| NaiveDate::from_ymd_opt(2024, 1, 1).unwrap() + chrono::Duration::days(i))
        .collect();
    let mut vals = vec![79.50; 25];
    vals[24] = 160.0; // >100% jump after 23-day flatline

    let warnings = detect_series_anomalies("IMAB11", &dates, &vals);
    assert_eq!(warnings.len(), 2);
    assert!(warnings.iter().any(|w| w.contains("flatline")));
    assert!(warnings.iter().any(|w| w.contains("salto diario anomalo")));
}

#[test]
fn yaml_config_loader_and_market_bars_preserve_dividends_and_date_window() {
    let tmp = make_temp_dir("yaml_bt");
    let dates: Vec<NaiveDate> = (0..60)
        .map(|i| NaiveDate::from_ymd_opt(2023, 1, 1).unwrap() + chrono::Duration::days(i))
        .collect();
    let closes: Vec<f64> = (0..60).map(|i| 100_000.0 + (i as f64) * 500.0).collect();
    let divs: Vec<f64> = (0..60).map(|i| if i == 10 { 2.5 } else { 0.0 }).collect();
    write_full_parquet(
        &tmp.join("data").join("btc_brl.parquet"),
        &dates,
        &closes,
        &closes,
        &divs,
    );

    fs::write(
        tmp.join("configs").join("test.yaml"),
        r#"
backtest:
  initial_capital: 30000.0
  start_date: "2023-01-05"
  end_date: "2023-01-20"
  data_source: "BTC-BRL"
  cache_path: "data/btc_brl.parquet"
strategies:
  - name: "Buy & Hold"
"#,
    )
    .unwrap();

    let cfg = parse_backtest_config_yaml(&tmp, "configs/test.yaml");
    assert_eq!(cfg.data_source.as_deref(), Some("BTC-BRL"));
    assert_eq!(cfg.cache_path.as_deref(), Some("data/btc_brl.parquet"));
    assert_eq!(cfg.initial_capital, Some(30_000.0));

    let (bars, source, warnings) = load_market_bars(
        &tmp,
        cfg.cache_path.as_deref(),
        cfg.data_source.as_deref(),
        cfg.start_date,
        cfg.end_date,
    );
    assert!(warnings.is_empty());
    assert_eq!(source, "BTC-BRL");
    assert_eq!(bars.len(), 16);
    assert_eq!(
        bars.first().unwrap().timestamp.date_naive(),
        NaiveDate::from_ymd_opt(2023, 1, 5).unwrap()
    );
    assert_eq!(
        bars.last().unwrap().timestamp.date_naive(),
        NaiveDate::from_ymd_opt(2023, 1, 20).unwrap()
    );
    assert!(bars.iter().any(|b| (b.dividends - 2.5).abs() < 1e-9));

    let _ = fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn compare_and_quant_routes_refuse_synthetic_fallback_and_return_real_engine_outputs() {
    let tmp = make_temp_dir("routes");
    fs::write(
        tmp.join("data").join("selic_daily.csv"),
        "date,rate\n2023-01-02,0.00050788\n2024-01-02,0.00043739\n",
    )
    .unwrap();
    fs::write(
        tmp.join("data").join("ipca_monthly.csv"),
        "year,month,rate\n2023,1,0.0053\n2023,2,0.0084\n2024,1,0.0042\n",
    )
    .unwrap();

    // Seed BOVA11 with 180 trading days for optimization & walk-forward
    let dates: Vec<NaiveDate> = (0..180)
        .map(|i| NaiveDate::from_ymd_opt(2023, 1, 2).unwrap() + chrono::Duration::days(i))
        .collect();
    let closes: Vec<f64> = (0..180)
        .map(|i| 100.0 + (i as f64) * 0.25 + ((i as f64) * 0.2).sin() * 4.0)
        .collect();
    let divs = vec![0.0; 180];
    write_full_parquet(
        &tmp.join("data").join("bova11_sa.parquet"),
        &dates,
        &closes,
        &closes,
        &divs,
    );

    let db = Database::open_in_memory().expect("in-memory db");
    let state = AppState::with_workspace_root(db, "127.0.0.1".to_string(), false, tmp.clone());
    let app = build_app(state);

    // 1. Missing listed ticker (WEGE3) must NOT fabricate 11.25% curve; must emit warning
    let req = Request::builder()
        .method("POST")
        .uri("/api/investments/compare")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "asset_ids": ["SELIC_PROXY", "WEGE3"],
                "start_date": "2023-01-02",
                "end_date": "2023-06-30",
                "initial_capital": 10000.0,
                "monthly_contribution": 0.0,
                "benchmark_ids": ["selic_cash"]
            })
            .to_string(),
        ))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body_bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let payload: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(payload["results"].as_array().unwrap().len(), 1);
    assert_eq!(payload["results"][0]["instrument_id"], "SELIC_PROXY");
    assert_eq!(payload["benchmarks"].as_array().unwrap().len(), 1);
    assert!(!payload["warnings"].as_array().unwrap().is_empty());

    // 2. Optimization endpoint must return real non-empty trials + research_validation
    let opt_req = Request::builder()
        .method("POST")
        .uri("/api/optimizations")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "strategy_name": "trend_ma_cross",
                "data_source": "BOVA11",
                "parameter_grid": { "fast_window": [5, 10], "slow_window": [20, 40] }
            })
            .to_string(),
        ))
        .unwrap();
    let opt_resp = app.clone().oneshot(opt_req).await.unwrap();
    assert_eq!(opt_resp.status(), StatusCode::OK);
    let opt_bytes = axum::body::to_bytes(opt_resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let opt_json: Value = serde_json::from_slice(&opt_bytes).unwrap();
    assert_eq!(opt_json["status"], "completed");
    assert_eq!(opt_json["trials"].as_array().unwrap().len(), 4);
    assert!(opt_json["research_validation"]["deflated_sharpe"].is_object());

    // 3. Walk-forward endpoint must return real non-empty windows & summaries
    let wf_req = Request::builder()
        .method("POST")
        .uri("/api/walkforward")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "strategy_name": "trend_ma_cross",
                "data_source": "BOVA11",
                "train_window_bars": 60,
                "test_window_bars": 30,
                "step_bars": 30
            })
            .to_string(),
        ))
        .unwrap();
    let wf_resp = app.oneshot(wf_req).await.unwrap();
    assert_eq!(wf_resp.status(), StatusCode::OK);
    let wf_bytes = axum::body::to_bytes(wf_resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let wf_json: Value = serde_json::from_slice(&wf_bytes).unwrap();
    assert_eq!(wf_json["status"], "completed");
    assert!(!wf_json["windows"].as_array().unwrap().is_empty());
    assert!(!wf_json["strategy_summaries"].as_array().unwrap().is_empty());

    let _ = fs::remove_dir_all(&tmp);
}
