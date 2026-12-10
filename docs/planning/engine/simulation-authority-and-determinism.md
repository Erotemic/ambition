# Simulation authority and determinism

**Scope, reviewed 2026-11-29:** Deterministic mechanics remain the engine base
whether a game uses GGRS, level lockstep, local fixed stepping or
peer-authoritative replication. Stable identity, value capture and population
membership are separate contracts. The mutation/schema audits cover their
selected composition; the later [hosted room replay
receipts](island-rollback-and-compact-peer-input.md) establish their named
native cases. Neither proves every consumer under partial replay. See [ADR
0023](../../adr/0023-same-build-determinism.md), [ADR
0036](../../adr/0036-synchronization-is-an-optional-game-capability.md), [ADR
0037](../../adr/0037-causally-isolated-simulation-islands.md), and [architecture
reassessment](architecture-reassessment-and-composable-multiplayer.md).
**State:** OPEN. Rollback backend ownership and domain registration are
settled. Current work is peer-stable identity, owner-scoped lifetime, deterministic
composition and explicit phase/authority boundaries.

## Goal

A simulation result must be determined by explicit authoritative data and named
composition rules, not by:

- ECS/query iteration order choosing a winner;
- `Local<T>` or process-global memory carrying an authoritative future across a
  rewind;
- host-local lifecycle counters entering peer-stable mechanical identity;
- a rollback-registered component living on an entity that is not on the rollback
  timeline;
- mutable App/editor state being read directly during resimulation;
- two mutable representations independently answering the same mechanical
  question;
- scheduler topology acting as an undocumented conflict-resolution rule.

## Current authority model

An authoritative dynamic fact may need several independent guarantees. Do not
collapse them into one "rollback-safe" label.

### Rewind codec

The domain declares which component/resource state is snapshotted, restored,
entity-remapped and represented in checksum policy. The gameplay domain owns its
rollback declaration beside the types it understands.

The generic runtime collects backend-neutral declarations. The concrete GGRS
backend/session/schedule lives in `ambition_platformer2d_rollback_ggrs`. Do not
recreate a central concrete-type census in the runtime.

### Rollback participation

