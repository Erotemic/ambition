#!/usr/bin/env bash
set -euo pipefail

if [[ "${1:-}" == "--help" ]]; then
    printf 'Usage: %s\n' "$0"
    printf 'Capture Scout in Math Town at Medium with the installed 2.5D-capable APK.\n'
    exit 0
fi
if [[ $# -ne 0 ]]; then
    printf 'Usage: %s\n' "$0" >&2
    exit 2
fi

here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
base="${AMBITION_PROFILE_BASE:-$here/../../dev/ambition_dev_measurements/profiles}"
mkdir -p "$base"
out=$(mktemp -d "$base/android-scout-alpha-$(date -u +%Y%m%dT%H%M%SZ).XXXXXX")
printf 'Scout alpha captures in %s\n' "$out"

for parts in direct impostor; do
    for renderer in 2d side-on; do
        card=0
        [[ "$renderer" == 2d ]] || card=1
        "$here/profile_android.sh" screenshot --out "$out" --name "$renderer-$parts" --launch \
            --launch-env AMBITION_BOOT_ROUTE=ambition_gameplay \
            --launch-env AMBITION_AUTOPLAY=math_town \
            --launch-env AMBITION_QUALITY_PROFILE=medium \
            --launch-env "AMBITION_CARD_VIEW=$card" \
            --launch-env "AMBITION_PART_PRESENTATION=$parts" \
            --warmup 10
        preflight="$out/android-$renderer-$parts/math-town-autoplay-preflight.log"
        if [[ "$renderer" == side-on ]] && ! grep -aFq '[renderer] gameplay=side-on' "$preflight"; then
            printf 'Side-on renderer was not confirmed. See %s\n' "$preflight" >&2
            exit 1
        fi
    done
done
