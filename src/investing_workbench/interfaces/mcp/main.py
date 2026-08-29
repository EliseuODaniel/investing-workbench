"""Executable entry point for the local Investing Workbench MCP server."""

from __future__ import annotations

from src.investing_workbench.bootstrap import (
    build_platform_services,
    shutdown_platform_services,
)
from src.investing_workbench.infrastructure.logging import configure_logging

from .server import create_mcp_server


def main() -> None:
    """Run the local MCP server over stdio until its client disconnects."""
    configure_logging()
    services = build_platform_services(autostart_jobs=True)
    server = create_mcp_server(services)
    try:
        server.run(transport="stdio")
    finally:
        shutdown_platform_services(services)


if __name__ == "__main__":  # pragma: no cover
    main()
