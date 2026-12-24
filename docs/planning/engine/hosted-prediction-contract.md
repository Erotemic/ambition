# Hosted prediction: native state, time and authority

**State:** PARTLY IMPLEMENTED. Slices of HP1–HP5 landed 2026-12-04 to
2026-12-15; each section holds its receipts and its open items. Source audit
2026-11-22. Audited runtime source:
`34b4ab0b7f4f5a950a52e6031423e76b5e75f6ac`; planning base:
`95e3d8dc2a7a`.
The audit's counterexamples follow that source and ran no build, witness or
measurement.

**Execution:** bounded follow-up under
[NET-AUTHORITY-EXPERIMENT](../queue.md#net-authority-experiment--compare-hosted-world-replication-with-ggrs).
The [experiment](hosted-world-networking-experiment.md) keeps its completed
measurements. [ISL-3](island-rollback-and-compact-peer-input.md#isl-3-refinement--history-membership-and-scoped-transfer-cuts)
owns transfers between host room histories.
[CW1-CW4](causal-world-commit.md) owns committed world operations.
This page owns the guest's supported prediction and correction contract.
Smash keeps its current single-domain GGRS composition.

## Decision

A guest predicts a declared native unit from an authoritative continuation
at a real simulation cut. That unit uses the ordinary gameplay kernels.
External observations and forecasts supply only the dependencies the
supported unit needs. Executing that branch gives the guest no authority
to settle committed-world operations.

A continuation is the native state needed to resume the selected mechanics.
Position, velocity and facing are one projection of that state. Equal
projections can have different legal next actions. A room snapshot of the
guest supplies retained speculative history; it does not turn that history
into the host's continuation.

The first implementation uses a bounded native composition, ordinary typed
values and existing Bevy ownership seams. “Prediction unit” names its
contract; it does not require a new registry, an authored language or an
automatic ECS dependency graph. Expand support through native customers.

The profile declares both its corrected continuation and the gameplay owners
permitted to influence its speculative advancement. Each influence comes
from that continuation or an admitted external-input/forecast policy.
Other gameplay producers that could influence it must be absent from the
supported composition or remain passive. Unrelated presentation can continue.
The first profile can enforce this through room/composition eligibility and
the existing observation fallback; it does not require a general scheduler.
Importing a richer checkpoint alone does not establish a supported forward
simulation while the rest of the guest room advances without that contract.

## What the existing witness establishes

[`a_guest_predicts_its_own_body.rs`](../../../game/ambition_app/tests/a_guest_predicts_its_own_body.rs)
checks local turn response, five motion floats, correction counts and final
motion after a constant-delay link drains. It proves useful run/jump and
remote-strike cases. It does not compare combat permission, charges, motion
continuation, environment phase or population/assignment changes. Its loop
runs one fixed step per App update.

Earlier projectile, effect and late-join measurements in the experiment used
a prototype guest. The production own-body receipt explicitly leaves its
shot-signature claim unwitnessed. Preserve both scopes; do not reinterpret
their receipts as general production prediction support.

| Current boundary | Source evidence |
| --- | --- |
| Observation used as correction | [`BodyRow`](../../../crates/ambition_hosted_world/src/body_row.rs) has five motion floats. [Reconciliation](../../../crates/ambition_hosted_world/src/prediction.rs) compares those floats, restores the guest's post-tick save, then overlays received motion and current HP |
| Whole gameplay stays awake | [Hosted plugin and guest gate](../../../crates/ambition_hosted_world/src/lib.rs) keep ordinary simulation running for `PredictsOwnBody`; other bodies advance locally between rows |
| Native time can be relabeled | `predict_own_tick` writes `SimTick = wanted - 1` before saving the existing native state under that new label |
| Tick used as publication identity | Until 2026-12-14 `reconcile_own_body` rejected a row dated `<= compared_through`, although a host rewind can revise state at the same `SimTick`. Since then a publication is admitted by its revision (`BodyContinuation::revision`) |
| Received data resides on restored entities | [Room restore](../../../crates/ambition_platformer2d_runtime/src/rollback/room_snapshot.rs) can recreate native entities. [`replay_room`](../../../crates/ambition_hosted_world/src/room_rollback.rs) ignores its remapping report, then correction queries live `BodyRow` components |
| Construction uses current driver | `write_spawn_rows` captures `DrivingParticipant` once; `build_spawned_bodies` uses that seat to choose the home-body constructor |
| Environment starts from local construction | [`MovingPlatformSet`](../../../crates/ambition_platformer2d_world/src/collision.rs) owns platform continuation on the room root. None of the seven production replicated row types imports it |

## The four kinds of data a guest needs

| Meaning | Contract |
| --- | --- |
| Presentation observation | Enough to display an authoritative observation. It may be interpolated; it does not by itself authorize native simulation |
| Native continuation | Canonical state, capability presence and references sufficient to resume the declared prediction unit at its admitted cut |
| External input or forecast | A dependency the unit reads without owning its authoritative transition. Retained inputs keep their cut during replay; unreceived future inputs have a declared forecast |
| Committed outcome | A world owner's accepted result/revision. It enters dependent guest simulation at a retained cut; guest speculation cannot manufacture it |

The same native capability can supply more than one of these values.
Keep their meaning explicit without copying its transition law into networking.
A sleeping guest can consume observations without installing a predictor.
A predicting guest need not simulate every visible autonomous actor.

## HP1 — separate speculative execution from world authority

The source has a concrete authority gap. The
[visible hosted guest](../../../game/ambition_app/src/app/hosted_launch.rs)
uses `Fixed60Hz`. Only the Host branch installs the live confirmation
publisher. `PredictsOwnBody` keeps gameplay and `GameplayEffects` awake.

[World-value admission](../../../crates/ambition_platformer2d_runtime/src/world_values.rs)
holds a room's request because `SimulationIslands` is enabled. Its
`apply_confirmed_writes` then treats an absent `ConfirmedFrameBoundary`
as confirmed and applies that value to the guest's local committed-world
model. The temporary boundary inside replay does not cover forward execution.
The retractor removes pending requests, not already settled values.

This audit establishes local independent settlement on the guest. It does
not establish a write to the server or an on-disk save failure. The absent
boundary rule remains valid for an authoritative offline fixed host.

### Bounded change

The hosted composition must select two independent permissions: which
native work may run speculatively, and which world owners may commit.
Keep domain admission under its existing owner; do not scatter
`if HostedGuest` tests through gameplay systems.

For the current input-driven customer, the host receives input, executes
native gameplay and settles its world operation. The guest may retain a
provisional request/observation where its supported mechanics need it,
but cannot report a host-accepted result from a local write. A received
`HostTick` is neither source finality nor world-domain acceptance.

Do not also send each derived world request merely because the guest
predicted it: the host already executes the input that produces it.
A future direct client-command path needs its own accepted-request contract.
Import authoritative decisions through the existing domain/result seams,
with the retained read cut required by CW3 when prediction consumes them.

Local suppression or waiting for authority is not host admission or host
rejection. It must not fabricate a terminal refusal that sends an authored
callback down a different branch. The first slice can suspend that dependent
prediction until an admitted result is available; state that limited
support explicitly rather than reporting an unanswered request as false.
Retain the existing occurrence/ticket identity while waiting, and define its
disposition when prediction is canceled or re-anchored. Do not accumulate
held requests indefinitely or issue a fresh one on every speculative tick.

Begin with the existing world-value owner. Extend this permission boundary
to another committed owner only when a supported prediction customer uses
it. Cosmetic prediction can retain its own policy; suppressing duplicate
presentation during replay does not establish world authority.

### Proof and removal

Reuse `ISLAND_SOURCE` from
[`scripted_world_values.rs`](../../../game/ambition_app/tests/scripted_world_values.rs).
Its native status callback submits `add_world_count` after crossing an x
coordinate. Compose it in the own-body guest fixture, correct the predicted
crossing away, and inspect the count, reply and change mailbox. A confirmed
host crossing settles once; the authoritative offline fixed host remains
the control allowed to settle locally.

Remove the assumption that waking native gameplay makes the guest a world
committer. Do not change every offline host to an artificial unconfirmed
mode, or use the latest received tick as a substitute for an authority policy.

### First slice landed (2026-12-04)

The composition now selects which App settles the shared world, separately
from which native work runs. The selection is `WorldCommitAuthority`
(shared lifecycle, beside `SimulationIslands`): `Local` by default, and
`Remote` on a hosted guest, whether sleeping or predicting.
`HostedWorldPlugin` chooses it by role. The world-value owner reads it
where it settles (`apply_confirmed_writes`). On a `Remote` App, a held write
is never applied, and an absent confirmed boundary is no longer read as
confirmation. The write is kept while a correction of its room can take it
back (`ROOM_REWIND_HORIZON_TICKS`, under the existing 64-write cap). After
that it is forgotten.

Its writer keeps the `Admitted` reply (`world_value_held`) until the host's
decision arrives (second slice, below). The offline
host and the hosted host stay `Local`, and their settlement is unchanged.

Proof: `a_predicting_guest_settles_no_world_write_its_script_asks_for` in
`a_guest_predicts_its_own_body.rs` composes `ISLAND_SOURCE`, and Bob walks
across its line on the predicting guest. Results:
- The host counts the crossing once and tells the writer `world_count_added`.
- The guest has no `crossings` value and its writer is admitted with no code.
- In that slice, the guest kept its three writes until its horizon, then
  held none and still had no value. Since the second slice, they take the
  host's decisions instead.

The host control is
`scripted_world_values::a_world_count_from_a_rewinding_room_applies_once_when_confirmed`.
The plan's "correct the predicted crossing away" arm was not driven
separately. The guest's replay retracts held writes through the existing
`retract_held_writes`, and with no local settlement there is nothing else to
undo. Other world owners (signals, the shared bag) are unchanged until a
prediction customer uses them.

### Second slice landed (2026-12-04): the host's decision reaches the guest

Each world-value decision the host tells goes to its guests as
`WorldWriteDecided`, a server message. It names the writer's `SimId`, the
ticket's entry and request number, and the outcome code; both Apps' runs of
one writer share these. The host sends the rows told since its last frame
(`HeldWorldWrites::decided_after`). A guest hands each to the world-value
owner (`ImportedWorldWriteDecisions`). At its settle step, a `Remote` App
tells the held write that matches it the decision and records it with the
tick it was told on, so a replay of the writer's room tells it again there.
A decision that matches no held write is dropped: a correction took the
write back, or the write is past the horizon. The guest still settles no
value; the save stays the host's.

The proof now asserts the guest's writer hears the host's code for the
count and for both compare-and-sets (one applied, one `revision_changed`),
and that the guest's held store is empty at the end of the run.
Not covered: a decision arriving for a write the guest's correction took
back and then made again under the same request number. It matches the
remade write, which is the same request.

## HP2 — import a native continuation independent of live entities

An accepted no-launch damaging hit can reset a spent air dodge and arm
hitstop, then return without writing velocity. See
[`apply_body_hit_reaction`](../../../crates/ambition_combat/src/hit_reaction.rs)
and its [native actor-hit caller](../../../crates/ambition_platformer2d_actor/src/body/damage/actor_hit.rs).
A stationary victim can have unchanged `BodyRow` values while its freeze
and next legal dodge differ. `LifeRow` transfers current HP and death
display fields; it does not supply those combat/dodge facts.

Even a later motion mismatch does not repair the missing hit. Current
correction restores the guest's save after the host hit's tick and replays
later local input. That suffix cannot reconstruct a remote hit that was
never part of the guest's accepted history.

### Native owner contract

Define the complete continuation for the first admitted body composition.
The relevant native owners supply the state their next steps actually read:
motion model/support, action and reaction state, charges/resources, and
mechanical shape/pose where those capabilities participate. Include
capability absence when it changes the legal continuation. These examples
are evidence of distinct state, not a mandate to replicate all components.

The continuation is not limited to components attached to the body.
Retained input-interpreter/seat state can affect its next tick too, including
held-frame and buffered interaction state. Use the existing owner-scoped
seat/room slices at the same cut; do not import every global resource.

Use the existing canonical state and native restore ownership. In-process
`RoomSnapshotRows` declarations help locate that state; their local
`Entity` handles and `Any` slices are not a network format. Resolve
network references through stable occurrence identity and the existing
construction binding. Do not create a central concrete-component census.

Capture a coherent native continuation at a declared post-step cut, with
the identity/time contract in HP3. Compare the supported continuation or an
equivalent owner-defined comparison value. A digest can detect a mismatch;
it cannot supply missing state. Begin with a small typed value before adding
comparison/transfer optimizations.

Apply canonical state through its native restore/import seam, then rebuild
derived state before any consumer reads it. Keep authoritative correction
distinct from an attempted local movement; the guest cannot reject the
host's accepted position through a fresh collision attempt against its old
environment. The environment used for continuation must be admitted too.

Ordinary receive must not mutate the predicted unit's canonical state
before this admission. Today `apply_life_rows` writes health/death state
even for the predicted body, and `apply_plan_rows` can install native `Life`.
Route the supported predicted state through its coherent correction cut;
a waiting or refused correction must not have partly applied already.
Keep ordinary row adoption for sleeping/observation replicas.

### Correction input survives native restore

Retain the accepted correction as a value outside the entity population
being restored. Apply it by the resolved native occurrence after restore.
Today, a recreated entity has its registered gameplay rows but lacks the
received `BodyRow` queried by the correction closure. Receipt before
restore therefore does not establish application after restore.

Use `RoomRestore` or the existing construction result to rebind affected
transport attachments. Preserve the cheap in-place case. Do not snapshot
live transport connection internals. Exact Replicon mapping behavior after
recreation was not established by this audit; prove it through the native
link when population-changing prediction is admitted under HP5.

### First slice and proof

Use an accepted no-launch hit on a stationary body with a spent dodge and
declared nonzero hitlag. Assert unchanged motion at the host cut, then
correct native freeze and next dodge permission on the guest. Keep the
existing movement/strike fixture as a control. The profile must state its
complete supported continuation; adding only enough fields to pass this
one witness does not define that profile.

A checkpoint is the smaller first fit for the existing post-tick correction.
Replaying a raw hit request can reconsider armor or invulnerability against
different guest facts. A later accepted-outcome protocol needs its native
identity, phase placement and revision meaning, and an appropriate earlier
restore cut. That is a separate optimization with a concrete customer.

**Remove:** five-float equality as the complete prediction verdict, health
repair detached from the correction cut for predicted state, and reads of
correction payload from a population that restore can replace.

### First slice landed (2026-12-14)

The continuation is the body's registered rollback rows, in the form their
owners already declared.

- **What it holds.** `RoomSnapshotRows::continuation` takes the canonical
  value of every codec row the body carries
  ([`room_snapshot.rs`](../../../crates/ambition_platformer2d_runtime/src/rollback/room_snapshot.rs)).
  Each value is keyed by a hash of its row's name.
- **What it leaves out.** A cloned row is not in it, because its value can
  hold `Entity` handles or authored definitions. Neither are the rows that
  bind the body to its occurrence and its App. Their owners declare these
  with `declare_subject_binding`: `entity.sim_id`, `objects.occurrence`,
  `objects.scope_owner`, `entity.spawn_origin`,
  `component.construction_transaction_id`, `scope.room`,
  `scope.room_instance` and `scope.mode`. `RoomSnapshotRows::held_back`
  names what a body carries beyond its continuation.
- **What crosses the link.** The host puts `BodyContinuation` (the rows and
  the host tick) on each body a guest's seat drives. It replaces `RowTick`.
- **What the guest compares.** The guest compares the whole value with its
  own continuation of that tick. Five-float agreement is no longer the
  verdict.
- **How a correction applies.** The guest holds the received value outside
  the room population. It finds the own body by its seat after the restore,
  checks every row (`admits`), and imports through the rows' codecs.
- **Life and plan rows.** These no longer write the predicted body.

Measured on the first admitted composition: a puppy slug that the guest's
seat drives in `switch_lab` (`a_guest_predicts_its_own_body.rs`).

- **Nothing touches Bob.** All 150 continuations compared after settling are
  the guest's prediction, byte for byte.
- **The no-launch witness.** The host delivers an accepted hit with no
  knockback while Bob stands. Bob's row is unchanged, but the hit provokes
  him. His disposition and his driver's policy change, and so does his crawl
  pace (40 to 54.19 px/s). The guest corrects once, in place (first
  differing row `actor.disposition`). Every later compare agrees, and the
  guest's Bob ends with the host's policy and disposition.
- **The control.** The old row compare would see no difference here. The
  test asserts a correction while the row agreed (`corrected_in_place`).
- **Alice striking Bob.** 39 corrections after settling, 36 of them in
  place, mostly on `actor.body_combat` (timers the row never compared). The
  run ends equal to the host.

The witness found a continuation row that was a clone. `actor.policy`
changes at runtime (a provocation installs a new policy), and the crawl pace
reads it. It is now a canonical codec row: `BrainProfile` has an exhaustive
codec, and the schema went from 599 to 600. Its peer checksum now compares
the whole policy, not seven fields.

Not covered by this slice:

- **The dodge half of the witness.** The slug stands on the ground, where
  each tick refreshes the air dodge. The `air_dodge_spent` reset is
  therefore not witnessed. The hit dealt no damage, so health is not
  witnessed either. Both are in `body.dodge` and `body.health`, which the
  continuation carries.
- **Cloned rows that change at runtime.** These stay outside the
  continuation:
  - `actor.brain`, the brain a provocation installs. It does not run while
    a seat drives the body (HP5's assignment question).
  - `actor.target`, the brain's target (a cloned row with an entity
    reference). It could be declared portable like `actor.aggression` once
    a customer reads it under a seat.
  - `actor.body_reaction_clock`, the presentation clock of a reaction.
  - `actor.held_control_frame`, input-interpreter state.
  - `body.death_beat`.
  - The derived `actor.body_motion_facts` and `actor.animation_facts`,
    rebuilt each tick.

  A death on the guest's own body therefore does not import its beat. A
  row that the next steps read must become a codec row before a profile
  that exercises it is admitted.
- **Link cost.** The continuation's size on the link is not measured. It is
  sent whole each tick. A digest or delta waits for a measured cost.
- **HP3's time defects.** These remain: a jump labels a continuation at a
  tick that did not run, and a same-tick host revision is rejected by
  `compared_through`.

## HP3 — distinguish executed time, publication and finality

The current time jump has a precise failure of meaning. If tick 100 was
last executed and the desired input tick becomes 105, `predict_own_tick`
sets the clock to 104, labels the existing body as `after[104]`, saves the
existing room under 105, then executes one step. Ticks 101–104 did not run.
Native timers and platform cursors did not advance with the label.

The later replay requires a saved/compared entry for its start. Most skipped
ticks have no entry, and a later motion repair does not reconstruct their
missing native work.

There is also a publication problem. Host receive/rewind runs in
`PreUpdate`; row publication runs in `PostUpdate`. An App update with
no new fixed step can revise the host's provisional state at tick T and
publish a new row at T. The guest's `compared_through` rejects it because
an earlier version of T was already compared.

### One correction cut, distinct meanings

| Meaning | Required statement |
| --- | --- |
| Input sequence/stamp | The connection's admitted input order and intended simulation tick |
| Executed simulation cut | The native steps that actually ran, or the authoritative continuation adopted at that cut |
| Publication revision | Which complete host publication supersedes which, including revisions at the same simulation tick |
| Source finality | Which prefix can no longer change; observation of a host tick alone does not prove this |
| Subject and interpretation | The body/assignment occurrence, live-room binding and admitted mechanical content that give the continuation meaning |

Reuse existing identities where they distinguish these facts. A transport
sequence may serve as publication identity only if it names the complete
correction with the required ordering. Do not assume a component change
tick or `SimTick` supplies that guarantee. This audit does not allege a
transport-specific mixed-component bug.

Each accepted correction must be coherent for its declared unit. Retain
its source values before restore; do not fill absent pieces from whichever
live row is newest. A host room identity maps to a guest's local room
instance; local ordinals or an authored room name alone are not a general
cross-App occurrence binding.

A provisional host continuation is authoritative for its current revision
without being final. The guest can predict from it and later accept its
revision. That does not grant permission to commit the provisional world's
consequences.

### Admission outlives the predicted subject

The first fixed-body profile needs positive admission information even
before HP5 supports full assignment or population changes. Keep a small
host-owned status outside the driven entity's lifetime, addressed through
the existing session/connection and seat. It identifies the native subject,
room/history binding, admitted segment/baseline cut and supported profile
or interpretation revision, with an effective ready/re-anchor/unavailable
disposition. These are semantic requirements, not a new profile registry.

Invalidate the admitted segment when a relevant unsupported subject,
capability, content or population change occurs. Retain that break until a
fresh baseline is admitted. Recomputing current eligibility alone can hide
`ready → unavailable → ready` between sends; equal final population counts
or component values do not prove that the old continuation stayed valid.
A bounded segment break is enough; no event journal is required.

Continuing rows from the former body, or their silence, cannot establish
current support. Keep forwarding seat input while prediction is unavailable.
The old observation row alone cannot construct or follow a newly assigned
native body; before HP5 that transition can remain explicitly unsupported
pending a usable native baseline.

### Advance or adopt native time

For a small lead increase, run the missing supported steps through the
ordinary schedule under a bounded catch-up budget and the declared input
policy. Replayed past steps use retained admitted inputs; a gap forecast
uses held levels with no invented presses. If required history/dependencies
are absent or the gap exceeds policy, adopt a coherent authoritative
continuation. Initial prediction needs that real start cut too.

Input-clock estimation can move independently. It cannot advance native
time by relabeling a save. Keep the effective simulation step with its
native time owner; host and guest may hold different numbers of rooms
(HP4), so a raw copy of one global clock tuple is not the full contract.

A received correction has an explicit disposition: applied, waiting for a
required binding/baseline, superseded, or requiring a new baseline.
Do not mark it consumed before discovering that its replay is unavailable.
Suspend unsupported prediction or use the existing observation path while
ordinary input transmission continues. Do not wait for another motion
difference to repair a refused correction.

There is exactly one active input producer. Today `PredictsOwnBody`
disables `send_local_input`; suspending prediction must transfer sending
to the ordinary adapter without a gap or duplicate samples. Keep the
connection's admitted input sequence across this transition.

### Proof and removal

Use focused cases in the existing link fixture:

- After comparing T, revise the host at T through late input, with no new
  fixed step before send. The newer publication must be admitted.
- Force one lead increase with held movement and one native timer/charge.
  Compare executed native state as well as motion at corresponding cuts.

In the fallback assertions, let a native change invalidate the selected
profile and reverse before publication. The old segment must stay broken
until a fresh baseline is admitted; input still sends exactly once. This
checks the conservative boundary without requiring prediction of that change.

Keep stable-lead turn latency as the control. Remove direct tick relabeling
of unadvanced state and the tick-only rejection of revised publications.
No transport replacement or new timing benchmark campaign is required.

**Entity references, the same day.** Naming Alice as the hit's attacker
gives Bob a grudge against her. The grudge is held in `ActorAggression`, a
cloned row with `Entity` handles. Without it, the guest imported Bob hostile
with no grudge, he calmed again on the next tick, and the guest corrected on
every compare after the hit (57 times, all on `actor.disposition`).

- **The declaration.** An owner now declares a cloned row portable
  (`declare_portable_references`). The row needs a canonical encoding that
  writes each `Entity` as its bits, besides its existing `MapEntities`.
- **What crosses.** The continuation writes each reference as the
  referenced body's `SimId`, through the row's own `MapEntities`, and
  resolves it to the importing App's body of that identity. A reference
  this App cannot resolve refuses the continuation, and nothing is written.
- **The first customer.** `ActorAggression`. With it the struck run corrects
  once.
- **The checks.** The witness asserts that the guest's Bob holds his grudge
  against the guest's own Alice (the same `SimId`). The runtime unit test
  `a_portable_reference_lands_on_the_body_of_the_same_identity` covers
  resolution and refusal.
- **Unchanged.** A snapshot still stores the row by clone, so the rollback
  schema is unchanged.

Not met: the witness's "declared nonzero hitlag". The hit deals the slug no
damage (health stays 2 of 2), so the freeze it would earn is zero, and the
freeze half of the witness is not exercised.

### Publication identity landed (2026-12-14)

The first HP3 slice separates the publication order from the tick.

- **The host's side.** It numbers each body's continuation
  (`BodyContinuation::revision`). The number rises with each publication
  that differs from the one before, including one at a tick it already
  published. `write_body_continuations` runs on every update, so a rewind
  in an update with no fixed step publishes its revision.
- **The guest's side.** It admits a publication whose revision is newer
  than the last one it compared, whatever its tick, and compares it with
  its own continuation of that tick. After a correction, the replay records
  that tick again from the imported state, so a later revision of the same
  tick is compared with what the guest now holds.
  `GuestPredictionStats::republished` counts these compares.
- **What it removes.** The tick-only rejection (`compared_through`).

The witness is `a_guest_admits_a_host_revision_of_a_tick_it_compared`. The
host's simulation runs in `FixedUpdate`, as the visible app's fixed 60 Hz
host does. The guest's messages from frames 110 to 123 are held on the link
across one of Bob's turns. They arrive for a host update with no time, and
the test asserts that this update ran no tick. The host rewinds Bob's room
and publishes again at its last tick. The guest compares that second
publication (`republished` = 1), nothing goes uncorrected, and the run ends
where the host ends. Under the tick-only rule the second publication was
dropped. The guest then waited for the next tick's publication to repair the
difference.

### Native time catch-up landed (2026-12-14)

A predicting guest that falls behind its estimate no longer relabels its
state.

- **What runs.** `predict_own_tick` records the ticks owed, at most
  `CATCH_UP_BUDGET` (8) a frame. `catch_up_own_ticks` runs them after the
  frame's own tick, through the ordinary step (`run_one_tick`).
- **Their input.** Each owed tick drives the seat with the held levels of
  the last input, with no new press. That input is sent to the host stamped
  with the tick. The seats' controls are put back after, so the next
  frame's devices find them as this frame left them.
- **A larger gap.** It closes over several frames.

The witness is `a_guest_runs_the_ticks_its_lead_skips`. Bob walks and holds
it. From frame 100 the guest's messages take four frames more to reach the
host, and the host's margin reports raise the guest's lead. After settling:
one catch-up, 150 continuations compared, none corrected, and the run ends
where the host ends. Relabeling would leave Bob where the skipped ticks
would have walked him from.

Measured cost: before the lead first settles, the catch-up ticks' inputs
reach the host late, so the host rewinds and the guest corrects more often.
Over a whole run with Alice still, the guest corrected 6 times (largest 10.7
units), against 1 before; after settling, 0 in both. The no-touch,
strike, hit, revision and HP1 witnesses still pass.

**Start cut, same day.** The first predicted tick no longer relabels
either.

- **How it starts.** `adopt_the_hosts_start` imports the host's latest
  continuation of the own body onto it and sets `SimTick` to that
  continuation's tick. The guest runs on from there and catches up to its
  wanted tick within the budget. That publication counts as compared.
- **Before a continuation arrives.** The guest does not predict. Its seat's
  input still reaches the host: the ordinary adapter (`send_local_input`)
  sends until the prediction has started, and then the predicted tick
  sends. Both draw from the one input clock, so the sequence continues
  across the handover. Samples stamped with one tick merge their edges, so
  a press is not doubled.
- **Measured.** With a held walk the whole run corrects nothing, against
  one correction in the first ticks before; `a_guest_runs_the_ticks_its_lead_skips`
  now asserts it. With Bob turning every 13 frames, the run still corrects
  6 times before the lead first settles, and none after.
- **What the start cut does not adopt.** The room's other clocks and
  non-body state (platforms, HP4) are the guest's own. Only the body's
  continuation and the tick are the host's.

### Correction dispositions landed (2026-12-14)

Each newer publication now has a disposition before it is consumed
(`reconcile_own_body`, in
[`prediction.rs`](../../../crates/ambition_hosted_world/src/prediction.rs)).

- **Agrees.** It is consumed.
- **Applies.** It differs and a save holds its tick: the guest replays from
  it, as before.
- **Waits.** It differs and cannot replay yet: a crossing is under way, a
  room replay refusal holds (such as a match), or this App cannot import it
  yet (`admits`). It is not consumed and the saves stay. The guest compares
  it again next frame. `GuestPredictionStats::waited` counts it once.
- **Superseded.** A newer publication replaces a waiting one
  (`superseded`). The newer one carries the same history to a later tick.
- **Needs a baseline.** It differs and no save holds its tick, or it is
  older than every note of the current run. The prediction starts again
  from the host's latest continuation, as it first started (`reanchored`).
  The inputs already sent stay, and a tick run again is run and sent with
  the input the host holds for it.
- **Not yet run.** A publication of a tick the guest has not run yet waits
  for that tick, as before.

`not_corrected` now counts the differences that could not replay when
compared: the ones that waited and the ones that started again.

The witness is `a_correction_the_guest_cannot_replay_yet_waits_for_its_replay`.

- **Setup.** Alice strikes Bob on the host at frame 100. From frame 95 to
  140 the guest's rooms may not replay alone: the test registers a room
  replay refusal. From frame 125 to 170 nothing the host sends reaches the
  guest.
- **Result.** The hit's publications arrive during the refusal. 25 waited,
  and 24 of them were superseded by a newer one. When the refusal ends, the
  waiting one applies with no newer publication: by frame 160 the guest has
  corrected once. The whole run corrects once, and the two Apps end with
  Bob at the same place.
- **The old rule.** Consumed on arrival, the publication would leave Bob
  uncorrected until the link opens at frame 170. This was not run as a
  control (no poison runs).
- **Not witnessed.** A re-anchor needs a save that is gone while the room is
  the same, or a publication older than the guest's notes. A link slower
  than the rewind horizon (60 ticks) does that on every frame, and the
  guest would start again each time. Such a link needs the unavailable
  state below.

### The unavailable state landed (2026-12-14)

A guest replays only within its history, the rewind horizon (60 ticks).

- **The gap policy.** When the host's newest publication names a tick at
  least a horizon older than the guest's own tick, prediction becomes
  unavailable (`GuestPrediction::suspended`). The guest drops its saves and
  notes and does not predict. Its seat's input goes by the ordinary adapter
  (`send_local_input`), on the one input clock. The host's body, life and
  plan rows draw its own body, as for a sleeping guest.
- **Coming back.** Once a publication is at most half the horizon old, the
  next tick starts again from the host's word, as the first tick does
  (`resumed`). The half is the hysteresis, so a link near the limit does not
  start again on every frame.
- **Before.** Each such publication was older than every note, so the guest
  started again from it on almost every frame and put its body back a
  horizon each time.

The witness is `a_guest_whose_host_word_outlives_its_history_stops_predicting`.
From frame 60 the host's messages take 70 frames more to reach the guest.
Prediction is suspended once and never starts again from the stale word
(`reanchored` 0), and the host's Bob walks on with the guest's inputs. Not
witnessed: coming back (a link that speeds up again delivers its messages
out of order in this fixture).

### The host's admission record landed (2026-12-14)

The host keeps one record per guest seat on its own replicated entity, so
it outlives any body (`SeatAdmission`, in
[`admission.rs`](../../../crates/ambition_hosted_world/src/admission.rs)).

- **What it names.** The body the seat drives (its `SimId`), that body's
  live room, a segment and the host tick the segment began on. The segment
  rises when the subject or its room changes, and does not fall back.
- **What the guest does.** At the head of its predicted tick the guest
  compares the record with the body its own seat drives. When the segment
  broke, or when the host has run the tick of the guest's own change of
  subject and still names another body, the named body becomes the seat's
  through the control owner. A possession row for the seat explains it
  (`admit_possession`); otherwise the seat was given the body outright
  (`admit_driver`, new in
  [`authority.rs`](../../../crates/ambition_platformer2d_actor/src/control/authority.rs)).
  The prediction then starts again from that body's continuation. While the
  named body has not reached the guest, it does not predict and its input
  goes by the ordinary adapter. `GuestPredictionStats::admitted` counts these.
- **What it does not carry yet.** A supported profile or interpretation
  revision, and capability, content or population breaks. The room is in
  the record but the guest does not act on it: its own crossing logic
  follows the room.

The witness is `a_guest_follows_the_body_the_host_gives_its_seat`. Only the
host stages Dora, a puppy slug; the guest builds her from her spawn row. At
frame 100 the host's seat 1 drives Dora instead of Bob. The guest takes her
once (`admitted` 1), seat 1 drives exactly one body on each App, nothing is
left uncorrected, and the two Apps end with Dora at the same place.

Found, not fixed: moving `DrivingParticipant` by hand mid-run (the
fixture's handover) gives a body that takes no stick from the seat, on both
Apps alike. A body driven from its staging (Bob) takes it. The handover is
not a native operation; possession, the native one, files a claim and
resets control edges too. The test does not ask Dora to walk.

### The admission profile landed (2026-12-14)

A continuation means what the App's row registry says (which canonical rows
a body and an environment continue by) as read by the content the session
runs. The host's record now names the host's profile
(`SeatAdmission::profile`, from `admission::continuation_profile`: a digest
of `RoomSnapshotRows::profile`, the row names, with the session's prepared
content fingerprint and snapshot schema), and the segment breaks when it
changes. A module or world reload publishes new content
(`publish_session_content`), so it changes the profile. The row digest is
kept until the next registration, so neither App hashes its registry each
frame.

- **A guest whose profile differs.** Before the change, by the code: a
  continuation that names a row the guest does not import is neither applied
  nor refused (`admits` fails, so the disposition is `Waits`). Every
  publication waited, and the guest went on predicting from a composition it
  could not correct.
- **Now.** While the host's profile is not the guest's own, prediction is
  unavailable (`GuestPredictionStats::unsupported`), as when the host's word
  is too old: the guest does not predict or compare, the ordinary adapter
  sends its seat's input, and the host's rows draw its body. When the
  profiles agree again, the next tick starts again from the host's word.
  A predicting guest's own seat possession is admitted from the host's row
  while its prediction is unavailable.

The witnesses:

- `a_guest_whose_host_means_another_continuation_does_not_predict`. The
  host registers Bob's kinematics again under a second name, so each
  continuation it sends holds a row the guest does not import. The guest's
  prediction becomes unavailable once and compares nothing, the guest's
  input walks the host's Bob, and the guest's Bob ends where the host's rows
  put him.
- `a_guest_predicts_again_once_it_runs_the_hosts_content`. At frame 80 the
  host alone takes another generation of its extension modules (the step a
  module reload takes once it publishes them, `remint_session_content`).
  The guest's prediction becomes unavailable once and compares nothing
  while the contents differ. At frame 150 the guest takes the same
  generation, and its prediction starts again and compares on, with no
  correction after the change.

The input hand-over was already in place: the ordinary adapter sends while
prediction has not started, and `GuestPrediction::started` excludes the
unavailable state.

### A capability outside the rows landed (2026-12-15)

A capability the subject gains through a cloned row (a marker such as
`ChargesProjectiles`, granted by a character change) is not in a
continuation, because a cloned value is local to one App. The guest's
correction imported the rows and left the marker as it was, so the guest
went on predicting a body without the host's capability.

- **The declaration.** A row's owner declares a cloned row part of a body's
  construction (`RollbackRegistrar::declare_body_construction`), as an
  environment's owner declares its rows. The characters domain declares
  `actor.charges_projectiles`.
- **The digest.** The host publishes which declared rows the body carries
  with each continuation (`BodyContinuation::construction`,
  `RoomSnapshotRows::construction`), and the guest notes its own digest at
  each tick it predicts.
- **The disposition.** A publication whose digest differs from the guest's
  own at that tick makes prediction unavailable
  (`GuestPredictionStats::construction_differs`), as a different profile
  does. A correction cannot give the own body a cloned row. The guest starts
  again from the host's word once its own body carries the same declared
  rows.

The witness is `a_guest_does_not_predict_a_body_whose_capability_it_lacks`.
The host's Bob alone gains the charging shot at frame 80. The guest stops
predicting once and compares nothing while the bodies differ. At frame 150
the guest's Bob gains it too, and the guest compares again, with no
correction after the change. The 29 other guest prediction tests pass
unchanged.

A digest of every cloned row was tried first and is wrong: it also names
state that comes and goes (a seat's held stick frame, who wounded a body),
which differs between a guest that is not predicting and the host, so a
guest never resumed. Only declared rows are compared, and only their
presence; a change of a declared row's value (another kit) is not yet
compared.

## HP4 — admit environmental trajectories and feedback state

[`MovingPlatformSet`](../../../crates/ambition_platformer2d_world/src/collision.rs)
already owns each platform's position, motion cursor, stage and carry delta.
[Platform advance](../../../crates/ambition_platformer2d_world/src/platforms/simulation.rs)
runs before integration. The ordinary
[body integrator](../../../crates/ambition_platformer2d_core/src/movement/integration.rs)
uses its collision projection and swept carry.

A host can advance a room before the guest builds it. Guest construction
starts from the authored platform state. No production row imports the
host's phase, and body correction restores only the guest's old platform
state. Matching content, body position and a tick label does not establish
matching live platform phase.

A position row is insufficient even for an autonomous sweep: the same
position can occur in either direction. A path needs its cursor. A wrapping
platform's travel delta differs from its teleport. Keep those facts with
the existing [platform owner](../../../crates/ambition_platformer2d_world/src/platforms/mod.rs).

### Two dependency laws in one native owner

An autonomous sweep/path can supply an external trajectory. Admit its
native seed/phase and effective clock inputs, then derive its ordinary
collision projection. Retain the samples or seed/updates needed to replay
the selected interval. Future motion beyond received evidence remains an
explicit forecast. A compact seed can be a fast path; no saving is measured.

Use the native evaluator and enough admitted step/phase information to
reproduce its progression. A collision consumer needs displacement over
its simulation interval, including the existing exclusion of wrap teleport
from carry. A correct end pose or a formula from one global timestamp does
not establish that interval's `last_delta`.

A replay attempt uses an identified, fixed external-input history and
forecast policy. Retained seed, policy and time inputs can replace stored
per-tick samples if they reproduce the same inputs. Do not read the latest
mutable network proxy while replaying an older interval. A newly admitted
authoritative revision can replace an old forecast and replay dependent
state; retaining evidence does not make a wrong forecast permanent.

Admit an external driver's revision independently of whether the body is
equal at the anchor. Its already-predicted suffix can depend on the replaced
trajectory. Replay or re-anchor the affected supported interval under the
declared policy; do not retain a compare-body-first early return that hides
a changed dependency. The selected unit already names the relevant driver.

A rider-triggered lift closes a feedback loop: body support changes
`LiftStage`, the lift changes its solid/carry, and the body produces new
support. For responsive prediction of that interaction, include the lift's
native continuation with the body state that closes the loop. Foreign rider
occupancy/input remains a named external input or forecast.

A passive alternative supplies the body kernel with an admitted or forecast
solid trajectory while the guest body does not advance the external lift
owner. State its contact/carry policy. Waking all bodies and platform owners
between received rows does not implement that boundary.

There is one evaluator of the surface per tick. An external trajectory and
ordinary `advance_moving_platforms` must not both advance it, or let local
occupancy mutate a supposedly external lift. A change of prediction role
takes place at an admitted cut with the native continuation it needs.

Choose these roles through the capability's native adapter and composition.
Do not scan the whole ECS for transitive dependencies each tick, duplicate
platform physics, or make every visible actor part of prediction.

### Clock meaning and first proof

[`RoomFreeze`](../../../crates/ambition_platformer2d_shared_tangle/src/lifecycle/room_pace.rs)
and the [time owner](../../../crates/ambition_platformer2d_runtime/src/sim_clock/time_control/mod.rs)
represent slowdown differently with one versus several live rooms. A host
can hold several while its guest holds one. Admit the effective room step/
hold meaning through that owner; blindly copying `RoomPace` or the host's
global clock is insufficient as a general design.

First, let an autonomous platform advance before guest entry. Import the
admitted phase, then prove body support/carry through correction and replay.
Keep the body equal at the anchor of one revised driver input and verify
that its dependent predicted suffix is repaired anyway.
Stationary geometry is the control. One non-unit room-pace case with several
rooms on the host and one on the guest distinguishes the clock meanings.
Next use the existing rider-triggered lift: a correction changes the
supporting condition, and both lift stage and body support/carry must follow
the corrected history.

Reuse the native platform tests and existing two-App fixture. Mounts have
a related feedback shape, but this packet does not require a mount, portal
or navigation campaign before the two platform laws are established.

**Remove:** unsupported local environment continuation from the correction
path, and accidental guest execution of autonomous owners outside the
supported unit. Rebuild derived collision state through the existing owner.

### First slice landed (2026-12-14): an autonomous platform's phase

The platform owner declares its row a body's environment.
`declare_body_environment("root.moving_platform_set")` sits beside the
row's registration in
[`rooms/rollback.rs`](../../../crates/ambition_platformer2d_world/src/rooms/rollback.rs).

- **The host's side.** It sends the body's room-root environment
  (`RoomSnapshotRows::continuation_of(ContinuationUnit::Environment, ..)`) in
  `BodyContinuation::environment`, at the body's tick and revision. One
  publication names the body and the trajectory it reads.
- **The guest's side.** It records its own environment with each tick's
  continuation and compares both. A correction admits both before the
  restore, then imports the body onto the own body and the environment onto
  its own room's root. The start cut imports both.
- **What it leaves alone.** The root's other rows are not taken. `RoomPace`
  in particular keeps its own meaning (the clock law below).

The witness is `a_guest_takes_its_platforms_phase_with_its_body`.

- **Setup.** Both Apps lay the same sweeping platform under Bob. The host
  runs it 30 ticks ahead before the guest connects; the fixture asserts the
  phases differ at entry.
- **While he rides.** The guest's start takes the host's phase, and while
  the platform carries Bob, every compare agrees.
- **Through a correction.** A no-knockback hit forces one correction while
  he rides. The whole run corrects exactly that once.
- **What it does not check.** It does not compare positions at the end: the
  guest runs ahead by its lead, and a carried body moves.
- **No control run.** It was not run with the environment import disabled
  (no poison runs). That a phase 30 ticks off would differ rests on the
  sweep reversing at a different tick on each App; it is not measured here.

Still open in HP4:

- **Several bodies.** The body and its environment are one unit per own
  body. With two predicting bodies in one room, each would import the room
  environment.
- **The rider-triggered lift.** Witnessed the same day by
  `a_guest_takes_the_lift_its_body_sends`. Bob's weight sends the lift, and
  the lift carries him up, parks and returns. The host's lift is 20 ticks
  ahead when the guest connects. The guest's start takes the lift's stage
  and height, and every compare agrees through its run. A no-knockback hit
  while he rides is the run's one correction; the replay carries the lift
  and Bob on together. The loop is closed on each App by its own body (the
  guest's predicted Bob drives the guest's lift). The foreign rider landed
  the same day; see below.
- **The clock law.** Landed the same day; see below.
- **Platforms outside the predicted room** run locally.

### A foreign rider landed (2026-12-14)

Alice, not Bob, rides the lift in Bob's room, and Bob stands beside it.
On the guest Alice is the host's body: the guest holds a proxy of her from
the host's last row, a few ticks older than its own tick. Measured before
the change: the guest's lift sensed that proxy as its rider, and the proxy
fell off as the lift rose ahead of it. The lift's `ridden` differed from the
host's at nearly every compare once the lift turned back: 85 corrections,
all on `root.moving_platform_set`, though Bob never touched the lift.

The law above applies: foreign occupancy is an external input, held as a
forecast, and a replay does not read the latest proxy.

- **The lift's owner.** A body marked `ExternalOccupant` is not sensed as a
  lift's rider. A room root's `ExternalLiftRiders` names the lifts such
  bodies ride, and a lift is ridden when a sensed body or that forecast
  says so (`platforms::simulation`).
- **The forecast.** `sense_external_lift_riders` sets it from where the
  external occupants stand against the room's lifts. A predicting guest
  calls it at each import of the host's word (its start and each
  correction), where the other bodies' rows and the imported lifts are of
  one host tick. The proxy carries no ground contact, so feet at a lift's
  head count as standing on it.
- **The occupants.** A predicting guest marks each body it does not
  predict (`mark_external_occupants`): neither the body its seat drives
  nor that body's issue.

The witness is `a_guest_takes_a_foreign_riders_lift_as_a_forecast`. The
prediction starts before Alice lands, so the forecast is replaced once,
when she does: one correction, and none after it through the lift's run.

### The clock law landed (2026-12-14)

A room's pace (its impact hold and its slow-down) now crosses the link in
one meaning, whatever the number of rooms each App holds.

- **The meaning.** The time owner states a room's pace as a room that keeps
  its own clock carries it: the tick its hold ends on and the scale its
  bodies run at (`effective_room_pace`, in
  [`room_pace.rs`](../../../crates/ambition_platformer2d_shared_tangle/src/lifecycle/room_pace.rs)).
  With several live rooms that is the root's `RoomPace`, times the shared
  clock's scale. With one live room the shared clock carries the slow-down,
  so the scale is the shared clock's. A shared clock that the room's hold
  stops gives scale 1, and the hold covers the one extra tick the shared
  impact freeze stops.
- **The host's side.** `BodyContinuation::pace` carries that value with the
  body's rows and its platform rows, at the same tick and revision.
- **The guest's side.** From its start cut the guest holds
  `AdmittedRoomPaces`: each room's pace is its own clock, as on a host of
  several rooms. Its time owner asks the shared clock for 1, eases no room
  and does not freeze the shared clock for an impact. The guest compares the
  pace with its own each tick (`room.pace` names a difference). It takes the
  pace at its start and with each correction, through `admit_room_pace`.
  A hold that its own simulation starts still holds its room.
- **What is not copied.** The raw `RoomPace` row is not an environment row.

Two witnesses run with Alice in the hub and Bob in `switch_lab` on the
host, two live rooms, and the guest holding Bob's room alone. Bob walks.

- **A hold.** `a_guest_takes_its_rooms_hold_from_a_host_of_two_rooms`: from
  frame 100 the host holds Bob's room for 20 ticks. The run corrects once
  (0.67 units), and the two Apps end with Bob at the same place.
- **A slow-down.** `a_guest_runs_its_room_at_the_pace_a_host_of_two_rooms_gives_it`:
  from frame 100 the host runs Bob's room at half pace, with the rooms' ramp
  set to 0 so nothing eases it back. The run corrects once (0.33 units).
- **The cause.** Both are fixture writes on the host's root: they stand for
  a connect's hold and for the first player's bullet time in that room. The
  slug takes no damage from a hit, so a real hit earns no hold.
- **No control run.** The tests were not run with the pace left out (no
  poison runs). Before this change the guest's one room read a scale only
  from its shared clock, which the host's room scale never reached.

Still open in the clock law:

- **A host of one room: measured, no defect (2026-12-14).** The premise
  that the platforms read the shared `dt` alone was wrong: the platform step
  reads the room's own scale (`dt * RoomFreeze::scale_in(room)`, in
  `platforms/simulation.rs`), which each App resolves from its own clock
  law. Witness `a_guest_keeps_its_platform_when_a_host_of_one_room_slows_it`:
  Bob rides a sweeping platform, and at frame 100 the host slows its one
  room to half pace. The guest corrects once, on `room.pace`, and nothing
  after; the host's platform ends elsewhere than in a control run with no
  slow-down, so the slow-down reached it.
- **A ramp: landed (2026-12-14).** The scale eases once per tick, by the
  step's unscaled duration (`WorldTime::wall_dt`), toward a target. Measured
  before the change: a half-pace room easing back to 1 over three ticks
  corrected the guest three times, with one room and with two, because the
  guest held the last pace it was sent. The host now keeps each room's
  target on its root (`RoomPaceTarget`, written by `ease_room_clocks`), and
  `effective_room_pace_target` states it in the clock law's meaning (with
  one room, the shared clock's requested scale; a requested stop is the
  hold, so its target is 1). `RoomPaceRow` carries it, and the guest's
  admitted rooms ease toward it at the feel's ramp rates. Witness
  `a_guest_eases_its_room_as_the_host_does`: the host's pace passes through
  values between 0.5 and 1, and the guest corrects once, for the
  slow-down, with one room and with two. The fixture's zero ease-back
  (`paced`) is now stated on both Apps, as one content states one feel.

