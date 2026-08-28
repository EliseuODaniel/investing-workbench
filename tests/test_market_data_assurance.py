"""Point-in-time and survivorship evidence gates."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

import pandas as pd
import pytest

from src.config import AppConfig
from src.investing_workbench.application.datasets import MarketDataAssuranceService
from src.investing_workbench.application.runs import RunBacktestService


def _dataset(path: Path) -> None:
    pd.DataFrame(
        {
            "Open": [10.0, 10.5, 11.0],
            "High": [10.7, 11.2, 11.5],
            "Low": [9.8, 10.3, 10.8],
            "Close": [10.5, 11.0, 11.2],
            "Volume": [1_000.0, 1_200.0, 1_100.0],
            "Available At": [
                "2024-01-02T21:00:00Z",
                "2024-01-03T21:00:00Z",
                "2024-01-04T21:00:00Z",
            ],
        },
        index=pd.DatetimeIndex(
            pd.to_datetime(["2024-01-02", "2024-01-03", "2024-01-04"], utc=True),
            name="Date",
        ),
    ).to_parquet(path)


def _authoritative_manifest(service: MarketDataAssuranceService, path: Path) -> Path:
    created = service.write_template(data_path=path)
    manifest_path = Path(created["manifest_path"])
    payload = json.loads(manifest_path.read_text(encoding="utf-8"))
    delivery_receipt = path.parent / "vendor-delivery.receipt"
    delivery_receipt.write_text("vendor delivery 2024-01-05", encoding="utf-8")
    payload.update(
        {
            "assurance_level": "authoritative_point_in_time",
            "source_name": "B3 licensed historical feed",
            "source_type": "licensed_vendor",
            "source_uri": "vendor-receipt://delivery/2024-01-05",
            "source_version": "delivery-2024-01-05",
            "asset": "PETR4",
            "revision_policy": "append_only_vintages",
            "survivorship_policy": "single_instrument",
            "price_adjustment": "raw",
            "bar_interval": "1d",
            "availability_timestamp_column": "Available At",
            "delivery_receipt_path": delivery_receipt.name,
            "delivery_receipt_sha256": hashlib.sha256(delivery_receipt.read_bytes()).hexdigest(),
        }
    )
    manifest_path.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    return manifest_path


def test_authoritative_temporal_manifest_passes_every_gate(tmp_path: Path) -> None:
    path = tmp_path / "asset.parquet"
    _dataset(path)
    service = MarketDataAssuranceService()
    manifest_path = _authoritative_manifest(service, path)

    report = service.audit_path(
        data_path=path,
        manifest_path=manifest_path,
        requirement="authoritative_point_in_time",
        expected_interval="1d",
        expected_asset="PETR4.SA",
    )

    assert report["status"] == "passed"
    assert report["requirement_met"] is True
    assert report["observed_level"] == "authoritative_point_in_time"
    assert all(check["status"] == "passed" for check in report["checks"])


def test_checksum_mutation_invalidates_temporal_receipt(tmp_path: Path) -> None:
    path = tmp_path / "asset.parquet"
    _dataset(path)
    service = MarketDataAssuranceService()
    manifest_path = _authoritative_manifest(service, path)
    changed = pd.read_parquet(path)
    changed.loc[changed.index[0], "Close"] = 999.0
    changed.to_parquet(path)

    report = service.audit_path(
        data_path=path,
        manifest_path=manifest_path,
        requirement="point_in_time",
    )

    assert report["status"] == "failed"
    checksum = next(check for check in report["checks"] if check["check_id"] == "dataset_checksum")
    assert checksum["status"] == "failed"


def test_point_in_time_claim_rejects_current_constituent_policy(tmp_path: Path) -> None:
    path = tmp_path / "asset.parquet"
    _dataset(path)
    service = MarketDataAssuranceService()
    manifest_path = _authoritative_manifest(service, path)
    payload = json.loads(manifest_path.read_text(encoding="utf-8"))
    payload["survivorship_policy"] = "current_constituents"
    manifest_path.write_text(json.dumps(payload), encoding="utf-8")

    report = service.audit_path(
        data_path=path,
        manifest_path=manifest_path,
        requirement="point_in_time",
    )

    assert report["requirement_met"] is False
    policy = next(check for check in report["checks"] if check["check_id"] == "survivorship_policy")
    assert policy["status"] == "failed"


def test_best_available_reports_missing_manifest_without_false_certification(
    tmp_path: Path,
) -> None:
    path = tmp_path / "asset.parquet"
    _dataset(path)

    report = MarketDataAssuranceService().audit_path(data_path=path)

    assert report["status"] == "warning"
    assert report["requirement_met"] is True
    assert report["observed_level"] == "unverified"
    assert report["limitations"]


def test_audit_rejects_a_loaded_frame_from_a_different_source_receipt(
    tmp_path: Path,
) -> None:
    path = tmp_path / "asset.parquet"
    _dataset(path)
    loaded = pd.read_parquet(path)
    loaded.loc[loaded.index[0], "Close"] = 999.0

    report = (
        MarketDataAssuranceService()
        .audit_frame(
            dataframe=loaded,
            data_path=path,
            requirement="best_available",
        )
        .to_dict()
    )

    assert report["requirement_met"] is False
    identity = next(
        check for check in report["checks"] if check["check_id"] == "loaded_frame_identity"
    )
    assert identity["status"] == "failed"


def test_force_download_refuses_to_overwrite_a_receipted_dataset() -> None:
    config = AppConfig.from_file("configs/test.yaml")
    config.backtest.data_manifest_path = "data/receipted.manifest.json"

    with pytest.raises(ValueError, match="cannot overwrite a receipted dataset"):
        RunBacktestService().run_with_config(
            config=config,
            config_path="configs/test.yaml",
            force_download=True,
        )
