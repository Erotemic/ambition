# Boss system

**Scope:** the engine mechanism for bosses: per-entity phase state, the
optional encounter entity, scripted beats and the engine/content split.
**Encounter authority:** [boss encounter architecture](../../systems/boss-encounter-architecture.md).
Boss fights, wave encounters, races, puzzles, escorts and no-actor set pieces
share one generic encounter authority; a boss-capable actor keeps only
actor-local capabilities and phase and pattern state.
**Fight quality:** [boss design pipeline](boss-design.md).

## Character construction unification

Done 2026-11-21 ([unification handoff](boss-character-unification.md)), and
re-read against source on 2026-12-11. A boss is built through the common
character body build. `build_boss_body` receives the
`CharacterBodyBuild` and writes the boss role around it, so its character
sizes the body once (`BossClusterScratch::before_sizing`, then
`size_from_character`), and a placement's size or health override is applied
before spawn. `BossClusterScratch::new` keeps a sheet-sized body only for
tests and non-ECS callers that hold no prepared cast. Boss attributes belong
on instances; a Boss Encounter can hold several characters. Do not add boss
state to every character.

## Current shape

Bosses are actors (see [one body, one path](../../concepts/one-body-one-path.md))
with entity-local phase state and an optional encounter wrapper.

- Boss HP, liveness and hit flash are on the shared `BodyHealth` /
  `BodyCombat`. `BossEncounter` is encounter state only.
- Boss strikes run on the moveset runtime. `BossAttackState` is a projection of
  the live `MovePlayback`.
- GNU-ton and his giant are two combatants of one encounter, not a mounted
  pair (2026-12-11): the scholar's `BossSpawn` names the giant by
  `fights_beside` (`RoomSpec::boss_partners`), and the boss domain's
  `conducted_host` gives his conductor that partner (else a mount a boss
  genuinely rides, as the Boss of the Game rides Full Stack). The giant keeps
  its limb actors and its `BackLedge`; ADR 0020 mounting is unchanged for the
  riders that remain.
- Boss profiles, encounters, the seed library and validator bands are
  content-pack data (`boss_profiles`, `boss_encounter`, `boss_seed_library`,
  `boss_validator_bands` in `game/ambition_content/assets/pack.ron`).
- Every boss special is a procedural module in `game/ambition_content_modules`.
  A conducted boss (the Flying Spaghetti Monster) has its conductor in a module.

**Closed 2026-12-11: `target_pos` stays, with one source.** The 2026-09
item to retire it was half of the E6 animator fold, whose other half
(`BossAnim`→`CharacterAnim`) was decided against. Re-read against source,
`BossPatternContext::target_pos` has one source on each road:
- the pattern brain copies `BrainSnapshot::target_pos`, the target belief
  that perception bounds (ADR 0034);
- the encounter's sequence tick reads the body's `ActorTarget`, the target
  `select_actor_targets` keeps for a boss.

No road reads a raw player position for it, so the field names a fact
rather than a duplicate authority.

*Re-evaluated 2026-12-11:* no open item remains here. Extracting boss
support as an independent capability (Q48) waits for mature seams, as the
architecture boundary says.

**Rules run on 2026-12-11:** the per-entity canary
(`two_same_archetype_bosses_have_independent_encounter_state`), the
`boss_replay_retraction` suite, GNU-ton's arena exit
(`defeating_him_opens_the_arena_and_his_body_going_does_not_close_it`) and
`boss_leaves_the_stage` all pass: 22 `app_it` tests together with the raid
below.

## Thesis

Spawn boss X (with tweaks Z) at position Y and it works: no global encounter
registration, correct for gauntlets and several bosses at once, with phases as
a trigger-driven property of the entity.

## Rules

