"""Export deterministic offline Golden Numerical Oracle fixtures for Rust parity tests.

Generates 8 JSON files under ``tests/golden/`` directly from the reference Python engine
using fixed synthetic inputs (zero network calls) and normalized deterministic output so
repeated executions produce byte-identical fixtures.
"""

from __future__ import annotations

import asyncio
import json
import math
import random
import sys
import tempfile
import zipfile
from dataclasses import asdict, is_dataclass
from pathlib import Path
from typing import Any
from unittest.mock import patch

import numpy as np
import pandas as pd
import yaml

REPO_ROOT = Path(__file__).resolve().parents[1]
if str(REPO_ROOT) not in sys.path:
    sys.path.insert(0, str(REPO_ROOT))

from src.engine import BacktestEngine
from src.investing_workbench.analytics.research_validation import (
    deflated_sharpe_probability,
    expected_maximum_sharpe,
    probability_of_backtest_overfitting,
)
from src.investing_workbench.application.allocations import AllocationPlanningService
from src.investing_workbench.application.datasets import B3CotahistImportService
from src.investing_workbench.application.execution import ExecutionCalibrationService
from src.investing_workbench.application.investments.fii_dividends import (
    calculate_fii_dividend_cash_flows,
)
from src.investing_workbench.application.investments.portfolio_lifecycle import (
    _build_stochastic_monthly_monte_carlo,
)
from src.investing_workbench.application.investments.retail_fixed_income import (
    build_retail_fixed_income_equivalence,
    fixed_income_exit_taxes,
    fixed_income_iof_rate,
    fixed_income_ir_rate,
)
from src.investing_workbench.application.investments.service import (
    InvestmentComparisonService,
)
from src.investing_workbench.application.investments.smart_contributions import (
    build_smart_contributions_plan,
)
from src.investing_workbench.application.investments.tax_simulation import (
    AssetTaxHolding,
    simulate_portfolio_liquidation_tax,
)
from src.investing_workbench.application.investments.tesouro_simulation import (
    TesouroSimulationService,
    calculate_coupon_bond_cash_flows,
)
from src.investing_workbench.application.montecarlo import MonteCarloSimulationService
from src.investing_workbench.application.optimizations import OptimizationExecutionService
from src.investing_workbench.application.runs import RunBacktestService
from src.investing_workbench.application.runs.readiness import build_research_readiness
from src.investing_workbench.application.walkforward import WalkForwardValidationService
from src.investing_workbench.domain.allocations import RebalancePlanRequest
from src.investing_workbench.domain.market_data import CorporateActionEvent, CorporateActionKind
from src.investing_workbench.domain.montecarlo import MonteCarloMethod, MonteCarloRequest
from src.investing_workbench.domain.optimizations import (
    OptimizationDirection,
    OptimizationMode,
    OptimizationRequest,
)
from src.investing_workbench.domain.pairs_trading import (
    CointegrationPairsBacktester,
    PairsTradingConfig,
    analyze_cointegration,
)
from src.investing_workbench.domain.pairs_trading.statistics import (
    apply_split_adjustment,
    estimate_pair_stability,
    estimate_short_borrow_profile,
    evaluate_pair_orientations,
    fit_ols,
)
from src.investing_workbench.domain.walkforward import WalkForwardRequest
from src.investing_workbench.infrastructure.persistence import (
    LocalMonteCarloRepository,
    LocalOptimizationsRepository,
    LocalRunsRepository,
    LocalWalkForwardRepository,
)
from src.investing_workbench.interfaces.mcp import create_mcp_server
from src.metrics import calculate_metrics
from src.strategies.adaptive_core_grid import AdaptiveCoreGridStrategy
from src.strategies.breakout import BreakoutStrategy
from src.strategies.buy_and_hold import BuyAndHoldStrategy
from src.strategies.dca_hybrid import DCAHybridStrategy
from src.strategies.dca_simple import SimpleDCAStrategy
from src.strategies.martingale_atr import MartingaleATRStrategy
from src.strategies.martingale_fixed import MartingaleFixedStrategy
from src.strategies.martingale_risk_cap import MartingaleRiskCapStrategy
from src.strategies.martingale_trailing_tp import MartingaleTrailingTPStrategy
from src.strategies.martingale_vol_adj import MartingaleVolatilityStrategy
from src.strategies.mean_reversion import MeanReversionStrategy
from src.strategies.regra_a_grid import LongOnlyPriceLadderStrategy
from src.strategies.trend_ma_cross import TrendMACrossStrategy

GOLDEN_DIR = REPO_ROOT / "tests" / "golden"
VOLATILE_KEYS = {
    "generated_at",
    "created_at",
    "updated_at",
    "checked_at",
    "last_modified",
    "source_revision",
    "manifest_path",
    "output_path",
    "data_path",
    "archive_path",
    "fills_path",
    "profile_path",
    "run_id",
    "source_run_id",
    "optimization_id",
    "walkforward_id",
    "montecarlo_id",
    "cache_path",
    "config_path",
    "started_at",
    "finished_at",
    "audited_at",
    "retrieved_at",
    "imported_at",
    "calibrated_at",
    "source_archive_path",
    "source_archive_sha256_actual",
    "source_archive_sha256_expected",
}


def _sanitize(value: Any) -> Any:
    """Recursively convert Python/NumPy/Pandas objects to deterministic JSON primitives."""
    if value is None or isinstance(value, (bool, str, int)):
        return value
    if isinstance(value, float):
        if math.isnan(value) or math.isinf(value):
            return None
        return round(value, 10)
    if isinstance(value, (np.floating,)):
        fval = float(value)
        if math.isnan(fval) or math.isinf(fval):
            return None
        return round(fval, 10)
    if isinstance(value, (np.integer,)):
        return int(value)
    if isinstance(value, (np.bool_,)):
        return bool(value)
    if isinstance(value, pd.Timestamp):
        return value.isoformat()
    if isinstance(value, Path):
        return value.as_posix()
    if is_dataclass(value) and not isinstance(value, type):
        return _sanitize(asdict(value))
    if isinstance(value, dict):
        result: dict[str, Any] = {}
        for k, v in value.items():
            key_str = str(k)
            if key_str in VOLATILE_KEYS:
                continue
            result[key_str] = _sanitize(v)
        return result
    if isinstance(value, (list, tuple)):
        return [_sanitize(item) for item in value]
    if isinstance(value, pd.Series):
        return [_sanitize(item) for item in value.tolist()]
    if isinstance(value, np.ndarray):
        return [_sanitize(item) for item in value.tolist()]
    if hasattr(value, "value"):  # Enum
        return _sanitize(value.value)
    return str(value)


def _write_golden(filename: str, payload: dict[str, Any]) -> Path:
    GOLDEN_DIR.mkdir(parents=True, exist_ok=True)
    target = GOLDEN_DIR / filename
    serialized = json.dumps(_sanitize(payload), indent=2, sort_keys=True, ensure_ascii=False) + "\n"
    target.write_text(serialized, encoding="utf-8")
    return target


