#!/usr/bin/env bash
# Props that stand on nothing (a periodic check, not a gate): each prop whose
# foot rests on no collision, slope, water or other prop's drawn top.
# `scripts/checks/prop_support.sh [--world WORLD ...] [--room PREFIX] [--gap UNITS]`;
# see `tools/ambition_ldtk_tools/ambition_ldtk_tools/prop_support.py`.
set -euo pipefail
repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
exec env PYTHONPATH="$repo_root/tools/ambition_ldtk_tools${PYTHONPATH:+:$PYTHONPATH}" python3 -m ambition_ldtk_tools.prop_support "$@"
