#!/usr/bin/env bash
# Prepare a checkout for desktop development.
#
# Usage
#   ./run_developer_setup.sh [MODE] [OPTIONS]
#
# Choose a mode
#   (default)       Prepare dependencies, update and check assets, refresh
#                   .agent/ navigation, then build the desktop game.
#   --only-deps     Prepare dependencies, the linker and Cargo target storage.
#                   Skip asset generation, navigation and the game build.
#   --assets-only   Prepare dependencies and update assets and navigation.
#                   Skip desktop build tools and the game build.
#
# Preview and extras
#   --plan          Show which phases would run. Do not change anything.
#   --profile       Add profiling and analysis tools to any mode. This also
#                   prepares the linker and target storage. --full is an alias.
#   -h, --help      Show this help.
#
# Skip individual phases
#   --skip-update           Keep the current revision of the main repository.
#   --skip-submodules       Leave submodules alone, including missing ones.
#   --skip-system-packages  Skip the baseline host packages. Audio and profiling
#                           can still install packages.
#   --skip-rust             Use the existing Rust toolchain.
#   --skip-tally            Skip the local resource accounting hook.
#   --skip-python           Use existing Python tool environments.
#   --skip-audio-libraries  Skip native audio tools and samples (tens of GB).
#                           Music generation needs these on disk already.
#   --skip-assets           Skip assets and navigation. Still build the game
#                           in default mode. Incompatible with --assets-only.
#   --skip-cargo-build      Skip the game build. Keep linker and target setup
#                           only with --only-deps or --profile.
#                           --skip-cargo-check is an alias.
#
# All modes include audio by default. --audio-libraries restores that phase
# after --skip-audio-libraries. Skips do not skip later phases automatically.
# Setup can fast-forward a tracking main. Use both --skip-update and
# --skip-submodules to keep all current revisions.
#
# Incremental development
#   ./run_developer_setup.sh --plan --only-deps
#   ./run_developer_setup.sh --only-deps
#   ./scripts/regen/assets.sh
#   ./run_game.sh dev
#
# Environment
#   AMBITION_SETUP_JOBS       Worker limit (default from CPU and memory)
#   AMBITION_TOOL_PYTHON      Tool Python version (default 3.12)
#   UV_EXCLUDE_NEWER          Package cutoff date (YYYY-MM-DD)
#   AMBITION_AUDIO_TOOLS_ROOT Sample directory (default /data/audio-tools)
#
# See scripts/setup/README.md for the phase table and individual commands.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$repo_root"

AMBITION_SETUP_LABEL=developer-setup
# shellcheck source=scripts/lib/setup_common.sh
. "$repo_root/scripts/lib/setup_common.sh"

setup="$repo_root/scripts/setup"

setup_arguments=("$@")
skip_update=0
skip_system_packages=0
skip_rust=0
skip_submodules=0
skip_python=0
skip_audio_libraries=0
skip_assets=0
skip_cargo_build=0
assets_only=0
only_deps=0
plan=0
skip_tally=0
want_profiling=0

while [ "$#" -gt 0 ]; do
    case "$1" in
        --skip-system-packages) skip_system_packages=1 ;;
        --skip-update) skip_update=1 ;;
        --skip-rust) skip_rust=1 ;;
        --skip-submodules) skip_submodules=1 ;;
        --skip-python) skip_python=1 ;;
        --skip-audio-libraries) skip_audio_libraries=1 ;;
        --skip-assets) skip_assets=1 ;;
        --skip-cargo-build|--skip-cargo-check) skip_cargo_build=1 ;;
        --assets-only) assets_only=1 ;;
        --only-deps) only_deps=1 ;;
        --plan) plan=1 ;;
        --skip-tally) skip_tally=1 ;;
        --profile|--full) want_profiling=1 ;;
        --audio-libraries) skip_audio_libraries=0 ;;
        -h|--help) setup_usage "$repo_root/run_developer_setup.sh"; exit 0 ;;
        *) fatal "Unknown option $1. Run ./run_developer_setup.sh --help." ;;
    esac
    shift