# ---------------------------------------------------------------------------
# 1. investments_compare.json
# ---------------------------------------------------------------------------
def _fake_market_frame(start: str, end: str, base: float, step: float) -> pd.DataFrame:
    index = pd.date_range(start=start, end=end, freq="B")
    values = [base + step * offset for offset in range(len(index))]
    return pd.DataFrame({"Adj Close": values, "Close": values}, index=index)


def _stub_ipca() -> pd.DataFrame:
    return pd.DataFrame(
        {
            "year": [2021, 2021, 2021, 2021, 2021, 2021],
            "month": [1, 2, 3, 4, 5, 6],
            "rate": [0.004, 0.005, 0.006, 0.005, 0.004, 0.005],
        }
    )


def export_investments_compare() -> dict[str, Any]:
    start_date = "2021-01-04"
    end_date = "2021-03-31"
    petr4_df = _fake_market_frame(start_date, end_date, 20.0, 0.2)
    bova11_df = _fake_market_frame(start_date, end_date, 100.0, 0.1)
    hglg11_df = _fake_market_frame(start_date, end_date, 160.0, 0.05)
    ipca_df = _stub_ipca()

    def fake_get_data(
        *,
        start: str,
        end: str,
        cache_path: str,
        force_download: bool,
        data_source: str,
        include_actions: bool,
        allow_partial_start: bool,
    ) -> pd.DataFrame:
        del start, end, cache_path, force_download, include_actions, allow_partial_start
        return {"PETR4": petr4_df, "BOVA11": bova11_df, "HGLG11": hglg11_df}[data_source]

    with tempfile.TemporaryDirectory() as tmp:
        with (
            patch(
                "src.investing_workbench.application.investments.service.get_data",
                side_effect=fake_get_data,
            ),
            patch(
                "src.investing_workbench.application.investments.service.get_or_create_daily_selic_data",
                return_value=pd.DataFrame({"rate": [0.0001]}),
            ),
            patch(
                "src.investing_workbench.application.investments.service.get_daily_rate",
                return_value=0.0001,
            ),
            patch(
                "src.investing_workbench.application.investments.service.get_or_create_ipca_data",
                return_value=ipca_df,
            ),
            patch(
                "src.investing_workbench.application.investments.service.get_monthly_ipca_rate",
                return_value=0.004,
            ),
        ):
            service = InvestmentComparisonService(data_dir=Path(tmp) / "investments")
            payload = service.compare(
                asset_ids=["PETR4", "SELIC_PROXY", "HGLG11"],
                start_date=start_date,
                end_date=end_date,
                initial_capital=10000.0,
                monthly_contribution=1000.0,
                benchmark_ids=["selic_cash", "bova11"],
            )

    return {
        "schema_version": "iwb.golden.investments-compare.v1",
        "inputs": {
            "start_date": start_date,
            "end_date": end_date,
            "initial_capital": 10000.0,
            "monthly_contribution": 1000.0,
            "asset_ids": ["PETR4", "SELIC_PROXY", "HGLG11"],
            "benchmark_ids": ["selic_cash", "bova11"],
            "selic_daily_rate": 0.0001,
            "ipca_monthly_fallback_rate": 0.004,
            "ipca_table": ipca_df.to_dict(orient="records"),
            "series": {
                "dates": [ts.strftime("%Y-%m-%d") for ts in petr4_df.index],
                "PETR4": petr4_df["Close"].tolist(),
                "BOVA11": bova11_df["Close"].tolist(),
                "HGLG11": hglg11_df["Close"].tolist(),
            },
        },
        "expected": {
            "request": payload["request"],
            "results": payload["results"],
            "benchmarks": payload["benchmarks"],
            "class_summary": payload["class_summary"],
            "inflation": payload["inflation"],
            "highlights": payload["highlights"],
            "chart_point_count": len(payload["chart"]["points"]),
            "real_chart_point_count": len(payload["real_chart"]["points"]),
            "chart_first_point": payload["chart"]["points"][0],
            "chart_last_point": payload["chart"]["points"][-1],
            "real_chart_first_point": payload["real_chart"]["points"][0],
            "real_chart_last_point": payload["real_chart"]["points"][-1],
        },
    }


# ---------------------------------------------------------------------------
# 2. fixed_income.json
# ---------------------------------------------------------------------------
def _tesouro_history_fixture(start: str, end: str) -> pd.DataFrame:
    dates = pd.date_range(start=start, end=end, freq="MS")
    maturities = [
        pd.Timestamp("2020-01-01"),
        pd.Timestamp("2022-01-01"),
        pd.Timestamp("2024-01-01"),
        pd.Timestamp("2026-01-01"),
        pd.Timestamp("2028-01-01"),
    ]
    rows: list[dict[str, object]] = []
    for offset, dt in enumerate(dates):
        for title_type in ("Tesouro Selic", "Tesouro Prefixado", "Tesouro IPCA+"):
            for maturity in maturities:
                if maturity <= dt:
                    continue
                years_to_maturity = float((maturity - dt).days / 365.25)
                if title_type == "Tesouro Selic":
                    base_price = 950.0 + offset * 6.0 + (1.0 / max(years_to_maturity, 0.5))
                    sell_rate = 0.12
                    buy_rate = 0.125
                elif title_type == "Tesouro Prefixado":
                    market_rate = max(0.05, 0.14 - offset * 0.0012)
                    base_price = 1000.0 / ((1.0 + market_rate) ** years_to_maturity)
                    sell_rate = market_rate
                    buy_rate = market_rate + 0.002
                else:
                    real_rate = max(0.03, 0.065 - offset * 0.0007)
                    inflation_factor = (1.0 + 0.004) ** offset
                    base_price = (
                        1000.0 * inflation_factor / ((1.0 + real_rate) ** years_to_maturity)
                    )
                    sell_rate = real_rate
                    buy_rate = real_rate + 0.002
                rows.append(
                    {
                        "title_type": title_type,
                        "maturity_date": maturity.normalize(),
                        "date": dt.normalize(),
                        "investor_sell_rate": sell_rate,
                        "investor_buy_rate": buy_rate,
                        "investor_sell_price": base_price * 0.998,
                        "investor_buy_price": base_price * 1.002,
                        "base_price": base_price,
                        "years_to_maturity": years_to_maturity,
                        "title_key": f"{title_type}::{maturity.date()}",
                    }
                )
    return pd.DataFrame(rows)


