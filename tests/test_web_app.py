"""Integration checks for the single-process web distribution."""

from pathlib import Path

from fastapi.testclient import TestClient

from src.investing_workbench.interfaces.web.app import create_web_app


def test_web_app_serves_spa_routes_and_namespaced_api(tmp_path: Path) -> None:
    (tmp_path / "index.html").write_text("<h1>Workbench UI</h1>", encoding="utf-8")
    (tmp_path / "asset.txt").write_text("asset", encoding="utf-8")
    web_app = create_web_app(tmp_path)

    with TestClient(web_app) as client:
        root = client.get("/")
        deep_link = client.get("/investimentos/resultados")
        asset = client.get("/asset.txt")
        api = client.get("/api/")

    assert root.status_code == 200
    assert "Workbench UI" in root.text
    assert deep_link.status_code == 200
    assert "Workbench UI" in deep_link.text
    assert asset.text == "asset"
    assert api.json()["message"] == "Investing Workbench API"
