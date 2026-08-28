"""Remote-mode TLS, authentication, origin, and security-header gates."""

from __future__ import annotations

from fastapi.testclient import TestClient
from starlette.applications import Starlette
from starlette.responses import PlainTextResponse
from starlette.routing import Route

from src.investing_workbench.interfaces.api.remote_access import RemoteAccessMiddleware


async def _ok_endpoint(request) -> PlainTextResponse:
    return PlainTextResponse("ok")


def _app() -> RemoteAccessMiddleware:
    return RemoteAccessMiddleware(Starlette(routes=[Route("/{path:path}", _ok_endpoint)]))


def _enable_remote(monkeypatch) -> tuple[str, str]:
    username = "researcher"
    password = "a-strong-local-password"
    monkeypatch.setenv("IWB_ALLOW_REMOTE", "true")
    monkeypatch.setenv("IWB_REMOTE_TLS", "true")
    monkeypatch.setenv("IWB_REMOTE_USERNAME", username)
    monkeypatch.setenv("IWB_REMOTE_PASSWORD", password)
    return username, password


def test_remote_mode_requires_authentication_and_https(monkeypatch) -> None:
    username, password = _enable_remote(monkeypatch)
    app = _app()

    with TestClient(app, base_url="https://workbench.test") as client:
        missing = client.get("/")
        accepted = client.get("/", auth=(username, password))
    with TestClient(app, base_url="http://workbench.test") as client:
        plaintext = client.get("/", auth=(username, password))

    assert missing.status_code == 401
    assert missing.headers["www-authenticate"].startswith("Basic")
    assert accepted.status_code == 200
    assert accepted.headers["strict-transport-security"] == "max-age=31536000"
    assert "frame-ancestors 'none'" in accepted.headers["content-security-policy"]
    assert accepted.headers["x-content-type-options"] == "nosniff"
    assert plaintext.status_code == 400


def test_remote_mode_rejects_cross_origin_mutation(monkeypatch) -> None:
    username, password = _enable_remote(monkeypatch)
    app = _app()

    with TestClient(app, base_url="https://workbench.test") as client:
        response = client.post(
            "/api/backtest",
            auth=(username, password),
            headers={"Origin": "https://attacker.example"},
        )

    assert response.status_code == 403


def test_remote_mode_fails_closed_when_credentials_are_incomplete(monkeypatch) -> None:
    monkeypatch.setenv("IWB_ALLOW_REMOTE", "true")
    monkeypatch.setenv("IWB_REMOTE_TLS", "true")
    monkeypatch.delenv("IWB_REMOTE_USERNAME", raising=False)
    monkeypatch.delenv("IWB_REMOTE_PASSWORD", raising=False)

    with TestClient(_app(), base_url="https://workbench.test") as client:
        response = client.get("/")

    assert response.status_code == 503


def test_local_mode_receives_defensive_headers_without_authentication(monkeypatch) -> None:
    monkeypatch.delenv("IWB_ALLOW_REMOTE", raising=False)

    with TestClient(_app()) as client:
        response = client.get("/")

    assert response.status_code == 200
    assert response.headers["x-frame-options"] == "DENY"
    assert "strict-transport-security" not in response.headers
