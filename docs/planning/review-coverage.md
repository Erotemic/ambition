# Review coverage

Which code a reviewer has opened, so that the next review can start with the rest.

**How to read it:** "never opened" is a fact. "Opened" is weak: it can be one part of
a file. A review of a diff opens a file and reads only what changed. The counts leave
out tests, data, shaders in the submodules and generated files.

**How to keep it:** After a review, change the rows that you read and the commit
below. There is no check for this page, and it does not need one.

**State at `663c144939`, 2026-12-26:** 1,137,000 lines of code, of which about 235,000
in 1,092 files were never opened in the reviews of December 2026.

| Area | Lines | Never opened | What is unread |
|---|---:|---:|---|
| `scripts/measure` | 36,400 | 23,900 | one-time measuring tools |
| `tools/experimental` | 17,900 | 17,900 | all of it |
| `game/ambition_app_tools` | 23,200 | 15,600 | the combat measuring programs |
| `game/ambition_content` | 57,300 | 14,200 | most of it is move tables |
| `tools/ambition_editor` | 17,200 | 10,200 | `asset_index`, some web pages |
| `game/ambition_app` | 33,100 | 9,000 | developer panels |
| `tools/ambition_ldtk_tools` | 36,500 | 7,800 | `specs`, `room_support`, pictures |
| `crates/ambition_render` | 82,500 | 7,500 | `rendering/actors` next to `rigged`, part of the card view |
| `scripts/checks` | 24,000 | 7,200 | |
| `game/ambition_demo_smash_app` | 7,400 | 7,200 | the ladder and match tools |
| `crates/ambition_dev_tools` | 8,300 | 4,800 | |
| `tools/ambition_moveset_inspector` | 6,300 | 4,300 | |
| `crates/ambition_platformer2d_core` | 56,700 | 3,800 | `frame/thread`, `frame/crossing` |
| `crates/ambition_sim_harness` | 4,500 | 3,200 | |
| `crates/ambition_asset_manager` | 6,600 | 2,900 | |

Smaller areas are not in the table. The four submodules under `tools/` and `game/` are
not counted.

**Where to look first:** the actor files next to `rigged` in `ambition_render`, `frame/thread`
and `frame/crossing` in `ambition_platformer2d_core`, and `ambition_asset_manager`: they ship.
Most of the rest is tools. A fault there costs an agent time, not a player.

**Measured, and not worth a change** (2026-12-26): the hash of the world at a session start
costs 65 ms, and a scan of the session roster at most 0.24 ms in a debug build.
