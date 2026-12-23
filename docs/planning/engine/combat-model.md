# Combat model — engine contract

**State:** ACTIVE body-generic contract. Smash feature priority and gap status
live in
[`../demos/smash-parity-inventory.md`](../demos/smash-parity-inventory.md).
Git history has the completed combat campaign record.

This page defines no numbered slices. Cite a mechanism by name, not by a slice
label from another campaign.

## Combat outcomes and capability lifetime review

**Source reviewed at `c903d99e8c2e`, 2026-11-29.** The native combat owners
already retain attack origin, typed reaction intent, recipient geometry and
move interruption. The four adapter/lifetime cases it found all landed on
2026-12-01, each checked by a temporary probe and the focused suites. The
native gameplay, replay and performance acceptance each case describes
remains open.

| Boundary | Current gap | Existing owner |
| --- | --- | --- |
| Authored damage to outgoing melee policy | Landed 2026-12-01: the outgoing scale keeps an authored zero, as staling does. It had floored scaled melee damage at one, including authored zero. | [Authored-zero scaling](combat-reception-and-injury.md#preserve-authored-zero-through-outgoing-melee-scaling) |
| Body reaction to resolved hit | Landed 2026-12-01: the reaction returns the hitlag this hit earned, which both receivers publish. They had published the body's remaining hitstop timer, so a windbox could report old hitstop while earning none. | [Earned-reaction result](combat-reception-and-injury.md#publish-the-reaction-earned-by-this-hit) |
| Projectile contact to landing aftermath | Landed 2026-12-01: a feature contact emits a landing area only when it ends the shot, as body contact does. A returning feature contact had emitted one while surviving, and a reached world expiry could add a second for the same landing. | [Projectile landing decision](projectile-contact-protocol.md#complete-the-landing-decision-across-recipients) |
| Current control membership to capability projection | Landed 2026-12-01: the room restriction writer visits every contributor and clears its term from an undriven body. It had visited only driven bodies, so a surviving released body kept the old term. | [Situational capability withdrawal](actor-effects-and-modifier-composition.md#withdraw-a-situational-capability-when-control-leaves-its-body) |

### Preserve the operation's meaning through its adapters

An authored zero, the reaction earned by one hit, a projectile's final flight
disposition and a source's current eligibility are inputs owned by their
domains. An adapter must not replace them with a convenient positive default,
remaining body state, recipient-family branch or positive-only query.

Keep the corresponding facts explicit at the existing cuts. Damage scaling
preserves the authored non-damaging case. Reaction returns the outcome this
hit earned while body state retains any older hold it still needs. Flight
selects one landing aftermath from its accepted contact and world response.
A situational contribution withdraws its own key when its predicate ends.
These are small typed results and owner-local reconciliation, with no common
effect graph or new global scheduler.

Preserve the completed CR1 reporter, strike origin, typed `HitStatus`, ACT1
interruption, effect application intervals and retained-target sweeps. The
focused owners distinguish their receipts from the remaining cases. Existing
contact-point/recoil alignment and CR2 injury routing stay open at their
owners; this review does not count them as new discoveries.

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

The [ACT1–ACT3 plan](body-action-execution.md) owns the crossings between
these domains. ACT1's admission/interruption and ACT2's shared action interval
have landed receipts; contextual forecast selection, the dilated budget
producer and ACT3's recovery episode retain their stated open work. A stored
press is intent, a connect does not by itself interrupt, and invulnerability
does not state the full recovery duration. Preserve the completed native
mechanisms while extending those consumers.

Ambition can select Smash-like hitlag, launch, buffering and escape mechanics
without adopting percent damage, stocks, blast bounds or all floor-game
rules. Keep rules at their current room/game owner and fighter timing at its
authored body/move owner. A shared mechanism takes the selected policy; it
must not ask whether the current game or body is named Smash or Scout.
A small Ambition real-hit/landing witness and a Smash local-hitlag/recovery
witness prove more than copying the whole demo into another provider.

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

For `REACH-VIEW`, keep the existing authority principle: the strike used by
combat, the drawn hit region and the reach reported to a brain agree. The
remaining work is to measure representative moves (visual blade arc, grounded
and aerial attacks, distance at which the hit actually connects), identify
undersized or mismatched authored geometry, and retune those moves as needed.
A CPU must make progress against a longer-reaching opponent using movement,
spacing, defense or timing; it must not stall just because the opponent's
strike box is larger. A deterministic test can pin geometric truth and
behavioral invariants (valid engagements, no indefinite nonparticipation),
but should not mandate a particular character's body-relative reach, fixed
number of swings, or winning outcome. Reapply the earlier reverted reach
projection only after a focused same-hitbox visual/strike witness and sensible
CPU-vs-CPU or player-play regression, not to appease an overconstrained test.

## Preserve an authored empty geometry sample

**State:** landed 2026-12-05 (receipts under
[Bounded delivery and proof](#bounded-delivery-and-proof)). An empty
intermediate segment's victim memory still waits on the
[pulse-memory owner](#a-strike-pulse-owns-its-contact-memory). The
original plan follows. It was a planned refinement, reconciled at source `9192714287d8` and
renderer `be327915`. The existing source binding and coordinate owners
remain in place. This section owns geometry authority and the meaning of
the selected source's answer. The [remaining-work review](remaining-gameplay-and-authoring-work.md)
records the installed chargen work and the new preservation customer.

### Evidence and current customer

The Performer's `attack_side` motion has ten frames at 40 ms per frame.
Its source enables per-frame hit geometry on frames 2–5. The shared
authoring family emits an empty sample for each inactive frame and also
publishes a coarse hull over the active swing. The publisher preserves
those empty entries in the native frame array.

The Performer also borrows Pointed Polygon's second jab without replacing
its timing. Its Active window opens at 0.05 s in a 0.22 s source move.
Current live combat uses `MoveSpec::phase_at` and selects
`floor((0.05 / 0.22) * 10) = 2`, a populated frame. The earlier
`floor(0.05 / 0.04) = 1` example no longer describes that live path.
Do not retime the jab to repair the old example. An explicitly selected
empty source phase still exposes the sampler's coarse fallback.

Hash Collision supplies a necessary preservation case. Its landed native
export has 16 frame entries, no coarse shape, and launcher hulls in cells
6–8. Live window openings select cells 3, 5 and 6. The two empty pin cells
currently retain the moveset's RON catch rectangles and Autolink reactions;
the launcher uses native geometry. Applying a global Empty-suppresses rule
before selecting geometry authority would remove both catches.

Sources: [motion timing](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/data/motion/humanoid/performer_stage_v1/clips/attack_side.clip.json),
[active samples](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/data/motion/humanoid/performer_stage_v1/specs/attack_side.spec.json),
[`authored_hit_volume_frames`](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/authoring/swing_effects.py),
[family publication](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/_authored_swing_fighter.py),
[native serialization](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/core/manifest_ron.py),
[borrowed jab](../../../game/ambition_content/assets/data/movesets/pointed_polygon.ron),
[Performer binding](../../../game/ambition_content/assets/data/movesets/performer.ron),
[Alice moves](../../../game/ambition_content/assets/data/movesets/alice.ron),
[Alice export](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/characters/alice_v2.py),
and [sampling](../../../crates/ambition_sprite_sheet/src/frame_space.rs).
These are current source-derived cases. The earlier native Alice slice is
retained evidence; this reconciliation did not run new gameplay or render
a new bundle.

Changing the sampler to return `None` does not close the defect.
[`manifest_attack_hitbox_local`](../../../crates/ambition_character_sprites/src/attack_hitbox.rs)
and the [combat bridge](../../../crates/ambition_combat/src/authored_volumes.rs)
return `Option<CombatVolume>`. Both
[strike creation](../../../crates/ambition_combat/src/moveset/mod.rs) and
[AI coverage](../../../crates/ambition_combat/src/authored_coverage.rs)
interpret `None` as permission to use the move's fallback rectangle or
circle. Coverage application has a further trap: it writes only a
nonempty result, so an all-empty result would leave the previously derived
move region and reach in place.

### Contract at the existing owners

First prepare each volume's geometry authority: the authored moveset shape
or a selected native sprite source, with its permitted absence rule.
`vfx: Some(...)` currently requests the sprite override. Remove that
implicit coupling: adding or removing an effect must not choose a different
damage source. A volume that selects moveset geometry does not ask an empty
sprite cell to approve its shape.

For a volume that selects native geometry, preserve three answers through
the sprite selection and combat bridge:

| Answer | Meaning | Combat consequence |
| --- | --- | --- |
| Unauthored | No geometry is declared for this admitted query | Use a fallback only where the move's existing geometry policy permits one |
| Empty | The selected native sample contains no shape | No strike or coverage from this native volume; no coarse or move fallback |
| Shape | The selected authored sample contains geometry | Use that geometry through the existing coordinate and strike-region owners |

These are domain meanings, not required public type names. They apply after
source selection. At a declared sampling instant, a present frame array
selects an authored sample even when that sample is empty.
Without a frame array, a declared coarse shape remains a valid static
program. Coarse geometry can also serve an explicitly coarse inspection;
it is not a substitute for a selected empty sample. Keep the declared
final-sample hold rule, including an empty final sample. Validate the frame
program's time basis at preparation;
missing or invalid timing must not silently switch it to the coarse hull.
Malformed geometry and a missing required source refuse admission. They
are not an `Unauthored` answer. Optional unbound geometry remains supported.

The sprite schema owns these source meanings. The Python family emits
them; it does not decide gameplay fallback policy. Combat owns source
selection, its small result and the fallback permitted for the selected
volume. Preserve named source identity and the selected canonical metadata
generation. Existing mechanical admission remains separate from visual
quality and image residency. Preserve that boundary. Simultaneous volumes
that need different shapes require explicit volume/source selection; one
row-wide contact cue cannot distinguish them.

Lower this result through strike creation and AI coverage together. The
minimum hit-area floor and the rule that joins a strike to the body apply
only to a shape; neither can create geometry from `Empty`. Use the existing
frame-data composition to combine resolved hittable strikes with active
capture regions; keep Windbox coverage separate. The current authored
coverage helper sees only strike volumes, while `MoveSpec::frame_data`
also sees capture sustains. Do not make that partial answer replace the
whole region or union the old fallback aggregate back into it.

A complete empty hittable region clears coverage and sets reach to zero;
a capture-only move keeps its capture region. `polygon_grab` in the
linked Pointed Polygon moveset is that preservation control: it has no
strike volumes and uses `smash.capture_attempt`. Keep the source
distinction until every fallback decision is finished; an optional final
aggregate can then mean no region. Neither absence nor empty grants
universal reach. Non-geometric action policy remains with its native owner.

An empty window-entry selection is completed work for that move use and
window visit. Retain that answer at the existing playback/window owner
even when no hitbox entity was created; do not let absence from
`live_boxes` cause repeated resolution on every tick. Preserve the
different case where a selected Shape has lost its entity: current
rollback reconstruction must still recreate that shape. Account for
repeat laps, re-entry and resumed playback; a permanent processed bit
would suppress valid reconstruction. Preserve the current window-entry
sampling cut. This slice does not make damage follow the rendered frame.

An empty intermediate sample does not create a new attack pulse. Reuse
the [pulse-memory plan's owner](#a-strike-pulse-owns-its-contact-memory)
to preserve victim history across continuous active time without a
geometry entity. That ownership is planned, not already implemented.
Where this slice permits a Shape/Empty/Shape sequence, implement its
required memory ownership through that plan; do not add a second history
cache or grant an accidental rehit.

Audit the shared sampler's touched hurtbox and boss-inspection callers
when changing its result. Preserve the existing
[`ResolvedHurtboxes`](../../../crates/ambition_combat/src/hurtbox_resolution.rs)
rule: `None` means Unauthored, while `Some(empty)` is an authored empty
answer. Ordinary and boss
[target-volume publication](../../../crates/ambition_platformer2d_actor/src/body/target_volumes.rs)
already respects that priority. Extend it through sprite sampling; do
not reconstruct a static damageable box merely because a vector is empty.
Preserve the separate physical collision owner. Boss inspection is not
a second live boss-damage road.

### Bounded delivery and proof

*First step landed 2026-12-05 (explicit geometry authority).* A strike
volume can state its source apart from its effect: `HitVolume::geometry`,
`Moveset` (its own `shape`) or `Sprite` (the owner's native sample, the
`shape` standing in where none is authored). Absent, the older rule holds,
sprite geometry for a `vfx`-tagged volume, so no other move changes. Strike
creation and AI coverage both ask `HitVolume::geometry_source`. Hash
Collision states it: its two pins take `Moveset` (the native cells their
openings sample are empty) and its launcher takes `Sprite`, which is what
each resolved before. Combat 917, entity catalog 148 and characters 571
passed, as did the smash parity witness
(`the_region_the_brain_is_handed_is_the_extent_the_body_strikes_with`) and
the app's `alice` and `hash` filters.

*Second step landed 2026-12-05 (the three-valued sample).*
`ae::SampledVolume { Unauthored, Empty, Shape }` is the native answer from
the sampler (`frame_space::select`, `FrameToBody::selected_volume`) through
the character adapter (`actor_attack_sample_local`) and the combat bridge
(`AuthoredAttackVolumeResolver`). A selected empty per-frame sample is
`Empty`, and the coarse shape no longer stands in for it. At strike creation
a sprite-sourced `Empty` spawns no hitbox (`StrikeVolume::hitbox` returns
`None`) and `Unauthored` keeps the moveset shape. Coverage reads only
hittable volumes plus capture attempts, so an all-empty move clears both
coverage and reach. Sprite sheet 167, character sprites 63, combat 917,
actor 591 and smash 63 passed (the smash run includes the parity witness).

*Third step landed 2026-12-05 (completed Empty work).* `MovePlayback`
keeps `empty_windows` beside `live_boxes`. These are the Active windows
whose every volume sampled Empty during this visit. The spawn arm skips
them, so an empty window resolves once per visit and not on every tick. A
marker is cleared when the clock leaves its window, and the live-box
teardown clears them all on a lap, cancel or replacement. A window that
spawned any box is never marked, so rollback still reconstructs a lost
Shape from `(t, window)`. Like `live_boxes`, the marker is a derived cache
outside the checksum and blob: a resumed playback starts empty and
resolves once. `an_empty_window_strikes_nothing_and_resolves_once_per_visit`
pins this.

*Fourth step landed 2026-12-05 (no vfx-implied default).* A `vfx` tag no
longer chooses collision geometry. `HitVolume::geometry` is a plain
`VolumeGeometry` whose absence in data means `Moveset`. Every volume that
sampled the sprite now states `Sprite`: 513 RON volumes, George Booul's 22
in the sprite renderer's facet, the prefab and authoring builders
(`strike`, `strike_tag`, `simple_melee`) and Gnu-ton's duel book. The two
builders that clear a tag (the gust and the batter swing) state `Moveset`.
A census of every prepared character's moveset volume (5,155, of which
5,119 are sprite-sourced) was identical before and after.

*Proof landed 2026-12-05.* On the real sheet, a selected inactive
Performer `attack_side` frame (frames 0 and 1) is `Empty`. The borrowed
`polygon_jab2` entry phase selects populated frame 2, which is a `Shape`,
and with no phase the coarse hull answers. The test is
`a_selected_inactive_performer_frame_is_empty_and_the_borrowed_jab_is_a_shape`.
An Empty sample spawns no strike and resolves once per visit; see the
completed-work test above. An all-empty move has no coverage and no
reach (`reach_follows_the_authored_region`). The sampler distinguishes no
frame program, a populated sample and an empty sample
(`a_selected_empty_sample_is_empty_not_the_coarse_box`). The app `hash`
filter covers Hash's catches and launcher.

Prepare explicit geometry authority and migrate Hash's pins to moveset
geometry and its launcher to native geometry. Preserve their damage,
reaction and timing. Carry the native source result through the existing
schema/sampler, character adapter and combat bridge. Then remove the
selected-frame `is_populated` fallback and the empty-to-fallback
interpretations at those consumers. Keep effect selection independent.

Use the existing sprite/combat seam to prove three cases with coarse and
move fallbacks available: no frame program uses the declared coarse
shape; a populated sample uses its shape; an empty sample produces no
strike and no AI strike region. Use a correctly selected empty Performer
phase, and retain its populated inherited-jab selection as a control.
Prove that Hash retains both authored catches and its native launcher.
Include the all-empty coverage update and the capture-only control. The current
[parity witness](../../../game/ambition_demo_smash_app/tests/the_brain_admits_by_the_geometry_that_hits.rs)
skips an empty expected region; it cannot prove this unchanged. Check
completed Empty work against reconstruction of a missing Shape, using
the existing pulse proof if an empty intermediate segment is touched.
This is proposed acceptance, not a test result. No roster-wide matrix
or source-text guard is needed.

Preparation validates once; runtime carries a small result tag and the
existing references. Preserve window-entry work and avoid a retry loop.
No speedup is claimed. The
[CLIP3 time map](../demos/smash-expressive-fighter-poses.md#clip3--preserve-source-motion-under-ruleset-retiming)
still owns selected-time to source-time conversion. This distinction is
needed even when the correct source time has already been selected.
[Named source binding](runtime-rigged-sprite-animation.md#bind-semantic-roles-to-named-source-rows)
and [character preparation](character-authoring-package.md#a3--preserve-one-preparation-authority)
provide its admitted inputs; no new animation graph or overlay framework
is needed.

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
6. **Small reusable engine work may ship with the feature.** `E1` rows in the
   Smash inventory are intended feature-driven extensions. They do not wait for
   the actor-monolith carve, simulation-phase migration, or capability/runtime
   composition cleanup.
7. **Coordinated work gets a campaign.** `E2` rows still have a clear owner, but
   touch enough systems that they should be planned/tested as a focused engine
   slice rather than hidden inside fighter content.
8. **Do not pre-generalize `WAIT` rows.** Require a concrete fighter/ruleset to
   establish the actual state and transition contract first.

## Preferred reusable seams

The planned [reception and injury packets](combat-reception-and-injury.md)
complete native outcome publication. CR1 makes accepted reception, move
confirm and actual reaction projections of one result. The missing damaging
boss and lethal home-body connects are repaired; preserve that first-slice
receipt. The completed [reaction-data refinement](combat-reception-and-injury.md#bind-a-hits-reaction-to-its-accepted-reception)
carries static reaction choices as native `HitStatus` through both receivers;
physical-contact aftermath remains distinct. CR2 uses that
result to separate GNU's struck limb from the scholar's health reception.
Keep surface contact, recipient defenses, physical reaction and move credit
distinct. A limb's missing HP is not a hit queue, and a boss needs no launch
to report accepted injury. Ordinary bodies keep the direct path.

For direct projectile contact, the [contact protocol](projectile-contact-protocol.md)
is the detailed owner: actual travel segments, published geometry, compound
object surfaces, same-step interception and later identity-targeted reception.
Do not replace this with a generic damageability marker or broadcast re-query.
Its admitted retained-target sweep has a native moving-crossing receipt;
the remaining history/deformation limits do not claim full dynamic CCD. Move-confirmation
latency and checked flow execution are owned by
[authored technique admission](authored-technique-admission.md).

### A strike pulse owns its contact memory

**State:** bounded follow-up from source `34b4ab0b7f4f`. The
[authored-empty geometry slice](#preserve-an-authored-empty-geometry-sample)
selects the memory ownership needed wherever its shared change permits an
empty intermediate segment. Wider work remains unselected. This is not
a required demo polish project or a measured speedup.

The existing rule treats one connected active interval as one strike pulse,
but victim memory lives on each hitbox entity. Playback copies it across
exact adjacent window edges; the hit sweep propagates it to sibling volumes
after all contacts. A late overlapping window can therefore start with no
history of a victim reached earlier in that same pulse. Skipping an
intermediate keyframe can also break an exact-edge handoff. Sources:
[`advance_move_playback`](../../../crates/ambition_combat/src/moveset/mod.rs),
[`HitboxHits`](../../../crates/ambition_combat/src/strike.rs) and
[`apply_hitbox_damage`](../../../crates/ambition_combat/src/hitbox/mod.rs).
These are supported-model counterexamples; this audit did not establish one
in the currently shipped roster.

Prepare pulse membership for the existing contiguous/overlapping active
interval semantics. Keep one victim history per move occurrence/pulse, with
the repeat-lap identity needed for a rearmed pulse. Current geometry volumes
refer to that history. Preserve the authored rank that selects a winning
overlapping volume. Geometry priority, contact consumption and accepted
health/reaction are different facts. Keep the current consumed-contact rule
through ignored or blocked reception; do not redefine it as damage received.

This removes per-volume history clones, exit-time handoff unions and the
after-sweep sibling propagation. Retain detached projectile/fixed-strike
ownership and repeating windbox policy. Canonical pulse memory must restore
through rollback even if no intermediate geometry entity was instantiated.
Use the existing small history representation until measurements justify
another data structure; this does not select a collections framework.

One late-volume fixture should reach the same victim once across a pulse
and again on a deliberately new pulse. Keep the earlier-ranked overlap
control and repeat behavior. The no-hold ordinary path must not allocate a
new ledger per volume. Measure history copies and lookups before claiming
a performance gain.

Temporal coverage is separate. A pulse identity does not make endpoint
sampling see every short window or every loop crossing. Select a bounded
crossing/substep rule if a customer needs it. Materializing skipped windows
at the final body pose is not continuous contact along the traveled path.


The Smash inventory's `P01`–`P14` index is the current product-driven list of
missing reusable semantics. In combat, the important families are:

- explicit per-use move charge state;
- hit-reaction modes such as fixed, autolink, and flinchless reaction;
- deterministic same-move hitbox arbitration for sweetspots/parts;
- live consumption of authored invulnerability/armor windows;
- block-contact cancel conditions;
- the body-owned combat action buffer;
- one structural capture admission law, with native entry policies, feeding
  the existing capture relationship;
- resolved combat facts/events for presentation.

The inventory owns whether each is shipped, partial, or absent. Do not duplicate
that status here.

### Capture admission and endpoint disposition

**Planned, source `00bf92c22142`:** [REL1](relationship-endpoints-and-transitions.md#rel1--capture-owns-admission-at-every-ingress)
closes a native adapter bypass. Fighter acquisition reserves both endpoints;
`lower_body_holds` reserves only new captors and can grant competing native
holds on one victim or permit a captured boss to seize another body. Sharing
`begin_capture` shares mutation, not the matching invariant its readers need.
Admit both endpoints before side effects at each existing drain cut. Keep
fighter mutual-grab parry and each producer's targeting rules separate.

[REL3](relationship-endpoints-and-transitions.md#rel3--prepare-a-transfer-cohort-and-native-relation-dispositions)
ends a hold when an accepted transfer separates its endpoints or an endpoint
retires. Generic boss holds now reach ordinary room compositions; existence
alone no longer proves common space. Use native release before source
context is lost, after final refusal checks. Refused travel preserves the
hold. A cheap current-room guard prevents a bad pose but does not replace
that lifecycle outcome. Keep A2 named-anchor rebinding and rollback entity
remapping; no new capture occurrence ID is required by these witnesses.

## Both bodies of a contact freeze

**State (2026-12-23):** landed; not playtested yet. A strike freezes its
attacker for as long as its victim, from the one hitlag law
(`hitlag_duration` times the hit's `hitlag_scale`). Before this, only a
`PlayerEntity` attacker froze, so no fighter of a match did. A gust freezes
neither body. A shot, or a body that the attacker set running, does not freeze
its owner unless the owner is a `PlayerEntity`.

Where hitlag is per body (`CombatRules::world_freezes_on_hit: Some(false)`), a
blocked hit freezes the guard and the attacker for the same time
(`ambition_damage::block_hitlag`). The shieldstun starts when the freeze ends.
Where a connect stops the world, a block does not freeze the guard.

Measured in the drill (`whiff_drill --place`): Rising Edge landed 1 of 5 hits
before, and 5 of 5 after. In matches between CPUs, the median frame advantage
on hit fell from about +20 to about +8.

## A form's shorter global hitstop belongs at hit resolution

**Decided and measured (2026-10-12):** the cosmic form shortens HER OWN
stop, not the world's. A touch in the form is a `HitSource::Contact` hit
(`Empowerment::HARMS_ON_CONTACT`), which `ImpactHitstop::is_a_connect`
excludes, so these hits never stopped the world; the stops of a flight
through a line of enemies (Jon, 2026-10-11: "considerably less hit stun")
were the attacker's own `BodyCombat::hitstop_timer`, set for every hit she
lands (`body/damage/mod.rs`, the attacker's hitlag). Measured in
the shipped demo (`mary_o_it the_form_is_its_wearers
a_hit_in_the_form_stops_her_less_and_not_the_world`): with the clamp her
stop is at most 0.02 s and the world never freezes; without it her stop is
0.105 s. No engine modifier is built: no form needs a shorter world freeze.
The clamp now runs for each body in the form, not only `PrimaryPlayer`.
Kept as it is: the clamp is a second writer of the attacker's timer, after
the hit resolution of the same tick; a form-authored cap at the attacker
hitlag writer is the cleaner owner if a second form wants one. The text
below is the case as found.

**Real 2026-10-11 customer:** Mary-O cosmic form. Its current function
`game/ambition_demo_mary_o/src/cosmic.rs:180-190` is described as making
*hits she lands* stop the world less, but it clamps **her own**
`BodyCombat.hitstop_timer` after hit resolution. The match/world freeze is
instead set by
`crates/ambition_combat/src/impact_hitstop/mod.rs:103-124` from a
`ResolvedBodyHit.hitlag_seconds`. That event is written by the damage
resolver with the **victim's** resolved timer
(`crates/ambition_damage/src/lib.rs:730-734,827-831`). Clamping the
attacker's timer does not change that event or `ImpactHitstop.until_tick`.
The implementation therefore does not prove its advertised result.

**Decision first:** separate victim hitlag, attacker recovery/hitstop and
match/world freeze. `ImpactHitstop::is_a_connect` only accepts
`HitSource::{Melee, Projectile, Pogo}`; in particular contact attrition
is deliberately excluded so a damaging surface does not freeze the match
every few ticks. A cosmic form may reduce the attacker's personal recovery,
reduce the world's *eligible connect* freeze, or both. Verify the authored
rule and specify it precisely before building an engine modifier API.
A shorter personal timer is not evidence of a shorter global freeze.

**Authority, only if the world-freeze rule is intended:** a character form
may author a bounded modifier to how long the global freeze lasts **when
that form lands an eligible hit**. Apply it
at the combat owner where an attacker and its current source/form are
known, before publishing/consuming the authoritative resolved-connect
fact. Do not rewrite the victim's real hit reaction to fake shorter
world freeze; do not create a Mary-O-only `ImpactHitstop` writer; do not
clamp the attacker afterward and call it global freeze. Use the existing
resolved-hit and hitstop system, with a typed, source-scoped policy if
needed. Keep the current match-level freeze decision explicit if two
independent rooms share one simulation; do not assume a match resource
is always a room-local resource.

**Witness:** first establish whether the form's intended effect is on
personal recovery or world freeze. In the latter case use the same
eligible `Melee`, `Projectile` or `Pogo` connect, damage, victim and tick,
first with an
ordinary attacker and then with a cosmic attacker. Compare
`ImpactHitstop.until_tick` and real victim hitstun/knockback. The cosmic
case gets its authored shorter global freeze; the victim's unrelated
reaction is unchanged. Then make a third CPU-versus-CPU fixture (no
`PrimaryPlayer`), a simultaneous second-room hit, and a rollback of the
connect. Explicitly test whether the intended scope is the match or a
live room. Poison: revert to clamping the attacker's timer after the
resolved event; the global-freeze fixture must fail. Also test repeated
`Contact` damage and confirm it **does not** begin freezing the match.
Do not infer form intent from a misleading function name alone.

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

Ledge occupancy (one holder per edge) is owned by
[`../demos/smash-parity-inventory.md`](../demos/smash-parity-inventory.md#ledge-occupancy)
§5 (receipt LEDGE-OCCUPANCY in the queue).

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

From 2026-10-06 to 2026-12-22 a strike also read `+x` as the way its owner
faces. About one landed hit in six of the Smash demo's CPU matches struck a
body behind the attacker, and threw it through the attacker.

### The point a hold rides

A hold point is `CapturedBy::hold_offset_local` on the captor's axes, measured
from the captor's position or from a named attachment of the captor's body rig
(`CapturedBy::hold_attachment`; a module names it with `BodyHold::*::hold_at`).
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

Measured over 21 fighters and 500 rows. Every KO% here is rage-pinned
(attacker meter 0), no-DI, no-recovery, against `player_robot_v3`, so all of them
are **lower bounds**. The global `victim_percent_knockback_scale = 1.25` was not
touched. Target band 80-160%.

**The vertical blast line is a stage constant; the lateral one is not.** Over ten
resolved `smash_up` rows the launch required to cross the rise line is ~1241
(spread 0.61%) even though bases span 112-178 and growths 1.90-6.40 — so the
authoring lever there is `growth = (1241 - base) / (1.25 * target_KO%)`. The same
derivation on `smash_forward` gives a 17.94% spread, still unexplained. Hitbox X
offset, `launch_dir`, `charge_mult` and a `+damage` term do not explain
it; do not re-test them.

**Where a KO% is already measured, no stage constant is needed.**
`G_new = G_old * p0/p1` landed 29/29 pre-registered predictions with 0 refusals
across the up/forward/down smash passes, so it is the preferred method and the
vertical constant is the fallback for a censored cell.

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

**Open for the maintainer, surfaced but unchanged:** whether `rage_max_scale`
should stay 1.4 (strikes compress ~36% at the cap, so a 155% target kills nearer
110% against a damaged attacker) — a global decision over 22 fighters, like the
frozen 1.25; and whether the roster-wide generic throw scaling should be replaced
at all. `up_throw` and `down_throw` read `>300` for three unrelated fighters while
forward/back throws kill at 96-168, which is the same role structure rather than
per-fighter weakness.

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
[packet catalog](actor-monolith-work-frontier.md)). Combat supplies an accepted
hit; it need not own every object that can receive damage.

A contact is resolved against published authored geometry and world obstruction
(A2), never by feature-family reclassification. A contact can be real even when it causes no damage;
invulnerability, blocking, projectile consumption and damage must remain distinct
policies. Do not replace a direct legitimate dependency with a target registry.
