"""Logging configuration for the application."""

from __future__ import annotations

import logging

from .context import request_id_context


class _RequestContextFilter(logging.Filter):
    def filter(self, record: logging.LogRecord) -> bool:
        record.request_id = request_id_context.get()
        return True


def configure_logging(level: int = logging.INFO) -> None:
    """Configure a simple logging baseline once for the process."""
    root_logger = logging.getLogger()
    if root_logger.handlers:
        return

    logging.basicConfig(
        level=level,
        format="%(asctime)s %(levelname)s [%(name)s] request_id=%(request_id)s %(message)s",
    )
    for handler in root_logger.handlers:
        handler.addFilter(_RequestContextFilter())
