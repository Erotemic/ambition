# `ambition_boss_encounter` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_boss_encounter** — Boss encounter domain.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`aftermath`](src/aftermath.rs) | What a fallen boss leaves in the air: nothing that still fights. |
| [`anim`](src/anim.rs) | Boss animation-state derivation from boss-owned runtime state. |
| [`assembly`](src/assembly.rs) | The boss body: a character's body, built by the common seed, with the boss role stated over it. |
| [`attack_geometry`](src/attack_geometry/mod.rs) | Pure authored attack/body volume math; no ECS access or mutation. |
| [`attack_moveset`](src/attack_moveset.rs) | Boss runtime glue for constructing the shared data-driven attack moveset. |
| [`behavior`](src/behavior.rs) | Boss behavior-profile vocabulary (data-driven). |
| [`catalog`](src/catalog.rs) | App-local composition of provider-authored boss data. |
| [`clusters`](src/clusters.rs) | Authoritative boss ECS components and `BossMut` / `BossRef` views. |
| [`conditions`](src/conditions.rs) | Authored boss conditions: "did the player beat this one?" |
| [`conduct`](src/conduct.rs) | Conducted bosses (fast-iteration I7): the adapters of `ambition.boss.conduct`, `ambition.boss.conducted_pose`, `ambition.presentation.drawn_row` and `ambition.feedback.burst`. |
| [`curtain`](src/curtain.rs) | The end of a show: what a boss that retreats leaves on its stage. |
| [`ecs`](src/ecs/mod.rs) | Boss encounter-phase projection, the pattern's situation and fire intent, and body integration systems. |
| [`encounter_entity`](src/encounter_entity.rs) | The encounter as a first-class, optional entity. |
| [`encounter_script`](src/encounter_script.rs) | Encounter-script execution and its actor-specific mechanics. |
| [`events`](src/events.rs) | Boss-encounter presentation sink. |
| [`extension`](src/extension.rs) | The boss domain's extension adapters. |
| [`finish`](src/finish.rs) | The slow-motion finish: the killing blow of a boss that ends a fight slows time (Jon, 2026-10-20: "we need an effect to slow down time when you kill the boss"). |
| [`guard_tell`](src/guard_tell.rs) | The tell of a boss whose hull turns blows: its guard glints. |
| [`hall`](src/hall.rs) | The hall a boss fight happens in: its floor and its walls, measured once from the room. |
| [`ids`](src/ids.rs) | Boss encounter id helper: `encounter_id_from_name` slugs an authored boss name into a stable id (`"Clockwork Warden"` -> `"clockwork_warden"`). |
| [`life_switch`](src/life_switch.rs) | A boss's life, set by a switch (`SwitchAction::BossLife`). |
| [`music`](src/music.rs) | Music candidates from each boss's canonical encounter attempt. |
| [`pattern`](src/pattern/mod.rs) | The boss pattern's authoring: validator, seeds and profile. |
| [`playtest`](src/playtest.rs) | God mode's phase-skipping shots: a player's shot takes a boss to its next phase. |
| [`profile`](src/profile.rs) | Assembled per-boss profile: the content-facing bundle. |
| [`retraction`](src/retraction.rs) | BOSS-REPLAY-RETRACTION (Q51, Q56): a replay that makes a boss undefeated again makes it undefeated for every boss family, and the consequences of the defeat go with it. |
| [`rewards`](src/rewards.rs) | Boss reward-chest sync: the ECS mirror of "this boss placement is cleared, so its authored `DropChest` reward exists in the room". |
| [`rollback_registration`](src/rollback_registration.rs) | Rollback declaration owned by `ambition_boss_encounter`. |
| [`roster`](src/roster.rs) | The lib's generic boss-encounter base. |
| [`rows`](src/rows.rs) | The boss rows of a construction plan. |
| [`session_bosses`](src/session_bosses.rs) | The boss catalog a system reads: the running session's frozen catalog, or the published one when no session runs. |
| [`specs`](src/specs.rs) | App-local boss-encounter spec access. |
| [`systems`](src/systems.rs) | Boss-encounter Bevy systems: the per-frame driver. |
| [`view_rows`](src/view_rows.rs) | The bosses' rows in the core's read models: each boss's feature view, its render identity and its frame. |
| [`yielding`](src/yielding.rs) | A boss that yields: beaten, it is not dead. |

_35 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

Carved out of `ambition_platformer2d_actor` on 2026-08-17 (D33), 7,635
lines. It depends on nothing above it and **no facade re-export stands in the
monolith** — callers name this crate, or reach it as `ambition_platformer2d::boss_encounter`
through the umbrella (which is what the `game.*-umbrella-only` policies require of
a demo).

**Seams worth knowing.**

* The `Progression` phase chain that drives the per-frame boss tick is registered
  by `ambition_platformer2d_runtime`, not here. This crate's systems join its
  public slots (`ProgressionSet::BossAdvance`, `BossHazards`) and the common
  phases; the game's content slots in that chain are `ProgressionSet` variants.
* A boss takes damage through the common body arm (`apply_actor_hit`); this
  crate states the boss's reception in the body's vocabularies
  (`ecs::reception::state_boss_reception_facts`) and owns the death edge
  (`update_boss_encounters`).
* `MountDied` comes from `ambition_platformer2d_shared_tangle::body`, not from the
  monolith's mount coupling that writes it — the message sits below both.
* `test-support` publishes `test_boss_catalog` and `clusters::test_support`. It is
  a dev-only feature because `#[cfg(test)]` does not cross a crate boundary and the
  monolith's boss-adjacent tests build the same shapes. ⛔ never enable it from
  `[dependencies]`.
* `impl SnapshotCursor for BossEncounter` lives in `clusters.rs` because the orphan
  rule puts it there. A field added to what it encodes is a WIRE FORMAT change.
