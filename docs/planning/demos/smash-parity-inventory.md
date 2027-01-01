# Smash parity inventory

**State:** the raw combat of two fighters is complete. This page lists the seams that exist, the gaps, and the rules that
source comments cite. Jon's move intent is in [moveset reviews](moveset-reviews.md). A gap here is not a task: no queue
selects a feature that only Smash uses.

Engine: `—` content or presentation only · `E1` one small reusable engine semantic · `E2` coordinated engine work.

## Rules for a new feature

The target is a Smash-like platform fighter, not byte-for-byte Ultimate. When Smash games differ, use a rule whose
default keeps the current game.

1. Search for the concept in the source first. A missing animation does not show that the mechanic is missing.
2. Human and CPU fighters use the same body and the same combat mechanic.
3. The simulation owns the truth. Presentation reads resolved facts.
4. Add a reusable semantic only for a real feature. Do not branch on a character id.
5. A mechanic is shipped when a match shows it. `smash_tool match-report 30 --runs 5` shows if it occurs at all.
   `smash_tool capture-probe --character <id> --ladder game/ambition_content/assets/data/fighter_brain_ladder.ron` shows if a
   player meets it. One sample shows that a move ran, never that it cannot run.

## Shipped baseline

Preserve these and build new features on their seams.

| Area | Current capability | Where |
|---|---|---|
| Move authoring | Timeline windows, local hit volumes, move events, gates, self-motion, landing lag, autocancel | `ambition_entity_catalog::MoveSpec`, `MoveWindow`, `HitVolume`; `ambition_combat::moveset` |
| Multi-hit moves | Separated Active windows re-hit; contiguous Active windows keep one victim set | `ambition_combat::moveset` |
| Cancels | `Always`, `OnHit`, `OnWhiff`, `OnBlock` | `WindowTag::Cancelable`, `CancelCondition`, `MoveContact` |
| Ground attacks | Directional attacks, smashes, dash attack | `trigger_moveset_moves`, `BodyMotionFacts::running` |
| Aerial attacks | Directional aerials, landing lag, autocancel | `ambition_combat::moveset` |
| Damage | Percent, weight, scaled knockback, hitlag, hitstun, DI; a stage's base-knockback scale, Sakurai angle and floor on art hit areas (`CombatRules::base_knockback_scale`, `sakurai_angle`, `art_hit_area_min`). Measure a ruleset with `ko_envelope feel ATTACKER VICTIM` (launch, tumble, stun, pop, slide, KO, on-hit advantage per move and percent, through the real simulation) and a fighter's moves with `scripts/measure/smash_move_sheet.py` + `scripts/measure/smash_hitbox_census.py` | `ambition_platformer2d_core::hit_response`, `ambition_entity_catalog::launch` |
| Smash rules | SDI, ASDI, crouch cancel, rage, stale-move queue, spike/meteor lock | `CombatRules`, `BodyStaleMoves` |
| Shield | Health, drain, regen, shrink, shieldstun, pushback, break, dizzy, tilt, drop lag, platform drop | `BodyShieldState`, `ShieldTuning` |
| Parry | Press- or release-timed perfect shield | `MovementTuning::parry_timing` |
| Evade | Roll, spot dodge, directional air dodge, dodge staling. Shield+direction is the grounded evade; shield in the air is the air dodge. | movement dodge state |
| Knockdown | Tumble, knockdown, floor/wall/ceiling tech, wall-tech jump, getups, jab lock, untechable threshold | `movement/knockdown.rs` |
| Jumping | Full hop, short hop, double jump, fast fall | `ambition_platformer2d_core::movement` |
| Locomotion | Walk/run continuum, initial dash, dash dance, foxtrot, turnaround, teeter | `LocomotionTuning`, `BodyMotionFacts` |
| Body contact | Jostle and pushback | movement sweep |
| Footstool | Grounded/airborne reactions, phantom footstool | `combat/src/footstool.rs` |
| Ledge | Grab, two-frame vulnerability, diminishing intangibility, regrab limit, getups, one holder per edge, trump pop and lockout, drop. See [Ledge occupancy](#ledge-occupancy) | `ledge_grab`, `ledge_trump` |
| Capture | Grab relation, shield bypass, evade and prone refusal, pummel, four throws, mash escape, hit interrupts hold | `ambition_combat::capture`, `entity_catalog/src/smash_capture.rs` |
| Dash grab | Derived from each fighter's standing grab | `SmashCaptureRepertoire`, `grab_dash` |
| Match | Stocks, blast zones, elimination, timer, tiebreak, sudden death, finish zoom on the verdict | `ambition_combat::stocks`, `ambition_combat::finish_zoom` |
| Teams | Friendly-fire policy | `CombatRules::friendly_fire` |
| Respawn | Placement, standable platform, untouchable grace a swing spends | `RespawnGrace`, `Invulnerability::RESPAWN` |
| Items | Identity, custody, pickup, use, throw, drop, physics for every driven body | `DrivenBodies`, `ItemCustody`, `GroundItem`, `HeldItem` |
| Presentation | Pose routing, shield bubble, hit sparks, KO burst, camera shake, launch trail, invulnerability blink | render/VFX/movement FX |
| Match ceremony | 3–2–1–GO and winner presentation. The countdown runs at 10x (`opening_countdown_ticks: 18` in Smash's `match_rules.ron`; the full count is 180). It is a developer/debug affordance that stays (Q91 ruling, 2026-10-04, [`../maintainer-decisions.md`](../maintainer-decisions.md)); it is not product gameplay, and it is not deleted for being outside normal game flow. | Smash match presentation |
| Character select | A board of faces (`face` portrait clips, `portrait_faces.yaml`), per-pad cursor, role cycle, auto-claim, random fighter, stage cycle, stock cycle (1/3/5), any seat may press | `game/ambition_demo_smash/src/select*` |
| Frontend exit | Pause menu Quit to Title from character select | `ambition_game_shell::pause_menu` |
| Input | Remaps, controller profiles, `AttackStrengthHint`, right-stick tilt/smash mode, keyboard `Walk` | `ambition_input` |

## Gaps

| Area | Gap | Engine | Note |
|---|---|---:|---|
| Attack | Knockback-threshold armor | E1 | Needs a move and a typed quantity: `FeelScale` or `LaunchSpeed`. A bare number is wrong |
| Attack | Hitstun multiplier for each hit | E1 | Only when a move needs it |
| Movement | Directional and neutral air dodge share one time; no air dodge landing lag | E1 | The body shapes come from `scripts/measure/smash_fighter_shape.py`; measure with `fighter_motion` |
| Movement | Stall-then-fall move | — | Existing windows are enough |
| Grab | A fact and a pose for the release; a row for the held body | E1 | Each exit goes through `capture::systems::release_capture`, which publishes nothing |
| Character | A special that pulls foes, other than the portal of GNU-ton | E1 | `ambition.world.pull_bodies` |
| Character | A stance | E2 | George is the customer. See below |
| Items | Catch, food, ammo, container, lifetime, rules screen; credit for a caught bomb | E1 | Items are off in Smash. Jon: *"we don't need items in smash right now. We eventually will, but not right now."* |
| Select | Player tags | — | Not a simulation identity |
| Stages | Standard forms, a training grid, music and size data, a stage that moves | E1 | The stage cycle on the select screen ships |
| Match | Stamina, coin and True Time modes; rules presets; a results screen with poses | E1 | A results card ships |
| Match | A super from the meter | E1 | No manager for cinematic supers first |
| Sound | Directional taunts, voices, an announcer | — | |
| Input | Rumble | E1 | Deferred (Jon, 2026-12-22). Some players will want it, with an off switch |
| Tools | Input record and replay, launch prediction, single-frame advance from the simulation clock | E1 | Debug only |

No fighter grabs in the air. A tether in the air is a strike (product ruling, 2026-11-17). The opening count runs at ten
times its speed, and stays (Q91).

### Ledge occupancy

`ambition_combat::ledge_trump::resolve_ledge_trumps` identifies one corner by
`LedgeContact::edge_key` and wall face, independent of hanging body size.
Occupancy derives each tick from rollback-registered hang state, not a
separate stale occupant registry. A body in getup does not hold the edge;
a simultaneous new grab may latch before the trump resolves.

- **Rollback:** `a_rewind_across_a_ledge_trump_gives_the_same_holder` checks
  the same holder and healthy sync across resimulation. Keep the simulation
  schedule and rollback identity; moving the rule to ordinary `Update` is not
  equivalent.
- **Regrabs:** six ledge grabs per airtime; intangibility multiplier 1.0, 0.8,
  0.5, then 0. Landing or a flinching hit resets the count; a windbox does
  not. The airtime-earned intangibility is scaled by the regrab rule, not
  replaced by it. Owner `AxisManeuverState::ledge_grabs`.
- **Trumps:** `CombatRules::ledge_trump_lockout` declares an optional loser
  input lock; Smash uses 0.5 s. The winner is not locked. Null/zero retains
  free control. Witnesses include `two_fighters_of_different_sizes_on_one_corner_are_one_edge`,
  `each_regrab_before_landing_earns_less_and_the_seventh_is_refused`, and
  `a_declared_lockout_holds_the_trumped_body_and_not_the_one_that_trumped`.
- **Still not built:** a mandatory ~20-frame commitment preventing the
  trumping body from voluntarily letting go; source behavior was unverified.
  Require a concrete authored parity customer before adding this rule.


## CPU adoption

A mechanic works for a CPU body without more work. Add only the option or the observation that makes it reachable.
[The fighter brain](../engine/fighter-brain.md) owns the ladder and the strategy.

- The brain offers a shield only in disadvantage. `THROW_CONVERSION` is low on purpose. A change of it is Jon's call. Do
  not "fix" shield, parry or capture for this.
- A CPU throws forward only.
- A fighter cannot see a grab between two others: the capture fields are on `SelfView` only.

### CPU shot habits, and two repairs that did not help

Oiler's cog toss is 38% of his moves, and his Pressure Burst hit 4 times in
121. Both come from one cause: he does not close the gap, and a shot is often
the only attack the ranking admits. Work on his approach, not on the shots.

- A homing shot limited to the heights its turn rate reaches: fewer shots, the
  same hit share (cog 41% and 40%), and no gain in damage dealt or taken for
  Oiler, Geppetto or the Director (18 matches each). A foe walks into a shot
  that the rule refuses.
- A strike at a set distance refused when a free foe can walk out of it: the
  bursts became cogs (45% of his moves), and he dealt 6% less.

Grabs are healthy. CPUs seldom grab each other because they seldom guard. A
dummy that holds its guard is grabbed 3 to 8 times in 40 seconds, and a pummel
and a throw follow almost every time.

### George Booul TRUE/FALSE vocabulary (Q81)

Ruling Q81 (2026-10-04): unreferenced art is not deleted for that reason, and
George's sign-flip art is evidence of his intended vocabulary.

**What exists (2026-10-04).** George's body sheet
(`tools/ambition_sprite2d_renderer/.../targets/characters/george_booul.py`)
has one state parameter: white = TRUE, charcoal = FALSE. Rows: `idle_false`
(the only FALSE loop), `toggle_state` (TRUE→FALSE flip), `not_fade` (NOT:
state to FALSE while opacity dips), `and_zap` (two-hand AND charge), plus
TRUE-only `idle`, `drift`, `hit`, `death`, `taunt` (FALSE variants are one
parameter away). His FX sheet `george_booul_vfx` has 21 rows: a negation
family (`false_sigil`, `binary_toggle`, `not_inversion`, `xor_split`), other
Boolean/ghost rows (`true_sigil`, `and_converge`, `boo_pop`,
`ghost_afterimage`, `proof_collapse`) and rows made for today's specials
(`bivalence_weak/strong`, `modus_ponens_dash/impact`,
`excluded_middle_{windup,launch,ascent,gate,tail}`,
`reductio_{drop,impact,bounce}`). `scripts/measure/measure_fx_row_reachability.py
--owners` reports 1 of 21 rows named, and that name is in a render test, so
gameplay reach is 0. None is superseded: each special-move row targets a move
id that still exists, and the state rows wait for a mechanic.

**What is not wired.** His Smash specials draw generic effects (`sonic_boom`,
`classic_burst`, `smoke_burst`), and his attacks, specials, grab and throws
draw `idle` because his sheet has no `attack`/`special`/`grab`/`throw_*` rows
and `smash_moveset.ron` names none of his own rows. A move may name a row
directly (`anim_index.rs` resolves by row name), so binding the special-move FX
rows and his state rows is content work. The sound cue derived for a row
(`vfx.<family>.<row>`) is missing for the five `excluded_middle_*` rows and
`ghost_afterimage` (the bank packs them under other names); fix the cue names
when the rows are wired.

**Planned gameplay (not built).** George's concept is a hovering trap-zoner
whose TRUE state favours setup and whose FALSE state favours feints and fades.
He is the concrete customer the "stance" gap waits for: a
TRUE/FALSE state that a move toggles (`toggle_state`, `binary_toggle`), NOT as
a fade/feint (`not_fade`, `not_inversion`), AND as a two-input charge
(`and_zap`, `and_converge`). Design the mechanic from his concept first; do
not invent a mechanic per asset.

**Pirate Admiral FX (same ruling).** `pirate_admiral_vfx` has 14 rows and
nothing names any of them. Superseded by later moves: `boarding_wake` (the old
side-B `boarding_run`, replaced by `run_out_the_guns`) and the three
`grapple_*` rows (up-B `grapple_line`, replaced by `call_the_shark`); keep them
as art until a tether/grab customer or a decision to delete. Match current
moves and are not wired: `black_powder_flash`, `grapeshot_cloud`,
`powder_smoke` (`grapeshot`), `heave_to_anchor`, `heave_to_brake`
(`heave_to`), `cutlass_wake`, `cutlass_clash`, `deck_splinter_burst`.

### Stand-in kit

The standalone demo seats George plus two stand-ins that share one contract
(`smash_duelist_a.ron`). That contract hand-builds its attack verbs instead of
using `SmashRepertoire`, whose nineteen non-`Option` fields make a partial kit
impossible. The stand-in binds four specials (`read_and_seize`, `riposte`,
`lunge_grab`, `slip_upward`) and leaves two special presses unanswered that
George answers. Q89
(2026-10-04, [`../maintainer-decisions.md`](../maintainer-decisions.md)): a
thin test stand-in may keep an incomplete kit on purpose. Do not invent
specials to fill each input slot. The ruling covers stand-ins and proof
characters only; when the real Robot becomes game content, its move vocabulary
is authored deliberately. The composed app's selectable fighters all have
complete kits.

## Not worth generalizing yet

- a universal stance/transformation framework;
- a generic status-effect scripting VM;
- an exhaustive clone of every Ultimate hitbox flag;
- cinematic Final Smash infrastructure before a resource + authored super proves
  the need;
- Spirits/equipment parity, assist-trophy-scale summoning, collectible meta
  systems;
- broad fighter-AI planner expansion before AI-policy ownership moves;
- online matchmaking or lobby work;
- Melee bug parity (accidental wavedash, L-cancel). Add a wanted technique as a
  deliberate rule.


## 17. Current implementation order

No Smash work is ordered. A defect that the main game shares goes to its engine owner. When Jon asks for Smash work,
start with the fighter and the exchange that he names, and use [the fighter loop](smash-combat-quality.md#3-the-fighter-authoring-loop).
