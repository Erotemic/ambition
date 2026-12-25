# Author a resident routine

In [`npc_lives.ron`](../../game/ambition_content/assets/data/npc_lives.ron),
add a life under the resident's character ID. Use the same ID in the
character catalog, dialogue, and the room placement. Give each resident
one active placement outside the gallery.

## Choose where and when

Give the routine a name and add its time windows under `schedules`.
This part of Goose's schedule gives him a chance to sit at the inn between
10:00 and 14:00. He returns to his riverside bank after the visit.

```ron
"millstream_inn_visit": (
    otherwise: Some("$fishing_bank"),
    windows: [
        (id: "visited", hours: (10, 14), at: Some("$inn"),
         activity: Sit(["$inn"]),
         then: Some("$fishing_bank")),
    ],
),
```

Use the top-level `places` table to give a home, workplace, or public
space a stable ID. For example, `drovers_rest` has the arrival
`@inn_common_arrival`. (In the game, Shift+F11 → Add → Mark: name it,
click the floor.) Place one `DebugLabel` with that name on a
reachable floor. Keep the place ID and anchor name when you move the
building or the entrance.
Connect the rooms with [the usual level connections](../concepts/level-connections.md).
Two markers with the same name make the journey destination ambiguous.
Use `places` on each life to bind a role to a place ID. Goose binds `inn`
to `drovers_rest`. A role can also name an anchor directly or use another
resident's role. Goose's `$anvil_home` uses `$npc_hobford_anvil.home`.

- Use `Visit("$role")` to reach an arrival point. Use `Work`, `Sit`, or
  `Sleep` with a list of slots in order of preference. A slot can name
  a prop or a role. `Sleep(["$home"])` takes its candidates from the
  home's `beds` list. `Work` and `Sit` use `workstations` and `seats`.
  Add a bed to its place's `beds` list to also offer it to Scout. Give the bed
  `approach`, `pillow`, and `foot` landmarks. The body needs
  `sleep_start`, `sleep`, and `wake` rows and a head landmark. A sleep
  window can cross midnight. Its end hour limits the sleep duration.
- The start hour is inclusive. The end hour is exclusive. The first
  available window in the list takes priority. Each window can complete
  once per day. Keep the ID of a published window so saved progress still
  applies.
- Use `then` for the next destination after success. Use `fallback` if
  the activity is unavailable. Without a fallback, the resident waits
  for conditions to change or for the window to close.
- Use `remain` to keep a resident at a destination after the activity
  until its window ends. Use `active_after_flag` on the life when a
  story scene must finish before the routine starts. Use
  `away_between: ("left", "back")` while a story part has the resident
  somewhere: the routine waits while the first fact is set and the second
  is not.
- On a visit, set `requires` to the character who must be present.
  Set `greeting` to a topic in the visitor's `lines`. Set `linger` to
  a timed verb from `holds` to give the visit time before the return.
- Set `dormant_brain` to a walking brain preset to let the resident
  start cross-room journeys while its body is unloaded. The journey
  takes time and follows the room connections. The body performs the
  seat, bed, or work action when it is live.
- The placement must take tasks: its `NpcSpawn`'s `brain_override` is
  `keeps_to_its_tasks` (a `stand_still` placement plans and never walks).
- Name an `activity_rows` key only for a timed verb a window uses as its
  `linger`; any other key refuses the whole content pack at load.

A visitor who does not walk in needs no life. Give the placement a
`present_when` with the day of the week:
`world.flag_set calendar.weekday.1 or world.flag_set calendar.weekday.6`.
Day 1 is weekday 1. The visitor comes and goes at midnight.
Do not use a character who has a life here: the life and its look attach to
each placed body of the character.

For conditions or choices that a schedule window cannot express, give the
resident an HTN `domain`. It uses the same execution and travel systems.

## Give the resident knowledge and relationships

Use `people` to give a resident `knows` facts and directed
`relationships`. `friend_groups` gives the members mutual friendship.
An explicit relationship can replace a relation from a group. Use
established relationships and facts from the character and story sources.

A resident who sees a friend, relative, or someone they protect take
damage can remember the source. A resident with a combat kit and a
provoked policy can react to a strike when able. A strike that the body
blocks can attract help. Injury and death can change later dialogue.
Use the resident's own knowledge
in HTN observations or dialogue. For example:

```yarn
<<if condition_pair("resident.knows", "npc_hobford_kit", "temper_makes_replacement_parts")>>
    Kit: Temper can make a replacement part for this.
<<endif>>
```

Use `resident.witnessed_harm` or `resident.witnessed_death` with the
victim's character ID. Use `resident.distrusts` with an individual
reference such as `@initiator` to ask about the current speaker.

## Give seated residents a shared activity

In `gatherings`, name a placed table that the seats already use as their
focus. Set the eligible hours, the members, and the minimum number who
must be seated. Give the group `wait_seconds` to gather before it starts
with fewer than all of its members.

Author one or more scenes. The scenes repeat in list order on successive
days. Each scene contains turns, and each turn contains cues in order of
preference. Give a cue a seated speaker and a line, a pose, or both.
`attendance` can require the full group or a missing member. Use `with` to
require another member at the table before a speaker addresses them.
When a guest leaves, the next turn uses the updated attendance. The
timing uses `cue_seconds`.

The pose needs a seat landmark. The same seat also owns entry and exit.
See `hobford_supper` in the lives file for the seated bite cues.

## Give a party a recurring outing

In `expeditions`, set the repeat interval in days and the hours when
the group can leave. Name the meeting anchor, a travel brain, and
each member's site and return anchors. Give members separate positions
on reachable floors. Each journey uses the room connections.

All members must be available at the rendezvous before departure. The
party can use `prep_minutes` and `prep_rows` to prepare at the
rendezvous. The group waits for its members at the site, checks the site,
and goes back. Injury, delays, or an interrupted site check can make
the party turn back. Use `expedition.returned` for a completed trip and
`expedition.turned_back` for an early return. An outcome such as
`expedition.injury` can select a more specific return line.

Set `leg_minutes` and `site_minutes` in game minutes. Give the party time
to walk the whole route with the specified brain. Use `site_rows` to name
the animation for a member who works or keeps watch at the site. A member
uses that row at the site while stationary. The same stage and time are
in effect if the room opens during work. A resident can return to their
site marker after an interruption. Saves keep the current game minute
while an expedition is active.

## Check the routine in play

Open the room during the window and see the resident approach and use the
prop. Take the preferred seat and see the resident choose a free one.
Speak to the resident during the activity and watch what they do next.
For a trip, open the destination from a different route and check where
the resident is. Move the destination's marker to another room and
check that the same schedule resolves the new place.

To pin a routine in a test, start the room at a window's hour
(`fixed_60hz_room_options(room).with_start_hour(hour)`) and check the
resident plans that window or set off for its place
(`game/ambition_app/tests/hobford_residents_keep_their_days.rs`).

Use `capture_scene --art-snapshot` to inspect a resident's current
action, selected methods, claimed slot, observations, and last stop
reason. The snapshot also contains journey destinations and the progress
and wait reason of an unloaded leg.

See [the settlement plan](../planning/engine/radiant-npc-planning.md#settlement-routines-and-activities)
for shared activities, furniture, and offscreen simulation.
