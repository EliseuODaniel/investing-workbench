//! Golden Numerical Oracle parity tests for quantitative domain modules:
//! - `tests/golden/backtest_causal_v2.json`
//! - `tests/golden/quant_robustness.json`
//! - `tests/golden/pairs_b3.json`

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use chrono::{Datelike, Duration, NaiveDate, TimeZone, Utc, Weekday};
use serde_json::Value;

use iwb_domain::backtest::{
    BacktestEngine, BacktestEngineConfig, MarketBar, Strategy, build_buy_and_hold_benchmark,
};
use iwb_domain::execution::{
    ExecutionCostModelName, ObservedFill, OrderSide, calibrate_observed_fills,
};
use iwb_domain::optimizations::{
    OptimizationDirection, OptimizationMode, OptimizationObjective, OptimizationRunConfig,
    SearchSpaceAxis, run_parallel_optimization,
};
use iwb_domain::pairs_trading::{
    CointegrationPairsBacktester, OhlcvBar, PairsTradingConfig, PortfolioConstruction,
    ShortBorrowParams, analyze_cointegration, apply_split_adjustment, estimate_pair_stability,
    estimate_short_borrow_profile, evaluate_pair_orientations, fit_ols,
};
use iwb_domain::readiness::{
    DataAssuranceInput, ExecutionCalibrationReceipt, ForwardPaperReconciliationReceipt,
    ResearchReadinessInput, ResearchReadinessLevel, SealedHoldoutReceipt, build_research_readiness,
};
use iwb_domain::scenarios::run_wege3_regra_a_scenario;
use iwb_domain::stats::{
    MonteCarloMethod, calculate_metrics, compute_path_stats, deflated_sharpe_probability,
    expected_maximum_sharpe, extract_normalized_trade_returns,
    probability_of_backtest_overfitting, run_moving_block_monte_carlo,
};
use iwb_domain::strategies::{
    AdaptiveCoreGridStrategy, BreakoutStrategy, BuyAndHoldStrategy, DCAHybridStrategy,
    LongOnlyPriceLadderStrategy, MartingaleATRStrategy, MartingaleFixedStrategy,
    MartingaleRiskCapStrategy, MartingaleTrailingTPStrategy, MartingaleVolatilityStrategy,
    MeanReversionStrategy, SetupRunInput, SimpleDCAStrategy, StrategySetupDraft,
    TrendMACrossStrategy, build_strategy_catalog, build_strategy_setup_plan,
    build_strategy_setup_scores, calculate_strategy_diversification_metrics,
};
use iwb_domain::walkforward::{
    WalkForwardCandidateSpec, WalkForwardRunConfig, run_rolling_walkforward,
};

fn golden_path(filename: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests")
        .join("golden")
        .join(filename)
}

fn load_golden(filename: &str) -> Value {
    let path = golden_path(filename);
    let content = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    serde_json::from_str(&content)
        .unwrap_or_else(|e| panic!("failed to parse {}: {e}", path.display()))
}

fn assert_close(actual: f64, expected: f64, tol: f64, label: &str) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tol,
        "{label}: actual={actual:.10} expected={expected:.10} diff={diff:.10} > tol={tol:.10}"
    );
}

fn parse_ohlcv_bars(dates: &[Value], rows: &[Value]) -> Vec<MarketBar> {
    dates
        .iter()
        .zip(rows.iter())
        .map(|(d, r)| {
            let date = NaiveDate::parse_from_str(d.as_str().unwrap(), "%Y-%m-%d").unwrap();
            let mut bar = MarketBar::from_date(
                date,
                r["Open"].as_f64().unwrap(),
                r["High"].as_f64().unwrap(),
                r["Low"].as_f64().unwrap(),
                r["Close"].as_f64().unwrap(),
                r["Volume"].as_f64().unwrap(),
            );
            bar.dividends = r.get("Dividends").and_then(Value::as_f64).unwrap_or(0.0);
            bar.stock_splits = r.get("Stock Splits").and_then(Value::as_f64).unwrap_or(0.0);
            bar
        })
        .collect()
}

