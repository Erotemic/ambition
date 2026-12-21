# Mortality and death styles

**State:** IMPLEMENTED 2026-12-21, except the odds report and the
unplayable-style list (see [Implementation](#implementation)). Agreed with
Jon 2026-12-21 ([Q203](../maintainer-decisions.md)). Reference:
[mortality and death styles](../../systems/mortality-and-death-styles.md).
**First use:** the practice bag (`practice_sandbag`) in `intro_wake_room`
dies when a smash attack hits it, and it plays a brutality death.
**Contracts:** [combat reception](combat-reception-and-injury.md) and
[combat model](combat-model.md).

## Decision

Two authored trees replace the three mortality switches. One tree decides
**whether** a body dies. The other tree decides **which death** it plays.
Both trees are data. After the first implementation, a new condition, a new
death or a new variant is a data change, not a Rust change.

| Question | Field | Leaves |
| --- | --- | --- |
| Does this hit kill the body? | `mortality` | `Kill`, `Dies`, `Survive`, `Beaten(at: N)` |
| Which death does the body play? | `death` | `Style("name")` |

The trees share three combinators:

| Node | Meaning |
| --- | --- |
| `(when: <condition>, then: <node>)` | A guard. It gives `then` when the condition holds. Otherwise it gives nothing. |
| `First([...])` | Priority. It gives the answer of the first child that gives one. |
| `Pick([(weight: N, then: <node>), ...])` | A weighted draw among the children that can give an answer. |

A `Pick` branch can also have its own `when:`. That is the same as a guard
around the branch. The branch is out of the draw when its condition fails.

### Conditions

A condition reads facts about the hit and the world:

- `Tag("name")`: the hit carries this tag.
- `All([...])`, `Any([...])`, `Not(...)`: combine conditions.
- `LastSurvivor`: the body is the last live body of its character in its
  encounter. This replaces `last_survivor_at`.
- `Flag("name")`: a world or save fact. Before implementation, find out if
  the quest or behaviour-planner condition types can supply this. Do not add
  a fourth condition type when one exists.

### Hit tags

Every hit carries a set of tags. Conditions read only tags, so a new kind of
attack is a new tag.

- The engine adds tags for the hit source (`melee`, `projectile`, `contact`,
  `left_world`) and for the verb family of the move (`smash`, `attack`,
  `special`, `throw`). "Smash" is already engine vocabulary:
  [`SMASH_VERB` and `is_melee_verb`](../../../crates/ambition_entity_catalog/src/lib.rs).
- Authors add tags to the things that make hits. Start with moves and
  projectiles. Add held items and hazards when content needs them.
- A data file declares the tag names. The content check refuses a tag that it
  does not declare, so a spelling mistake cannot match nothing in silence.

### Evaluation rules

- A node gives an outcome or gives nothing. A `First` with no answer and a
  `Pick` with no eligible branch give nothing, and the parent `First` tries
  its next child. When the whole tree gives nothing, the engine default
  applies: any lethal hit kills, with the default death. A partial tree is
  therefore never a runtime error.
- `Pick` finds the eligible branches before it draws. A branch is eligible
  when its subtree can give an answer for this hit. The test does not draw.
- `Kill` kills the body at any health. `Dies` kills the body only when the
  hit takes its health to zero.
- `death` runs only when `mortality` kills the body, for every cause of
  death. `Kill(death: "name")` overrides it for one rule.
- A style whose row the body's sheet does not have is not eligible. Shared
  fragments are then safe on every character. The content check lists the
  styles that each character cannot play, so missing art stays visible.
- The engine puts its own rules before every authored tree. Leaving the
  world kills: `(when: Tag("left_world"), then: Kill)`. This replaces the
  `unstoppable` argument of `resolve_body_hit`.

### Randomness

A `Pick` draws with
[`sim_random_weighted`](../../../crates/ambition_platformer2d_core/src/sim_random.rs).
That draw is a pure function of rewound facts, so a replay and each peer get
the same result. There is no stream to rewind. Give the draw its own domain
(`DOMAIN_MORTALITY`). Salt it with the victim's stable identity and the
position of the `Pick` node in its tree, so two bodies that die on the same
tick, and two nested draws, do not correlate.

Weights are relative integers, not percentages. A conditional branch can
leave the draw, and relative weights keep their meaning when that occurs.
The content check and the inspector show the resulting odds for each case,
for example "dies to smash: shred 75%, burst 25%".

Do not add a node that remembers earlier choices (for example "never the
same variant twice") until content needs it. That node needs rollback state.

### Death styles

A death style is a named group of the facts that `CharacterDeathTraits`
holds for each character today: a row chain, the corpse, the sound, a burst
and an explosion. The current fields become the style `default`. The row
chain uses fallbacks, as moves do: `["death_brutality_shred", "death"]`.

Shared fragments go in one data file and a tree refers to them with
`Use("name")`.

### Authoring style

Name each value when the node name does not say what the value is:

- Always name numbers and booleans: `weight: 3`, `at: 1`.
- A single argument whose meaning is the node name stays positional:
  `Tag("fire")`, `Style("shred")`, `Use("elemental")`.
- A node with two or more parts names its parts: `when:` and `then:`.
- Use `deny_unknown_fields`, so a misspelled field is a load error.
- Write the evaluation rules once, in a generated reference page for the node
  vocabulary, as `docs/sdk/authored-operations.md` is generated.

### Example

```ron
// shared fragments
"elemental": First([
    (when: Tag("fire"), then: Style("scorch")),
    (when: Tag("lightning"), then: Style("fry")),
]),

// practice_sandbag
mortality: First([
    (when: Tag("smash"), then: Kill),
    (then: Survive),
]),
death: First([
    Use("elemental"),
    Pick([
        (weight: 3, then: Style("shred")),
        (weight: 1, then: Style("burst")),
    ]),
]),
deaths: {
    "shred": (clip: ["death_brutality_shred", "death"], corpse: Gone),
},
```

With `First`, fire has priority over the variants. To add scorch to the draw
instead, put it in the `Pick` as a branch with `when: Tag("fire")`. The two
placements mean different things, and the author chooses one.

## Current evidence

| Source | Established fact |
| --- | --- |
| [`CharacterDeathTraits`](../../../crates/ambition_characters/src/actor/death_traits.rs) | Three mortality switches (`never_dies`, `beaten_at`, `last_survivor_at`). The doc of `never_dies` says to split mortality out when a second switch arrives. |
| [`resolve_body_hit`](../../../crates/ambition_damage/src/lib.rs) | The one consumer of the switches. Its `unstoppable` argument is a condition written in Rust. |
| [`DeathBeat`](../../../crates/ambition_combat/src/components/actors.rs), [`ambition_body_seed`](../../../crates/ambition_body_seed/src/lib.rs) | The death row length is read once at spawn, from the row `"death"`. The death tick already resolves the corpse. |
| [`pick_body_anim`, `body_state_clip`](../../../crates/ambition_character_sprites/src/anim/mod.rs) | A dead body draws the fixed `CharacterAnim::Death`. Other states already draw named row chains with fallbacks. |
| [`MovePlayback`, volume spawn](../../../crates/ambition_combat/src/moveset/mod.rs) | A volume is spawned from its move, so it can carry the move's tags. The playback does not keep the verb that started the move. |
| [`HitProperties`](../../../crates/ambition_hit_spec/src/lib.rs) | The authored hit policy that reaches the resolver. It is `Copy`, so tags need their own carrier. |
| [`boss_profiles.ron`](../../../game/ambition_content/assets/data/boss_profiles.ron) | Boss patterns already author `Select(table: [(weight, when, steps)])`. |
| [`sandbag.py`](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/sandbag.py) | The renderer draws `death_brutality_shred`. The published sandbag sheet has no brutality row yet. |

Eight authored rows use the switches today: four `never_dies` (one in
`examples/projects/bridge_warden`), three `beaten_at` and one
`last_survivor_at`.

## Work

1. **Hit tags.** Declare tags in data. Stamp the verb family and the move's
   tags on the playback at move start and on each volume at spawn. Carry
   them on `HitEvent` to the resolver. Projectiles carry their own tags.
2. **Mortality tree.** Evaluate it in `resolve_body_hit` in place of the
   three switches and `unstoppable`. Migrate the eight rows with a script.
3. **Death styles.** Lower the styles at spawn with their row lengths. Store
   the chosen style index on `DeathBeat`, with its snapshot codec and a
   schema increase. Draw the chosen row chain for a dead body.
4. **Checks and reference.** The content check validates tags, styles and
   fragments, and reports odds and unplayable styles. Generate the node
   reference page.
5. **The practice bag.** Publish the sandbag's brutality rows, then author
   its trees.

## Implementation

Work items 1 to 5 are done. The practice bag's sheet publishes both
brutality rows, and its trees are authored. These points differ from the
design above:

- **Tag names have a namespace.** Engine tags are `source.<kind>`
  (`source.melee`, `source.left_world`, ...) and `verb.<family>`
  (`verb.smash`, ...). Game tags are the hit's existing `damage_types`
  (`ambition.electric`), declared in the catalog's `hit_tags`. Moves and
  projectiles have no separate tag list yet; add one when content needs a
  tag that is not a damage type.
- **The verb family comes from the attacker's moveset.** Each strike volume
  carries `StrikeVerbs`, the families of the verbs that bind its move. It is
  rollback state (`combat.strike_verbs`), and `HitOrigin` folds the families
  into its checksum.
- **`Floor(at: N)` is a fifth mortality leaf.** It replaces
  `last_survivor_at` with `(when: LastSurvivor, then: Floor(at: N))`.
  `Beaten` is a standing state: the content check refuses it under a hit
  condition or a `Pick`.
- **`unstoppable` stays.** It still bypasses defenses. Leaving the world is
  the engine rule (`Kill`) that runs before the tree.
- **No `Kill(death:)` override.** Write the death condition in the `death`
  tree.
- **No `Flag` condition.** Add it when content needs a world fact.
- **The player road keeps `undying`.** God mode is a player switch, not a
  tree.
- **The catalog schema version is 2,** because the three switches are gone.
- **The reference page is hand-written,** not generated.
- **A death no hit chose** (a scene, a fall) reads the tree with no tags.
- **Remaining:** the content check does not report odds yet, and it does not
  list the styles each sheet cannot draw. `mortality::odds` computes the
  exact odds; a report needs the content CLI to read the character catalog.

