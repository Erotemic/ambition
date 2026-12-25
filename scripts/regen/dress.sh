#!/usr/bin/env bash
# Dress a room: preview and apply prop, card and backdrop edits together, with
# checks and pictures (see ambition_ldtk_tools.dressing).
#   scripts/regen/dress.sh preview --room intro_hobford --ops ops.json
#   scripts/regen/dress.sh apply   --room intro_hobford --ops ops.json
#   scripts/regen/dress.sh undo    --room intro_hobford
set -euo pipefail
repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
source "$repo_root/scripts/lib/tool_python.sh"
# Card sizes and published frames come from the sprite renderer.
python_bin="$(ambition_select_tool_python "$repo_root/tools/ambition_sprite2d_renderer" AMBITION_SPRITE_PYTHON)"
export PYTHONPATH="$repo_root/tools/ambition_ldtk_tools:$repo_root/tools/ambition_sprite2d_renderer${PYTHONPATH:+:$PYTHONPATH}"
cd "$repo_root"
exec "$python_bin" -m ambition_ldtk_tools.dressing "$@"
