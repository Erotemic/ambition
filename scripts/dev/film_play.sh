#!/usr/bin/env bash
# Watch a scripted play of a part of the game: run it, film it, caption it.
#
# Usage:
#   scripts/dev/film_play.sh --list
#   scripts/dev/film_play.sh PLAY [OUT_DIR] [--size WxH]   # the video
#   scripts/dev/film_play.sh PLAY --check                  # play it, no film (fast)
#   ... --from PART --to PART                              # only some of its parts
#
# A play is a test that calls `Play::open("PLAY", ...)`
# (`game/ambition_app/tests/common/play.rs` says how to write one). It drives
# the shipped game by keys. The captions name each step, and each cheat.
#
# The film is silent: OUT_DIR/PLAY.mp4, by default target/films/PLAY/<time>/.
# The size is 960x540; its width must be a multiple of 64. With no GPU a film
# takes many times its own length.
#
# Environment:
#   APP_IT=path                     use this test binary, with no build
#   AMBITION_QUALITY_PROFILE=...    default medium
set -euo pipefail
cd "$(dirname "$0")/../.."
tests=game/ambition_app/tests

usage() { awk 'NR > 1 { if (!/^#/) exit; sub(/^# ?/, ""); print }' "$0"; }
# Each play and its test: the `fn` that is over its `Play::open`.
plays() {
    grep -rlF 'Play::open("' "$tests" --include='*.rs' | while read -r file; do
        awk '/^ *(pub(\([a-z]+\))? )?fn /{ name=$0; sub(/.*fn /, "", name); sub(/[(<].*/, "", name) }
             match($0, /Play::open\("[^"]+"/) { play=substr($0, RSTART+12, RLENGTH-13); print play "\t" name }' "$file"
    done | sort -u
}

play= out= check= size=960x540
while (( $# )); do
    case "$1" in
        -h|--help) usage; exit 0 ;;
        --list) plays | column -t -s $'\t'; exit 0 ;;
        --check) check=1 ;;
        --from) export AMBITION_PLAY_FROM=${2:?--from needs a part}; shift ;;
        --to) export AMBITION_PLAY_TO=${2:?--to needs a part}; shift ;;
        --size) size=${2:?--size needs WxH}; shift ;;
        -*) echo "unknown option: $1" >&2; exit 2 ;;
        *) if [[ -z $play ]]; then play=$1; elif [[ -z $out ]]; then out=$1; else usage >&2; exit 2; fi ;;
    esac
    shift
done
[[ -n $play ]] || { usage >&2; exit 2; }
test=$(plays | awk -F'\t' -v play="$play" '$1 == play { print $2; exit }')
[[ -n $test ]] || { echo "No play named '$play'. The plays:" >&2; plays >&2; exit 2; }

if [[ -n ${APP_IT:-} ]]; then
    run=("$APP_IT")
else
    cargo test -p ambition_app --test app_it --no-run
    run=(cargo test -q -p ambition_app --test app_it --)
fi
run+=(--ignored --nocapture "$test")
if [[ -n $check ]]; then
    exec env -u AMBITION_FILM "${run[@]}"
fi

command -v ffmpeg >/dev/null || { echo "Install FFmpeg with libx264 and libass." >&2; exit 1; }
out=$(realpath -m "${out:-target/films/$play/$(date +%Y%m%d-%H%M%S)}")
[[ ! -e $out/$play.mkv ]] || { echo "$out has a film: choose a new folder." >&2; exit 2; }
mkdir -p "$out"
# The asset loader can open many files at the same time.
ulimit -Sn 65535 2>/dev/null || true
echo "Filming $play into $out (log: $out/play.log)"
if ! AMBITION_FILM=$out AMBITION_FILM_SIZE=$size AMBITION_QUALITY_PROFILE=${AMBITION_QUALITY_PROFILE:-medium} \
    "${run[@]}" >"$out/play.log" 2>&1; then
    grep -E "^\[play|panicked|^the player|test result" -A2 "$out/play.log" | tail -30 >&2
    echo "The play did not finish. $out/$play.mkv holds the film up to there." >&2
    exit 1
fi
grep "^\[play" "$out/play.log" || true
cd "$out"
ffmpeg -nostdin -loglevel error -y -i "$play.mkv" -vf "ass=$play.ass" \
    -c:v libx264 -preset medium -crf 20 -threads 2 -pix_fmt yuv420p -movflags +faststart "$play.mp4"
echo "Wrote $out/$play.mp4"
