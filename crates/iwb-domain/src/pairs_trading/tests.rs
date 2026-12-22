//! Unit and golden parity tests for B3 pairs trading.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use serde_json::Value;

use super::*;

fn approx_eq(actual: f64, expected: f64, tol: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{label}: actual={actual:.12}, expected={expected:.12}, diff={:.12} > tol={tol}",
        (actual - expected).abs()
    );
}

fn load_golden_pairs_b3() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/pairs_b3.json");
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    serde_json::from_str(&raw).expect("valid golden json")
}

fn bdate_range(start: NaiveDate, periods: usize) -> Vec<NaiveDate> {
    let mut dates = Vec::with_capacity(periods);
    let mut cur = start;
    while dates.len() < periods {
        if !matches!(cur.weekday(), Weekday::Sat | Weekday::Sun) {
            dates.push(cur);
        }
        cur += Duration::days(1);
    }
    dates
}

fn synthetic_bars(closes: &[f64], volume: f64) -> Vec<OhlcvBar> {
    let dates = bdate_range(NaiveDate::from_ymd_opt(2021, 1, 1).unwrap(), closes.len());
    dates
        .into_iter()
        .zip(closes.iter().copied())
        .map(|(d, c)| OhlcvBar::simple(d, c, volume))
        .collect()
}

fn json_f64_vec(v: &Value) -> Vec<f64> {
    v.as_array()
        .expect("json array")
        .iter()
        .map(|x| x.as_f64().expect("f64"))
        .collect()
}

#[test]
fn golden_statistics_ols_adf_coint_stability() {
    let golden = load_golden_pairs_b3();
    let stats = &golden["statistics"];
    let x = json_f64_vec(&stats["inputs"]["x"]);
    let y = json_f64_vec(&stats["inputs"]["y"]);

    // 1. OLS
    let ols = fit_ols(&y, &x);
    approx_eq(ols.beta, stats["ols"]["beta"].as_f64().unwrap(), 1e-8, "ols.beta");
    approx_eq(
        ols.intercept,
        stats["ols"]["intercept"].as_f64().unwrap(),
        1e-8,
        "ols.intercept",
    );

    // 2. Cointegration & ADF
    let coint = analyze_cointegration(&y, &x);
    let gc = &stats["cointegration"];
    approx_eq(
        coint.coint_t_stat,
        gc["coint_t_stat"].as_f64().unwrap(),
        1e-6,
        "coint.coint_t_stat",
    );
    approx_eq(
        coint.coint_pvalue,
        gc["coint_pvalue"].as_f64().unwrap(),
        1e-8,
        "coint.coint_pvalue",
    );
    approx_eq(
        coint.adf_stat,
        gc["adf_stat"].as_f64().unwrap(),
        1e-6,
        "coint.adf_stat",
    );
    approx_eq(
        coint.adf_pvalue,
        gc["adf_pvalue"].as_f64().unwrap(),
        1e-8,
        "coint.adf_pvalue",
    );
    approx_eq(coint.beta, gc["beta"].as_f64().unwrap(), 1e-8, "coint.beta");
    approx_eq(
        coint.intercept,
        gc["intercept"].as_f64().unwrap(),
        1e-8,
        "coint.intercept",
    );
    approx_eq(
        coint.half_life,
        gc["half_life"].as_f64().unwrap(),
        1e-7,
        "coint.half_life",
    );
    approx_eq(
        coint.return_corr,
        gc["return_corr"].as_f64().unwrap(),
        1e-8,
        "coint.return_corr",
    );
    approx_eq(
        coint.level_corr,
        gc["level_corr"].as_f64().unwrap(),
        1e-8,
        "coint.level_corr",
    );

    // 3. Pair stability
    let stab = estimate_pair_stability(&y, &x, 0.20, 1.0, 80.0);
    let gs = &stats["stability"];
    assert_eq!(stab.window_count, gs["window_count"].as_u64().unwrap() as usize);
    assert_eq!(stab.pass_count, gs["pass_count"].as_u64().unwrap() as usize);
    approx_eq(stab.pass_rate, gs["pass_rate"].as_f64().unwrap(), 1e-8, "stab.pass_rate");
    approx_eq(
        stab.mean_coint_pvalue.unwrap(),
        gs["mean_coint_pvalue"].as_f64().unwrap(),
        1e-8,
        "stab.mean_coint_pvalue",
    );
    approx_eq(
        stab.beta_dispersion.unwrap(),
        gs["beta_dispersion"].as_f64().unwrap(),
        1e-7,
        "stab.beta_dispersion",
    );
    approx_eq(
        stab.half_life_dispersion.unwrap(),
        gs["half_life_dispersion"].as_f64().unwrap(),
        1e-7,
        "stab.half_life_dispersion",
    );
    approx_eq(
        stab.return_corr_dispersion.unwrap(),
        gs["return_corr_dispersion"].as_f64().unwrap(),
        1e-7,
        "stab.return_corr_dispersion",
    );
    approx_eq(
        stab.structural_break_risk,
        gs["structural_break_risk"].as_f64().unwrap(),
        1e-7,
        "stab.structural_break_risk",
    );
    assert_eq!(stab.stability_band, gs["stability_band"].as_str().unwrap());
    approx_eq(
        stab.stability_score,
        gs["stability_score"].as_f64().unwrap(),
        1e-7,
        "stab.stability_score",
    );
}

