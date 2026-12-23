#!/usr/bin/env bash
# Rebuild the silent Act Zero review reel from the current game assets.
set -euo pipefail
cd "$(dirname "$0")/../.."
out=target/reels/act-zero
export AMBITION_QUALITY_PROFILE=medium
if (( $# )); then
    echo "Usage: scripts/dev/act_zero_reel.sh" >&2
    echo "Set CAPTURE_SCENE to use a prebuilt capture_scene binary." >&2
    exit 2
fi
command -v ffmpeg >/dev/null || { echo "Install FFmpeg with libx264." >&2; exit 1; }
display=()
if [[ -z ${DISPLAY:-} && -z ${WAYLAND_DISPLAY:-} ]]; then
    command -v xvfb-run >/dev/null || { echo "Install Xvfb or connect a display." >&2; exit 1; }
    display=(xvfb-run -a)
fi
if [[ -z ${CAPTURE_SCENE:-} ]]; then
    cargo build -p ambition_app_tools --features capture --bin capture_scene
    CAPTURE_SCENE=${CARGO_TARGET_DIR:-target}/debug/capture_scene
fi
# The asset loader can open many files at the same time.
ulimit -Sn 65535 2>/dev/null || true
mkdir -p "$out"
work=$(mktemp -d "$out/take.XXXXXXXX")
echo "Capture directory: $work"
trap 'echo "Capture failed. See $work for logs and frames." >&2' ERR
timeline=$work/scenes.txt

shot() {
    local name=$1 room=$2 focus=$3 frames=$4 stride=$5
    shift 5
    local log=$work/$name.log i frame
    # The raid needs time for dialogue and the door charge before the cut.
    local warmup=18
    if [[ $name == burst ]]; then
        warmup=380
    fi
    echo "Recording $name ($room)"
    "${display[@]}" "$CAPTURE_SCENE" "$room" "$focus" "$work/$name.png" 880x495 \
        --warmup "$warmup" --tick-per-frame --frames "$frames" --stride "$stride" "$@" >"$log" 2>&1 ||
        { tail -20 "$log" >&2; return 1; }
    grep -Fq 'visual quality `medium`' "$log" || { echo "Check quality in $log" >&2; return 1; }
    # Each frame lasts for one stride of the 60 Hz simulation.
    local duration
    duration=$(LC_ALL=C awk -v ticks="$stride" 'BEGIN {print ticks/60}')
    for ((i=0; i<frames; i++)); do
        printf -v frame '%s.%04d.png' "$name" "$i"
        [[ -s $work/$frame ]] || { echo "Missing $frame" >&2; return 1; }
        printf "file '%s'\nduration %s\n" "$frame" "$duration" >>"$timeline"
    done
}

# Cut order. Each shot gives the name, room, focus, frame count and tick stride.
shot wake intro_wake_room player 7 12
shot slope intro_hobford_lane 1630,878 8 10 --player-at 1360,762@1 --player-holds right@1
shot grove intro_woods 1000,360 5 12 --player-at 876,280@1 --player-holds right+jump@2
shot crossing hobford_lower_meadow 1070,417 11 9 --player-at 764,408@1 \
    --player-holds right@1 --player-holds right+jump@39 --player-holds right@65
shot ledge hobford_lower_meadow 1880,350 11 9 --player-at 1550,480@1 \
    --player-holds right+jump@4 --player-holds right@20 --player-holds right+jump@47 --player-holds right@60
shot talk hobford_lower_meadow 2780,410 6 14 --player-at 2660,482@1 \
    --player-holds right@2 --player-holds none@18

confirm=()
for ((tick=16; tick<=660; tick+=16)); do
    confirm+=(--player-holds "confirm@$tick" --player-holds "none@$((tick+1))")
done
shot burst intro_wake_room 1370,1008 24 10 --save-flag intro_wake_seen --save-flag intro_started --save-flag intro_nightfall_seen --save-flag intro_raid_ready \
    --save-flag intro_door_barred --save-flag alice_left_workshop "${confirm[@]}"
shot town intro_hobford player 7 12 --player-holds right@1
shot gorge intro_fell player 7 12 --player-holds right@1
shot tomb intro_barrow_royal_tomb player 7 12 --player-holds right@1
shot impact intro_gate_clearing 1700,565 8 12 --flag intro_bear_drop@23 \
    --flag hobford_dial_smashed@80 --save-flag hobford_barrier_lifted
shot siding frontier_siding_station player 7 12 --player-holds right@1
shot inn frontier_lie_down_inn player 7 12 --player-holds right@1

# Pad one row for 4:2:0. Keep the previous reel until the encoder succeeds.
ffmpeg -loglevel error -nostdin -xerror -f concat -i "$timeline" -vf pad=880:496 \
    -r 30 -an -c:v libx264 -crf 16 -threads 2 -pix_fmt yuv420p -movflags +faststart "$work/opening.mp4"
mv "$work/opening.mp4" "$out/opening.mp4"
trap - ERR
rm -r -- "$work"
echo "Wrote $out/opening.mp4"
