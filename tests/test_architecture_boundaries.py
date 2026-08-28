"""Executable dependency rules for the modular-monolith boundaries."""

from __future__ import annotations

import ast
from pathlib import Path

PROJECT_PACKAGE = Path("src/investing_workbench")


def _imports_under(root: Path) -> list[tuple[Path, str]]:
    imports: list[tuple[Path, str]] = []
    for path in root.rglob("*.py"):
        tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
        for node in ast.walk(tree):
            if isinstance(node, ast.ImportFrom) and node.module:
                imports.append((path, node.module))
            elif isinstance(node, ast.Import):
                imports.extend((path, alias.name) for alias in node.names)
    return imports


def test_domain_depends_only_on_domain_modules_inside_the_project() -> None:
    violations = [
        f"{path}:{module}"
        for path, module in _imports_under(PROJECT_PACKAGE / "domain")
        if module.startswith("src.") and not module.startswith("src.investing_workbench.domain")
    ]

    assert violations == []


def test_infrastructure_does_not_depend_on_application_or_interfaces() -> None:
    forbidden = (
        "src.api",
        "src.investing_workbench.application",
        "src.investing_workbench.interfaces",
    )
    violations = [
        f"{path}:{module}"
        for path, module in _imports_under(PROJECT_PACKAGE / "infrastructure")
        if module.startswith(forbidden)
    ]

    assert violations == []


def test_application_does_not_depend_on_api_or_interfaces() -> None:
    forbidden = ("src.api", "src.investing_workbench.interfaces")
    violations = [
        f"{path}:{module}"
        for path, module in _imports_under(PROJECT_PACKAGE / "application")
        if module.startswith(forbidden)
    ]

    assert violations == []


def test_legacy_data_and_engine_modules_are_only_reached_through_adapters() -> None:
    forbidden = ("src.data", "src.selic", "src.engine")
    checked_roots = [
        PROJECT_PACKAGE / "domain",
        PROJECT_PACKAGE / "application",
        PROJECT_PACKAGE / "interfaces",
    ]
    violations = [
        f"{path}:{module}"
        for root in checked_roots
        for path, module in _imports_under(root)
        if module.startswith(forbidden)
    ]

    assert violations == []