#[test]
fn golden_split_adjustment_and_short_borrow_profiles() {
    let golden = load_golden_pairs_b3();
    let stats = &golden["statistics"];

    // 1. Split adjustment
    let dates = bdate_range(NaiveDate::from_ymd_opt(2021, 1, 1).unwrap(), 3);
    let bars = vec![
        OhlcvBar {
            date: dates[0],
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.0,
            adj_close: 100.0,
            volume: 1_000_000.0,
            dividends: 0.0,
            stock_splits: 0.0,
        },
        OhlcvBar {
            date: dates[1],
            open: 52.0,
            high: 53.0,
            low: 51.0,
            close: 52.0,
            adj_close: 52.0,
            volume: 1_000_000.0,
            dividends: 0.0,
            stock_splits: 2.0,
        },
        OhlcvBar {
            date: dates[2],
            open: 53.0,
            high: 54.0,
            low: 52.0,
            close: 53.0,
            adj_close: 53.0,
            volume: 1_000_000.0,
            dividends: 0.0,
            stock_splits: 0.0,
        },
    ];
    let adjusted = apply_split_adjustment(&bars);
    let expected_close_sa = json_f64_vec(&stats["split_adjustment"]["close_sa"]);
    let expected_factors = json_f64_vec(&stats["split_adjustment"]["split_adjustment_factor"]);
    for i in 0..3 {
        approx_eq(adjusted[i].close_sa, expected_close_sa[i], 1e-10, "close_sa");
        approx_eq(
            adjusted[i].split_adjustment_factor,
            expected_factors[i],
            1e-10,
            "split_adjustment_factor",
        );
    }

    // 2. Short borrow profiles (liquid & stressed)
    let params = ShortBorrowParams {
        min_median_notional_brl: 1_000_000.0,
        min_price: 1.0,
        base_rate_annual: 0.03,
        max_rate_annual: 0.12,
        min_short_score: 0.35,
        ..ShortBorrowParams::default()
    };

    let liquid_close: Vec<f64> = (0..120)
        .map(|i| 20.0 + (2.0 * (i as f64) / 119.0))
        .collect();
    let liquid_vol = vec![25_000_000.0; 120];
    let liquid = estimate_short_borrow_profile(&liquid_close, &liquid_vol, params);
    let gl = &stats["short_borrow_profiles"]["liquid"];
    approx_eq(
        liquid.median_notional_brl,
        gl["median_notional_brl"].as_f64().unwrap(),
        1e-6,
        "liquid.median_notional_brl",
    );
    approx_eq(
        liquid.realized_vol_annual,
        gl["realized_vol_annual"].as_f64().unwrap(),
        1e-8,
        "liquid.realized_vol_annual",
    );
    approx_eq(
        liquid.liquidity_score,
        gl["liquidity_score"].as_f64().unwrap(),
        1e-8,
        "liquid.liquidity_score",
    );
    approx_eq(
        liquid.short_score,
        gl["short_score"].as_f64().unwrap(),
        1e-8,
        "liquid.short_score",
    );
    approx_eq(
        liquid.borrow_rate_annual,
        gl["borrow_rate_annual"].as_f64().unwrap(),
        1e-8,
        "liquid.borrow_rate_annual",
    );
    assert_eq!(liquid.short_eligible, gl["short_eligible"].as_bool().unwrap());

    let mut stressed_close: Vec<f64> = (0..60)
        .map(|i| 20.0 + (20.0 * (i as f64) / 59.0))
        .collect();
    stressed_close.extend((0..60).map(|i| 40.0 - (32.0 * (i as f64) / 59.0)));
    let stressed_vol = vec![20_000.0; 120];
    let stressed = estimate_short_borrow_profile(&stressed_close, &stressed_vol, params);
    let gs = &stats["short_borrow_profiles"]["stressed"];
    approx_eq(
        stressed.median_notional_brl,
        gs["median_notional_brl"].as_f64().unwrap(),
        1e-6,
        "stressed.median_notional_brl",
    );
    approx_eq(
        stressed.realized_vol_annual,
        gs["realized_vol_annual"].as_f64().unwrap(),
        1e-7,
        "stressed.realized_vol_annual",
    );
    approx_eq(
        stressed.liquidity_score,
        gs["liquidity_score"].as_f64().unwrap(),
        1e-8,
        "stressed.liquidity_score",
    );
    approx_eq(
        stressed.short_score,
        gs["short_score"].as_f64().unwrap(),
        1e-7,
        "stressed.short_score",
    );
    approx_eq(
        stressed.borrow_rate_annual,
        gs["borrow_rate_annual"].as_f64().unwrap(),
        1e-7,
        "stressed.borrow_rate_annual",
    );
    assert_eq!(
        stressed.short_eligible,
        gs["short_eligible"].as_bool().unwrap()
    );
}

