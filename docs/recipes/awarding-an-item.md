---
status: current
last_verified: 2026-12-25
---

# Award an item

Any item of the catalog (`items.ron`) can be an award: an ability, a held
item, a consumable or a costume. Name it by its `id`. A grant stops at the
item's `stack`, so to award an ability twice does no harm.

## In data

| Awarded by | Where | How |
|---|---|---|
| A chest | `ChestSpawn.reward` (LDtk) | `item:shuriken` |
| A thing on the ground | `PickupSpawn.kind` (LDtk) | `item:shuriken` |
| A defeated enemy | `EnemySpawn.reward` (LDtk) | `item:shuriken` |
| A cleared encounter's chest | `EncounterTrigger.reward` (LDtk) | `item:shuriken` |
| A breakable | `reward: Item`, `reward_item` (LDtk) | stackable consumables only |
| A boss | `boss_profiles.ron` | `reward_ability: Some("shuriken")`, or a chest: `reward: DropChest(..)` |
| A quest | `quests.ron` | `reward: Some((banner: "..", items: [(item: "shuriken", count: 1)]))` |
| A conversation or a scene | Yarn | `<<give_item "shuriken" 1>>` |

The LDtk rewards also take `currency:50` and `health:2`. A chest, a pickup
and an encounter also take `flag:<flag>`.

A world file offers the field in LDtk after its entity definition has it:

```bash
$L def update-entity EnemySpawn <world>.ldtk --add-field reward:String: --in-place
```

An enemy drops its award where it falls, and Scout picks it up. The drop is
lost if Scout leaves the room without it. An enemy that comes back drops it
again. For an enemy that stays dead, use a chest, a quest or a script for an
award that a player must not lose.

## In a script

A script can award on a condition of its own. Ask for an
[`inventory_exchange`](../sdk/inventory-exchanges.md) with a grant and no
cost. The item goes in the bag at once: nothing falls, and nothing is lost.

This script watches one placed enemy of a room and awards an item when it is
defeated. Replace the room, the placement and the item. A placement's name is
its `id` field, or its LDtk `iid` when it has none.

```rhai
const PLACEMENT = "EnemySpawn-0140";
const AWARD = "manacell";

fn declare() {
    #{provider: "my_game", key: "award", schemas: [
        #{key: "award.watch", fields: [#{tag: 1, name: "downs", kind: "u32"}]},
    ], entries: [
        #{key: "room", phase: "actor_think", trigger: #{port: "story_began", selector: "basement_enemies"},
          requests: ["resolve_authored_objects"], limit: 1},
        #{key: "found", phase: "actor_think", trigger: #{port: "action_result", selector: "found"},
          requests: ["attach_behaviors"], limit: 1},
        #{key: "down", phase: "actor_think", trigger: #{port: "object_defeated", selector: "defeated"},
          writes: ["award.watch"], requests: ["inventory_exchange"], limit: 1},
        #{key: "done", phase: "actor_think", trigger: #{port: "action_result", selector: "done"}},
    ]}
}

// Once for each visit to the room: find the enemy.
fn room() {
    this.requests.push(request("resolve_authored_objects", #{placements: [global::PLACEMENT],
        reply: #{request: 0, selector: "my_game::award/found"}}));
}

// Watch it, by a method of its own.
fn found() {
    if !this.trigger.terminal { return; }
    if this.trigger.stage != "applied" { throw this.trigger.code; }
    let enemy = this.trigger.subjects[0].object;
    this.requests.push(request("attach_behaviors", #{target: enemy,
        reply: #{request: 0, selector: "my_game::award/done"},
        bindings: [#{key: "award", references: #{enemy: enemy},
            methods: [#{name: "down", entry: "my_game::award/down"}],
            subscriptions: [#{key: "down", source: "enemy", method: "down"}]}]}));
}

// It fell. `this.trigger.by` names who did it.
fn down() {
    this.state.watch.downs += 1;
    this.requests.push(request("inventory_exchange", #{
        reply: #{request: this.state.watch.downs, selector: "my_game::award/done"},
        exchange: #{grants: [#{id: global::AWARD, count: 1}]}}));
}

fn done() {
    if this.trigger.terminal && this.trigger.stage != "applied" { throw this.trigger.code; }
}
```

The same `down` entry serves another condition: change its trigger to
`object_broken`, `object_activated` (a lever), `world_value_changed` or
`story_began`. See [reactive mechanisms](../sdk/reactive-mechanisms.md).

To run it without a build, name the file in `AMBITION_EXTENSION_MODULES`.
To ship it, add it beside the others in `game/ambition_content/rhai/`
(`game/ambition_content/src/projectiles.rs`).

## Checked by

- `an_enemy_placement_authors_its_reward` (`ambition_platformer2d_ldtk`)
- `a_placed_enemy_carries_its_authored_reward` (`ambition_platformer2d_publication`)
- `an_encounter_trigger_authors_what_its_chest_holds` (`ambition_encounter_features`)
- `the_recipe_awards_an_item_for_a_defeated_enemy` (`app_it`): it runs the script above
