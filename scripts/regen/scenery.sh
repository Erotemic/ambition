#!/usr/bin/env bash
# Carry Scene Composer compositions into rooms as SceneryCard entities.
# `scripts/regen/scenery.sh plan|apply|list [--room ROOM]`; see
# `tools/ambition_ldtk_tools/ambition_ldtk_tools/scenery.py`.
set -euo pipefail
repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
source "$repo_root/scripts/lib/tool_python.sh"
# The composer registry imports the sprite renderer's painters.
python_bin="$(ambition_select_tool_python "$repo_root/tools/ambition_sprite2d_renderer" AMBITION_SPRITE_PYTHON)"
export PYTHONPATH="$repo_root/tools/ambition_ldtk_tools:$repo_root/tools/ambition_sprite2d_renderer${PYTHONPATH:+:$PYTHONPATH}"
cd "$repo_root"
exec "$python_bin" -m ambition_ldtk_tools.scenery "$@"
