---
status: current
last_verified: 2026-12-17
---

# NPC lives and authored schedules

Ambition's NPC-life system gives ordinary actor bodies recurring schedules,
plans, and per-character state. The planner chooses a sequence of steps; the
body executor performs those steps through the existing actor/navigation
systems. The two Eureka scientists use this system for their lab routines.
Mrs. Tallow uses it for her rounds at the Drover's Rest.
The five Hobford adventurers use it for their daytime and evening table visits.
Kit, Anvil, and Widdershins have destinations for home, work, and evening
activities. The authoring guide explains how a life binds roles to
[persistent places and their slots](../authoring/npc-routines.md#choose-where-and-when).

## Where to author and implement

- `game/ambition_content/assets/data/npc_lives.ron` contains domains,
  character-specific life rows, and durations for timed verbs. It is a
  `npc_lives` source in Ambition's `assets/pack.ron`.
- `ambition_content_schemas::npc_lives` parses and validates the authored
  values. `game/ambition_content/src/npc_lives.rs` publishes a `LifeBook`
  during registration and content reload.
- `ambition_life_planning::LifePlanner` is the planner interface: given
  `Facts`, produce steps, then apply a completed step's effects. Ambition's
  authored domains use the `ambition_htn` implementation.
- `ambition_npc_lives/src/life.rs` owns the `Life`
  executor, live-room claims, interruptions, offscreen catch-up, and ledger.

A life can name an animation row for a timed verb in `activity_rows`.
The animation uses the activity's elapsed time. It ends when the activity
completes or a conversation stops the plan. A scene pose has priority.
Mrs. Tallow uses this for her table rounds at the Drover's Rest. The
routine names the table and counter work points. LDtk sets their positions.

A `lives` entry identifies its character and planner `domain`. Its `facts`
are ongoing personal state, `authored` holds the schedule configuration,
`daily` resets selected state at each new day, `lines` supplies text for
`say`, and `observes` names world facts such as `Free("workbench")` or
`Present("npc_science_coulomba")`. The authored book is reread at planning
time; a live-reloaded domain is used on a subsequent plan, without a second
planner inside the actor.

A row named in `gestures` is made now and then, and the body stands between
two of them. One with `company: true` (`talk`) is made only to another resident
who stands near, and the two look at each other. Every other row is held for the
whole stop. The row `idle` is the ordinary stand. Give a row that shows the back
(`idle_back`) only to a place with something on the wall behind it.

A resident who goes to a place where somebody stands stops beside them, and one
who walks on another's heels falls back (`body/elbow_room.rs`). This applies to
every peaceful body, not to a party, which has its own order. A place that the
resident has claimed is for it alone.

## Current action semantics

| Action | Current execution |
| --- | --- |
| `go_to` | Start a `Visit` or a cross-room journey to a named place. Complete on arrival or replan on failure. |
| `claim` / `release` | Reserve or free a named object for one body in a live room |
| `say` | Speak the authored topic in a bubble; a missing line stops the plan |
| `sit` | Use the claimed seat at the body's feet, face the named focus, and release the seat after standing up or leaving |
| `sleep` | Approach a bed, align the head with its pillow, and release the bed after waking or leaving |
| `work` | Use the claimed workstation and perform its contact pose before completing the task |
| `play` | Use a claimed slot from `instruments`: play at a seated instrument, or take up a portable one, for the activity's time |
| `use`, `rest`, or another declared `holds` verb | Spend the authored amount of game time, then apply its facts; **no underlying object interaction is performed** |
| Unknown undeclared verb | Refuse during validation or stop with `Unsupported` |

A plan is reconsidered when the hour changes, when a claim is lost, or when
relevant world observations change. Conversation can interrupt a life and
cause replanning. The executor orders contenders by character ID rather than
ECS query iteration order.

## Live rooms, offscreen progression, and saves

When an NPC leaves live simulation, `LifeLedger` retains personal facts and
its last planned time. Catch-up evaluates supported local actions for at
most the last week. Each hour has one budget for the actor and a separate
capacity for each shared object. A partial task spends its share of both
budgets. Completion effects require the full duration. A missing place
stops the evaluation. Physical activities require a live body. A past-hour
plan that needs current presence or witness facts is suspended. A life can
set `reconstruct_presence` to use current presence as an estimate, as the
two lab routines do.

For a named journey, the occurrence records the active room, passage, and
elapsed walk. Flat ground with clear headroom uses walking pace. More
complex terrain uses an estimate. A locked passage keeps the traveler on
its current side until it opens. Opening a room builds the same occurrence
and resumes native navigation at its recorded position. When an unloaded
resident is still traveling at the start of an hour, it checks that hour's
routine after it arrives.

The ledger is rollback state and is persisted to save data when changed.
A fresh game resets it. `daily` facts (for example, `ate=false` and
`talked=false`) reinitialize at the day boundary while cumulative facts can
continue across days.

## Sitting at a table

Place a named floor point at each stool and a focus point at the table.
A prop is a seat when its sheet has the point `contact:seat`, and a couch when
it also has `contact:seat_2` and more. The sitter turns to `contact:front` if
the sheet has it. In `seats`, give a seat the table that its sitter looks at. A
routine claims the seat by the name of the prop, walks to its floor point, then
uses `sit` for the duration in `holds` or until its window ends. A driven body
can use Interact at a free seat. Use Interact again to stand.

A driven body can sit when its sheet has `chair_sit_down`, `chair_sit_idle` and
`chair_stand_up`, and a seat landmark. The art is the fact: no list names who can sit.
The engine owns the seats (`body/furniture.rs` of the actor crate), and a game with no
residents has them too. The residents tell it their tables and claims (`ListedSeats`), and
the stance of a body at a task (`TaskStances`).

Jon, 2026-12-27: a player can sit on "pretty much any chair or any couch, as long as
they're composed with whatever the sit ability is". Do not add `Sit` to an ability list:
a list that leaves it out would say "cannot sit" by accident. Do not use the crouch for a
body with no rows.

- Each place of a couch has its own claim.
- A player can use a seat when the feet are within 20 px of it along the floor.
- The body stays where the player pressed. Only the drawing moves to the seat. The feet
  can hang. A seat that needs the body more than 10 px lower, or that is higher than the
  standing body, is not offered.
- The press goes first to a listed seat, then to a switch or a chest. Then it goes to the
  nearer of a person and an unlisted seat (a tie goes to the person), then to a mount and a door.
- A prop that is not present, or that a posed body uses, is no seat.
- A player leaves with Interact, a move or a jump.

A sitter turns to a person who talks to it. On a stool, a bench or a couch the whole
body turns, and turns back to the table afterwards. A seat with a `contact:front` (a
chair with a back) keeps the side of its sitter, and the head turns if the sheet has
the optional row `chair_look_back`. See [who looks at whom](conversations.md#who-looks-at-whom).

The pose keeps the feet on the floor. Set the stool height to the seat
contact of the character's pose. Check the contact in the room.

The live room holds one claim per seat. A conversation, scene direction,
or displacement can end the activity and free the seat. Missed hours in
unloaded rooms skip the sitting plan. In Hobford each member approaches a
preferred seat and claims it on arrival. If another body takes it first,
the member can take the spare stool. Scout can use any free stool.

Beds use the same claim and furniture action. A prop is a bed when its
sheet has the `pillow`, `foot` and `approach` contacts. A driven body can lie
down in any free bed if its form has the `sleep_start`, `sleep` and `wake`
rows. In a place, list a bed only for the residents who sleep there. The
prop sets the approach
point, the pillow contact, and the direction from head to foot. The
physical body stands at the approach while its lie-down and sleep poses
move to the pillow. The wake pose returns to the approach. Interact can
start or end the action for a driven body.

## Extending the behavior

To add a new routine, start with the domain, character row, named destinations,
and authored speech in `npc_lives.ron`; verify that the character visits the
right place and reaches the next day's schedule. If a new verb must interact
with a real world object, add an **explicit executable action and outcome** to
the body executor rather than declaring a timed `holds` verb and pretending it
performed an interaction.

For current limitations and further work, see the
[active NPC planning plan](../planning/engine/radiant-npc-planning.md).

## People see what you break

Property is a bill. An owner in the room sees what a player breaks, says a line,
and remembers it until the player pays or works it off. The rules are in
`ambition_npc_lives/src/property.rs`. The `property` rows of `npc_lives.ron` name
the owner of a room, the worth of each prop (by the start of its name), the
`limit`, and the two story flags between which nothing is charged.

- A prop with no worth has no owner, and nobody minds.
- Only a player gets a bill. If somebody else breaks a thing, the owner says a
  `property.someone_else` line.
- An owner who was out of the room finds the damage later and does not know who
  did it (`property.found`, `resident.wonders_who`). A player can own up with
  `resident.own_up`.
- At `patience`, `resident.out_of_patience` is true. A scene decides what the
  owner then does. No person whom the story needs becomes an enemy for good.
- In a fight that the player did not start, the ones who started it owe the bill.
- A person who is owed refuses to sell. Prices do not change.
- Dialogue asks `resident.is_owed`, `resident.bars` and `resident.can_settle`,
  and prints `owed_to(...)`. `resident.settle` takes coins. `resident.forgive`
  ends the bill for work done.

To add a room, write a `property` row, give the owner its `property` occasions,
and put the bill at the top of the owner's talk. `capital_potter` in
`frontier.yarn` is a short example. The check is `mae_keeps_a_bill.rs`.