## HP5 — separate native provenance from control assignment

`SpawnRow.seat` currently copies the current driver once and also selects
the home-body constructor. Native possession changes
[`PossessionState`](../../../crates/ambition_platformer2d_actor/src/control/possession.rs)
and claims, then [projects `DrivingParticipant`](../../../crates/ambition_platformer2d_actor/src/control/authority.rs).
The wire carries no equivalent assignment change.

Updating the seat field alone would preserve the wrong conflation.
A possessed actor retains its native construction/capability identity.
Current human control does not turn it into a home body.
Replicating only the derived driver marker would also leave the native
possession/claim state inconsistent.

### Assignment and prediction segments

Admit the authoritative assignment through the existing control owner at a
dated cut. Bind the prediction segment to that native body/assignment
occurrence. Today `GuestPrediction` resets for seat or room changes only;
same-seat, same-room possession can mix histories of different bodies.

The first supported handoff can suspend/re-anchor prediction at the admitted
assignment. Keep connection input sequence and run-ahead state independent
of that subject change. Retain the old segment's meaning for delayed input/
correction, or give it an explicit disposition. A transition predicted
through the cut needs a retained assignment decision; it is later work.

Use existing occurrence identities and the assignment cut. Add an epoch
only where those values would otherwise alias a retained segment. The
observer follows the admitted control result under its existing view policy.

