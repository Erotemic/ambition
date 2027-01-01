---
status: current
last_verified: 2026-11-10
---

# Persistence, settings, and progression

`ambition_persistence` owns durable save and settings vocabulary and save I/O.
Game/provider content owns named quests, rewards, and authored progression.
Simulation owns live entities and temporary state. Presentation reads these
facts; it does not own persistent truth.

## Three different lifetimes

| State | Examples | Owner |
| --- | --- | --- |
| Durable history | Rewards, switches, quest progress, seen events, saved NPC-life facts | Save data plus provider progression integration |
| User preferences | Audio mix, input settings, display options | Persistence settings model and host adapters |
| Live simulation | Entities, movement, timers, captures, active attacks | Simulation and its rollback/construction authority |

Derived menu or HUD models are neither saves nor authoritative simulation.
Persist provider-qualified stable identities rather than raw Bevy `Entity`
handles. Renaming an ID referenced by saved data requires deliberate migration
or compatibility treatment.

## Content and runtime

A provider's `quest_book` source defines quests with ordered steps and optional
`auto_start` behavior. The schema is owned by
`ambition_persistence::quest::content_schema`; Ambition authors its quests at
`game/ambition_content/assets/data/quests.ron`. Preparation checks duplicate
IDs, empty quests and empty conditions.

Use an event such as `FlagSet("ready")` to wait for a change. Use
`When("world.flag_set ready and not world.flag_set late")` to check the
current state. The second step can succeed if the flag was set before
the quest started. Use the [published conditions](../sdk/authored-operations.md)
with explicit names. A quest has no local room or role such as `@self`.

After the events of each tick, the game asks each active condition once.
It records the answers before it changes any quest. Only a definite yes
advances a step. A question with no answer stays open, even with `not`.
The game reports an invalid line when the step first becomes active.

NPC-life `LifeLedger` preserves a character's facts and last planned hour.
`body::life::persist_lives_to_save` publishes changed ledger rows into the
save, and restore reconstructs active lives from those values and the authored
`LifeBook`. See [NPC lives](npc-lives.md).

The **room snapshot** at
`ambition_platformer2d_runtime/src/rollback/room_snapshot.rs` is a separate
mechanism. It restores registered component rows of selected entities. It does
not capture resources or checksums. The hosted-world owner
(`ambition_hosted_world/src/room_rollback.rs`) uses it to rewind and replay one
guest room. See [room replay](room-replay.md). The active GGRS authority and
save/checkpoint lifecycle remain separate concerns.

## Settings

```text
persisted preferences
    -> settings and menu models
    -> host/domain adapters
    -> effective runtime configuration
```

Gameplay consumes effective values without doing disk I/O. File locations
remain platform-owned rather than hardcoded in simulation.

When changing persistence, check the relevant load/restore path and a focused
real usage scenario. Avoid routinely running every settings, quest, rollback,
and save suite for a localized change.