- **Key live state per entity.** HP and phase are components on the entity,
  keyed by runtime id, never by the archetype `encounter_id`. Two identical
  bosses must not share HP, phase or music. Canary:
  `two_same_archetype_bosses_have_independent_encounter_state`.
  The music consumer gap the 2026-11-22 audit found (a first track kept per
  room, and adaptive selection that dropped the occurrence) closed with
  [MUS2](music-programs-and-playback.md#mus2--select-one-occurrence-owned-goal-for-all-music)
  (2026-11-23): one scoped goal selects tracks and cues, and attempt
  identity is retained through playback.
  HP/phase ownership and the existing boss state machine remain intact.
- **Phases are optional data.** A boss carries a possibly empty list of phase
  triggers; empty means a plain tough enemy. Adding or removing phases is a data
  edit. The phase vocabulary is Dormant, Intro, Phase1, Transition, Phase2,
  Stagger, Enrage, Death. Intro invulnerability is opt-in (a `TimeInPhase`
  trigger).
- **Triggers:** `HpBelow(frac)`, `TimeInPhase(s)`, `External(gate: String)`.
- **Phase transition is its own mechanism**, separate from hitstun: a trigger
  fires, a short invulnerable tell (`transition_lock`) runs, then the brain's
  phase swaps. Order every reader of the entity's phase copy after the mirror
  that writes it.
- **The encounter is an optional entity.** HP and phase belong to the boss.
  Thresholds as progress, per-phase music, lock walls, HUD and the scripted
  timeline belong to the encounter. "Cleared" is keyed by encounter placement,
  not archetype.
- **Reactions are per-entity messages.** `BossPhaseEvent` carries the entity, so
  music, cutscene and reward subscribers never collide.
- **Spacing about bodies uses body envelopes, not centres.**
  `BossPatternContext` carries the target's body box, and `lateral_body_gap` is
  the gap between surfaces. A contact predicate on centre distance never engages
  a wide boss. Standoff rings (`too_close_distance`, `engage_distance`) stay
  centre-based on purpose.
- **A replay that un-defeats a boss un-grants its consequences** for every
  family (Q51/Q56, `retract_boss_defeats_on_replay`).
  `BossDefeatsSinceCheckpoint` records each placement cleared since the last
  committed checkpoint. The retraction puts the placement back to `Untouched`,
  despawns its reward chest and clears its looted flag, despawns its mints and
  retracts their ledger rows, takes back what a mint or the chest granted
  (`RewardGrantsSinceCheckpoint`: coins down to zero, the item out of the bag),
  and puts back the quest steps the defeat caused
  (`QuestRegistry::retract_caused_by`, with the quest's payout). A flag a later
  conversation set stays: it records the conversation. A room replay retracts
  the defeats in its live room; the checkpoint road retracts every defeat since
  the checkpoint except in live rooms another participant holds (Q151), at the
  restore's commit (`RestoreConsequences`). Witnesses:
  `game/ambition_app/tests/boss_replay_retraction.rs`.

## Scripted encounters are data

A set piece is authored data:
`EncounterScript { beats: [{ when: Trigger, then: [Effect] }] }`.

- **Triggers:** `RopeCut`, `MemberAtPosition`, `HazardImpact`, `MemberDied`,
  `AllMembersDead`, `Timer(s)`, `PlayerEntered`, `Gate(String)`.
- **Effects:** `CommandMoveTo`, `DropHazard`, `ForceKill`, `SetLockWalls`,
  `SetMusic`, `GrantReward`, `ReleasePayload`. `SetMusic` has no shipped
  author; it claims a candidate whose source is its own script (receipt
  MUSIC-CANDIDATES).

They resolve to inspectable components: `CommandedMove`, `FallingHazard`,
`ReleaseOnDeath` + `PayloadReleased`. Add a beat or effect to this vocabulary,
not a bespoke system.

## Engine and content

The mechanism (phase triggers, the optional encounter entity, the scripted-beat
interpreter, the event channel) is engine. A boss's stats, thresholds, music,
placement and signature specials are content, installed as pack data and
modules.

`BossAnim` stays separate from `CharacterAnim`: boss rows name attack-geometry
verbs (`floor_slam`, `side_sweep`, `spike_halo`, `dash_echo`) that are also keys
into hurtbox and hitbox metadata. Reopen only if a boss sheet needs character
locomotion rows.

## Pointers

- `ambition_characters::boss_encounter::ActorPhaseState`.
- `ambition_boss_encounter::pattern` (ticker, control flow, seeds, validator).
- A boss takes damage through the common body arm (`apply_actor_hit`) since
  `dd35b8f3d` (2026-12-06). `ambition_boss_encounter::ecs::reception` states
  the boss's reception in the body's vocabularies, and `update_boss_encounters`
  owns the death edge (phase kill, banner, ragdoll).

Run the boss lifecycle tests after a registry change.

## Architecture boundary

Boss pattern selection, shared actor materialization, accepted combat reaction
and encounter and reward lifecycle are distinct authorities. Boss damage reads
the published `DamageableVolumes`; a boss has no fallback hull. Boss support as
an independent capability is engineering work (Q48): extract it when the seams
are mature, and do not force it.