### Population and native construction

A received transport entity is not yet a constructed native occupant.
Use the existing constructor/receipt, pinned native recipe and live-room
binding. Keep initial provenance separate from current form and capability
continuation. Constructor refusal must remain refusal.

After native recreation, use the restore/construction result to rebind the
transport attachment to the actual occupant. HP2's retained correction input
then applies by stable occurrence. In-place correction remains the common
cheap path; unsupported population change can require a fresh baseline.

One ordinary remote projectile is a concrete construction customer.
Production marks `SimId + BodyKinematics` for replication, but the current
spawn row requires `CharacterForm`; an ordinary
[projectile](../../../crates/ambition_projectiles/src/entity.rs) has no native
constructor through that row. Matching a locally predicted shot's signature
does not construct a shot the guest never predicted.

Per-owner spawn counters match only while accepted spawn history matches.
Define the native proposal/adoption/refusal meaning before merging a
predicted occurrence with an authoritative one. Reuse the existing
construction and action receipt; do not add a global allocator or universal
spawn journal.

### Bounded proofs and removal

First use native possession/release inside one room. Both sleeping and
predicting guests must adopt the right driven occurrence without changing
its native recipe. Delay an old-assignment correction across the change.
The first implementation need not predict the possession transition.

For population support, first use one real unpredicted host shot to prove
construction and retirement. Add a locally predicted shot as an adoption
control when the supported profile predicts spawning. Then use an occupant
recreated by correction, followed by another authoritative update/removal.
Assert one native occupant, correct application and retirement. Exact
transport rebinding is a native-link proof, not a claim inferred from adding
a `Signature` component.