#[test]
fn golden_backtest_all_13_strategies_parity() {
    let golden = load_golden("backtest_causal_v2.json");
    let inputs = &golden["inputs"];
    let bars = parse_ohlcv_bars(
        inputs["dates"].as_array().unwrap(),
        inputs["ohlcv"].as_array().unwrap(),
    );

    let base_config = BacktestEngineConfig {
        initial_cash: 30_000.0,
        fee_rate: 0.001,
        buy_slippage: 0.0005,
        sell_slippage: 0.0005,
        close_positions_at_end: true,
        ..BacktestEngineConfig::default()
    };

    let mut dca_hybrid = DCAHybridStrategy::default();
    dca_hybrid.dca_frequency = "weekly".to_string();

    let mut mart_atr = MartingaleATRStrategy::default();
    mart_atr.base_bet = 1000.0;
    mart_atr.multiplier = 1.5;
    mart_atr.atr_period = 10;
    mart_atr.atr_multiplier = 1.5;
    mart_atr.max_layers = 6;

    let mut mart_vol = MartingaleVolatilityStrategy::default();
    mart_vol.base_bet = 1000.0;
    mart_vol.multiplier = 1.5;
    mart_vol.max_layers = 6;

    let mut mart_trail = MartingaleTrailingTPStrategy::default();
    mart_trail.base_bet = 1000.0;
    mart_trail.multiplier = 1.5;
    mart_trail.drop_step = 0.06;
    mart_trail.take_profit = 0.08;
    mart_trail.max_layers = 6;

    let mut mart_risk = MartingaleRiskCapStrategy::default();
    mart_risk.base_bet = 1000.0;
    mart_risk.multiplier = 1.5;
    mart_risk.drop_step = 0.06;
    mart_risk.take_profit = 0.08;
    mart_risk.max_layers = 6;

    let mut strategies: Vec<(&str, Box<dyn Strategy>)> = vec![
        ("buy_and_hold", Box::new(BuyAndHoldStrategy::new(30_000.0))),
        (
            "dca_simple",
            Box::new(SimpleDCAStrategy::new(30_000.0, 1000.0, "weekly", true)),
        ),
        ("dca_hybrid", Box::new(dca_hybrid)),
        (
            "trend_ma_cross",
            Box::new(TrendMACrossStrategy::new(30_000.0, 5, 15, 1.0, 1000.0)),
        ),
        (
            "mean_reversion",
            Box::new(MeanReversionStrategy::new(
                30_000.0, 15, false, 2.0, 0.04, 0.03, 0.3, 1000.0, 3, 0.0005,
            )),
        ),
        (
            "breakout",
            Box::new(BreakoutStrategy::new(
                30_000.0, 12, 0.001, 0.05, 0.5, 1000.0, 1, 0.0005,
            )),
        ),
        (
            "martingale_fixed",
            Box::new(MartingaleFixedStrategy {
                base_bet: 1000.0,
                multiplier: 1.5,
                drop_step: 0.06,
                take_profit: 0.08,
                max_layers: 6,
                ..MartingaleFixedStrategy::default()
            }),
        ),
        ("martingale_atr", Box::new(mart_atr)),
        ("martingale_vol_adj", Box::new(mart_vol)),
        ("martingale_trailing_tp", Box::new(mart_trail)),
        ("martingale_risk_cap", Box::new(mart_risk)),
        (
            "adaptive_core_grid",
            Box::new(AdaptiveCoreGridStrategy::new(
                10_000.0, 1000.0, 2.0, 10, 1.0, 15_000.0, "open",
            )),
        ),
        (
            "regra_a_grid",
            Box::new(LongOnlyPriceLadderStrategy::new(
                "Regra A Grid",
                10_000.0,
                1000.0,
                3.0,
            )),
        ),
    ];

    for (key, strategy) in &mut strategies {
        let mut engine = BacktestEngine::new(base_config.clone()).unwrap();
        let res = engine.run(&bars, strategy.as_mut());
        let metrics = calculate_metrics(
            &res.equity,
            &res.trades,
            30_000.0,
            None,
            res.total_interest_earned,
        );

        let expected = &golden["strategies"][*key];
        assert_eq!(
            res.total_trades,
            expected["trade_count"].as_u64().unwrap() as usize,
            "{key}: trade_count"
        );
        assert_close(
            res.final_equity,
            expected["final_equity"].as_f64().unwrap(),
            1e-5,
            &format!("{key}.final_equity"),
        );
        assert_close(
            res.final_cash,
            expected["final_cash"].as_f64().unwrap(),
            1e-5,
            &format!("{key}.final_cash"),
        );

        let exp_m = &expected["metrics"];
        assert_close(
            metrics.total_return,
            exp_m["total_return"].as_f64().unwrap(),
            1e-6,
            &format!("{key}.total_return"),
        );
        assert_close(
            metrics.cagr,
            exp_m["cagr"].as_f64().unwrap(),
            1e-6,
            &format!("{key}.cagr"),
        );
        assert_close(
            metrics.max_drawdown,
            exp_m["max_drawdown"].as_f64().unwrap(),
            1e-6,
            &format!("{key}.max_drawdown"),
        );
        assert_close(
            metrics.sharpe_ratio,
            exp_m["sharpe_ratio"].as_f64().unwrap(),
            1e-5,
            &format!("{key}.sharpe_ratio"),
        );
        assert_close(
            metrics.sortino_ratio,
            exp_m["sortino_ratio"].as_f64().unwrap(),
            1e-5,
            &format!("{key}.sortino_ratio"),
        );
        assert_close(
            metrics.volatility,
            exp_m["volatility"].as_f64().unwrap(),
            1e-6,
            &format!("{key}.volatility"),
        );
        assert_close(
            metrics.hit_rate,
            exp_m["hit_rate"].as_f64().unwrap(),
            1e-6,
            &format!("{key}.hit_rate"),
        );
        assert_close(
            metrics.profit_factor,
            exp_m["profit_factor"].as_f64().unwrap(),
            1e-5,
            &format!("{key}.profit_factor"),
        );
        assert_close(
            metrics.probabilistic_sharpe_ratio,
            exp_m["probabilistic_sharpe_ratio"].as_f64().unwrap(),
            1e-5,
            &format!("{key}.psr"),
        );
        assert_close(
            metrics.return_skewness,
            exp_m["return_skewness"].as_f64().unwrap(),
            1e-5,
            &format!("{key}.skewness"),
        );
        assert_close(
            metrics.return_kurtosis,
            exp_m["return_kurtosis"].as_f64().unwrap(),
            1e-5,
            &format!("{key}.kurtosis"),
        );
    }
}

