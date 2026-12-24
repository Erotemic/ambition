# `brain/` — the universal brain seam

> **Read this before you change enemy AI.** This page tells you which crate
> owns each kind of behavior, and how a decision goes from perception to the
> simulation. The `//!` docs in each file are the authority for details.

Companion docs: `docs/systems/actors-brains-and-character-content.md` (overview),
`docs/recipes/extending-brains-and-action-sets.md` (extension recipe).

---

## The one idea: brains are *policy*, ActionSets are *capability*

Autonomous actors (NPC, enemy, boss) carry the same three sibling components:

| Component | Role | Defined in |
|---|---|---|
| `Brain` | the *policy*: decides intent each tick | `brain/mod.rs` |
| `ActionSet` | the *capability*: what this body can do | `brain/action_set/mod.rs` |
| `ActorControl(ActorControlFrame)` | the *intent*: the driver writes it, the simulation reads it | `control.rs` (the frame type is in `actor/control.rs`) |

A brain emits only *abstract* intent (`frame.melee_pressed = true`). The body
resolves that intent into its own *concrete* action (Swipe, Lunge or Bite). Thus
one brain can drive different bodies. A participant that possesses a goblin
uses the goblin's actions.

**A participant is not a brain.** `DrivingParticipant(slot)` (`control.rs`)
says that a seat drives a body. `Brain` is policy only, and a driven body keeps
its own policy. `brain/player.rs` translates the seat's `ControlFrame` into the
same `ActorControlFrame`. It makes no gameplay decisions.

---

## Which crate owns what

| Concern | Owner |
|---|---|
| Brain data: `Brain`, `StateMachineCfg`, `BrainSnapshot`, `ActionSet`, `BrainProfile`, and each `Cfg`/`State` pair | this crate, `src/brain/` |
| Ordinary policy templates (patrol, melee, ranged, flying, roaming) | this crate, `state_machine/` (`tick_simple_state_machine`) |
| Boss pattern policy | this crate, `boss_pattern/` (`tick_boss_pattern`) |
| Smash brawler and platform-fighter decisions | `crates/ambition_combat/src/brain/` (`smash::tick_smash`, `fighter::tick_fighter_owned`) |
| Dispatch over all `StateMachineCfg` variants | `crates/ambition_platformer2d_actor/src/brain_tick.rs` |
| Perception and the autonomous brain tick | `crates/ambition_platformer2d_actor/src/body/` (`tick_actor_brains`) |
| The driven-body tick | `crates/ambition_platformer2d_actor/src/control/` (`tick_controlled_brains`) |
| Intent → action messages | `crates/ambition_combat/src/action_emission.rs` |
| Brain construction at spawn | `crates/ambition_platformer2d_actor_spawn/src/actor_spawn/` |
| Boss brain construction | `crates/ambition_boss_encounter/src/assembly.rs` |

The Smash and Fighter `Cfg` and `State` types stay in this crate, because the
`Brain` snapshot encoder reads them. Their behavior is in `ambition_combat`.

---

## Data flow (one tick)

```
 autonomous body                        participant-driven body
 perception → BrainSnapshot             the seat's ControlFrame
        │                                        │
        ▼  tick_actor_brains                     ▼  tick_controlled_brains
 brain_tick dispatches on StateMachineCfg   player.rs translates the input
        │                                        │
        └──────────────────┬─────────────────────┘
                           ▼
              ActorControl (abstract intent)
                           │
          ┌────────────────┴─────────────────┐
          ▼                                  ▼
 moveset triggers and playback      emit_brain_action_messages
 (ambition_combat::moveset)         resolves the ActionSet
          │                                  │
          └────────────────┬─────────────────┘
                           ▼
        ActorActionMessage → the system that owns the effect
```