Registering a component type is not enough. The authoritative entity population
must also participate in the selected history's creation and destruction.
A value can have a codec and still be absent from the actual rewound population.
The converse also matters: enrollment alone does not retain a native value
needed after an entity is recreated. The [lift continuation
case](construction-and-reconstitution.md#native-continuation-after-destructive-restore)
separates these two obligations on the room snapshot road.

### Stable semantic identity

`SimId` is the stable semantic identity used for deterministic simulation objects.
`bevy_ggrs::RollbackId` is frame-history machinery, not gameplay identity.

Use semantic identity when reconstruction, relationships, deterministic selection
or peer comparison need to refer to the same logical object. Two live instances
of one room share authored `SimId`s, so a live occurrence is (`SimId`, live room)
(`LiveBodyId`; the GGRS carrier order and construction baselines key by the
pair; see [open-world residency](open-world-runtime-and-residency.md)). Do not mint canonical
identity from ECS entity order or an App-local activation count.

A type census cannot see a violation of this rule when the offending value is a
`String` field of a correctly registered component. For example, a perceived-actor
key built from `entity.index()` inside `PerceptionMemory` once put ECS allocation
order into the peer checksum and into target selection.
`the_peer_visible_surface_does_not_record_which_route_the_host_visited_first`
(`game/ambition_app/tests/shell_host_lifecycle.rs`) holds this rule; extend that
arm when the rule needs a new subject.

Local lifecycle identities such as `SessionScopeId`, `ContentEpoch` and shell/load
correlation ids remain useful for ownership/correlation. They are not substitutes
for peer-stable mechanical identity. The current cross-peer cleanup is tracked by
[ID-PEER in the queue](../queue.md#id-peer--remove-host-local-lineage-from-peer-stable-mechanical-identity---done-2026-10-03).

### Deterministic selection and composition

If multiple valid entities can affect one result, define the rule at the owner
boundary. Use a stable semantic key where selection needs one. When effects do not
commute, define precedence/composition explicitly instead of relying on query
iteration order.

Prefer one shared ordering helper for a domain over several call sites inventing
their own stable order.

### Lifetime ownership

The important lifetime hierarchy is:

```text
process/App
  -> gameplay session
       -> rollback timeline generation
            -> entity / operation
```

`ActiveRollbackAuthority` intentionally owns rollback owner, timeline generation,
contract and health together because they are one authority. A different gameplay
session may not inherit the previous session's rollback health or live mechanical
mirrors. A same-session timeline rebase must not erase evidence of a real desync.

Session-owned values that still live as App resources are candidates for ownership
consolidation, not automatic defects. The architecture census records the current
population and the reset/retirement mechanisms that compensate for App storage.

### Mechanical policy admission

Mutable editor/preferences state is not automatically deterministic input. Live
mechanical editor domains use a proposal -> admission -> publication boundary so
a rollback host can rebase/refuse before simulation sees the new authority.

Direct `UserSettings` reads have been removed from the simulation schedule. Values
that affect mechanics are projected into admitted policy, such as per-seat control
frame modes and `PlayerDamagePolicy`. Difficulty is
[ruled](../maintainer-decisions.md) (`Q127`): there is no generic one-dimensional
engine difficulty architecture. Difficulty is game policy expressed as presets;
participant handicaps and CPU brain levels are separate concepts, and
participant-specific assist/handicap state stays distinct from game/match policy.
The topic is deprioritised: preserve enough architecture not to be boxed in later,
and get the default game playing well first.

## Simulation clock and replay review

**Source:** `c903d99e8c2e3be689d4225fe466911cf995afa7`, reviewed
2026-11-29. This pass read implementation and test source, and ran small
Python arithmetic and branch models. It ran no native simulation, replay or
performance measurement. The models support the named source deductions;
the owner pages specify the native acceptance still required.

### Resolve the value that the next execution will consume

The remaining gaps cross three existing boundaries: the elapsed action
budget, the admitted input frame and the native continuation after restore.
Each already has an owner. Complete its handoff before adding another clock,
input scheduler or reconstruction framework.

| Boundary | Current gap | Bounded owner change |
| --- | --- | --- |
| Reaction budget to action consumers | Landed 2026-12-01: `advance_body_reactions` resolves the dilated proper interval. It had omitted `ClockDilation`, while move, pose and travel consumers applied it | [ACT2](body-action-execution.md#include-gameplay-dilation-in-the-reaction-budget): use the selected dilated proper interval in the pre-decay producer; keep unscaled hitstop and each consumer's existing integration factors |
| External acquisition to local replay history | Landed 2026-12-01: history is taken at the admitted cut, and a room replay samples nothing. The fixed autoplay sampler had run again inside the replay, and the live local history had been captured before that tick's sample | [IN1](participant-action-system.md#in1-follow-through--scoped-replay-and-local-sampling): retain the input at the existing admitted-seat cut and consume that retained frame during replay; acquire each new external sample once |
| Partial replay to an armed whole-session recording | Landed 2026-12-01: a room replay rewrites only its seats' columns. The recorder had replaced all seat columns although only one room's historical inputs were restored | [IN1](participant-action-system.md#in1-follow-through--scoped-replay-and-local-sampling): correct the replayed population and retain the other columns for that tick |
| Saved occurrence to native continuation | Landed 2026-12-01: `MechanismLift` is a canonical row. A recreated lift had its platform row and occurrence restored, but lacked the `MechanismLift` key used by its next retirement | [Construction](construction-and-reconstitution.md#native-continuation-after-destructive-restore): retain that native component value beside its domain declaration |

These are different consequences of incomplete handoffs. The clock producer
and consumer must use compatible units. Replay must consume the input that
was admitted at that cut, including its population. A restored occurrence
must have the native state needed for its next operation. A checksum, a type
registration or a successful forward run does not supply the missing fact.

The input cases also separate gameplay authority from observation authority.
Hiding room B protects its bodies from A's replay. It does not authorize a
global recorder to replace B's historical columns with its current live
input. The finding concerns the saved artifact; it does not show a foreign
body being simulated by that recorder.

### Preserve the efficient cases and completed work

Keep `BodyActionStep` as the derived result of the existing reaction owner.
Identity clock factors and the ordinary room fast case remain cheap. A
self-ending dilation module keeps its world/room countdown; do not make it
wait on the body clock it controls. This correction is needed at the current
60 Hz rate and does not select the [alternate-rate
campaign](simulation-tick-rate-compatibility.md).

Keep the recorder's disarmed path, the tick-addressed stream format and the
GGRS acquisition rule that samples only for a new frame. Use the existing
admitted-seat cut for live history and replay. Neither a replay flag alone
nor preserving only device latches repairs history captured before the
actual sample.

Keep room snapshots selective over carried rows. Immutable construction
data can still be required by native continuation after `spawn_empty`.
Retain that value or reconstruct it through a proven owner path before its
next read. Do not rerun constructors and duplicate their world side effects.
The [W2 GGRS receipt](reusable-authored-world-composition.md#implementation-slices)
remains valid for its tested backend and history.

The [CW2 pressure correction](causal-world-commit.md#completion-receipt-2026-11-21)
is also implemented: typed authority/admission, per-room credits and reserved
allocation settlement replaced eager overflow paths. The retirement owner
tests are recorded there. Remaining hosted retirement, replayed admission,
recipient occurrence and receipt-horizon limits stay explicit; the old
pressure diagnosis is not current implementation work.

### Bounded implementation order

**All three done 2026-12-04**, each with its native witness at its owner:
[ACT2](body-action-execution.md#include-gameplay-dilation-in-the-reaction-budget),
[IN1](participant-action-system.md#in1-follow-through--scoped-replay-and-local-sampling)
and the [lift](construction-and-reconstitution.md#native-continuation-after-destructive-restore).

1. Complete ACT2's producer clock, with a positive gameplay-dilation and
   recovery overlap through the native lowerer. Preserve pure hitstop and
   identity-clock controls.
2. Complete IN1's admitted history cut, then its scoped recording correction.
   Use the real hosted autoplay composition, a local and guest seat sharing
   the replayed room, and a second room whose input changes during the window.
3. Complete the lift's native value row. Capture, retire, restore and retire
   again, then repeat. Compare in-place restore and an untouched foreign room.

These are small owner corrections with native witnesses. Keep broader
ISL-1b module clocks, ISL-3 transfer membership, guest prediction and CW3/CW4
at their existing owners. This review adds no general scheduler or transport.

## Established architecture

These decisions are current foundations; do not reopen them without new evidence.

### Domain-owned rollback declarations

Each gameplay domain owns the registration of its rollback types. The host/backend
composes offers; it does not enumerate leaf gameplay types itself.

`central-rollback-does-not-enumerate-domains` in
`scripts/checks/check_absence_contracts.py` protects this boundary.

### Wire-format changes are explicit

Rollback schema names and encoded shapes are compatibility data. A source-file
move is not a reason to rename a stable schema entry. A real shape/name change must
update the declared wire-format baseline intentionally.

Use the repository's rollback baseline/checks; do not copy their counts into this
page.

**Settled (`Q122`, schema 303): the schema fingerprint hashes mechanical facts,
not prose.** `schema_dump()` keeps each row's human-readable `detail` for readers
and for the recorded baseline. `compute_schema_fingerprint` hashes
`mechanical_dump()` instead, which replaces each `detail` with its mechanism
token (`rollback_kind::mechanism_of`). A `(kind, detail)` pair that is one of the
declared roads (`rollback_kind::spelling::ALL`) gets that road's token, so moving
a row to another road (for example, entity set remapping instead of entity
handle remapping) changes peer identity. A `detail` that its caller wrote (a
custom checksum's description, a derived row's reason) gets the token
`described`, so rewording it does not. Excluding `detail` wholesale was refuted
for this reason: within one kind, the road is a mechanical fact.

### Explicit simulation phases

The GGRS simulation schedule has named Ambition phases and currently uses a
single-threaded executor. This is a measured implementation choice, not a
requirement that deterministic simulation must always be single-threaded.

Ordering edges are meaningful only when the referenced set has real members in
the composition. `scripts/checks/check_set_pins_have_engine_members.py` detects engine
pins to empty engine sets.

### Session-owned rollback authority

Rollback contract/health is scoped to the gameplay session. Session activation and
retirement establish/clear the session mirrors together rather than relying on
ad-hoc cleanup in each consumer.

Do not replace owner-scoped lifetime with a growing list of "clear on quit"
systems.

## Current work

### S5 — phase and ownership decomposition

Split high-authority systems only when the split creates a real semantic owner or
phase. Useful evidence includes:

- independent authoritative domains being read/written;
- correctness-sensitive ordering;
- broad queries that cross ownership boundaries;
- rollback participation differences;
- mutation mixed into proposal/decision logic;
- duplicate derivations of one authority.

A `SystemParam` or `QueryData` is useful when it names one concept. Hiding many
unrelated resources behind one parameter is not decomposition.

The A4 control/body packet (done 2026-10-09) was one concrete customer; use
the actual Bevy schedule realization rather than retired abstract set names. See
[the A4 receipt](../queue.md#a4--separate-control-authority-from-body-execution-on-the-real-schedule---done-2026-10-09).

#### The in-tick boundary of a rewind-cleared message (done 2026-12-10)

The boundary: a message channel registered `clear_message_on_rollback` (and
`RunAuthoredCommand`, which the authored-command runner drains) is not in the
snapshot, so its message is read in the sim tick that wrote it or never. A
writer that runs after its reader leaves the message for the next tick; the
first run reads it there and a resimulation of that tick never does. The heal
(2026-09) and the thrown item's hit (2026-11) desynced the GGRS sync test this
way, each found by a census long after it was written.

The contract is kept by construction, not by review
(`ambition_replay_messages::InTickWindow`,
`ambition_platformer2d_shared_tangle::in_tick_messages`):

- The registrar marks each such channel's next message id at the head of the
  sim tick (before `CoreSimulation`) and at its tail (after
  `FeatureViewSync`).
- A reader inside the tick (`ReplayMessageReader`, the authored-command runner)
  is never handed a message written inside an earlier tick: it is dropped, as
  the rewind would drop it, so a run reads what its resimulation reads. A
  message written between ticks (a test, an injector) is handed over, and a
  read between ticks (presentation) is not checked.
- A reader that ran in the tick before knows such a message was written after
  it: it is counted (`InTickWindow::late`) and logged, and
  `AMBITION_STRICT_IN_TICK=1` panics. A reader that did not run (gated, or
  skipped by `a_message_waits` on an empty channel) cannot tell, and drops it
  quietly. `AMBITION_STRICT_IN_TICK=report` also marks every phase boundary,
  places each reader, and prints each breach with its reader, the phase its
  writer ran after, and the test (`IN_TICK_BREACH ...`).

The census in report mode over about 700 app tests (the sync, rewind,
boss, fight, save, intro, smash and traversal filters) found four breaches,
each corrected in the schedule:

| Reader | Late writer | Correction |
| --- | --- | --- |
| `observe_brain_action_counter` (after `WorldPrep`) | a move's timed event, a parry answer, a held gun's shot (combat) | the counter runs at the tick's tail |
| `queue_boss_special_casts` (gated on a boss existing) | none: on its first run it read the tick before's actions | dropped by construction |
| `apply_feature_hit_events`, `stage_player_victim_hit_events` (`CombatSet::Resolve`/`Settle`) | Mary-O's `apply_contact_harm` in `GameplayEffects` | it runs in `CombatSet::Materialize`; the hit lands on the same tick, and the tick a star ends still flattens nothing |
| `apply_flag_effects` (`GameplayEffects`) | `emit_intro_flag_chains`, after `GameplayEffects` by design | it runs before; its save-changed gate keeps one link a tick, applied on the same tick as before |

The Q136 witness of a flag requested after its consumer, which pinned the
desync, now asserts the clean outcome: the timeline stays in sync and the
late request reaches nothing. Limits: the census covers the filtered set, not
all of `app_it`; a channel's breach outside it is logged when it happens, and
counted only when its reader ran the tick before.

**The same contract in a private room replay (2026-12-10).** A room replay
runs the sim schedule several times on private message streams
(`isolate_messages_for_replay`). The window's marks and the readers' checks
were skipped while a replay held the channel, so a replayed tick handed a
late message to the next replayed tick, which the live tick had dropped: a
replay and its live run read different messages. Now
`isolate_messages_for_replay` sets the live window aside with the live
stream and starts the replay on a window of its own, and each reader keeps a
replay mark beside its live one, begun with each replay. A replayed tick
drops what the live tick dropped. The live window, the live reader's place
and a message waiting between ticks come back untouched, and the replay's
breaches are added to the live count.
Witness: `a_live_run_its_rewind_and_a_private_replay_read_the_same_messages`
(`ambition_replay_messages`) runs four ticks with a writer after its readers
(a reader and a drainer) live, after a whole-session rewind, and in a
private replay, and requires the same reads from all three, then resumes the
live stream.

The room-replay filters (two peers, two live rooms, the seam, carried and
respawned items across rooms, input-stream replay, retraction) in report
mode found one more breach: `lower_held_portal_pairs` (the boss-conduct and
technique held pair) read `PortalBodyTransited`, which the portal transit
writes later in the tick, so a pair that closes on use never closed.
`count_held_pair_crossings`, which already runs in `PortalSet::Transited`,
closes it now, in the tick of the use. The run's one failure,
`two_peers_agree_in_the_rooms_that_carry_the_float_rows`, is a GGRS
sync-test mismatch on frame 1 in `PendingLifecycleCommit`, the travel
work's lifecycle commit row; it is not a message row and is left to its
owner.

### S6 — move session-owned state toward session ownership

The census identifies App-stored resources whose semantic lifetime is a gameplay
session or content generation. Existing reset systems and owner stamps often make
that correct today, but each reset-only mirror is a candidate for a stronger
storage owner.

A10 has established the live/candidate session shape, and `Q132` rules that there
is one canonical live `SessionRoot`; a prepared candidate has a distinct identity.
Consolidation C03 carries this migration. For every candidate value:

1. name its semantic lifetime;
2. name whether it must exist before `SessionRoot` construction;
3. preserve rollback registration/restore semantics;
4. choose `SessionRoot` component ownership, a session-keyed coordinator, or a
   genuine App resource based on those facts;
5. remove reset/synchronization machinery only after the new owner makes it
   redundant.

Do not move state merely to reduce a resource count.

### S7 — canonical checksum coverage

Rollback registration and session checksum coverage are different properties.
The rollback baseline contains rows intentionally cloned/restored for localization
that are not themselves encoded into the session checksum. Some are legitimate
because another canonical projection represents the same fact; some may be dead
or diagnostic-only state; a mechanically relevant value with no peer-comparison
projection needs review.

Do not preserve a copied count of these rows here. Recompute the population with
`python3 scripts/measure/measure_unchecksummed_rollback_rows.py` (it reads
`game/ambition_app/tests/rollback_schema_baseline.txt`). This page owns the
argument; the script owns the cardinalities. Classify each row by:

1. production readers;
2. whether it can affect future mechanical behavior;
3. which canonical projection/checksum represents it, if any;
4. whether the state is reachable in production.

A green float-finiteness or codec test does not prove that every restored value is
peer-compared.

**How the census works.** It selects on `RollbackEntryKind` (`carries_state()`,
`feeds_peer_checksum()`), not on kind strings or on the `detail` text: a filter on
the text once hid most of the population, because the unhashed rows carried a
reassuring sentence. The census splits the population by whether a row has a
desync-localization probe, and triages readers: an unfiltered per-tick query or
`Res`/`ResMut` read; presence only, through a query filter; gated or point reads;
no production reader. Markers are read through `With`/`Without`/`Has`, and
resources through `Res<T>`, so a borrow-only scan reports both as unread. Known
answer controls pin both patterns. Types defined outside the repository
(`Name`, `Transform`) are listed in `EXTERNAL_TYPES` with their floats stated.
The population floor is a member diff against the baseline, not a count.

**Probe strength is a runtime fact.** `RollbackChecksumProbes` owns it:
`ProbeStrength` is `Value`, `Complete` (zero-sized types) or `Presence`, and
`presence_only_type_names()` lists the weak half.
`every_presence_only_probe_is_named_with_its_reason`
(`game/ambition_app/tests/rollback_exit_oracle.rs`) asserts each presence-only
probe has a recorded reason. A registration's justification that lives in that
allowlist, in a different crate, is the same one-owner question as `Q122`.
`RollbackChecksumProbes::strengthen_with::<T>(projection)` upgrades a probe to a
value probe without touching the registration, the schema or the GGRS aggregate.

**A component whose presence is read by a query filter is authoritative even
when its value is derived.** "Derived" says how a value is computed; rollback
cares whether anything reads it before its writer runs again. For example,
`Dormant` (`actor.dormant`) is recomputed every tick, but `Without<Dormant>`
filters production queries, so it must stay registered.
`scripts/checks/check_presence_filtered_state_is_rollback_registered.py` measures the
inverse: a presence-filtered component with no rollback row at all.

`PlayerSlot` (`actor.player_slot`) is an open question: it is `component-clone`,
and no canonical projection of the per-body slot was found. Seating is
peer-agreed through `ActiveMatch::peer_stable_checksum`, which hashes the seat
count; whether that constrains per-body slot assignment is not measured.

#### The sharp rows

The rows that matter most satisfy three conditions at once: no value projection,
read by an unfiltered per-tick query, and a float-bearing field. A float drifts by
rounding rather than by a logic error, the drift compounds, the reader sees it on
the next frame, and no checksum two peers compare can see it. `sharp_rows` in the
census script computes this intersection and raises rather than returning an empty
list; `test_the_sharpest_list_is_an_intersection_and_excludes_each_operand_alone`
and `test_an_unresolved_type_is_not_promoted_into_the_sharpest_list` pin it.

The list is a ranking, not a defect list. The discriminator is whether anything
mutates the value after spawn: a value nobody writes cannot diverge between two
peers who authored it from the same content. Read the write set, not the row
name. The rows that are mutably borrowed in production are:

`actor.animation_facts`, `actor.render_size`, `boss.death_animation`,
`entity.transform` (republished every frame), `feature.hazard`,
`item.ground_item`, `player.blink_camera_state`, `portal.emission`,
`portal.placed`, `portal.shot`. (`portal.gun_pickup` left on 2026-11-11: the
portal gun lies in the world as an ordinary `item.ground_item`. The census
re-run that day printed 22 rows; `actor.life_ledger`, new the same day, is
not classified here yet.)

The remaining sharp rows (`actor.interaction`, `actor.spawn_baseline`,
`actor.sprite_offset`, `actor.sprite_posed_body`, `boss.capability`,
`boss.config`, `boss.overrides`, `combat.tuning`, `encounter.camera_zoom`,
`lifecycle.room_visual`, `mount.authored_size`, `mount.mass`, `mount.mountable`)
have no mutable borrow in production. That is "no mutable borrow", not "never
written": a `&mut` census cannot see replacement by re-insertion.
`RollbackRestoreAudit` answers that at runtime; no static scan can.

**Two-host arm.** `two_local_histories_agree_about_the_sharp_unchecksummed_rows`
(`game/ambition_app/tests/shell_host_lifecycle.rs`) asserts that each of these
ten rows does not feed the peer checksum, then compares their probe census
between a host that reached the shipped Ambition route first and one that reached
it third, at every tick of the window, in five rooms. All ten carry state and
agree. ⛔ Until 2026-10-03 that census was a carrier count: all of them were
registered with a presence probe, whose census returns `xor: 0`, so the arm
compared how many carriers each row had and never a value. The arm now gives
each a value probe first (`strengthen_the_sharp_rows` in
`game/ambition_app/tests/common/mod.rs`: the hash of the value's `Debug` text,
which prints each float as the shortest text that reads back to the same bits),
and the values agree too. A poison showed the difference: a `Transform` changed on
one side was invisible to the presence census and is named by the value census. The set is pinned by equality, so a row that loses its carriers fails. The
arm prints the per-room split:

| room | sharp rows it carries |
|---|---|
| `<authored>` (what pressing launch reaches) | `actor.animation_facts`, `actor.render_size`, `entity.transform`, `item.ground_item`, `player.blink_camera_state` |
| `portal_lab` (driven into the authored aperture) | `actor.animation_facts`, `actor.render_size`, `entity.transform`, `player.blink_camera_state`, `portal.emission`, `portal.placed` |
| `basement_hazards` | `actor.animation_facts`, `actor.render_size`, `entity.transform`, `feature.hazard`, `player.blink_camera_state` |
| `portal_bridge` (driven, with the gun) | `actor.animation_facts`, `actor.render_size`, `entity.transform`, `item.ground_item`, `player.blink_camera_state`, `portal.placed`, `portal.shot` |
| `basement_boss` | `actor.animation_facts`, `actor.render_size`, `boss.death_animation`, `entity.transform`, `player.blink_camera_state` |

`item.ground_item`, `portal.emission` and `boss.death_animation` have one carrier
room each. `boss.death_animation` is inserted at spawn and stays constant until a
boss dies, so the arm compares its presence, not a varying float; a real boss
death is still the stronger observation. To find where a row can be observed, read
the code that inserts the component, not the event its field is named for.

Two Apps with different local histories are still not two peers: no transport, no
input exchange, no interleaving, no rebase. The arm decides whether a row's value
depends on where the host has been, and nothing more.

**Local restore versus peer agreement.** `item.ground_item` and
`actor.animation_facts` also reproduce under local resimulation
(`game/ambition_app/tests/does_a_presence_probed_row_move_when_its_value_does.rs`,
using `strengthen_with` and
`RollbackRestoreAudit::distinct_censuses_across_compared_frames_of::<T>()`). That
clears a local restore defect, not the S7 question.

**Two-peer arm (the timeline half).** `game/ambition_app/tests/two_peers.rs` runs
two Apps in one process, each with a GGRS P2P session (`start_peer_session`) over
an in-memory link that delivers three updates late, so each peer predicts the
other's input and rolls back. Alice drives slot 0 on one peer and Bob slot 1 on
the other, in `switch_lab`, until both confirm frame 240. Each peer records every
probed row's peer census at each saved frame, with the float rows given value
probes (`strengthen_the_float_rows`: 22 of the census's 23; `lifecycle.room_visual`
is a unit marker). Measured 2026-10-03: at every confirmed frame both peers agree
on every row, and GGRS reports no desync. Eight float rows carry state there
(`actor.animation_facts`, `combat.tuning`, `actor.render_size`,
`actor.sprite_offset`, `actor.spawn_baseline`, `player.blink_camera_state`,
`actor.sprite_posed_body`, `entity.transform`), pinned by equality.
`two_peers_agree_in_the_rooms_that_carry_the_float_rows` walks seven more rooms
(`blink_run`, `portal_lab`, `basement_hazards`, `portal_bridge` with the gun
fired, `basement_boss`, `pirate_sky_lookout` with its shark, `goblin_encounter`),
and the peers agree in each. Together the walks carry 21 of the 22 rows. The
22nd, `mount.authored_size` (`MountedSize`), has no production writer, so no
room carries it; the arm pins that. Poisons: a position change on one
peer is a GGRS desync that reaches `session_health`; a value outside the peer
checksum changed on one peer is no desync, and only the census names it.

**Motion floor.** A window where the value never moves proves nothing: a census
that takes one value across the window agrees with itself for free. An attack
input left every `BodyAnimFacts` field at `0.000`; only landings moved it. Measure
which input moves a value; do not choose the window from the field name. Every arm
here asserts a floor on distinct censuses across the compared frames, not only on
`resimulations > 0`.

Spend the per-row instrument (`measure::<T>` plus the floors in
`the_reading_is_about_the_subject`) when a row is suspected, not to walk the list.

### S8 — hashed entries written from a schedule that never rewinds

**Closed for `AmbitionGameSave`.** The save mirrors (`persist_inventory_to_save`,
`persist_occurrence_horizon_to_save`, `persist_minted_item_horizon_to_save`) run in
the simulation schedule, and the dialogue visit count is
`count_the_dialogue_visit_when_a_conversation_opens`, also in the schedule. The
save was not unhashed: most systems that write it are simulation systems, and
removing it from the checksum would stop comparing them.

Three arms hold this:

| arm | asserts |
|---|---|
| `no_registered_type_is_written_outside_the_rewinding_schedule` | the set of registered types written outside the rewinding schedule is empty |
| `no_hashed_entry_disagrees_with_its_replay_when_the_bag_moves` | the diverging set is empty, with a floor on the projection varying |
| `the_saves_hashed_snapshot_tracks_the_frames_it_is_compared_at` | the save's projection takes at least 50 distinct censuses across the compared frames |

The floor is 50, not `> 1`, because the defect state was a pinned projection that
still took one or two values. An empty divergence set from a pinned projection is
a constant function: every equality arm passes when the projection stops
responding to the state it covers. So un-pinning is asserted beside emptiness.

A hashed entry written outside the rewinding schedule is a defect only if all
three hold: it is hashed (`feeds_peer_checksum()`), its writer is outside the
rewinding schedule, and its value actually differs at a frame compared twice.
A latch that is put back before it is taken meets the first two and does not
desync.

**Closed: `CustodyBaseline` and `OccurrenceBaseline`.** Both desynced when
the restore chain wrote them from `Update` over a live timeline. Since
2026-10-03 the chain runs in the simulation schedule
(BODY-BORN-ON-THE-TIMELINE in [`queue.md`](../queue.md)), so its writes are
part of the tick that makes them. Witnessed by
`a_startup_load_is_applied_on_the_timeline_and_resimulates_identically`
(`game/ambition_app/tests/a_bag_changed_mid_window_reaches_the_save.rs`): both
halves seeded, the session live before the save is applied, 240 sync-test
frames healthy. In the same file,
`a_mid_session_load_does_not_reach_back_across_the_rewind` shows a mid-session
load's ledger write landing, with every replay of a tick agreeing. The ignored
probe `probe_what_a_mid_session_load_writes_outside_the_rewinding_schedule` has
not been re-read since the move. Earlier "clean" readings ran with empty
baselines; seed both halves. Q129 (decided 2026-10-03): shared durable world
state belongs in the peer contract, compared by its canonical semantic form
rather than the save file's bytes.

The probe and the GGRS aggregate for a `rollback_resource_clone_checksum` entry
are installed from the same `checksum` argument in
`install_resource_clone_checksum`
(`ambition_platformer2d_rollback_ggrs/src/registration.rs`), so the probe's value
is the aggregate's value. The two systems are unordered within `SaveWorld`; that
is immaterial while nothing in `SaveWorld` writes the save.

The "outside the rewinding schedule" measurement sees only registered types whose
probe can see a value change. Unregistered state written from `Update` is
invisible to it. `scripts/checks/check_rollback_mutators_run_in_sim.py` lists the
acknowledged offenders.

### Host-to-host determinism witness

An older two-host measurement found a duel that agreed for hundreds of ticks and
then diverged while each host stayed repeatable on its own. It does not establish
that current HEAD still diverges.

Before drawing architecture conclusions, reproduce on current HEAD on both hosts
and capture the **first divergent authoritative state**, keyed by stable identity.
Do not reason backward from final bout statistics. If the current build no longer
reproduces, record closure rather than preserving the old investigation as a
current defect.

## Extension-state coverage

Dynamically declared extension state uses the same rules. Registry metadata alone
is not rollback participation. Module scratch heaps, statics, RNG cursors and
coroutine state may not remember authoritative futures outside the declared
state/execution contract.

Use [`extension-state-and-execution.md`](extension-state-and-execution.md) and
[`extension-domain-contracts.md`](extension-domain-contracts.md) for extension
read/write/request semantics. Extensions do not get a second rollback backend or a
weaker identity/lifetime model.

## State projection rule

Read models are allowed and encouraged. They must be one-way projections from
one authority.

If a projected component/resource contains fields that another system mutates as
independent authority, either split the representation or move that authority.
Do not rebuild a projection by saving and restoring selected fields around the
rebuild.

## Test and measurement topology

Use the smallest host that still contains the property being asserted.

| Property | Required proof shape |
|---|---|
| deterministic simulation | real headless `GgrsSchedule` / sync-test session |
| runtime-created rollback population | scenario that creates the population before rewind |
| cross-session isolation | shell/app host that creates, retires and creates real sessions |
| editor/mechanical admission | production ordering before rollback advance plus ownership arms |
| physical input/rebinding | real input/session host |
| rendered/raster behavior | rendered hardware measurement |
| durable persistence | fresh-process reconstruction |
| capability composition | explicit supported profile/feature matrix |
| peer-stable identity | two Apps/peers with intentionally different local history |

A helper that manually installs the resource/system under test cannot prove that
the production composition installs or orders it correctly.

## Static guards

These guards are discovery/structural checks, not substitutes for runtime proof:

- `scripts/checks/check_rollback_mutators_run_in_sim.py` — catches known rollback-state
  mutation registered outside the rewinding schedule;
- `scripts/checks/check_set_pins_have_engine_members.py` — catches engine ordering pins
  to empty engine sets;
- `scripts/checks/check_absence_contracts.py` — includes the domain-ownership and wire
  compatibility absence contracts.

When a static census has an unattributed/unknown bucket, it can establish a floor,
not prove zero.

## Acceptance

- adding a rewindable domain type changes its domain declaration, not a central
  gameplay-type census (landed 2026-12-08: `DomainDeclaration` states a
  domain's rows, session resets and absences, restore pins and leave steps;
  the runtime's list names domains, not their types);
- representative dynamic authoritative families survive rewind/recreation with
  correct semantic identity;
- no known future-affecting state depends on non-rewinding scratch/process memory;
- deterministic selection does not depend on raw ECS iteration order;
- host-local lifetime counters do not determine peer-stable mechanical identity;
- one gameplay session cannot consume another session's rollback health or live
  mirrors;
- same-session rebases preserve real desync evidence;
- simulation systems have named authority/phase contracts rather than parameter
  packing disguising unrelated ownership;
- restored mechanically relevant values have an explicit peer-comparison story.

## Non-goals

- another custom rollback/snapshot engine;
- pushing `bevy_ggrs` into every leaf domain;
- a universal raw-spawn wrapper;
- exhaustive pairwise `.before()`/`.after()` edges instead of semantic phases;
- scheduler parallelism as an architecture objective without new measurement;
- moving state merely to reduce crate/resource/system counts;
- source-text policy where a type/API/runtime witness can make the invariant
  structural.