**Remove:** current driver as a construction discriminator, seat+room as
the whole prediction subject, and assumptions that receiving a row or
matching an ID proves native construction/adoption.

The implementation agent should also preserve room binding in the ordinary
spawn branch, distinguish initial recipe from current form, and carry the
constructor's real refusal. These are local completions of the same owner;
they do not justify another architectural packet.

### First slice landed (2026-12-14): a host seat's possession

The host's control decision now reaches a guest's control owner. A body's
construction no longer follows its current driver.

- **Construction.** `SpawnRow::seat` is now only the seat a home body
  (`PlayerEntity`) is home to, whether or not that seat is possessing
  another body. It selects the home-body recipe. `SpawnRow::driver` is the
  seat that drove the body when it was marked. A guest builds an actor that
  a seat was staged to drive (the tests' Bob) as the actor it is, and gives
  it that driver. Before, any driven body was built as a home body.
- **Room binding.** A guest builds a spawn-row actor into its own seat's
  live room, the room the visibility filter sends bodies from. Before, it
  was in no live room, and room-matching queries such as targeting did not
  see it.
- **Assignment.** The host puts each home body's possession on it
  (`SeatPossessionRow`: the seat, and the possessed body's `SimId` or
  `None`), from its `PossessionState`
  ([`possession_rows.rs`](../../../crates/ambition_hosted_world/src/possession_rows.rs)).
  The guest admits it through the control owner (`admit_possession`, in
  [`authority.rs`](../../../crates/ambition_platformer2d_actor/src/control/authority.rs)):
  the seat's record, then the driving projection, at once. A sleeping
  guest runs no simulation, so the projection runs at admission. The guest
  admits every row each frame, not on a change: a replay restores its seats'
  possession with the room, and the row puts the host's decision back. A row
  whose possessed body has not arrived yet waits for it.
- **The prediction subject.** `GuestPrediction` is bound to the body its
  seat drives. Another body starts the record again from the host's
  continuation of that body. Meanwhile the ordinary adapter sends the
  seat's input.
- **At the correction's cut.** A correction admits the seats' possession
  after the restore, as the last word at the cut. `replay_room` now runs its
  correction after it puts the clock back; the clock holds the seats'
  possession of the saved tick, which can predate an admitted change.
- **Claims.** An admitted possession files the target's possession claim
  and resets both bodies' control edges, and a release drops the claim, as
  a possession committed on the App does.

The witness is `a_guest_adopts_the_hosts_possession_and_its_release`, run
with a sleeping and with a predicting guest.

- **Setup.** Only the host stages Carl, a puppy slug beside Alice. Alice
  possesses him natively (Down+Interact) before the guest connects. The
  guest builds Carl from his spawn row.
- **While she possesses him (frame 100).** On both Apps seat 0 drives Carl
  and not Alice, and the possession record names Carl. Carl is not a home
  body, and he is in a live room.
- **After the release (frame 150).** On both Apps seat 0 drives Alice again
  and nothing drives Carl.
- **The predicting guest corrects once**: the release, which is Alice's
  input and only the host has. During the possession it corrects nothing.
- **What it took.** Before the last two fixes the guest corrected on every
  frame after the release (86 in place, on `actor.disposition`). Bob is
  driven by a seat, so he is on the players' side; after the release Carl is
  his foe. A replay's clock restore put back the possession of the saved
  tick, so Carl was driven again in the replay and Bob found no foe. Each
  replayed tick then saved that state for the next replay. The spawn-row
  room binding is what made Carl a candidate on the guest at all.
- **Tried and reverted.** Carrying `ActorTarget` in the continuation did
  not help: targeting derives the row again at the start of each tick, and
  its cached foe position made false differences (58 corrections on
  `actor.target`).

### Population first proof (2026-12-14): a host shot the guest did not predict

The host replicates every body that carries `SimId` and `BodyKinematics`,
but a spawn row needs a `CharacterForm`, so a guest got a bare entity for a
shot and built nothing.

- **The recipe.** A body with no character form is built from its rows.
  Every row a shot carries has a canonical codec (the live marker,
  gameplay, kinematics, credit, allegiance, kind, visual), the codecs a room
  restore recreates it through. The host puts, once, the body's
  continuation at its first publication on it (`RowRecipe`, in
  [`row_recipes.rs`](../../../crates/ambition_hosted_world/src/row_recipes.rs)).
  The module names no projectile type.
- **The guest's construction.** It imports the recipe onto the replicated
  entity through the rows' codecs, then gives the bindings a continuation
  leaves out: the recipe's `SimId`, `RoomScopedEntity`, and its session and
  its own seat's room. A recipe with a row this App does not know is
  refused (`GuestRecipeStats::refused`); one whose value does not decode
  yet, such as a reference to a body not here yet, is tried again.
- **The owner.** `ProjectileOwner` is now portable
  (`declare_portable_references`): it crosses by the owner's `SimId`. A
  snapshot still clones the row; the codec-shape baseline is re-recorded and
  the peer bytes are unchanged.
- **Adoption and retirement.** A guest that predicted the body holds it
  already (replication joins it by `SimId`), so the recipe is not imported.
  The host's despawn retires the occupant with its entity.

The witness is `a_guest_builds_and_retires_a_host_shot_it_did_not_predict`,
with a sleeping and with a predicting guest. At frame 100 Alice fires on the
host only, through the native projectile writer. At frame 120 the guest
holds one live shot with the host's `SimId`, owned by Alice by identity, in
a live room, on the host shot's line within the link's delay, built once
from its recipe. At frame 200, after the host's shot ended, the guest holds
none. The predicting guest corrects nothing.

Not proved by this witness: a locally predicted shot adopted by the host's
(the control in the plan, landed next), and an occupant recreated by a
correction and then updated or removed.

### The adoption control landed (2026-12-14): a shot the guest predicted

Bob's own input fires a charging shot on both Apps. The guest fires it in
its prediction, and the host fires it when the input arrives. Each mints it
from Bob's spawn counter with one `SimId`. Measured before the change: the
shot fired right meets the wall 9 ticks after its birth, and the guest
(5 ticks ahead) ends it one frame before the host's copy arrives. With no
holder to join, the guest built the copy from its recipe, and a second,
late shot played the whole flight again.

- **A proposal the guest ended.** A predicting guest records each body with
  no character form that its own simulation built and then ended
  (`EndedHere`, an observer on the removal of a non-`Remote` body's
  `SimId`). A host recipe that names a recorded occurrence with no live
  holder is not built (`GuestRecipeStats::concluded`). Its transport waits,
  unbuilt, for the host's despawn. A record is kept for twice the rewind
  horizon. A room restore that removes an occurrence records it too, and its
  replay builds it again, so a live holder of the `SimId` overrides the
  record.
- **The subject's own issue.** A body whose `SimId` the predicted subject
  minted (`SimId::spawned_by`) is predicted with the subject. The host's row
  of it is older than the prediction, so `apply_body_rows` leaves it, as it
  leaves the subject's own row. Before the change, a joined shot would have
  been set back by the link's delay at each row.

The witness is `a_guest_adopts_the_host_shot_it_predicted`. Aimed up, the
shot bounces for its whole flight. The host's copy joins the guest's shot
(the guest's entity takes the recipe, and nothing is built), and at every
tick that both Apps saw the shot, it is at one place on both. Fired right,
the guest concludes the host's copy once and builds nothing. In both cases
the guest holds one shot at each frame's end. At the end, neither App holds
a shot or a transport of one, and the guest corrected nothing.

Not proved: a proposal the host refuses (landed later the same day, see
below), a non-subject spawner's issue on a predicting guest (it takes the
host's rows, as its spawner does), and an occupant recreated by a correction.

### A host occupant across a correction landed (2026-12-14)

A predicting guest builds a host shot at its own tick of arrival. That tick
is later than the host's birth tick, and later than the cut of a correction
for a host word of that time. Measured with Alice's host-only shot and a
strike on Bob two or four frames later: the correction's restore despawned
the shot with its replicated transport, because the save before the build
did not hold it. The guest lost the shot for the rest of its flight, and
the host's later rows reached no entity.

`replay_room` now leaves out of the restore a room member that the save does
not hold and that was built from the host's word (`BuiltFromSpawnRow`, or
`BuiltFromRecipe` for a recipe), and hides it through the replay with the
other rooms. No replayed tick makes such a body again, so it stands at now
after the replay as it did before. A host body that the save holds is
restored and replayed as before, so it still meets the replayed subject. A
body the guest made itself, such as Bob's own joined shot, is still
despawned and made again by the replay.

The witness is `a_guest_keeps_a_host_shot_through_a_correction_from_before_it`,
with the strike at frames 101 and 105. The guest corrects once with a replay,
at or after the shot's build. From the build until the host's shot ends, the
guest holds one shot, and its flight never runs back. At the end, neither
App holds a shot or a transport.

A host body that the save holds and that the host retired before the
correction, landed the same day. Measured with Alice's shot removed on the
host at frame 114 (for a reason the guest does not simulate) and a strike on
Bob at frame 118: the guest dropped its copy with the transport at frame 119,
and the correction at frame 122 made it again as a stand-in with no
transport, which flew on to the wall for 4 frames. The guest now records each
body built from the host's word when it goes (`RetiredHostBodies`, kept as
long as `EndedHere`), and `replay_room` despawns the stand-in a restore makes
for one. The witness is
`a_correction_does_not_make_again_a_host_body_the_host_retired`, with the
strike at frames 118 and 121: the correction comes after the guest dropped
the shot, and the guest never holds it again.

