"""Export the canonical FastAPI OpenAPI document deterministically."""

from __future__ import annotations

import json
from argparse import ArgumentParser
from pathlib import Path

from src.api.main import app


def main() -> None:
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--output", default="contracts/openapi.json")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    output_path = Path(args.output)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    schema = app.openapi()
    rendered = json.dumps(schema, indent=2, sort_keys=True) + "\n"
    if args.check:
        if not output_path.exists() or output_path.read_text(encoding="utf-8") != rendered:
            raise SystemExit(
                f"OpenAPI contract drift detected in {output_path}; run the generator"
            )
        print(f"Verified {len(schema.get('paths', {}))} OpenAPI paths in {output_path}")
        return
    output_path.write_text(rendered, encoding="utf-8")
    print(f"Exported {len(schema.get('paths', {}))} paths to {output_path}")


if __name__ == "__main__":
    main()
