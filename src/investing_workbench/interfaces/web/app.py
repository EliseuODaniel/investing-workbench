"""Serve the production frontend and local API from one process."""

from __future__ import annotations

from pathlib import Path

from starlette.exceptions import HTTPException
from starlette.responses import Response
from starlette.staticfiles import StaticFiles
from starlette.types import Receive, Scope, Send

from src.api.main import app as api_app
from src.investing_workbench.interfaces.api.remote_access import RemoteAccessMiddleware


class _SpaStaticFiles(StaticFiles):
    async def get_response(self, path: str, scope: Scope) -> Response:
        try:
            response = await super().get_response(path, scope)
        except HTTPException as exc:
            if exc.status_code == 404 and scope.get("method") in {"GET", "HEAD"}:
                return await super().get_response("index.html", scope)
            raise
        if response.status_code == 404 and scope.get("method") in {"GET", "HEAD"}:
            return await super().get_response("index.html", scope)
        return response


class WorkbenchWebApplication:
    """Dispatch `/api` to FastAPI and every other path to the built SPA."""

    def __init__(self, static_dir: Path | str) -> None:
        self.static_dir = Path(static_dir)
        self.static = _SpaStaticFiles(directory=self.static_dir, html=True, check_dir=False)

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if scope["type"] == "lifespan":
            await api_app(scope, receive, send)
            return
        path = str(scope.get("path", ""))
        if path == "/api" or path.startswith("/api/"):
            api_scope = dict(scope)
            stripped = path[4:] or "/"
            api_scope["path"] = stripped
            api_scope["raw_path"] = stripped.encode("utf-8")
            await api_app(api_scope, receive, send)
            return
        if not self.static_dir.joinpath("index.html").exists():
            body = b"Frontend not built. Run `uv run iwb serve` without --no-build."
            await send(
                {
                    "type": "http.response.start",
                    "status": 503,
                    "headers": [
                        (b"content-type", b"text/plain; charset=utf-8"),
                        (b"content-length", str(len(body)).encode("ascii")),
                    ],
                }
            )
            await send({"type": "http.response.body", "body": body})
            return
        await self.static(scope, receive, send)


def create_web_app(static_dir: Path | str = "frontend/dist") -> RemoteAccessMiddleware:
    return RemoteAccessMiddleware(WorkbenchWebApplication(static_dir))


app = create_web_app()