### A non-subject spawner's issue landed (2026-12-14)

A predicting guest simulates its room's other bodies with the room, and
their rows are the host's. Their brains run there too. Measured with a
hostile robot that the host stages beside Bob and that fires at him on its
own: the guest's simulation of the robot fired as well. The guest held its
own shot beside the host's copy, two bodies with one `SimId` (from frame
5), up to six shots where the host held three or four, and shots the host
never fired.

A body the guest's simulation mints for a spawner it does not predict is
now taken out at its birth (`withhold_unpredicted_issue`, an observer on
the `SimId` of a body that is not `Remote`). Its `SimId` is spawned by a
body this App holds that is neither the predicted subject nor the
subject's issue. It is disabled at once, so nothing in the tick meets it,
and despawned after the frame's simulation. It is not recorded in
`EndedHere`, so the host's copy is built from its recipe when it arrives,
as on a sleeping guest (`GuestRecipeStats::withheld` counts them). A body
the subject or its issue mints is predicted with the subject and kept.

The witness is `a_guest_takes_a_non_subject_spawners_shots_from_the_host`,
run with a sleeping and with a predicting guest: at every frame's end the
guest holds each shot once, and each is one the host fired. With the
change, the predicting guest's shots by frame match the sleeping guest's
(10 built from recipes, 15 withheld).