#[test]
fn golden_screener_orientation_and_backtests() {
    let golden = load_golden_pairs_b3();
    let aaa1 = json_f64_vec(&golden["backtest_inputs"]["AAA1_close"]);
    let bbb1 = json_f64_vec(&golden["backtest_inputs"]["BBB1_close"]);

    // 1. Screener orientation
    let (orientation, res) = evaluate_pair_orientations(&aaa1, &bbb1);
    let go = &golden["screener_orientation"];
    assert_eq!(orientation.as_str(), go["orientation"].as_str().unwrap());
    approx_eq(res.beta, go["beta"].as_f64().unwrap(), 1e-7, "orientation.beta");
    approx_eq(
        res.coint_pvalue,
        go["coint_pvalue"].as_f64().unwrap(),
        1e-6,
        "orientation.coint_pvalue",
    );
    approx_eq(
        res.half_life,
        go["half_life"].as_f64().unwrap(),
        1e-6,
        "orientation.half_life",
    );

    // 2. Backtests: equal_notional and risk_parity
    let mut frames = HashMap::new();
    frames.insert("AAA1".to_string(), synthetic_bars(&aaa1, 5_000_000.0));
    frames.insert("BBB1".to_string(), synthetic_bars(&bbb1, 5_000_000.0));
    let mut sector_map = HashMap::new();
    sector_map.insert("AAA1".to_string(), "test".to_string());
    sector_map.insert("BBB1".to_string(), "test".to_string());

    for (mode_name, mode_enum) in [
        ("equal_notional", PortfolioConstruction::EqualNotional),
        ("risk_parity", PortfolioConstruction::RiskParity),
    ] {
        let cfg = PairsTradingConfig {
            initial_capital: 100_000.0,
            formation_window: 120,
            test_window: 20,
            step_window: 20,
            entry_zscore: 1.0,
            exit_zscore: 0.1,
            stop_zscore: 3.0,
            max_holding_days: 15,
            max_pairs: 1,
            pair_allocation_pct: 0.5,
            min_median_notional_brl: 1_000_000.0,
            min_price: 1.0,
            min_return_corr: -1.0,
            max_coint_pvalue: 0.2,
            min_half_life: 1.0,
            max_half_life: 80.0,
            zscore_window: 30,
            fee_rate: 0.0003,
            slippage: 0.0005,
            short_borrow_rate_annual: 0.05,
            portfolio_construction: mode_enum,
            ..PairsTradingConfig::default()
        };

        let bt = CointegrationPairsBacktester::new(frames.clone(), sector_map.clone(), cfg);
        let bt_res = bt.run(true);
        let gm = &golden["backtest_modes"][mode_name];

        assert_eq!(
            bt_res.selections.len(),
            gm["selection_count"].as_u64().unwrap() as usize,
            "{mode_name}.selection_count"
        );
        assert_eq!(
            bt_res.trades.len(),
            gm["trade_count"].as_u64().unwrap() as usize,
            "{mode_name}.trade_count"
        );

        let final_eq = bt_res.equity.last().unwrap().equity;
        let min_eq = bt_res
            .equity
            .iter()
            .map(|e| e.equity)
            .fold(f64::INFINITY, f64::min);
        let max_eq = bt_res
            .equity
            .iter()
            .map(|e| e.equity)
            .fold(f64::NEG_INFINITY, f64::max);
        let total_net_pnl: f64 = bt_res.trades.iter().map(|t| t.net_pnl).sum();

        approx_eq(final_eq, gm["final_equity"].as_f64().unwrap(), 1e-4, "final_equity");
        approx_eq(min_eq, gm["min_equity"].as_f64().unwrap(), 1e-4, "min_equity");
        approx_eq(max_eq, gm["max_equity"].as_f64().unwrap(), 1e-4, "max_equity");
        approx_eq(
            total_net_pnl,
            gm["total_net_pnl"].as_f64().unwrap(),
            1e-4,
            "total_net_pnl",
        );

        let ft = &bt_res.trades[0];
        let gft = &gm["first_trade"];
        assert_eq!(ft.pair_label, gft["pair_label"].as_str().unwrap());
        assert_eq!(ft.position_id, gft["position_id"].as_str().unwrap());
        assert_eq!(ft.direction.as_str(), gft["direction"].as_str().unwrap());
        assert_eq!(ft.entry_date.to_string(), gft["entry_date"].as_str().unwrap());
        assert_eq!(ft.exit_date.to_string(), gft["exit_date"].as_str().unwrap());
        assert_eq!(ft.exit_reason, gft["exit_reason"].as_str().unwrap());
        assert_eq!(ft.holding_days, gft["holding_days"].as_u64().unwrap() as usize);
        approx_eq(ft.beta, gft["beta"].as_f64().unwrap(), 1e-6, "first_trade.beta");
        approx_eq(ft.z_entry, gft["z_entry"].as_f64().unwrap(), 1e-6, "first_trade.z_entry");
        approx_eq(ft.z_exit, gft["z_exit"].as_f64().unwrap(), 1e-6, "first_trade.z_exit");
        approx_eq(
            ft.gross_pnl,
            gft["gross_pnl"].as_f64().unwrap(),
            1e-4,
            "first_trade.gross_pnl",
        );
        approx_eq(
            ft.net_pnl,
            gft["net_pnl"].as_f64().unwrap(),
            1e-4,
            "first_trade.net_pnl",
        );
        approx_eq(
            ft.short_borrow_cost,
            gft["short_borrow_cost"].as_f64().unwrap(),
            1e-4,
            "first_trade.short_borrow_cost",
        );
        approx_eq(
            ft.slippage_cost,
            gft["slippage_cost"].as_f64().unwrap(),
            1e-4,
            "first_trade.slippage_cost",
        );
    }
}

