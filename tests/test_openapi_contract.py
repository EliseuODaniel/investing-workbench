"""Regression checks for the committed API contract consumed by the frontend."""

from __future__ import annotations

import json
from pathlib import Path

from src.api.main import app


def test_committed_openapi_contract_matches_runtime_schema() -> None:
    committed = json.loads(Path("contracts/openapi.json").read_text(encoding="utf-8"))

    assert committed == app.openapi()


def test_every_http_operation_has_a_stable_operation_id() -> None:
    operations = {
        method: operation
        for path_item in app.openapi()["paths"].values()
        for method, operation in path_item.items()
        if method in {"get", "post", "put", "patch", "delete"}
    }

    assert operations
    assert all(operation.get("operationId") for operation in operations.values())


def test_async_submission_contract_exposes_idempotency_header() -> None:
    schema = app.openapi()

    for path in ("/backtest/jobs", "/pairs/backtests/jobs"):
        parameters = schema["paths"][path]["post"]["parameters"]
        assert any(
            parameter["name"] == "Idempotency-Key" and parameter["in"] == "header"
            for parameter in parameters
        )