### Own-seat possession landed (2026-12-14)

Bob, as his seat's home body, holds Down+Interact beside Carl until he
possesses him, then presses it again to release him. Measured before the
change, with a predicting guest:

- **The possession.** The guest predicted it 5 frames before the host's,
  then the host's row of the former assignment took it back for 8 frames.
- **The release.** The predicted release left a correction the guest
  could not replay, then corrections with about 106 px of error.

The plan's first supported handoff applies: the guest does not predict
the transition; it re-anchors at the admitted assignment.

- **The trigger.** `PossessionDecidedElsewhere` names the seats whose
  possession another App decides. The native trigger proposes nothing for
  them: no possession and no release. A predicting guest names its own
  seat (`decide_own_possession_on_the_host`).
- **The admission.** `adopt_seat_possessions` admits the guest's own
  seat's row as it admits any other seat's, each frame and at each
  correction's cut. The prediction follows the body the seat drives, from
  the host's continuation of that body.

The witness is `a_guest_takes_its_own_seats_possession_from_the_host`, run
with a sleeping and with a predicting guest. The guest takes the possession
and the release after the host does, once each. While Bob possesses Carl,
seat 1 drives Carl and not Bob on both Apps; at the end it drives Bob
again. The predicting guest makes no correction it cannot replay, and no
correction moves the body. Each handoff costs at most one correction, on
`actor.control`, as the new subject's first compare.

