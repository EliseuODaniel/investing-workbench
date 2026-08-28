"""Local-first API protection, correlation, and bounded runtime metrics."""

from __future__ import annotations

import asyncio
import ipaddress
import json
import logging
import os
import re
import time
from collections import defaultdict
from threading import Lock
from typing import Any
from uuid import uuid4

from starlette.types import ASGIApp, Message, Receive, Scope, Send

from src.investing_workbench.infrastructure.logging.context import request_id_context

logger = logging.getLogger(__name__)
_SAFE_REQUEST_ID = re.compile(r"^[A-Za-z0-9._-]{1,64}$")


class PayloadTooLargeError(Exception):
    """Raised when actual ASGI body bytes exceed the configured bound."""


class ApiRuntimeMetrics:
    """Low-cardinality in-process request counters for the local status surface."""

    def __init__(self) -> None:
        self._lock = Lock()
        self._started_at = time.time()
        self._requests = 0
        self._in_flight = 0
        self._status_counts: dict[str, int] = defaultdict(int)
        self._path_counts: dict[str, int] = defaultdict(int)
        self._latency_total_ms: dict[str, float] = defaultdict(float)
        self._latency_max_ms: dict[str, float] = defaultdict(float)

    def start(self) -> None:
        with self._lock:
            self._in_flight += 1

    def finish(self, *, path: str, status: int, elapsed_ms: float) -> None:
        with self._lock:
            self._in_flight = max(0, self._in_flight - 1)
            self._requests += 1
            self._status_counts[f"{status // 100}xx"] += 1
            self._path_counts[path] += 1
            self._latency_total_ms[path] += elapsed_ms
            self._latency_max_ms[path] = max(self._latency_max_ms[path], elapsed_ms)

    def snapshot(self) -> dict[str, Any]:
        with self._lock:
            paths = {
                path: {
                    "requests": count,
                    "average_latency_ms": round(self._latency_total_ms[path] / count, 3),
                    "max_latency_ms": round(self._latency_max_ms[path], 3),
                }
                for path, count in sorted(self._path_counts.items())
            }
            return {
                "uptime_seconds": round(time.time() - self._started_at, 3),
                "requests": self._requests,
                "in_flight": self._in_flight,
                "status_counts": dict(self._status_counts),
                "paths": paths,
            }


api_runtime_metrics = ApiRuntimeMetrics()


class ApiGuardMiddleware:
    """Enforce local access/body/work limits and attach observable request IDs."""

    EXPENSIVE_PATHS = {
        "/backtest",
        "/investments/compare",
        "/investments/market-rankings",
        "/montecarlo",
        "/optimizations",
        "/pairs/backtests",
        "/pairs/backtests/batch",
        "/pairs/screener",
        "/walkforward",
    }

    def __init__(
        self,
        app: ASGIApp,
        *,
        max_body_bytes: int = 2 * 1024 * 1024,
        max_expensive_requests: int = 2,
    ) -> None:
        self.app = app
        self.max_body_bytes = max_body_bytes
        self.expensive_capacity = asyncio.Semaphore(max(1, max_expensive_requests))

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if scope["type"] != "http":
            await self.app(scope, receive, send)
            return
        headers = {key.lower(): value for key, value in scope.get("headers", [])}
        request_id = self._request_id(headers)
        token = request_id_context.set(request_id)
        started = time.perf_counter()
        status = 500
        body_size = 0
        capacity_acquired = False
        api_runtime_metrics.start()

        async def bounded_receive() -> Message:
            nonlocal body_size
            message = await receive()
            if message["type"] == "http.request":
                body_size += len(message.get("body", b""))
                if body_size > self.max_body_bytes:
                    raise PayloadTooLargeError
            return message

        async def observable_send(message: Message) -> None:
            nonlocal status
            if message["type"] == "http.response.start":
                status = int(message["status"])
                mutable_headers = list(message.get("headers", []))
                mutable_headers.append((b"x-request-id", request_id.encode("ascii")))
                message["headers"] = mutable_headers
            await send(message)

        try:
            allow_remote = os.getenv("IWB_ALLOW_REMOTE", "false").lower() == "true"
            if not allow_remote and not self._is_local_client(scope):
                status = 403
                await self._json_response(observable_send, 403, "Remote access is disabled")
                return
            content_length = self._content_length(headers)
            if content_length is not None and content_length > self.max_body_bytes:
                status = 413
                await self._json_response(
                    observable_send, 413, "Request body exceeds the local API limit"
                )
                return
            if scope.get("method") == "POST" and scope.get("path") in self.EXPENSIVE_PATHS:
                try:
                    await asyncio.wait_for(self.expensive_capacity.acquire(), timeout=0.1)
                    capacity_acquired = True
                except TimeoutError:
                    status = 429
                    await self._json_response(
                        observable_send,
                        429,
                        "Local compute capacity is busy; use an asynchronous job or retry",
                    )
                    return
            await self.app(scope, bounded_receive, observable_send)
        except PayloadTooLargeError:
            status = 413
            await self._json_response(
                observable_send, 413, "Request body exceeds the local API limit"
            )
        finally:
            if capacity_acquired:
                self.expensive_capacity.release()
            elapsed_ms = (time.perf_counter() - started) * 1000.0
            route = scope.get("route")
            requested_path = str(scope.get("path", ""))
            if status == 429 and requested_path in self.EXPENSIVE_PATHS:
                fallback_path = requested_path
            else:
                fallback_path = "_rejected" if status in {403, 413} else "_unmatched"
            path = str(getattr(route, "path", fallback_path))
            api_runtime_metrics.finish(path=path, status=status, elapsed_ms=elapsed_ms)
            logger.info(
                "http_request method=%s path=%s status=%s elapsed_ms=%.3f",
                scope.get("method"),
                path,
                status,
                elapsed_ms,
            )
            request_id_context.reset(token)

    @staticmethod
    def _is_local_client(scope: Scope) -> bool:
        client = scope.get("client")
        if not client:
            return False
        host = str(client[0])
        if host == "testclient":
            return True
        try:
            return ipaddress.ip_address(host).is_loopback
        except ValueError:
            return host == "localhost"

    @staticmethod
    def _content_length(headers: dict[bytes, bytes]) -> int | None:
        raw = headers.get(b"content-length")
        if raw is None:
            return None
        try:
            return max(0, int(raw))
        except ValueError:
            return None

    @staticmethod
    def _request_id(headers: dict[bytes, bytes]) -> str:
        raw = headers.get(b"x-request-id", b"").decode("ascii", errors="ignore")
        return raw if _SAFE_REQUEST_ID.fullmatch(raw) else uuid4().hex

    @staticmethod
    async def _json_response(send: Send, status: int, detail: str) -> None:
        body = json.dumps({"detail": detail}).encode("utf-8")
        await send(
            {
                "type": "http.response.start",
                "status": status,
                "headers": [
                    (b"content-type", b"application/json"),
                    (b"content-length", str(len(body)).encode("ascii")),
                ],
            }
        )
        await send({"type": "http.response.body", "body": body})