def export_fixed_income() -> dict[str, Any]:
    holding_days_grid = [1, 10, 15, 29, 30, 180, 181, 360, 361, 720, 721, 1000]
    tax_schedule_samples = [
        {
            "holding_days": d,
            "ir_rate": fixed_income_ir_rate(d),
            "iof_rate": fixed_income_iof_rate(d),
            "exit_tax_on_10k_to_12k": fixed_income_exit_taxes(
                cost_basis=10000.0,
                sale_value=12000.0,
                holding_days=d,
            ),
        }
        for d in holding_days_grid
    ]

    equivalence_5y = build_retail_fixed_income_equivalence(
        decision_profile={"horizon_years": 5},
        fixed_income_backtest=None,
    )

    coupons_no_reinvest = calculate_coupon_bond_cash_flows(
        bond_type="NTN-B_JUROS",
        principal_amount=10000.0,
        annual_coupon_rate=0.06,
        years=5,
        annual_inflation_rate=0.045,
        reinvest=False,
    )
    coupons_reinvest = calculate_coupon_bond_cash_flows(
        bond_type="NTN-B_JUROS",
        principal_amount=10000.0,
        annual_coupon_rate=0.06,
        years=5,
        annual_inflation_rate=0.045,
        reinvest=True,
    )
    fii_dividends = calculate_fii_dividend_cash_flows(
        ticker="HGLG11",
        label="CSHG Logistica",
        initial_capital=10000.0,
        share_price=100.0,
        months=24,
        monthly_dividend_yield=0.008,
        reinvest=True,
    )

    # CDI and IDkA comparison with synthetic quotes
    start_date = "2021-01-04"
    end_date = "2021-06-30"
    dates = pd.date_range(start=start_date, end=end_date, freq="B")
    cdi_quotes = pd.DataFrame(
        {"date": dates, "close": [1000.0 * ((1.0 + 0.00038) ** i) for i in range(len(dates))]}
    )
    idka_pre_quotes = pd.DataFrame(
        {"date": dates, "close": [1000.0 * ((1.0 + 0.00045) ** i) for i in range(len(dates))]}
    )
    idka_ipca_quotes = pd.DataFrame(
        {"date": dates, "close": [1000.0 * ((1.0 + 0.00050) ** i) for i in range(len(dates))]}
    )
    tesouro_df = _tesouro_history_fixture("2021-01-01", "2023-12-01")
    ipca_df = _stub_ipca()

    def fake_fixed_income_quotes(instrument_id: str, **_: Any) -> pd.DataFrame:
        return {
            "CDI_INDEX": cdi_quotes,
            "IDKA_PRE_3A": idka_pre_quotes,
            "IDKA_IPCA_5A": idka_ipca_quotes,
        }[instrument_id]

    with tempfile.TemporaryDirectory() as tmp:
        with (
            patch(
                "src.investing_workbench.application.investments.service.get_or_create_fixed_income_quotes",
                side_effect=fake_fixed_income_quotes,
            ),
            patch(
                "src.investing_workbench.application.investments.service.get_or_create_tesouro_direto_history",
                return_value=tesouro_df,
            ),
            patch(
                "src.investing_workbench.application.investments.service.get_or_create_daily_selic_data",
                return_value=pd.DataFrame({"rate": [0.00038]}),
            ),
            patch(
                "src.investing_workbench.application.investments.service.get_daily_rate",
                return_value=0.00038,
            ),
            patch(
                "src.investing_workbench.application.investments.service.get_or_create_ipca_data",
                return_value=ipca_df,
            ),
            patch(
                "src.investing_workbench.application.investments.service.get_monthly_ipca_rate",
                return_value=0.0045,
            ),
        ):
            service = InvestmentComparisonService(data_dir=Path(tmp) / "investments")
            cdi_idka_compare = service.compare(
                asset_ids=["CDI_INDEX", "IDKA_PRE_3A", "IDKA_IPCA_5A"],
                start_date=start_date,
                end_date=end_date,
                initial_capital=10000.0,
                monthly_contribution=500.0,
                benchmark_ids=["selic_cash"],
            )
            tesouro_compare = service.compare(
                asset_ids=["TD_SELIC", "TD_PREFIXADO_3A", "TD_IPCA_3A"],
                start_date="2021-01-01",
                end_date="2023-12-01",
                initial_capital=10000.0,
                monthly_contribution=500.0,
                benchmark_ids=["selic_cash"],
            )

    return {
        "schema_version": "iwb.golden.fixed-income.v1",
        "tax_schedule_samples": tax_schedule_samples,
        "gross_up_equivalence_5y": equivalence_5y,
        "tesouro_coupons": {
            "no_reinvest": coupons_no_reinvest,
            "reinvest": coupons_reinvest,
        },
        "fii_dividends": fii_dividends,
        "cdi_and_idka_comparison": {
            "inputs": {
                "start_date": start_date,
                "end_date": end_date,
                "initial_capital": 10000.0,
                "monthly_contribution": 500.0,
                "daily_returns": {
                    "CDI_INDEX": 0.00038,
                    "IDKA_PRE_3A": 0.00045,
                    "IDKA_IPCA_5A": 0.00050,
                },
            },
            "results": cdi_idka_compare["results"],
            "benchmarks": cdi_idka_compare["benchmarks"],
        },
        "tesouro_direto_rolling": {
            "inputs": {
                "start_date": "2021-01-01",
                "end_date": "2023-12-01",
                "initial_capital": 10000.0,
                "monthly_contribution": 500.0,
                "asset_ids": ["TD_SELIC", "TD_PREFIXADO_3A", "TD_IPCA_3A"],
            },
            "results": tesouro_compare["results"],
        },
    }


