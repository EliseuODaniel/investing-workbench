"""Runtime provenance receipts for persisted research artifacts."""

from __future__ import annotations

import os
import platform
import subprocess
from importlib.metadata import PackageNotFoundError, version
from pathlib import Path


def _package_version(name: str) -> str:
    try:
        return version(name)
    except PackageNotFoundError:
        return "unknown"


def _git_value(root: Path, *args: str) -> str | None:
    try:
        completed = subprocess.run(
            ["git", *args],
            cwd=root,
            check=True,
            capture_output=True,
            text=True,
            timeout=2,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    return completed.stdout.strip() or None


def build_runtime_provenance(project_root: Path | str = ".") -> dict[str, object]:
    """Capture code and dependency identity without requiring a Git checkout."""
    root = Path(project_root).resolve()
    revision = (
        os.getenv("IWB_BUILD_REVISION")
        or os.getenv("GITHUB_SHA")
        or _git_value(root, "rev-parse", "HEAD")
        or "unknown"
    )
    dirty_output = _git_value(root, "status", "--porcelain", "--untracked-files=normal")
    return {
        "schema_version": 1,
        "application": "investing-workbench",
        "application_version": _package_version("investing-workbench"),
        "source_revision": revision,
        "source_dirty": bool(dirty_output) if dirty_output is not None else None,
        "python_version": platform.python_version(),
        "platform": platform.platform(),
        "dependencies": {
            name: _package_version(name)
            for name in (
                "exchange-calendars",
                "fastapi",
                "httpx",
                "matplotlib",
                "mplfinance",
                "numpy",
                "pandas",
                "plotly",
                "pyarrow",
                "pydantic",
                "pypdf",
                "PyYAML",
                "scipy",
                "statsmodels",
                "uvicorn",
                "yfinance",
            )
        },
    }
