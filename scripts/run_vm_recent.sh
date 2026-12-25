#!/usr/bin/env bash
# Copy the Ambition release executable from the first VM and run it.
# `scripts/run_vm_recent.sh --dev` copies the debug executable: agents build it
# more often, but our own code in it is not optimized, so it runs slowly.
# Other arguments go to run_game.sh: `scripts/run_vm_recent.sh rhythm`.
set -euo pipefail

fail() {
    printf 'run_vm_recent: %s\n' "$*" >&2
    exit 1
}

profile=release
directory=release
other=debug
args=()
for arg in "$@"; do
    case "$arg" in
        --dev) profile=dev directory=debug other=release ;;
        --release) profile=release directory=release other=debug ;;
        *) args+=("$arg") ;;
    esac
done

for tool in aivm jq rsync ssh; do
    command -v "$tool" >/dev/null || fail "Install $tool before you run this script."
done

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

vm_list="$(aivm vm list --json)" || fail "Cannot list VMs with aivm."
vm="$(jq -er '.vms[0].name | strings | select(test("\\A[A-Za-z0-9][A-Za-z0-9.-]*\\z"))' <<< "$vm_list")" ||
    fail "Cannot find a VM name in the aivm VM list."

vm_repo="${AMBITION_VM_REPO:-/home/joncrall/code/ambition}"
binary="target/$directory/ambition_game_bin"
local_dir="${CARGO_TARGET_DIR:-$repo_root/target}/$directory"

# Say so when the VM's other executable is newer. This is a note only: a VM that
# does not answer it can still copy.
if ssh -n "$vm" "test '$vm_repo/target/$other/ambition_game_bin' -nt '$vm_repo/$binary'" 2>/dev/null; then
    printf 'run_vm_recent: the %s executable on %s is newer than the %s one that runs now.\n' "$other" "$vm" "$directory" >&2
fi

mkdir -p -- "$local_dir"
rsync -a -s --info=progress2 --partial-dir=.rsync-partial -- "$vm:$vm_repo/$binary" "$local_dir/" ||
    fail "Cannot copy $binary from $vm. Build it on the VM (CARGO_INCREMENTAL=0 for release)."

if ! "$local_dir/ambition_game_bin" content "$repo_root/game/ambition_content/assets" --no-asset-check --fingerprint >/dev/null; then
    fail "The executable from $vm cannot validate this checkout's content. For a version mismatch, update the VM checkout to match and build the $directory executable of ambition_app there."
fi

exec "$repo_root/run_game.sh" "--$profile" --reuse "${args[@]}"
