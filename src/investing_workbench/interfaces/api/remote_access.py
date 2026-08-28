"""Authenticated HTTPS boundary for the opt-in personal remote mode."""

from __future__ import annotations

import base64
import binascii
import json
import os
import secrets
import time
from collections import OrderedDict, deque
from threading import Lock

from starlette.types import ASGIApp, Message, Receive, Scope, Send

_AUTHENTICATED_SCOPE_KEY = "iwb.remote_authenticated"
_SAFE_METHODS = {"GET", "HEAD", "OPTIONS"}


class _AuthenticationFailureLimiter:
    """Bounded in-memory limiter for repeated failures from one address."""

    def __init__(self, *, attempts: int = 5, window_seconds: float = 60.0, clients: int = 1024):
        self.attempts = attempts
        self.window_seconds = window_seconds
        self.clients = clients
        self._lock = Lock()
        self._failures: OrderedDict[str, deque[float]] = OrderedDict()

    def blocked(self, client: str, now: float) -> bool:
        with self._lock:
            failures = self._failures.get(client, deque())
            self._prune(failures, now)
            return len(failures) >= self.attempts

    def fail(self, client: str, now: float) -> None:
        with self._lock:
            failures = self._failures.setdefault(client, deque())
            self._prune(failures, now)
            failures.append(now)
            self._failures.move_to_end(client)
            while len(self._failures) > self.clients:
                self._failures.popitem(last=False)

    def succeed(self, client: str) -> None:
        with self._lock:
            self._failures.pop(client, None)

    def _prune(self, failures: deque[float], now: float) -> None:
        cutoff = now - self.window_seconds
        while failures and failures[0] < cutoff:
            failures.popleft()


class RemoteAccessMiddleware:
    """Require TLS and constant-time HTTP Basic authentication in remote mode."""

    def __init__(self, app: ASGIApp) -> None:
        self.app = app
        self.failures = _AuthenticationFailureLimiter()

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if scope["type"] != "http":
            await self.app(scope, receive, send)
            return

        remote_enabled = os.getenv("IWB_ALLOW_REMOTE", "false").lower() == "true"
        headers = {key.lower(): value for key, value in scope.get("headers", [])}

        async def secure_send(message: Message) -> None:
            if message["type"] == "http.response.start":
                outgoing = list(message.get("headers", []))
                self._set_security_headers(
                    outgoing,
                    remote_enabled=remote_enabled,
                    is_https=scope.get("scheme") == "https",
                )
                message["headers"] = outgoing
            await send(message)

        if not remote_enabled or scope.get(_AUTHENTICATED_SCOPE_KEY):
            await self.app(scope, receive, secure_send)
            return

        username = os.getenv("IWB_REMOTE_USERNAME", "")
        password = os.getenv("IWB_REMOTE_PASSWORD", "")
        if not username or len(password) < 16:
            await self._json_response(
                secure_send,
                503,
                "Remote mode is not configured with valid credentials",
            )
            return
        if os.getenv("IWB_REMOTE_TLS", "false").lower() != "true" or scope.get("scheme") != "https":
            await self._json_response(
                secure_send,
                400,
                "Remote mode accepts HTTPS requests only",
            )
            return

        client = self._client_key(scope)
        now = time.monotonic()
        if self.failures.blocked(client, now):
            await self._json_response(
                secure_send,
                429,
                "Too many authentication failures; retry later",
                headers=[(b"retry-after", b"60")],
            )
            return

        supplied = self._parse_basic(headers.get(b"authorization"))
        valid = supplied is not None and self._credentials_match(
            supplied, expected_username=username, expected_password=password
        )
        if not valid:
            self.failures.fail(client, now)
            await self._json_response(
                secure_send,
                401,
                "Authentication required",
                headers=[
                    (b"www-authenticate", b'Basic realm="Investing Workbench", charset="UTF-8"')
                ],
            )
            return

        if scope.get("method", "GET").upper() not in _SAFE_METHODS:
            origin = headers.get(b"origin")
            if origin is not None and origin.decode("ascii", errors="ignore") != self._origin(
                scope, headers
            ):
                await self._json_response(
                    secure_send,
                    403,
                    "Cross-origin state-changing requests are not allowed",
                )
                return

        self.failures.succeed(client)
        authenticated_scope = dict(scope)
        authenticated_scope[_AUTHENTICATED_SCOPE_KEY] = True
        await self.app(authenticated_scope, receive, secure_send)

    @staticmethod
    def _parse_basic(value: bytes | None) -> tuple[str, str] | None:
        if value is None:
            return None
        try:
            scheme, encoded = value.split(b" ", 1)
            if scheme.lower() != b"basic":
                return None
            decoded = base64.b64decode(encoded, validate=True).decode("utf-8")
            username, password = decoded.split(":", 1)
            return username, password
        except (ValueError, UnicodeDecodeError, binascii.Error):
            return None

    @staticmethod
    def _credentials_match(
        supplied: tuple[str, str], *, expected_username: str, expected_password: str
    ) -> bool:
        supplied_username, supplied_password = supplied
        username_matches = secrets.compare_digest(
            supplied_username.encode("utf-8"), expected_username.encode("utf-8")
        )
        password_matches = secrets.compare_digest(
            supplied_password.encode("utf-8"), expected_password.encode("utf-8")
        )
        return username_matches and password_matches

    @staticmethod
    def _origin(scope: Scope, headers: dict[bytes, bytes]) -> str:
        host = headers.get(b"host", b"").decode("ascii", errors="ignore")
        return f"{scope.get('scheme', 'https')}://{host}"

    @staticmethod
    def _client_key(scope: Scope) -> str:
        client = scope.get("client")
        return str(client[0]) if client else "unknown"

    @staticmethod
    def _set_security_headers(
        headers: list[tuple[bytes, bytes]], *, remote_enabled: bool, is_https: bool
    ) -> None:
        names = {name.lower() for name, _ in headers}
        additions: dict[bytes, bytes] = {
            b"content-security-policy": (
                b"default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; "
                b"img-src 'self' data: blob:; connect-src 'self'; font-src 'self' data:; "
                b"object-src 'none'; base-uri 'self'; frame-ancestors 'none'; form-action 'self'"
            ),
            b"x-content-type-options": b"nosniff",
            b"x-frame-options": b"DENY",
            b"referrer-policy": b"strict-origin-when-cross-origin",
            b"permissions-policy": b"camera=(), microphone=(), geolocation=()",
            b"cross-origin-opener-policy": b"same-origin",
            b"cross-origin-resource-policy": b"same-origin",
        }
        if remote_enabled:
            additions[b"cache-control"] = b"no-store"
        if remote_enabled and is_https:
            additions[b"strict-transport-security"] = b"max-age=31536000"
        for name, value in additions.items():
            if name not in names:
                headers.append((name, value))

    @staticmethod
    async def _json_response(
        send: Send,
        status: int,
        detail: str,
        *,
        headers: list[tuple[bytes, bytes]] | None = None,
    ) -> None:
        body = json.dumps({"detail": detail}).encode("utf-8")
        await send(
            {
                "type": "http.response.start",
                "status": status,
                "headers": [
                    (b"content-type", b"application/json"),
                    (b"content-length", str(len(body)).encode("ascii")),
                    *(headers or []),
                ],
            }
        )
        await send({"type": "http.response.body", "body": body})


__all__ = ["RemoteAccessMiddleware"]
