# Scripted travel and navigation execution

**State:** source audit and bounded planning update, 2026-11-29. Engine
source: `fd607443742ce6550e8cdd2370e3260e85831802`. The review includes the
recovered world-object, capture and mount plans. It read production code
and existing test source. It ran no native simulation, replay or performance
witness. The [work queues](../queues/README.md) keep the product order.

## Assessment

**Follow-through:** the [cross-room review](cross-room-travel-and-custody.md)
traces the accepted travel use into native custody, destination admission,
dormant settlement and the hosted history cut. TR1–TR4 still own the
request's lifetime, execution opportunity and result recipient.

The engine already shares physical movement. The next useful boundary is
the lifetime of a particular accepted movement operation: who requested it,
which body it controls, when it may execute, and how it ends.

Keep direct one-axis commands, route following and scene sequencing as
different policies. They need consistent admission and result meanings;
they do not need one universal sequencer or another physics path.

| Boundary | Source finding | Existing owner |
| --- | --- | --- |
| A script walks a ridden mount | First step landed 2026-12-01: a walk ends when no body rides its mount. A true dismount had removed the target association but left the mount's command active | [TR1](#tr1--retire-the-accepted-scripted-walk), [movement](unified-movement-kernel.md#scripted-walk-ownership-after-a-ride-ends) |
| A conversation holds a navigating body | First step landed 2026-12-01: a held or walked body's follower is withheld, not charged. The follower had spent its attempt budget before the control gate discarded its output | [TR2](#tr2--charge-a-route-only-when-it-can-execute), [navigation](platformer-navigation-and-reachability.md#execution-admission-for-a-retained-route) |
| A scene directs an NPC with a daily plan | First step landed 2026-12-01: a Visit names its owner, and direction takes over from the life. Both producers had written one Visit; the daily plan recognizes and removes work by destination equality | [TR3](#tr3--give-a-visit-one-admitted-owner), [NPC execution](radiant-npc-planning.md#live-task-ownership-under-authored-direction) |
| A scene waits for travel or departure | First step landed 2026-12-01: `actor.walk_ended`/`actor.walk_failed` let a scene branch on a failed walk; the departure half landed 2026-12-04 (`actor.departed`, `actor.departure_refused`). Native failure had become a false arrival condition; a successful live-room departure does not make the body gone | [TR4](#tr4--finish-story-work-from-native-results), [SS8](story-sequences.md#travel-results-for-required-scene-work) |

TR1–TR3 are new source-derived composition findings. TR4 makes SS8's
existing recovery/result obligation concrete. None is a claim that a new
native regression test has failed.

## Progress to preserve

- [CommandedMove](../../../crates/ambition_characters/src/control.rs)
  produces frame-aware control through
  [the control gate](../../../crates/ambition_platformer2d_actor/src/control/acceptance.rs).
  Ordinary integration still owns collisions and accepted displacement.
  Its stated contract is a one-axis walk, not general pathfinding.
- [Mount steering](../../../crates/ambition_mount/src/lib.rs) preserves
  scripted travel and takes rider facing. The
  [GNU-ton conductor](../../../game/ambition_content_modules/src/gnu_ton/conductor.rs)
  reads actual mount position and velocity. Its stride uses actual velocity;
  its timeout stops an attempt and does not claim arrival. Native mount
  motion, independent pose holds, launch/release and GNU2 portal receipts
  stay completed.
- [follow_leg](../../../crates/ambition_platformer2d_core/src/navigation.rs)
  is shared by native graph validation and live consumers. RouteFollower
  is the retained execution wrapper shared by actor brains and seat autoplay;
  graph validation calls follow_leg directly. Arrival reads actual feet,
  support and velocity; landing at the right height on another surface
  can fail. Reuse this execution law without overstating wrapper coverage.
- The [advisor](../../../crates/ambition_platformer2d_actor/src/body/navigation.rs)
  serves direct walks from GroundMap before full graph preparation. The
  existing direct-dog-visit fixture asserts one ground preparation and no
  motion measurement or traversal graph. E4's arrival-state search,
  terminal walk cost, motion reuse and demanded results remain built.
- Unsupported coverage remains distinct from NoRoute. Actor graph
  publication is complete and synchronous; graph caches are derived.
  Existing cache-drop replay and ECP5 footprint/whole-leg-budget work
  retain their own scope. A controller hold is not a graph-key input.
- [SS7/SS8](story-sequences.md) already bind roles, distinguish beat answers,
  retain the admitted script through reload, and keep required work after
  skip. The workshop's normal/skip/save receipts remain done.
- [Life](../../../crates/ambition_platformer2d_actor/src/body/life.rs)
  already distinguishes Visit failure from success and replans. Its
  standalone planner and live/dormant execution remain separate.
- [Native action replies](native-action-completion.md) already distinguish
  admission, application and completion, retain caller lifetime, and admit
  cancellation without another pending-work slot. Keep AC1/AC2 completed.

These are current source and recorded receipts, not new executions.

## TR1 — Retire the accepted scripted walk

*First step landed 2026-12-01.* `walk_mounts` now inserts a unit
`ScriptedMountWalk` beside the mount's `CommandedMove`, and its stop
removes both. `retire_mount_walks_without_a_rider` (in `PlayerInput`,
before `PlayerInputSet::ControlGate`) removes both from any walked mount
that no `RidingOn` names any more. The authority is therefore the ride
association: a true dismount (`dissolve_ride` removes `RidingOn`) ends the
walk before the next control gate, and GNU-ton's defeat, which keeps
`RidingOn`, still conducts it. The relation owner deletes no commands, and
bodies hidden by a room replay are not visited. The marker is a rollback
clone row (`boss.scripted_mount_walk`).

A temporary unit probe (not kept) gave a mount the walk and its marker and
a rider holding `RidingOn`. Without the retirement system, removing
`RidingOn` left the walk in place. With it, the walk ended, and with
`RidingOn` kept it continued.

Still open:
- The issuer and operation identity of the accepted walk, so that an old
  stop keeps a newer equal walk.
- The `ambition.boss.drive` held velocity, with its retirement at reload.
- The walk/drive selection policy and same-batch start/stop.
- The native GNU-ton dismount fixture and its rewind.

Run with this change (2026-12-01): `ambition_boss_encounter` lib 237/237,
`ambition_mount` lib 22/22. The app filters `gnu rollback_coverage mount
ride new_car boss_conduct finale` gave 123 passed and 4 failed. The four
were new_car's car charge, two GNU-ton fixtures and the Eureka tether. A
peer's uncommitted rewrite of `new_car.rhai`, `direction.rs` and the shared
body file was changing in the same checkout during the run. A rerun of the
four passed the GNU-ton and tether tests. The car failed again, on its
portal-transit assertion, at a different line from the first run. The car
drives by `boss_drive` and starts no mount walk, so the retirement system
does not run there. Not run: the full app suite.

### Native failure path

[walk_mounts](../../../crates/ambition_boss_encounter/src/conduct.rs)
resolves the submitting boss's RidingOn and installs CommandedMove on that
mount. The command stores target, speed and arrival band, without its
issuer or operation.

A native dismount request or refused saddle pose reaches
`dissolve_ride`. It clears the slot, removes RidingOn, Mounted and the
lease, releases only the Ride hold, and emits RiderDismounted. The mount's
command remains. On its next invocation GNU-ton cannot observe MountView;
the conductor returns before its normal speed-zero stop.

The surviving mount continues under the old command. At the mark the
component still stands. A later valid rider therefore enters the scripted
travel branch and gets facing control only. This is a complete source
path, not a report that the shipped arena currently refuses that saddle.

### Native correction

Bind the issuer/application and the actual target when the walk is
accepted. End, replace and stop must refer to that accepted operation,
not whichever mount a later relationship lookup returns. A true loss of
its authorizing association must end or explicitly transfer the command
before the next eligible control cut. An old stop must preserve a newer
operation, including a replacement with equal target and speed.

Retain GNU-ton's intended finale. Autonomous defeat removes Mounted but
keeps RidingOn for reset and encounter choreography. The finale still
conducts the giant and submits speed zero. Do not replace every lookup
with an active-ride requirement, cancel every command on death, or make
the relation owner delete all commands from a mount. The travel adapter
must declare whether an active saddle or retained encounter association
authorizes its operation.

2026-12-11: GNU-ton no longer rides his giant, so his arena no longer
exercises this path. His conductor's authority over the giant is the authored
partner relation (`fights_beside`, read by `conducted_host`), which a defeat
does not remove. The dissolve-and-stale-command path above stands for a
genuine ridden boss.

Issuer retirement, removal of its selected execution entry, and transfer
need the same explicit lifetime rule. Check simulation authority before
interpreting an absent endpoint during room replay; hidden foreign bodies
are not retired. Use existing scoped identities and native lifecycle
cuts, with work proportional to active operations.

Both mount and boss adapters also read pre-application command state while
queuing edits. From an absent command, start followed by stop in one drained
batch can leave the queued start. No shipped producer for that batch was
found. Complete the local effective-state rule with TR1; do not make it
a separate global sequencing campaign.

### First acceptance

Start a GNU-ton walk through its real conductor and adapter, then end the
ride through the native dismount API. The old walk must stop under the
declared policy, and a subsequent accepted rider must regain travel.
An old end must preserve a separately admitted replacement. Rewind across
the handoff. Keep the existing defeat/finale/reset fixture as the control
for retained encounter authority. Test same-cut start/stop at the local
adapter only if that application contract changes.

### Held velocity is another accepted movement command

Source `9192714287d8` adds a concrete TR1 customer:
`CommandedVelocity`, submitted through `ambition.boss.drive` for A NEW CAR.
It uses ordinary body integration and is registered for rollback. The
[port](../../../crates/ambition_boss_special_port/src/conduct.rs) holds its
velocity until a new request or explicit release. It is not a one-tick
impulse. Preserve the car's current wall, gravity and portal behavior.

The [adapter](../../../crates/ambition_boss_encounter/src/conduct.rs) keeps
only the velocity. The submission already has entry, invocation, scope and
optional occurrence identity, but the native command drops that issuer.
Normal extension reload replaces entries and state while keeping live
bodies. Removing the issuing entry can therefore leave its drive active.
The normal car script submits each active tick; this is a source-supported
ownership gap, not a reported failure of the shipped fight.

Deferred edits also expose two local batch cases. From no drive, start then
stop can retain the queued start. From an existing drive, stop then start
can let the queued removal erase the new value. Resolve each batch against
its effective state before publishing the component change.

Walk and drive must also agree on the accepted policy. Currently walk
clears attack intent before drive wins velocity; releasing drive can reveal
the earlier walk without new admission. Select the effective command before
its movement and attack policy. Define replacement and any intended
resumption. Keep walk-to-mark and held-velocity behavior distinct, with one
ordinary integration. No shipped simultaneous walk/drive producer was found;
the supported composition still needs this result.

Extend TR1's issuer/use and accepted-target lifetime to both commands. Retire
or transfer the command when its admitted authority ends, including entry
replacement at reload. An old release must preserve a newer accepted use,
even when values match. Keep work proportional to active commands, the
existing native scope identities and GNU-ton's retained finale association.

**Acceptance:** submit through the real script port, remove its issuer at
normal reload, and observe retirement before the next eligible control cut.
Check local start/stop order and walk/drive policy at the native adapter.
Retain the car's movement/portal fixture and GNU-ton's finale/reset fixture.
Rewind within one admitted generation; code reload establishes a new
baseline. The [remaining-work review](remaining-gameplay-and-authoring-work.md#extend-native-movement-ownership-to-held-velocity-drives)
links the control and reload paths. This extends TR1; it is not a new task
framework or a change to the global queue.

## TR2 — Charge a route only when it can execute

*First step landed 2026-12-01.* `tick_actor_brains` sets the snapshot's
`execution_withheld` for a body that carries `ControlHolds` (the gate blanks
its frame) or `CommandedMove` (a script's walk overwrites it). The brain
still thinks. Its follower calls `RouteFollower::withhold` instead of
`step`: no input, no time charged and no miss. A leg in progress is dropped
without a miss, so on release the body takes a route from where it then
stands. It does not resume a remembered run-up or jump. `advise_navigation`
gives a held or walked body the empty brain request that dormant and driven
bodies already get. The task owner's Visit/Errand answer is unchanged.

A temporary native probe (not kept) composed the direct basement-dog visit
with a `ControlHold::Conversation`. The hold was inserted after the dog took
its leg and lasted 1500 ticks. In two of the four runs the dog was also
shoved 24 px at tick 300. The visit ended `ExecutionFailed` after about
1390 held ticks with the fix switched off, with or without the shove. With
the fix on, it stayed Pending through the hold and ended Arrived 135–140
ticks after release. The hold asked one route question per tick, the same
rate as an unheld pending visit. There was one ground preparation. A motion
measure appeared only in the shoved runs, with the fix on or off, so it
follows the displacement, not the hold.

Rewind across hold and release, measured 2026-12-12 (probe, not kept):
the hub dog's visit to a place only its jump reaches, run under the sync-test
rollback host (`with_sync_test_rollback_settings(4, 10)`). A conversation
`ControlHolds` hold went in 30 ticks into the route and lasted 1500 ticks.
The visit stayed Pending through the hold and, released, ended Arrived 865
ticks later, with the feet 4 px across and 16 px down from the place. The
sync test found no mismatch.

The obstruction contrast was measured the same day (probe, not kept). The
dog was sent to the same place and pinned in place each tick, standing in
for a blocker. Unheld, its route spent its three retries and the visit
ended `ExecutionFailed`. Held by a conversation and pinned the same way, it
stayed Pending for 8000 ticks. The unheld run also showed that the
follower's deadline disagreed with its execution. Each leg's approach was
budgeted at the brain's near pace (`pace(false)`), but a far approach is
walked at its far pace (`trot_speed` for Roam). So a blocked dog spent
about 28 s per miss and failed after 84 s. The follower now gives
`RouteFollower` the pace this tick's drive uses. `RouteFollower` already
re-prices the rest of an approach when that pace changes, so the budget is
the far part at the far pace plus the last 160 px at the near pace. The
same blocked visit now fails after 53 s (17.6 s per miss). The free dog's
whole route took 865 ticks, inside the new 1055-tick leg. The player
autopilot had the opposite error: it budgeted the approach at its full run
speed but walks it at half that when far, and at `NEAR_PACE` when near,
so a long approach could outrun its 6 s margin and fail. It now prices the
approach the same way.

Cancellation and replacement, measured 2026-12-12 (probe, not kept). These
are the policies as they run:
- **Owner's cancellation:** removing the Visit while a hold withholds the
  route clears the follower's goal at once (`task.take()` then
  `nav.stop()`). After release the body returns to its own Roam picks.
- **Script walk replacing the route:** a `CommandedMove` withholds the
  follower and charges no retries. The walk reached its mark in 115 ticks
  with zero misses. Removed, the visit re-planned from where the walk left
  the body and arrived 778 ticks later.
- **A blocked script walk:** a `CommandedMove` toward a mark behind an
  obstacle stood at zero velocity for 800 ticks. The walk itself never ends:
  each consumer bounds it with its own policy. Talk spacing and the pet beat
  have their own timers; the `gnu_ton` conductor ends a stride at its own
  tolerance or after twice the stride time; the encounter lure waits on its
  hazard's alignment gate. Talk spacing and the pet beat used to recompute
  arrival with the same rule and tolerance they gave the walk; they now ask
  the walk (`CommandedMove::arrived_on`). Each keeps its own time limit,
  which is that feature's gameplay policy.

Still open:
- The player autopilot's own `RouteFollower`. It was not changed.

Run with this change (2026-12-01): `ambition_platformer2d_core` lib 986,
`ambition_characters` lib 570, `ambition_platformer2d_actor` lib 595,
`ambition_conversation` lib 36. The app filters `dog visit errand
conversation companion scientist navigat roam talk` gave 50 passed and 3
ignored. Not run: the full app suite.

### Native failure path

A pending Visit or Errand can belong to a body admitted as a conversation
talker or joined participant.
[Conversation projection](../../../crates/ambition_conversation/src/hold.rs)
holds its control without pausing world simulation or removing the task.

[tick_actor_brains](../../../crates/ambition_platformer2d_actor/src/body/actors/update.rs)
excludes driven and dormant actors, but still ticks this body.
[The follower adapter](../../../crates/ambition_characters/src/brain/state_machine/nav_follower.rs)
supplies the brain's room-scaled interval to RouteFollower. Each retained
leg spends time, and timeout increments misses. The later control gate
blanks the frame. After three misses, task advice and
[Visit settlement](../../../crates/ambition_platformer2d_actor/src/body/visit.rs)
can record ExecutionFailed for movement the body was not allowed to try.

Use a conversation for this witness. Cutscene hold projection already
exempts pending visits and errands. This case also differs from ECP5's
long-slope allowance: that leg executes, but its budget omits valid travel.

### Native correction

Derive execution permission from the same authority that selects accepted
body control. Give the existing continuation the distinction between
admitted execution, temporary withholding and replacement. Do not charge
a withheld attempt's deadline or failed-maneuver count.

Continue to observe actual body state. A carrier, external displacement
or support change can invalidate the retained maneuver while control is
held. On release, re-enter from accepted state; do not replay an old jump,
dash or flight-toggle edge. Arrival may still be observed, but an owner's
cancellation and another controller's movement need explicit policies.

Keep cognition time separate from execution opportunity. Stopping the
whole brain would also stop unrelated perception and policy work.
Existing body/action time owns hitstop and dilation; navigation consumes
the admitted interval, without adding another clock authority.
Known holds can be resolved before mutation; a later control replacement
must not leave a charged attempt falsely recorded as executed.

### First acceptance and cost

Compose the existing direct dog visit with a native conversation. Hold it
beyond the three finite leg budgets, release it, and complete the same
request. Include displacement during the hold and a route that actually
tries to move against an obstruction. Only the latter should consume
bounded retries. Rewind across hold and release.

Retain the flat control's one ground preparation and zero full graphs.
No remeasurement or graph rebuild follows solely from hold/release.
Follower state remains small rollback state; reusable geometry remains
derived. No frame-time improvement is claimed without measurement.

## TR3 — Give a Visit one admitted owner

*First step landed 2026-12-01.* `Visit` now carries a `VisitOwner`:
`Life { revision }`, `Direction` or `Unowned` (tests and tools). The
admission is a declared takeover. `direction::send` (walk_to, leave_through,
form_up) and `fetch` call `life::yield_to_direction`, which drops the
life's claim and stops its plan with `LifeStop::Interrupted("direction")`.
The send then inserts a `Direction` visit. While the body carries a
`Direction` visit or an `Errand`, `live_lives` skips it: the life neither
writes nor removes the scene's work. Once `actor.release` removes them, the
existing interrupt path replans from current facts.

Life reads only its own result. `carry_out` matches `GoingTo` on place and
`Life { revision }`. `replan` and the conversation interrupt remove only a
Life-owned visit. On the scene side, `actor.arrived`, `actor.group_arrived`
and `actor.depart` count `Visit::arrived_for_direction`, so a life's own
arrival answers no scene. `actor.release` keeps its body-wide meaning. The
owner is part of the rollback probe of the `actor.visit` clone row.

A temporary native probe (not kept) used the lab at 10:03. Nikobolt was on
his life's `go_to workbench` step, and `actor.walk_to` sent him to the same
workbench under a distinct request. With the fix the life stopped as
`Interrupted("direction")`. The scene's visit arrived about 129 ticks later
and survived past the 11:00 replan, and Coulomba still did her experiment.
`actor.release` replanned the life (revision 2 → 3). With the change
switched off, the life still held `GoingTo` at the workbench. It consumed
the scene's arrival as its own step on the arrival tick, removed the visit
and went on to `claim_bench`.

Still open:
- Joining and refusal are not offered; direction always takes over.
- A scene that never releases keeps the life stopped. No shipped scene
  directs a body with a life today.
- ~~`Posed` and `Leaving` without a visit do not suspend a life.~~ Landed
  2026-12-04. `actor.pose` is now a takeover: the life stops its plan
  (`Interrupted("direction")`) and its own walk ends, and `live_lives` treats
  a posed or leaving body as directed. A temporary native probe (not kept)
  posed Nikobolt in the coil lab while he was on his 9:30 `go_to_bench`
  step. His plan stopped for direction, and he stood still over 120 ticks:
  he drifted 4 px as he came to a stop, and no step remained. Before the
  change the pose did not stop the life, which walked the posed body on.
- `actor.release` restores the catalog default brain, not the brain the
  occurrence was placed with (found by the same probe, before this change
  too). Nikobolt's catalog `default_brain` is `stand_still`, and his
  placement authors `Roam`, an override (`resolve_initial_binding` keeps the
  override as the source and the catalog preset as `default_preset`). After a
  release his life replans, `because Interrupted("direction")`, and holds a
  `go_to_bench` visit. His brain is `StandStill`, though, so he never walks
  it: 300 ticks later he had not moved. Any scene that directs and then
  releases a placed body with a brain override leaves it stranded.
  **Fixed 2026-12-04:** the first takeover (a walk, a fetch, a pose) records
  the body's autonomous source (`DirectedFrom`, rollback
  `actor.directed_from`, schema v571). `actor.release` gives a recorded
  catalog preset back as that preset. Every other source restores the
  default as before, which keeps the binding's "default preset preserved"
  contract for provocation. A temporary native probe (not kept) posed and
  released Nikobolt on his bench walk. His brain was `Roam` again after the
  release, and he did the experiment at x 1068 (the bench is at 1072).
- Result delivery to a requesting script by operation (TR4/SS8), and a
  rewind across admission and settlement.

Run with this change (2026-12-01): `ambition_platformer2d_actor` lib 595.
The app filters `scientist life nikobolt dog visit errand raid_brute told
conversation depart formation` gave 99 passed and 5 ignored. Not run: the
full app suite.

[Visit](../../../crates/ambition_platformer2d_actor/src/body/visit.rs)
contains only place and outcome. Two real producers share it:

- [Direction commands](../../../crates/ambition_platformer2d_actor/src/body/direction.rs)
  replace Visit and select a navigation brain without settling Life.
- Life records `Doing::GoingTo(place)`, recognizes its result by equal
  coordinates, and removes any Visit when it replans. Its conversation
  interruption can also remove the current Visit.

The [scientists' authored lives](../../../game/ambition_content/assets/data/npc_lives.ron)
use this path for workbench, lunch and the lab. A supported scene can
address those same bodies. No shipped scene directing the scientists
was found, and no composed native run is claimed.

A script's lunch request can replace a Life workbench request, then lose
its Visit at the next Life replan. If the replacement also targets the
workbench, Life can consume its result as the older step and remove it.
Neither destination equality nor a current Arrived flag identifies the
operation a caller may settle.

### Admission and handoff

One native admission must choose takeover, refusal or explicit joining.
For a directed takeover, interrupt or suspend the old owner according to
policy; that owner must stop writing or removing the replacement. When
direction ends, Life can replan from current facts through its existing
interruption path. Do not let both authorities continue to own the walk.

Retain enough owner/use identity for result delivery and cleanup. Existing
Life revision/step and scene/action occurrence provide caller context;
use existing native body identities for the accepted target. Repeated
updates to one command need not allocate a new use each tick. A distinct
accepted request remains distinct even when its coordinates are equal.

Keep one Visit, one advisor/follower and one body integration path. The
native owner returns its actual admission and terminal reason. A script
that requests a reply uses the existing action delivery; ordinary
fire-and-forget commands need no new mailbox entry. Retain only bounded
result associations that real consumers need.

`actor.release` is currently a body-wide imperative that removes Visit,
Leaving, Posed and Errand and restores the default brain. Keep that
published meaning explicit. Do not reuse it as an operation-specific
cancel callback that claims to preserve replacement work.

### First acceptance

Use a real scientist's GoingTo step. Direct it to a different place, then
to an equal place under a distinct request. Replan or end the prior owner
and prove that it cannot remove the replacement or earn completion from
its result. The declared takeover/refusal must be observable. Rewind
across admission and settlement. Existing independent scientists and
conversation interruption remain controls.

## TR4 — Finish story work from native results

*First step landed 2026-12-01 (walk failure only).* Two conditions read the
walk a scene sent a body on, never a life's own: `actor.walk_ended <who>`
(every live body's walk arrived, has no route, or ran out of tries) and
`actor.walk_failed <who>` (one of them failed). A required wait can now end
on either result and a `Branch` picks the arm. Both are composed from
existing beats, with no new result transport. `actor.arrived` keeps its
meaning. When it is false because the walk failed, its reason now says so
instead of "not there yet".

A temporary native probe (not kept) used the basement dog in the hub,
without its jump. A `Direction` visit went to a ledge only the jump reaches,
and a scene ran `WaitUntil(actor.walk_ended)` then `Branch(actor.walk_failed)`.
The visit ended NoRoute within 3 ticks and the scene took the failure arm.
With the presentation skipped every tick it took the same arm. The same dog
with its jump arrived after 973 ticks and the scene took the arrival arm.
In the failed runs `actor.arrived` stayed false: a `WaitUntil` on it would
not have ended.

*Workshop policy landed 2026-12-11 (Q191, ruled that day).* A required
step that cannot happen gets bounded recovery and an explicit fallback,
never a teleport. The brute's fetch and his departure walk are each tried
twice (`Attempt` with `if_late: Cancel`), then the scene's `Fail` beat ends
the run unseen; the approach walks keep the `walk_ended` staging fallback
(they face each other from where they stand). A plain `Command` is now
required: a refusal fails the run instead of passing for progress (see
[story sequences](story-sequences.md#acceptance-for-the-first-slice-ss1--ss2)).
Before this, a departure walk that failed went on to `actor.depart`, which
refuses a body that did not reach its last mark, and the scene then waited
on `actor.gone` forever.

Still open:
- An earlier request's identity: a later equal-point walk replaces the
  visit and can answer a wait still standing from the earlier one. Scenes
  wait in order, so a single scene does not hit this.
- A rewind across the result.
- The departure half's dormant-destination arm, natively (see below).

*Second step landed 2026-12-04 (departure).* A body a scene sent out
through a zone that goes through it into a live room is marked `Departed {
zone, from }`, a rollback component (`actor.departed`, schema v570). The
next direction command, or `actor.release`, clears it. Two conditions read
it:
- `actor.departed <who>`: every live body that `who` names went through. A
  bound body that retired also counts as departed, because a crossing into a
  room nobody holds despawns it. A fall leaves a fallen body, which is not
  departed.
- `actor.departure_refused <who>`: a crossing was refused (`CannotLeaveWhole`,
  `NoRoomToArrive`). The refusal stays distinct from the accepted crossing.

`boss_leaves_the_stage` now waits on `actor.departed @boss`. When another
seat keeps the green room live, the scene ends when the boss crosses, not
after the full 24 s. Witness: the REL3 test
`a_rider_sent_through_a_door_takes_its_mount_and_stands_where_it_arrived`
asks the conditions around its live crossing. Before the crossing the body
is not departed. After it, it is departed, it is not gone, and nothing was
refused. The dormant arm reads retirement, as `gone` did. It was not run
natively here, and neither was the final boss's stage.

Run with this change (2026-12-01): `ambition_platformer2d_actor` lib 595,
`ambition_platformer2d_runtime` lib 285. The app filters `cutscene
raid_brute dog_sent scene told boss_stage scientist` gave 38 passed and 2
ignored. Not run: the full app suite.

### A terminal failure is not still pending

Visit already distinguishes Pending, Arrived, NoRoute and ExecutionFailed.
`direction::arrived` reduces both failures to “not there yet.”
[answer_cutscene_wait](../../../crates/ambition_cutscene_playback/src/lib.rs)
then stores only whether the condition was satisfied; an unanswerable
binding is false too.

The [workshop](../../../game/ambition_content/assets/data/cutscenes/intro.ron)
has required WaitUntil beats for Dennis' impact mark and the brute's throw
and departure marks. A native terminal failure leaves such a wait with
no recovery arm in normal or skipped playback. This refines SS8's already
open failure policy; the retained skip cursor is correct.

Expose the outcome of the particular accepted Visit. The scene selects
abort, bounded retry or authored fallback for failure, supersession or
retirement. Do not convert those states into arrival. Keep ordinary
world-condition queries and best-effort WaitFor timeouts available;
not every condition needs a lifecycle.

The existing `command_applied` reply is valid: the direction command did
install intent. Keep that immediate application result distinct from
later arrival. Do not change every authored command to pending work.

### Departure is different from absence

[boss_leaves_the_stage](../../../game/ambition_content/assets/data/cutscenes/boss_stage.ron)
requests leave_through to the green-room door, then waits up to 24 seconds
for `actor.gone @boss`. When another seat keeps the destination live,
`leave_through_zones` transfers the boss and its custody closure.
The unique bound boss remains alive in that room; `gone` still finds it.
The scene can therefore spend the full timeout after a successful departure.
Death would make that condition true without proving the requested crossing.

Report the accepted crossing for the requested departure and origin.
Do not redefine `gone`, despawn a live traveller, or infer crossing from
a later population query. Preserve the existing native transfer and
durable-whereabouts owners. The workshop now uses a different ending:
walk to its mark, ship the case, then explicit `actor.depart`.

### First acceptance

A required workshop-style walk must branch on genuine native NoRoute or
bounded ExecutionFailed in both normal and skipped playback. A later walk
to the same point must not satisfy the earlier request. Rewind across the
result. Separately, the final boss's departure must settle in both live
and dormant destination cases while retaining the carried cohort.
Keep refusal distinct from accepted crossing. These are bounded existing
customers, not a matrix of every scene.

## Delivery order and structural limits

1. Close TR1 at commanded-walk admission and native end. Preserve the
   defeat/finale policy and no-command schedule gate.
2. Close TR2 at accepted control and the existing follower. This can
   proceed independently of Visit identity.
3. Close TR3 at Visit admission, owner handoff and result retention.
4. Use that native result in TR4. Keep scene cursor, role binding and
   action transport with their current owners.

Share the operation rules before forcing a common type. A one-axis mark
walk, an optional conversation adjustment and a required route have
different success policies. Extract a small owner/use or result helper
only where the native consumers actually share its semantics. No new
global task graph, identity allocator, per-tick dormant scan or motion
journal is needed. Keep unchanged-input preparation and flat walking cheap.

## Recommended next audit

**Cross-room autonomous travel and custody settlement.** Start with one
directed or fetching actor carrying an item. Follow its accepted departure
into a uniquely live destination, a dormant destination and an ambiguous
destination definition with more than one live instance. Inspect arrival
admission, the whole carried cohort, durable whereabouts and local replay.

The live-departure distinction above is the starting customer, not proof
that all those crossings are defective. Read the existing
[cross-room navigation](platformer-navigation-and-reachability.md),
[construction](construction-and-reconstitution.md),
[custody](item-custody-and-accounting.md) and
[relationship](relationship-endpoints-and-transitions.md) receipts first.
Preserve completed mount/capture transfer and world-commit work. Old-save
compatibility across content versions remains deferred.
