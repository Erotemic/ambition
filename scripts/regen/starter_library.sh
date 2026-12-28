#!/usr/bin/env bash
# Make the art that a new game has before it draws its own: the library
# `ambition_starter` of `opinions/ambition_standard_game/library`.
#
#   ./scripts/regen/starter_library.sh            # make what is absent or old
#   ./scripts/regen/starter_library.sh --plan     # say what it would make
#   ./scripts/regen/starter_library.sh --check    # exit 1 when something is absent or old
#
# It writes to that library alone, and never to the shared library of Ambition.
set -euo pipefail
repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
export AMBITION_CONTENT_LIBRARY="opinions/ambition_standard_game/library/library.json"
cd "$repo_root"
python3 scripts/regen/generate_library_content.py fonts "$@"
./scripts/regen/sprites.sh "$@"
./scripts/regen/backgrounds.sh --theme starter --skin starter "$@"
