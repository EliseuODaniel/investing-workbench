//! Strategy catalog metadata, setup plan generator, multi-strategy scoring & diversification,
//! and dynamic strategy instantiation by key.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::backtest::Strategy;
use crate::error::{DomainError, DomainResult};

use super::core_strategies::{
    BreakoutStrategy, BuyAndHoldStrategy, DCAHybridStrategy, MeanReversionStrategy,
    SimpleDCAStrategy, TrendMACrossStrategy,
};
use super::grid::{AdaptiveCoreGridStrategy, LongOnlyPriceLadderStrategy};
use super::martingale::{
    MartingaleATRStrategy, MartingaleFixedStrategy, MartingaleRiskCapStrategy,
    MartingaleTrailingTPStrategy, MartingaleVolatilityStrategy,
};
use super::{StrategyCategory, StrategyDescriptor, StrategyParameterSpec};

pub const SETUP_SCORE_METHODOLOGY: &str = "score = retorno_total * 100 - abs(max_drawdown) * 50 \
    + min(trade_count, 20) * 0.25 + min(run_count, 5) * 0.5 + data_validity_score";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ScoreDimension {
    pub dimension_id: String,
    pub label: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct StrategyCatalogPayload {
    pub title: String,
    pub plain_language_summary: String,
    pub strategies: Vec<StrategyDescriptor>,
    pub score_dimensions: Vec<ScoreDimension>,
    pub radar_plan: Vec<String>,
}

pub fn build_strategy_catalog() -> StrategyCatalogPayload {
    let strategies = vec![
        StrategyDescriptor {
            strategy_id: "buy_and_hold".into(),
            display_name: "Buy & Hold".into(),
            category: StrategyCategory::BuyAndHold,
            parameters: vec![param("initial_capital", "float", serde_json::json!(30000.0), "Starting capital")],
            description: "Buys maximum position on first session open and holds until end.".into(),
        },
        StrategyDescriptor {
            strategy_id: "dca_simple".into(),
            display_name: "Simple DCA".into(),
            category: StrategyCategory::PositionSizing,
            parameters: vec![
                param("dca_amount", "float", serde_json::json!(500.0), "Fixed amount per period"),
                param("dca_frequency", "string", serde_json::json!("weekly"), "daily, weekly, or monthly"),
                param("start_immediately", "bool", serde_json::json!(true), "Buy on first bar"),
            ],
            description: "Periodic fixed-amount accumulation regardless of price.".into(),
        },
        StrategyDescriptor {
            strategy_id: "dca_hybrid".into(),
            display_name: "DCA Hybrid Martingale".into(),
            category: StrategyCategory::PositionSizing,
            parameters: vec![
                param("dca_amount", "float", serde_json::json!(500.0), "Fixed DCA amount"),
                param("dca_frequency", "string", serde_json::json!("weekly"), "DCA frequency"),
                param("max_martingale_layers", "int", serde_json::json!(3), "Max Martingale layers"),
            ],
            description: "Combines periodic DCA with bounded Martingale dip layers.".into(),
        },
        StrategyDescriptor {
            strategy_id: "martingale_fixed".into(),
            display_name: "Fixed Martingale".into(),
            category: StrategyCategory::PositionSizing,
            parameters: vec![
                param("base_bet", "float", serde_json::json!(500.0), "Initial layer bet"),
                param("multiplier", "float", serde_json::json!(2.0), "Layer size multiplier"),
                param("drop_step", "float", serde_json::json!(0.10), "Drop fraction for next layer"),
                param("take_profit", "float", serde_json::json!(0.15), "LIFO take profit fraction"),
                param("max_layers", "int", serde_json::json!(10), "Maximum concurrent layers"),
            ],
            description: "Classic fixed-parameter Martingale with LIFO layer exits.".into(),
        },
        StrategyDescriptor {
            strategy_id: "martingale_vol_adj".into(),
            display_name: "Volatility-Adjusted Martingale".into(),
            category: StrategyCategory::Volatility,
            parameters: vec![
                param("base_bet", "float", serde_json::json!(500.0), "Initial layer bet"),
                param("volatility_period", "int", serde_json::json!(20), "Rolling return vol window"),
                param("vol_multiplier", "float", serde_json::json!(1.0), "Volatility scaling multiplier"),
            ],
            description: "Adapts drop step, take profit, and bet sizing to realized volatility.".into(),
        },
        StrategyDescriptor {
            strategy_id: "martingale_trailing_tp".into(),
            display_name: "Trailing TP Martingale".into(),
            category: StrategyCategory::PositionSizing,
            parameters: vec![
                param("base_bet", "float", serde_json::json!(500.0), "Initial layer bet"),
                param("take_profit", "float", serde_json::json!(0.15), "Activation threshold"),
                param("trailing_percent", "float", serde_json::json!(0.05), "Trailing stop pullback"),
            ],
            description: "Martingale entries with per-layer trailing take-profit stops.".into(),
        },
        StrategyDescriptor {
            strategy_id: "martingale_risk_cap".into(),
            display_name: "Risk Cap Martingale".into(),
            category: StrategyCategory::PositionSizing,
            parameters: vec![
                param("max_position_pct", "float", serde_json::json!(0.8), "Max portfolio exposure fraction"),
                param("max_total_exposure", "float", serde_json::json!(10000.0), "Max notional exposure"),
                param("stop_loss_pct", "float", serde_json::json!(0.30), "Emergency stop loss fraction"),
            ],
            description: "Martingale with exposure caps, drawdown throttling, and emergency stop.".into(),
        },
        StrategyDescriptor {
            strategy_id: "martingale_atr".into(),
            display_name: "ATR Martingale".into(),
            category: StrategyCategory::Volatility,
            parameters: vec![
                param("atr_period", "int", serde_json::json!(14), "EMA ATR period"),
                param("atr_multiplier", "float", serde_json::json!(2.0), "ATR step multiplier"),
            ],
            description: "Dynamic drop steps and volatility-throttled sizing driven by ATR.".into(),
        },
        StrategyDescriptor {
            strategy_id: "trend_ma_cross".into(),
            display_name: "Trend MA Cross".into(),
            category: StrategyCategory::TrendFollowing,
            parameters: vec![
                param("short_ma_period", "int", serde_json::json!(10), "Short SMA window"),
                param("long_ma_period", "int", serde_json::json!(50), "Long SMA window"),
            ],
            description: "Long-only moving average crossover with next-bar open causal fills.".into(),
        },
        StrategyDescriptor {
            strategy_id: "mean_reversion".into(),
            display_name: "Mean Reversion".into(),
            category: StrategyCategory::MeanReversion,
            parameters: vec![
                param("ma_period", "int", serde_json::json!(20), "Mean window"),
                param("entry_threshold", "float", serde_json::json!(0.05), "Entry dip below mean"),
                param("profit_target", "float", serde_json::json!(0.03), "Exit target above mean"),
            ],
            description: "Enters below SMA/Bollinger band and exits on reversion at next-bar open.".into(),
        },
        StrategyDescriptor {
            strategy_id: "breakout".into(),
            display_name: "Breakout".into(),
            category: StrategyCategory::TrendFollowing,
            parameters: vec![
                param("lookback_period", "int", serde_json::json!(20), "N-day resistance lookback"),
                param("trailing_stop_pct", "float", serde_json::json!(0.05), "Trailing stop fraction"),
            ],
            description: "Enters on N-day resistance breakout and manages exits via trailing stop.".into(),
        },
        StrategyDescriptor {
            strategy_id: "regra_a_grid".into(),
            display_name: "Regra A Grid".into(),
            category: StrategyCategory::PositionSizing,
            parameters: vec![
                param("initial_investment", "float", serde_json::json!(10000.0), "Initial allocation"),
                param("base_order_notional", "float", serde_json::json!(1000.0), "Order notional"),
                param("buy_grid_step", "float", serde_json::json!(1.0), "Absolute price step"),
            ],
            description: "Long-only absolute price ladder grid strategy (Regra A).".into(),
        },
        StrategyDescriptor {
            strategy_id: "adaptive_core_grid".into(),
            display_name: "Adaptive Core Grid".into(),
            category: StrategyCategory::Volatility,
            parameters: vec![
                param("core_notional", "float", serde_json::json!(10000.0), "Permanent core position"),
                param("order_notional", "float", serde_json::json!(1000.0), "Tactical grid order"),
                param("min_step", "float", serde_json::json!(1.0), "Minimum ATR step"),
                param("atr_period", "int", serde_json::json!(14), "ATR lookback"),
            ],
            description: "Permanent core position plus ATR-adaptive tactical inventory grid.".into(),
        },
    ];

    StrategyCatalogPayload {
        title: "Catalogo de estrategias".into(),
        plain_language_summary: "Camada inicial para explicar familias de backtest, parametros \
            esperados e como o score deve ser lido antes de criar um radar de setups."
            .into(),
        strategies,
        score_dimensions: vec![
            ScoreDimension {
                dimension_id: "expected_value".into(),
                label: "EV por trade".into(),
                description: "Quanto cada trade agregou em media depois de custos modelados.".into(),
            },
            ScoreDimension {
                dimension_id: "drawdown".into(),
                label: "Drawdown".into(),
                description: "Maior perda de pico a vale durante o teste.".into(),
            },
            ScoreDimension {
                dimension_id: "robustness".into(),
                label: "Robustez".into(),
                description: "Consistencia por janelas, parametros e numero de trades.".into(),
            },
            ScoreDimension {
                dimension_id: "execution_quality".into(),
                label: "Qualidade de execucao".into(),
                description: "Custos, slippage, liquidez e preenchimento parcial.".into(),
            },
        ],
        radar_plan: vec![
            "Salvar favoritos locais de estrategias e parametros.".into(),
            "Rankear backtests por score explicavel, nao por retorno isolado.".into(),
            "Mostrar validade do resultado e dados/cache usados em cada simulacao.".into(),
        ],
    }
}

fn param(
    name: &str,
    kind: &str,
    default_value: serde_json::Value,
    description: &str,
) -> StrategyParameterSpec {
    StrategyParameterSpec {
        name: name.into(),
        kind: kind.into(),
        default_value,
        description: description.into(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct StrategySetupDraft {
    pub strategy_id: String,
    pub label: Option<String>,
    pub family: Option<String>,
    #[serde(default)]
    pub parameter_values: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub universe: Vec<String>,
    pub timeframe: Option<String>,
    #[serde(default)]
    pub setup_notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct StrategySetupPlan {
    pub plan_id: String,
    pub strategy_id: String,
    pub label: String,
    pub family: String,
    pub timeframe: String,
    pub route_hint: String,
    pub readiness: String,
    pub run_request: BTreeMap<String, serde_json::Value>,
    pub assumptions: Vec<String>,
    pub warnings: Vec<String>,
    pub setup_notes: Vec<String>,
    pub next_actions: Vec<String>,
}

pub fn build_strategy_setup_plan(draft: &StrategySetupDraft) -> StrategySetupPlan {
    let strategy_id = draft.strategy_id.trim().to_string();
    let label = draft
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(if strategy_id.is_empty() {
            "Setup"
        } else {
            &strategy_id
        })
        .to_string();
    let family = draft.family.clone().unwrap_or_else(|| "strategy".into());
    let timeframe = draft.timeframe.clone().unwrap_or_else(|| "daily".into());
    let universe: Vec<String> = draft
        .universe
        .iter()
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty())
        .collect();

    let mut warnings = Vec::new();
    let (route_hint, mut run_request) = if strategy_id == "pairs_cointegration" {
        warnings.push(
            "Antes de executar, confirme aluguel, liquidez, custos e elegibilidade de short."
                .into(),
        );
        let mut req = BTreeMap::new();
        req.insert("preset_id".into(), serde_json::json!("custom"));
        req.insert("tickers".into(), serde_json::json!(universe));
        req.insert(
            "formation_window".into(),
            draft
                .parameter_values
                .get("formation_window")
                .cloned()
                .unwrap_or_else(|| serde_json::json!(252)),
        );
        req.insert(
            "entry_zscore".into(),
            draft
                .parameter_values
                .get("entry_zscore")
                .cloned()
                .unwrap_or_else(|| serde_json::json!(2.0)),
        );
        req.insert(
            "exit_zscore".into(),
            draft
                .parameter_values
                .get("exit_zscore")
                .cloned()
                .unwrap_or_else(|| serde_json::json!(0.5)),
        );
        req.insert("force_download".into(), serde_json::json!(false));
        ("/pairs/backtests".to_string(), req)
    } else {
        let mut req = BTreeMap::new();
        let config_path = match strategy_id.as_str() {
            "buy_and_hold" => "configs/test.yaml",
            _ => "configs/martingale.yaml",
        };
        let strategy_name = match strategy_id.as_str() {
            "martingale_v1" => "Fixed Martingale",
            "buy_and_hold" => "Buy & Hold",
            other => other,
        };
        req.insert("config_path".into(), serde_json::json!(config_path));
        req.insert("strategies".into(), serde_json::json!([strategy_name]));
        req.insert("include_selic_benchmark".into(), serde_json::json!(true));
        req.insert("include_buy_hold_benchmark".into(), serde_json::json!(true));
        req.insert("force_download".into(), serde_json::json!(false));
        for (k, v) in &draft.parameter_values {
            req.insert(k.clone(), v.clone());
        }
        if let Some(first) = universe.first() {
            req.insert("data_source".into(), serde_json::json!(first));
        }
        ("/backtest".to_string(), req)
    };

    if universe.is_empty() {
        warnings.push("Defina um universo ou ativo antes de tratar o plano como executavel.".into());
    }
    if draft.parameter_values.is_empty() {
        warnings.push("Revise parametros do setup antes de executar.".into());
    }

    let readiness = if !universe.is_empty() && !draft.parameter_values.is_empty() {
        "ready_to_review"
    } else {
        "needs_inputs"
    };

    StrategySetupPlan {
        plan_id: format!(
            "strategy_setup_plan_{}",
            if strategy_id.is_empty() {
                "draft"
            } else {
                &strategy_id
            }
        ),
        strategy_id,
        label,
        family,
        timeframe,
        route_hint,
        readiness: readiness.into(),
        run_request: std::mem::take(&mut run_request),
        assumptions: vec![
            "Plano gerado a partir do rascunho salvo no radar de setups.".into(),
            "A execucao real ainda deve validar dados, custos, liquidez e janela.".into(),
            "O plano nao e recomendacao; e uma preparacao auditavel para backtest.".into(),
        ],
        warnings,
        setup_notes: draft.setup_notes.clone(),
        next_actions: vec![
            "Conferir janela de datas e fonte de dados.".into(),
            "Executar o backtest pela rota indicada.".into(),
            "Comparar resultado contra benchmark simples e score de robustez.".into(),
        ],
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SetupRunInput {
    pub strategy_id: String,
    pub label: Option<String>,
    pub total_return: Option<f64>,
    pub max_drawdown: Option<f64>,
    pub trade_count: Option<usize>,
    pub route_hint: Option<String>,
    pub run_id: Option<String>,
    pub pairs_backtest_id: Option<String>,
    pub ran_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct StrategySetupScore {
    pub strategy_id: String,
    pub label: String,
    pub score: f64,
    pub total_return: f64,
    pub max_drawdown: f64,
    pub trade_count: usize,
    pub run_count: usize,
    pub route_hint: String,
    pub run_id: Option<String>,
    pub pairs_backtest_id: Option<String>,
    pub return_score: f64,
    pub drawdown_penalty: f64,
    pub execution_score: f64,
    pub robustness_score: f64,
    pub data_validity_score: f64,
    pub ran_at: String,
    pub methodology: String,
}

pub fn score_setup_data_validity(item: &SetupRunInput) -> f64 {
    let mut score = 0.0;
    if item
        .run_id
        .as_deref()
        .is_some_and(|s| !s.is_empty())
        || item
            .pairs_backtest_id
            .as_deref()
            .is_some_and(|s| !s.is_empty())
    {
        score += 1.0;
    }
    if item.total_return.is_some() && item.max_drawdown.is_some() {
        score += 0.75;
    }
    if matches!(
        item.route_hint.as_deref(),
        Some("/backtest") | Some("/pairs/backtests")
    ) {
        score += 0.25;
    }
    score
}

pub fn build_strategy_setup_scores(setup_runs: &[SetupRunInput]) -> Vec<StrategySetupScore> {
    let mut latest_by_strategy: BTreeMap<String, &SetupRunInput> = BTreeMap::new();
    let mut valid_counts: BTreeMap<String, usize> = BTreeMap::new();

    for item in setup_runs {
        if item.strategy_id.is_empty() {
            continue;
        }
        if item.total_return.is_some() && item.max_drawdown.is_some() {
            *valid_counts.entry(item.strategy_id.clone()).or_insert(0) += 1;
        }
        let replace = match latest_by_strategy.get(&item.strategy_id) {
            None => true,
            Some(current) => {
                item.ran_at.as_deref().unwrap_or("") > current.ran_at.as_deref().unwrap_or("")
            }
        };
        if replace {
            latest_by_strategy.insert(item.strategy_id.clone(), item);
        }
    }

    let mut rows = Vec::new();
    for (strategy_id, item) in latest_by_strategy {
        let (Some(total_return), Some(max_drawdown)) = (item.total_return, item.max_drawdown)
        else {
            continue;
        };
        let trade_count = item.trade_count.unwrap_or(0);
        let return_score = total_return * 100.0;
        let drawdown_penalty = max_drawdown.abs() * 50.0;
        let execution_score = (trade_count.min(20) as f64) * 0.25;
        let run_count = valid_counts.get(&strategy_id).copied().unwrap_or(0);
        let robustness_score = (run_count.min(5) as f64) * 0.5;
        let data_validity_score = score_setup_data_validity(item);
        let score = return_score - drawdown_penalty + execution_score + robustness_score
            + data_validity_score;

        rows.push(StrategySetupScore {
            label: item
                .label
                .clone()
                .unwrap_or_else(|| strategy_id.clone()),
            strategy_id,
            score,
            total_return,
            max_drawdown,
            trade_count,
            run_count,
            route_hint: item
                .route_hint
                .clone()
                .unwrap_or_else(|| "/backtest".into()),
            run_id: item.run_id.clone(),
            pairs_backtest_id: item.pairs_backtest_id.clone(),
            return_score,
            drawdown_penalty,
            execution_score,
            robustness_score,
            data_validity_score,
            ran_at: item.ran_at.clone().unwrap_or_default(),
            methodology: SETUP_SCORE_METHODOLOGY.into(),
        });
    }

    rows.sort_by(|a, b| b.score.total_cmp(&a.score));
    rows
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct StrategyDiversificationMetrics {
    pub strategy_count: usize,
    pub diversification_score: f64,
    pub average_return: f64,
    pub worst_drawdown: f64,
    pub estimated_blended_drawdown: f64,
    pub interpretation: String,
}

pub fn calculate_strategy_diversification_metrics(
    scores: &[StrategySetupScore],
) -> Option<StrategyDiversificationMetrics> {
    if scores.len() < 2 {
        return None;
    }
    let top = &scores[..scores.len().min(4)];
    let routes: BTreeSet<&str> = top.iter().map(|s| s.route_hint.as_str()).collect();
    let route_variety_bonus = ((routes.len() as f64) * 0.25).min(0.5);
    let avg_return = top.iter().map(|s| s.total_return).sum::<f64>() / top.len() as f64;
    let worst_dd = top
        .iter()
        .map(|s| s.max_drawdown)
        .fold(f64::INFINITY, f64::min);
    let avg_dd = top.iter().map(|s| s.max_drawdown).sum::<f64>() / top.len() as f64;
    let blended_dd = (avg_dd * 0.85 * 10_000.0).round() / 10_000.0;
    let raw_div = (0.5 + route_variety_bonus + ((top.len() as f64) * 0.1).min(0.3)) * 100.0;
    let div_score = ((raw_div * 10.0).round() / 10.0).clamp(10.0, 100.0);

    Some(StrategyDiversificationMetrics {
        strategy_count: top.len(),
        diversification_score: div_score,
        average_return: (avg_return * 10_000.0).round() / 10_000.0,
        worst_drawdown: (worst_dd * 10_000.0).round() / 10_000.0,
        estimated_blended_drawdown: blended_dd,
        interpretation: format!(
            "Combinar os {} principais setups executados diversifica riscos operacionais \
             e reduz o drawdown maximo estimado para {:.1}%.",
            top.len(),
            blended_dd * 100.0
        ),
    })
}

/// Instantiate any of the 13 strategies by key and optional JSON parameter overrides.
pub fn build_strategy_by_key(
    key: &str,
    params: &BTreeMap<String, serde_json::Value>,
) -> DomainResult<Box<dyn Strategy + Send>> {
    let get_f64 = |name: &str, default: f64| -> f64 {
        params
            .get(name)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(default)
    };
    let get_usize = |name: &str, default: usize| -> usize {
        params
            .get(name)
            .and_then(serde_json::Value::as_u64)
            .map(|v| v as usize)
            .unwrap_or(default)
    };
    let get_bool = |name: &str, default: bool| -> bool {
        params
            .get(name)
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(default)
    };
    let get_str = |name: &str, default: &str| -> String {
        params
            .get(name)
            .and_then(serde_json::Value::as_str)
            .unwrap_or(default)
            .to_string()
    };

    match key {
        "buy_and_hold" | "Buy & Hold" => Ok(Box::new(BuyAndHoldStrategy::new(get_f64(
            "initial_capital",
            30_000.0,
        )))),
        "dca_simple" | "Simple DCA" => Ok(Box::new(SimpleDCAStrategy::new(
            get_f64("initial_capital", 30_000.0),
            get_f64("dca_amount", 500.0),
            get_str("dca_frequency", "weekly"),
            get_bool("start_immediately", true),
        ))),
        "dca_hybrid" | "DCA Hybrid Martingale" => {
            let mut s = DCAHybridStrategy::default();
            s.dca_amount = get_f64("dca_amount", 500.0);
            s.dca_frequency = get_str("dca_frequency", "weekly");
            s.max_layers = get_usize("max_martingale_layers", 3);
            s.dca_trigger_threshold = get_f64("dca_trigger_threshold", 0.05);
            s.moving_average_period = get_usize("moving_average_period", 50);
            s.base_bet = get_f64("base_bet", 500.0);
            s.multiplier = get_f64("multiplier", 2.0);
            s.drop_step = get_f64("drop_step", 0.10);
            s.take_profit = get_f64("take_profit", 0.15);
            s.slippage = get_f64("slippage", 0.0005);
            Ok(Box::new(s))
        }
        "trend_ma_cross" | "Trend MA Cross" => Ok(Box::new(TrendMACrossStrategy::new(
            get_f64("initial_capital", 30_000.0),
            get_usize("short_ma_period", 10),
            get_usize("long_ma_period", 50),
            get_f64("position_size_pct", 1.0),
            get_f64("min_cash_reserve", 1000.0),
        ))),
        "mean_reversion" | "Mean Reversion" => Ok(Box::new(MeanReversionStrategy::new(
            get_f64("initial_capital", 30_000.0),
            get_usize("ma_period", 20),
            get_bool("use_bollinger", false),
            get_f64("bb_std_dev", 2.0),
            get_f64("entry_threshold", 0.05),
            get_f64("profit_target", 0.03),
            get_f64("position_size_pct", 0.3),
            get_f64("min_cash_reserve", 1000.0),
            get_usize("max_positions", 3),
            get_f64("slippage", 0.0005),
        ))),
        "breakout" | "Breakout" => Ok(Box::new(BreakoutStrategy::new(
            get_f64("initial_capital", 30_000.0),
            get_usize("lookback_period", 20),
            get_f64("breakout_threshold", 0.001),
            get_f64("trailing_stop_pct", 0.05),
            get_f64("position_size_pct", 0.5),
            get_f64("min_cash_reserve", 1000.0),
            get_usize("max_positions", 1),
            get_f64("slippage", 0.0005),
        ))),
        "martingale_fixed" | "Fixed Martingale" | "Simple Martingale" => {
            Ok(Box::new(MartingaleFixedStrategy {
                base_bet: get_f64("base_bet", 500.0),
                multiplier: get_f64("multiplier", 2.0),
                drop_step: get_f64("drop_step", 0.10),
                take_profit: get_f64("take_profit", 0.15),
                max_layers: get_usize("max_layers", 10),
                slippage: get_f64("slippage", 0.0005),
                last_buy_price: None,
            }))
        }
        "martingale_atr" | "ATR Martingale" => {
            let mut s = MartingaleATRStrategy::default();
            s.base_bet = get_f64("base_bet", 500.0);
            s.multiplier = get_f64("multiplier", 2.0);
            s.drop_step = get_f64("drop_step", 0.10);
            s.take_profit = get_f64("take_profit", 0.15);
            s.max_layers = get_usize("max_layers", 10);
            s.atr_period = get_usize("atr_period", 14);
            s.atr_multiplier = get_f64("atr_multiplier", 2.0);
            s.min_drop_step = get_f64("min_drop_step", 0.05);
            s.max_drop_step = get_f64("max_drop_step", 0.25);
            s.slippage = get_f64("slippage", 0.0005);
            Ok(Box::new(s))
        }
        "martingale_vol_adj" | "Volatility-Adjusted Martingale" => {
            let mut s = MartingaleVolatilityStrategy::default();
            s.base_bet = get_f64("base_bet", 500.0);
            s.multiplier = get_f64("multiplier", 2.0);
            s.drop_step = get_f64("drop_step", 0.10);
            s.take_profit = get_f64("take_profit", 0.15);
            s.max_layers = get_usize("max_layers", 10);
            s.volatility_period = get_usize("volatility_period", 20);
            s.vol_multiplier = get_f64("vol_multiplier", 1.0);
            s.atr_period = get_usize("atr_period", 14);
            s.slippage = get_f64("slippage", 0.0005);
            Ok(Box::new(s))
        }
        "martingale_trailing_tp" | "Trailing TP Martingale" => {
            let mut s = MartingaleTrailingTPStrategy::default();
            s.base_bet = get_f64("base_bet", 500.0);
            s.multiplier = get_f64("multiplier", 2.0);
            s.drop_step = get_f64("drop_step", 0.10);
            s.take_profit = get_f64("take_profit", 0.15);
            s.max_layers = get_usize("max_layers", 10);
            s.trailing_percent = get_f64("trailing_percent", 0.05);
            s.slippage = get_f64("slippage", 0.0005);
            Ok(Box::new(s))
        }
        "martingale_risk_cap" | "Risk Cap Martingale" => {
            let mut s = MartingaleRiskCapStrategy::default();
            s.base_bet = get_f64("base_bet", 500.0);
            s.multiplier = get_f64("multiplier", 2.0);
            s.drop_step = get_f64("drop_step", 0.10);
            s.take_profit = get_f64("take_profit", 0.15);
            s.max_layers = get_usize("max_layers", 10);
            s.max_position_pct = get_f64("max_position_pct", 0.8);
            s.max_total_exposure = get_f64("max_total_exposure", 10_000.0);
            s.stop_loss_pct = get_f64("stop_loss_pct", 0.30);
            s.drawdown_threshold = get_f64("drawdown_threshold", 0.25);
            s.position_size_reduction = get_f64("position_size_reduction", 0.5);
            s.emergency_stop = get_bool("emergency_stop", true);
            s.slippage = get_f64("slippage", 0.0005);
            Ok(Box::new(s))
        }
        "adaptive_core_grid" | "Adaptive Core Grid" => Ok(Box::new(AdaptiveCoreGridStrategy::new(
            get_f64("core_notional", 10_000.0),
            get_f64("order_notional", 1000.0),
            get_f64("min_step", 1.0),
            get_usize("atr_period", 14),
            get_f64("atr_multiplier", 1.0),
            get_f64("max_tactical_notional", 15_000.0),
            get_str("initial_execution_price", "open"),
        ))),
        "regra_a_grid" | "Regra A Grid" => {
            let buy_step = get_f64("buy_grid_step", get_f64("grid_step", 1.0));
            let base_notional = get_f64("base_order_notional", get_f64("order_notional", 1000.0));
            let mut s = LongOnlyPriceLadderStrategy::new(
                get_str("name", "Regra A Grid"),
                get_f64("initial_investment", 10_000.0),
                base_notional,
                buy_step,
            );
            s.sell_grid_step = get_f64("sell_grid_step", buy_step);
            s.buy_size_mode = get_str("buy_size_mode", "fixed");
            s.buy_multiplier = get_f64("buy_multiplier", 1.0);
            s.max_buy_notional = params.get("max_buy_notional").and_then(serde_json::Value::as_f64);
            s.sell_notional = get_f64("sell_notional", base_notional);
            s.cash_reserve = get_f64("cash_reserve", 0.0);
            Ok(Box::new(s))
        }
        other => Err(DomainError::NotFound(format!("Unknown strategy key '{other}'"))),
    }
}
