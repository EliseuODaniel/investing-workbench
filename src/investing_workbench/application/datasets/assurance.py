"""Audit exact market-data files against a temporal evidence manifest."""

from __future__ import annotations

import hashlib
import json
from datetime import UTC, datetime
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

import pandas as pd

from src.investing_workbench.domain.market_data import (
    DataAssuranceCheck,
    DataAssuranceLevel,
    DataAssuranceReport,
    DataAssuranceRequirement,
)

_SCHEMA_VERSION = "iwb.market-data-manifest.v1"
_LEVEL_RANK = {
    DataAssuranceLevel.UNVERIFIED: 0,
    DataAssuranceLevel.VENDOR_CURRENT: 1,
    DataAssuranceLevel.POINT_IN_TIME: 2,
    DataAssuranceLevel.AUTHORITATIVE_POINT_IN_TIME: 3,
}
_REQUIREMENT_RANK = {
    DataAssuranceRequirement.BEST_AVAILABLE: 0,
    DataAssuranceRequirement.POINT_IN_TIME: 2,
    DataAssuranceRequirement.AUTHORITATIVE_POINT_IN_TIME: 3,
}
_TEMPORAL_REVISION_POLICIES = {"append_only_vintages", "vendor_as_of"}
_TEMPORAL_UNIVERSE_POLICIES = {"point_in_time_membership", "single_instrument"}
_AUTHORITATIVE_SOURCE_TYPES = {"official_exchange", "licensed_vendor"}
_OFFICIAL_SOURCE_DOMAINS = (
    "b3.com.br",
    "bcb.gov.br",
    "cvm.gov.br",
    "tesourotransparente.gov.br",
)


