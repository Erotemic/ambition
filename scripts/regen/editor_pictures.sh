#!/usr/bin/env bash
# Draw the pictures the LDtk editor shows: each room's look under the room,
# and an icon or the art of each entity (see ambition_ldtk_tools.editor_pictures).
#   scripts/regen/editor_pictures.sh rooms [--world fantasy] [--room intro_hobford]
#   scripts/regen/editor_pictures.sh entities [--world fantasy]
set -euo pipefail
repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
source "$repo_root/scripts/lib/tool_python.sh"
# Published frames are read with the sprite renderer's own reader.
python_bin="$(ambition_select_tool_python "$repo_root/tools/ambition_sprite2d_renderer" AMBITION_SPRITE_PYTHON)"
export PYTHONPATH="$repo_root/tools/ambition_ldtk_tools:$repo_root/tools/ambition_sprite2d_renderer${PYTHONPATH:+:$PYTHONPATH}"
cd "$repo_root"
exec "$python_bin" -m ambition_ldtk_tools.editor_pictures "$@"