A melee strike is a moveset move: `trigger_moveset_moves` starts it and
`advance_move_playback` runs it. A move's timed events can also write
`ActorActionMessage`s. `spawn_projectiles_from_brain_actions` consumes ranged
requests, and `charge_projectile_input` consumes the charge stream. To find the
owner of a special, search for its technique id.

A brain is deterministic: the same brain state and the same snapshot give the
same frame. Replay and rollback rely on this.

### Scheduling

`BrainPlugin` (`mod.rs`) registers the `ActorActionMessage` channel and the
control resources. It schedules no systems. The actor crate installs
`tick_actor_brains` in `ActorDecisionSet::Decide`. The runtime
(`crates/ambition_platformer2d_runtime/src/player_schedule.rs`) installs
`tick_controlled_brains` and the emitters. The emitters run after `WorldPrep`
and before `PlayerSimulation`, so they read this tick's intent.

---

## Where to change each kind of AI

| Actor kind | Policy code | Brain built by |
|---|---|---|
| **NPC** | the template's `tick_*` in `state_machine/` | `resolve_npc_brain` (`npc_policy.rs`) |
| **Enemy, ordinary template** | the template's `tick_*` in `state_machine/` | `enemy_default_brain` (`brain_builders.rs`) |
| **Enemy, Smash brawler** | the `ambition_combat` `brain/smash/` pipeline | `enemy_default_brain` |
| **Platform fighter** | the `ambition_combat` `brain/fighter/` decision tick | `enemy_default_brain` |
| **Boss** | `boss_pattern/` | `ambition_boss_encounter` `assembly.rs` |

The builder files are in the `actor_spawn/` directory named above.

> **To improve a specific enemy**, first find its brain profile in the game's
> character catalog (`game/ambition_content/assets/data/character_catalog.ron`).
> The profile selects the template and its tuning (`BrainProfile` in
> `profile.rs`). Change the `tick_*` function only when the policy itself must
> change. The body's character data gives the attacks.

---

## Key modules

- **`mod.rs`** — `Brain`, `BrainPlugin`, the `ActorActionMessage` channel, and
  the public re-exports.
- **`snapshot.rs`** — `BrainSnapshot`, the read-only view that every template
  reads. Add a field only when a template consumes it.
- **`profile.rs`** — `BrainProfile`, the authored policy.
- **`action_set/`** — `ActionSet`, the attack specs, `ActionRequest`, and
  `resolve()`.
- **`state_machine/`** — `StateMachineCfg` and the ordinary templates. This is
  the main place for ordinary enemy AI.
- **`boss_pattern/`** — scripted multi-phase boss timelines and the `Cycle`
  rhythm. The brain tick gives it the encounter's `PatternSituation`.
- **`smash.rs`, `fighter/`** — the data of the two brains that
  `ambition_combat` runs.

### Smash brawler pipeline (`crates/ambition_combat/src/brain/smash/`)

`tick_smash` runs these stages. You can test each stage alone:

1. **`observation.rs`** — snapshot → `ObservationFrame`.
2. **`mode.rs`** — selects a `BroadMode`, with hysteresis.
3. **`action.rs`** — selects a `SpecificAction` that the `ActionSet` permits.
4. **`difficulty.rs`** — applies the `DifficultyProfile`.
5. **`emit.rs`** — writes the `ActorControlFrame`.

---

## Glossary of key types

- **`Brain`** — the policy component. It holds a `StateMachineCfg`.
- **`StateMachineCfg`** — closed enum of AI templates. Each variant bundles its
  tuning and its per-actor state, so they cannot be mismatched. Dispatch is a
  `match`, not a trait object.
- **`BrainSnapshot`** — immutable per-tick input to a brain.
- **`ActorControlFrame`** (in `crate::actor::control`) — the abstract intent. It
  is the only output of a brain.
- **`ActionSet`** — per-actor capability. `resolve()` turns intent into
  `ActionRequest`s.
- **`ActionRequest` / `ActorActionMessage`** — concrete per-tick action
  requests that the effect systems consume.

---

