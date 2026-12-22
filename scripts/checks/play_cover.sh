#!/usr/bin/env bash
# Play that a prop draws over (a periodic check, not a gate): each feature
# (hazard, pickup, switch, spawn, door ...) under a prop drawn over the cast.
# `scripts/checks/play_cover.sh [--world WORLD ...] [--room PREFIX] [--share 0.5]`;
# see `tools/ambition_ldtk_tools/ambition_ldtk_tools/play_cover.py`.
set -euo pipefail
repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
exec env PYTHONPATH="$repo_root/tools/ambition_ldtk_tools${PYTHONPATH:+:$PYTHONPATH}" python3 -m ambition_ldtk_tools.play_cover "$@"
