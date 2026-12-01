# Control authority and AI policy are separate facts

**Scope:** the split between who drives a body (control authority) and what the
body's own brain would do (AI policy). **Owner:** the engine. The split is
built. A4 of the [frontier](actor-monolith-work-frontier.md#a4-co-locate-accepted-control-and-body-execution)
retains its native acceptance. The current review adds a specific foreign-room
replay gap and routes ride rearming to the mount owner.

## Mount and possession authority review

**Reviewed 2026-11-29:** engine source
`c903d99e8c2e3be689d4225fe466911cf995afa7`, planning through `457e45c83a77`.
This pass reads source and fixture source, with small branch models. It does
not claim a new native gameplay, replay or performance run.

| Boundary | Assessment | Owner |
| --- | --- | --- |
| Competing rider revivals | Two reset associations can pass an empty-saddle read; the losing rider still receives a motion hold | [REL7](relationship-endpoints-and-transitions.md#rel7--rearm-only-the-accepted-saddle-grant) makes all rearm effects follow one accepted grant |
| Possession during another room's replay | Landed 2026-12-01: a row with a hidden endpoint is foreign to the replay and left alone. Hidden live endpoints had appeared removed, and restoring the foreign resource row had left its target claim missing | [Scoped possession maintenance](#keep-foreign-possession-intact-during-room-replay) covers both record and component writes |
| Effective mount licence changes | The existing REL2 limit has a native authoring path through prepared character grants | [Revalidation](relationship-endpoints-and-transitions.md#revalidate-the-effective-role-and-licence-at-publication) must use settled inputs and explicit continuation policy |
| Mounted motion and release | Weak-hit absorption, retained tumbling launch and one accepted dismount have native fixture assertions | [Movement receipt](unified-movement-kernel.md#mounted-launch-and-release-already-retain-the-native-result) stays completed |

The control split, two-seat handoffs, one-step body motion, independent claim
release and REL3 transfer are existing progress. The new replay case does
not reopen those contracts. Nor does a ride imply that a rider's brain was
replaced: the shipped pilot road below keeps both brains.

## Current model

- **Who drives a body** is `ambition_characters::control::DrivingParticipant(PlayerSlot)`,
  set at the spawn/seat site and moved for a possession by one system,
  `control::project_driving_participant`. It is rollback-registered
  (`actor.driving_participant`). `control/authority.rs` owns the production
  possession redirect; construction supplies initial seat assignments.
- **AI policy** is `Brain`, a one-variant enum (`StateMachine(StateMachineCfg)`).
  There is no player variant, so no exhaustive match mixes "a human is driving"
  with wanderer arms. A driven body keeps its own policy for the whole
  possession; nothing is stashed or restored. Collapsing `Brain` into a struct is
  a separate decision, not taken.
- **Temporary control is a claim.** `ControlClaims` in
  `shared_tangle::temporary_control` holds one named `Option<SimId>` field per
  `ControlClaimant` (`Possession`, `Mount`). Domains file and drop claims through
  `file_claim` and `drop_claim`. There is no stored winner and no per-tick
  projection: a reader asks `ControlClaims::holds(..)` for the claim it cares
  about, so no projection can lag the claims. Precedence is the enum's order
  (possession outranks a ride). The claims are rollback state
  (`actor.control_claims`).
- **Named fields, not a collection:** two claimants exist, precedence is total,
  and a fixed struct clones without allocation or ordering ambiguity. A third
  claimant is a field and a match arm that the compiler makes you visit.
- **Release reveals the remaining claim.** `drop_claim` clears one field; the
  other stays. A dead mount ends the ride's claim; it does not make the body
  autonomous.
- `ActorControl` is a separate component so a brain swap cannot disturb the
  frame.

Rules learned from the claim arbiter:

- Release a claim where its fact ends, not only where the dramatic version of its
  ending is handled (an ordinary dismount releases the mount claim:
  `an_ordinary_dismount_releases_the_mount_claim`).
- The mount claim is the brain swap, not the ride. A carried body and a
  controlled body are different facts; a seated fighter keeps driving itself.
- `MountedBrainCache` still has no production constructor. It is a rider-side
  brain/action-set cache, distinct from the shipped pilot road. Thus the
  legacy rider brain-swap claim has no production producer at this source.
  Keep that capability's stated limit without calling ordinary riding absent.
- The [shipped mount customer](../queue.md#mount-rider-customer--a-shipped-rider-controls-a-shipped-mount)
  uses `commandeer_mounts` and `steer_mount_from_rider`. The participant stays
  on the rider; its accepted travel intent reaches the mount before native
  integration. The mount's own brain keeps ticking and resumes control after
  dismount. No mount-side brain cache is needed. `CommandedMove` retains its
  explicit travel authority while taking the rider's facing.

Witnesses: `a_mount_dying_under_a_possession_leaves_the_player_driving` and
`a_mount_dying_under_a_possession_survives_rewinds`
(`game/ambition_app/tests/carried_item_crosses_rooms.rs`), and the A4 acceptance
table in the frontier.

The [A4 production table](actor-monolith-work-frontier.md#a4-co-locate-accepted-control-and-body-execution)
already covers independent two-seat possession, rollback handoffs, actual
target removal, a mount dying under possession, and timed dismount followed
by one free body step. Preserve those assertions. The separate-room replay
composition below is still owed; a codec test or a global rewind cannot
substitute for it.

### Name collision

`ControlAuthority` exists in `ambition_match::prepared` and is a different fact:
which driver a seat binds (`LocalInput` versus `Brain`), decided at match
preparation. The custody arbiter is `ControlClaims`. Do not wire control custody
into seat binding.

## Hosted assignment is separate from construction provenance

**Planned, source `34b4ab0b7f4f`:**
[HP5](hosted-prediction-contract.md#hp5--separate-native-provenance-from-control-assignment)
finds that `SpawnRow.seat` captures the current driver once and selects the
home-body constructor. A possession changes native assignment without
changing the actor's recipe, and has no equivalent hosted update today.

Admit the assignment through this native owner at a dated cut; keep its
derived driver/view projections consistent. Prediction history names that
body/assignment segment, independently of connection input sequence.
The first handoff may suspend and re-anchor prediction. A transport marker
must not become another writer of possession/claim policy, and updating a
driver field must not reconstruct a possessed actor as a home avatar.

## Planned possession companion at a retained-source crossing

**Completed by [REL3](relationship-endpoints-and-transitions.md#rel3--prepare-a-transfer-cohort-and-native-relation-dispositions),
2026-11-24.** Keep this heading for incoming links. The inactive home now
follows its possessed target as a membership companion when another seat
retains the source. It is not a second driven arrival. Release places home
at the target's let-go point in the destination, at rest.

Receipt: `a_possessed_body_crossing_from_a_kept_room_takes_its_home_with_it`
in [the native transfer suite](../../../game/ambition_app/tests/carried_item_crosses_rooms.rs).
The solitary-crossing receipt also remains valid. No reverse custody edge
or new control identity is needed. The replay finding below concerns foreign
component writes during another room's simulation, not transfer membership.

## Keep foreign possession intact during room replay

**Landed 2026-12-01.** `possession.rs` defines `HiddenByRoomReplay`, a
query that deliberately sees `Disabled` bodies, and
`foreign_to_room_replay`. Under `RoomReplay`, a possession row whose home
or target is hidden belongs to another live room. Both
`release_possession_if_target_lost` and `project_driving_participant` skip
it: no claim drop, no neutral control, no driver or record write. Outside a
room replay nothing is foreign. A row whose endpoint is really gone (no
entity at all) still takes the removed-endpoint branch, and the replayed
room's own rows still acquire, release and lose endpoints. Custody
projection needed no change: it reads only visible bodies, so it writes
nothing to hidden ones.

A temporary probe (not kept) used the hosted fixture with the rooms apart.
Alice's seat possessed an actor of her hub room, with the trigger's writes
applied directly (record, `ActorControl`, `ControlClaims`), and Bob's
inputs arrived 3 frames late (8 rewinds over 60 frames). It read the row,
the target's driver and its possession claim after every update. Before
the fix, the first rewind left (row, driver) intact and the claim gone,
and it stayed gone for the other 57 frames, the review's case. After the
fix, all three were intact at every frame. Not run: native acquisition
through the trigger, collecting an item through the possessed actor, and a
replayed local release or target deletion. Actor 595 pass, as do 131
possession, host-rewind, two-player, carried-item, driving and mount app
tests.

The finding that opened the case follows.

**Source finding at `c903d99e8c2e`, 2026-11-29.** Room A can replay while room
B has an active possession. Choose B's possession before the historical tick
saved for A; keep that possession live when A rewinds. The two participants,
rooms and ordinary possessed actor are supported native composition. No
cross-room acquisition or crossing is needed.

[`replay_room_ticks`](../../../crates/ambition_hosted_world/src/room_rollback.rs)
installs a saved clock containing all possession rows. It hides foreign room
bodies with `Disabled`, then runs the native schedule. The
[possession chain](../../../crates/ambition_platformer2d_runtime/src/player_schedule.rs)
still runs `release_possession_if_target_lost` when any row is possessed,
followed by custody and driver projection.

The [loss cleanup](../../../crates/ambition_platformer2d_actor/src/control/possession.rs)
iterates every seat. Its ordinary presence query cannot see B's hidden home
and target, so it takes the removed-endpoint branch. `drop_claim` addresses
the actual hidden entity through commands: it removes the possession claim
and queues neutral control. The driver projector cannot see that target's
driver, so the actual `DrivingParticipant` can remain. At replay completion,
the host restores B's live possession resource row, but not those component
writes.

The next live tick's existing-possession branch does not file the claim
again. The target can still receive input, yet
[`body_collects_on_touch`](../../../crates/ambition_platformer2d_shared_tangle/src/markers.rs)
no longer qualifies this non-player actor through possession. Pickup readers
use that predicate. The persistent finding is the missing claim; ordinary
input may replace the temporary neutral frame on the next live tick.

### Scope the native transition before interpreting absence

Use the existing
[`RoomReplay::allows`](../../../crates/ambition_platformer2d_shared_tangle/src/lifecycle/room_writes.rs)
contract. Establish which possession rows the selected execution may change
before treating an endpoint's absence as removal. Apply that authority to
the whole transition: trigger, loss cleanup and driver projection, including
their record and entity writes. Keep custody projection consistent with the
settled local result.

Ownership must remain available when a selected-room target was actually
removed. A read-only membership query with deliberate visibility, or the
existing replay boundary's seat ownership, can supply that fact. Choose the
smallest representation at these owners. Do not infer ownership from the
same filtered presence query that caused the error.

Foreign rows remain unchanged during A's replay. Local acquisition, explicit
release and real endpoint-loss cleanup still replay. Preserve full-session
rollback and the rule against moving unrelated authored seat assignments.
Refiling every claim each tick would hide only one consequence. Restoring
more foreign components afterward would leave the unauthorized transition
in place. Neither is the correction. Do not expose foreign bodies to normal
simulation or refuse all replays while possession exists.

### Native proof and cost

Extend [the existing host-room fixture](../../../game/ambition_app/tests/a_guests_room_rewinds_on_the_host.rs):

1. Establish B's possession before A's saved tick. Deliver late input that
   actually replays A. Immediately inspect B's resource pair, driver, claim,
   control frame and custody, before another live tick can repair anything.
2. Advance a live tick and collect an item through B's possessed actor.
   Compare with the on-time arm. A surviving driver alone is insufficient.
3. Replay a local possession release and a real local target deletion.
   Each must return only its own seat. Keep the idle and acquired-after-save
   foreign controls so the fixture exposes the required history condition.
4. Preserve independent claim release in the existing claim tests. This does
   not require a new production customer for `MountedBrainCache`.

The executed branch model distinguishes hidden endpoints, actual removal
and restoration of foreign rows. It is not a Bevy or native replay test.
The correction can remain proportional to the existing participant table.
It requires no new all-body scan, relation graph or per-tick claim rebuild.

## Planned input continuation at a control handoff

The same source's [IN5 audit](participant-action-system.md#in5--withdraw-input-dependent-continuations-at-an-admitted-cut)
finds an input-dependent pending charge that can survive loss of its driver.
The home body starts charging, possession moves control, the player releases
fire on the target, and home retains the pending charge when control returns.
This is a source-derived sequence, not a new gameplay receipt.

The native charge owner must withdraw that pending charge without firing
when its accepted driving supply ends. Observe old ownership at this
relation's removal/replacement cut, or retain only the prior ownership the
charge owner needs; a later query of the new relation is insufficient.
Input capture/interruption reaches the same native owner through admitted
per-seat input under IN1/IN5. A masked neutral frame is not a release.

This is not a universal handoff cancellation. The existing
`releasing_a_seat_keeps_the_active_move_on_its_original_body` receipt requires
committed move playback to continue on its original body. Preserve that
control and autonomous fire. Prove pending-charge cancellation on departure,
before returning home, then a valid fresh press and replay. Do not put
projectile implementation into the authority projector or add another
control registry; expose/use the accepted transition at the existing owner.

## Where the writers are

| authority | crate / module | production writers |
|---|---|---|
| `DrivingParticipant` | `ambition_characters::control` | `ambition_platformer2d_actor::control::authority` redirects possession; construction supplies initial seats |
| `PossessionState` | `ambition_platformer2d_actor::control::possession` | `possession.rs`, `control/authority.rs`, host replay clock restore and session teardown |
| `ControlClaims` | `shared_tangle::temporary_control` | `file_claim` and `drop_claim`, called by the possession and mount domains |
| `ControlledSubject` | `shared_tangle::markers` | `possession.rs`, `session/teardown.rs` |

`session/teardown.rs` is a lifetime edge, not a second authority. A census of
"who writes this" cannot tell those apart by itself.

The native transition writers concentrate in the actor crate's `control/` module:
`control/authority.rs` and `control/possession.rs` are one domain with a module
path that says so. Possession eligibility stays optional ability policy.

Test-support modules must be gated (`#[cfg(any(test, feature = "test-support"))]`);
an ungated fixture that writes control state reads as production authority in a
census. A workspace check does not prove a crate builds alone: feature
unification hides a missing gate, so also build the single crate.

## Refused: an executable brain registry

> `Brain::Capability(BrainId)` + registered executable dispatch — that removes
> closed enum edges by adding a service locator.

An erased id plus a registry converts a compile error into a runtime lookup.
Questions such as "does every policy handle this?" become questions only a
running process can answer. No `Any`, no `TypeId`, no `BrainId`, no executable
registry, no service locator. The same prohibition shaped
`capability_lanes::CapabilityLanes`.

## Brain data stays in `ambition_characters`

The fighter and smash brain behavior lives in `ambition_combat/src/brain`. What
remains in `ambition_characters` is data (about a tenth of the crate's non-test
lines): `StateMachineCfg`'s variants and the snapshot vocabulary. It stays, for
two located reasons:

1. `impl SnapshotCursor for Brain` (`crates/ambition_characters/src/snapshot_impls.rs`).
   `SnapshotCursor` is declared in `ambition_platformer2d_core`, so by the orphan
   rule the impl can live only in that crate or in `ambition_characters`, and
   everything the encoder reads is pinned with it.
2. `BrainSnapshot.attack_kit: Vec<AttackCandidate>` by value. `ambition_combat`
   consumes that vocabulary, which is the correct dependency direction.

Three ways to move it were considered and refused:

- **A split encoder dispatching to a domain codec:** needs a runtime registry,
  refused above.
- **A dispatcher trait implemented in the GGRS crate:** blocked by the same
  orphan rule; a newtype would have to become the registered component.
- **Move `Brain` up with its encoder:** `ambition_mount` stores a `Brain` by
  value and does not depend on `ambition_combat`, so a mount system would link a
  combat crate. That fails the acceptance "a movement-only game's linked-crate
  count does not rise".

The pin is not debt: no schema bump, no new dependency, no call sites touched.
Reopen only if `ambition_mount` stops holding a `Brain` by value, or if
`SnapshotCursor` moves somewhere both `Brain` and a domain codec can see.

## New form customer: presentation and ability grants are not primary-player-only

Mary-O's `cosmic::toggle_cosmic_form` (2026-10-11) selects the body from
`ControlledSubject`, so a possessed/selected body can become cosmic. The
same module's `lend_the_jump_in_the_air`, `shorten_her_hit_stop`, and
`play_cosmic_music` filter their queries with `With<PrimaryPlayer>`.
The selectors do not mean the same thing. A non-primary controlled body can
therefore wear the cosmic catalog row without receiving its jump grant,
hitstop rule or musical claim. This is a direct customer for the existing
relativity rule, not evidence for another global active-player component.

**Target:** if a mechanic depends on the character's current form, derive its
body-local grants and combat policy from each eligible body wearing that
form. An input press targets the actor assigned to that participant; the
rest of the form does not depend on which seat is designated primary. A
music claim is keyed to the form's source/body occurrence and its live room,
through the existing priority music protocol. If only Mary-O is eligible,
the admission predicate is its catalog/ability, not an implicit seat number.
Do not make `ControlledSubject` the global answer for every game's action.

**Witness:** give the same cosmic form to the primary body and to a second
eligible, driven body; both get the jump, hitstop and visual semantics.
Then change a body out of the form, despawn it or move it to another live
room. Its contributions and room music claim retract without affecting the
other body's state. Verify the current single-player Mary-O behavior and
rollback. Poison: restore `With<PrimaryPlayer>` on a body-local form grant;
the second-body fixture must fail.

### Scripted movement cannot borrow combat recoil as a control lease

**Completed 2026-10-12.** The pipe ride owns `ControlHold::Transit` at the
existing control gate and `PoseHold::Transit` at the body step. It releases
only those claims. `TRANSIT_LOCK` and the pipe's writes to combat recoil
are deleted. Keep input/action holds separate from driving assignment,
pose ownership and actual recoil.

Receipt: `a_pipe_ride_leaves_a_recoil_and_another_holders_hold` preserves a
recoil acquired mid-ride and another pose holder. The recorded level-clock
case lets transit finish before death replay; `mary_o_it rollback_restore`
covers hold restoration. `run_pipe_transits` owns removal and releases both
transit claims. Two simultaneous pipe bodies remain outside that recorded
coverage. These are earlier native receipts, not fresh runs in this audit.
Do not restore the old recoil workaround or widen the public hold format
without a concrete second scripted customer.

## Acceptance

- `PossessionState` holds no brain state. Met.
- No exhaustive match has an arm for "a human is driving" beside arms for
  wanderers. Met: `Brain` has one variant, and `CharacterBrainTemplate`'s
  variants contain no player arm.
- A movement-only game's linked-crate count does not rise. Met, by not moving
  the brain data (see the decision above).
- Native rollback handoff and mounted-motion receipts retain the same authority
  within their tested scope. The foreign-room possession composition above
  still needs its native proof.

## Authority-first decomposition constraint

The [controlled-body plan](controlled-character-actor-kernel.md) and packet A4
separate proposing control from accepting a driving relation and from executing
body behavior. The accepted relation is the fact downstream interaction/combat
may consume; it is not a new owner of every ability's eligibility or cost.
Possession's current cycle with control can remain inside one coherent package.

Before extracting either side, enumerate all relation writers and release/reset
paths, then cover competing claims, two seats, mounted input, possession release,
actor removal and rollback. A broad context object carrying both authorities
would retain their coupling under a different name. Co-locating control-mode
transitions can be simpler than a claim registry with one actual mode customer.

Brain planners and remote agents propose bounded semantic intentions. Only the
same accepted-control/action road used by human input can apply them. Never give
a planner construction privileges or direct live-actor mutation to avoid normal
acceptance or scheduling.
