# Mortality and death styles

A character's `death_traits` can hold two authored trees:

| Field | Question | Leaves |
| --- | --- | --- |
| `mortality` | Does this hit kill the body? | `Kill`, `Dies`, `Survive`, `Floor(at: N)`, `Beaten(at: N)` |
| `death` | Which death does the body play? | `Style("name")` |

`deaths` names the styles that `death` can choose. A new condition, a new
death or a new variant is a data change (ruling Q203 in
[maintainer decisions](../planning/maintainer-decisions.md)).

## Example

The practice bag (`practice_sandbag`) survives every hit but a smash. A smash
bursts it, one of two ways, at even odds:

```ron
death_traits: Some((
    mortality: Some(First([
        (when: Tag("verb.smash"), then: Kill),
        (then: Survive),
    ])),
    death: Some(Pick([
        (weight: 1, then: Style("rupture")),
        (weight: 1, then: Style("shred")),
    ])),
    deaths: {
        "rupture": (clip: ["death_brutality", "death"]),
        "shred": (clip: ["death_brutality_shred", "death"]),
    },
)),
```

## Nodes

Both trees use the same three combinators.

| Node | Meaning |
| --- | --- |
| `First([(when: <condition>, then: <node>), ...])` | Priority. The answer of the first rule whose condition holds and whose `then` gives an answer. A rule with no `when` always holds. |
| `Pick([(weight: N, when: <condition>, then: <node>), ...])` | A weighted draw among the branches that can give an answer. `when` is optional. Weights are relative integers. |
| `Use("name")` | A shared fragment (see [Fragments](#fragments)). |

Mortality leaves:

| Leaf | Effect |
| --- | --- |
| `Kill` | The hit kills the body at any health. It ignores health floors and kills an `Unbounded` body too. |
| `Dies` | The ordinary rule: the body dies when the hit takes its health to zero. |
| `Survive` | The body registers the hit and keeps its health (the training dummy). |
| `Floor(at: N)` | The hit cannot take health below `N`. The body fights on. |
| `Beaten(at: N)` | The body is beaten, not killed, when its health reaches `N`. Its scenes start from `actor.beaten`. |

`Beaten` is a standing state of the body, not a reaction to one hit. Put it at
the top of the tree, or as the `then` of an unconditional rule. The content
check refuses a `Beaten` under a condition that reads the hit, or under a
`Pick`.

## Conditions

| Condition | Holds when |
| --- | --- |
| `Tag("name")` | The hit carries the tag. |
| `All([...])`, `Any([...])`, `Not(...)` | Every one, at least one, or not. |
| `LastSurvivor` | The body is the last live body of its character in its encounter. |

Write a condition as itself: `when: Tag("fire")`, not `when: Some(...)`.

## Hit tags

The engine puts these tags on every hit:

| Tag | Source |
| --- | --- |
| `source.melee`, `source.projectile`, `source.contact`, `source.hazard`, `source.pogo`, `source.left_world`, `source.drowned` | How the hit was made. |
| `verb.attack`, `verb.smash`, `verb.special`, `verb.ranged`, `verb.taunt`, `verb.grab`, `verb.capture` | The verb family that binds the striking move in the attacker's moveset. A move bound under two families carries both. |
| `by.player` | A body that a player drives struck the blow. `Not(Tag("by.player"))` with `Floor(at: 1)` is a friend whom the foes beat down and do not kill. |

A hit also carries its `damage_types` (for example `ambition.electric` from
`lightning.rhai`). Declare each game tag in the catalog's `hit_tags` list. The
content check refuses a tag that is not an engine tag and is not declared,
so a misspelled tag cannot match nothing in silence.

## Evaluation

- A node gives an answer or gives nothing. When the whole tree gives nothing,
  the engine default applies: `Dies`, and the plain `death` row.
- A `Pick` finds its eligible branches before it draws. The test does not
  draw.
- The engine rule comes before every tree: a body that leaves the world is
  killed. `unstoppable` still bypasses defenses.
- The player's god mode (`undying`) is not a tree. It stays a player switch.
- A reader that has no hit (the beaten threshold, perception's damage to
  defeat, the sheet's death-row requirement) reads the tree with no tags and
  takes the heaviest branch of each `Pick`.

## Death styles

```ron
deaths: {
    "scorch": (clip: ["death_scorch", "death"], corpse: Some(Fade), sound: Some("sfx_burn")),
},
```

| Field | Meaning |
| --- | --- |
| `clip` | Rows to draw, with fallbacks: the first row the body's sheet has plays. |
| `corpse` | What the body leaves after the row. Absent: the character's `corpse`, then the room's rule. |
| `sound` | The death sound. Absent: the character's `death_sound`. |

A style whose rows the body's sheet does not have is not eligible. A shared
fragment can name styles that only some sheets draw.

`death` runs on every death. At a kill it reads the hit's tags. A death that
no hit chose (a scene, a fall without a hit) reads no tags.

## Randomness

A `Pick` draws with `sim_random_weighted` in the `DOMAIN_MORTALITY` domain. The
draw is a pure function of the tick, the match, the victim's simulation name
and the node's position in its tree. A replay and each peer get the same
result, and there is no stream to rewind. The chosen style is stored on
`DeathBeat`, which is rollback state.

## Fragments

A catalog file can name shared parts of trees:

```ron
mortality_fragments: {},
death_fragments: {
    "elemental": First([
        (when: Tag("ambition.fire"), then: Style("scorch")),
        (when: Tag("ambition.electric"), then: Style("fry")),
    ]),
},
```

A tree uses one with `Use("elemental")`. Catalog assembly copies each fragment
into the rows of the same provider that use it. An unknown name or a cycle is
a content error.

## Limits

- The content check does not report the odds of a `Pick`, and does not list the
  styles that a sheet cannot draw. `mortality::odds` computes the exact odds; a
  report needs the content CLI to read the character catalog.
- There is no `Flag` condition, no `Kill(death:)` leaf and no node that remembers
  earlier choices. Add a condition when content needs that fact. A node with
  memory needs rollback state.
- Moves and projectiles have no tag list of their own. Add one when content needs
  a tag that is not a damage type.

## Code

| Part | Location |
| --- | --- |
| Tree types, evaluation, odds, checks | [`mortality.rs`](../../crates/ambition_characters/src/actor/mortality.rs) |
| Verb families | [`ambition_entity_catalog`](../../crates/ambition_entity_catalog/src/lib.rs) (`VERB_FAMILIES`) |
| Hit tags on a hit | [`HitEvent::mortality_facts`](../../crates/ambition_combat/src/events.rs), [`StrikeVerbs`](../../crates/ambition_combat/src/moveset/mod.rs) |
| The kill | [`apply_actor_hit`](../../crates/ambition_platformer2d_actor/src/body/damage/actor_hit.rs), [`resolve_body_hit`](../../crates/ambition_damage/src/lib.rs) |
| Styles at spawn | [`body_seed`](../../crates/ambition_platformer2d_actor_spawn/src/body_seed/mod.rs) (`death_of`) |
| The death beat and its draw | [`death_beat.rs`](../../crates/ambition_combat/src/death_beat.rs) |
| The drawn clip | [`anim_index.rs`](../../crates/ambition_sim_view/src/anim_index.rs) |