# ---------------------------------------------------------------------------
# 3. tax_and_smart_contributions.json
# ---------------------------------------------------------------------------
def export_tax_and_smart_contributions() -> dict[str, Any]:
    tax_cases: dict[str, list[AssetTaxHolding]] = {
        "stocks_under_20k_exempt": [
            {
                "instrument_id": "petr4",
                "label": "PETR4",
                "asset_class": "stocks",
                "cost_basis": 10000.0,
                "current_value": 15000.0,
                "holding_days": 100,
            }
        ],
        "stocks_over_20k_taxable": [
            {
                "instrument_id": "vale3",
                "label": "VALE3",
                "asset_class": "stocks",
                "cost_basis": 15000.0,
                "current_value": 25000.0,
                "holding_days": 100,
            }
        ],
        "fii_20pct_no_exemption": [
            {
                "instrument_id": "knri11",
                "label": "KNRI11",
                "asset_class": "fiis",
                "cost_basis": 4000.0,
                "current_value": 5000.0,
                "holding_days": 200,
            }
        ],
        "fixed_income_exempt_lci": [
            {
                "instrument_id": "lci_inter",
                "label": "LCI Banco Inter",
                "asset_class": "fixed_income_exempt",
                "cost_basis": 10000.0,
                "current_value": 12000.0,
                "holding_days": 400,
            }
        ],
        "fixed_income_taxable_15d_iof_and_ir": [
            {
                "instrument_id": "cdb_short",
                "label": "CDB 15 dias",
                "asset_class": "fixed_income_taxable",
                "cost_basis": 10000.0,
                "current_value": 10100.0,
                "holding_days": 15,
            }
        ],
        "fixed_income_taxable_800d_ir_15pct": [
            {
                "instrument_id": "cdb_long",
                "label": "CDB 800 dias",
                "asset_class": "fixed_income_taxable",
                "cost_basis": 10000.0,
                "current_value": 13000.0,
                "holding_days": 800,
            }
        ],
        "mixed_portfolio_liquidation": [
            {
                "instrument_id": "petr4",
                "label": "PETR4",
                "asset_class": "stocks",
                "cost_basis": 12000.0,
                "current_value": 14000.0,
                "holding_days": 250,
            },
            {
                "instrument_id": "wege3",
                "label": "WEGE3",
                "asset_class": "stocks",
                "cost_basis": 8000.0,
                "current_value": 11000.0,
                "holding_days": 400,
            },
            {
                "instrument_id": "hglg11",
                "label": "HGLG11",
                "asset_class": "fiis",
                "cost_basis": 9000.0,
                "current_value": 10500.0,
                "holding_days": 300,
            },
            {
                "instrument_id": "cdb_360",
                "label": "CDB 360d",
                "asset_class": "fixed_income_taxable",
                "cost_basis": 20000.0,
                "current_value": 22500.0,
                "holding_days": 360,
            },
            {
                "instrument_id": "lca_exempt",
                "label": "LCA 92% CDI",
                "asset_class": "fixed_income_exempt",
                "cost_basis": 15000.0,
                "current_value": 16800.0,
                "holding_days": 500,
            },
        ],
    }

    tax_results = {
        name: {"holdings": holdings, "report": simulate_portfolio_liquidation_tax(holdings)}
        for name, holdings in tax_cases.items()
    }

    sc_overweight_inputs = [
        {"instrument_id": "asset_a", "label": "Ativo A (Overweight)", "final_value": 6000.0},
        {"instrument_id": "asset_b", "label": "Ativo B (Underweight)", "final_value": 2000.0},
    ]
    sc_portfolio_inputs = [
        {
            "instrument_id": "portfolio_custom",
            "label": "Carteira Modelo",
            "source_kind": "custom_portfolio",
            "final_value": 10000.0,
            "component_breakdown": [
                {"sleeve_id": "petr4", "label": "PETR4", "weight": 0.60, "final_value": 5000.0},
                {"sleeve_id": "vale3", "label": "VALE3", "weight": 0.40, "final_value": 5000.0},
            ],
        }
    ]
    sc_zero_inputs = [
        {"instrument_id": "a", "label": "A", "final_value": 0.0},
        {"instrument_id": "b", "label": "B", "final_value": 0.0},
    ]

    return {
        "schema_version": "iwb.golden.tax-and-smart-contributions.v1",
        "tax_simulation": tax_results,
        "smart_contributions": {
            "overweight_underweight": {
                "inputs": {"results": sc_overweight_inputs, "contribution_amount": 2000.0},
                "plan": build_smart_contributions_plan(
                    results=sc_overweight_inputs, contribution_amount=2000.0
                ),
            },
            "custom_portfolio_breakdown": {
                "inputs": {"results": sc_portfolio_inputs, "contribution_amount": 1000.0},
                "plan": build_smart_contributions_plan(
                    results=sc_portfolio_inputs, contribution_amount=1000.0
                ),
            },
            "zero_balances": {
                "inputs": {"results": sc_zero_inputs, "contribution_amount": 1000.0},
                "plan": build_smart_contributions_plan(
                    results=sc_zero_inputs, contribution_amount=1000.0
                ),
            },
        },
    }


# ---------------------------------------------------------------------------
# 4. retirement_montecarlo.json
# ---------------------------------------------------------------------------
def export_retirement_montecarlo() -> dict[str, Any]:
    scenarios = {
        "sardinha40_b3_baseline": {
            "capital": 500_000.0,
            "monthly_withdrawal": 2_000.0,
            "horizon_months": 360,
            "monthly_base_return": 0.004,
            "monthly_volatility": 0.035,
            "seed_label": "SARDINHA40_B3",
        },
        "high_withdrawal_stress": {
            "capital": 500_000.0,
            "monthly_withdrawal": 4_000.0,
            "horizon_months": 360,
            "monthly_base_return": 0.004,
            "monthly_volatility": 0.045,
            "seed_label": "STRESS_HIGH_WD",
        },
        "conservative_low_vol": {
            "capital": 1_000_000.0,
            "monthly_withdrawal": 3_000.0,
            "horizon_months": 240,
            "monthly_base_return": 0.005,
            "monthly_volatility": 0.015,
            "seed_label": "CONSERVATIVE_20Y",
        },
    }
    return {
        "schema_version": "iwb.golden.retirement-montecarlo.v1",
        "scenarios": {
            name: {
                "inputs": params,
                "output": _build_stochastic_monthly_monte_carlo(**params),
            }
            for name, params in scenarios.items()
        },
    }


# ---------------------------------------------------------------------------
# 5. backtest_causal_v2.json
# ---------------------------------------------------------------------------
def _synthetic_ohlcv(periods: int = 120) -> pd.DataFrame:
    dates = pd.date_range("2024-01-01", periods=periods, freq="D")
    t = np.arange(periods, dtype=float)
    # Deterministic wave + gentle drift so breakout, mean-reversion, MA cross, grid, and martingale all trigger
    close = 100.0 + 0.15 * t + 14.0 * np.sin(t / 7.5) + 4.0 * np.cos(t / 3.2)
    open_p = np.concatenate([[close[0]], close[:-1] * (1.0 + 0.002 * np.sin(t[1:]))])
    high = np.maximum(open_p, close) * 1.018
    low = np.minimum(open_p, close) * 0.982
    volume = 50_000.0 + 10_000.0 * np.sin(t / 5.0)
    return pd.DataFrame(
        {
            "Open": np.round(open_p, 4),
            "High": np.round(high, 4),
            "Low": np.round(low, 4),
            "Close": np.round(close, 4),
            "Volume": np.round(volume, 2),
        },
        index=dates,
    )