**The dated cut, landed 2026-12-14.** `SeatPossessionRow::since` is the
host tick its assignment took effect on, kept until the assignment changes.
A correction's cut admits only a row dated at or before the cut
(`adopt_seat_possessions_at`); for a newer row, the restored record of that
tick stands, and the live admission after the replay takes the newer row.
Today the continuation a correction applies arrives in the same host
update as the newest row, so the two agree. The date keeps that true if
they ever arrive apart. The possession witnesses (17 tests) pass unchanged.

### A proposal the host refuses landed (2026-12-14)

A predicting guest's shot that the host never fires lived out its whole
prediction, unless a correction of the subject happened to replay over it.
The host publishes every body it mints, and replication joins its copy to
the guest's by `SimId` (the guest's entity becomes `Remote`). So a
proposal that is still not joined when the host's word has passed its
birth tick has no host copy: the host refused it.

- **The record.** The guest's observer that sorts each minted body
  (`withhold_unpredicted_issue`) now stamps the subject's own issue with the
  tick it was minted on (`ProposedAt`).
- **The retirement.** After the receive, `retire_refused_proposals` retires
  each proposal that is not joined once the host's tick is one past its
  birth (`GuestRecipeStats::refused_proposals`). The retired body is not
  recorded in `EndedHere`. A host copy that arrives after all (the host
  fired it late, in a rewind for a late input) is built from its recipe.

