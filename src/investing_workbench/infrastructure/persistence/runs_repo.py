"""Persistence for run artifacts and manifests."""

from __future__ import annotations

import csv
import hashlib
import io
import json
import shutil
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Any, cast

import pandas as pd
from pydantic import BaseModel

from src.investing_workbench.domain.runs import RunManifest


@dataclass(slots=True)
class PersistedRunArtifacts:
    """Paths generated for a persisted run."""

    artifact_dir: Path
    manifest_path: Path
    response_path: Path
    config_snapshot_path: Path
    data_profile_path: Path
    data_snapshot_path: Path
    report_path: Path
    artifact_integrity_path: Path


class LocalRunsRepository:
    """Store run manifests and serialized responses on local disk."""

    def __init__(self, base_dir: Path | str = "runs") -> None:
        self.base_dir = Path(base_dir)

    def persist_run(
        self,
        *,
        manifest: RunManifest,
        response: BaseModel,
        config_snapshot: dict[str, Any],
        data_profile: dict[str, Any],
        data_snapshot: pd.DataFrame,
        report_html: str,
    ) -> PersistedRunArtifacts:
        """Persist a new immutable run bundle and its integrity receipt."""
        artifact_dir = self.base_dir / manifest.run_id
        if artifact_dir.exists():
            raise FileExistsError(
                f"Run artifacts already exist and are immutable: {manifest.run_id}"
            )
        self.base_dir.mkdir(parents=True, exist_ok=True)
        temporary_dir = Path(tempfile.mkdtemp(prefix=f".{manifest.run_id}-", dir=self.base_dir))
        try:
            (temporary_dir / "manifest.json").write_text(
                json.dumps(manifest.to_dict(), indent=2, sort_keys=True), encoding="utf-8"
            )
            (temporary_dir / "response.json").write_text(
                json.dumps(response.model_dump(mode="json"), indent=2, sort_keys=True),
                encoding="utf-8",
            )
            (temporary_dir / "config_resolved.json").write_text(
                json.dumps(config_snapshot, indent=2, sort_keys=True), encoding="utf-8"
            )
            (temporary_dir / "data_profile.json").write_text(
                json.dumps(data_profile, indent=2, sort_keys=True), encoding="utf-8"
            )
            data_snapshot.to_parquet(temporary_dir / "data_snapshot.parquet", index=True)
            (temporary_dir / "report.html").write_text(report_html, encoding="utf-8")
            tracked = (
                "manifest.json",
                "response.json",
                "config_resolved.json",
                "data_profile.json",
                "data_snapshot.parquet",
                "report.html",
            )
            integrity = {
                "schema_version": 1,
                "algorithm": "sha256",
                "files": {name: self._sha256_file(temporary_dir / name) for name in tracked},
            }
            (temporary_dir / "integrity.json").write_text(
                json.dumps(integrity, indent=2, sort_keys=True), encoding="utf-8"
            )
            temporary_dir.rename(artifact_dir)
        except Exception:
            shutil.rmtree(temporary_dir, ignore_errors=True)
            raise

        manifest_path = artifact_dir / "manifest.json"
        response_path = artifact_dir / "response.json"
        config_snapshot_path = artifact_dir / "config_resolved.json"
        data_profile_path = artifact_dir / "data_profile.json"
        data_snapshot_path = artifact_dir / "data_snapshot.parquet"
        report_path = artifact_dir / "report.html"
        artifact_integrity_path = artifact_dir / "integrity.json"

        return PersistedRunArtifacts(
            artifact_dir=artifact_dir,
            manifest_path=manifest_path,
            response_path=response_path,
            config_snapshot_path=config_snapshot_path,
            data_profile_path=data_profile_path,
            data_snapshot_path=data_snapshot_path,
            report_path=report_path,
            artifact_integrity_path=artifact_integrity_path,
        )

    @staticmethod
    def _sha256_file(path: Path) -> str:
        digest = hashlib.sha256()
        with path.open("rb") as handle:
            for chunk in iter(lambda: handle.read(1024 * 1024), b""):
                digest.update(chunk)
        return digest.hexdigest()

    def verify_run_integrity(self, run_id: str) -> dict[str, object]:
        """Verify every tracked artifact; legacy bundles report unavailable integrity."""
        artifact_dir = self.base_dir / run_id
        integrity_path = artifact_dir / "integrity.json"
        if not integrity_path.exists():
            return {"status": "unavailable", "verified": False, "files": {}}
        receipt = json.loads(integrity_path.read_text(encoding="utf-8"))
        expected = cast(dict[str, str], receipt.get("files", {}))
        actual: dict[str, dict[str, object]] = {}
        verified = True
        for name, checksum in expected.items():
            path = artifact_dir / name
            observed = self._sha256_file(path) if path.exists() else None
            matches = observed == checksum
            actual[name] = {
                "expected_sha256": checksum,
                "actual_sha256": observed,
                "matches": matches,
            }
            verified = verified and matches
        return {
            "status": "verified" if verified else "failed",
            "verified": verified,
            "files": actual,
        }

    def get_data_snapshot(self, run_id: str) -> pd.DataFrame:
        """Load the exact dataframe frozen for a run."""
        snapshot_path = self.base_dir / run_id / "data_snapshot.parquet"
        if not snapshot_path.exists():
            raise FileNotFoundError(f"Run data snapshot not found: {run_id}")
        return pd.read_parquet(snapshot_path)

    def get_manifest(self, run_id: str) -> dict[str, object]:
        """Load a persisted manifest by run id."""
        manifest_path = self.base_dir / run_id / "manifest.json"
        if not manifest_path.exists():
            raise FileNotFoundError(f"Run manifest not found: {run_id}")
        return json.loads(manifest_path.read_text(encoding="utf-8"))

    def get_response_payload(self, run_id: str) -> dict[str, object]:
        """Load a persisted response payload by run id."""
        response_path = self.base_dir / run_id / "response.json"
        if not response_path.exists():
            raise FileNotFoundError(f"Run response not found: {run_id}")
        return json.loads(response_path.read_text(encoding="utf-8"))

    def get_config_snapshot(self, run_id: str) -> dict[str, object]:
        """Load the resolved config snapshot for a persisted run."""
        config_snapshot_path = self.base_dir / run_id / "config_resolved.json"
        if not config_snapshot_path.exists():
            raise FileNotFoundError(f"Run config snapshot not found: {run_id}")
        return json.loads(config_snapshot_path.read_text(encoding="utf-8"))

    def get_data_profile(self, run_id: str) -> dict[str, object]:
        """Load the dataset profile for a persisted run."""
        data_profile_path = self.base_dir / run_id / "data_profile.json"
        if not data_profile_path.exists():
            raise FileNotFoundError(f"Run data profile not found: {run_id}")
        return json.loads(data_profile_path.read_text(encoding="utf-8"))

    def list_runs(self) -> list[dict[str, object]]:
        """List persisted runs ordered from newest to oldest."""
        if not self.base_dir.exists():
            return []

        manifests: list[dict[str, object]] = []
        for manifest_path in sorted(self.base_dir.glob("*/manifest.json"), reverse=True):
            manifests.append(json.loads(manifest_path.read_text(encoding="utf-8")))

        manifests.sort(key=lambda manifest: str(manifest.get("created_at", "")), reverse=True)
        return manifests

    def get_html_report(self, run_id: str) -> str:
        """Load the persisted HTML report for a run."""
        report_path = self.base_dir / run_id / "report.html"
        if not report_path.exists():
            raise FileNotFoundError(f"Run HTML report not found: {run_id}")
        return report_path.read_text(encoding="utf-8")

    def find_latest_run_id_for_strategy(self, strategy_name: str) -> str:
        """Find the newest persisted run containing a given strategy."""
        for manifest in self.list_runs():
            strategy_names = cast(list[str], manifest.get("strategy_names", []))
            if strategy_name in strategy_names:
                run_id = cast(str | None, manifest.get("run_id"))
                if run_id:
                    return run_id
        raise FileNotFoundError(f"No persisted run found for strategy '{strategy_name}'")

    def build_trades_csv(self, run_id: str, strategy_name: str) -> str:
        """Build a CSV export of trades for a strategy from a persisted response."""
        payload = self.get_response_payload(run_id)
        results = cast(dict[str, Any], payload.get("results", {}))
        if strategy_name not in results:
            raise FileNotFoundError(
                f"Strategy '{strategy_name}' not found in persisted run: {run_id}"
            )

        output = io.StringIO()
        writer = csv.writer(output)
        writer.writerow(["timestamp", "action", "price", "quantity", "layer", "pnl"])

        strategy_payload = cast(dict[str, Any], results[strategy_name])
        trades = cast(list[dict[str, Any]], strategy_payload.get("trades", []))

        for trade in trades:
            writer.writerow(
                [
                    trade.get("timestamp"),
                    trade.get("action"),
                    trade.get("price"),
                    trade.get("quantity"),
                    trade.get("layer"),
                    trade.get("pnl"),
                ]
            )

        return output.getvalue()
