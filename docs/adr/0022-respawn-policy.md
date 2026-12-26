# 0022: Respawn policy — dead stays dead by default; respawning is authored

## Status

Accepted; IMPLEMENTED (2026-07-06). Decided by Jon (2026-07-05 triage of the
infinite-respawn defect; Q29 triage line confirmed 2026-07-06). The authoring
fields and the placement default changed later. Read the
[2026-12-23 note](#2026-12-23-note-current-defaults-and-authoring-fields)
before you author a policy.

## Context

Killed NPCs re-instantiated alive on every room re-entry. The spawn/despawn
machinery was sound; the defect was POLICY spread across three carriers:
a derived `EnemyRespawnPolicy` whose default (`OnRoomReenter`) made the kill
hook write no death flag, a separate `respawn_in_place_seconds` timer path
for sandbags, and a `save_sync` liveness read that a killed-but-unprovoked
peaceful NPC fell through entirely.

## Decision

1. **One authored enum, one carrier.** `RespawnPolicy { DeadStaysDead
   (default), OnRest, OnRoomReenter, InPlace(seconds) }` is authored per
   archetype row (`respawn:` in `character_archetypes.ron`; that file no longer
   exists, see the 2026-12-23 note), carried ONCE on
   `ActorTuning.respawn`, and matched by both death paths (the kill hook's
   flag write and the in-place revive tick). The old derived helper, the
   separate timer field, and the caps duplicates are deleted.
2. **The default is `DeadStaysDead`** — the intuitively-correct rule for a
   unique actor in a persistent world ("Morrowind rules": killing a
   questline-critical NPC is allowed; the narrative consequence is a
   per-GAME choice). The engine makes the correct default the easy one;
   respawning is an AUTHOR'S opt-in (`OnRoomReenter` = the Mob choice).
3. **Policy is ultimately a property of the PLACEMENT.** NPC placements are
   unique by construction: the peaceful spawn plan pins `DeadStaysDead`
   regardless of the mob-tier policy of the combat archetype the NPC borrows
   when provoked. (The `EnemySpawn` LDtk field that overrides a single
   placement now exists; see the 2026-12-23 note.)
4. **Liveness on load is universal.** Construction builds EVERY persistent
   actor in the state its death flag records, provoked or not
   (`construction::PersistedFates`, read when a commit is requested; the
   per-tick save mirror that did this is deleted) — the fall-through branch
   shape is gone, and the missing test now exists.

## 2026-12-23 note: current defaults and authoring fields

There are two defaults. They are different.

| Default | Value | Owner |
|---|---|---|
| Enum default | `DeadStaysDead` | `RespawnPolicy` in `crates/ambition_entity_catalog/src/placements.rs` |
| Enemy placement that states no policy | `OnRoomReenter` | `placement_respawn` and `UNDESCRIBED_BODY_RESPAWN` in `crates/ambition_platformer2d_actor_spawn/src/actor_spawn/mod.rs` |

Thus an `EnemySpawn` with no policy comes back when the player enters the room
again. The enum default does not apply to it. NPC placements stay pinned to
`DeadStaysDead` (`NPC_PLACEMENT_RESPAWN` in `crates/ambition_platformer2d_actor_spawn/src/body_seed/mod.rs`).

Archetype rows do not own the policy now. Author it in LDtk:

- `respawn` on an `EnemySpawn` entity sets the policy of that placement.
- `enemy_respawn` on a level sets the policy of each `EnemySpawn` in that level
  that has no `respawn` value.

The accepted values are `DeadStaysDead`, `OnRoomReenter`, `OnRest` and
`InPlace(seconds)`. Any other value is a load error. `ActorTuning.respawn`
still carries the resolved policy.

## Current implications for agents

Set `respawn` explicitly on each unique or named enemy, usually to
`DeadStaysDead`. Do not rely on a default: an enemy placement with no policy
respawns. Use `OnRoomReenter` for trash mobs, `OnRest` for mini-boss presences
and `InPlace(seconds)` for training sandbags. Never reintroduce a parallel
respawn mechanism —
grow this enum (it is the seam a future wave/`Mob` system extends).
`encounter:*` ids keep their own state machine; boss defeat persists via
the `bosses` save vector, not these flags.
