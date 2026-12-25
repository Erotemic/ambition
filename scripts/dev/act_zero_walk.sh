#!/usr/bin/env bash
# Record the continuous Act Zero walk on Linux. Allow several hours on software Vulkan.
set -euo pipefail
cd "$(dirname "$0")/../.."
case "${2:-delivery}" in
    delivery) route=the_opening_is_played_from_the_cart_to_the_inn ;;
    rescue) route=the_opening_is_played_the_barrows_first ;;
    raid) route=scout_defends_the_workshop_at_night ;;
    bear) route=the_party_drives_off_the_bear ;;
    *) route= ;;
esac
if (( $# < 1 || $# > 2 )) || [[ -z $route ]]; then
    echo "Usage: scripts/dev/act_zero_walk.sh NEW_DIRECTORY [delivery|rescue|raid|bear]" >&2
    exit 2
fi
command -v ffmpeg >/dev/null
out=$(realpath -m "$1")
mkdir -p "$(dirname "$out")"
mkdir "$out"
if [[ -z ${APP_IT:-} ]]; then
    cargo test -p ambition_app --test app_it --no-run
    driver=(cargo test -p ambition_app --test app_it --)
else
    driver=("$APP_IT")
fi
export AMBITION_QUALITY_PROFILE=medium AMBITION_WALK_EVERY_ROOM=1 AMBITION_OPENING_AUDIO=1
export AMBITION_OPENING_REVIEW="$out" AMBITION_SCENE_TRACE="$out/scenes.tsv"
display=()
if [[ -z ${DISPLAY:-} && -z ${WAYLAND_DISPLAY:-} ]]; then
    display=(xvfb-run -a)
fi
"${display[@]}" python3 scripts/measure/capture_native_audio.py \
    --out "$out/game.raw" --ticks "$out/opening.ticks" --seconds 43200 -- \
    "${driver[@]}" --ignored "$route" --nocapture
# The second app verifies the save. Keep its frames after the game audio ends.
cd "$out"
printf "file 'opening.mkv'\n" > shots.txt
if [[ $route == the_opening_is_played_* ]]; then
    printf "file 'reload.mkv'\n" >> shots.txt
fi
# The native mixer can drain extra buffers after the last game update.
samples=$(( $(stat -c %s opening.ticks) * 48000 / 60 ))
ffmpeg -nostdin -loglevel error -f concat -i shots.txt -f f32le -ar 48000 -ac 2 -i game.raw \
    -map 0:v -map 1:a -c:v copy -c:a aac -af "atrim=end_sample=$samples,apad" -shortest -movflags +faststart walk.mp4
