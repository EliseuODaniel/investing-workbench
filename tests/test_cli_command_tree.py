from __future__ import annotations

from unittest.mock import patch

import pytest

from src.investing_workbench.interfaces.cli.main import main
from src.investing_workbench.interfaces.cli.parser import build_parser


@pytest.mark.parametrize(
    ("modern", "legacy", "command"),
    [
        (["system", "status"], ["system-status"], "system-status"),
        (["system", "serve", "--no-build"], ["serve", "--no-build"], "serve"),
        (["config", "validate"], ["validate"], "validate"),
        (["datasets", "list"], ["datasets-list"], "datasets-list"),
        (
            ["datasets", "audit", "--data-path", "x.csv"],
            ["datasets-audit", "--data-path", "x.csv"],
            "datasets-audit",
        ),
        (
            ["research", "execution", "calibrate", "--fills-path", "fills.csv"],
            ["execution-calibrate", "--fills-path", "fills.csv"],
            "execution-calibrate",
        ),
        (
            ["research", "monte-carlo", "list"],
            ["montecarlo-list"],
            "montecarlo-list",
        ),
        (
            ["pairs", "snapshots", "list"],
            ["pairs-ibov-snapshots"],
            "pairs-ibov-snapshots",
        ),
    ],
)
def test_modern_and_legacy_routes_resolve_to_same_handler_command(
    modern: list[str], legacy: list[str], command: str
) -> None:
    parser = build_parser()

    assert parser.parse_args(modern).command == command
    assert parser.parse_args(legacy).command == command


def test_root_help_is_discoverable_without_legacy_command_noise(capsys) -> None:
    with patch(
        "src.investing_workbench.interfaces.cli.main.build_services",
        side_effect=AssertionError("help must not build services"),
    ):
        main([])

    output = capsys.readouterr().out
    assert "investments" in output
    assert "research" in output
    assert "pairs" in output
    assert "datasets-list" not in output
    assert "==SUPPRESS==" not in output


def test_group_without_leaf_prints_contextual_help(capsys) -> None:
    main(["research"])

    output = capsys.readouterr().out
    assert "experiments" in output
    assert "walk-forward" in output
    assert "monte-carlo" in output


def test_serve_starts_single_process_distribution_without_rebuilding(capsys) -> None:
    with patch("uvicorn.run") as run_server:
        main(["system", "serve", "--no-build", "--port", "8123"])

    assert "http://127.0.0.1:8123" in capsys.readouterr().out
    run_server.assert_called_once()


def test_serve_build_forces_same_origin_api_base(monkeypatch) -> None:
    monkeypatch.setenv("VITE_API_BASE", "http://127.0.0.1:18001")

    with patch("subprocess.run") as run_build, patch("uvicorn.run"):
        main(["system", "serve"])

    run_build.assert_called_once()
    assert run_build.call_args.kwargs["env"]["VITE_API_BASE"] == "/api"


def test_serve_refuses_remote_bind_without_explicit_authorization() -> None:
    with pytest.raises(SystemExit) as exc_info:
        main(["system", "serve", "--no-build", "--host", "0.0.0.0"])

    assert exc_info.value.code == 2


def test_serve_remote_mode_requires_and_passes_tls_credentials(
    tmp_path, monkeypatch, capsys
) -> None:
    certificate = tmp_path / "certificate.pem"
    private_key = tmp_path / "private-key.pem"
    certificate.write_text("test certificate", encoding="utf-8")
    private_key.write_text("test private key", encoding="utf-8")
    monkeypatch.setenv("IWB_ALLOWED_HOSTS", "workbench.example")
    monkeypatch.setenv("IWB_REMOTE_USERNAME", "researcher")
    monkeypatch.setenv("IWB_REMOTE_PASSWORD", "a-strong-local-password")

    with patch("uvicorn.run") as run_server:
        main(
            [
                "system",
                "serve",
                "--no-build",
                "--host",
                "0.0.0.0",
                "--allow-remote",
                "--tls-certfile",
                str(certificate),
                "--tls-keyfile",
                str(private_key),
            ]
        )

    assert "https://0.0.0.0:8001" in capsys.readouterr().out
    kwargs = run_server.call_args.kwargs
    assert kwargs["ssl_certfile"] == str(certificate)
    assert kwargs["ssl_keyfile"] == str(private_key)
    assert kwargs["server_header"] is False


def test_serve_remote_mode_rejects_wildcard_hosts(monkeypatch) -> None:
    monkeypatch.setenv("IWB_ALLOWED_HOSTS", "*.example.test")
    monkeypatch.setenv("IWB_REMOTE_USERNAME", "researcher")
    monkeypatch.setenv("IWB_REMOTE_PASSWORD", "a-strong-local-password")

    with pytest.raises(SystemExit) as exc_info:
        main(["system", "serve", "--no-build", "--allow-remote"])

    assert exc_info.value.code == 2