#[test]
fn golden_execution_cost_models_corporate_actions_and_calibration() {
    let golden = load_golden("backtest_causal_v2.json");
    let bars = parse_ohlcv_bars(
        golden["inputs"]["dates"].as_array().unwrap(),
        golden["inputs"]["ohlcv"].as_array().unwrap(),
    );

    // 1. Execution cost models: fixed vs square_root
    let fixed_cfg = BacktestEngineConfig {
        initial_cash: 30_000.0,
        close_positions_at_end: true,
        execution_cost_model: ExecutionCostModelName::Fixed,
        fee_rate: 0.001,
        fixed_fee: 2.0,
        buy_slippage: 0.001,
        sell_slippage: 0.0015,
        ..BacktestEngineConfig::default()
    };
    let sqrt_cfg = BacktestEngineConfig {
        initial_cash: 30_000.0,
        close_positions_at_end: true,
        execution_cost_model: ExecutionCostModelName::SquareRoot,
        fee_rate: 0.001,
        fixed_fee: 2.0,
        spread_bps: 20.0,
        impact_coefficient: 0.4,
        max_volume_participation: Some(0.05),
        ..BacktestEngineConfig::default()
    };

    for (model_name, cfg) in [("fixed", fixed_cfg), ("square_root", sqrt_cfg)] {
        let mut engine = BacktestEngine::new(cfg).unwrap();
        let mut strat = MartingaleFixedStrategy {
            base_bet: 2000.0,
            multiplier: 1.5,
            drop_step: 0.06,
            take_profit: 0.08,
            max_layers: 5,
            ..MartingaleFixedStrategy::default()
        };
        let res = engine.run(&bars, &mut strat);
        let expected = &golden["execution_cost_models"][model_name];
        assert_eq!(
            res.total_trades,
            expected["trade_count"].as_u64().unwrap() as usize
        );
        assert_close(
            res.final_equity,
            expected["final_equity"].as_f64().unwrap(),
            1e-5,
            &format!("{model_name}.final_equity"),
        );
        assert_close(
            res.final_cash,
            expected["final_cash"].as_f64().unwrap(),
            1e-5,
            &format!("{model_name}.final_cash"),
        );
    }

    // 2. Corporate actions (2:1 split + R$ 2.50/share dividend)
    let ca = &golden["corporate_actions"];
    let ca_bars = parse_ohlcv_bars(
        ca["inputs"]["dates"].as_array().unwrap(),
        ca["inputs"]["bars"].as_array().unwrap(),
    );
    let mut ca_engine = BacktestEngine::new(BacktestEngineConfig {
        initial_cash: 10_000.0,
        close_positions_at_end: true,
        ..BacktestEngineConfig::default()
    })
    .unwrap();
    let mut bh = BuyAndHoldStrategy::new(10_000.0);
    let ca_res = ca_engine.run(&ca_bars, &mut bh);
    assert_eq!(ca_res.total_trades, ca["trade_count"].as_u64().unwrap() as usize);
    assert_close(
        ca_res.final_equity,
        ca["final_equity"].as_f64().unwrap(),
        1e-5,
        "ca.final_equity",
    );
    let exp_curve = ca["equity_curve"].as_array().unwrap();
    assert_eq!(ca_res.equity.len(), exp_curve.len());
    for (idx, (pt, exp)) in ca_res.equity.iter().zip(exp_curve.iter()).enumerate() {
        assert_close(
            pt.equity,
            exp.as_f64().unwrap(),
            1e-5,
            &format!("ca.equity[{idx}]"),
        );
    }

    // Also verify BuyAndHold total-return benchmark handles splits & dividends
    let bh_bench = build_buy_and_hold_benchmark(&ca_bars, 10_000.0).unwrap();
    assert_eq!(bh_bench.len(), ca_bars.len());
    assert!(bh_bench.last().unwrap().equity > 11_000.0);

    // 3. Observed-fill calibration (60 synthetic fills)
    let base_ts = Utc.with_ymd_and_hms(2025, 1, 1, 0, 0, 0).unwrap();
    let mut fills = Vec::with_capacity(60);
    for idx in 0..60 {
        let side = if idx % 2 == 0 {
            OrderSide::Buy
        } else {
            OrderSide::Sell
        };
        let reference_price = 100.0 + idx as f64 * 0.1;
        let quantity = 100.0 + idx as f64 * 2.0;
        let market_volume = 10_000.0 + idx as f64 * 100.0;
        let volatility = 0.015 + (idx % 7) as f64 * 0.001;
        let participation = quantity / market_volume;
        let adverse_rate = 0.001 + 0.4 * volatility * participation.sqrt();
        let fill_price = reference_price
            * if side == OrderSide::Buy {
                1.0 + adverse_rate
            } else {
                1.0 - adverse_rate
            };
        fills.push(ObservedFill {
            timestamp: base_ts + Duration::days(idx),
            side,
            reference_price,
            fill_price,
            quantity,
            market_volume,
            trailing_volatility: volatility,
        });
    }
    let profile = calibrate_observed_fills(&fills, 30).unwrap();
    let exp_prof = &golden["execution_calibration"]["profile"];
    assert_eq!(
        profile.split.train_samples,
        exp_prof["split"]["train_samples"].as_u64().unwrap() as usize
    );
    assert_eq!(
        profile.split.holdout_samples,
        exp_prof["split"]["holdout_samples"].as_u64().unwrap() as usize
    );
    assert_close(
        profile.parameters.spread_bps,
        exp_prof["parameters"]["spread_bps"].as_f64().unwrap(),
        1e-5,
        "cal.spread_bps",
    );
    assert_close(
        profile.parameters.impact_coefficient,
        exp_prof["parameters"]["impact_coefficient"].as_f64().unwrap(),
        1e-6,
        "cal.impact_coefficient",
    );
    assert_close(
        profile.parameters.impact_fallback_bps,
        exp_prof["parameters"]["impact_fallback_bps"].as_f64().unwrap(),
        1e-5,
        "cal.impact_fallback_bps",
    );
    assert_close(
        profile.parameters.max_impact_bps,
        exp_prof["parameters"]["max_impact_bps"].as_f64().unwrap(),
        1e-5,
        "cal.max_impact_bps",
    );
    assert_close(
        profile.parameters.default_daily_volatility,
        exp_prof["parameters"]["default_daily_volatility"]
            .as_f64()
            .unwrap(),
        1e-6,
        "cal.default_daily_volatility",
    );
    assert_close(
        profile.parameters.max_volume_participation,
        exp_prof["parameters"]["max_volume_participation"]
            .as_f64()
            .unwrap(),
        1e-6,
        "cal.max_volume_participation",
    );
    assert_close(
        profile.validation.train_r_squared,
        exp_prof["validation"]["train_r_squared"].as_f64().unwrap(),
        1e-6,
        "cal.train_r2",
    );
    assert_close(
        profile.validation.holdout_mae_bps,
        exp_prof["validation"]["holdout_mae_bps"].as_f64().unwrap(),
        1e-5,
        "cal.holdout_mae_bps",
    );
    assert_close(
        profile.validation.fixed_baseline_mae_bps,
        exp_prof["validation"]["fixed_baseline_mae_bps"]
            .as_f64()
            .unwrap(),
        1e-5,
        "cal.fixed_baseline_mae_bps",
    );
    assert_eq!(
        profile.validation.beats_fixed_baseline,
        exp_prof["validation"]["beats_fixed_baseline"]
            .as_bool()
            .unwrap()
    );
}