#[test]
fn universe_screener_produces_candidates_and_rejection_diagnostics() {
    let golden = load_golden_pairs_b3();
    let aaa1 = json_f64_vec(&golden["backtest_inputs"]["AAA1_close"]);
    let bbb1 = json_f64_vec(&golden["backtest_inputs"]["BBB1_close"]);
    // Third ticker with diverging trend -> should be rejected for weak cointegration / corr
    let ccc1: Vec<f64> = (0..aaa1.len())
        .map(|i| 50.0 + (i as f64) * 0.4 + ((i as f64) * 0.3).sin() * 5.0)
        .collect();

    let mut frames = HashMap::new();
    frames.insert("AAA1".to_string(), synthetic_bars(&aaa1, 5_000_000.0));
    frames.insert("BBB1".to_string(), synthetic_bars(&bbb1, 5_000_000.0));
    frames.insert("CCC1".to_string(), synthetic_bars(&ccc1, 5_000_000.0));

    let mut sector_map = HashMap::new();
    sector_map.insert("AAA1".to_string(), "banks".to_string());
    sector_map.insert("BBB1".to_string(), "banks".to_string());
    sector_map.insert("CCC1".to_string(), "banks".to_string());

    let cfg = PairsTradingConfig {
        min_median_notional_brl: 1_000_000.0,
        min_price: 1.0,
        min_return_corr: 0.1,
        max_coint_pvalue: 0.2,
        min_half_life: 1.0,
        max_half_life: 80.0,
        min_stability_score: 0.0,
        max_structural_break_risk: 1.0,
        ..PairsTradingConfig::default()
    };

    let bt = CointegrationPairsBacktester::new(frames, sector_map, cfg.clone());
    let eligible = bt.eligible_universe();
    assert_eq!(eligible.len(), 3);

    let adjusted_map: HashMap<String, BTreeMap<NaiveDate, AdjustedOhlcvBar>> = bt
        .adjusted_data()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    let screener_res = screen_universe_pairs(
        &eligible,
        &adjusted_map,
        bt.common_index(),
        &cfg,
        true,
        10,
    );

    assert!(
        !screener_res.candidates.is_empty(),
        "expected at least one passing candidate"
    );
    assert!(
        !screener_res.rejected_pairs.is_empty(),
        "expected rejected pairs for diverging ticker"
    );
    assert!(
        !screener_res.rejection_summary.is_empty(),
        "expected non-empty rejection summary"
    );
}

