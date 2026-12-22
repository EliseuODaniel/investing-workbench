"""Core CLI handlers for run/init/validate commands."""

from __future__ import annotations

import argparse
import ipaddress
import os
import shutil
import subprocess
import sys
import threading
import webbrowser
from pathlib import Path

from src.config import (
    AppConfig,
    BenchmarkConfig,
    create_default_config,
    load_strategy,
)
from src.investing_workbench.infrastructure.market_data import load_market_data as get_data
from src.investing_workbench.interfaces.cli.core_runtime import process_benchmarks, run_backtest

COMMANDS = {"serve", "run", "init", "validate"}


def handle(args: argparse.Namespace) -> None:
    """Dispatch core commands."""
    if args.command == "serve":
        _handle_serve(args)
    elif args.command == "run":
        _handle_run(args)
    elif args.command == "init":
        _handle_init(args)
    elif args.command == "validate":
        _handle_validate(args)


def _handle_serve(args: argparse.Namespace) -> None:
    host = str(args.host)
    if bool(args.tls_certfile) != bool(args.tls_keyfile):
        print("TLS requires both --tls-certfile and --tls-keyfile", file=sys.stderr)
        raise SystemExit(2)
    if not _is_loopback_host(host) and not args.allow_remote:
        print("Refusing a non-loopback bind without --allow-remote", file=sys.stderr)
        raise SystemExit(2)
    if args.allow_remote:
        allowed_hosts = [
            item.strip() for item in os.getenv("IWB_ALLOWED_HOSTS", "").split(",") if item.strip()
        ]
        if not allowed_hosts or any("*" in allowed_host for allowed_host in allowed_hosts):
            print(
                "Remote mode requires IWB_ALLOWED_HOSTS with exact trusted host names (no '*')",
                file=sys.stderr,
            )
            raise SystemExit(2)
        username = os.getenv("IWB_REMOTE_USERNAME", "")
        password = os.getenv("IWB_REMOTE_PASSWORD", "")
        if not username or ":" in username or len(password) < 16:
            print(
                "Remote mode requires IWB_REMOTE_USERNAME and IWB_REMOTE_PASSWORD "
                "with at least 16 characters",
                file=sys.stderr,
            )
            raise SystemExit(2)
        if not args.tls_certfile or not args.tls_keyfile:
            print(
                "Remote mode requires --tls-certfile and --tls-keyfile; plaintext HTTP is refused",
                file=sys.stderr,
            )
            raise SystemExit(2)
        for label, value in (
            ("TLS certificate", args.tls_certfile),
            ("TLS private key", args.tls_keyfile),
        ):
            if not Path(value).is_file():
                print(f"{label} not found: {value}", file=sys.stderr)
                raise SystemExit(2)

    frontend_dir = Path("frontend")
    if not frontend_dir.joinpath("package.json").exists():
        print("Frontend directory not found; run this command from the repository root")
        raise SystemExit(1)
    if not args.no_build:
        print("Building the web interface...")
        try:
            build_environment = os.environ.copy()
            build_environment["VITE_API_BASE"] = "/api"
            npm_executable = shutil.which("npm") or "npm"
            subprocess.run(
                [npm_executable, "run", "build"],
                cwd=frontend_dir,
                check=True,
                env=build_environment,
            )
        except (OSError, subprocess.CalledProcessError) as exc:
            print(f"Frontend build failed: {exc}", file=sys.stderr)
            raise SystemExit(1) from exc

    scheme = "https" if args.tls_certfile and args.tls_keyfile else "http"
    url = f"{scheme}://{host}:{args.port}"
    if args.open:
        threading.Timer(1.0, lambda: webbrowser.open(url)).start()
    print(f"Investing Workbench ready at {url}")
    import uvicorn

    remote_environment = ("IWB_ALLOW_REMOTE", "IWB_REMOTE_TLS")
    previous_environment = {name: os.environ.get(name) for name in remote_environment}
    if args.allow_remote:
        os.environ["IWB_ALLOW_REMOTE"] = "true"
        os.environ["IWB_REMOTE_TLS"] = "true"
    try:
        uvicorn.run(
            "src.investing_workbench.interfaces.web.app:app",
            host=host,
            port=int(args.port),
            reload=False,
            ssl_certfile=args.tls_certfile,
            ssl_keyfile=args.tls_keyfile,
            ssl_keyfile_password=os.getenv("IWB_TLS_KEYFILE_PASSWORD"),
            server_header=False,
        )
    finally:
        for name, previous in previous_environment.items():
            if previous is None:
                os.environ.pop(name, None)
            else:
                os.environ[name] = previous


