# Radiant NPC planning — authored lives on a replaceable planner

**State:** Initial capability built: slices 1–7 have completion receipts below.
The dormant-completion refinement and live task-ownership correction are
planned and remain separately selectable.
The proposed [settlement extension](#settlement-routines-and-activities) uses
Hobford to test routines and activities across a map redesign.
This page owns the plan for
[RADIANT-NPC-HTN](../queue.md#radiant-npc-htn--authored-npc-lives-and-replaceable-planning---done-2026-11-17).
**Related:** [agentic character runtime](agentic-character-runtime.md) (the
layering: facts → observations → goals → policy → typed action),
[world facts, observations and memory](world-facts-observations-and-memory.md),
[navigation and reachability](platformer-navigation-and-reachability.md),
[instance lifetime and persistence](../../systems/construction-and-session-lifetimes.md#lifetimes),
[hosted world experiment](../../systems/hosted-multiplayer.md) (which
machine simulates an NPC).

## The question

Civilian NPCs should keep schedules, share places and objects, react and
replan, and go on living while no player is in their room. The content for
that (who goes where, when, and why) must be authored as data a game can
change without recompiling the engine host. Which planner does that, behind
which boundary, so that the planner can be replaced (by a utility scorer, a
scripted fallback, or later an LLM-backed policy) without touching the actor
and world crates?

**First customer:** Nicholas and Coulomba Tezla, who share the Eureka coil
lab (`game/ambition_map_assets/ambition_content/generators/eureka/eureka_coil_lab.ron`; both are
placed there today with `brain_override: "stand_still"` and their own
dialogue, `eureka_nikobolt` and `eureka_coulomba`).

## What the tree already has (surveyed 2026-11-10)

| Need | What exists | Where |
|---|---|---|
| A clock for schedules | `DayClock` and the game-authored `DayCycle` (morning, day, evening, night); rollback state that stops while paused | `ambition_time::day`, Ambition's cycle in `ambition_content::day_cycle` |
| A goal given to a body from outside | `Errand { fetch: SimId, outcome }` with `Pending` / `Done` / `Refused(NoRoute \| Gone \| HandFull)`, rollback state | `ambition_platformer2d_actor::body::errand` |
| Going somewhere with the body's real movement | the in-room surface graph and flight map, the `NavAdvice` the advisor writes, the `Roam` brain that follows it | [navigation](platformer-navigation-and-reachability.md#the-first-slice-a-surface-graph-a-brain-can-follow-2026-10-09) |
| Going to another room | an errand body crosses a zone into the next live room (`cross_on_errands`); into a room that is not live it leaves through its `Placed` whereabouts row and is rebuilt there when the room is live again | `body::errand`, [the cross-room slices](platformer-navigation-and-reachability.md#the-cross-room-slices-a-character-fetches-an-item-from-another-room-design-2026-10-09) |
| Facts a plan can test | `world_facts`, `WorldFactConditionsPlugin`, `WorldMemory`, `PerceptionMemory` | [world facts](world-facts-observations-and-memory.md) |
| A typed action to carry out | `ActionRequest` in `ActorActionMessage` | [agentic runtime](agentic-character-runtime.md#current-state) |
| A policy seam | **closed**: `CharacterBrainTemplate` is a nine-variant enum; a new policy is about ten edits in two crates and cannot come from a game crate | [agentic runtime](agentic-character-runtime.md#current-state) |
| An HTN library | `crates/ambition_htn` since 2026-11-10 (slice 1, below); no third-party one | — |

So a planner here sits **above** errands and navigation: it picks the next
task, and a task becomes an errand-like goal on the body that the existing
brain and advisor carry out. It does not move bodies itself.

## The boundary to build

```text
authored domain (data: tasks, methods, preconditions, effects, schedules)
        ↓ loaded and validated outside the tick
planner core (engine-independent; no Bevy types)
   input:  a typed world-state snapshot for one NPC (facts it may know)
   output: a plan = [primitive task], with the method chain that chose it
        ↓
executor (Bevy, in the simulation)
   each primitive task → a typed goal on the body (go to place, use object,
   wait until, say line, fetch item) → existing brain / errand / navigation
   reports Done / Refused(reason) / Interrupted → replan
```

Rules the boundary keeps:

- **The planner reads facts, never the `World`.** Its input is a value built
  by the executor from world facts, memory and the clock; the same input
  gives the same plan, so a rewind or a replay replans to the same tasks.
- **The plan is rollback state, the planner is not.** What an NPC is doing
  (current task, its goal on the body, the plan's remaining tasks and a plan
  revision) is simulation state; the planner runs only when the executor asks
  for a plan, and its result is consumed on that tick.
- **A smart object is a fact with a claim.** An exclusive affordance (the
  workbench) is reserved by one NPC at a time through a typed claim in the
  simulation, not by the planner's belief; a lost claim is a `Refused` that
  causes a replan.
- **Offscreen life has an explicit schedule policy.** An NPC in a room that
  is not live is not simulated frame by frame. Its planner proposes tasks;
  the declared dormant executor admits placement and decides which tasks
  completed within the available time. Its row carries those outcomes.
  Schedule placement and aggregate object hours can remain approximations,
  but a selected plan alone does not prove every predicted effect occurred.
  See the dormant-completion refinement below.
- **Explainable.** The executor keeps the method chain and the failed
  preconditions of the last plan, for a headless inspector and for dialogue
  ("why are you here?").
- **Replaceable.** The executor depends on a `Planner` trait (snapshot in,
  plan out). HTN is the first implementation; a utility scorer or a scripted
  schedule is a second, chosen per character by data.

## Slices

1. **Compare, then choose the core.** One benchmark domain (the two
   scientists' day: arrive, work at the bench, eat, talk, go home), authored
   in each candidate: `bevy_htn` authoring, `bevy_bae` execution, and a small
   standalone HTN core with no Bevy types. Measure: authoring as data (no
   compile), determinism (same input, same plan), planning time per NPC,
   explanation available, and how much of each depends on Bevy internals.
   Record the result here and choose. The executor contract above stands
   whichever wins.
2. **One NPC, one room, a schedule.** Nicholas follows an authored day in the
   coil lab through the executor and the existing navigation brain. Witness
   (app_it): at each phase boundary he goes to the authored place and does
   the task; a control NPC with no domain stands still; the same run under a
   sync test replans to the same tasks.
3. **Two NPCs, one exclusive workbench.** Both want the bench; one claims it,
   the other replans to another task and takes the bench when it is free.
   Witness: never two users at once, both get a turn within the day, and the
   claim survives a rewind.
4. **Interrupt and replan.** A player interaction, a blocked route or a
   removed object interrupts the current task; the NPC replans from the new
   facts. Witness for each cause, with the reason the inspector shows.
5. **Offscreen and re-entry.** Leave the lab for half a day and come back:
   each scientist stands where the schedule says, with the facts their tasks
   would have set. Save, reload, and the same holds. Witness against the
   schedule, not against a recorded run.
6. **Change a policy without a host compile.** Edit the domain file (a new
   task, a moved time) and reload; the NPC follows the new plan in the
   running build. This is the acceptance's no-compile clause.
7. **Hosted authority.** Once the [authority experiment](../../systems/hosted-multiplayer.md)
   chooses, NPC plans run where the world is authoritative. Under GGRS the
   plan state is rollback state already (slice 2's sync test); under a hosted
   world the guest receives the NPC's body and current task, not the planner.
   Done: the experiment chose the hybrid (NA-4), and the plan row is this
   slice ([plan row, 2026-11-13](../../systems/hosted-multiplayer.md),
   witness `a_hosted_guest_holds_the_hosts_lives`).

## Slice 1 result (2026-11-10): a standalone core

The two published candidates were read at their sources (`bevy_htn` 0.0.1,
`bevy_bae` 0.1.0); neither builds against this tree's Bevy 0.19, so each is
judged by its design. The third candidate was built and measured.

| | `bevy_htn` 0.0.1 | `bevy_bae` 0.1.0 | `ambition_htn` (built) |
|---|---|---|---|
| Bevy | 0.15, whole `bevy` | 0.18 (`bevy_ecs`, `bevy_app`, `bevy_reflect`) | none (`serde`, `ron`) |
| Domain as data, no compile | yes: a pest-parsed `.htn` text asset | no: Rust bundles; conditions and operators are systems | yes: RON, validated when read |
| Planner input | a `Reflect` `Component` state | properties on entities, read from the `World` | a `Facts` snapshot (`BTreeMap`) |
| Determinism | plan ids from `rand::rng()` | depends on entity and system order | a pure function; ordered maps, no RNG or clock |
| Explanation | the plan's task ids | debug logging | each step's method chain, and every method set aside with the first condition that failed |
| Execution | `bevy_behave` trees as operators | operator systems | none: a step is an `Action` (verb, target) the executor turns into a goal on a body |
| Planning time | not measured (does not build here) | not measured (does not build here) | 4.86-4.88 us per plan, release, the benchmark domain over 24 hours x 2 scientists |

**Choice: `ambition_htn`.** It is the only candidate that meets the
boundary above as written: facts in, plan out, no `World`, no Bevy type, the
same plan on every peer. `bevy_htn`'s text authoring is the idea worth
keeping, and the RON domain keeps it in the format the rest of the content
uses. The executor contract is unchanged.

The benchmark domain is `crates/ambition_htn/tests/data/eureka_scientists_day.ron`:
one domain, each scientist's hours as their own facts, so Nicholas (8-12-18)
and Coulomba (10-13-20) keep different days. Witnesses
(`tests/scientists_day.rs`): each follows their own hours; a taken bench is a
different plan whose explanation names the method set aside and its failed
condition (control: a free bench); the same facts give the same plan; a domain
naming an undeclared task is refused by name; a domain that recurses forever
stops at its budget. Run the measurement with
`cargo test -p ambition_htn --release -- --ignored --nocapture`.

What slice 1 does not settle: where a game's domain file lives and how it is
reloaded (slice 6), and the executor's verbs (slice 2).

## Slice 2, first part (2026-11-10): a body sent to a place

The executor's `go_to` needs a goal that is a place, not an item. `Visit
{ place, outcome }` (`body::visit`, rollback state, `actor.visit`) is the
errand's sibling: the navigation advisor answers it with the same sight
(`ErrandSight::At`, the feet point on the surface under the place, or
`NoRoute` when no surface the body gets to is under it), a navigating brain
goes there with the body's own movement, and `settle_visits` ends it
`Arrived` when the advisor says the body stands at the brain's goal, or
`NoRoute`. A pending errand comes before a visit. In-room only.

Witnesses (`game/ambition_app/tests/a_dog_sent_to_a_place.rs`): the basement
dog sent to a surface only its jump reaches arrives with its feet at the
place, and without its jump refuses the same place where it stood. Its own
sync test (a visit given from inside the timeline resimulated to the same
world) was cut 2026-11-10 to save 141 s of suite time: a visit under a sync
test is witnessed by slice 3's bench hand-over.

## Slice 2 (2026-11-10): Nicholas lives his day

The executor is `body::life` (engine; the actor crate). A game publishes a
`LifeBook` (domains, a life per character id, and how long each verb holds a
body); Ambition's is the pack file `data/npc_lives.ron` (schema `npc_lives`,
owned by `ambition_content_schemas`, published at startup and again by a
content reload, so an edited domain is the next plan's domain with no Rust
build). A body whose character has a life gets a `Life` (rollback state,
`actor.life`): its domain's name, its facts, the plan's remaining steps, what
it is doing, a plan revision, and why the last plan stopped short.

- **Plan on each new hour.** The `hour` fact is the whole hour of the
  `DayClock`; the planner runs on the tick the hour changes, from the body's
  facts. A plan that ends early waits for the next hour.
- **`go_to <place>` is a `Visit`.** The place is what the body's room names:
  the room's own name (the body is there), else the first authored thing of
  that name: a sign, a placement, a prop, a door. A name the room lacks stops
  the plan with `NoPlace`; a visit refused for want of a route, `NoRoute`.
- **Any other verb holds** for the hours the book says (`holds`), or is done
  the tick it starts.
- **A step done makes its effects facts** (`Domain::apply_step`): the next
  plan starts from what the body did.
- **The brain goes only where it is sent.** `keeps_to_its_tasks` is a `Roam`
  preset with no company and an endless rest, so the advisor's visit is the
  only place it goes.

The coil lab names its places with signs (generator
`game/ambition_map_assets/ambition_content/generators/eureka/make_specs.py`): `workbench` ("COIL
No. 27", at the bench) and `lunch` ("LUNCH. NAPKINS: 18", by the crate);
home is out of `lab_door`.

Witnesses (`game/ambition_app/tests/nikobolt_lives_his_day.rs`): from 11:30
Nicholas walks to the bench and does an experiment there (his facts count
it and the bench is released); at noon a new plan sends him to the crate,
where he eats; Coulomba, with no life, does not move (the control). His
morning under a sync test (202 s) was cut 2026-11-10: slice 3's bench
hand-over resimulates the same walk, claim, experiment and release.

Not yet (both done since: review 2026-11-10, findings 2 and 3): a fact that
turns over with the day (`ate`), and `say` as a spoken line.

## Slice 3 (2026-11-10): two scientists, one bench

Coulomba has a life too (10-13-20), with the same domain. Three things were
added to the executor:

- **A claim is simulation state.** `claim <thing>` takes the thing for one
  body in its live room (`Life::claim`); `release` lets it go, and so does a
  replaced plan. A claim on a thing another body holds is lost: the body
  plans again at once, from what it now sees, and its life keeps why
  (`Life::because`, `LifeStop::Taken`).
- **Facts read from the world.** A life row names what it observes:
  `Free(thing)` (no other body in the room holds it) and `Present(character)`
  (a body of that character is in the room). They are written into the
  facts when the body plans, so `bench_free` and `partner_here` are no longer
  the body's beliefs.
- **A spent plan replans on what it sees.** A body whose plan is spent plans
  again when an observed fact differs from its facts: the one who read notes
  takes the bench once it is free.

Bodies are looked at in the order of their character ids, so of two claims
on one tick the first is a fact of the cast, not of query order.

Witnesses (`game/ambition_app/tests/two_scientists_share_one_bench.rs`), from
10:05: no tick has two holders or two users of the bench; Nicholas arrives
second, finds it taken (10:09) and plans `read_notes` instead; Coulomba's
experiment ends at 10:23 and Nicholas's, at the bench he took when it was
free, at 10:39. Under a sync test the bench passes from one holder to the
other with the session healthy. Slice 2's witness now runs at 9:30, before
Coulomba is in, with Dmitri (no life) as its control.

## Slice 4 (2026-11-10): interrupt and replan

Three causes stop a plan, and each time the body plans again from the new
facts, its life saying why (`Life::because`):

- **A conversation.** `interrupt_talked_to_lives` stops the plan of the body
  `ActiveConversation` names as its talker: it lets go of its claim and its
  walk (`LifeStop::Interrupted("conversation")`). It runs outside the
  gameplay gate, because a conversation puts the game in dialogue and the
  gated executor does not run then (measured: the gated version never saw the
  conversation). When the conversation ends, the body plans again.
- **No route.** A refused visit (`NoRoute`) plans again at once and leaves
  `unreachable:<place>` among the facts until the next hour.
- **A place gone.** A place the room no longer names (`NoPlace`) does the
  same with `absent:<place>`.

A domain reads those facts (the scientists' `use the bench` method requires
neither), so the replan chooses another way. The same failure twice in a row
waits for the next hour, so a domain that ignores the fact does not plan
every tick; an interrupt always replans.

Witnesses (`game/ambition_app/tests/a_scientists_plan_is_interrupted.rs`):
talked to on his way to the bench, Nicholas stops, stands while they talk,
then plans again (because of the conversation) and does the experiment at
the bench; stood on the east gantry with no movement, his visit is refused
and he plans to read notes (because `NoRoute("workbench")`, with
`unreachable:workbench`); with the bench sign removed from the room he plans
to read notes (because `NoPlace("workbench")`, with `absent:workbench`).

## Slice 5, first part (2026-11-10): offscreen and re-entry

A body in a room that is not live is not simulated. `LifeLedger` (rollback
state, `actor.life_ledger`; cleared when a session activates) keeps each
character's facts and the hour it last planned while its body lives. A body
built again in a room that comes back takes its life from its row and
catches up by schedule arithmetic:

- each whole hour it missed is planned and the steps' effects applied, with
  no walking. An exclusive thing is arbitrated by schedule, not simulated
  (review 2026-11-10, finding 8): each thing has the hour to give, a plan
  books the holds of its steps between its claim and its release, and the
  bodies that catch up on one tick book in character-id order (the same on
  every peer). A body sees the thing free while the hour has time left, and a
  plan that would overrun the hour plans again with it taken
  (`plan_an_hour_away`; unit test `bodies_away_share_a_thing_by_the_hours_it_has`).
  The booking is never overrun: a body with no `Free` of the thing, or whose
  planner claims it although told it is taken, has no plan that hour and
  nothing it would have done is applied (review 2026-11-10, second pass;
  `a_plan_that_would_overrun_a_thing_is_never_booked`). It counts hours, not
  intervals: two quarter-hour uses fit in an hour without deciding which came
  first, so it bounds the sum of uses and is not a timetable.
  The booking outlives the tick (2026-11-10): the ledger keeps it
  (`LifeLedger::bookings`, by the room's definition id, since a rebuild
  changes the live instance), so a body that comes back on a later tick
  books against the hours the earlier ones took
  (`a_body_back_on_a_later_tick_books_against_the_earlier_ones`, whose control
  with no ledger double-books). Hours older than the longest catch-up (a
  week) are forgotten. The bookings are in the save (2026-11-10, save v8,
  `PersistedBooking`, hours in thousandths so the save keeps `Eq`): they
  ride the lives' mirror and restore, so a body catching up after a load
  books against the hours the saved lives took
  (`the_bookings_come_back_from_the_save_as_they_went`). A live holder's hours are booked too (2026-11-11): a body that held a
  thing while live has that time booked for the bodies that catch up an hour
  away, measured as the time held (not the whole hour: a five-minute sit
  books a twelfth of it). `Life::held` keeps the thing and since when; the
  time is booked when the claim ends or changes, and up to the hour's start
  when the hour turns, so the ledger (and its save mirror) is written at
  those moments, not every tick (`book_the_hold`,
  `a_live_hold_is_booked_for_the_time_it_held`). A hold whose body leaves
  the room or is despawned before it ends is not booked;
- the current hour is planned and its leading `go_to` steps are done at once;
- the body is put at the last place its schedule sent it
  (`put_returning_lives`), and the rest of the plan runs live.

A catch-up plans at most a week of hours.

Witness (`game/ambition_app/tests/a_scientist_away_is_where_the_schedule_says.rs`):
the player leaves the lab at 9:30 (the lab is not live: nobody in it is
simulated) and comes back at 19:30. Read against the schedule: Nicholas
(8-12-18) has gone home (he stands at the lab door, x 64 against the door's
64), has eaten, and did an experiment in each working hour (7: 10, 11, 13-17);
Coulomba (10-13-20) is at the bench (x 1072) at work, has eaten, and did 8
(10-12, 14-18).

## Slice 5, second part (2026-11-10): the lives in the save

The save keeps the ledger (`lives`, save version 6: each character's facts as
the planner's RON text and the hour it last planned in). Like every durable
family, `persist_lives_to_save` mirrors it once a loaded save is applied,
`restore_lives_from_save` puts it back on the tick the loaded save is applied
(and gives a life that attached before the restore its saved row, so a fresh
life is not written over the saved one), and a New Game clears it. A death
keeps it, as it keeps flags and quests.

**The clock in the save (2026-11-10, save version 7):** the save keeps the
day clock (`day_clock`: the day and whole seconds), written once an hour by
`persist_day_clock_to_save` (not each tick, so the save is not marked
changed every frame) and put back by `restore_day_clock_from_save` before the
lives are, on the tick a loaded save is applied. A session started from the
save goes on at the hour its lives planned in. Before, it went on at the
cycle's start hour with the saved facts, so a life planned in at 9:30 met an
8:00 clock. The witness below also asserts the hour: the save's clock reads
9.5, the session from it is within half an hour of it, and the control
session is at its start hour; with the restore disabled it read 8.02.

Witness (same file): Nicholas's experiment at 9:30 is in the save; a session
started from that save builds him with it (1 experiment); a session started
without it builds him with none (the control).

## Slice 6 (2026-11-10): an edited life in the running game

The lives are pack content (`data/npc_lives.ron`), so a content reload
publishes an edited book with no Rust build. Witness
(`game/ambition_app/tests/a_life_edit_reaches_the_running_game.rs`, the
shipped visible composition in the coil lab): as shipped, Nicholas's plan at
eleven is "a working day"; an edit moving his lunch to eleven, compiled into
a candidate pack in memory and published by `request_reload`, makes his plan
at eleven "lunch". The reload prepares the session again, so the lab and
Nicholas are built anew from the edited pack (measured: another entity).

A life row now separates `authored` facts (the hours, read from the book
each time the body plans and never kept as its own) from `facts` (what it
starts with and changes: `ate`, `experiments`). Slice 5 needs that split: a
body rebuilt with facts restored from a ledger must not carry an hour the
book no longer states.

Saving the file in a running build that reads its content off disk asks for
the same reload: `content_watch` watches every source the pack declares, the
lives file among them (not witnessed for this family on its own).

## Review fixes (2026-11-10)

A source review of the slices above found lifecycle gaps. Fixed:

- **The second day.** `ate` and `talked` were set once and never reset, so
  from day 2 the scientists never lunched or talked again. A life now
  authors `daily` facts (`npc_lives.ron`): each takes its authored value on
  the first plan of a new day, in the live executor and for each midnight an
  offscreen catch-up crosses. The planner stays generic; the content says
  what recurs. Witness: `nikobolt_works_at_his_bench_and_lunches_at_noon`
  now lunches on day 2 too (without the reset it fails: he is still fed).
- **Verbs that did nothing.** `say`, `use` and `rest` fell into a branch
  that held the body (or did nothing) and then counted the step done.
  Now: `say <topic>` speaks the line the life authors for the topic
  (`lines`, a speech bubble over the body, the same message the ambient
  barks use) and stops the plan with `NothingToSay` when there is none; a
  verb must be one the executor carries out (`go_to`, `claim`, `release`,
  `say`) or a timed task declared in `holds` (`use`, `rest`), and any other
  stops the plan with `Unsupported` instead of passing. The schema refuses a
  domain whose verb is neither and a life with no line for a topic it says.
  Still open: `use <thing>` is a timed task at the place, not an interaction
  with a world object; NPCs have no object-use path yet. Witnesses:
  `two_scientists_take_turns_at_one_bench` (both lines heard, `talked` set),
  `npc_lives::tests` (the two refusals).
- **Work every tick for nothing.** The ledger cloned every life's facts
  each tick to compare them, and the save mirror wrote every row to RON
  each tick before comparing. Now the ledger compares in place and clones a
  row only when it changed, and the mirror serializes only on a tick the
  ledger was written or the save was applied.
- **The planner behind a contract.** The executor called `Domain::plan`
  and the actor crate depended on `ambition_htn`. Now
  `crates/ambition_life_planning` is the contract (facts, values, actions,
  steps with their reasons, an explained refusal, and `LifePlanner`: plan,
  and apply a done step's effects); `ambition_htn::Domain` implements it,
  and the executor holds `Arc<dyn LifePlanner>` per domain and depends on
  the contract only. Navigation and the verbs' execution do not change with
  the planner. A second planner (utility scoring) implements the same trait.

## Live task ownership under authored direction

**Source review 2026-11-29 at `fd607443742c`; no native run.**
*First step landed 2026-12-01: `Visit` names its owner (`Life { revision }`
or `Direction`). Direction stops the life (`Interrupted("direction")`) and the
life leaves a directed body alone until `actor.release`. A native lab probe
showed the old equal-place consumption and its absence; see TR3.*
[TR3](scripted-travel-and-navigation-execution.md#tr3--give-a-visit-one-admitted-owner)
follows two existing producers into Visit. The record holds only place and
outcome. `direction::send` replaces it and selects a navigation preset.
Life continues to own `Doing::GoingTo(place)`; `carry_out` recognizes
the result by equal coordinates, while `replan` removes any current
Visit. Conversation interruption can remove that record too.

A supported script can direct Nicholas or Coulomba while a daily go_to
step stands. A different destination can lose its Visit at the old plan's
next replan. An equal destination can have its new result consumed as
the old step's completion. The scientists and direction commands are
current native customers; no shipped scene directing those scientists
or new native reproduction is claimed.

Give Visit one admitted owner/use. At a directed takeover, interrupt or
suspend the old Life step under a declared policy, or refuse the request.
Explicit joining is another possible policy; coordinate equality is not
joining. An old replan, interruption or completion may remove only its
own operation. On release, Life uses its existing replan path and current
facts. Keep its planner core, daily claims and dormant LIFE1/LIFE2 rules
separate from this live execution correction.

Use existing Life revision/step and scene/action occurrence for requester
context, plus existing native body identity. Reuse the advisor, follower
and movement kernel. Preserve bounded result delivery only for actual
subscribers; do not add a general task registry or a mailbox per daily step.
The body-wide `actor.release` command keeps its explicit meaning and
must not masquerade as cancellation of one operation.

First acceptance: replace a real scientist's GoingTo request with a
scripted request to a different point, then an equal point. Replan or
end the old owner; its cleanup cannot erase the replacement, and the
replacement's result cannot earn the old step's effects. Rewind across
handoff and result. Keep the existing conversation-interruption and
independent-scientist receipts.

## Dormant completion — execute a supported prefix of the plan

The executor admits an ordered prefix of a missed-hour plan. A partial
timed step consumes capacity. The executor requires a valid local
destination and suspends a historical evaluation if its observations
need evidence that the world did not keep. An explicit author setting
allows the two lab routines to estimate past presence from the current
room. Native furniture and work still require a live body.

### Why this is an execution boundary

[`LifePlanner`](../../../crates/ambition_life_planning/src/lib.rs) proposes
steps. The [HTN search](../../../crates/ambition_htn/src/plan.rs) applies their
effects to predicted facts while searching. The executor calls `step_done`
only when it decides that a step completed. That call is the boundary
between a predicted fact and a settled local outcome.

This review recorded the following behavior before the correction:

| Owner in [`ambition_npc_lives::life`](../../../crates/ambition_npc_lives/src/life.rs) | Current decision |
| --- | --- |
| `carry_out`, `hold` | A walk needs a valid place and `VisitOutcome::Arrived`; a timed step completes only when due |
| `live_lives` | A new hour replaces the old plan before `carry_out` settles it |
| `catch_up` | Every step of each missed-hour plan receives `step_done` |
| `held_by`, `plan_an_hour_away` | Check hours per claimed object, but no total sequential actor-time budget |
| `facts_to_plan_by` | Historical `Free` uses hour bookings; historical `Present` reads who is present now |

The [schema](../../../game/ambition_content_schemas/src/npc_lives.rs) accepts
finite nonnegative hold durations. A valid plan can claim A, work for 0.75 h,
release A, then claim B and work for 0.75 h. Each object fits its hour, so
catch-up credits both completions. One actor has completed 1.5 h of sequential
work within 1 h. Live execution cannot do that even with travel time ignored.
An unclaimed timed step bypasses object budgeting entirely.

There is also a destination boundary. Live `go_to` refuses a missing place.
Missed-hour catch-up applies all its effects without that check. Current-hour
leading walks also finish before `place_named` resolves their final location.
Failure can leave no placement but keep facts that claim arrival. Omitting
path simulation does not justify completing an unavailable destination.

The shipped [scientists](../../../game/ambition_content/assets/data/npc_lives.ron)
use local `ate`, `talked` and experiment-count facts. This audit has not shown
duplicated items or world production. Their existing completion boundary
needs correction before the planned real object-use path inherits it.

### LIFE1 — bound completion by the actor's admitted interval

Keep the existing hourly schedule policy. Give dormant execution one actor-
time budget in existing `DayClock` schedule hours for the interval it
represents; this is not the body-action clock from ACT2. Evaluate a finite
ordered prefix of steps using their existing semantics and declared
approximation. Apply
local completion effects only for steps that completed. A declared hold is
a valid timed activity; it does not need a new operation catalog.

Object capacity and actor time are independent constraints. In the example,
A completes after 0.75 h. B consumes the remaining 0.25 h, with no completion
effect. Book B's consumed 0.25 h and release it when the hourly policy cancels
the suffix. Do not book the requested full 0.75 h, or lose the consumed time
because the task did not finish. An earlier refused place or claim must not
reserve the unused suffix's capacity.

Replace whole-plan upfront booking with admitted-prefix booking. Keep the
current deterministic actor order and aggregate-hours rule. This is still
not a timetable or a claim of exact equivalence to all live interleavings.
Shared booking authority remains with
[causal world commit](../../systems/hosted-multiplayer.md#consequences-that-leave-a-room); do not add another ledger or
extend shared-store subtraction as the solution.

Set one exact-boundary convention: a completion due at the hour cut settles
before hourly replacement, unless the activity explicitly declares expiry
as cancellation. Use the same convention live and dormant. The current
new-hour-before-`carry_out` order can discard a due completion; this is an
intentional ordering correction, not an incidental `<=` change. At a tick
that crosses the hour, settle old-step work only through that exact cut.
Calling all of `carry_out` with the tick's later `now` could complete work
due after the cut or start the suffix that the hourly policy discards.

Cancellation at an hour or demotion boundary remains a valid first policy.
Settle the consumed interval and claim usage, then cancel the unfinished
activity and replan when eligible. Persistent continuation is separate work;
this slice requires no new durable activity cursor or save schema.

### LIFE2 — admit placement and historical inputs before their effects

Resolve each named schedule destination before granting its placement or
completion effects. Stop at the first refused step under the selected
policy. Checking only the final place lets a later valid target hide an
earlier failure. Preserve the completed prefix and its spent capacity.

An author can permit schedule placement without a physical route. State that
meaning: it establishes the admitted placement, not a successful native
`Visit`. Native movement still requires its native completion result. Do not
run a second hidden physics world to prove the schedule approximation.

A historical `Present` question needs a stated source. Use supported calendar
or retained facts, an explicitly selected current-snapshot approximation,
or suspend/refuse the offline evaluation whose required input is unavailable.
The current scientists may keep a declared reconstruction-time presence
approximation; the inspector must name it as such. Do not silently call it
past knowledge. Missing historical evidence must not become `false`, since
a negative condition would then claim absence. No general observation
journal is required for this customer.

**2026-11-22 source refinement:** simply omitting an unavailable fact does
not make this safe. [`ambition_htn::plan::holds`](../../../crates/ambition_htn/src/plan.rs)
currently makes `Ne` true when either operand is missing. Refuse/suspend
the affected historical evaluation before that Boolean comparison, or carry
the unavailable verdict through the supported condition path. Do not change
all ordinary HTN inequality semantics incidentally. Include a missing-history
negative arm in LIFE2's existing witness.

When real `use` is implemented, its domain's admission and completion decide
world effects. The planner's predicted postconditions are not authority to
spend an item or alter a machine. Keep that future operation above the same
native interaction seam used by scripts and other controllers. Do not make
it a prerequisite for correcting the current timed activities.

### First implementation and proof

Use one existing scientist with two stationary timed work steps to expose
actor time. Keep other NPCs and observation-triggered alternate plans out of
that witness: idle replanning on a released claim is a separate scheduling
question. Assert completed local facts and consumed object hours, including
the partial final step. Retain the existing two-scientist booking case as
the narrower aggregate-capacity control.

Use the existing returning-life path for a missing destination, and cover
the selected exact-hour convention in the same elapsed-execution helper.
The current live `NoPlace` test does not exercise dormant completion.
Inspect which observation source was used for one past-hour condition.
Do not demand equal trajectories, a new planner benchmark, or a full NPC
population test for these boundaries.

**Remove:** unconditional all-step completion in the migrated catch-up road,
whole-plan reservations for an unexecuted suffix, and arrival effects before
destination admission. Keep the pure planner, current `Life`/ledger owner,
hourly policy and cheap schedule placement. The
[open-world activity contract](open-world-runtime-and-residency.md#activity-policy-and-deterministic-inputs)
owns the larger suspension/reconstruction choice.

## Settlement routines and activities

The [Hobford pilot](../game/hobford-polish.md#resident-routines) uses a
place registry for home and workplace assignments. A place supplies an
arrival anchor and its preferred activity slots. A role can follow another
resident's assignment. [Autonomous character travel](../../systems/character-journeys.md)
carries a `Journey` across rooms with `Visit` and native crossings.
The same systems must support other settlements.

### Resident and place identity

Use the [resident authoring guide](../../authoring/npc-routines.md) to
bind schedule roles to named map anchors and publish personal knowledge.

- Give each named resident a stable ID independent of its LDtk placement.
  Use that ID to keep its life and to find its current body occurrence.
  Several occurrences can use the same character definition.
- Put household membership, work assignments, relationships, and routine
  preferences in game data. A routine can ask for its own bedroom, its
  assigned workplace, a local market, or a known person's residence.
- Give each place a stable ID. LDtk binds the place to rooms and entrances
  and marks where bodies can do activities. A place can include several
  rooms or floors. A map edit can move the bindings while the resident and
  place IDs stay the same.
- Save durable changes such as a move to a different home or a change of
  employer. Keep the resident's logical whereabouts and active intention.
  Resolve a journey again if the map bindings change. Put a returning body
  at a valid point for its last known place or route leg. If the place no
  longer exists, use an authored fallback and report the failed binding.
- Resolve the place first, then find an available activity slot the body can
  reach. Use `EdgeExit` for outdoor room joins, doors for building thresholds,
  and the shared navigator for steps and platforms. Check the route for the
  resident's body and movement abilities. Prefer ordinary walking routes.
  If a destination is closed, occupied, or out of reach, the routine can try
  another slot or route, wait, or select a different activity.
  See [Level connections](../../concepts/level-connections.md).

### Time, company, and story

Use broad time windows for work, meals, and rest. Let a resident choose an
available activity during free time and keep it until it ends, conditions
change, or a higher-priority commitment needs the body. Use stable ordering
and deterministic variation. Reuse HTN methods for activity choice and
recovery. Decide from events and time windows so the planner can stay idle
between decisions.

For an initial shared activity, available residents can meet at a table or
stop to talk. Confirm that the participants and any required seats are
available before the activity starts. Use authored relationships for planned
visits and invitations. A greeting can occur without changing a relationship.

RON owns routine data. Rust owns destination resolution, slot reservations,
execution, and outcomes. Yarn and Rhai can request a temporary story override
through the same action owner. Follow the [travel ownership
contract](scripted-travel-and-navigation-execution.md#tr3--give-a-visit-one-admitted-owner).
When the override ends, plan from the resident's current place and time.

Use [witnessed harm](../game/reactive-characters-and-dialogue.md#hobford-residents-who-witness-harm-to-a-friend)
as an input to routine interruption and later decisions. Pass the
observer's admitted knowledge and disposition to the planner. The
[observation and memory plan](world-facts-observations-and-memory.md#a-later-incident-customer-must-choose-what-survives)
owns how a character learns and retains that information. The
[local response policy](world-facts-observations-and-memory.md#witnessed-actions-and-local-response)
can interrupt a routine when an immediate threat needs the body. Replan
from the outcome when the body can resume its routine.

### Furniture, poses, and tasks

Give a usable object one or more slots. A slot specifies the activity, an
approach point, the body contact point and facing, and the space needed to
enter and leave. A chair has one seat. A bench can have several seats. A bed
has a lying position and an accessible side. A workstation has a position
and can specify where hands or tools contact it. Body size and available
poses help determine which slots the body can use.

The native body action approaches and claims the slot, checks entry, and
starts the activity. It owns the occupied state and the result. On exit or
interruption it releases the claim and gives the body a clear path to
resume movement. Check what happens when furniture breaks, a quest takes
control, or another body wants the same slot. Reuse the body action for
resident, player, and story control.

Author entry, loop or hold, and exit poses. A chair or bench needs sit
down, seated idle, and stand up. A bed needs lie down, sleep, wake, and get
up. A workstation needs a task pose, visible work, and a return to ordinary
movement. Use the existing character animation and rig publication paths.
Share activity names and pose roles. Author the contact and motion for
each body form that needs it. Check feet and seat contact, lying position,
facing, hand or tool contact, and space to leave at game scale.

The Drover's Rest seats use placed props. The prop art gives the
`contact:approach` and `contact:seat` frame anchors. The chair pose gives
the `seat` landmark under the body.
Use the prop's position, size, and orientation to put its contacts in the
room. Align the seated drawing to that contact. Keep the body's movement
position at the approach so it can stand and walk from the floor.

Kit's bench supplies `contact:approach` and `contact:work`. A routine can
walk to the prop, claim it, and start `work` when the feet reach the
approach. The actor faces the work point and keeps its feet on the floor.
Author the hand motion for the receiver and body form together. Reuse
the same contact resolver that places the inn's seats.

Kit's cot supplies `contact:approach`, `contact:pillow`, and
`contact:foot`. Kit and Scout use the same furniture action and claims.
The body's head landmark aligns with the pillow through the sleep pose.

A `Play` window names instrument slots in order of preference. A seated
instrument publishes `contact:approach`, `contact:seat`, and
`contact:play`. Its playing row uses the same seat landmark as the chair
idle. An instrument can also publish `contact:hands`. The seat sets the
height, and the player slides along it until the near hand is over that
point, so players of different sizes reach the keys. A portable instrument uses a named station and a ground item with a
stable placement ID. Put the object within reach of the station. The
performer takes it into an empty hand and puts the same object down at the
end of the activity. A blocked or missing instrument lets the schedule
try another slot.

The Drover's Rest has piano, drums, guitar, a spare triangle, and a bass.
Mike Goose plays the bass from 18:00 to 22:00 and makes the trio four. The
authored score selects a cue from the instruments in use in the live room.
Character recipes publish their playing rows on the same forms used for
walking and conversation.

Place usable furniture as props. Keep independent furniture out of wall
and backdrop art. Use the furniture's named placement as the routine
destination.

The current [`actor.pose` command](../../../crates/ambition_platformer2d_actor/src/body/direction.rs)
directs the body and suspends its life. A furniture activity needs a pose
owned by the activity and a native occupancy result. The animator draws
the admitted pose. Apply completion effects from the native result. For a
missing pose or an incompatible body, use a supported activity such as
resting while standing, or report that the slot is unavailable.

### Simulation detail

| Resident state | Proposed execution |
| --- | --- |
| Onscreen or able to affect live bodies | Use full movement, local navigation, activity execution, and animation. |
| Nearby and offscreen | Reduce the rate of routine decisions and navigation updates where safe. Keep the same body and physics while it can affect the live room. |
| Unloaded room | Keep logical whereabouts, journey leg and progress, and activity state. Advance travel and eligible activities from elapsed simulation time without loading the route. |

Use the same resident identity and intention at each level. When a room
loads, resume a resident at a valid point for its current route leg or
activity so Scout can meet it on the way. Flat segments with continuous
support use walking pace. Other dormant legs use distance with extra travel
time. Check the return point against the
resident's accessible supports, particularly where a leg crosses a gap or
changes floors. Before enabling timed object use in unloaded rooms, apply
the actor-time, place, and capacity rules in
[LIFE1 and LIFE2](#dormant-completion--execute-a-supported-prefix-of-the-plan).

Goose can start his inn visit while the Millstream is unloaded. The
schedule gives the existing journey system a named anchor. On arrival,
the room binding lets the live body approach and use a stool. Catch-up
leaves the trip and seat approach to their execution systems.

### Shared activities and expeditions

A shared activity has one record for its participants, purpose, current
phase, and outcome. Each resident keeps its own whereabouts and body
action. For a meal the shared record can cover an invitation, arrival, and
the time at the table. A recurring expedition also needs a departure
window, a meeting place, a destination, and a return. Start with an
authored choice of suitable destinations and outcomes. Use the
[Hobford party](../game/hobford-polish.md#periodic-adventures) as the first
expedition customer.

The [mine outing](../../../game/ambition_app/tests/hobford_expedition.rs)
has five members. Each member has a stop on each leg. A companion can
join and leave by individual identity. The companion keeps control of its
own body. In a live room, a member can wait for a slower traveler. The
wait ends when the gap closes or the time limit expires. The group does
not need a companion to finish a leg. A traveler can interrupt a journey
to [help an ally](../../../game/ambition_app/tests/npcs_fight_beside_you.rs)
and resume it when the threat ends.

Use `EveryDays` for a scheduled group and `GuardRequest` for a pool of
volunteers. The command `expedition.ask_guard` takes the trip name and
the individual who needs help. A volunteer must have a fighting move,
a response to danger, enough health, and a route out and back. Check
trust and allow time for the next scheduled trip. Prefer a free guard,
then the nearer guard. A guard can finish a short task before departure.
The promise must leave the current action under the control of the
resident's plan. On return, the resident plans again from current facts.

Next, let a resident identify a need for help during a journey. Use the
same request when the resident meets a suitable volunteer. Let Scout
accept an invitation through dialogue. Keep a safe alternative if the
volunteer declines or the requester leaves.

- A shared goal supplies facts and commitments to the residents' HTN
  plans. Before departure, check the availability and condition of the
  required members, the route for each body, and the state of the
  destination. Set the next eligible window from elapsed time and the
  previous outcome. A delay or cancellation is valid. Entry into Scout's
  room has no effect on the departure decision.
- Use the existing `Journey` for each member. Agree on meeting points
  before crossings or other legs where members can get separated. Give
  early arrivals a place to wait. Let the group wait for a late member,
  regroup after a detour, or turn back when the plan cannot continue.
  Keep one owner for each member's current action. Close its commitment
  when a quest takes control and let the group decide how to proceed.
- Keep the group phase, per-member journey progress, and recorded outcome
  through room loading and save/load. An unloaded leg consumes travel
  time. An unattended expedition objective can record only an outcome
  its authored rules can admit from known conditions and elapsed time.
  Native combat, injury, loot transfer, and quest progress require their
  owning systems to accept the result. Publish an outcome once so that
  a room load, a return, or a repeated dialogue cannot grant it again.
- On a live expedition, use the same bodies and native actions to carry
  out the objective. Scout can meet the group at a rest point, on the
  trail, or at the site. Dialogue can read the current phase and the
  last recorded outcome. It should give the same account of a delay or
  return regardless of which room Scout visits first.

For diagnosis, read the selected HTN method and the reason for waiting,
the resolved place or slot, the members' journey legs, and the source of
the recorded outcome. Use that information to explain a playtest result.
Test shared activity with a small group before a site needs five bodies
in motion. Expand the authored party encounter when the start, separation,
return, and save/load paths work with the normal room lifecycle.

## Acceptance

For the original queue row, both scientists follow different authored schedules,
share an exclusive lab affordance, react and replan, persist on departure and
re-entry, explain their plans, and stay correct under save/reload and hosted
authority. Their activity policies change without an engine-host compile. No
LLM inference and no all-peer rollback of the planner are required.

## Do not

- Do not add a tenth `CharacterBrainTemplate` variant per NPC behaviour; the
  planner drives goals through the existing brain, and opening the policy
  seam is the [agentic runtime's](agentic-character-runtime.md) change.
- Do not simulate rooms that are not live to make offscreen life visible.
- Do not let the planner write components; it returns a plan.
- Do not make the LLM path a dependency of the planner core.
