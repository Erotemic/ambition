#!/usr/bin/env python3
"""Check and inspect explicit content decisions; never infer approval from files."""
import argparse
import json
from pathlib import Path
import re
import sys

REGISTRY = Path(__file__).resolve().parents[1] / "docs/authoring/content-decisions.json"
STATUSES = {"protected", "delegated", "placeholder", "rejected", "unaudited"}
ID = re.compile(r"[a-z][a-z0-9_]*(?:\.[a-z][a-z0-9_]*)+")
FIELDS = {"id", "status", "subject", "requirement", "source", "locations"}


def unique_object(pairs):
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise ValueError(f"duplicate field: {key}")
        obj[key] = value
    return obj


def load(path=REGISTRY):
    data = json.loads(path.read_text(), object_pairs_hook=unique_object)
    if not isinstance(data, dict) or set(data) != {"schema_version", "default_status", "decisions"}:
        raise ValueError("invalid registry fields")
    if data["schema_version"] != 1 or data["default_status"] != "unaudited":
        raise ValueError("unknown version or default approval policy")
    entries = data["decisions"]
    if not isinstance(entries, list) or not entries:
        raise ValueError("decisions must be a nonempty list")
    ids = set()
    for entry in entries:
        if not isinstance(entry, dict) or set(entry) != FIELDS:
            raise ValueError(f"invalid decision fields: {entry!r}")
        key = entry["id"]
        if not isinstance(key, str) or not ID.fullmatch(key) or key in ids:
            raise ValueError(f"invalid or duplicate id: {key!r}")
        ids.add(key)
        if entry["status"] not in STATUSES:
            raise ValueError(f"invalid status for {key}")
        for field in ("subject", "requirement", "source"):
            if not isinstance(entry[field], str) or not entry[field].strip():
                raise ValueError(f"missing {field} for {key}")
        loc = entry["locations"]
        if not isinstance(loc, list) or not loc or any(
            not isinstance(p, str) or not p or Path(p).is_absolute() or ".." in Path(p).parts for p in loc
        ):
            raise ValueError(f"invalid location hints for {key}")
    return entries


def related(entries, scope):
    if not re.fullmatch(r"[a-z][a-z0-9_]*(?:\.[a-z][a-z0-9_]*)*", scope):
        raise ValueError(f"invalid dotted scope: {scope!r}")
    return [e for e in entries if e["id"].startswith("game.") or e["id"] == scope
            or e["id"].startswith(scope + ".") or scope.startswith(e["id"] + ".")]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("check")
    show = sub.add_parser("show")
    show.add_argument("scope")
    args = parser.parse_args(argv)
    try:
        entries = load()
        if args.command == "check":
            print(f"{len(entries)} decisions checked (metadata only)")
        else:
            matches = related(entries, args.scope)
            print("Default for unlisted properties: unaudited. Preserve other established contracts.")
            for entry in matches:
                print(f"{entry['id']} [{entry['status']}] {entry['subject']}")
                print(f"  {entry['requirement']}")
                print(f"  Source: {entry['source']}")
                print("  Locations: " + ", ".join(entry["locations"]))
        return 0
    except (OSError, ValueError, TypeError) as err:
        print(f"content decisions: {err}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
