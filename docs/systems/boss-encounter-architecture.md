---
status: current
related_docs:
  - docs/systems/boss-behavior-profiles.md
  - docs/systems/persistence-settings-and-progression.md
---

# Boss encounter architecture

An encounter is a generic lifecycle with provider-authored participants,
objectives, rewards, and presentation. Boss profiles supply the behavior of
individual combatants; they do not own encounter completion.

## Lifecycle authority

`crates/ambition_encounter/src/lifecycle.rs` owns `EncounterLifecycle` and its
state machine:

```text
Inactive -> Starting { remaining } -> Active -> Completed | Failed
              (optional intro; zero duration can enter Active directly)
```

An `EncounterCommand` requests transitions. The lifecycle reducer owns phase
changes; consumers read `phase()` rather than writing it. Wave progress and
other encounter-specific facts live in their own policy/state components.
Each accepted `Start` increments the lifecycle's attempt count. A repeated
`Start` keeps that count. `Reset` keeps it until another start, including a
reset and start in one tick. Snapshot restore restores the count.

The provider's `boss_encounters/<id>.ron` describes an encounter's numeric and
music configuration, while `boss_profiles.ron` describes the boss's behavior.
`crates/ambition_boss_encounter/src/profile.rs` assembles the installed pair.
Placement, room construction, activation triggers, and any scripted beats
supply the surrounding experience.

## Ownership and effects

- Encounter: activation, active participants, phases, gates, objectives,
  completion, and reward authorization.
- Body, brain, and combat: individual action, motion, health, strikes, and
  accepted damage.
- Progression/save: durable completion and rewards.
- Presentation: music, camera, UI, dialogue, and VFX reacting to encounter
  facts. Presentation does not decide the outcome.

Music publication keeps every live source, its room, its attempt, its tier,
and its optional simple track. An adaptive-only fight still has a source.
The boss publisher reads the generic encounter attempt after lifecycle
reduction. The generic encounter publisher runs without an event or player
body. Each publisher withdraws only its own absent sources. Track getters
are projections of these records; they do not remove losing candidates.

Room departure, encounter reset, and snapshot restoration must not leave
stale participants or duplicate a one-shot reward. Prefer canonical room and
entity lifecycle facilities rather than a special cleanup list for one boss.

## Boss state belongs to the entity

A boss is an actor. It is built from its prepared character through the common
character body build, and the boss role is written around that body. Boss attributes
belong on instances, and one encounter can hold several characters.

- Key live state by entity, never by the archetype's `encounter_id`. Two identical
  bosses must not share health, phase or music.
- Health and liveness are on the shared `BodyHealth` and `BodyCombat`. A boss takes
  damage through the common body arm and has no fallback hull: damage reads the
  published `DamageableVolumes`.
- Phases are optional data. An empty list of phase triggers is a plain tough enemy.
- A phase transition is not hitstun: a trigger fires, a short invulnerable tell runs,
  then the brain's phase changes. Order each reader of the phase copy after the mirror
  that writes it.
- "Cleared" is keyed by the encounter's placement, not by the archetype.
- `BossPhaseEvent` names the entity, so subscribers for two bosses do not collide.
- Spacing reads the gap between body surfaces (`lateral_body_gap`), not between
  centers. A contact test on centers never engages a wide boss. The standoff rings stay
  center-based on purpose.
- Bosses that fight together without a saddle use `fights_beside` on the spawn. They
  are two combatants of one encounter, not a mounted pair.
- The target position of a pattern comes from the bounded target belief of the brain,
  or from the body's `ActorTarget`. No road reads a raw player position.
- `BossAnim` stays separate from `CharacterAnim`, because boss rows name attack
  geometry that also keys hurtbox and hitbox data.

A replay that un-defeats a boss also takes back its consequences: the reward chest, the
mints, the granted items and the quest steps that the defeat caused (Q51, Q56). A flag
that a later conversation set stays. The checkpoint road does this for each defeat since
the checkpoint, except in live rooms that another participant holds (Q151).
Witnesses: `boss_replay_retraction`.

A scripted set piece is data: an `EncounterScript` of beats, each with one trigger and
its effects. Add a beat or an effect to that vocabulary, not a bespoke system. Boss
specials are procedural modules.

To extract boss support as an independent capability waits for mature seams (Q48).

## The staging of a fight

These values are on the row of the encounter (`BossEncounterSpec`), unless the
text names another owner.

- **Name card.** Each boss has one. `name_card` says when it shows: a time after
  the boss wakes, or the beat of its conductor.
- **View.** The camera keeps a fighting boss in view while it is within
  `view_reach` of the player (`BossBehaviorProfile`). State zero when the room or
  a conductor frames the fight.
- **Health bars.** Each boss that fights in the room of the view has a bar. The
  bars stack.
- **Escort.** A boss with `escort: true` stands beside the boss that it wakes
  after. No hit lands on it, it has no bar, and it falls when that boss is
  cleared.
- **Aftermath.** When a boss dies, its shots, its warning lights and its minions
  go (`aftermath.rs`). Nothing that it sent can still hurt the player.
- **Slow finish.** `slow_motion_finish` is for the boss that ends a fight. Do not
  set it on a boss whose death starts the next boss.
- **Practice.** The room states it (`RoomMetadata::practice`). The fight is the
  same, and its end has no result in the story: no reward and no checkpoint.

## Adding or changing an encounter

Start with a nearby `boss_encounters/<id>.ron` and corresponding
`boss_profiles.ron` row. Trace the activation/placement in the relevant room.
Check that entering, defeating, resetting, and revisiting the encounter
produce the intended state. When the change affects rewards or rollback,
exercise that transition specifically. Broader tests are appropriate only
when modifying the shared encounter lifecycle.

See [boss behavior profiles](boss-behavior-profiles.md).