#[test]
fn ibov_rebalance_anchors_and_reconstitution_segment_plan() {
    let start = NaiveDate::from_ymd_opt(2023, 3, 15).unwrap();
    let end = NaiveDate::from_ymd_opt(2024, 2, 10).unwrap();

    let anchors = iter_rebalance_anchor_dates(start, end).unwrap();
    assert_eq!(
        anchors,
        vec![
            NaiveDate::from_ymd_opt(2023, 3, 15).unwrap(),
            NaiveDate::from_ymd_opt(2023, 5, 1).unwrap(),
            NaiveDate::from_ymd_opt(2023, 9, 1).unwrap(),
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
        ]
    );

    assert_eq!(
        build_bdi_pdf_url(NaiveDate::from_ymd_opt(2024, 1, 2).unwrap()),
        "https://arquivos.b3.com.br/bdi/download/bdi/2024-01-02/BDI_02_20240102.pdf"
    );

    let snapshots = vec![
        IbovSnapshot {
            requested_as_of_date: NaiveDate::from_ymd_opt(2023, 3, 15).unwrap(),
            resolved_as_of_date: NaiveDate::from_ymd_opt(2023, 3, 15).unwrap(),
            tickers: vec!["ITUB4".into(), "BBDC4".into()],
            validity_label: Some("Para Jan-Abr de 2023".into()),
        },
        IbovSnapshot {
            requested_as_of_date: NaiveDate::from_ymd_opt(2023, 5, 1).unwrap(),
            resolved_as_of_date: NaiveDate::from_ymd_opt(2023, 5, 2).unwrap(),
            tickers: vec!["ITUB4".into(), "BBDC4".into(), "BBAS3".into()],
            validity_label: Some("Para Mai-Ago de 2023".into()),
        },
        IbovSnapshot {
            requested_as_of_date: NaiveDate::from_ymd_opt(2023, 9, 1).unwrap(),
            resolved_as_of_date: NaiveDate::from_ymd_opt(2023, 9, 1).unwrap(),
            tickers: vec!["ITUB4".into(), "BBAS3".into()],
            validity_label: Some("Para Set-Dez de 2023".into()),
        },
    ];

    let plan = build_reconstitution_segment_plan(start, end, &snapshots).unwrap();
    assert_eq!(plan.len(), 3);
    assert_eq!(plan[0].segment_id, "segment_001");
    assert_eq!(plan[0].start_date, start);
    assert_eq!(
        plan[0].end_date,
        NaiveDate::from_ymd_opt(2023, 5, 1).unwrap()
    );
    assert_eq!(
        plan[1].start_date,
        NaiveDate::from_ymd_opt(2023, 5, 2).unwrap()
    );
    assert_eq!(
        plan[1].end_date,
        NaiveDate::from_ymd_opt(2023, 8, 31).unwrap()
    );
    assert_eq!(
        plan[2].start_date,
        NaiveDate::from_ymd_opt(2023, 9, 1).unwrap()
    );
    assert_eq!(plan[2].end_date, end);
}

