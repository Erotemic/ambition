# Combat model — engine contract

**State:** the contract is active, and the mechanisms on this page are built.
[Open](#open) has two items. Smash feature priority and gap status live in
[`../demos/smash-parity-inventory.md`](../demos/smash-parity-inventory.md).

## Scope

Combat owns reusable body-to-body attack and reaction semantics. It does not own
Smash match rules, fighter identity, controller identity, stage policy, or
presentation styling.

A feature belongs here when the mechanic should behave the same for an ordinary
Ambition body, a Smash fighter, a human-controlled body, and a CPU-controlled
body given the same authored state and control intent.

## Current authority map

| Concern | Authority |
|---|---|
| Move timing and authored windows | `MoveSpec` / `MoveWindow` plus per-use move playback |
| Hit geometry and authored hit payload | `HitVolume` and the move/hitbox runtime |
| Victim eligibility and friendly/shield interaction | shared combat victim-resolution path |
| Damage, launch, DI, hitlag, hitstun | shared hit-response/combat state |
| Shield resource, coverage, stun, pushback, break | body shield state + shield tuning + combat resolution |
| Capture, pummel, release, throw | `ambition_combat::capture`, `CapturedBy`, capture requests |
| Stale-move accounting | combat-owned stale-move state |
| Action acceptance/buffering | body/control action authority; the existing `BodyActionBuffer` is the intended combat buffer seam |
| Presentation | resolved combat/read-model facts and events consumed by VFX/audio/camera/HUD |

Do not create a second authority because one game needs richer presentation or
a new reaction type.

Move definitions live in `ambition_entity_catalog`; execution and capture
live in `ambition_combat`. Pure movement and buffered presses live in
`ambition_platformer2d_core`, and body reaction state lives in
`ambition_characters`. The adapter composes those facts at acceptance.
`BodyActionBuffer` stores a request; its presence does not itself authorize
the action.

## Shared action execution and game policy

[Body action execution](../../systems/body-action-execution.md) owns the crossings between
these domains: admission, interruption, the shared action interval and floor recovery.
A stored press is intent, a connect does not by itself interrupt, and invulnerability does
not state the recovery duration.

Ambition can select Smash-like hitlag, launch, buffering and escape mechanics
without adopting percent damage, stocks, blast bounds or all floor-game
rules. Keep rules at their current room/game owner and fighter timing at its
authored body/move owner. A shared mechanism takes the selected policy; it
must not ask whether the current game or body is named Smash or Scout.
## Authored attack reach and matchup behavior (Q168; 2026-11-06)

Attack reach is a property of the authored move and its visible strike, not a
fixed multiple of the attacker's body width. For a small character with a
sweeping blade, a hit region extending well past the body is appropriate; the
Knight's slash in Hollow Knight is a feel reference. The robot family's broad
forward slash does not by itself classify the robot as a long-range duelist.
Do **not** shrink that slash solely because the duel robot engages far away or
because a test assumes similarly sized hitboxes. Conversely, inspect other
characters whose strikes feel too short and fix their visual and mechanical
reach together rather than normalizing every attack to a body-width limit.

The strike that combat uses, the drawn hit region and the reach that a brain
reads must agree. A CPU must make progress against an opponent with a longer
reach, by movement, spacing, defense or timing. A test can pin geometric truth
and that both fight. It must not pin a character's body-relative reach, a number
of swings or a winner.

## Preserve an authored empty geometry sample

A strike volume states its geometry source (`HitVolume::geometry`): `Moveset`
(its own `shape`, the default) or `Sprite` (the owner's native sample). A visual
effect tag never selects gameplay geometry, and neither does a quality tier.

For a sprite source, the sampler gives one of three answers
(`SampledVolume`), and combat keeps them apart:

| Answer | Meaning | Result |
| --- | --- | --- |
| Unauthored | No geometry is declared for this query | The moveset shape stands in |
| Empty | The selected sample contains no shape | No strike and no coverage. No coarse or move fallback |
| Shape | The selected sample contains geometry | Use it |

- Strike creation and AI coverage read the same answer. The minimum hit area and
  the join to the body apply only to a shape. A move that is empty everywhere
  has no coverage and no reach. A capture-only move keeps its capture region.
- An Active window whose volumes are all Empty resolves one time for each visit
  (`MovePlayback::empty_windows`). A Shape that lost its entity in a rewind is
  built again.
- Malformed geometry and a missing required source refuse admission. They are not
  Unauthored. Missing timing must not select the coarse hull in silence.
- Hurtboxes follow the same rule: `None` is Unauthored, and `Some(empty)` is an
  authored answer ([`ResolvedHurtboxes`](../../../crates/ambition_combat/src/hurtbox_resolution.rs)).
- Damage samples at the entry of the window. It does not follow the rendered frame.

## Extension rules

1. **Add semantics at the narrow owner.** A new knockback form extends hit
   reaction; a new cancel condition extends move/cancel semantics; a new capture
   entry form feeds the existing capture relationship.
2. **One body rule for every controller.** Combat systems consume resolved body
   control/state, not raw keyboard/gamepad state or `PrimaryPlayer` identity.
3. **Presentation does not decide combat.** Shaders, particles, audio, cameras,
   and poses read resolved charge, shield, hit, vulnerability, launch, capture,
   and KO facts.
4. **Use authored policy before adding code.** Existing move windows, events,
   gates, motion, landing lag, autocancel, on-hit effects, and rules knobs should
   express the feature when they are sufficient.
5. **Do not encode one mechanic through another.** Autolink is not capture;
   fixed knockback is not a magic growth constant; invulnerability is not a
   transparent sprite; command grabs do not need a second grabbed-body state.
6. **Small reusable engine work may ship with the feature** (`E1` rows in the
   Smash inventory).
7. **Coordinated work gets a campaign.** `E2` rows still have a clear owner, but
   touch enough systems that they should be planned/tested as a focused engine
   slice rather than hidden inside fighter content.
8. **Do not pre-generalize `WAIT` rows.** Require a concrete fighter/ruleset to
   establish the actual state and transition contract first.

## Preferred reusable seams

[Hit reception](../../systems/hit-reception.md) publishes one native outcome:
the accepted hit, the move confirm and the reaction are projections of it.
Keep surface contact, recipient defenses, physical reaction and move credit
distinct. A limb's missing HP is not a hit queue, and a boss needs no launch
to report accepted injury. Ordinary bodies keep the direct path.

For direct projectile contact, the [contact protocol](../../systems/projectile-contacts.md)
is the detailed owner: actual travel segments, published geometry, compound
object surfaces, same-step interception and later identity-targeted reception.
Do not replace this with a generic damageability marker or broadcast re-query.
Move-confirmation latency and checked flow execution are owned by
[authored technique admission](authored-technique-admission.md).

### A strike pulse owns its contact memory

One connected active interval is one strike pulse, and a pulse hits a victim one
time. The victim memory is on each hitbox entity. Playback copies it across
window edges that touch, and the hit sweep gives it to sibling volumes. So a late
window that overlaps, or a skipped keyframe, can start with no memory of a victim.
No shipped move is known to show this.

If a move shows it, keep one victim history for each move occurrence and pulse,
with the identity of the repeat lap. Keep the rank that selects a winning volume,
and the consumed-contact rule through a block. Do not add a second history cache.
A pulse identity does not make endpoint sampling see each short window.

### Capture admission and endpoint disposition

[Body relations](../../systems/body-relations.md#capture) owns both. One
occupancy rule serves a grab and a script seize, and it admits both endpoints
before a side effect. An accepted transfer or a retirement
[ends the hold](../../systems/body-relations.md#separation); a refused travel
keeps it. Keep the mutual-grab parry and the targeting rule of each producer
separate.

## Both bodies of a contact freeze

A strike freezes its attacker for as long as its victim, from the one hitlag law
(`hitlag_duration` times the hit's `hitlag_scale`). A gust freezes neither body.
A shot, or a body that the attacker set running, does not freeze its owner unless
the owner is a `PlayerEntity`.

Where hitlag is per body (`CombatRules::world_freezes_on_hit: Some(false)`), a
blocked hit freezes the guard and the attacker for the same time
(`ambition_damage::block_hitlag`). The shieldstun starts when the freeze ends.
Where a connect stops the world, a block does not freeze the guard.

Three times stay separate: the hitlag of the victim, the stop of the attacker and
the freeze of the world. Mary-O's cosmic form shortens **her own** stop
(Jon, 2026-10-11: "considerably less hit stun"). Her touch is a
`HitSource::Contact` hit, which never stops the world. If a second form wants this,
put the cap at the writer of the attacker's hitlag.

## Capture

`CapturedBy` is the one temporary hold relationship. Standing, running, pivot,
command, aerial, tether, and hit-grab acquisition may differ in eligibility, but
a successful acquisition enters the same capture authority. Throws leave capture
through the ordinary launch/damage path.

Do not merge capture with mount/possession and do not create a Smash-only captive
body type.

## Shields and defensive windows

The existing body shield resource remains the one shield authority. New shield
features extend its state/resolution rather than creating a second shield
subsystem.

Move-authored `Invuln` / `Armor` windows should affect combat eligibility or hit
reaction in the combat runtime. Rendering may visualize the resolved result but
must not implement the mechanic.

A GUARD (`ambition_combat::guard`, 2026-10-19) is not a second shield. The body
shield is a state the body enters (raised, spent, broken). A guard is a PART of
the body that turns strikes aside, such as the Shock Warden's riot shield. It
belongs to the geometry family, beside the hurtboxes:

- **Authored on** the catalog row's `guards`.
- **Placed** each tick from the box the art publishes for its track
  (`PartBox`), as landmarks are.
- **Asked** by the strike sweep before the body.

A strike it covers is DEFLECTED (`DeflectedBodyHit`): the attacker rebounds and
is locked out, and the guarded body can counter (`MeleeTactics::counter`). Each
guard states its gaps: which side it faces, whether it is open above, and the
rows it is lowered in. It also states when it breaks: after quick repeats, or
under one heavy strike.

### Hazards beat a ledge hang (Q43)

Ruling Q43 (2026-10-04, [`../maintainer-decisions.md`](../maintainer-decisions.md)):
holding a ledge gives no implicit immunity from a hazard. A hanging body in a
lethal hazard gets the normal hazard result; an exception is an explicit,
named gameplay rule.

Both roads obey the ruling:

1. **Kernel hazard gate.** `apply_world_hazard_gate` runs when the simulation
   phase reaches `SimPhaseReach::Completed` or `SimPhaseReach::LedgeHeld` (a
   frame that an active ledge grab consumed)
   (`ambition_platformer2d_core/src/movement/mod.rs`). A zero-dt tick and a
   drowning still return before the gate: the ruling is about the hang.
   Witness: `movement/tests/hazard_sweep.rs::a_hazard_wins_over_a_ledge_hang`
   (the same hang over plain ground is the control).
2. **Combat hazard volumes.** `ambition_combat/src/hazards.rs` reads
   `BodyMotionFacts::evading_hazards()`, which is `evading()` without the
   ledge window while the body hangs. The window still makes an attack miss,
   because attacks read `evading()`. A ledge getup (climb, roll, attack),
   a dodge and a getup from the floor keep their windows against hazards
   (Q43 does not rule on them). Witness:
   `hazards/tests.rs::a_hazard_hits_a_body_that_hangs_inside_its_ledge_window`
   (a ledge roll is the control).

[Ledge occupancy](../demos/smash-parity-inventory.md#ledge-occupancy) is owned by
the Smash inventory.

### A body that fades between its attacks

`MeleeTactics::fades` (the Spectral Wolf, Jon 2026-10-22: it "fades between
attacks"). The rule is `ambition_combat::fade::faded`: the body is faded
unless it is in a swing (windup to the end of recovery) or in hitstun. Three
readers derive their state from it every tick, so it holds no state:

- `refresh_body_damageable_volumes` publishes an empty hurtbox: nothing hits it.
- `withdraw_faded_contact` sets `ContactThreatWithdrawn`: its touch does not hurt.
- `pin_fade_rows` pins `faded` (a loop), `fade_in` over the windup and
  `fade_out` over the recovery. The sheet draws these rows faint.

The readers run at different points of the tick, so on the first tick of a
fade they can disagree for that one tick.

A row that states `abilities` must include `Attack` to swing at all. Content
check: `a_melee_enemy_can_attack`.

## Damage and launch variants

New reaction forms should be explicit authored policy. If a fighter needs fixed
knockback, autolink, wind/vacuum, weight independence, shield-only tuning, or a
per-hit hitlag modifier, represent that property on the hit/reaction payload and
keep the ordinary formula unchanged for ordinary hits.

### The frame of an authored launch direction

An authored launch vector is local to the body that authors it: `+y` is toward
its feet. For a STRIKE of a move (`HitVolume::launch_dir`), `+x` is away from
the owner on the side where the victim stands (`HitboxLaunch::OwnerOutward`).
Platform fighters do this: Melee takes the side from the two positions and not
from the attacker's facing (`ftcoll.c`, `ftColl_8007A06C`). A back air authors
`+x`, as a forward air does. A negative `x` pulls the victim in (Emmy's
`symmetry_shift`).

For a windbox volume, a throw (`CaptureThrowParams`, `BodyHold::Throw`) and a
hold's geometry (`BodyHold::Seize`, the hold point), `+x` is the way the body
faces. Wind blows one way, whichever side the victim is on.

The PRODUCER lowers the vector once, to a world direction, with the source
body's facing and resolved frame (`hit_response::WorldLaunchDir`): the hitbox
resolver for a volume, `apply_capture_throws` for a throw. `HitKnockback`
carries the world direction. The victim's reaction applies magnitude and DI and
does not read the direction again on the victim's axes. A captor and a captive,
or an attacker and a victim, in two gravity frames agree about the launch.

### The point a hold rides

A hold point is `CapturedBy::hold_offset_local` on the captor's axes, measured
from the captor's position or from a named attachment of the captor's body rig
(`CapturedBy::hold_point`; a module names it with `BodyHold::*::hold_at`).
The art package states an attachment on a joint (`RigAttachment` in
`<target>_body_rig.ron`). `resolve_body_rig_poses` places it in each frame of
each clip, and `pose_captives` reads it when it poses the held body, after the
rig poses of the tick resolve. Gameplay does not keep a number for a point the
art draws: a redraw that moves the point moves the held body. A name the rig
does not state is refused. `ambition.body.attachments` gives the same points to
a module for an effect (a sound, a spark); it is one tick older than the pose
the body is drawn with, so a hold does not use it.

A fighter's grab (`CaptureAttempt`, `CaptureCarryParams`) is measured from the
fighter's position: no fighter's rig states a hold point yet.

Two cases are not this default, and each is named:

- A hit with NO authored direction launches on the default diagonal: to the side
  away from the source, with a rise against the VICTIM's gravity.
- `HitboxLaunch::AwayFromSource` is a second authoring for a volume that pushes
  out from its source on each side (the riding-hitbox port, a boss's buck). Its
  `x` is away from the source on the source's side axis. The producer lowers it
  also.

## Kill envelope calibration

Every KO% here has the attacker's meter at 0, no DI and no recovery, against
`player_robot_v3`. So each is a **lower bound**. The target band is 80-160%.

**The vertical blast line is a stage constant; the lateral one is not.** Over ten
resolved `smash_up` rows the launch required to cross the rise line is ~1241
(spread 0.61%) even though bases span 112-178 and growths 1.90-6.40 — so the
authoring lever there is `growth = (1241 - base) / (1.25 * target_KO%)`. The same
derivation on `smash_forward` gives a 17.94% spread, still unexplained. Hitbox X
offset, `launch_dir`, `charge_mult` and a `+damage` term do not explain
it; do not re-test them.

**Where a KO% is already measured, no stage constant is needed.** Use
`G_new = G_old * p0/p1`. It is the preferred method. The vertical constant is the
fallback for a censored cell.

**A pure spike cannot KO at any magnitude.** `launch_dir (0.0, 1.0)` drives a
grounded victim into the floor and crosses no blast line — carl's down-smash
measured `>600` at `ceiling=600`, where its launch would already be double the
lateral line. That is a fixture limit, not content weakness; making it kill means
changing the vector, which is a character-identity decision.

**Censoring is role-structured and validates the corpus.** Ground normals censor
at 95-100% because they were never kill moves; `*_up` pays the vertical tax;
`*_down` spikes; aerials hit the fixture's standing victim. A censored cell is a
claim about a role, not a verdict on a fighter. ⛔ Scope a tuning pass on **the
band**, never on whether the instrument hit its ceiling — that error left two
fighters (ninja 300, clerk 271) out of a pass they belonged in.

**What is deliberately left outside the band.** `npc_emmy_noether` and `npc_oiler` <!-- cite-ok: character ids in the catalog data, not Rust items -->
are each built around one licensed kill move with everything else capped by a
named constant (`BREAK_GROWTH`, `TORQUE_GROWTH`) and enforced by
`exactly_one_move_grows_like_a_kill_move`. Two shared archetype tables move 3 and
4 fighters per edit, which is a roster decision. Role bands are sanity ranges, not
normalization targets, and authored ordering is preserved in every pass.

**Authoring hazards, all of which have bitten.**

- The host reads `assets/data/movesets/*.ron` through the content pack, and those
  files are the source. Fighters whose tables are still Rust (the robot lineage,
  and the Mary-O, Sanic and Smash demos) need a rebuild instead.
- A **borrower** (`borrows: (archetype, prefixes)` in its file) holds only what it
  changes, so editing the archetype's file retunes every borrower. There is no
  second copy to regenerate.
- Identical base+growth is **not** proof of a shared table. Verify sharing by the
  move id *and* the file; a borrow is declared in the borrower's own file.
- Six fighters share the literal id `smash_forward` and six share `smash_up`. Any
  helper that takes the first match across all moveset files reads an arbitrary
  fighter; resolve from the fighter's own file and assert the parsed base/growth
  equals the baseline's.
- A guard that boots the host and reads `PreparedCharacterRegistry` must run
  **after** the regen, or it measures the old growths and reports a meaningless pass.

## Body scale and equipment

Equipment-driven body scaling remains separate from Smash parity. If it is still
desired, one resolved size value must feed collision/simulation and presentation.
Do not patch body size locally in Smash.

## Exit criterion for a combat extension

A combat addition is complete when:

- the mechanic is body-generic and deterministic;
- human and CPU controllers reach it through the same body state/control seam;
- rollback/snapshot state covers gameplay-affecting state;
- presentation consumes explicit results instead of duplicating rules; and
- a real fighter or game feature demonstrates the semantic without a
  character-ID or Smash-mode engine branch.

## Package contents are not the combat boundary

Not everything in `ambition_combat` belongs to combat (see the target
authorities in [engine architecture](architecture.md#target-logical-authorities)).
Combat owns accepted hit, block, capture and reaction and move execution state.
Stocks and win/loss are rules; camera impulses and banners are presentation;
brain scoring is decision policy; falling-chest and path motion are world
mechanisms; held-item custody is the item authority. Cross-cutting feel tuning
needs field-by-field owners, not another shared tuning bag.

A destructible's intact/broken state, accepted damage, loot and spawn
transition, collision presence and replay policy close over one
destructible-object authority (A5 in the
[packet catalog](actor-monolith-decomposition.md#ownership-packets-a1-a12)). Combat supplies an accepted
hit; it need not own every object that can receive damage.

A contact is resolved against published authored geometry and world obstruction
(A2), never by feature-family reclassification. A contact can be real even when it causes no damage;
invulnerability, blocking, projectile consumption and damage must remain distinct
policies. Do not replace a direct legitimate dependency with a target registry.

## Open

- **Rage** (a question for Jon). `rage_max_scale` is 1.4, so a move with a target of 155%
  kills nearer 110% against a damaged attacker. It is one decision for the whole
  roster.
- **Throws.** `up_throw` and `down_throw` do not kill below 300% for three unrelated
  fighters, and forward and back throws kill at 96-168%. This is the role of the
  generic throw scaling, not a weakness of one fighter.