done
# Apply mode defaults after parsing so the order of the flags does not matter.
if (( assets_only && only_deps )); then
    fatal "Choose either --only-deps or --assets-only."
fi
if (( assets_only && skip_assets )); then
    fatal "--assets-only requires asset generation. Remove --skip-assets or use --only-deps."
fi
if (( only_deps )); then
    skip_assets=1
fi
if (( only_deps || assets_only )); then
    skip_cargo_build=1
fi
skip_build_tools=$(( skip_cargo_build && !only_deps && !want_profiling ))

update_checkout() {
    local upstream remote before
    [ "$(git symbolic-ref --quiet --short HEAD)" = main ] || return 0
    if ! upstream="$(git rev-parse --symbolic-full-name '@{upstream}' 2>/dev/null)"; then
        log "main has no upstream. Using the current revision."
        return 0
    fi
    remote="$(git config --get branch.main.remote)"
    log "updating main from ${upstream#refs/remotes/}"
    git fetch --no-recurse-submodules "$remote"
    before="$(git rev-parse HEAD)"
    git -c submodule.recurse=false merge --ff-only --no-autostash --no-overwrite-ignore "$upstream" \
        || fatal "main could not be fast-forwarded. Resolve the Git state or use --skip-update."
    if [ "$before" != "$(git rev-parse HEAD)" ]; then
        # Read the setup script from the new revision.
        AMBITION_SETUP_ALREADY_UPDATED=1 exec "$repo_root/run_developer_setup.sh" "$@"
    fi
}

# Preview and execution use the same phase order and selection.
phase() {
    local skip="$1" description="$2"
    shift 2
    if (( plan )); then
        local action=run
        if (( skip )); then action=skip; fi
        printf '  %-4s  %-22s %s\n' "$action" "${1##*/}" "$description"
    elif (( skip )); then
        log "skipping $description"
    else
        "$@"
    fi
}

if (( plan )); then
    echo "Developer setup plan (no changes)"
fi
if [ "${AMBITION_SETUP_ALREADY_UPDATED:-0}" -eq 0 ]; then
    phase "$skip_update" "Fast-forward main if it tracks an upstream" update_checkout "${setup_arguments[@]}"
fi
unset AMBITION_SETUP_ALREADY_UPDATED
setup_limit_jobs
if (( !plan )); then
    log "using up to $AMBITION_SETUP_JOBS worker(s) per build phase"
fi

phase "$skip_system_packages" "Baseline host packages" "$setup/system_packages.sh"
phase "$skip_rust" "Rust toolchain" "$setup/rust_toolchain.sh"
if (( !plan )); then
    setup_load_cargo_env
    export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-$AMBITION_SETUP_JOBS}"
fi
phase "$skip_build_tools" "Desktop linker" "$setup/native_linker.sh" --install
phase "$skip_build_tools" "Local Cargo target storage" "$setup/target_bindmount.sh"
phase "$(( !want_profiling ))" "Profiling and analysis tools" "$setup/profiling_tools.sh"
phase "$skip_tally" "Resource accounting hook" "$setup/resource_tally.sh"
phase "$skip_submodules" "Authoring tools and content" "$setup/submodules.sh"
phase "$skip_python" "Python tool environments" "$setup/python_tools.sh"
phase "$skip_audio_libraries" "Native audio tools and sample libraries" "$setup/audio_libraries.sh"
phase "$skip_assets" "Runtime assets, checks and navigation" "$setup/generated_content.sh"
phase "$skip_cargo_build" "Desktop game build" "$setup/desktop_check.sh"

if (( plan )); then
    echo "Up to $AMBITION_SETUP_JOBS worker(s) per build phase"
    exit 0
fi
log "Selected setup phases complete."
if (( only_deps )); then
    log "Generate runtime assets with ./scripts/regen/assets.sh"
    log "Then build and run the game with ./run_game.sh dev"
elif (( !skip_cargo_build )); then
    log "Run the game with ./run_game.sh dev"
elif (( !skip_assets )); then
    log "Runtime assets are current."
fi
