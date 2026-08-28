"""Security and observability checks for the local-first API boundary."""

from __future__ import annotations

import asyncio
from typing import Any

from fastapi.testclient import TestClient

from src.api.main import app
from src.investing_workbench.interfaces.api.middleware import (
    ApiGuardMiddleware,
    api_runtime_metrics,
)


def test_requests_receive_a_validated_correlation_id_and_metrics() -> None:
    with TestClient(app) as client:
        response = client.get("/", headers={"X-Request-ID": "local-test-123"})
        metrics = client.get("/system/metrics")

    assert response.status_code == 200
    assert response.headers["x-request-id"] == "local-test-123"
    assert metrics.status_code == 200
    assert metrics.json()["requests"] >= 1
    assert "/" in metrics.json()["paths"]


def test_remote_clients_are_denied_by_default() -> None:
    with TestClient(app, client=("203.0.113.20", 50000)) as client:
        response = client.get("/")

    assert response.status_code == 403
    assert response.json()["detail"] == "Remote access is disabled"
    assert response.headers["x-request-id"]


def test_untrusted_host_and_oversized_body_are_rejected() -> None:
    with TestClient(app) as client:
        untrusted = client.get("/", headers={"Host": "attacker.example"})
        oversized = client.post(
            "/optimizations/plan",
            content=b"x" * (2 * 1024 * 1024 + 1),
            headers={"Content-Type": "application/json"},
        )

    assert untrusted.status_code == 400
    assert oversized.status_code == 413
    assert oversized.headers["x-request-id"]


def test_expensive_request_capacity_fails_fast_when_busy() -> None:
    previous_path_requests = (
        api_runtime_metrics.snapshot()["paths"].get("/backtest", {}).get("requests", 0)
    )

    async def scenario() -> list[list[dict[str, Any]]]:
        entered = asyncio.Event()
        release = asyncio.Event()

        async def slow_app(scope: Any, receive: Any, send: Any) -> None:
            entered.set()
            await release.wait()
            await send({"type": "http.response.start", "status": 200, "headers": []})
            await send({"type": "http.response.body", "body": b"ok"})

        middleware = ApiGuardMiddleware(slow_app, max_expensive_requests=1)

        async def invoke() -> list[dict[str, Any]]:
            messages: list[dict[str, Any]] = []

            async def receive() -> dict[str, Any]:
                return {"type": "http.request", "body": b"", "more_body": False}

            async def send(message: dict[str, Any]) -> None:
                messages.append(message)

            await middleware(
                {
                    "type": "http",
                    "method": "POST",
                    "path": "/backtest",
                    "headers": [],
                    "client": ("testclient", 50000),
                },
                receive,
                send,
            )
            return messages

        first = asyncio.create_task(invoke())
        await entered.wait()
        second_messages = await invoke()
        release.set()
        first_messages = await first
        return [first_messages, second_messages]

    first, second = asyncio.run(scenario())

    assert first[0]["status"] == 200
    assert second[0]["status"] == 429
    assert (
        api_runtime_metrics.snapshot()["paths"]["/backtest"]["requests"]
        == previous_path_requests + 1
    )


def test_actual_body_bytes_cannot_bypass_limit_with_a_missing_header() -> None:
    async def scenario() -> list[dict[str, Any]]:
        messages: list[dict[str, Any]] = []

        async def body_reader(scope: Any, receive: Any, send: Any) -> None:
            await receive()
            await send({"type": "http.response.start", "status": 200, "headers": []})
            await send({"type": "http.response.body", "body": b"ok"})

        async def receive() -> dict[str, Any]:
            return {"type": "http.request", "body": b"12345", "more_body": False}

        async def send(message: dict[str, Any]) -> None:
            messages.append(message)

        middleware = ApiGuardMiddleware(body_reader, max_body_bytes=4)
        await middleware(
            {
                "type": "http",
                "method": "POST",
                "path": "/anything",
                "headers": [],
                "client": ("testclient", 50000),
            },
            receive,
            send,
        )
        return messages

    messages = asyncio.run(scenario())

    assert messages[0]["status"] == 413


def test_compute_payload_limits_are_enforced_at_validation_boundary() -> None:
    with TestClient(app) as client:
        too_many_trials = client.post(
            "/optimizations/plan",
            json={
                "config_path": "configs/test.yaml",
                "parameter_space": {"base_bet": [100, 200]},
                "max_trials": 501,
            },
        )
        too_many_tickers = client.post(
            "/pairs/screener",
            json={"tickers": [f"TICKER{index}" for index in range(101)]},
        )

    assert too_many_trials.status_code == 422
    assert too_many_tickers.status_code == 422