#[test]
fn golden_quant_robustness_dsr_pbo_montecarlo_and_readiness() {
    let golden = load_golden("quant_robustness.json");

    // 1. DSR & Expected Maximum Sharpe
    let narrow = [0.9, 1.0, 1.1, 1.0];
    let wide = [-0.5, 0.5, 1.5, 2.5];
    let exp_dsr = &golden["deflated_sharpe"];
    assert_close(
        expected_maximum_sharpe(&narrow),
        exp_dsr["expected_max_sharpe_narrow"].as_f64().unwrap(),
        1e-7,
        "expected_max_sharpe_narrow",
    );
    assert_close(
        expected_maximum_sharpe(&wide),
        exp_dsr["expected_max_sharpe_wide"].as_f64().unwrap(),
        1e-7,
        "expected_max_sharpe_wide",
    );
    assert_close(
        deflated_sharpe_probability(1.2, 0.0, 252, 0.0, 3.0, 252.0).unwrap(),
        exp_dsr["dsr_unadjusted"].as_f64().unwrap(),
        1e-7,
        "dsr_unadjusted",
    );
    assert_close(
        deflated_sharpe_probability(1.2, 0.8, 252, 0.0, 3.0, 252.0).unwrap(),
        exp_dsr["dsr_adjusted"].as_f64().unwrap(),
        1e-7,
        "dsr_adjusted",
    );

    // 2. CSCV / PBO
    let cscv = &golden["cscv_pbo"];
    let matrix = &cscv["returns_matrix"];
    let cols: Vec<Vec<f64>> = ["stable", "noisy", "weak"]
        .iter()
        .map(|name| {
            matrix[*name]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect()
        })
        .collect();
    let pbo = probability_of_backtest_overfitting(&cols, 8);
    let exp_pbo = &cscv["result"];
    assert_eq!(pbo.status, exp_pbo["status"].as_str().unwrap());
    assert_eq!(
        pbo.combination_count,
        exp_pbo["combination_count"].as_u64().unwrap() as usize
    );
    assert_close(
        pbo.probability.unwrap(),
        exp_pbo["probability"].as_f64().unwrap(),
        1e-7,
        "cscv.probability",
    );
    assert_close(
        pbo.median_selected_oos_relative_rank.unwrap(),
        exp_pbo["median_selected_oos_relative_rank"]
            .as_f64()
            .unwrap(),
        1e-7,
        "cscv.median_rank",
    );
    assert_close(
        pbo.logit_median.unwrap(),
        exp_pbo["logit_median"].as_f64().unwrap(),
        1e-7,
        "cscv.logit_median",
    );

    // Explicit insufficient_data guard
    let small_pbo = probability_of_backtest_overfitting(&[vec![0.01; 10], vec![0.02; 10]], 8);
    assert_eq!(small_pbo.status, "insufficient_data");
    assert!(small_pbo.probability.is_none());

    // 3. Moving-Block Monte Carlo path stats (capital-scale-invariant)
    let path = compute_path_stats(10_000.0, &[0.10, -0.05, 0.03, -0.02, 0.04]);
    let exp_path = &golden["montecarlo"]["normalized_path_stats"];
    assert_close(
        path.final_equity,
        exp_path["final_equity"].as_f64().unwrap(),
        1e-6,
        "mc.final_equity",
    );
    assert_close(
        path.total_return,
        exp_path["total_return"].as_f64().unwrap(),
        1e-8,
        "mc.total_return",
    );
    assert_close(
        path.max_drawdown,
        exp_path["max_drawdown"].as_f64().unwrap(),
        1e-8,
        "mc.max_drawdown",
    );
    assert_close(
        path.min_equity,
        exp_path["min_equity"].as_f64().unwrap(),
        1e-6,
        "mc.min_equity",
    );

    let mc_summary = run_moving_block_monte_carlo(
        "Fixed Martingale",
        &[0.05, -0.02, 0.04, 0.01, -0.03, 0.02],
        10_000.0,
        50,
        7,
        MonteCarloMethod::MovingBlockBootstrap,
        Some(2),
        0.5,
    )
    .unwrap();
    assert_eq!(mc_summary.simulation_count, 50);
    assert_eq!(mc_summary.block_size, Some(2));

    // 4. Research Readiness v1 (golden parity + Sealed Holdout & Forward Reconciliation gates)
    let exp_rr = &golden["research_readiness_v1"];

    let calibrated = build_research_readiness(&ResearchReadinessInput {
        data_assurance: DataAssuranceInput {
            requirement_met: true,
            observed_level: "authoritative_point_in_time".into(),
            limitations: vec![],
        },
        execution_cost_model: "square_root".into(),
        max_volume_participation: Some(0.05),
        execution_calibration: Some(ExecutionCalibrationReceipt {
            beats_fixed_baseline: true,
        }),
        sealed_holdout_receipt: None,
        forward_reconciliation_receipt: None,
    });
    assert_eq!(
        calibrated.level.as_str(),
        exp_rr["calibrated_backtest"]["level"].as_str().unwrap()
    );
    assert!(!calibrated.promotion_allowed);
    assert_eq!(
        calibrated.blocking_checks,
        vec![
            "untouched_strategy_holdout".to_string(),
            "live_or_paper_reconciliation".to_string()
        ]
    );

    let exploratory = build_research_readiness(&ResearchReadinessInput {
        data_assurance: DataAssuranceInput {
            requirement_met: true,
            observed_level: "unverified".into(),
            limitations: vec![],
        },
        execution_cost_model: "fixed".into(),
        max_volume_participation: None,
        execution_calibration: None,
        sealed_holdout_receipt: None,
        forward_reconciliation_receipt: None,
    });
    assert_eq!(
        exploratory.level.as_str(),
        exp_rr["exploratory_unverified_fixed"]["level"]
            .as_str()
            .unwrap()
    );
    assert!(!exploratory.promotion_allowed);

    let raw_prices = build_research_readiness(&ResearchReadinessInput {
        data_assurance: DataAssuranceInput {
            requirement_met: true,
            observed_level: "authoritative_point_in_time".into(),
            limitations: vec![
                "Raw prices do not provide complete economic returns without point-in-time corporate actions."
                    .into(),
            ],
        },
        execution_cost_model: "square_root".into(),
        max_volume_participation: Some(0.05),
        execution_calibration: Some(ExecutionCalibrationReceipt {
            beats_fixed_baseline: true,
        }),
        sealed_holdout_receipt: None,
        forward_reconciliation_receipt: None,
    });
    assert_eq!(
        raw_prices.level.as_str(),
        exp_rr["raw_prices_without_corporate_actions"]["level"]
            .as_str()
            .unwrap()
    );

    // Promotion gate: only ONE verified receipt -> promotion_allowed MUST stay false!
    let holdout_receipt = SealedHoldoutReceipt {
        receipt_id: "holdout-2025-q1".into(),
        holdout_start: NaiveDate::from_ymd_opt(2025, 1, 1).unwrap(),
        holdout_end: NaiveDate::from_ymd_opt(2025, 3, 31).unwrap(),
        sha256_digest: "abc123def456".into(),
        verified: true,
        sealed_at: Utc::now(),
        summary: Some("Out-of-sample holdout passed".into()),
    };
    let forward_receipt = ForwardPaperReconciliationReceipt {
        receipt_id: "paper-2025-q2".into(),
        venue_or_broker: "B3-Paper".into(),
        period_start: NaiveDate::from_ymd_opt(2025, 4, 1).unwrap(),
        period_end: NaiveDate::from_ymd_opt(2025, 6, 30).unwrap(),
        reconciled_fill_count: 42,
        max_slippage_drift_bps: 4.5,
        verified: true,
        reconciled_at: Utc::now(),
        summary: Some("Paper fills reconciled".into()),
    };

    let only_holdout = build_research_readiness(&ResearchReadinessInput {
        data_assurance: DataAssuranceInput {
            requirement_met: true,
            observed_level: "authoritative_point_in_time".into(),
            limitations: vec![],
        },
        execution_cost_model: "square_root".into(),
        max_volume_participation: Some(0.05),
        execution_calibration: Some(ExecutionCalibrationReceipt {
            beats_fixed_baseline: true,
        }),
        sealed_holdout_receipt: Some(holdout_receipt.clone()),
        forward_reconciliation_receipt: None,
    });
    assert!(!only_holdout.promotion_allowed);
    assert_eq!(only_holdout.level, ResearchReadinessLevel::CalibratedBacktest);

    // BOTH verified receipts -> promotion_allowed becomes true!
    let promoted = build_research_readiness(&ResearchReadinessInput {
        data_assurance: DataAssuranceInput {
            requirement_met: true,
            observed_level: "authoritative_point_in_time".into(),
            limitations: vec![],
        },
        execution_cost_model: "square_root".into(),
        max_volume_participation: Some(0.05),
        execution_calibration: Some(ExecutionCalibrationReceipt {
            beats_fixed_baseline: true,
        }),
        sealed_holdout_receipt: Some(holdout_receipt),
        forward_reconciliation_receipt: Some(forward_receipt),
    });
    assert!(promoted.promotion_allowed);
    assert!(promoted.execution_grade);
    assert_eq!(promoted.level, ResearchReadinessLevel::ExecutionGrade);
    assert!(promoted.blocking_checks.is_empty());
}

