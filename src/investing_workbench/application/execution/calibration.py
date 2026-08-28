"""Calibrate a square-root execution sensitivity model from observed fills."""

from __future__ import annotations

import hashlib
import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

import numpy as np
import pandas as pd

_SCHEMA_VERSION = "iwb.execution-calibration.v1"
_REQUIRED_COLUMNS = {
    "timestamp",
    "side",
    "reference_price",
    "fill_price",
    "quantity",
    "market_volume",
    "trailing_volatility",
}


class ExecutionCalibrationService:
    """Fit, validate, persist, and load execution-cost calibration profiles."""

    def calibrate(
        self,
        *,
        fills_path: Path | str,
        output_path: Path | str | None = None,
        minimum_samples: int = 30,
        overwrite: bool = False,
    ) -> dict[str, Any]:
        path = Path(fills_path).resolve()
        frame = self._read_fills(path)
        if len(frame) < minimum_samples:
            raise ValueError(
                f"Execution calibration requires at least {minimum_samples} valid fills; "
                f"observed {len(frame)}."
            )

        split = max(int(len(frame) * 0.8), minimum_samples - max(6, minimum_samples // 5))
        split = min(split, len(frame) - 6)
        train = frame.iloc[:split]
        holdout = frame.iloc[split:]
        intercept, coefficient = self._fit(train)
        train_prediction = self._predict(train, intercept, coefficient)
        holdout_prediction = self._predict(holdout, intercept, coefficient)
        fixed_baseline = float(train["adverse_cost_rate"].median())
        train_r2 = self._r_squared(train["adverse_cost_rate"], train_prediction)
        holdout_mae_bps = self._mae_bps(holdout["adverse_cost_rate"], holdout_prediction)
        baseline_mae_bps = self._mae_bps(
            holdout["adverse_cost_rate"], np.full(len(holdout), fixed_baseline)
        )
        improved = holdout_mae_bps < baseline_mae_bps
        residual_impact = (frame["adverse_cost_rate"] - intercept).clip(lower=0.0)

        profile = {
            "schema_version": _SCHEMA_VERSION,
            "calibration_id": self._calibration_id(path, frame),
            "created_at": datetime.now(UTC).isoformat(),
            "source": {
                "fills_path": str(path),
                "fills_sha256": self._sha256(path),
                "sample_count": len(frame),
                "start_timestamp": frame["timestamp"].iloc[0].isoformat(),
                "end_timestamp": frame["timestamp"].iloc[-1].isoformat(),
            },
            "split": {
                "method": "chronological_80_20",
                "train_samples": len(train),
                "holdout_samples": len(holdout),
            },
            "parameters": {
                "execution_cost_model": "square_root",
                "spread_bps": round(max(intercept, 0.0) * 20_000.0, 6),
                "impact_coefficient": round(max(coefficient, 0.0), 8),
                "impact_fallback_bps": round(
                    float(frame["adverse_cost_rate"].quantile(0.90) * 10_000.0), 6
                ),
                "max_impact_bps": round(float(residual_impact.quantile(0.99) * 10_000.0), 6),
                "default_daily_volatility": round(float(frame["trailing_volatility"].median()), 8),
                "max_volume_participation": round(
                    min(float(frame["participation_rate"].quantile(0.95)), 1.0), 8
                ),
            },
            "validation": {
                "status": "holdout_improved" if improved else "holdout_not_improved",
                "train_r_squared": round(train_r2, 8),
                "holdout_mae_bps": round(holdout_mae_bps, 6),
                "fixed_baseline_mae_bps": round(baseline_mae_bps, 6),
                "beats_fixed_baseline": improved,
            },
            "limitations": [
                "The profile describes the supplied fills and is not a guarantee of future costs.",
                "Recalibrate after material broker, venue, asset, order-size, or regime changes.",
            ],
        }
        if output_path is not None:
            target = Path(output_path)
            if target.exists() and not overwrite:
                raise FileExistsError(f"Execution calibration profile already exists: {target}")
            target.parent.mkdir(parents=True, exist_ok=True)
            temporary = target.with_suffix(f"{target.suffix}.tmp")
            temporary.write_text(json.dumps(profile, indent=2, sort_keys=True), encoding="utf-8")
            temporary.replace(target)
            profile["profile_path"] = str(target)
            profile["profile_sha256"] = self._sha256(target)
        return profile

    def load_profile(self, path: Path | str) -> dict[str, Any]:
        profile_path = Path(path)
        if not profile_path.is_file():
            raise FileNotFoundError(f"Execution calibration profile not found: {profile_path}")
        payload = json.loads(profile_path.read_text(encoding="utf-8"))
        if payload.get("schema_version") != _SCHEMA_VERSION:
            raise ValueError("Unsupported execution calibration schema")
        parameters = payload.get("parameters")
        if (
            not isinstance(parameters, dict)
            or parameters.get("execution_cost_model") != "square_root"
        ):
            raise ValueError("Execution calibration profile has invalid parameters")
        required = (
            "spread_bps",
            "impact_coefficient",
            "impact_fallback_bps",
            "max_impact_bps",
            "default_daily_volatility",
            "max_volume_participation",
        )
        for name in required:
            value = parameters.get(name)
            if not isinstance(value, (int, float)) or not np.isfinite(value) or value < 0:
                raise ValueError(f"Execution calibration parameter is invalid: {name}")
        source = payload.get("source")
        if not isinstance(source, dict):
            raise ValueError("Execution calibration profile has no source receipt")
        fills_path = Path(str(source.get("fills_path", "")))
        expected_sha = source.get("fills_sha256")
        if not fills_path.is_file() or expected_sha != self._sha256(fills_path):
            raise ValueError("Execution calibration source receipt no longer verifies")
        return {
            **payload,
            "profile_path": str(profile_path),
            "profile_sha256": self._sha256(profile_path),
        }

    @staticmethod
    def apply_profile(config: Any, profile: dict[str, Any]) -> None:
        """Apply validated values to a BacktestConfig-compatible object."""
        validation = profile.get("validation")
        if not isinstance(validation, dict) or not validation.get("beats_fixed_baseline"):
            raise ValueError("Execution calibration did not beat the fixed-cost holdout baseline")
        parameters = profile["parameters"]
        for name, value in parameters.items():
            setattr(config, name, value)

    def _read_fills(self, path: Path) -> pd.DataFrame:
        if not path.is_file():
            raise FileNotFoundError(f"Fill dataset not found: {path}")
        if path.suffix.lower() == ".csv":
            frame = pd.read_csv(path)
        elif path.suffix.lower() == ".parquet":
            frame = pd.read_parquet(path)
        else:
            raise ValueError("Fill calibration accepts CSV or Parquet files")
        missing = sorted(_REQUIRED_COLUMNS - set(frame.columns))
        if missing:
            raise ValueError(f"Fill dataset is missing columns: {', '.join(missing)}")

        normalized = frame.copy()
        normalized["timestamp"] = pd.to_datetime(normalized["timestamp"], errors="coerce", utc=True)
        normalized["side"] = normalized["side"].astype(str).str.lower()
        for column in (
            "reference_price",
            "fill_price",
            "quantity",
            "market_volume",
            "trailing_volatility",
        ):
            normalized[column] = pd.to_numeric(normalized[column], errors="coerce")
        normalized = normalized[
            normalized["side"].isin({"buy", "sell"})
            & normalized["timestamp"].notna()
            & (normalized["reference_price"] > 0)
            & (normalized["fill_price"] > 0)
            & (normalized["quantity"] > 0)
            & (normalized["market_volume"] > 0)
            & (normalized["trailing_volatility"] > 0)
        ].copy()
        direction = np.where(normalized["side"] == "buy", 1.0, -1.0)
        normalized["adverse_cost_rate"] = direction * (
            normalized["fill_price"] / normalized["reference_price"] - 1.0
        )
        normalized["participation_rate"] = normalized["quantity"] / normalized["market_volume"]
        normalized = normalized[
            (normalized["adverse_cost_rate"] >= 0)
            & (normalized["participation_rate"] > 0)
            & (normalized["participation_rate"] <= 1)
        ].sort_values("timestamp")
        return normalized.reset_index(drop=True)

    @staticmethod
    def _fit(frame: pd.DataFrame) -> tuple[float, float]:
        x = frame["trailing_volatility"].to_numpy() * np.sqrt(
            frame["participation_rate"].to_numpy()
        )
        y = frame["adverse_cost_rate"].to_numpy()
        design = np.column_stack([np.ones(len(x)), x])
        unconstrained, *_ = np.linalg.lstsq(design, y, rcond=None)
        candidates = [
            (max(float(y.mean()), 0.0), 0.0),
            (0.0, max(float(np.dot(x, y) / np.dot(x, x)), 0.0)),
        ]
        if bool(np.all(unconstrained >= 0)):
            candidates.append((float(unconstrained[0]), float(unconstrained[1])))
        return min(
            candidates,
            key=lambda values: float(np.square(y - (values[0] + values[1] * x)).sum()),
        )

    @staticmethod
    def _predict(frame: pd.DataFrame, intercept: float, coefficient: float) -> np.ndarray:
        x = frame["trailing_volatility"].to_numpy() * np.sqrt(
            frame["participation_rate"].to_numpy()
        )
        return intercept + coefficient * x

    @staticmethod
    def _r_squared(actual: pd.Series, predicted: np.ndarray) -> float:
        residual = float(np.square(actual.to_numpy() - predicted).sum())
        centered = float(np.square(actual.to_numpy() - actual.mean()).sum())
        return 0.0 if centered <= 0 else 1.0 - residual / centered

    @staticmethod
    def _mae_bps(actual: pd.Series, predicted: np.ndarray) -> float:
        return float(np.abs(actual.to_numpy() - predicted).mean() * 10_000.0)

    def _calibration_id(self, path: Path, frame: pd.DataFrame) -> str:
        digest = hashlib.sha256()
        digest.update(self._sha256(path).encode("ascii"))
        digest.update(str(len(frame)).encode("ascii"))
        return f"execution-calibration-{digest.hexdigest()[:16]}"

    @staticmethod
    def _sha256(path: Path) -> str:
        digest = hashlib.sha256()
        with path.open("rb") as handle:
            for chunk in iter(lambda: handle.read(1024 * 1024), b""):
                digest.update(chunk)
        return digest.hexdigest()


__all__ = ["ExecutionCalibrationService"]
