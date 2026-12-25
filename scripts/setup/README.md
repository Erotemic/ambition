# Desktop developer setup

Run these commands from the repository root. Add `--plan` to any setup
command to see the selected phases without fetching, installing or building.
Run `./run_developer_setup.sh --help` for the complete flag list.

| Command | Dependencies | Linker and target storage | Assets, checks and navigation | Desktop build |
|---|---|---|---|---|
| `./run_developer_setup.sh` | yes | yes | yes | yes |
| `./run_developer_setup.sh --only-deps` | yes | yes | no | no |
| `./run_developer_setup.sh --assets-only` | yes | no | yes | no |
| `./run_developer_setup.sh --skip-assets` | yes | yes | no | yes |
| `./run_developer_setup.sh --skip-assets --skip-cargo-build` | yes | no | no | no |

## Start incremental development

```bash
./run_developer_setup.sh --only-deps --plan
./run_developer_setup.sh --only-deps
./scripts/regen/assets.sh
./run_game.sh dev
```

The first command previews setup. The second installs the tools and sample
libraries. Some tools, such as sfizz, can require a source build. The last
two commands generate runtime assets and build and run the game. Repeat
only the steps your edits need. For example, run `./scripts/regen/assets.sh sprites`
after a sprite change. Use `./scripts/setup/generated_content.sh` to also
check all assets and refresh the `.agent/` navigation index.

## Combine flags

- Choose at most one of `--only-deps` and `--assets-only`. The latter requires
  asset generation and conflicts with `--skip-assets`.
- Add `--profile` (alias `--full`) to install profiling tools. It always
  enables linker and target setup. It leaves the asset and game choices intact.
- `--skip-cargo-build` (alias `--skip-cargo-check`) skips the game build.
  It also skips linker and target setup unless you use `--only-deps` or `--profile`.
- `--skip-update` keeps the main repository at its current revision.
  `--skip-submodules` independently prevents submodule initialization and updates.
  A fresh clone needs its submodules for the Python and audio phases.
- A skipped prerequisite must already be available if a later phase uses it.
  For example, `--skip-assets` still requests a desktop build by default.
  `--skip-system-packages` skips only the baseline packages. Audio and profiling
  can install their own packages.
- All modes include audio. `--skip-audio-libraries` skips both native audio
  tools and samples. If you also specify `--audio-libraries`, the last audio
  flag wins.

## Phase order

Setup first fast-forwards a tracking `main` when Git can preserve local work.
The table lists the scripts in `scripts/setup/` in execution order. You can
run each script separately.

| Script | Task | Needs first |
|---|---|---|
| `system_packages.sh` | Install desktop and asset pipeline packages | — |
| `rust_toolchain.sh` | Install Rust, rustfmt, Clippy and LLVM tools | — |
| `native_linker.sh --install` | Install and verify the pinned Linux linker | System packages |
| `target_bindmount.sh` | Prepare local Cargo storage on virtiofs | — |
| `profiling_tools.sh` | Install Tracy and analysis tools with `--profile` | Rust |
| `resource_tally.sh` | Enable the local accounting hook | — |
| `submodules.sh` | Initialize submodules and update eligible checkouts on `main` under the [submodule policy](../../docs/recipes/submodules.md) | — |
| `python_tools.sh` | Set up Python environments for tools and scripts. Use `--verify` to check them | Submodules |
| `audio_libraries.sh` | Install native audio tools and instrument libraries. Use `--status` to inspect them | System packages and submodules |
| `generated_content.sh` | Update and check runtime assets, then refresh navigation | Python tools and audio libraries |
| `desktop_check.sh` | Build and link `ambition_game_bin` in the development profile | Rust, linker and runtime assets |

Setup limits workers by available memory and CPU count. Set
`AMBITION_SETUP_JOBS=1` to use one worker per build or render phase.

Native x86-64 Linux Cargo builds use `native_linker.sh` to select mold 2.42.1
by its absolute path. This prevents clang from selecting an older system copy.
Run `scripts/setup/native_linker.sh --install` once on each machine, or use the
umbrella setup. `--check` reports the installed version. A build does not download
tools. Other Cargo targets retain their own linker configuration.

The sample libraries need tens of GB. Set `AMBITION_AUDIO_TOOLS_ROOT` to
choose a writable directory instead of `/data/audio-tools`. Music regeneration
requires the native tools and samples. Run `scripts/setup/audio_libraries.sh --status`
to check an existing installation.

## Other setup commands

| script | when you need it |
|---|---|
| `target_bindmount.sh` | ⛔ **first, every session, on a virtiofs checkout.** `--status` says whether `target/` is bound to local disk. An unbound session builds through the shared mount — minutes per check, and a second full copy of every artifact. See AGENTS.md. |
| `profile_deps.sh` | before the first `scripts/measure/profile_desktop.sh` on a machine. Asks whether the profiling toolchain WORKS rather than whether it is installed — `--check` reports without changing anything. |
| `android_prereqs.sh` | Android SDK/NDK for `build_for_android.sh`. |
| `web_prereq.sh` | wasm target and bindgen for `build_for_web.sh`. |

## Why `profile_deps.sh` is separate from `run_developer_setup.sh --profile`

That flag INSTALLS the profiling toolchain. It cannot tell you the toolchain is
broken, and on `calculex` it was: `apt install g++` reported "already the newest
version" and the profiling build still died at the final link with
`mold: library not found: stdc++`, after all 537 rlibs had compiled.

clang resolves `-lstdc++` against exactly ONE gcc version directory — the newest
complete install under `/usr/lib/gcc/<triple>/` — and passes only that as `-L`.
gcc 9 and gcc 11 both had `libstdc++.so`; clang had selected gcc 12, which did
not. ⭐ **No package list can express that. A question to the compiler answers it
in a second**, which is what `profile_deps.sh` does.

## Adding one

- Take `--help`, and print a header that says what the script prepares and when
  someone needs it.
- Be idempotent: these get re-run, and a second run must be a no-op, not a
  reinstall.
- Prefer CHECKING and naming the fix over silently installing, and make the
  automatic fix the flag rather than the default where the change is large.
- Compute `repo_root` two levels up — ⚠ these live in `scripts/setup/`, not at
  the repo root.
