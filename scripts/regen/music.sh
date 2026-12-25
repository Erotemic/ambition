#!/usr/bin/env bash
# Re-render and republish all in-game music cues.
#
# Covers every in-game cue through ONE path:
#   - All radio cues: scores/active/* (auto-discovered) plus the curated
#     EXTRA_RADIO_CUES list (example-tree cues we expose on the radio).
#     Driven via `ambition_music_renderer "$music_collection" render-publish`. Adaptive cues
#     (e.g. first_goblin_tune_v2) are detected and published per-section by the
#     SAME path — the renderer publishes each adaptive/<section>/<section>.full.ogg
#     into game/ambition_content_library/generated/runtime/audio/music/generated/. No dedicated installer.
#
# Every run first checks out tools/ambition_music_renderer (and the sprite
# renderer, which holds the publication store) at the commits the superproject
# pins, when they have no local changes, then creates or repairs this machine's
# renderer venv with uv. A fresh clone needs only git, uv and this script.
#
# Usage:
# ./scripts/regen/music.sh --setup            # only that preparation; renders nothing
# ./scripts/regen/music.sh                    # render what changed (see the states below)
# ./scripts/regen/music.sh --list             # the library's cue ids
# ./scripts/regen/music.sh --plan             # each cue's state; * marks what a run renders
# ./scripts/regen/music.sh --check [--loose]  # exit 1 unless every cue is current
#                                             # (--loose: shared-only staleness passes)
# ./scripts/regen/music.sh --json             # with --list/--plan/--check: JSON out
# ./scripts/regen/music.sh --cue id,id        # limit the selection to these cues
# ./scripts/regen/music.sh --registry-only    # publish track names without rendering audio
# ./scripts/regen/music.sh --loose            # keep cues stale only through shared inputs (the default)
# ./scripts/regen/music.sh --only-possibly-stale # render ONLY cues stale through shared inputs (state
#                                             # "shared"); a cue whose own score changed is "stale"
#                                             # and is NOT rendered: a plain run renders those
# ./scripts/regen/music.sh --include-shared   # also render cues stale only through shared inputs
# ./scripts/regen/music.sh --only-missing     # render only cues never published
# ./scripts/regen/music.sh --force            # re-render every selected cue, bypassing the cache
# ./scripts/regen/music.sh --skip-render      # only republish from existing renders
# ./scripts/regen/music.sh --jobs 6           # cue and stem worker budget
#
# A cue's state, against its published bundle:
#   missing  never published
#   stale    its own score, instruments or render code changed
#   damaged  its published files fail their check
#   shared   only shared inputs changed (another score, the tool): its own
#            render would come out the same unless shared code changed it
#   current  published from today's inputs
# A plain run renders missing, stale and damaged cues and refreshes the
# registry; --include-shared adds the shared ones.
#
# A render also makes the smaller encodings that library.json names (Android).
# fill_music_profiles.py adds them to a cue that was published before them.
#
# Useful environment overrides:
#   AMBITION_MUSIC_BACKEND=pretty-midi|fluidsynth-cli|fallback|auto
#                                   # forwarded to the cue renderer
#   AMBITION_MUSIC_PYTHON=/path/to/python
#                                   # overrides the per-machine tool venv
#                                   # (checked, never installed into)
#   AMBITION_ALLOW_STALE_TOOL=1     # run on a renderer behind its pin that
#                                   # has local changes (normally refused)
#   AMBITION_MUSIC_JOBS=6             # total cue and stem worker budget
set -euo pipefail

# ⚠ TWO LEVELS UP: this script lives in `scripts/regen/`, not the repo root.
repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"

renderer_dir="$repo_root/tools/ambition_music_renderer"

# shellcheck disable=SC1091
source "$repo_root/scripts/lib/tool_python.sh"

if [ "${AMBITION_PRODUCER_WORKER:-}" != "music" ] && [ "${1:-}" != "--help" ] && [ "${1:-}" != "-h" ]; then
    # Setup, so a fresh clone or a merged checkout needs no hand steps.
    # 1. The tool trees at their pins. A merge moves a submodule's pointer, not
    #    its files: a renderer left behind runs old sources and lacks the
    #    modules the superproject now calls. The publication store is read from
    #    the sprite renderer's tree.
    python3 "$repo_root/scripts/lib/submodule_pin.py" ensure --label music \
        tools/ambition_music_renderer tools/ambition_sprite2d_renderer || exit 2
    # 2. The renderer's venv, holding THIS checkout's renderer. `.[all]` is what
    #    `tool_projects` in `scripts/setup/python_tools.sh` installs.
    ambition_ensure_tool_python "$renderer_dir" AMBITION_MUSIC_PYTHON '.[all]' music || exit 1
    if [ "${1:-}" = "--setup" ]; then
        [ "$#" -eq 1 ] || { echo "--setup takes no other options" >&2; exit 2; }
        echo "==> music: ready. renderer: $renderer_dir ($(git -C "$renderer_dir" rev-parse --short HEAD 2>/dev/null || echo 'no git'))"
        echo "    python:   $AMBITION_RESOLVED_PYTHON"
        echo "    next:     ./scripts/regen/music.sh --plan   (what a run would render)"
        exit 0
    fi
    exec python3 "$repo_root/scripts/regen/generate_library_content.py" music "$@"