#[test]
fn optimization_walkforward_scenario_and_catalog_end_to_end() {
    let golden = load_golden("backtest_causal_v2.json");
    let bars = parse_ohlcv_bars(
        golden["inputs"]["dates"].as_array().unwrap(),
        golden["inputs"]["ohlcv"].as_array().unwrap(),
    );

    // 1. Parallel optimization with ordered trial ledger + DSR + PBO
    let opt = run_parallel_optimization(
        &bars,
        &OptimizationRunConfig {
            strategy_key: "martingale_fixed".into(),
            base_parameters: BTreeMap::from([
                ("multiplier".into(), serde_json::json!(1.5)),
                ("drop_step".into(), serde_json::json!(0.06)),
                ("take_profit".into(), serde_json::json!(0.08)),
                ("max_layers".into(), serde_json::json!(5)),
            ]),
            axes: vec![SearchSpaceAxis::Values {
                name: "base_bet".into(),
                values: vec![
                    serde_json::json!(500.0),
                    serde_json::json!(1000.0),
                    serde_json::json!(2000.0),
                ],
            }],
            objective: OptimizationObjective::TotalReturn,
            direction: OptimizationDirection::Maximize,
            mode: OptimizationMode::Grid,
            max_trials: None,
            random_seed: 42,
            engine_config: BacktestEngineConfig {
                initial_cash: 30_000.0,
                fee_rate: 0.001,
                buy_slippage: 0.0005,
                sell_slippage: 0.0005,
                ..BacktestEngineConfig::default()
            },
        },
    )
    .unwrap();
    assert_eq!(opt.trial_count, 3);
    assert_eq!(opt.completed_trial_count, 3);
    assert!(opt.research_validation.trial_ledger.complete);
    assert_eq!(opt.ordered_trials[0].trial_number, 1);
    assert_eq!(opt.ordered_trials[2].trial_number, 3);
    assert_eq!(opt.research_validation.deflated_sharpe.status, "estimated");
    assert_eq!(opt.research_validation.pbo.status, "estimated");

    // 2. Rolling walk-forward (single strategy -> rolling_fixed_parameter_oos; multi -> selection)
    let wf_single = run_rolling_walkforward(
        &bars,
        &WalkForwardRunConfig {
            candidates: vec![WalkForwardCandidateSpec {
                name: "Fixed Martingale".into(),
                strategy_key: "martingale_fixed".into(),
                parameters: BTreeMap::from([("base_bet".into(), serde_json::json!(1000.0))]),
            }],
            train_window_bars: 45,
            test_window_bars: 20,
            step_bars: 20,
            engine_config: BacktestEngineConfig::default(),
        },
    )
    .unwrap();
    assert_eq!(wf_single.validation_kind, "rolling_fixed_parameter_oos");
    assert_eq!(wf_single.window_count, 3);

    let wf_multi = run_rolling_walkforward(
        &bars,
        &WalkForwardRunConfig {
            candidates: vec![
                WalkForwardCandidateSpec {
                    name: "Fixed Martingale".into(),
                    strategy_key: "martingale_fixed".into(),
                    parameters: BTreeMap::new(),
                },
                WalkForwardCandidateSpec {
                    name: "Buy & Hold".into(),
                    strategy_key: "buy_and_hold".into(),
                    parameters: BTreeMap::new(),
                },
            ],
            train_window_bars: 45,
            test_window_bars: 20,
            step_bars: 20,
            engine_config: BacktestEngineConfig::default(),
        },
    )
    .unwrap();
    assert_eq!(wf_multi.validation_kind, "rolling_strategy_selection_oos");
    assert_eq!(wf_multi.strategy_summaries.len(), 2);

    // 3. WEGE3 Regra A comparative scenario
    let scenario = run_wege3_regra_a_scenario(&bars, 30_000.0, 0.13, None).unwrap();
    assert_eq!(scenario.variants.len(), 4);
    assert_eq!(scenario.benchmarks.len(), 3);

    // 4. Strategy catalog, setup plan, setup scoring, diversification, and normalized trade returns
    let catalog = build_strategy_catalog();
    assert_eq!(catalog.strategies.len(), 13);
    let plan = build_strategy_setup_plan(&StrategySetupDraft {
        strategy_id: "martingale_v1".into(),
        label: Some("Martingale BOVA11".into()),
        family: Some("position_sizing".into()),
        parameter_values: BTreeMap::from([("base_bet".into(), serde_json::json!(1000.0))]),
        universe: vec!["BOVA11".into()],
        timeframe: Some("daily".into()),
        setup_notes: vec![],
    });
    assert_eq!(plan.readiness, "ready_to_review");

    let scores = build_strategy_setup_scores(&[
        SetupRunInput {
            strategy_id: "martingale_v1".into(),
            label: Some("Martingale".into()),
            total_return: Some(0.18),
            max_drawdown: Some(-0.12),
            trade_count: Some(15),
            route_hint: Some("/backtest".into()),
            run_id: Some("run_1".into()),
            pairs_backtest_id: None,
            ran_at: Some("2025-01-02T00:00:00Z".into()),
        },
        SetupRunInput {
            strategy_id: "pairs_cointegration".into(),
            label: Some("Pairs B3".into()),
            total_return: Some(0.12),
            max_drawdown: Some(-0.05),
            trade_count: Some(24),
            route_hint: Some("/pairs/backtests".into()),
            run_id: None,
            pairs_backtest_id: Some("pairs_1".into()),
            ran_at: Some("2025-01-03T00:00:00Z".into()),
        },
    ]);
    assert_eq!(scores.len(), 2);
    let div = calculate_strategy_diversification_metrics(&scores).unwrap();
    assert_eq!(div.strategy_count, 2);

    let mut engine = BacktestEngine::new(BacktestEngineConfig::default()).unwrap();
    let mut strat = MartingaleFixedStrategy {
        base_bet: 1000.0,
        multiplier: 1.5,
        drop_step: 0.06,
        take_profit: 0.08,
        max_layers: 5,
        ..MartingaleFixedStrategy::default()
    };
    let res = engine.run(&bars, &mut strat);
    let norm_rets = extract_normalized_trade_returns(&res.equity, &res.trades, 30_000.0);
    assert!(!norm_rets.is_empty());
}

