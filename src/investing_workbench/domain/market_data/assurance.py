"""Contracts for evidence-backed market-data assurance."""

from __future__ import annotations

from dataclasses import asdict, dataclass, field
from enum import StrEnum
from typing import Any


class DataAssuranceLevel(StrEnum):
    """Evidence level claimed and independently checked for one dataset."""

    UNVERIFIED = "unverified"
    VENDOR_CURRENT = "vendor_current"
    POINT_IN_TIME = "point_in_time"
    AUTHORITATIVE_POINT_IN_TIME = "authoritative_point_in_time"


class DataAssuranceRequirement(StrEnum):
    """Minimum assurance accepted by a simulation request."""

    BEST_AVAILABLE = "best_available"
    POINT_IN_TIME = "point_in_time"
    AUTHORITATIVE_POINT_IN_TIME = "authoritative_point_in_time"


@dataclass(frozen=True, slots=True)
class DataAssuranceCheck:
    """One deterministic receipt in the data-assurance audit."""

    check_id: str
    status: str
    message: str
    details: dict[str, Any] = field(default_factory=dict)

    def to_dict(self) -> dict[str, Any]:
        return asdict(self)


@dataclass(frozen=True, slots=True)
class DataAssuranceReport:
    """Bounded verdict for one exact dataset and manifest pair."""

    status: str
    requirement: str
    observed_level: str
    requirement_met: bool
    manifest_path: str | None
    checks: tuple[DataAssuranceCheck, ...]
    limitations: tuple[str, ...] = ()

    def to_dict(self) -> dict[str, Any]:
        return {
            "status": self.status,
            "requirement": self.requirement,
            "observed_level": self.observed_level,
            "requirement_met": self.requirement_met,
            "manifest_path": self.manifest_path,
            "checks": [check.to_dict() for check in self.checks],
            "limitations": list(self.limitations),
        }


__all__ = [
    "DataAssuranceCheck",
    "DataAssuranceLevel",
    "DataAssuranceReport",
    "DataAssuranceRequirement",
]