#[test]
fn batch_sensitivity_runner_low_friction_beats_realistic() {
    let golden = load_golden_pairs_b3();
    let aaa1 = json_f64_vec(&golden["backtest_inputs"]["AAA1_close"]);
    let bbb1 = json_f64_vec(&golden["backtest_inputs"]["BBB1_close"]);

    let mut frames = HashMap::new();
    frames.insert("AAA1".to_string(), synthetic_bars(&aaa1, 5_000_000.0));
    frames.insert("BBB1".to_string(), synthetic_bars(&bbb1, 5_000_000.0));
    let mut sector_map = HashMap::new();
    sector_map.insert("AAA1".to_string(), "test".to_string());
    sector_map.insert("BBB1".to_string(), "test".to_string());

    let cfg = PairsTradingConfig {
        initial_capital: 100_000.0,
        formation_window: 120,
        test_window: 20,
        step_window: 20,
        entry_zscore: 1.0,
        exit_zscore: 0.1,
        stop_zscore: 3.0,
        max_holding_days: 15,
        max_pairs: 1,
        pair_allocation_pct: 0.5,
        min_median_notional_brl: 1_000_000.0,
        min_price: 1.0,
        min_return_corr: -1.0,
        max_coint_pvalue: 0.2,
        min_half_life: 1.0,
        max_half_life: 80.0,
        zscore_window: 30,
        fee_rate: 0.0003,
        slippage: 0.0005,
        short_borrow_rate_annual: 0.05,
        ..PairsTradingConfig::default()
    };

    let scenarios = default_sensitivity_scenarios(&cfg);
    assert_eq!(scenarios.len(), 3);

    let results = run_batch_sensitivity(&frames, &sector_map, &scenarios, None, &HashMap::new(), None);
    assert_eq!(results.len(), 3);
    assert_eq!(results[0].scenario_id, "realistic_cointegration");
    assert_eq!(results[1].scenario_id, "low_friction_cointegration");
    assert_eq!(results[2].scenario_id, "no_cointegration_filter");
    assert!(
        results[1].final_equity > results[0].final_equity,
        "low friction ({}) should outperform realistic ({})",
        results[1].final_equity,
        results[0].final_equity
    );
}