def export_backtest_causal_v2() -> dict[str, Any]:
    ohlcv = _synthetic_ohlcv(120)

    # 1. All 13 strategies in src/strategies/ on causal engine
    strategy_factories: list[tuple[str, Any]] = [
        ("buy_and_hold", lambda: BuyAndHoldStrategy(initial_capital=30000.0)),
        (
            "dca_simple",
            lambda: SimpleDCAStrategy(
                initial_capital=30000.0, dca_amount=1000.0, dca_frequency="weekly", start_immediately=True
            ),
        ),
        (
            "dca_hybrid",
            lambda: DCAHybridStrategy(
                initial_capital=30000.0, base_dca_amount=1000.0, dca_frequency="weekly"
            ),
        ),
        (
            "trend_ma_cross",
            lambda: TrendMACrossStrategy(
                initial_capital=30000.0, short_ma_period=5, long_ma_period=15
            ),
        ),
        (
            "mean_reversion",
            lambda: MeanReversionStrategy(
                initial_capital=30000.0, ma_period=15, entry_threshold=0.04, profit_target=0.03
            ),
        ),
        (
            "breakout",
            lambda: BreakoutStrategy(
                initial_capital=30000.0, lookback_period=12, trailing_stop_pct=0.05
            ),
        ),
        (
            "martingale_fixed",
            lambda: MartingaleFixedStrategy(
                base_bet=1000.0, multiplier=1.5, drop_step=0.06, take_profit=0.08, max_layers=6
            ),
        ),
        (
            "martingale_atr",
            lambda: MartingaleATRStrategy(
                base_bet=1000.0, multiplier=1.5, atr_period=10, atr_multiplier=1.5, max_layers=6
            ),
        ),
        (
            "martingale_vol_adj",
            lambda: MartingaleVolatilityStrategy(
                base_bet=1000.0, multiplier=1.5, vol_window=10, max_layers=6
            ),
        ),
        (
            "martingale_trailing_tp",
            lambda: MartingaleTrailingTPStrategy(
                base_bet=1000.0, multiplier=1.5, drop_step=0.06, take_profit=0.08, trailing_stop=0.03, max_layers=6
            ),
        ),
        (
            "martingale_risk_cap",
            lambda: MartingaleRiskCapStrategy(
                base_bet=1000.0, multiplier=1.5, drop_step=0.06, take_profit=0.08, max_layers=6
            ),
        ),
        (
            "adaptive_core_grid",
            lambda: AdaptiveCoreGridStrategy(
                core_notional=10000.0, order_notional=1000.0, min_step=2.0, atr_period=10
            ),
        ),
        (
            "regra_a_grid",
            lambda: LongOnlyPriceLadderStrategy(
                name="Regra A Grid", initial_investment=10000.0, base_order_notional=1000.0, buy_grid_step=3.0
            ),
        ),
    ]

    strategy_outputs: dict[str, Any] = {}
    for key, factory in strategy_factories:
        engine = BacktestEngine(
            initial_cash=30000.0,
            fee_rate=0.001,
            buy_slippage=0.0005,
            sell_slippage=0.0005,
            close_positions_at_end=True,
        )
        res = engine.run(ohlcv, factory())
        eq_df = res["equity"]
        trades_df = res["trades"]
        metrics = calculate_metrics(
            equity=eq_df["equity"],
            trades=trades_df,
            initial_capital=30000.0,
            total_interest_earned=float(res.get("total_interest_earned", 0.0)),
        )
        strategy_outputs[key] = {
            "final_equity": float(eq_df["equity"].iloc[-1]),
            "final_cash": float(eq_df["cash"].iloc[-1]),
            "trade_count": int(len(trades_df)),
            "metrics": metrics,
            "first_trade": trades_df.iloc[0].to_dict() if not trades_df.empty else None,
            "last_trade": trades_df.iloc[-1].to_dict() if not trades_df.empty else None,
        }

    # 2. Execution cost models: fixed vs square_root with participation cap
    cost_model_outputs: dict[str, Any] = {}
    for model_name, kwargs in [
        (
            "fixed",
            {
                "execution_cost_model": "fixed",
                "fee_rate": 0.001,
                "fixed_fee": 2.0,
                "buy_slippage": 0.001,
                "sell_slippage": 0.0015,
            },
        ),
        (
            "square_root",
            {
                "execution_cost_model": "square_root",
                "fee_rate": 0.001,
                "fixed_fee": 2.0,
                "spread_bps": 20.0,
                "impact_coefficient": 0.4,
                "max_volume_participation": 0.05,
            },
        ),
    ]:
        engine = BacktestEngine(initial_cash=30000.0, close_positions_at_end=True, **kwargs)
        res = engine.run(
            ohlcv,
            MartingaleFixedStrategy(
                base_bet=2000.0, multiplier=1.5, drop_step=0.06, take_profit=0.08, max_layers=5
            ),
        )
        eq_df = res["equity"]
        trades_df = res["trades"]
        cost_model_outputs[model_name] = {
            "params": kwargs,
            "final_equity": float(eq_df["equity"].iloc[-1]),
            "final_cash": float(eq_df["cash"].iloc[-1]),
            "trade_count": int(len(trades_df)),
            "total_fees": float(trades_df["fee"].sum()) if "fee" in trades_df.columns and not trades_df.empty else 0.0,
        }

    # 3. Corporate actions (2:1 split + R$ 2.50/share dividend)
    ca_dates = pd.date_range("2024-02-01", periods=6, freq="D")
    ca_data = pd.DataFrame(
        {
            "Open": [100.0, 102.0, 52.0, 53.0, 51.0, 54.0],
            "High": [103.0, 104.0, 54.0, 55.0, 53.0, 56.0],
            "Low": [99.0, 101.0, 51.0, 52.0, 50.0, 53.0],
            "Close": [101.0, 103.0, 53.0, 54.0, 52.0, 55.0],
            "Volume": [10_000.0] * 6,
            "Stock Splits": [0.0, 0.0, 2.0, 0.0, 0.0, 0.0],
            "Dividends": [0.0, 0.0, 0.0, 0.0, 2.5, 0.0],
        },
        index=ca_dates,
    )
    ca_engine = BacktestEngine(initial_cash=10000.0, close_positions_at_end=True)
    ca_res = ca_engine.run(ca_data, BuyAndHoldStrategy(initial_capital=10000.0))
    corporate_actions_output = {
        "inputs": {
            "dates": [ts.strftime("%Y-%m-%d") for ts in ca_dates],
            "bars": ca_data.reset_index(drop=True).to_dict(orient="records"),
        },
        "final_equity": float(ca_res["equity"]["equity"].iloc[-1]),
        "final_cash": float(ca_res["equity"]["cash"].iloc[-1]),
        "trade_count": int(len(ca_res["trades"])),
        "equity_curve": ca_res["equity"]["equity"].tolist(),
    }

    # 4. Observed-fill calibration
    fill_rows = []
    for idx in range(60):
        side = "buy" if idx % 2 == 0 else "sell"
        reference_price = 100.0 + idx * 0.1
        quantity = 100.0 + idx * 2.0
        market_volume = 10_000.0 + idx * 100.0
        volatility = 0.015 + (idx % 7) * 0.001
        participation = quantity / market_volume
        adverse_rate = 0.001 + 0.4 * volatility * math.sqrt(participation)
        fill_price = reference_price * (1.0 + adverse_rate if side == "buy" else 1.0 - adverse_rate)
        fill_rows.append(
            {
                "timestamp": (pd.Timestamp("2025-01-01", tz="UTC") + pd.Timedelta(days=idx)).isoformat(),
                "side": side,
                "reference_price": reference_price,
                "fill_price": fill_price,
                "quantity": quantity,
                "market_volume": market_volume,
                "trailing_volatility": volatility,
            }
        )
    with tempfile.TemporaryDirectory() as tmp:
        fills_path = Path(tmp) / "fills.csv"
        pd.DataFrame(fill_rows).to_csv(fills_path, index=False)
        calibration_profile = ExecutionCalibrationService().calibrate(fills_path=fills_path)

    return {
        "schema_version": "iwb.golden.backtest-causal-v2.v1",
        "inputs": {
            "initial_cash": 30000.0,
            "fee_rate": 0.001,
            "buy_slippage": 0.0005,
            "sell_slippage": 0.0005,
            "dates": [ts.strftime("%Y-%m-%d") for ts in ohlcv.index],
            "ohlcv": ohlcv.reset_index(drop=True).to_dict(orient="records"),
        },
        "strategies": strategy_outputs,
        "execution_cost_models": cost_model_outputs,
        "corporate_actions": corporate_actions_output,
        "execution_calibration": {
            "fill_count": len(fill_rows),
            "sample_fills": fill_rows[:5],
            "profile": calibration_profile,
        },
    }