#[test]
fn golden_pairs_b3_parity() {
    let golden = load_golden("pairs_b3.json");
    let stats = &golden["statistics"];
    let to_vec = |v: &Value| -> Vec<f64> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect()
    };

    // 1. OLS, ADF, Engle-Granger & Stability
    let x = to_vec(&stats["inputs"]["x"]);
    let y = to_vec(&stats["inputs"]["y"]);
    let ols = fit_ols(&y, &x);
    assert_close(ols.beta, stats["ols"]["beta"].as_f64().unwrap(), 1e-8, "pairs.ols.beta");
    assert_close(
        ols.intercept,
        stats["ols"]["intercept"].as_f64().unwrap(),
        1e-8,
        "pairs.ols.intercept",
    );

    let coint = analyze_cointegration(&y, &x);
    let gc = &stats["cointegration"];
    assert_close(
        coint.coint_t_stat,
        gc["coint_t_stat"].as_f64().unwrap(),
        1e-5,
        "pairs.coint_t_stat",
    );
    assert_close(
        coint.coint_pvalue,
        gc["coint_pvalue"].as_f64().unwrap(),
        1e-6,
        "pairs.coint_pvalue",
    );
    assert_close(
        coint.adf_stat,
        gc["adf_stat"].as_f64().unwrap(),
        1e-5,
        "pairs.adf_stat",
    );
    assert_close(
        coint.half_life,
        gc["half_life"].as_f64().unwrap(),
        1e-6,
        "pairs.half_life",
    );

    let stab = estimate_pair_stability(&y, &x, 0.20, 1.0, 80.0);
    assert_eq!(
        stab.window_count,
        stats["stability"]["window_count"].as_u64().unwrap() as usize
    );
    assert_close(
        stab.stability_score,
        stats["stability"]["stability_score"].as_f64().unwrap(),
        1e-6,
        "pairs.stability_score",
    );

    // 2. Split adjustment & short borrow proxy
    let mut bdates = Vec::new();
    let mut cur = NaiveDate::from_ymd_opt(2021, 1, 1).unwrap();
    while bdates.len() < 3 {
        if !matches!(cur.weekday(), Weekday::Sat | Weekday::Sun) {
            bdates.push(cur);
        }
        cur += Duration::days(1);
    }
    let split_bars = vec![
        OhlcvBar {
            date: bdates[0],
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
            date: bdates[1],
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
            date: bdates[2],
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
    let adjusted = apply_split_adjustment(&split_bars);
    let exp_close_sa = to_vec(&stats["split_adjustment"]["close_sa"]);
    for i in 0..3 {
        assert_close(adjusted[i].close_sa, exp_close_sa[i], 1e-8, "pairs.close_sa");
    }

    let liquid_close: Vec<f64> = (0..120).map(|i| 20.0 + (2.0 * i as f64 / 119.0)).collect();
    let liquid = estimate_short_borrow_profile(
        &liquid_close,
        &vec![25_000_000.0; 120],
        ShortBorrowParams {
            min_median_notional_brl: 1_000_000.0,
            min_price: 1.0,
            base_rate_annual: 0.03,
            max_rate_annual: 0.12,
            min_short_score: 0.35,
            ..ShortBorrowParams::default()
        },
    );
    assert_eq!(
        liquid.short_eligible,
        stats["short_borrow_profiles"]["liquid"]["short_eligible"]
            .as_bool()
            .unwrap()
    );

    // 3. Screener orientation + equal_notional & risk_parity backtests
    let aaa1 = to_vec(&golden["backtest_inputs"]["AAA1_close"]);
    let bbb1 = to_vec(&golden["backtest_inputs"]["BBB1_close"]);
    let (orientation, orient_res) = evaluate_pair_orientations(&aaa1, &bbb1);
    assert_eq!(
        orientation.as_str(),
        golden["screener_orientation"]["orientation"]
            .as_str()
            .unwrap()
    );
    assert_close(
        orient_res.beta,
        golden["screener_orientation"]["beta"].as_f64().unwrap(),
        1e-6,
        "pairs.orient.beta",
    );

    let mut bt_dates = Vec::with_capacity(aaa1.len());
    let mut d = NaiveDate::from_ymd_opt(2021, 1, 1).unwrap();
    while bt_dates.len() < aaa1.len() {
        if !matches!(d.weekday(), Weekday::Sat | Weekday::Sun) {
            bt_dates.push(d);
        }
        d += Duration::days(1);
    }
    let make_bars = |closes: &[f64]| -> Vec<OhlcvBar> {
        bt_dates
            .iter()
            .zip(closes.iter())
            .map(|(&date, &c)| OhlcvBar::simple(date, c, 5_000_000.0))
            .collect()
    };

    let mut frames = HashMap::new();
    frames.insert("AAA1".to_string(), make_bars(&aaa1));
    frames.insert("BBB1".to_string(), make_bars(&bbb1));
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
        let res = bt.run(true);
        let gm = &golden["backtest_modes"][mode_name];
        assert_eq!(res.selections.len(), gm["selection_count"].as_u64().unwrap() as usize);
        assert_eq!(res.trades.len(), gm["trade_count"].as_u64().unwrap() as usize);
        assert_close(
            res.equity.last().unwrap().equity,
            gm["final_equity"].as_f64().unwrap(),
            1e-4,
            &format!("pairs.{mode_name}.final_equity"),
        );
        let total_pnl: f64 = res.trades.iter().map(|t| t.net_pnl).sum();
        assert_close(
            total_pnl,
            gm["total_net_pnl"].as_f64().unwrap(),
            1e-4,
            &format!("pairs.{mode_name}.total_net_pnl"),
        );
    }
}