#[test]
fn cash_yield_explicit_margin_and_borrow_override_work() {
    let golden = load_golden_pairs_b3();
    let aaa1 = json_f64_vec(&golden["backtest_inputs"]["AAA1_close"]);
    let bbb1 = json_f64_vec(&golden["backtest_inputs"]["BBB1_close"]);

    let mut frames = HashMap::new();
    frames.insert("AAA1".to_string(), synthetic_bars(&aaa1, 5_000_000.0));
    frames.insert("BBB1".to_string(), synthetic_bars(&bbb1, 5_000_000.0));
    let mut sector_map = HashMap::new();
    sector_map.insert("AAA1".to_string(), "test".to_string());
    sector_map.insert("BBB1".to_string(), "test".to_string());

    let cfg = PairsTradingConfig {
        initial_capital: 100_000.0,
        formation_window: 120,
        test_window: 20,
        step_window: 20,
        entry_zscore: 1.0,
        exit_zscore: 0.1,
        stop_zscore: 3.0,
        max_holding_days: 15,
        max_pairs: 1,
        pair_allocation_pct: 0.5,
        min_median_notional_brl: 1_000_000.0,
        min_price: 1.0,
        min_return_corr: -1.0,
        max_coint_pvalue: 0.2,
        min_half_life: 1.0,
        max_half_life: 80.0,
        zscore_window: 30,
        apply_cash_yield: true,
        selic_fallback_rate: 0.12,
        explicit_margin_model: true,
        use_proxy_short_borrow: true,
        ..PairsTradingConfig::default()
    };

    let mut overrides = HashMap::new();
    overrides.insert(
        "AAA1".to_string(),
        BorrowOverride {
            ticker: "AAA1".to_string(),
            borrow_rate_annual: Some(0.02),
            short_eligible: Some(true),
            margin_haircut: Some(0.40),
            source: "btc_snapshot.csv".to_string(),
        },
    );

    let bt = CointegrationPairsBacktester::with_options(
        frames,
        sector_map,
        cfg,
        None,
        overrides,
        None,
    );
    let res = bt.run(true);
    assert!(res.cash_yield_total > 0.0, "cash yield should accrue");
    assert!(!res.trades.is_empty());
    let t0 = &res.trades[0];
    assert!(t0.margin_posted > 0.0, "explicit margin should be posted");
    assert_eq!(t0.short_borrow_source, "btc_snapshot.csv");
    approx_eq(t0.short_borrow_rate_annual, 0.02, 1e-12, "override borrow rate");
    approx_eq(t0.margin_haircut, 0.40, 1e-12, "override margin haircut");
}

#[test]
fn preserved_public_dto_types_roundtrip_json() {
    let now = chrono::Utc::now();
    let stats = CointegrationStats {
        adf_statistic: -4.2,
        p_value: 0.001,
        hedge_ratio: 1.15,
        half_life_days: Some(12.5),
        current_zscore: -2.1,
    };
    let entry = PairsRadarEntry {
        pair_id: "ITUB4~BBDC4".into(),
        leg_a: "ITUB4".into(),
        leg_b: "BBDC4".into(),
        stats,
        evaluated_at: now,
    };
    let job = PairsJobState {
        job_id: "job-1".into(),
        leg_a: "ITUB4".into(),
        leg_b: "BBDC4".into(),
        status: PairsJobStatus::Succeeded,
        created_at: now,
        updated_at: now,
    };
    let req = PairsBacktestRequest {
        leg_a: "ITUB4".into(),
        leg_b: "BBDC4".into(),
        lookback_days: 252,
        entry_zscore: 2.0,
        exit_zscore: 0.5,
        stop_zscore: Some(4.0),
    };

    assert_eq!(
        serde_json::from_str::<PairsRadarEntry>(&serde_json::to_string(&entry).unwrap()).unwrap(),
        entry
    );
    assert_eq!(
        serde_json::from_str::<PairsJobState>(&serde_json::to_string(&job).unwrap()).unwrap(),
        job
    );
    assert_eq!(
        serde_json::from_str::<PairsBacktestRequest>(&serde_json::to_string(&req).unwrap()).unwrap(),
        req
    );
}