# ---------------------------------------------------------------------------
# 6. quant_robustness.json
# ---------------------------------------------------------------------------
def export_quant_robustness() -> dict[str, Any]:
    # 1. Analytical DSR & CSCV/PBO
    narrow_sharpes = [0.9, 1.0, 1.1, 1.0]
    wide_sharpes = [-0.5, 0.5, 1.5, 2.5]
    dsr_unadjusted = deflated_sharpe_probability(
        observed_annual_sharpe=1.2,
        benchmark_annual_sharpe=0.0,
        observations=252,
        skewness=0.0,
        kurtosis=3.0,
    )
    dsr_adjusted = deflated_sharpe_probability(
        observed_annual_sharpe=1.2,
        benchmark_annual_sharpe=0.8,
        observations=252,
        skewness=0.0,
        kurtosis=3.0,
    )
    rng = np.random.default_rng(42)
    cscv_returns = pd.DataFrame(
        {
            "stable": rng.normal(0.001, 0.01, 80),
            "noisy": rng.normal(0.0, 0.02, 80),
            "weak": rng.normal(-0.0002, 0.01, 80),
        }
    )
    cscv_result = probability_of_backtest_overfitting(cscv_returns, requested_partitions=8)

    # 2. Optimization, Walk-Forward, and Moving-Block Monte Carlo using configs/test.yaml
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        cfg_path = "configs/test.yaml"

        runs_repo = LocalRunsRepository(base_dir=tmp_path / "runs")
        run_service = RunBacktestService(runs_repository=runs_repo)

        # Optimization
        opt_repo = LocalOptimizationsRepository(base_dir=tmp_path / "optimizations")
        opt_service = OptimizationExecutionService(run_service=run_service, repository=opt_repo)
        opt_result = opt_service.execute(
            OptimizationRequest(
                config_path=cfg_path,
                strategy_names=["Simple Martingale"],
                parameter_space={"base_bet": {"values": [250.0, 500.0, 1000.0]}},
                objective="total_return",
                direction=OptimizationDirection.MAXIMIZE,
                mode=OptimizationMode.GRID,
            )
        )
        opt_persisted = opt_repo.get_results(opt_result.optimization_id)
        if opt_result.completed_trial_count == 0:
            raise RuntimeError(f"Optimization trials failed: {[r.error for r in opt_result.results]}")

        # Walk-Forward
        wf_repo = LocalWalkForwardRepository(base_dir=tmp_path / "walkforward")
        wf_service = WalkForwardValidationService(repository=wf_repo)
        wf_result = wf_service.execute(
            WalkForwardRequest(
                config_path=cfg_path,
                strategy_names=["Simple Martingale"],
                train_window_days=45,
                test_window_days=20,
                step_days=20,
            )
        )
        wf_persisted = wf_repo.get_results(wf_result.walkforward_id)

        # Moving-block Monte Carlo
        mc_repo = LocalMonteCarloRepository(base_dir=tmp_path / "montecarlo")
        mc_service = MonteCarloSimulationService(
            run_service=run_service, repository=mc_repo, runs_repository=runs_repo
        )
        mc_mbb = mc_service.execute(
            MonteCarloRequest(
                config_path=cfg_path,
                strategy_names=["Simple Martingale"],
                simulation_count=30,
                random_seed=7,
                method=MonteCarloMethod.MOVING_BLOCK_BOOTSTRAP,
            )
        )
        mc_mbb_persisted = mc_repo.get_results(mc_mbb.montecarlo_id)

        # Pure path-stats & block sampler anchors
        sample_pnls = [1.0, 2.0, 100.0, 200.0]
        mbb_sample = mc_service._sample_trade_pnls(
            trade_pnls=sample_pnls,
            rng=random.Random(7),
            method=MonteCarloMethod.MOVING_BLOCK_BOOTSTRAP,
            block_size=2,
        )
        path_stats = mc_service._compute_path_stats(10_000.0, [0.10, -0.05, 0.03, -0.02, 0.04])

    # 3. Research readiness (iwb.research-readiness.v1)
    readiness_cases = {
        "calibrated_backtest": build_research_readiness(
            data_assurance={
                "requirement_met": True,
                "observed_level": "authoritative_point_in_time",
            },
            execution_cost_model="square_root",
            max_volume_participation=0.05,
            execution_calibration={"validation": {"beats_fixed_baseline": True}},
        ),
        "exploratory_unverified_fixed": build_research_readiness(
            data_assurance={"requirement_met": True, "observed_level": "unverified"},
            execution_cost_model="fixed",
            max_volume_participation=None,
            execution_calibration=None,
        ),
        "raw_prices_without_corporate_actions": build_research_readiness(
            data_assurance={
                "requirement_met": True,
                "observed_level": "authoritative_point_in_time",
                "limitations": [
                    "Raw prices do not provide complete economic returns without point-in-time "
                    "corporate actions."
                ],
            },
            execution_cost_model="square_root",
            max_volume_participation=0.05,
            execution_calibration={"validation": {"beats_fixed_baseline": True}},
        ),
    }

    return {
        "schema_version": "iwb.golden.quant-robustness.v1",
        "deflated_sharpe": {
            "expected_max_sharpe_narrow": expected_maximum_sharpe(narrow_sharpes),
            "expected_max_sharpe_wide": expected_maximum_sharpe(wide_sharpes),
            "dsr_unadjusted": dsr_unadjusted,
            "dsr_adjusted": dsr_adjusted,
        },
        "cscv_pbo": {
            "returns_matrix": cscv_returns.to_dict(orient="list"),
            "requested_partitions": 8,
            "result": cscv_result,
        },
        "optimization": {
            "trial_count": opt_result.trial_count,
            "completed_trial_count": opt_result.completed_trial_count,
            "ranked_results": opt_persisted["ranked_results"],
            "research_validation": opt_persisted.get("research_validation"),
        },
        "walkforward": {
            "validation_kind": wf_result.validation_kind,
            "window_count": wf_result.window_count,
            "strategy_summaries": wf_persisted["strategy_summaries"],
            "results": wf_persisted["results"],
        },
        "montecarlo": {
            "mbb_sample_pnls": mbb_sample,
            "normalized_path_stats": path_stats,
            "moving_block_run": {
                "simulation_count": 30,
                "random_seed": 7,
                "summary": mc_mbb_persisted["results"][0],
            },
        },
        "research_readiness_v1": readiness_cases,
    }


