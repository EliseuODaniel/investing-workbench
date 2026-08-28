"""Application service for run orchestration."""

from __future__ import annotations

import hashlib
import io
import json
import logging
from contextlib import redirect_stdout
from copy import deepcopy
from dataclasses import asdict
from datetime import UTC, datetime
from pathlib import Path
from typing import Any, Callable
from uuid import uuid4

import pandas as pd
import yaml

from src.benchmarks import get_benchmark_data, get_selic_benchmark
from src.config import AppConfig, BenchmarkConfig, load_strategy
from src.investing_workbench.application.datasets import MarketDataAssuranceService
from src.investing_workbench.application.execution import ExecutionCalibrationService
from src.investing_workbench.domain.runs import RunManifest
from src.investing_workbench.infrastructure.backtesting import BacktestEngine
from src.investing_workbench.infrastructure.market_data import inspect_calendar_coverage
from src.investing_workbench.infrastructure.market_data import load_market_data as get_data
from src.investing_workbench.infrastructure.persistence import LocalRunsRepository
from src.investing_workbench.infrastructure.provenance import build_runtime_provenance
from src.investing_workbench.infrastructure.reporting import PersistedRunHTMLReportBuilder

from .contracts import BacktestResponse, ConfigInfo
from .dto import BacktestRunInput
from .quality import inspect_run_quality
from .readiness import build_research_readiness
from .request_adapter import to_backtest_run_input
from .serializers import RunResponseSerializer, build_config_info

logger = logging.getLogger(__name__)

ProgressCallback = Callable[[dict[str, Any]], None]
CancellationProbe = Callable[[], bool]


