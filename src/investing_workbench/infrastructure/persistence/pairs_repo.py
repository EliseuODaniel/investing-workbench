"""Persistence for curated pairs-trading backtest artifacts."""

from __future__ import annotations

import hashlib
import json
import shutil
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import pandas as pd


@dataclass(slots=True)
class PersistedPairsArtifacts:
    """Paths generated for one persisted pairs-trading execution."""

    artifact_dir: Path
    manifest_path: Path
    results_path: Path
    integrity_path: Path


class LocalPairsBacktestsRepository:
    """Store pairs-trading manifests and detailed results on local disk."""

    def __init__(self, base_dir: Path | str = "pairs_backtests") -> None:
        self.base_dir = Path(base_dir)

    def persist_execution(
        self,
        *,
        backtest_id: str,
        manifest: dict[str, Any],
        results: dict[str, Any],
        data_snapshots: dict[str, pd.DataFrame] | None = None,
    ) -> PersistedPairsArtifacts:
        """Persist pairs backtest metadata and detailed results."""
        artifact_dir = self.base_dir / backtest_id
        if artifact_dir.exists():
            raise FileExistsError(f"Pairs artifacts already exist and are immutable: {backtest_id}")
        self.base_dir.mkdir(parents=True, exist_ok=True)
        temporary_dir = Path(tempfile.mkdtemp(prefix=f".{backtest_id}-", dir=self.base_dir))
        try:
            (temporary_dir / "manifest.json").write_text(
                json.dumps(manifest, indent=2, sort_keys=True), encoding="utf-8"
            )
            (temporary_dir / "results.json").write_text(
                json.dumps(results, indent=2, sort_keys=True), encoding="utf-8"
            )
            snapshots_dir = temporary_dir / "data_snapshots"
            tracked = ["manifest.json", "results.json"]
            if data_snapshots:
                snapshots_dir.mkdir()
                for ticker, frame in sorted(data_snapshots.items()):
                    safe_ticker = "".join(
                        character if character.isalnum() or character in "._-" else "_"
                        for character in ticker
                    )
                    relative = f"data_snapshots/{safe_ticker}.parquet"
                    frame.to_parquet(temporary_dir / relative, index=True)
                    tracked.append(relative)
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
        results_path = artifact_dir / "results.json"
        integrity_path = artifact_dir / "integrity.json"

        return PersistedPairsArtifacts(
            artifact_dir=artifact_dir,
            manifest_path=manifest_path,
            results_path=results_path,
            integrity_path=integrity_path,
        )

    @staticmethod
    def _sha256_file(path: Path) -> str:
        digest = hashlib.sha256()
        with path.open("rb") as handle:
            for chunk in iter(lambda: handle.read(1024 * 1024), b""):
                digest.update(chunk)
        return digest.hexdigest()

    def verify_integrity(self, backtest_id: str) -> bool:
        """Return whether every tracked file still matches the persisted receipt."""
        artifact_dir = self.base_dir / backtest_id
        integrity_path = artifact_dir / "integrity.json"
        if not integrity_path.exists():
            return False
        receipt = json.loads(integrity_path.read_text(encoding="utf-8"))
        for name, expected in dict(receipt.get("files", {})).items():
            path = artifact_dir / name
            if not path.exists() or self._sha256_file(path) != expected:
                return False
        return True

    def list_backtests(self) -> list[dict[str, Any]]:
        """List persisted pairs-trading manifests from newest to oldest."""
        if not self.base_dir.exists():
            return []

        manifests: list[dict[str, Any]] = []
        for manifest_path in sorted(self.base_dir.glob("*/manifest.json"), reverse=True):
            manifests.append(json.loads(manifest_path.read_text(encoding="utf-8")))

        manifests.sort(key=lambda manifest: str(manifest.get("created_at", "")), reverse=True)
        return manifests

    def get_manifest(self, backtest_id: str) -> dict[str, Any]:
        """Load one persisted pairs-trading manifest."""
        manifest_path = self.base_dir / backtest_id / "manifest.json"
        if not manifest_path.exists():
            raise FileNotFoundError(f"Pairs backtest manifest not found: {backtest_id}")
        return json.loads(manifest_path.read_text(encoding="utf-8"))

    def get_results(self, backtest_id: str) -> dict[str, Any]:
        """Load one persisted pairs-trading result set."""
        results_path = self.base_dir / backtest_id / "results.json"
        if not results_path.exists():
            raise FileNotFoundError(f"Pairs backtest results not found: {backtest_id}")
        return json.loads(results_path.read_text(encoding="utf-8"))
