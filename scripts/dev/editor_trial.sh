#!/usr/bin/env bash
# Try room editor edits on a copy of the maps, so that a trial writes no
# source file.
#
#   scripts/dev/editor_trial.sh DIR [COMMAND...]
#
# DIR becomes a tree of links to this checkout, with real copies of what the
# editor writes: the maps, the content data and the editor tools. An editor
# server for the copy starts, COMMAND runs in DIR, and the server stops.
# Without a COMMAND only the copy is made. An existing DIR is used as it is:
# remove it to start again.
#
#   scripts/dev/editor_trial.sh /tmp/trial target/debug/capture_scene \
#     intro_high_meadow player out.png 1600x900 --include-ui \
#     --press 'key:shift+f11,until:Saved'
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd)
dir=${1:?usage: editor_trial.sh DIR [COMMAND...]}
shift

# Link each entry of $1 into $2, but for the names after them.
link_all() {
    local from=$1 to=$2 entry name
    shift 2
    mkdir -p "$to"
    for entry in "$from"/* "$from"/.[!.]*; do
        [ -e "$entry" ] || continue
        name=${entry##*/}
        case " $* " in *" $name "*) continue ;; esac
        [ -e "$to/$name" ] || ln -s "$entry" "$to/$name"
    done
}

if [ ! -e "$dir" ]; then
    link_all "$repo" "$dir" game tools assets scripts .agent .git
    link_all "$repo/game" "$dir/game" ambition_content ambition_content_library ambition_map_assets
    link_all "$repo/game/ambition_content" "$dir/game/ambition_content" assets
    link_all "$repo/game/ambition_content_library" "$dir/game/ambition_content_library" authored
    link_all "$repo/tools" "$dir/tools" ambition_editor ambition_ldtk_tools
    # The server shows its last index. The copy only needs one to start.
    mkdir -p "$dir/.agent/asset_inspector"
    cp "$repo"/.agent/asset_inspector/*.{js,json,html} "$dir/.agent/asset_inspector/" 2>/dev/null || true
    # A Python tool finds the repository from its own real path.
    for tree in scripts game/ambition_map_assets game/ambition_content/assets \
        game/ambition_content_library/authored tools/ambition_editor tools/ambition_ldtk_tools; do
        mkdir -p "$dir/$tree"
        tar -C "$repo/$tree" --exclude=.venv --exclude=__pycache__ --exclude=.git -cf - . | tar -C "$dir/$tree" -xf - &
    done
    wait
    # With `BEVY_ASSET_ROOT` the game reads both asset sources from `assets`.
    link_all "$dir/game/ambition_content/assets" "$dir/assets"
    link_all "$repo/assets" "$dir/assets"
fi
dir=$(cd "$dir" && pwd)
[ $# -gt 0 ] || { echo "$dir"; exit 0; }

port=${AMBITION_TRIAL_PORT:-8791}
cd "$dir"
# The server runs as a child of its own launcher, so the group is stopped.
set -m
python3 scripts/asset_inspector.py serve --no-refresh --host 127.0.0.1 --port "$port" >"$dir/server.log" 2>&1 &
server=$!
set +m
trap 'kill -- -$server 2>/dev/null || true' EXIT
for _ in $(seq 100); do
    curl -s -o /dev/null "http://127.0.0.1:$port/" && break
    kill -0 $server 2>/dev/null || { cat "$dir/server.log" >&2; exit 1; }
    sleep 0.2
done
AMBITION_EDITOR_ADDR="127.0.0.1:$port" BEVY_ASSET_ROOT="$dir" \
    AMBITION_CONTENT_ASSETS="$dir/game/ambition_content/assets" "$@"