fi

# WHERE generated music lands, declared once for every tool that touches it.
# shellcheck disable=SC1091
source "$repo_root/scripts/lib/asset_roots.sh"
music_collection="$(ambition_library_producer music collection)"
case "$music_collection" in radio|sandbox) ;; *) echo "unsupported music collection: $music_collection" >&2; exit 2 ;; esac

print_help() {
    awk '
        NR == 1 { next }
        /^set -euo pipefail$/ { exit }
        /^#$/ { print ""; next }
        /^# / { sub(/^# /, ""); print }
    ' "$0"
}

skip_render=0
force_render=0
radio_args=()
radio_args+=(--backend "${AMBITION_MUSIC_BACKEND:-pretty-midi}")
radio_args+=(--jobs "${AMBITION_MUSIC_JOBS:-6}")
cue_selection=""
while [ "$#" -gt 0 ]; do
    case "$1" in
        --cue)
            [ "$#" -ge 2 ] || { echo "--cue needs a cue list" >&2; exit 2; }
            cue_selection="$2"
            shift
            ;;
        --cue=*) cue_selection="${1#--cue=}" ;;
        --skip-render)
            skip_render=1
            ;;
        --force|--force-render)
            force_render=1
            radio_args+=(--force-render)
            ;;
        -h|--help) print_help; exit 0 ;;
        *) echo "unknown arg: $1" >&2; exit 2 ;;
    esac
    shift
done

if [ "$skip_render" -eq 1 ] && [ "$force_render" -eq 1 ]; then
    echo "--skip-render and --force cannot be combined" >&2
    exit 2
fi

renderer_py="$(ambition_select_tool_python "$renderer_dir" AMBITION_MUSIC_PYTHON)"
ambition_require_python_module \
    "$renderer_py" ambition_music_renderer \
    "run ./scripts/regen/music.sh --setup (it installs the renderer) or set AMBITION_MUSIC_PYTHON=/path/to/python"

# The sampled instrument libraries. `render_music.sh` — the renderer's own entry
# point — sources this; this script did not, so the REPO-level regen (the path
# run_developer_setup.sh drives) rendered every cue without the SFZ/LV2/VST3/CLAP
# search paths and quietly took the General-MIDI fallback for anything sampled.
# Same one line, so both entry points resolve the same instruments.
audio_tools_env="${AMBITION_AUDIO_TOOLS_ROOT:-/data/audio-tools}/env.sh"
if [ -f "$audio_tools_env" ]; then
    echo "==> instrument libraries: $audio_tools_env"
    # shellcheck disable=SC1090
    # Keep the instrument environment that the producer owner selected.
    if [ "${AMBITION_PRODUCER_OWNER:-}" != "music" ]; then
        source "$audio_tools_env"
    fi
else
    # ⛔ NOT AN FYI. Rendering without these produces General-MIDI stand-ins
    # that are indistinguishable downstream from the real cues — same .ogg, same
    # registry entry, same playback. The renderer refuses for that reason; this
    # says so up front instead of after the first cue fails.
    echo "==> instrument libraries: NONE at ${audio_tools_env%/env.sh}" >&2
    echo "    music cannot be rendered here: every sampled instrument would" >&2
    echo "    silently become a General-MIDI stand-in." >&2
    echo "    install them with:" >&2
    echo "      ./run_developer_setup.sh                                      # installs them by default" >&2
    echo "      tools/ambition_music_renderer/download_ambition_audio_tools.sh /data/audio-tools" >&2
fi

if [ -z "$cue_selection" ]; then
    cue_selection="$("$renderer_py" "$repo_root/scripts/regen/regen_music_registry.py" --list-cues |
        "$renderer_py" -c 'import json, sys; print(",".join(json.load(sys.stdin)))')"
fi
radio_args+=(--cue "$cue_selection")
echo "==> selected library music cues"
if [ "$skip_render" -eq 1 ]; then
    (cd "$renderer_dir" && "$renderer_py" -m ambition_music_renderer "$music_collection" publish "${radio_args[@]}")
else
    (cd "$renderer_dir" && "$renderer_py" -m ambition_music_renderer "$music_collection" render-publish "${radio_args[@]}")
fi

# Project every published OGG into the in-game music registry so newly
# rendered cues are registered automatically (stdlib-only; no venv needed).
echo "==> music registry (music_registry.ron)"
"$renderer_py" "$repo_root/scripts/regen/regen_music_registry.py" \
    --generated-dir "$AMBITION_MUSIC_PUBLISH_ROOT"

"$renderer_py" "$repo_root/scripts/checks/check_regeneration_coverage.py" --family music --cue "$cue_selection"

echo "==> done"
