# Review coverage

Which code a reviewer has opened, so that the next review can start with the rest.

**How to read it:** "never opened" is a fact. "Opened" is weak: it can be one part of
a file. A review of a diff opens a file and reads only what changed. The counts leave
out tests, data, shaders in the submodules and generated files.

**How to keep it:** After a review, change the rows that you read and the commit
below. There is no check for this page, and it does not need one.

**State at `edca4a6647`, 2026-12-26:** 1,142,000 lines of code, of which about 253,000
in 1,164 files were never opened in the reviews of December 2026.

| Area | Lines | Never opened | What is unread |
|---|---:|---:|---|
| `scripts/measure` | 36,400 | 23,900 | one-time measuring tools |
| `tools/experimental` | 17,900 | 17,900 | all of it |
| `game/ambition_app_tools` | 23,200 | 15,600 | the combat measuring programs |
| `game/ambition_content` | 56,900 | 14,200 | most of it is move tables |
| `tools/ambition_editor` | 17,200 | 10,700 | `asset_index`, some web pages |
| `game/ambition_app` | 33,100 | 9,900 | developer panels |
| `crates/ambition_render` | 82,200 | 8,800 | rigged actors, part of the card view |
| `tools/ambition_ldtk_tools` | 36,600 | 8,500 | `specs`, `room_support`, pictures |
| `crates/ambition_platformer2d_core` | 56,800 | 7,300 | `frame/material_cast` |
| `scripts/checks` | 25,900 | 7,200 | |
| `game/ambition_demo_smash_app` | 7,400 | 7,200 | the ladder and match tools |
| `crates/ambition_dev_tools` | 8,500 | 4,800 | |
| `tools/ambition_moveset_inspector` | 6,300 | 4,300 | |
| `game/ambition_demo_mary_o` | 20,000 | 4,100 | |
| `crates/ambition_sprite_sheet` | 17,700 | 3,700 | |

Smaller areas are not in the table. The four submodules under `tools/` and `game/` are
not counted.

**Where to look first:** `material_cast` in `ambition_platformer2d_core` and the rigged
actors in `ambition_render`: they ship, and they are hard. Then what is left of Mary-O and
`ambition_sprite_sheet`. The tools can wait: a fault there costs an agent time, not a player.

**Measured, and not worth a change** (2026-12-26): the hash of the world at a session start
costs 65 ms, and a scan of the session roster at most 0.24 ms in a debug build.
