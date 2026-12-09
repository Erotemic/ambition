#!/usr/bin/env bash
# Transfer accepted generated assets between development checkouts.
set -euo pipefail
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
exec python3 -B "$root/scripts/regen/sync_assets.py" "$@"