def _is_loopback_host(host: str) -> bool:
    if host == "localhost":
        return True
    try:
        return ipaddress.ip_address(host).is_loopback
    except ValueError:
        return False


def _handle_run(args: argparse.Namespace) -> None:
    try:
        config_path = Path(args.config)
        if not config_path.exists():
            print(f"Configuration file not found: {config_path}")
            print("Use 'init' command to create a default configuration")
            sys.exit(1)

        config = AppConfig.from_file(args.config)

        if args.apply_cash_yield:
            config.backtest.apply_cash_yield = True
        if args.selic_rate is not None:
            config.backtest.selic_rate_annual = args.selic_rate
        if args.use_real_selic:
            config.backtest.use_real_selic = True
        if args.selic_path is not None:
            config.backtest.selic_path = args.selic_path
        if args.selic_fallback_rate is not None:
            config.backtest.selic_fallback_rate = args.selic_fallback_rate

        if args.benchmarks:
            cli_benchmarks = [
                BenchmarkConfig(ticker=ticker, name=ticker, enabled=True)
                for ticker in args.benchmarks
            ]
            config.backtest.benchmarks = cli_benchmarks

        if args.include_selic_benchmark:
            config.backtest.include_selic_benchmark = True

        if args.exclude_buy_hold_benchmark:
            config.backtest.include_buy_hold_benchmark = False

    except Exception as exc:
        print(f"Error loading configuration: {exc}")
        sys.exit(1)

    results = run_backtest(
        config=config,
        strategy_names=args.strategies,
        plot=not args.no_plot,
        verbose=not args.quiet,
    )

    if not results:
        print("No strategies executed successfully")
        sys.exit(1)

    if not (
        config.backtest.benchmarks
        or config.backtest.include_selic_benchmark
        or config.backtest.include_buy_hold_benchmark
    ):
        return

    data = get_data(
        start=config.backtest.start_date,
        end=config.backtest.end_date,
        cache_path=config.backtest.cache_path,
        data_source=config.backtest.data_source,
    )
    benchmarks = process_benchmarks(config, data, verbose=not args.quiet)

    if not (benchmarks and not args.quiet and len(results) > 1):
        return

    print("\n" + "=" * 60)
    print("BENCHMARK COMPARISON")
    print("=" * 60)
    for name, benchmark_data in benchmarks.items():
        metrics = benchmark_data["metrics"]
        print(
            f"{name:15} | Return: {metrics['total_return']:+.2%} | "
            f"CAGR: {metrics['cagr']:+.2%} | "
            f"Max DD: {metrics['max_drawdown']:+.2%} | "
            f"Sharpe: {metrics['sharpe_ratio']:.2f}"
        )


def _handle_init(args: argparse.Namespace) -> None:
    config_path = Path(args.config)
    config_path.parent.mkdir(parents=True, exist_ok=True)

    default_config = create_default_config()
    default_config.to_file(args.config)

    print(f"Default configuration created at {args.config}")
    print("Edit the configuration file to customize strategies and parameters")


def _handle_validate(args: argparse.Namespace) -> None:
    try:
        config_path = Path(args.config)
        if not config_path.exists():
            print(f"Configuration file not found: {config_path}")
            sys.exit(1)

        config = AppConfig.from_file(args.config)

        for strategy_config in config.strategies:
            try:
                load_strategy(strategy_config)
                print(f"✓ {strategy_config.name}: OK")
            except Exception as exc:
                print(f"✗ {strategy_config.name}: {exc}")

        print("\nConfiguration is valid!")

    except Exception as exc:
        print(f"Configuration validation failed: {exc}")
        sys.exit(1)
