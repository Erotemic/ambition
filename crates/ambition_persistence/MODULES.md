# `ambition_persistence` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_persistence** — Saved game, quest, and settings shapes for Ambition.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`durable_section`](src/durable_section.rs) | A part of the durable save that one native domain owns. |
| [`host`](src/host/mod.rs) | Host-facing settings vocabulary. |
| [`npc_provocation`](src/npc_provocation.rs) | Durable provocation facts and their saved-flag reducer. |
| [`quest`](src/quest/mod.rs) | Quest data types and progression rules. |
| [`rollback_registration`](src/rollback_registration.rs) | Rollback declaration owned by `ambition_persistence`. |
| [`save`](src/save.rs) | Sandbox save game I/O + autosave. |
| [`save_data`](src/save_data.rs) | Pure save-game data shapes (`AmbitionGameSaveData`, `PersistedEncounter`, `PersistedSwitch`, ability/quest flags) — the vocabulary the save format is built from. |
| [`settings`](src/settings/mod.rs) | User-facing persisted settings data. |
| [`store`](src/store.rs) | Where a persisted file's bytes go, per platform. |
| [`story`](src/story.rs) | Story milestones: the named points of a story, as data. |

_10 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
