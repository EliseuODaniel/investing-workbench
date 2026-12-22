use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::error::{DomainError, DomainResult};
use crate::portfolio::PortfolioComponent;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AllocationObjective {
    MaxSharpe,
    MinVariance,
    RiskParity,
    EqualWeight,
    TargetReturn,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AllocationConstraint {
    pub asset_id: String,
    pub min_weight: f64,
    pub max_weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AllocationWorkspaceSpec {
    pub workspace_id: String,
    pub name: String,
    pub asset_ids: Vec<String>,
    pub objective: AllocationObjective,
    pub constraints: Vec<AllocationConstraint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AllocationResult {
    pub workspace_id: String,
    pub objective: AllocationObjective,
    pub weights: Vec<PortfolioComponent>,
    pub expected_return_pct: f64,
    pub expected_volatility_pct: f64,
    pub expected_sharpe: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RebalanceActionType {
    Buy,
    Sell,
    Hold,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct HoldingPosition {
    pub asset: String,
    pub quantity: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TargetAllocation {
    pub asset: String,
    pub target_weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RebalancePlanRequest {
    pub cash: f64,
    pub holdings: Vec<HoldingPosition>,
    pub prices: BTreeMap<String, f64>,
    pub targets: Vec<TargetAllocation>,
    #[serde(default)]
    pub reserve_cash: f64,
    #[serde(default = "default_weight_tolerance")]
    pub weight_tolerance: f64,
    #[serde(default)]
    pub min_trade_notional: f64,
}

fn default_weight_tolerance() -> f64 {
    0.01
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RebalanceAction {
    pub asset: String,
    pub action: RebalanceActionType,
    pub price: f64,
    pub current_quantity: f64,
    pub current_value: f64,
    pub current_weight: f64,
    pub target_quantity: f64,
    pub target_value: f64,
    pub target_weight: f64,
    pub quantity_delta: f64,
    pub notional_delta: f64,
    pub drift_weight: f64,
    pub projected_quantity: f64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RebalancePlan {
    pub total_equity: f64,
    pub current_cash: f64,
    pub target_cash: f64,
    pub projected_cash: f64,
    pub current_cash_weight: f64,
    pub target_cash_weight: f64,
    pub turnover_notional: f64,
    pub turnover_ratio: f64,
    pub cash_gap_to_target: f64,
    pub max_abs_drift_weight: f64,
    pub needs_rebalance: bool,
    pub actions: Vec<RebalanceAction>,
    pub warnings: Vec<String>,
}

/// Build a portfolio allocation rebalance plan from current holdings, prices, and target weights.
pub fn build_rebalance_plan(request: &RebalancePlanRequest) -> DomainResult<RebalancePlan> {
    validate_request(request)?;

    let holdings_by_asset: HashMap<&str, &HoldingPosition> = request
        .holdings
        .iter()
        .map(|h| (h.asset.as_str(), h))
        .collect();
    let target_weights: HashMap<&str, f64> = request
        .targets
        .iter()
        .map(|t| (t.asset.as_str(), t.target_weight))
        .collect();

    let mut asset_universe: BTreeSet<&str> = BTreeSet::new();
    for asset in holdings_by_asset.keys() {
        asset_universe.insert(*asset);
    }
    for asset in target_weights.keys() {
        asset_universe.insert(*asset);
    }

    let mut current_values: HashMap<&str, f64> = HashMap::new();
    for (asset, holding) in &holdings_by_asset {
        let price = request.prices[*asset];
        current_values.insert(*asset, holding.quantity * price);
    }

    let total_equity = request.cash + current_values.values().sum::<f64>();
    if total_equity <= 0.0 {
        return Err(DomainError::InvalidInput(
            "Portfolio equity must be positive to build a rebalance plan".to_string(),
        ));
    }

    let target_weight_sum: f64 = request.targets.iter().map(|t| t.target_weight).sum();
    let target_cash = total_equity * (1.0 - target_weight_sum);
    if target_cash + 1e-9 < request.reserve_cash {
        return Err(DomainError::InvalidInput(
            "Target weights leave less cash than the requested reserve_cash floor".to_string(),
        ));
    }

    let current_cash_weight = request.cash / total_equity;
    let target_cash_weight = target_cash / total_equity;
    let mut max_abs_drift_weight = 0.0_f64;
    let mut warnings: Vec<String> = Vec::new();

    let mut sell_actions: Vec<RebalanceAction> = Vec::new();
    let mut buy_actions: Vec<RebalanceAction> = Vec::new();
    let mut hold_actions: Vec<RebalanceAction> = Vec::new();

    for asset in asset_universe {
        let price = request.prices[asset];
        let current_quantity = holdings_by_asset.get(asset).map(|h| h.quantity).unwrap_or(0.0);
        let current_value = current_values.get(asset).copied().unwrap_or(0.0);
        let current_weight = current_value / total_equity;
        let target_weight = target_weights.get(asset).copied().unwrap_or(0.0);
        let target_value = target_weight * total_equity;
        let target_quantity = target_value / price;
        let notional_delta = target_value - current_value;
        let quantity_delta = notional_delta / price;
        let drift_weight = target_weight - current_weight;
        max_abs_drift_weight = max_abs_drift_weight.max(drift_weight.abs());

        let action = build_action(
            asset,
            price,
            current_quantity,
            current_value,
            current_weight,
            target_quantity,
            target_value,
            target_weight,
            quantity_delta,
            notional_delta,
            drift_weight,
            request.weight_tolerance,
            request.min_trade_notional,
        );

        match action.action {
            RebalanceActionType::Sell => sell_actions.push(action),
            RebalanceActionType::Buy => buy_actions.push(action),
            RebalanceActionType::Hold => hold_actions.push(action),
        }

        if current_quantity > 0.0 && target_weight == 0.0 {
            warnings.push(format!(
                "Asset '{asset}' is held today but has no target weight; the plan exits it."
            ));
        }
    }

    let mut projected_cash = request.cash;
    let mut executed_actions: Vec<RebalanceAction> = Vec::new();

    sell_actions.sort_by(|a, b| {
        b.notional_delta
            .abs()
            .total_cmp(&a.notional_delta.abs())
    });
    for action in sell_actions {
        projected_cash -= action.notional_delta;
        executed_actions.push(action);
    }

    buy_actions.sort_by(|a, b| {
        b.notional_delta
            .abs()
            .total_cmp(&a.notional_delta.abs())
    });
    for action in buy_actions {
        let buy_notional = action.notional_delta;
        if projected_cash - buy_notional + 1e-9 < request.reserve_cash {
            let asset_name = action.asset.clone();
            hold_actions.push(to_hold_action(
                action,
                "Insufficient cash after applying reserve_cash",
            ));
            warnings.push(format!(
                "Skipped buy for '{asset_name}' because it would breach reserve_cash."
            ));
            continue;
        }
        projected_cash -= buy_notional;
        executed_actions.push(action);
    }

    executed_actions.sort_by(|a, b| {
        let a_ord = if a.action == RebalanceActionType::Sell {
            0
        } else {
            1
        };
        let b_ord = if b.action == RebalanceActionType::Sell {
            0
        } else {
            1
        };
        a_ord.cmp(&b_ord).then_with(|| a.asset.cmp(&b.asset))
    });
    hold_actions.sort_by(|a, b| a.asset.cmp(&b.asset));

    let turnover_notional: f64 = executed_actions
        .iter()
        .map(|a| a.notional_delta.abs())
        .sum();
    let needs_rebalance = !executed_actions.is_empty();

    let mut all_actions = executed_actions;
    all_actions.extend(hold_actions);

    if target_cash_weight > current_cash_weight + request.weight_tolerance {
        warnings.push(
            "Target allocation increases cash weight; the portfolio is moving more defensive."
                .to_string(),
        );
    } else if target_cash_weight + request.weight_tolerance < current_cash_weight {
        warnings.push(
            "Target allocation deploys more cash into risk assets; confirm position sizing."
                .to_string(),
        );
    }

    if projected_cash + 1e-9 < request.reserve_cash {
        warnings.push(
            "Projected cash remains below reserve_cash after thresholds are applied.".to_string(),
        );
    }

    Ok(RebalancePlan {
        total_equity,
        current_cash: request.cash,
        target_cash,
        projected_cash,
        current_cash_weight,
        target_cash_weight,
        turnover_notional,
        turnover_ratio: turnover_notional / total_equity,
        cash_gap_to_target: projected_cash - target_cash,
        max_abs_drift_weight,
        needs_rebalance,
        actions: all_actions,
        warnings,
    })
}

fn validate_request(request: &RebalancePlanRequest) -> DomainResult<()> {
    if request.cash < 0.0 {
        return Err(DomainError::InvalidInput("cash must be non-negative".into()));
    }
    if request.reserve_cash < 0.0 {
        return Err(DomainError::InvalidInput(
            "reserve_cash must be non-negative".into(),
        ));
    }
    if !(0.0..=1.0).contains(&request.weight_tolerance) {
        return Err(DomainError::InvalidInput(
            "weight_tolerance must be between 0 and 1".into(),
        ));
    }
    if request.min_trade_notional < 0.0 {
        return Err(DomainError::InvalidInput(
            "min_trade_notional must be non-negative".into(),
        ));
    }
    if request.targets.is_empty() {
        return Err(DomainError::InvalidInput(
            "At least one target allocation is required".into(),
        ));
    }

    validate_unique_assets(
        request.holdings.iter().map(|h| h.asset.as_str()),
        "holdings",
    )?;
    validate_unique_assets(request.targets.iter().map(|t| t.asset.as_str()), "targets")?;

    for holding in &request.holdings {
        if holding.quantity < 0.0 {
            return Err(DomainError::InvalidInput(format!(
                "Holding quantity must be non-negative for asset '{}'",
                holding.asset
            )));
        }
    }
    for target in &request.targets {
        if !(0.0..=1.0).contains(&target.target_weight) {
            return Err(DomainError::InvalidInput(format!(
                "target_weight must be between 0 and 1 for asset '{}'",
                target.asset
            )));
        }
    }
    let target_weight_sum: f64 = request.targets.iter().map(|t| t.target_weight).sum();
    if target_weight_sum > 1.0 + 1e-9 {
        return Err(DomainError::InvalidInput(
            "Target weights must sum to at most 1.0".into(),
        ));
    }

    let mut required_assets: BTreeSet<&str> = BTreeSet::new();
    for h in &request.holdings {
        required_assets.insert(h.asset.as_str());
    }
    for t in &request.targets {
        required_assets.insert(t.asset.as_str());
    }

    let missing: Vec<&str> = required_assets
        .iter()
        .copied()
        .filter(|a| !request.prices.contains_key(*a))
        .collect();
    if !missing.is_empty() {
        return Err(DomainError::InvalidInput(format!(
            "Missing prices for assets: {}",
            missing.join(", ")
        )));
    }

    let invalid: Vec<&str> = required_assets
        .iter()
        .copied()
        .filter(|a| request.prices[*a] <= 0.0)
        .collect();
    if !invalid.is_empty() {
        return Err(DomainError::InvalidInput(format!(
            "Prices must be positive for assets: {}",
            invalid.join(", ")
        )));
    }
    Ok(())
}

fn validate_unique_assets<'a>(
    assets: impl Iterator<Item = &'a str>,
    label: &str,
) -> DomainResult<()> {
    let mut seen = BTreeSet::new();
    let mut duplicates = BTreeSet::new();
    for asset in assets {
        if !seen.insert(asset) {
            duplicates.insert(asset);
        }
    }
    if !duplicates.is_empty() {
        let list: Vec<&str> = duplicates.into_iter().collect();
        return Err(DomainError::InvalidInput(format!(
            "Duplicate assets are not allowed in {label}: {}",
            list.join(", ")
        )));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn build_action(
    asset: &str,
    price: f64,
    current_quantity: f64,
    current_value: f64,
    current_weight: f64,
    target_quantity: f64,
    target_value: f64,
    target_weight: f64,
    quantity_delta: f64,
    notional_delta: f64,
    drift_weight: f64,
    tolerance: f64,
    min_trade_notional: f64,
) -> RebalanceAction {
    if drift_weight.abs() <= tolerance {
        return RebalanceAction {
            asset: asset.to_string(),
            action: RebalanceActionType::Hold,
            price,
            current_quantity,
            current_value,
            current_weight,
            target_quantity,
            target_value,
            target_weight,
            quantity_delta: 0.0,
            notional_delta: 0.0,
            drift_weight,
            projected_quantity: current_quantity,
            reason: "Within weight_tolerance".to_string(),
        };
    }

    if notional_delta.abs() < min_trade_notional {
        return RebalanceAction {
            asset: asset.to_string(),
            action: RebalanceActionType::Hold,
            price,
            current_quantity,
            current_value,
            current_weight,
            target_quantity,
            target_value,
            target_weight,
            quantity_delta: 0.0,
            notional_delta: 0.0,
            drift_weight,
            projected_quantity: current_quantity,
            reason: "Below min_trade_notional".to_string(),
        };
    }

    let action = if notional_delta > 0.0 {
        RebalanceActionType::Buy
    } else {
        RebalanceActionType::Sell
    };
    RebalanceAction {
        asset: asset.to_string(),
        action,
        price,
        current_quantity,
        current_value,
        current_weight,
        target_quantity,
        target_value,
        target_weight,
        quantity_delta,
        notional_delta,
        drift_weight,
        projected_quantity: current_quantity + quantity_delta,
        reason: "Move current weight toward target allocation".to_string(),
    }
}

fn to_hold_action(action: RebalanceAction, reason: &str) -> RebalanceAction {
    RebalanceAction {
        action: RebalanceActionType::Hold,
        quantity_delta: 0.0,
        notional_delta: 0.0,
        projected_quantity: action.current_quantity,
        reason: reason.to_string(),
        ..action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebalance_plan_executes_sells_before_buys() {
        let mut prices = BTreeMap::new();
        prices.insert("BTC-BRL".into(), 60_000.0);
        prices.insert("ETH-USD".into(), 2_000.0);
        prices.insert("SPY".into(), 900.0);
        let req = RebalancePlanRequest {
            cash: 2_000.0,
            holdings: vec![
                HoldingPosition {
                    asset: "BTC-BRL".into(),
                    quantity: 0.05,
                },
                HoldingPosition {
                    asset: "ETH-USD".into(),
                    quantity: 2.0,
                },
            ],
            prices,
            targets: vec![
                TargetAllocation {
                    asset: "BTC-BRL".into(),
                    target_weight: 0.5,
                },
                TargetAllocation {
                    asset: "ETH-USD".into(),
                    target_weight: 0.2,
                },
                TargetAllocation {
                    asset: "SPY".into(),
                    target_weight: 0.1,
                },
            ],
            reserve_cash: 1_000.0,
            weight_tolerance: 0.01,
            min_trade_notional: 0.0,
        };
        let plan = build_rebalance_plan(&req).expect("rebalance plan");
        assert!((plan.total_equity - 9_000.0).abs() < 1e-6);
        assert!((plan.projected_cash - 1_800.0).abs() < 1e-6);
        assert!(plan.needs_rebalance);
        assert_eq!(plan.actions[0].action, RebalanceActionType::Sell);
        assert_eq!(plan.actions[0].asset, "ETH-USD");
    }
}
