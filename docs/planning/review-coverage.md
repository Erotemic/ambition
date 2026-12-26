# Review coverage

Which code a reviewer has opened, so that the next review can start with the rest.

**How to read it:** "never opened" is a fact. "Opened" is weak: it can be one part of
a file. A review of a diff opens a file and reads only what changed. The counts leave
out tests, data, shaders in the submodules and generated files.

**How to keep it:** After a review, change the rows that you read and the commit
below. There is no check for this page, and it does not need one.

**State at `936d2ee117`, 2026-12-26:** 1,142,000 lines of code, of which about 365,000
in 1,590 files were never opened in the reviews of December 2026.

| Area | Lines | Never opened | What is unread |
|---|---:|---:|---|
| `scripts/measure` | 36,400 | 24,500 | one-time measuring tools |
| `crates/ambition_render` | 82,200 | 22,200 | terrain skins, parallax, the censuses |
| `game/ambition_content` | 56,900 | 20,800 | |
| `tools/experimental` | 17,900 | 17,900 | all of it |
| `tools/ambition_ldtk_tools` | 36,600 | 17,600 | editor art, layout, validation rules |
| `game/ambition_app_tools` | 23,200 | 15,600 | the combat measuring programs |
| `tools/ambition_editor` | 17,200 | 11,700 | web pages, the index of kinds |
| `scripts/checks` | 25,900 | 11,600 | |
| `game/ambition_app` | 33,100 | 11,500 | developer panels |
| `crates/ambition_platformer2d_core` | 56,800 | 9,900 | |
| `game/ambition_demo_smash_app` | 7,400 | 7,200 | the ladder and match tools |
| `crates/ambition_characters` | 42,500 | 7,200 | |
| `game/ambition_demo_twintrack` | 6,800 | 6,800 | all of it |
| `crates/ambition_entity_catalog` | 13,700 | 6,400 | |
| `game/ambition_demo_smash` | 13,800 | 5,900 | |
| `crates/bevy_cards` | 7,900 | 5,200 | |
| `crates/ambition_audio` | 13,400 | 5,100 | the backends |
| `game/ambition_content_modules` | 19,900 | 4,900 | |
| `crates/ambition_dev_tools` | 8,500 | 4,800 | |
| `crates/ambition_extension_sdk` | 5,200 | 4,300 | |

Smaller areas are not in the table. The four submodules under `tools/` and `game/` are
not counted.

**Where to look first:** code that ships and decides something:
`ambition_platformer2d_core`, `ambition_characters`, `ambition_content` and
`ambition_entity_catalog`. The tools can wait: a fault there costs an agent time, not a
player.