class MarketDataAssuranceService:
    """Create and validate deterministic receipts without trusting labels alone."""

    def audit_path(
        self,
        *,
        data_path: Path | str,
        manifest_path: Path | str | None = None,
        requirement: str = DataAssuranceRequirement.BEST_AVAILABLE.value,
        expected_interval: str | None = None,
        expected_asset: str | None = None,
        enforce: bool = False,
    ) -> dict[str, Any]:
        path = Path(data_path)
        dataframe = self._read_dataframe(path) if path.exists() else None
        report = self.audit_frame(
            dataframe=dataframe,
            data_path=path,
            manifest_path=manifest_path,
            requirement=requirement,
            expected_interval=expected_interval,
            expected_asset=expected_asset,
        )
        if enforce and not report.requirement_met:
            raise ValueError(self._failure_message(report))
        return report.to_dict()

    def audit_frame(
        self,
        *,
        dataframe: pd.DataFrame | None,
        data_path: Path | str,
        manifest_path: Path | str | None = None,
        requirement: str = DataAssuranceRequirement.BEST_AVAILABLE.value,
        expected_interval: str | None = None,
        expected_asset: str | None = None,
    ) -> DataAssuranceReport:
        required = DataAssuranceRequirement(requirement)
        path = Path(data_path)
        resolved_manifest_path = (
            Path(manifest_path) if manifest_path else Path(f"{path}.manifest.json")
        )
        checks: list[DataAssuranceCheck] = []
        limitations: list[str] = []

        if not path.exists() and dataframe is not None and not dataframe.empty:
            checks.append(
                self._check(
                    "dataset_file",
                    "warning",
                    "Loaded data exists in memory, but no source file receipt is available.",
                )
            )
        elif not path.exists():
            checks.append(self._check("dataset_file", "failed", "Dataset file does not exist."))
        else:
            checks.append(self._check("dataset_file", "passed", "Dataset file is readable."))
            self._check_loaded_frame_identity(path, dataframe, checks)

        if not resolved_manifest_path.exists():
            checks.append(
                self._check(
                    "temporal_manifest",
                    "missing",
                    "No temporal evidence manifest accompanies this dataset.",
                )
            )
            limitations.append(
                "The upstream history may contain later revisions or current-constituent bias."
            )
            return self._report(
                required=required,
                observed=DataAssuranceLevel.UNVERIFIED,
                manifest_path=None,
                checks=checks,
                limitations=limitations,
            )

        try:
            payload = json.loads(resolved_manifest_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            checks.append(
                self._check(
                    "temporal_manifest",
                    "failed",
                    "Temporal manifest is not valid JSON.",
                    error=type(exc).__name__,
                )
            )
            return self._report(
                required=required,
                observed=DataAssuranceLevel.UNVERIFIED,
                manifest_path=resolved_manifest_path,
                checks=checks,
                limitations=("The manifest could not be independently evaluated.",),
            )

        observed = self._parse_level(payload.get("assurance_level"), checks)
        self._check_schema(payload, checks)
        self._check_checksum(path, payload, checks)
        self._check_source_receipt(
            payload, observed, checks, manifest_dir=resolved_manifest_path.parent
        )
        self._check_temporal_policies(payload, observed, checks)
        self._check_coverage(dataframe, payload, checks)
        self._check_interval(payload, expected_interval, checks)
        self._check_asset(payload, expected_asset, checks)
        self._check_availability(dataframe, payload, observed, checks)

        if observed in {
            DataAssuranceLevel.UNVERIFIED,
            DataAssuranceLevel.VENDOR_CURRENT,
        }:
            limitations.append(
                "This dataset does not prove what values or constituents were available "
                "historically."
            )
        if payload.get("source_type") not in _AUTHORITATIVE_SOURCE_TYPES:
            limitations.append(
                "The declared source is not an official exchange or identified licensed vendor."
            )
        elif payload.get("source_type") == "licensed_vendor":
            limitations.append(
                "The delivery receipt checksum is verified, but vendor identity is not "
                "cryptographically attested by this local application."
            )
        if payload.get("price_adjustment") == "raw" and payload.get(
            "corporate_action_policy"
        ) not in {"point_in_time_events", "official_events"}:
            limitations.append(
                "Raw prices do not provide complete economic returns without point-in-time "
                "corporate actions."
            )
        notes = payload.get("notes")
        if isinstance(notes, list):
            limitations.extend(str(note) for note in notes if note)
        return self._report(
            required=required,
            observed=observed,
            manifest_path=resolved_manifest_path,
            checks=checks,
            limitations=limitations,
        )

    def write_template(
        self,
        *,
        data_path: Path | str,
        output_path: Path | str | None = None,
        overwrite: bool = False,
    ) -> dict[str, Any]:
        """Write an explicitly unverified template; editing it does not bypass audit checks."""
        path = Path(data_path)
        if not path.exists():
            raise FileNotFoundError(f"Dataset not found: {path}")
        target = Path(output_path) if output_path else Path(f"{path}.manifest.json")
        if target.exists() and not overwrite:
            raise FileExistsError(f"Manifest already exists: {target}")
        dataframe = self._read_dataframe(path)
        start, end = self._bounds(dataframe)
        payload = {
            "schema_version": _SCHEMA_VERSION,
            "dataset_id": path.stem,
            "assurance_level": DataAssuranceLevel.UNVERIFIED.value,
            "source_name": "replace-with-source-name",
            "source_type": "user_supplied",
            "source_uri": "replace-with-source-receipt",
            "source_version": "replace-with-vintage-or-release-id",
            "asset": "replace-with-exact-ticker-or-series-id",
            "retrieved_at": datetime.now(UTC).isoformat(),
            "coverage": {"start": start, "end": end},
            "revision_policy": "latest_only",
            "survivorship_policy": "current_constituents",
            "price_adjustment": "unknown",
            "bar_interval": "replace-with-source-interval",
            "availability_timestamp_column": None,
            "dataset_sha256": self._sha256(path),
            "delivery_receipt_path": None,
            "delivery_receipt_sha256": None,
            "source_archive_path": None,
            "source_archive_sha256": None,
            "notes": [
                "A template is not assurance. Change the level only when source receipts and "
                "temporal fields satisfy the audit."
            ],
        }
        target.parent.mkdir(parents=True, exist_ok=True)
        temporary = target.with_suffix(f"{target.suffix}.tmp")
        temporary.write_text(json.dumps(payload, indent=2, sort_keys=True), encoding="utf-8")
        temporary.replace(target)
        return {"manifest_path": str(target), "manifest": payload}

    @staticmethod
    def _read_dataframe(path: Path) -> pd.DataFrame:
        if path.suffix.lower() == ".parquet":
            frame = pd.read_parquet(path)
        elif path.suffix.lower() == ".csv":
            frame = pd.read_csv(path)
        else:
            raise ValueError("Only CSV and Parquet datasets can be audited")
        if "Date" in frame.columns:
            frame["Date"] = pd.to_datetime(frame["Date"], errors="coerce", utc=True)
            frame = frame.set_index("Date")
        return frame

    def _report(
        self,
        *,
        required: DataAssuranceRequirement,
        observed: DataAssuranceLevel,
        manifest_path: Path | None,
        checks: list[DataAssuranceCheck],
        limitations: list[str] | tuple[str, ...],
    ) -> DataAssuranceReport:
        hard_failure = any(check.status in {"failed", "missing"} for check in checks)
        requirement_met = (
            not hard_failure and _LEVEL_RANK[observed] >= _REQUIREMENT_RANK[required]
        ) or (
            required == DataAssuranceRequirement.BEST_AVAILABLE
            and not any(check.status == "failed" for check in checks)
        )
        status = "passed" if requirement_met and not hard_failure else "warning"
        if required != DataAssuranceRequirement.BEST_AVAILABLE and not requirement_met:
            status = "failed"
        return DataAssuranceReport(
            status=status,
            requirement=required.value,
            observed_level=observed.value,
            requirement_met=requirement_met,
            manifest_path=str(manifest_path) if manifest_path else None,
            checks=tuple(checks),
            limitations=tuple(dict.fromkeys(limitations)),
        )

    @staticmethod
    def _parse_level(value: Any, checks: list[DataAssuranceCheck]) -> DataAssuranceLevel:
        try:
            level = DataAssuranceLevel(str(value))
        except ValueError:
            checks.append(
                MarketDataAssuranceService._check(
                    "assurance_level", "failed", "Manifest assurance_level is unsupported."
                )
            )
            return DataAssuranceLevel.UNVERIFIED
        checks.append(
            MarketDataAssuranceService._check(
                "assurance_level", "passed", f"Manifest declares {level.value}."
            )
        )
        return level

    @staticmethod
    def _check_schema(payload: dict[str, Any], checks: list[DataAssuranceCheck]) -> None:
        matches = payload.get("schema_version") == _SCHEMA_VERSION
        checks.append(
            MarketDataAssuranceService._check(
                "schema_version",
                "passed" if matches else "failed",
                "Manifest schema is supported." if matches else "Manifest schema is unsupported.",
                observed=payload.get("schema_version"),
                expected=_SCHEMA_VERSION,
            )
        )

    def _check_checksum(
        self, path: Path, payload: dict[str, Any], checks: list[DataAssuranceCheck]
    ) -> None:
        expected = payload.get("dataset_sha256")
        actual = self._sha256(path) if path.exists() else None
        matches = bool(expected) and expected == actual
        checks.append(
            self._check(
                "dataset_checksum",
                "passed" if matches else "failed",
                (
                    "Dataset checksum matches the receipt."
                    if matches
                    else "Dataset checksum does not match the receipt."
                ),
                expected=expected,
                actual=actual,
            )
        )

    def _check_loaded_frame_identity(
        self,
        path: Path,
        dataframe: pd.DataFrame | None,
        checks: list[DataAssuranceCheck],
    ) -> None:
        if dataframe is None or dataframe.empty:
            return
        try:
            source = self._read_dataframe(path).copy()
            loaded = dataframe.copy()
            source.index = pd.to_datetime(source.index, errors="raise", utc=True)
            loaded.index = pd.to_datetime(loaded.index, errors="raise", utc=True)
            if not set(loaded.columns).issubset(source.columns):
                raise ValueError("loaded frame contains columns absent from source")
            source_slice = source.reindex(loaded.index)[list(loaded.columns)]
            pd.testing.assert_frame_equal(
                loaded.sort_index(),
                source_slice.sort_index(),
                check_dtype=False,
                check_freq=False,
                check_names=False,
                rtol=0.0,
                atol=0.0,
            )
        except (OSError, ValueError, KeyError, AssertionError) as exc:
            checks.append(
                self._check(
                    "loaded_frame_identity",
                    "failed",
                    "The loaded simulation frame does not exactly match the receipted dataset.",
                    error=type(exc).__name__,
                )
            )
            return
        checks.append(
            self._check(
                "loaded_frame_identity",
                "passed",
                "The loaded simulation frame exactly matches the receipted dataset subset.",
                row_count=len(loaded),
            )
        )

    def _check_source_receipt(
        self,
        payload: dict[str, Any],
        observed: DataAssuranceLevel,
        checks: list[DataAssuranceCheck],
        *,
        manifest_dir: Path,
    ) -> None:
        required_fields = ("source_name", "source_uri", "source_version", "retrieved_at")
        missing = [field for field in required_fields if not payload.get(field)]
        authoritative_claim = observed == DataAssuranceLevel.AUTHORITATIVE_POINT_IN_TIME
        source_type = payload.get("source_type")
        retrieved_at_valid = self._is_timezone_aware_timestamp(payload.get("retrieved_at"))
        source_specific_valid = True
        source_details: dict[str, Any] = {}
        if authoritative_claim and source_type == "official_exchange":
            hostname = (urlparse(str(payload.get("source_uri", ""))).hostname or "").lower()
            official_domain = any(
                hostname == domain or hostname.endswith(f".{domain}")
                for domain in _OFFICIAL_SOURCE_DOMAINS
            )
            archive_value = payload.get("source_archive_path")
            archive_path = Path(str(archive_value)) if archive_value else None
            if archive_path is not None and not archive_path.is_absolute():
                archive_path = manifest_dir / archive_path
            expected_archive_sha = payload.get("source_archive_sha256")
            actual_archive_sha = (
                self._sha256(archive_path)
                if archive_path is not None and archive_path.is_file()
                else None
            )
            source_specific_valid = (
                official_domain
                and bool(expected_archive_sha)
                and (expected_archive_sha == actual_archive_sha)
            )
            source_details.update(
                {
                    "official_hostname": hostname,
                    "source_archive_path": str(archive_path) if archive_path else None,
                    "source_archive_sha256_expected": expected_archive_sha,
                    "source_archive_sha256_actual": actual_archive_sha,
                }
            )
        elif authoritative_claim and source_type == "licensed_vendor":
            receipt_value = payload.get("delivery_receipt_path")
            receipt_path = Path(str(receipt_value)) if receipt_value else None
            if receipt_path is not None and not receipt_path.is_absolute():
                receipt_path = manifest_dir / receipt_path
            expected_receipt_sha = payload.get("delivery_receipt_sha256")
            actual_receipt_sha = (
                self._sha256(receipt_path)
                if receipt_path is not None and receipt_path.is_file()
                else None
            )
            source_specific_valid = bool(expected_receipt_sha) and (
                expected_receipt_sha == actual_receipt_sha
            )
            source_details.update(
                {
                    "delivery_receipt_path": str(receipt_path) if receipt_path else None,
                    "delivery_receipt_sha256_expected": expected_receipt_sha,
                    "delivery_receipt_sha256_actual": actual_receipt_sha,
                }
            )
        elif authoritative_claim:
            source_specific_valid = False
        valid = (
            not missing
            and retrieved_at_valid
            and (not authoritative_claim or source_type in _AUTHORITATIVE_SOURCE_TYPES)
            and source_specific_valid
        )
        checks.append(
            self._check(
                "source_receipt",
                "passed" if valid else "failed",
                (
                    "Source receipt is complete."
                    if valid
                    else "Source receipt is incomplete or cannot support the authoritative claim."
                ),
                source_type=source_type,
                missing_fields=missing,
                retrieved_at_valid=retrieved_at_valid,
                **source_details,
            )
        )

    @staticmethod
    def _is_timezone_aware_timestamp(value: Any) -> bool:
        try:
            parsed = datetime.fromisoformat(str(value).replace("Z", "+00:00"))
        except ValueError:
            return False
        return parsed.tzinfo is not None

    def _check_temporal_policies(
        self,
        payload: dict[str, Any],
        observed: DataAssuranceLevel,
        checks: list[DataAssuranceCheck],
    ) -> None:
        if _LEVEL_RANK[observed] < _LEVEL_RANK[DataAssuranceLevel.POINT_IN_TIME]:
            return
        revision = payload.get("revision_policy")
        universe = payload.get("survivorship_policy")
        checks.append(
            self._check(
                "revision_policy",
                "passed" if revision in _TEMPORAL_REVISION_POLICIES else "failed",
                (
                    "Revision policy preserves historical vintages."
                    if revision in _TEMPORAL_REVISION_POLICIES
                    else "Revision policy does not preserve historical vintages."
                ),
                observed=revision,
            )
        )
        checks.append(
            self._check(
                "survivorship_policy",
                "passed" if universe in _TEMPORAL_UNIVERSE_POLICIES else "failed",
                (
                    "Universe policy avoids current-constituent substitution."
                    if universe in _TEMPORAL_UNIVERSE_POLICIES
                    else "Universe policy permits survivorship bias."
                ),
                observed=universe,
            )
        )

    def _check_coverage(
        self,
        dataframe: pd.DataFrame | None,
        payload: dict[str, Any],
        checks: list[DataAssuranceCheck],
    ) -> None:
        start, end = self._bounds(dataframe)
        coverage = payload.get("coverage")
        coverage = coverage if isinstance(coverage, dict) else {}
        try:
            covered = (
                start is not None
                and end is not None
                and pd.Timestamp(coverage.get("start")) <= pd.Timestamp(start)
                and pd.Timestamp(coverage.get("end")) >= pd.Timestamp(end)
            )
        except (TypeError, ValueError):
            covered = False
        checks.append(
            self._check(
                "coverage",
                "passed" if covered else "failed",
                (
                    "Manifest coverage contains the audited frame."
                    if covered
                    else "Manifest coverage does not contain the audited frame."
                ),
                frame_start=start,
                frame_end=end,
                declared=coverage,
            )
        )

    def _check_availability(
        self,
        dataframe: pd.DataFrame | None,
        payload: dict[str, Any],
        observed: DataAssuranceLevel,
        checks: list[DataAssuranceCheck],
    ) -> None:
        if _LEVEL_RANK[observed] < _LEVEL_RANK[DataAssuranceLevel.POINT_IN_TIME]:
            return
        column = payload.get("availability_timestamp_column")
        if dataframe is None or not column or column not in dataframe.columns:
            checks.append(
                self._check(
                    "observation_availability",
                    "failed",
                    "Point-in-time data requires an availability timestamp column.",
                    column=column,
                )
            )
            return
        if not isinstance(dataframe.index, pd.DatetimeIndex):
            checks.append(
                self._check(
                    "observation_availability",
                    "failed",
                    "Point-in-time availability requires a DatetimeIndex.",
                )
            )
            return
        available = pd.to_datetime(dataframe[column], errors="coerce", utc=True)
        decision_deadline = pd.Series(dataframe.index, index=dataframe.index).shift(-1)
        deadline = pd.to_datetime(decision_deadline, errors="coerce", utc=True)
        comparable = available.notna() & deadline.notna()
        violations = int((available[comparable] > deadline[comparable]).sum())
        invalid = int(available.isna().sum())
        valid = bool(comparable.any()) and violations == 0 and invalid == 0
        checks.append(
            self._check(
                "observation_availability",
                "passed" if valid else "failed",
                (
                    "Every observation was available no later than the next decision bar."
                    if valid
                    else "One or more observations lack timely availability evidence."
                ),
                column=column,
                violations=violations,
                invalid_timestamps=invalid,
                evaluated_rows=int(comparable.sum()),
            )
        )

    def _check_interval(
        self,
        payload: dict[str, Any],
        expected_interval: str | None,
        checks: list[DataAssuranceCheck],
    ) -> None:
        if expected_interval is None:
            return
        observed = payload.get("bar_interval")
        matches = observed == expected_interval
        checks.append(
            self._check(
                "bar_interval",
                "passed" if matches else "failed",
                (
                    "Manifest bar interval matches the simulation request."
                    if matches
                    else "Manifest bar interval differs from the simulation request."
                ),
                expected=expected_interval,
                observed=observed,
            )
        )

    def _check_asset(
        self,
        payload: dict[str, Any],
        expected_asset: str | None,
        checks: list[DataAssuranceCheck],
    ) -> None:
        if expected_asset is None:
            return
        observed = payload.get("asset") or payload.get("ticker")

        def normalize(value: object) -> str:
            return str(value or "").upper().removesuffix(".SA")

        matches = normalize(observed) == normalize(expected_asset)
        checks.append(
            self._check(
                "asset_identity",
                "passed" if matches else "failed",
                (
                    "Manifest asset matches the simulation request."
                    if matches
                    else "Manifest asset differs from the simulation request."
                ),
                expected=expected_asset,
                observed=observed,
            )
        )

    @staticmethod
    def _bounds(dataframe: pd.DataFrame | None) -> tuple[str | None, str | None]:
        if (
            dataframe is None
            or dataframe.empty
            or not isinstance(dataframe.index, pd.DatetimeIndex)
        ):
            return None, None
        return dataframe.index.min().isoformat(), dataframe.index.max().isoformat()

    @staticmethod
    def _sha256(path: Path) -> str:
        digest = hashlib.sha256()
        with path.open("rb") as handle:
            for chunk in iter(lambda: handle.read(1024 * 1024), b""):
                digest.update(chunk)
        return digest.hexdigest()

    @staticmethod
    def _check(check_id: str, status: str, message: str, **details: Any) -> DataAssuranceCheck:
        return DataAssuranceCheck(
            check_id=check_id,
            status=status,
            message=message,
            details=details,
        )

    @staticmethod
    def _failure_message(report: DataAssuranceReport) -> str:
        failures = [
            check.check_id for check in report.checks if check.status in {"failed", "missing"}
        ]
        return (
            f"Data assurance requirement '{report.requirement}' was not met "
            f"(observed '{report.observed_level}'; failed checks: "
            f"{', '.join(failures) or 'level'})."
        )


__all__ = ["MarketDataAssuranceService"]