# ---------------------------------------------------------------------------
# 7. pairs_b3.json
# ---------------------------------------------------------------------------
def _synthetic_pair_frame(close: np.ndarray, volume: float = 5_000_000.0) -> pd.DataFrame:
    index = pd.bdate_range("2021-01-01", periods=len(close))
    return pd.DataFrame(
        {
            "Open": close,
            "High": close * 1.01,
            "Low": close * 0.99,
            "Close": close,
            "Adj Close": close,
            "Volume": np.full(len(close), volume),
            "Dividends": np.zeros(len(close)),
            "Stock Splits": np.zeros(len(close)),
        },
        index=index,
    )


def export_pairs_b3() -> dict[str, Any]:
    # 1. OLS, ADF, Engle-Granger & Stability
    rng_stat = np.random.default_rng(7)
    x_stat = np.cumsum(rng_stat.normal(0, 1, 360)) + 100.0
    y_stat = 1.2 * x_stat + rng_stat.normal(0, 0.7, 360)
    ols_res = fit_ols(pd.Series(y_stat), pd.Series(x_stat))
    coint_res = analyze_cointegration(pd.Series(y_stat), pd.Series(x_stat))
    stability_res = estimate_pair_stability(
        pd.Series(y_stat),
        pd.Series(x_stat),
        max_coint_pvalue=0.20,
        min_half_life=1.0,
        max_half_life=80.0,
    )

    # 2. Split adjustment & short borrow proxy
    split_df = pd.DataFrame(
        {
            "Open": [100.0, 52.0, 53.0],
            "High": [101.0, 53.0, 54.0],
            "Low": [99.0, 51.0, 52.0],
            "Close": [100.0, 52.0, 53.0],
            "Volume": [1_000_000.0, 1_000_000.0, 1_000_000.0],
            "Adj Close": [100.0, 52.0, 53.0],
            "Dividends": [0.0, 0.0, 0.0],
            "Stock Splits": [0.0, 2.0, 0.0],
        },
        index=pd.bdate_range("2021-01-01", periods=3),
    )
    split_adjusted = apply_split_adjustment(split_df)

    borrow_liquid = estimate_short_borrow_profile(
        close=pd.Series(np.linspace(20.0, 22.0, 120)),
        volume=pd.Series(np.full(120, 25_000_000.0)),
        min_median_notional_brl=1_000_000.0,
        min_price=1.0,
        base_rate_annual=0.03,
        max_rate_annual=0.12,
        min_short_score=0.35,
    )
    borrow_stressed = estimate_short_borrow_profile(
        close=pd.Series(np.concatenate([np.linspace(20.0, 40.0, 60), np.linspace(40.0, 8.0, 60)])),
        volume=pd.Series(np.full(120, 20_000.0)),
        min_median_notional_brl=1_000_000.0,
        min_price=1.0,
        base_rate_annual=0.03,
        max_rate_annual=0.12,
        min_short_score=0.35,
    )

    # 3. Screener (evaluate_pair_orientations) & Backtester (equal_notional vs risk_parity)
    rng_bt = np.random.default_rng(11)
    x_bt = np.cumsum(rng_bt.normal(0, 1, 320)) + 100.0
    spread_bt = np.sin(np.linspace(0, 14, 320)) * 4.0 + rng_bt.normal(0, 0.4, 320)
    y_bt = 1.05 * x_bt + spread_bt
    frames = {
        "AAA1": _synthetic_pair_frame(y_bt),
        "BBB1": _synthetic_pair_frame(x_bt),
    }
    sector_map = {"AAA1": "test", "BBB1": "test"}

    orientation_key, orientation_result = evaluate_pair_orientations(
        frames["AAA1"]["Close"],
        frames["BBB1"]["Close"],
    )

    backtest_modes: dict[str, Any] = {}
    for mode in ("equal_notional", "risk_parity"):
        cfg = PairsTradingConfig(
            initial_capital=100_000.0,
            formation_window=120,
            test_window=20,
            step_window=20,
            entry_zscore=1.0,
            exit_zscore=0.1,
            stop_zscore=3.0,
            max_holding_days=15,
            max_pairs=1,
            pair_allocation_pct=0.5,
            min_median_notional_brl=1_000_000.0,
            min_price=1.0,
            min_return_corr=-1.0,
            max_coint_pvalue=0.2,
            min_half_life=1.0,
            max_half_life=80.0,
            zscore_window=30,
            fee_rate=0.0003,
            slippage=0.0005,
            short_borrow_rate_annual=0.05,
            portfolio_construction=mode,
        )
        bt = CointegrationPairsBacktester(data_by_ticker=frames, sector_map=sector_map, config=cfg)
        res = bt.run(require_cointegration=True)
        eq_df = res["equity"]
        trades_df = res["trades"]
        backtest_modes[mode] = {
            "selection_count": int(len(res["selections"])),
            "trade_count": int(len(trades_df)),
            "final_equity": float(eq_df["equity"].iloc[-1]),
            "min_equity": float(eq_df["equity"].min()),
            "max_equity": float(eq_df["equity"].max()),
            "total_net_pnl": float(trades_df["net_pnl"].sum()) if not trades_df.empty else 0.0,
            "first_trade": trades_df.iloc[0].to_dict() if not trades_df.empty else None,
        }

    # 4. Allocation rebalance-plan
    alloc_service = AllocationPlanningService()
    rebalance_req_dict = {
        "cash": 2000.0,
        "holdings": [
            {"asset": "BTC-BRL", "quantity": 0.05},
            {"asset": "ETH-USD", "quantity": 2.0},
        ],
        "prices": {"BTC-BRL": 60000.0, "ETH-USD": 2000.0, "SPY": 900.0},
        "targets": [
            {"asset": "BTC-BRL", "target_weight": 0.5},
            {"asset": "ETH-USD", "target_weight": 0.2},
            {"asset": "SPY", "target_weight": 0.1},
        ],
        "reserve_cash": 1000.0,
    }
    hold_req_dict = {
        "cash": 1000.0,
        "holdings": [{"asset": "SPY", "quantity": 10.0}],
        "prices": {"SPY": 100.0},
        "targets": [{"asset": "SPY", "target_weight": 0.49}],
        "weight_tolerance": 0.02,
    }
    rebalance_plan = alloc_service.build_plan(RebalancePlanRequest.from_dict(rebalance_req_dict))
    hold_plan = alloc_service.build_plan(RebalancePlanRequest.from_dict(hold_req_dict))

    return {
        "schema_version": "iwb.golden.pairs-b3.v1",
        "statistics": {
            "inputs": {"x": x_stat.tolist(), "y": y_stat.tolist()},
            "ols": ols_res,
            "cointegration": {
                "coint_t_stat": coint_res.coint_t_stat,
                "coint_pvalue": coint_res.coint_pvalue,
                "adf_stat": coint_res.adf_stat,
                "adf_pvalue": coint_res.adf_pvalue,
                "beta": coint_res.beta,
                "intercept": coint_res.intercept,
                "half_life": coint_res.half_life,
                "return_corr": coint_res.return_corr,
                "level_corr": coint_res.level_corr,
            },
            "stability": stability_res.to_dict(),
            "split_adjustment": {
                "close_sa": split_adjusted["Close_sa"].tolist(),
                "split_adjustment_factor": split_adjusted["split_adjustment_factor"].tolist(),
            },
            "short_borrow_profiles": {
                "liquid": borrow_liquid,
                "stressed": borrow_stressed,
            },
        },
        "screener_orientation": {
            "orientation": orientation_key,
            "y_ticker": "AAA1" if orientation_key == "ab" else "BBB1",
            "x_ticker": "BBB1" if orientation_key == "ab" else "AAA1",
            "beta": orientation_result.beta,
            "coint_pvalue": orientation_result.coint_pvalue,
            "half_life": orientation_result.half_life,
        },
        "backtest_inputs": {
            "AAA1_close": y_bt.tolist(),
            "BBB1_close": x_bt.tolist(),
        },
        "backtest_modes": backtest_modes,
        "allocation_rebalance_plans": {
            "rebalance": {"request": rebalance_req_dict, "plan": rebalance_plan.to_dict()},
            "hold_within_tolerance": {"request": hold_req_dict, "plan": hold_plan.to_dict()},
        },
    }


