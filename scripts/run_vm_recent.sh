#!/usr/bin/env bash
# Copy the Ambition debug executable from the first VM and run it.
# Arguments go to run_game.sh: `scripts/run_vm_recent.sh rhythm`.
set -euo pipefail

fail() {
    printf 'run_vm_recent: %s\n' "$*" >&2
    exit 1
}

for tool in aivm jq rsync; do
    command -v "$tool" >/dev/null || fail "Install $tool before you run this script."
done

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

vm_list="$(aivm vm list --json)" || fail "Cannot list VMs with aivm."
vm="$(jq -er '.vms[0].name | strings | select(test("\\A[A-Za-z0-9][A-Za-z0-9.-]*\\z"))' <<< "$vm_list")" ||
    fail "Cannot find a VM name in the aivm VM list."

vm_repo="${AMBITION_VM_REPO:-/home/joncrall/code/ambition}"
binary="target/debug/ambition_game_bin"
local_dir="${CARGO_TARGET_DIR:-$repo_root/target}/debug"

mkdir -p -- "$local_dir"
rsync -a -s --info=progress2 --partial-dir=.rsync-partial -- "$vm:$vm_repo/$binary" "$local_dir/" ||
    fail "Cannot copy $binary from $vm. Make sure the debug executable exists on the VM."

if ! "$local_dir/ambition_game_bin" content "$repo_root/game/ambition_content/assets" --no-asset-check --fingerprint >/dev/null; then
    fail "The executable from $vm cannot validate this checkout's content. For a version mismatch, update the VM checkout to match and run 'cargo build -p ambition_app --bin ambition_game_bin' there."
fi

exec "$repo_root/run_game.sh" --dev --reuse "$@"
