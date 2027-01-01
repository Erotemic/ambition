# From story to playable systems

**Open proposal, 2027-01-01.** Use this page to choose the next piece of
play. Use [story mechanics](story-mechanics.md#implementation-status) for
the commands and [Act Zero](act-zero.md) for the opening. The
private story repository holds scene order, character names and decisions.

This is a static comparison of the opening, main route, later branches
and selected independent adventures with engine source at `f8518a6acb`.
The examples below are proposed checks. The linked tests show the intended
behaviour of parts. A source reading cannot establish that a complete
route works or meets a frame budget.

## Where to start

1. **Game work.** The ride, the separation and the repair are scenes in
   `data/cutscenes/west.ron`. Play them as one route from an ordinary story
   save, and join what is still separate. The tests are
   `the_fight_on_the_train.rs` and `scout_and_a_companion_on_the_freight.rs`.
2. **Rendering work, independent of the route.** Try the two pictures
   in the [Rain Lab](../engine/weather-on-pictures.md#sandbox-prototype).
   Check the look before adding a lasting change to the world.
3. **World work.** Try the report and the replaceable controller below
   before building a large settlement. A false report or an unusable
   return route would spread to many scenes.
4. **Combat and travel.** Use the small independent encounters below
   to test reuse. Keep large travel work with its existing owner.

The order sets no new release gate. Each owner can stop when data and
existing systems express the scene. Record a concrete failure at the
owner before extending an engine API.

## Which changes belong in the engine?

| Need | Current limit or uncertainty | First owner and decision |
|---|---|---|
| Weather changes an image permanently | A label style and a wet sprite do not encode a change of artwork. | Rendering and content. Start with an authored transition. Add exposure state only for interrupted washes. |
| One member of a party moves | The two group travel commands select more than one body in the same room. | Room travel. Try a physical crossing. If a command is needed, bind one actor to the same request and result. |
| A machine accepts different rules after a repair | A ring has a single authored authority record. Flags can express many changes already. | Gate network. Prove a case where flags cannot select the required policy before adding variants. |
| A character can give a source for a claim | A learned flag records possession of a fact. It carries no teller or time. | Game content first. Keep evidence only for a decision that reads it. |
| A player notices a quiet event during movement | A camera target indicates framing. It gives no proof of attention. | Level design and presentation first. Check sight lines, the movement route and the available reading time. |

## Stage an event without taking control

Place a worker at a sign beside a path. Let the worker look up as the
first streak moves. Keep the path usable. Try the scene with ordinary
follow and [body attention](../../systems/conversations.md#who-looks-at-whom)
first. Use [camera framing](../../recipes/editing-a-room-in-the-game.md#frame-the-camera)
and the existing `CameraPan`, `CameraTrack` and `CameraRelease` beats
if the route hides the action. Keep any cue local to the affected view.
Release it on interruption. Never pull a distant second seat into the shot.

Compare walking through, running past, backtracking and watching from
the other side. Check once with sound muted. Preserve the readable event
without a prompt. If a later line depends on the actor witnessing it,
bind the actor and use a world observation. A camera cue alone can
neither start nor settle that consequence.

## A ride, a separation and a return

**Compose first, SM0–SM6 and SM17.** The [story mechanics tests](../../../game/ambition_app/tests/story_mechanics_land.rs)
cover riding, crossing on a car, scripted loss, waiting, travel and ability
limits in separate examples. The [railway](seamless-railway.md) already
puts the belt in one room. Use the same moving platform for boarding,
combat and falling. Leave seamless interiors to that plan.

- Place a rider and an independent traveller at the same crossing. Let
  one miss the ride. Take another train or walk back. Arrival requires a
  real crossing. An empty platform cannot advance the journey.
- In [scene playback](../engine/story-sequences.md), bind the affected
  body once. Use an `Attempt` for work that reports its actual outcome.
  Check refusal, late arrival and interruption. A command that reports
  acceptance still needs the real outcome before the next step.
- Work through a fall, shutdown, elapsed time and repair. An unrelated
  body stays on its trip. In [world facts](../../../crates/ambition_platformer2d_runtime/src/world_facts.rs),
  `world.travel_players` selects all drivers. `world.travel_party` selects
  the drivers in the source room. Neither selects one of two drivers in
  that room. Try an ordinary crossing for the falling body first. If a
  scene must request the move for one bound role, extend [scripted travel](../engine/scripted-travel-and-navigation-execution.md)
  at its existing transition request. Do not teleport the whole party.
- Reload before repair and after the lesson. Keep the original body,
  inventory and completed journeys. Only the recipient gets the new
  ability. Return on the same route with the ability already learned.

**Finish when** normal play, a missed ride and a reload all reach a
usable next action. A second seat can keep playing. Inspect the body,
journey, destination and reason for a refusal in the existing trace.
Use [train motion](seamless-railway.md) for contact defects.

## The report can arrive before the witness

**Compose first, SM4, SM5, SM9, SM16 and SM22.** Keep four answers
separate. What happened? Who was there? Who heard about it? What can this
body do now?

| Question | Read first | Smallest useful experiment |
|---|---|---|
| Did it happen? | [World facts](../../../crates/ambition_platformer2d_runtime/src/world_facts.rs) and the completed action | Refuse or interrupt the action. No completion fact appears. |
| Who knows? | [Resident knowledge](../../../crates/ambition_npc_lives/src/knowledge.rs) and [observations](../engine/world-facts-observations-and-memory.md) | Give one witness a private fact. Tell one friend. Only `news.` facts may pass through ordinary meetings. |
| What is on the map? | [Reported places](../../../crates/ambition_menu/src/map/systems.rs) and [map drawings](../engine/map-drawings.md) | Report a landmark. Leave the rest of the room uncharted. A person who knows the way can still go there. |
| Which response is valid? | [Existing reunion cases](../../../game/ambition_app/tests/the_barrow_king_keeps_a_cartographer.rs), Yarn and scene conditions | Bring the report first, rescue first, or solve the danger early. Let the traveller finish a leg while the room is unloaded. |

A camera showing an event gives no actor knowledge. Use an actual witness
or an explicit telling. `resident.tell` checks the teller's knowledge.
The scene supplies the meeting or the means of contact. Keep a mistaken belief or a withheld detail in
game data. Try one secret that a trusted recipient can disclose and a
second detail that stays private. If the recipient must name the source,
attach that source to this report at delivery. Add a shared record only
when another use needs it. Avoid a history of every actor pair, a global
morality score and an always running quest interpreter.

**Finish when** reloading between the telling and the meeting gives the
same responses. An absent witness cannot give first-hand testimony. A
report can change dialogue without changing access or the underlying fact.

## Change one part of a place

**Integration risk, SM7, SM8 and SM11.** A machine, its controller, a
checkpoint and the route beyond it can change independently. Start with
two rings and a foot route. Add a second controller at one ring.

1. Use separate placement ids for the housing, controller and obstruction.
   [Erasure](../../../crates/ambition_platformer2d_actor/src/body/erasure.rs)
   writes a placement flag. `actor.restore` clears it. The boulder case
   in the story mechanics tests covers terrain. Check live prop appearance
   separately. Removing a part need not kill an actor or undo a journey.
2. Use [gate authority](../../../crates/ambition_platformer2d_world/src/rooms/gate_network.rs)
   for the dial decision. `dial_needs`, `refuse_calls_while` and a caller
   pass cover different rules. Keep a guard's local admission separate.
   Enter a correct address without a directory entry. A refusal must name
   the actual blocking rule.
3. Try one region state with authored variants first. If the same ring
   needs a different set of rules, select a prepared authority variant by
   controller state at the existing dial decision. Preserve the ring id,
   address and travel path. A missing controller and a missing ring have
   different effects. The game supplies each rule.
4. Change control during a crossing. The proposed policy for a change
   of permission only is to finish an admitted crossing and apply the new rule
   to the next dial. For physical removal, use the transition owner's
   cancellation or safe arrival result. Keep both ends consistent.
5. Restore just one part in a different form. Keep missing equipment
   absent. Revisit after save and after a room rewind. Check two live
   instances with the same authored placement key. The current
   `erase_placement` selects live ids by placement key. Specify whether
   the change is shared or local before relying on it for an instance.

**Finish when** the collision, appearance, dial result and actual route
agree. Demonstrate an ordinary way home before each intended closure,
including a companion with different permissions. Use a small authored
route example with the [gate owner](gate-network.md). Avoid a world
reachability scan on every dial. A deliberate one-way trip remains valid.

## Other demands on the same parts

| Playable example | Start with | Extend only at this limit |
|---|---|---|
| A delayed errand while officials are busy | SM6, schedules, region flags and [resident days](../../authoring/npc-routines.md) | A wait and a real journey must observe the same deadline. If needed, save one due time and resolve it at the relevant clock or arrival event. Never tick every absent resident. |
| A crowd defends a town while one actor escapes | SM4, SM10, SM11, [navigation](../engine/platformer-navigation-and-reachability.md) and team rules | Check a rescued body, a remaining defender and an absent ally. Let named outcomes survive unload. Avoid full combat in every dormant room. |
| A powerful form cannot sustain a second action | SM3, SM12–14, [resources](../engine/composable-actor-resources.md) and [power presentation](../engine/actor-power-presentation.md) | Charge the acting body at the accepted action. Check interruption, exhaustion, possession and a second controller. Let the art read the result. |
| A hidden target changes a later hit | Ordinary hit contact, actor identity and [move capabilities](../engine/expressive-move-capabilities.md) | Try a provider rule for one pending result per actor. A whiff spends nothing. A second hit during animation sees the new result. An unrelated fight cannot change the sequence. Reveal changes visibility only. |
| An optional performance unlocks a lead | [Activities](../engine/minigame-activities.md), [note highway](../engine/note-highway.md) and SM19 | Pay once on the accepted result. Replaying stays possible. Check [simultaneous results](../triage/activity-result-order.md) before relying on a shared last result. |
| A journey leaves the surface and returns elsewhere | [Continuous flight](../engine/space-travel.md) and [local gravity](../engine/curved-surfaces-and-local-gravity.md) | Follow one rider through the frame change. Retain contact, speed and relative position. Keep the existing continuous travel decision. |

## What makes this useful to a second platformer

Use the [Engine 1.0 criteria](../vision.md#engine-10-competitive-gates)
for the Godot and Unity comparison. These are proposed demonstrations.
They give no comparative performance result.

- **Author and change it (C1, C2, C6).** In a small game, place a lift,
  a sign and a worker. Rain removes the directions. A worker who saw them
  can still explain the route. Change the sign and the worker through
  content. Reload and inspect the active placement, fact owner and last
  refusal. Record edits, rebuilds and time to the visible result.
- **Run it twice (C3, C7).** Repeat the ride with a human controller and
  an AI controller. Compare the same inputs headlessly and in the visible
  host. Rewind one room while the other keeps moving. Compare consequences
  at the same simulation tick. Presentation may differ.
- **Measure the cost (C4).** Follow [performance and iteration](../engine/performance-and-iteration.md).
  Compare the same room with the feature absent, idle and active. Vary
  visible work and dormant population separately. Record frame time
  distribution, CPU and GPU cost, residency and first-use hitch. Include
  split view and a constrained device. Investigate work that grows with
  unrelated rooms. Run these measurements when selecting an implementation.
- **Ship it (C5).** Start from the supported external consumer or
  [capability example](../../../examples/capability_demo). Package the
  small game without the flagship provider. Try desktop and web first.
  Verify controller and touch access and a readable low-cost view on the
  mobile path. Record any private imports, copied systems or host edits
  at the owning capability. One such dependency identifies the next
  product gap.

Use temporary examples where they suffice. Keep a behavioural test at the
narrowest owner of a repeatable failure. No new runtime audits, schema
surveys or permanent tests of this plan are needed.