# ---------------------------------------------------------------------------
# 8. cotahist_and_mcp.json
# ---------------------------------------------------------------------------
def _cotahist_field(line: list[str], start: int, end: int, value: str) -> None:
    width = end - start
    line[start:end] = list(value[:width].ljust(width))


def _cotahist_numeric(line: list[str], start: int, end: int, value: int) -> None:
    line[start:end] = list(str(value).zfill(end - start))


def _cotahist_row(date: str, ticker: str, close_cents: int, volume_qty: int = 100_000) -> str:
    line = list(" " * 245)
    _cotahist_field(line, 0, 2, "01")
    _cotahist_field(line, 2, 10, date)
    _cotahist_field(line, 10, 12, "02")
    _cotahist_field(line, 12, 24, ticker)
    _cotahist_field(line, 24, 27, "010")
    _cotahist_field(line, 27, 39, "PETROBRAS")
    _cotahist_field(line, 39, 49, "PN")
    _cotahist_field(line, 52, 56, "R$")
    _cotahist_numeric(line, 56, 69, close_cents - 20)
    _cotahist_numeric(line, 69, 82, close_cents + 30)
    _cotahist_numeric(line, 82, 95, close_cents - 50)
    _cotahist_numeric(line, 95, 108, close_cents - 5)
    _cotahist_numeric(line, 108, 121, close_cents)
    _cotahist_numeric(line, 147, 152, 123)
    _cotahist_numeric(line, 152, 170, volume_qty)
    _cotahist_numeric(line, 170, 188, close_cents * volume_qty)
    _cotahist_field(line, 230, 242, "BRPETRACNPR6")
    return "".join(line)


async def _inspect_mcp_contract() -> dict[str, Any]:
    from types import SimpleNamespace

    stub_services = SimpleNamespace(
        run_service=None,
        dataset_service=None,
        investment_comparison_service=None,
        backtest_job_service=None,
        system_status_service=None,
    )
    server = create_mcp_server(stub_services)
    tools = await server.list_tools()
    resources = await server.list_resources()
    templates = await server.list_resource_templates()

    tool_schemas = sorted(
        [tool.model_dump(mode="json", by_alias=True, exclude_none=True) for tool in tools],
        key=lambda item: str(item.get("name", "")),
    )
    resource_list = sorted(
        [res.model_dump(mode="json", by_alias=True, exclude_none=True) for res in resources],
        key=lambda item: str(item.get("uri", "")),
    )
    template_list = sorted(
        [tpl.model_dump(mode="json", by_alias=True, exclude_none=True) for tpl in templates],
        key=lambda item: str(item.get("uriTemplate", "")),
    )
    return {
        "tool_count": len(tool_schemas),
        "tools": tool_schemas,
        "resource_count": len(resource_list),
        "resources": resource_list,
        "resource_template_count": len(template_list),
        "resource_templates": template_list,
    }


def export_cotahist_and_mcp() -> dict[str, Any]:
    raw_lines = [
        _cotahist_row("20250102", "PETR4", 3_800, 100_000),
        _cotahist_row("20250103", "PETR4", 3_850, 120_000),
        _cotahist_row("20250106", "PETR4", 3_910, 95_000),
    ]
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        archive = tmp_path / "COTAHIST_A2025.ZIP"
        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as bundle:
            bundle.writestr("COTAHIST_A2025.TXT", "\r\n".join(raw_lines))
        output = tmp_path / "petr4.parquet"
        import_result = B3CotahistImportService().import_archive(
            archive_path=archive,
            ticker="PETR4.SA",
            output_path=output,
        )
        frame = pd.read_parquet(output)
        parsed_rows = []
        for idx_ts, row in frame.iterrows():
            entry = {"date": pd.Timestamp(idx_ts).strftime("%Y-%m-%d")}
            for col in frame.columns:
                entry[str(col)] = row[col]
            parsed_rows.append(entry)

    mcp_contract = asyncio.run(_inspect_mcp_contract())

    return {
        "schema_version": "iwb.golden.cotahist-and-mcp.v1",
        "cotahist": {
            "ticker": "PETR4.SA",
            "raw_fixed_width_lines": raw_lines,
            "row_count": import_result["row_count"],
            "audit": import_result["audit"],
            "limitations": import_result["limitations"],
            "parsed_rows": parsed_rows,
        },
        "mcp_contract": mcp_contract,
    }


def main() -> None:
    exporters = [
        ("investments_compare.json", export_investments_compare),
        ("fixed_income.json", export_fixed_income),
        ("tax_and_smart_contributions.json", export_tax_and_smart_contributions),
        ("retirement_montecarlo.json", export_retirement_montecarlo),
        ("backtest_causal_v2.json", export_backtest_causal_v2),
        ("quant_robustness.json", export_quant_robustness),
        ("pairs_b3.json", export_pairs_b3),
        ("cotahist_and_mcp.json", export_cotahist_and_mcp),
    ]
    for filename, fn in exporters:
        payload = fn()
        out = _write_golden(filename, payload)
        print(f"Wrote {out.relative_to(REPO_ROOT).as_posix()} ({out.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
