"""Import official B3 COTAHIST fixed-width archives without extracting them."""

from __future__ import annotations

import hashlib
import json
import re
import zipfile
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

import pandas as pd

from .assurance import MarketDataAssuranceService

_SOURCE_URI = (
    "https://www.b3.com.br/pt_br/market-data-e-indices/servicos-de-dados/"
    "market-data/historico/mercado-a-vista/cotacoes-historicas/"
)
_MAX_ARCHIVE_BYTES = 512 * 1024 * 1024
_MAX_MEMBER_BYTES = 3 * 1024 * 1024 * 1024


class B3CotahistImportService:
    """Create one immutable, auditable OHLCV dataset for a B3 ticker."""

    def __init__(self, assurance_service: MarketDataAssuranceService | None = None) -> None:
        self.assurance_service = assurance_service or MarketDataAssuranceService()

    def import_archive(
        self,
        *,
        archive_path: Path | str,
        ticker: str,
        output_path: Path | str | None = None,
        overwrite: bool = False,
    ) -> dict[str, Any]:
        archive = Path(archive_path).resolve()
        if not archive.is_file():
            raise FileNotFoundError(f"COTAHIST archive not found: {archive}")
        if archive.suffix.lower() != ".zip":
            raise ValueError("COTAHIST source must be the original B3 ZIP archive")
        if archive.stat().st_size > _MAX_ARCHIVE_BYTES:
            raise ValueError("COTAHIST archive exceeds the safe compressed-size limit")
        normalized_ticker = ticker.upper().removesuffix(".SA").strip()
        if not re.fullmatch(r"[A-Z0-9]{5,12}", normalized_ticker):
            raise ValueError("Invalid B3 ticker")

        member_name, frame = self._parse_archive(archive, normalized_ticker)
        target = (
            Path(output_path)
            if output_path
            else Path("data") / f"b3_cotahist_{normalized_ticker.lower()}.parquet"
        )
        if target.suffix.lower() != ".parquet":
            raise ValueError("COTAHIST output must use the .parquet extension")
        if target.resolve() == archive:
            raise ValueError("COTAHIST output cannot overwrite its source archive")
        manifest_path = Path(f"{target}.manifest.json")
        existing = [path for path in (target, manifest_path) if path.exists()]
        if existing and not overwrite:
            raise FileExistsError(f"COTAHIST output already exists: {existing[0]}")
        target.parent.mkdir(parents=True, exist_ok=True)
        temporary = target.with_suffix(f"{target.suffix}.tmp")
        frame.to_parquet(temporary, index=True)
        temporary.replace(target)

        manifest = self._manifest(
            archive=archive,
            member_name=member_name,
            ticker=normalized_ticker,
            dataset=target,
            frame=frame,
        )
        manifest_temp = manifest_path.with_suffix(f"{manifest_path.suffix}.tmp")
        manifest_temp.write_text(json.dumps(manifest, indent=2, sort_keys=True), encoding="utf-8")
        manifest_temp.replace(manifest_path)
        audit = self.assurance_service.audit_path(
            data_path=target,
            manifest_path=manifest_path,
            requirement="authoritative_point_in_time",
            expected_interval="1d",
            expected_asset=normalized_ticker,
        )
        if not audit["requirement_met"]:
            raise RuntimeError("Imported COTAHIST dataset failed its own assurance audit")
        return {
            "dataset_path": str(target),
            "manifest_path": str(manifest_path),
            "ticker": normalized_ticker,
            "row_count": len(frame),
            "audit": audit,
            "limitations": manifest["notes"],
        }

    def _parse_archive(self, archive: Path, ticker: str) -> tuple[str, pd.DataFrame]:
        rows: list[dict[str, Any]] = []
        with zipfile.ZipFile(archive) as bundle:
            candidates = [
                info
                for info in bundle.infolist()
                if not info.is_dir()
                and info.filename.upper().endswith(".TXT")
                and "COTAHIST" in info.filename.upper()
            ]
            if len(candidates) != 1:
                raise ValueError("COTAHIST archive must contain exactly one COTAHIST TXT member")
            member = candidates[0]
            if member.file_size > _MAX_MEMBER_BYTES:
                raise ValueError("COTAHIST member exceeds the safe uncompressed-size limit")
            with bundle.open(member) as handle:
                for raw_line in handle:
                    line = raw_line.decode("latin-1").rstrip("\r\n")
                    if len(line) < 245 or line[0:2] != "01":
                        continue
                    if line[12:24].strip() != ticker or line[24:27] != "010":
                        continue
                    trade_date = pd.to_datetime(line[2:10], format="%Y%m%d", errors="coerce")
                    if pd.isna(trade_date):
                        continue
                    rows.append(
                        {
                            "Date": trade_date,
                            "Open": self._price(line[56:69]),
                            "High": self._price(line[69:82]),
                            "Low": self._price(line[82:95]),
                            "Close": self._price(line[108:121]),
                            "Volume": self._integer(line[152:170]),
                            "Adj Close": self._price(line[108:121]),
                            "Dividends": 0.0,
                            "Stock Splits": 0.0,
                            "Available At": f"{trade_date.strftime('%Y-%m-%d')}T21:00:00Z",
                            "Trade Count": self._integer(line[147:152]),
                            "Financial Volume": self._price(line[170:188]),
                            "ISIN": line[230:242].strip(),
                        }
                    )
        if not rows:
            raise ValueError(f"Ticker {ticker} has no cash-market rows in the COTAHIST archive")
        frame = pd.DataFrame(rows).set_index("Date").sort_index()
        frame = frame[~frame.index.duplicated(keep="last")]
        valid = (
            (frame["Open"] > 0)
            & (frame["High"] >= frame["Low"])
            & (frame["Close"] > 0)
            & (frame["Volume"] >= 0)
        )
        frame = frame.loc[valid]
        if frame.empty:
            raise ValueError("COTAHIST rows failed OHLCV validation")
        return member.filename, frame

    def _manifest(
        self,
        *,
        archive: Path,
        member_name: str,
        ticker: str,
        dataset: Path,
        frame: pd.DataFrame,
    ) -> dict[str, Any]:
        retrieved_at = datetime.fromtimestamp(archive.stat().st_mtime, tz=UTC).isoformat()
        return {
            "schema_version": "iwb.market-data-manifest.v1",
            "dataset_id": dataset.stem,
            "assurance_level": "authoritative_point_in_time",
            "source_name": "B3 Cotações Históricas (COTAHIST)",
            "source_type": "official_exchange",
            "source_uri": _SOURCE_URI,
            "source_version": member_name,
            "retrieved_at": retrieved_at,
            "coverage": {
                "start": frame.index.min().isoformat(),
                "end": frame.index.max().isoformat(),
            },
            "revision_policy": "append_only_vintages",
            "survivorship_policy": "single_instrument",
            "price_adjustment": "raw",
            "corporate_action_policy": "not_in_cotahist",
            "availability_timestamp_column": "Available At",
            "bar_interval": "1d",
            "dataset_sha256": self._sha256(dataset),
            "source_archive_path": str(archive),
            "source_archive_sha256": self._sha256(archive),
            "delivery_receipt_path": None,
            "delivery_receipt_sha256": None,
            "ticker": ticker,
            "notes": [
                "B3 COTAHIST prices are raw and exclude inflation and corporate-action "
                "adjustments.",
                "Provide point-in-time dividends and split events before interpreting total "
                "return.",
                "This is an end-of-day quote history, not an order-book or execution tape.",
            ],
        }

    @staticmethod
    def _integer(value: str) -> int:
        stripped = value.strip()
        return int(stripped) if stripped else 0

    @staticmethod
    def _price(value: str) -> float:
        return B3CotahistImportService._integer(value) / 100.0

    @staticmethod
    def _sha256(path: Path) -> str:
        digest = hashlib.sha256()
        with path.open("rb") as handle:
            for chunk in iter(lambda: handle.read(1024 * 1024), b""):
                digest.update(chunk)
        return digest.hexdigest()


__all__ = ["B3CotahistImportService"]