class RunBacktestService:
    """Service layer for API and CLI orchestration."""

    def __init__(
        self,
        runs_repository: LocalRunsRepository | None = None,
        data_assurance_service: MarketDataAssuranceService | None = None,
        execution_calibration_service: ExecutionCalibrationService | None = None,
    ) -> None:
        self.runs_repository = runs_repository or LocalRunsRepository()
        self.data_assurance_service = data_assurance_service or MarketDataAssuranceService()
        self.execution_calibration_service = (
            execution_calibration_service or ExecutionCalibrationService()
        )
        self.report_builder = PersistedRunHTMLReportBuilder()
        self.response_serializer = RunResponseSerializer()

    def list_configs(self) -> list[ConfigInfo]:
        """List available YAML configs for the application."""
        configs_dir = Path("configs")
        if not configs_dir.exists():
            raise FileNotFoundError("Configs directory not found")

        configs: list[ConfigInfo] = []
        for config_file in configs_dir.glob("*.yaml"):
            try:
                with config_file.open("r", encoding="utf-8") as handle:
                    config_data = yaml.safe_load(handle)
                configs.append(build_config_info(config_file, config_data))
            except Exception:
                logger.exception("Skipping invalid config file: %s", config_file)

        return configs

    def run(
        self,
        request: BacktestRunInput | dict[str, Any] | object,
        *,
        progress_callback: ProgressCallback | None = None,
        should_cancel: CancellationProbe | None = None,
    ) -> BacktestResponse:
        """Run a backtest request and return the serialized response model."""
        run_input = to_backtest_run_input(request)
        self._raise_if_cancelled(should_cancel)
        self._emit_progress(
            progress_callback,
            phase="config",
            message="Resolving backtest configuration.",
            percent=1.0,
        )
        config = self._load_config(run_input)
        return self.run_with_config(
            config=config,
            config_path=run_input.config_path,
            strategy_names=run_input.strategies,
            request_payload=run_input.to_request_payload(),
            force_download=run_input.force_download,
            progress_callback=progress_callback,
            should_cancel=should_cancel,
        )

    def run_with_config(
        self,
        *,
        config: AppConfig,
        config_path: str,
        strategy_names: list[str] | None = None,
        request_payload: dict[str, Any] | None = None,
        force_download: bool = False,
        progress_callback: ProgressCallback | None = None,
        should_cancel: CancellationProbe | None = None,
    ) -> BacktestResponse:
        """Run a backtest from a resolved config and persist the artifacts."""
        if force_download and (
            config.backtest.data_manifest_path
            or config.backtest.data_assurance_requirement != "best_available"
        ):
            raise ValueError(
                "force_download cannot overwrite a receipted dataset; refresh or import the "
                "source first, then issue a new assurance manifest"
            )
        execution_calibration = self._apply_execution_calibration(config)
        strategies_to_run = self._resolve_strategies(config, strategy_names)
        self._raise_if_cancelled(should_cancel)
        self._emit_progress(
            progress_callback,
            phase="market_data",
            message="Loading market data.",
            percent=10.0,
        )
        data = self._load_market_data(config, force_download=force_download)
        data_assurance = self.data_assurance_service.audit_frame(
            dataframe=data,
            data_path=config.backtest.cache_path,
            manifest_path=config.backtest.data_manifest_path,
            requirement=config.backtest.data_assurance_requirement,
            expected_interval=config.backtest.data_interval,
            expected_asset=config.backtest.data_source,
        )
        if not data_assurance.requirement_met:
            failed = ", ".join(
                check.check_id
                for check in data_assurance.checks
                if check.status in {"failed", "missing"}
            )
            raise ValueError(
                f"Data assurance requirement '{data_assurance.requirement}' was not met "
                f"(observed '{data_assurance.observed_level}'; checks: {failed or 'level'})."
            )
        run_id = self._build_run_id()
        config_snapshot = self._build_config_snapshot(config)
        research_readiness = build_research_readiness(
            data_assurance=data_assurance.to_dict(),
            execution_cost_model=config.backtest.execution_cost_model,
            max_volume_participation=config.backtest.max_volume_participation,
            execution_calibration=execution_calibration,
        )
        data_profile = self._build_data_profile(
            config,
            data,
            data_assurance=data_assurance.to_dict(),
            research_readiness=research_readiness,
        )
        provenance = build_runtime_provenance()
        self._emit_progress(
            progress_callback,
            phase="market_data",
            message="Market data loaded.",
            percent=30.0,
        )

        self._raise_if_cancelled(should_cancel)
        response = self._build_response(
            config=config,
            strategies_to_run=strategies_to_run,
            data=data,
            progress_callback=progress_callback,
            should_cancel=should_cancel,
        )
        response.warnings.extend(
            f"Data assurance: {limitation}" for limitation in data_assurance.limitations
        )
        response.run_info = {
            "run_id": run_id,
            "artifact_dir": str(self.runs_repository.base_dir / run_id),
            "data_fingerprint": data_profile["data_fingerprint"],
            "methodology_version": "causal-execution-v2",
            "execution_policy": "next_open_for_close_signals_and_gap_aware_limits",
            "execution_cost_model": config.backtest.execution_cost_model,
            "data_assurance": data_assurance.to_dict(),
            "execution_calibration": execution_calibration,
            "research_readiness": research_readiness,
            "config_fingerprint": self._fingerprint_json(config_snapshot),
            "provenance": provenance,
        }
        self._emit_progress(
            progress_callback,
            phase="persisting",
            message="Persisting run artifacts.",
            percent=90.0,
        )
        artifact_dir = self.runs_repository.base_dir / run_id
        response.run_info.update(
            {
                "manifest_path": str(artifact_dir / "manifest.json"),
                "response_path": str(artifact_dir / "response.json"),
                "config_snapshot_path": str(artifact_dir / "config_resolved.json"),
                "data_profile_path": str(artifact_dir / "data_profile.json"),
                "data_snapshot_path": str(artifact_dir / "data_snapshot.parquet"),
                "report_path": str(artifact_dir / "report.html"),
                "artifact_integrity_path": str(artifact_dir / "integrity.json"),
            }
        )
        self._persist_run(
            run_id=run_id,
            request_payload=request_payload or {},
            response=response,
            config_path=config_path,
            config_snapshot=config_snapshot,
            data_profile=data_profile,
            data=data,
            provenance=provenance,
        )
        self._emit_progress(
            progress_callback,
            phase="completed",
            message="Backtest run completed.",
            percent=100.0,
        )
        return response

    def run_trial(
        self,
        *,
        config_path: str,
        strategy_name: str,
        parameter_overrides: dict[str, Any],
        request_payload: dict[str, Any] | None = None,
    ) -> BacktestResponse:
        """Run a single-strategy trial with arbitrary parameter overrides."""
        config = AppConfig.from_file(config_path)
        matching_strategy = next(
            (strategy for strategy in config.strategies if strategy.name == strategy_name),
            None,
        )
        if matching_strategy is None:
            raise ValueError(f"Strategy '{strategy_name}' not found in config: {config_path}")

        matching_strategy.parameters = {
            **deepcopy(matching_strategy.parameters),
            **parameter_overrides,
        }
        config.strategies = [matching_strategy]

        payload = request_payload or {}
        payload.update(
            {
                "config_path": config_path,
                "strategies": [strategy_name],
                "parameter_overrides": parameter_overrides,
            }
        )

        return self.run_with_config(
            config=config,
            config_path=config_path,
            strategy_names=[strategy_name],
            request_payload=payload,
        )

    def download_csv(self, strategy: str) -> str:
        """Download trades CSV for the latest persisted run containing a strategy."""
        run_id = self.runs_repository.find_latest_run_id_for_strategy(strategy)
        return self.runs_repository.build_trades_csv(run_id, strategy)

    def get_run_manifest(self, run_id: str) -> dict[str, object]:
        """Fetch a previously persisted run manifest."""
        return self.runs_repository.get_manifest(run_id)

    def get_run_response(self, run_id: str) -> dict[str, object]:
        """Fetch a previously persisted run response payload."""
        payload = self.runs_repository.get_response_payload(run_id)
        config_snapshot = self.runs_repository.get_config_snapshot(run_id)
        run_quality = inspect_run_quality(
            config_snapshot=config_snapshot,
            response_payload=payload,
        )
        if run_quality is not None:
            payload["run_quality"] = run_quality
            raw_warnings = payload.get("warnings", [])
            warnings = (
                [str(item) for item in raw_warnings] if isinstance(raw_warnings, list) else []
            )
            if run_quality["message"] not in warnings:
                payload["warnings"] = [run_quality["message"], *warnings]
        return payload

    def get_run_config_snapshot(self, run_id: str) -> dict[str, object]:
        """Fetch the resolved config used by a persisted run."""
        return self.runs_repository.get_config_snapshot(run_id)

    def get_run_data_profile(self, run_id: str) -> dict[str, object]:
        """Fetch the persisted dataset profile with current artifact integrity status."""
        return {
            **self.runs_repository.get_data_profile(run_id),
            "artifact_integrity": self.runs_repository.verify_run_integrity(run_id),
        }

    def get_run_integrity(self, run_id: str) -> dict[str, object]:
        """Verify checksums for a persisted run bundle."""
        return self.runs_repository.verify_run_integrity(run_id)

    def get_run_html_report(self, run_id: str) -> str:
        """Fetch the persisted HTML report for a run."""
        return self.runs_repository.get_html_report(run_id)

    def list_runs(self) -> list[dict[str, object]]:
        """List persisted runs for history views."""
        manifests = self.runs_repository.list_runs()
        enriched: list[dict[str, object]] = []
        for manifest in manifests:
            run_id = manifest.get("run_id")
            if not isinstance(run_id, str):
                enriched.append(manifest)
                continue
            try:
                config_snapshot = self.runs_repository.get_config_snapshot(run_id)
                response_payload = self.runs_repository.get_response_payload(run_id)
            except FileNotFoundError:
                enriched.append(manifest)
                continue
            run_quality = inspect_run_quality(
                config_snapshot=config_snapshot,
                response_payload=response_payload,
            )
            if run_quality is None:
                enriched.append(manifest)
                continue
            enriched.append({**manifest, "run_quality": run_quality})
        return enriched

    def get_trades_csv(self, run_id: str, strategy_name: str) -> str:
        """Generate a trades CSV for a persisted run and strategy."""
        return self.runs_repository.build_trades_csv(run_id, strategy_name)

    def _load_config(self, request: BacktestRunInput) -> AppConfig:
        config_path = request.config_path or "configs/martingale.yaml"
        if not Path(config_path).exists():
            raise FileNotFoundError(f"Config file not found: {config_path}")

        config = AppConfig.from_file(config_path)

        if request.start_date:
            config.backtest.start_date = request.start_date
        if request.end_date:
            config.backtest.end_date = request.end_date
        if request.initial_capital is not None:
            config.backtest.initial_capital = request.initial_capital
        if request.data_source is not None:
            config.backtest.data_source = request.data_source
        if request.data_interval is not None:
            config.backtest.data_interval = request.data_interval
        if request.cache_path is not None:
            config.backtest.cache_path = request.cache_path
        elif request.data_source is not None or request.data_interval is not None:
            config.backtest.cache_path = self._request_cache_path(
                data_source=config.backtest.data_source,
                interval=config.backtest.data_interval,
            )
        if request.apply_cash_yield is not None:
            config.backtest.apply_cash_yield = request.apply_cash_yield
        if request.selic_rate_annual is not None:
            config.backtest.selic_rate_annual = request.selic_rate_annual
        if request.use_real_selic is not None:
            config.backtest.use_real_selic = request.use_real_selic
        if request.selic_path is not None:
            config.backtest.selic_path = request.selic_path
        if request.selic_fallback_rate is not None:
            config.backtest.selic_fallback_rate = request.selic_fallback_rate
        if request.fee_rate is not None:
            config.backtest.fee_rate = request.fee_rate
        if request.fixed_fee is not None:
            config.backtest.fixed_fee = request.fixed_fee
        if request.buy_slippage is not None:
            config.backtest.buy_slippage = request.buy_slippage
        if request.sell_slippage is not None:
            config.backtest.sell_slippage = request.sell_slippage
        if request.execution_cost_model is not None:
            config.backtest.execution_cost_model = request.execution_cost_model
        if request.spread_bps is not None:
            config.backtest.spread_bps = request.spread_bps
        if request.impact_coefficient is not None:
            config.backtest.impact_coefficient = request.impact_coefficient
        if request.impact_fallback_bps is not None:
            config.backtest.impact_fallback_bps = request.impact_fallback_bps
        if request.max_impact_bps is not None:
            config.backtest.max_impact_bps = request.max_impact_bps
        if request.default_daily_volatility is not None:
            config.backtest.default_daily_volatility = request.default_daily_volatility
        if request.execution_volatility_window is not None:
            config.backtest.execution_volatility_window = request.execution_volatility_window
        if request.execution_calibration_path is not None:
            config.backtest.execution_calibration_path = request.execution_calibration_path
        if request.max_volume_participation is not None:
            config.backtest.max_volume_participation = request.max_volume_participation
        if request.allow_partial_fills is not None:
            config.backtest.allow_partial_fills = request.allow_partial_fills
        if request.min_fill_quantity is not None:
            config.backtest.min_fill_quantity = request.min_fill_quantity
        if request.data_manifest_path is not None:
            config.backtest.data_manifest_path = request.data_manifest_path
        if request.data_assurance_requirement is not None:
            config.backtest.data_assurance_requirement = request.data_assurance_requirement

        if request.benchmarks is not None:
            config.backtest.benchmarks = [
                BenchmarkConfig(ticker=ticker, name=ticker, enabled=True)
                for ticker in request.benchmarks
            ]
        if request.include_selic_benchmark is not None:
            config.backtest.include_selic_benchmark = request.include_selic_benchmark
        if request.include_buy_hold_benchmark is not None:
            config.backtest.include_buy_hold_benchmark = request.include_buy_hold_benchmark

        if any(
            value is not None
            for value in (
                request.base_bet,
                request.multiplier,
                request.drop_step,
                request.take_profit,
                request.max_layers,
            )
        ):
            for strategy_config in config.strategies:
                if request.base_bet is not None:
                    strategy_config.parameters["base_bet"] = request.base_bet
                if request.multiplier is not None:
                    strategy_config.parameters["multiplier"] = request.multiplier
                if request.drop_step is not None:
                    strategy_config.parameters["drop_step"] = request.drop_step
                if request.take_profit is not None:
                    strategy_config.parameters["take_profit"] = request.take_profit
                if request.max_layers is not None:
                    strategy_config.parameters["max_layers"] = request.max_layers

        return config

    @staticmethod
    def _request_cache_path(*, data_source: str, interval: str) -> str:
        """Avoid reusing a config cache after transport-level source overrides."""
        source_slug = "_".join(
            part
            for part in "".join(
                character.lower() if character.isalnum() else " " for character in data_source
            ).split()
            if part
        )
        interval_slug = "".join(character.lower() for character in interval if character.isalnum())
        return f"data/{source_slug or 'market'}_{interval_slug or 'bars'}.parquet"

    def _apply_execution_calibration(self, config: AppConfig) -> dict[str, Any] | None:
        path = config.backtest.execution_calibration_path
        if not path:
            return None
        profile = self.execution_calibration_service.load_profile(path)
        self.execution_calibration_service.apply_profile(config.backtest, profile)
        return {
            "calibration_id": profile["calibration_id"],
            "profile_path": profile["profile_path"],
            "profile_sha256": profile["profile_sha256"],
            "sample_count": profile["source"]["sample_count"],
            "validation": profile["validation"],
        }

    def _resolve_strategies(
        self,
        config: AppConfig,
        strategy_names: list[str] | None,
    ):
        strategies_to_run = config.strategies
        if strategy_names:
            strategies_to_run = [s for s in config.strategies if s.name in strategy_names]

        if not strategies_to_run:
            raise ValueError("No strategies to run")

        return strategies_to_run

    def _load_market_data(self, config: AppConfig, force_download: bool = False) -> pd.DataFrame:
        stdout_buffer = io.StringIO()
        with redirect_stdout(stdout_buffer):
            data = get_data(
                start=config.backtest.start_date,
                end=config.backtest.end_date,
                cache_path=config.backtest.cache_path,
                force_download=force_download,
                data_source=config.backtest.data_source,
                interval=config.backtest.data_interval,
            )
        for line in stdout_buffer.getvalue().splitlines():
            logger.info("market-data: %s", line)
        return data

    def _build_run_id(self) -> str:
        """Create a unique, sortable run identifier."""
        timestamp = datetime.now(UTC).strftime("%Y%m%dT%H%M%SZ")
        suffix = uuid4().hex[:8]
        return f"run_{timestamp}_{suffix}"

    def _build_config_snapshot(self, config: AppConfig) -> dict[str, Any]:
        """Serialize the resolved config after request overrides are applied."""
        return asdict(config)

    def _build_data_profile(
        self,
        config: AppConfig,
        data: pd.DataFrame,
        *,
        data_assurance: dict[str, Any],
        research_readiness: dict[str, Any],
    ) -> dict[str, Any]:
        """Capture a lightweight, reproducible description of the dataset."""
        index_name = getattr(data.index, "name", None)
        return {
            "asset": config.backtest.data_source,
            "interval": config.backtest.data_interval,
            "cache_path": config.backtest.cache_path,
            "row_count": len(data),
            "columns": list(data.columns),
            "index_name": index_name,
            "start_timestamp": data.index[0].isoformat(),
            "end_timestamp": data.index[-1].isoformat(),
            "data_fingerprint": self._build_data_fingerprint(data),
            "snapshot_format": "parquet",
            "assurance": data_assurance,
            "research_readiness": research_readiness,
            "calendar": inspect_calendar_coverage(
                data.index, asset=config.backtest.data_source
            ).to_dict(),
        }

    def _fingerprint_json(self, payload: dict[str, Any]) -> str:
        encoded = json.dumps(payload, sort_keys=True, separators=(",", ":"), default=str)
        return hashlib.sha256(encoded.encode("utf-8")).hexdigest()

    def _build_data_fingerprint(self, data: pd.DataFrame) -> str:
        """Build a stable fingerprint for the exact dataset used in the run."""
        hashed = pd.util.hash_pandas_object(data, index=True)
        return hashlib.sha256(hashed.values.tobytes()).hexdigest()

    def _build_response(
        self,
        *,
        config: AppConfig,
        strategies_to_run,
        data: pd.DataFrame,
        progress_callback: ProgressCallback | None = None,
        should_cancel: CancellationProbe | None = None,
    ) -> BacktestResponse:
        return self.response_serializer.build_response(
            config=config,
            strategies_to_run=strategies_to_run,
            data=data,
            strategy_runner=lambda resolved_config, resolved_strategies, resolved_data: (
                self._run_strategies(
                    resolved_config,
                    resolved_strategies,
                    resolved_data,
                    progress_callback=progress_callback,
                    should_cancel=should_cancel,
                )
            ),
            benchmark_loader=self._process_benchmarks,
        )

    def _run_strategies(
        self,
        config: AppConfig,
        strategies_to_run,
        data: pd.DataFrame,
        *,
        progress_callback: ProgressCallback | None = None,
        should_cancel: CancellationProbe | None = None,
    ) -> dict[str, Any]:
        results: dict[str, Any] = {}
        total_strategies = len(strategies_to_run)

        for index, strategy_config in enumerate(strategies_to_run, start=1):
            self._raise_if_cancelled(should_cancel)
            base_percent = 35.0
            percent = base_percent + (50.0 * (index - 1) / max(total_strategies, 1))
            self._emit_progress(
                progress_callback,
                phase="strategy",
                message=f"Running strategy {strategy_config.name} ({index}/{total_strategies}).",
                percent=percent,
                current_step=index,
                total_steps=total_strategies,
            )
            strategy = load_strategy(strategy_config)
            engine = BacktestEngine(
                initial_cash=config.backtest.initial_capital,
                apply_cash_yield=config.backtest.apply_cash_yield,
                selic_rate_annual=config.backtest.selic_rate_annual,
                yield_frequency=config.backtest.yield_frequency,
                use_real_selic=config.backtest.use_real_selic,
                selic_path=config.backtest.selic_path,
                selic_fallback_rate=config.backtest.selic_fallback_rate,
                fee_rate=config.backtest.fee_rate,
                fixed_fee=config.backtest.fixed_fee,
                buy_slippage=config.backtest.buy_slippage,
                sell_slippage=config.backtest.sell_slippage,
                execution_cost_model=config.backtest.execution_cost_model,
                spread_bps=config.backtest.spread_bps,
                impact_coefficient=config.backtest.impact_coefficient,
                impact_fallback_bps=config.backtest.impact_fallback_bps,
                max_impact_bps=config.backtest.max_impact_bps,
                default_daily_volatility=config.backtest.default_daily_volatility,
                execution_volatility_window=config.backtest.execution_volatility_window,
                asset=config.backtest.data_source,
                timeframe=config.backtest.data_interval,
                max_volume_participation=config.backtest.max_volume_participation,
                allow_partial_fills=config.backtest.allow_partial_fills,
                min_fill_quantity=config.backtest.min_fill_quantity,
            )

            result = engine.run(data, strategy)
            results[strategy_config.name] = self.response_serializer.build_strategy_result(
                strategy_name=strategy_config.name,
                result=result,
                initial_capital=config.backtest.initial_capital,
                data=data,
            )
            percent = 35.0 + (50.0 * index / max(total_strategies, 1))
            self._emit_progress(
                progress_callback,
                phase="strategy",
                message=f"Finished strategy {strategy_config.name}.",
                percent=percent,
                current_step=index,
                total_steps=total_strategies,
            )

        return results

    def _emit_progress(
        self,
        progress_callback: ProgressCallback | None,
        *,
        phase: str,
        message: str,
        percent: float,
        current_step: int | None = None,
        total_steps: int | None = None,
    ) -> None:
        if progress_callback is None:
            return

        payload: dict[str, Any] = {
            "phase": phase,
            "message": message,
            "percent": percent,
        }
        if current_step is not None:
            payload["current_step"] = current_step
        if total_steps is not None:
            payload["total_steps"] = total_steps
        progress_callback(payload)

    def _raise_if_cancelled(self, should_cancel: CancellationProbe | None) -> None:
        if should_cancel is not None and should_cancel():
            from src.investing_workbench.application.backtest_jobs import BacktestJobCancelledError

            raise BacktestJobCancelledError("Backtest run cancelled")

    def _process_benchmarks(self, config: AppConfig) -> dict[str, object]:
        benchmark_results: dict[str, object] = {}

        if not (
            config.backtest.benchmarks
            or config.backtest.include_selic_benchmark
            or config.backtest.include_buy_hold_benchmark
        ):
            return benchmark_results

        try:
            if config.backtest.benchmarks:
                enabled_benchmarks = [b for b in config.backtest.benchmarks if b.enabled]
                if enabled_benchmarks:
                    tickers = [b.ticker for b in enabled_benchmarks]
                    benchmark_data = get_benchmark_data(
                        tickers=tickers,
                        start_date=config.backtest.start_date,
                        end_date=config.backtest.end_date or datetime.now().strftime("%Y-%m-%d"),
                        initial_capital=config.backtest.initial_capital,
                        cache_dir=config.backtest.cache_path.replace("/btc_brl.parquet", ""),
                    )

                    for ticker, benchmark_data_frame in benchmark_data.items():
                        benchmark_config = next(b for b in enabled_benchmarks if b.ticker == ticker)
                        benchmark_results[benchmark_config.name] = (
                            self.response_serializer.serialize_benchmark(
                                name=benchmark_config.name,
                                ticker=ticker,
                                benchmark_data=benchmark_data_frame,
                            )
                        )

            if config.backtest.include_selic_benchmark:
                selic_data = get_selic_benchmark(
                    start_date=config.backtest.start_date,
                    end_date=config.backtest.end_date or datetime.now().strftime("%Y-%m-%d"),
                    initial_capital=config.backtest.initial_capital,
                    use_real_selic=config.backtest.use_real_selic,
                    selic_path=config.backtest.selic_path,
                    selic_fallback_rate=config.backtest.selic_fallback_rate,
                    cache_dir=config.backtest.cache_path.replace("/btc_brl.parquet", ""),
                )
                benchmark_results["SELIC"] = self.response_serializer.serialize_benchmark(
                    name="SELIC",
                    ticker="SELIC",
                    benchmark_data=selic_data,
                )
        except Exception:
            logger.exception("Failed to process benchmarks")

        return benchmark_results

    def _persist_run(
        self,
        *,
        run_id: str,
        request_payload: dict[str, Any],
        response: Any,
        config_path: str,
        config_snapshot: dict[str, Any],
        data_profile: dict[str, Any],
        data: pd.DataFrame,
        provenance: dict[str, object],
    ):
        benchmark_names = list(response.benchmarks.keys()) if response.benchmarks else []
        artifact_dir = self.runs_repository.base_dir / run_id
        manifest = RunManifest(
            run_id=run_id,
            created_at=datetime.now(UTC),
            config_path=config_path,
            artifact_dir=str(artifact_dir),
            strategy_names=list(response.results.keys()),
            benchmark_names=benchmark_names,
            request_payload=request_payload,
            data_info=response.data_info,
            config_snapshot_path=str(artifact_dir / "config_resolved.json"),
            data_profile_path=str(artifact_dir / "data_profile.json"),
            data_fingerprint=str(data_profile["data_fingerprint"]),
            data_snapshot_path=str(artifact_dir / "data_snapshot.parquet"),
            artifact_integrity_path=str(artifact_dir / "integrity.json"),
            config_fingerprint=self._fingerprint_json(config_snapshot),
            provenance=provenance,
        )
        report_html = self.report_builder.build(
            manifest=manifest.to_dict(),
            response_payload=response.model_dump(mode="json"),
            config_snapshot=config_snapshot,
            data_profile=data_profile,
        )
        return self.runs_repository.persist_run(
            manifest=manifest,
            response=response,
            config_snapshot=config_snapshot,
            data_profile=data_profile,
            data_snapshot=data,
            report_html=report_html,
        )