## Enemy-AI improvement ideas

These are **for the owner to decide**. Each one changes behavior or feel, so a
person must watch the result. Each note says where the change goes. The
`smash/` paths are in `crates/ambition_combat/src/brain/`.

1. **Flanking / lateral steering for ground enemies.** Today `MeleeBrute` /
   `Patrol` chase moves only along one axis toward the target.
   Add an approach-angle offset so a pack doesn't stack on one axis.
   *Plug in:* a new `Chase`-intent branch in `state_machine/mod.rs` (`tick_melee_brute`),
   driven by a new `flank_bias` field on `MeleeBruteCfg`; for the brawler path the
   natural home is `smash/mode.rs` `Reposition` mode + `smash/action.rs`.

2. **Group/aggro coordination (don't all commit at once).** The `smash/`
   pipeline already snapshots a `CrowdingSignal` (`smash/observation.rs`) but it
   only nudges spacing. Use it to ration *attack commits* so a crowd telegraphs
   in turns instead of a simultaneous swarm. *Plug in:* gate `Engage` in
   `smash/mode.rs` / commit in `smash/difficulty.rs` on a crowd-derived token;
   for `MeleeBrute`, `MeleeTactics::waits_its_turn` already holds a body back
   behind an ally. A shared "attack budget" that the `tick_*` reads would extend it.

3. **Richer windup telegraphs.** Telegraph timing is already owned per-attack by
   the `*Spec` windup→active→recover (`action_set/mod.rs`) — no brain change needed
   to *lengthen* a telegraph (data-only, in the character's authored attack). For a
   *behavioral* telegraph (back-step before a lunge, flash, audio cue), add a
   pre-strike beat: for bosses that's a `BossPatternStep::Telegraph` already
   (`boss_pattern/mod.rs`); for common enemies add a `Windup` micro-state to the
   template's `State` in `state_machine/mod.rs`.

4. **Feinting for difficulty.** `tick_smash` already perceives the target late, by
   `DifficultyProfile::reaction_delay_s`. Add an occasional "feint" (start a
   telegraph, abort) via a low-probability branch in `smash/action.rs`.
   State-machine enemies could also use a delayed `target_pos` in `BrainSnapshot`.

5. **Terrain-aware retreat / ledge awareness.** `TerrainAwareness`
   (`smash/observation.rs`) exists; bias `Retreat`/`Reposition` away from ledges
   and toward cover. *Plug in:* `smash/mode.rs` mode scoring. For state-machine
   enemies, surface a `near_ledge` flag on `BrainSnapshot` (only set it when a
   template consumes it — see the snapshot.rs "add by name" rule) and read it in
   `tick_wanderer` / `tick_melee_brute`.

6. **Sniper kiting (maintain a preferred range band).** `Skirmisher` already keeps
   a standoff distance. `Sniper` holds its position and fires. Add a min/max
   range band to `SniperCfg`: back-pedal when the target closes inside `min`,
   advance when it is outside `max`. *Plug in:* `tick_sniper` in
   `state_machine/mod.rs`.

7. **Boss phase reactions to player state.** `BossPatternContext` (`boss_pattern/mod.rs`)
   already threads `encounter phase` + target pos. Extend the context with a
   couple of player-state reads (e.g. is-charging, low-health) so a boss can pick
   a counter-pattern. *Plug in:* widen `BossPatternContext`, branch in
   `tick_boss_pattern` — keep it boss-specific (do NOT bloat `BrainSnapshot`,
   per the existing design note).

When implementing any of these: add the *capability* (new `*Spec` / `ActionSet`
field) in `action_set/mod.rs`, the *policy* in the relevant `tick_*` / smash stage,
and the *tuning* in the game's character catalog, lowered by `brain_builders.rs`. Verify against
`scripted_gameplay` + `replay_fixture_regression` (a behavior change will and
should move those — regenerate fixtures intentionally, with the owner watching).
