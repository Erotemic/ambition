# Review coverage

Which code a reviewer has opened, so that the next review can start with the rest.

**How to read it:** "never opened" is a fact. "Opened" is weak: it can be one part of
a file. A review of a diff opens a file and reads only what changed. The counts leave
out tests, data, shaders in the submodules and generated files.

**How to keep it:** After a review, change the rows that you read and the commit
below. There is no check for this page, and it does not need one.

**State at `7242e2fb1f`, 2026-12-27:** 1,142,000 lines of code, of which about 139,000
in 487 files were never opened in the reviews of December 2026 (235,000 the day before).

| Area | Never opened | What is unread |
|---|---:|---|
| `scripts/measure` | 23,200 | one-time measuring tools |
| `tools/experimental` | 17,900 | all of it |
| `game/ambition_app_tools` | 15,600 | the combat measuring programs |
| `tools/ambition_editor` | 10,200 | `asset_index`, some web pages |
| `tools/ambition_ldtk_tools` | 7,500 | `specs`, `room_support`, pictures |
| `game/ambition_demo_smash_app` | 7,000 | the ladder and match tools |
| `game/ambition_content` | 5,600 | move tables |
| `scripts/checks` | 5,300 | |
| `crates/ambition_dev_tools` | 4,800 | the censuses and the profilers |
| `tools/ambition_moveset_inspector` | 4,300 | |

Smaller areas are not in the table. The four submodules under `tools/` and `game/` are
not counted.

**Where to look first:** nearly all code that ships was opened, so "never opened" is no longer a good
guide to where a player's fault is. The next pass can read again, in full, what was read one time or as a diff only: the
asset manager, the content schemas and the extension port types were read one time, with few of their
callers. What is left in the table is tools. A fault there costs an agent time, not a player.

**Measured, and not worth a change** (2026-12-26): the hash of the world at a session start
costs 65 ms, and a scan of the session roster at most 0.24 ms in a debug build.