The witness is `a_guest_retires_a_shot_the_host_refused`. Bob fires his
charging shot upward at frame 100 on both Apps, and the host takes its copy
out before it is sent, so the host never publishes it. The guest held its
shot from frame 101 to frame 110 and retired it once. Before the change, it
would have bounced for its whole second of flight.

## Delivery order and efficiency

HP1 can land independently at the current world-value seam. HP2 and HP3
form the first complete body-correction slice: one bounded native body
composition, static admitted environment, and explicit fallback for
unsupported assignment/population changes. Do not advertise arbitrary
body prediction from the no-launch-hit witness alone.
Existing local room snapshots can remain the retained-history mechanism
for this slice; reducing their footprint is not a prerequisite to defining
the native correction contract.

HP4 adds one autonomous platform, then one feedback lift. HP5 adds native
assignment and population boundaries; its construction/assignment split
also benefits the sleeping guest and can proceed independently.
The host's ISL-3 transfer refinement and CW4 finality optimization are not
prerequisites for proving these same-room guest boundaries.

Keep the efficient gameplay path explicit:

- Reuse native kernels and existing in-place restore.
- Prepare the selected capability support at composition/admission, with
  bounded changes at native membership boundaries.
- Keep passive observations and autonomous trajectories out of unrelated
  actor/AI execution.
- Retain only the correction inputs and history the supported unit needs.
- Use native deltas/seeds where their meaning is established; measure before
  adding hashes, collection swaps or a general data-structure package.

Measure forward guest CPU, snapshot/correction bytes, retained history,
replayed work and visible correction behavior for the selected profile.
Source simplification alone establishes no percentage saving.

The [input cut](participant-action-system.md#input-history-and-body-interpretation)
still supplies admitted requests. Prediction must consume that same stage.
The [construction owner](construction-and-reconstitution.md) keeps native
population, and the [capability owner](capability-and-runtime-composition.md)
keeps optional composition. None of these changes makes a network backend
mandatory for an offline game.
