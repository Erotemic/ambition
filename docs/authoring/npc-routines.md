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
`@inn_common_arrival`. (In the game, F11 → Add → Mark: name it,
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
- A person at work goes round their room. Use
  `Round([("$counter", "interact"), ("shop_shelf", "idle_back")])`: the places,
  and the row to play at each. Give two or three places in one room, 80 to 300 px
  apart. The first is a role or an anchor. The round continues until the
  window ends and sets no fact. Use only rows that the sheet of the body has.
- Set `lasts: true` on a `Work` or `Sit` window to continue the activity until
  the window ends. Without it, the length is the value in `holds`.
- The start hour is inclusive. The end hour is exclusive. The first
  available window in the list takes priority. Each window can complete
  once per day. A `Sleep` window can open again on the same day. Keep the ID
  of a published window so saved progress still applies.
- One hour of the day is 60 seconds of play. Before you give a window its
  hours, find the length of the walk to it. At 90 px/s a resident walks
  5,400 px in an hour. A visit that has `requires` also needs the other
  resident to be at that place in those hours.
- A room that Scout opens is under way: a resident is at the place that the
  current hour gives. An hour that changes does not cut a task of half an
  hour or less.
- Do not give a day to a person whose scene needs them in place, or whose ID is
  placed in more than one room. For the first, use `active_after_flag` or
  `away_between`.
- A resident that goes home needs a bed there: a bed in the room, its name in the
  `beds` of the place, and the sleep rows in the sheet. Without a bed, the
  resident stands in the room all night.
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
  `walks_to_town` (90 px/s) for a resident who goes to other rooms, or
  `keeps_to_its_tasks` (40 px/s) for one who does not. Use the same preset for
  `dormant_brain`, or the pace changes at the door. A `stand_still` placement
  plans and never walks.
- Give a resident only places that it can walk to. A walking body uses floors,
  slopes, stairs, hops and drops. It climbs a ladder only when the ladder ends at
  an exit in the floor or the ceiling, so do not put a place up a ladder in the
  same room. An unseen journey reads only the doors, so it crosses a way that the
  live body stands at. It takes the nearest exit to the next room.
- Name an `activity_rows` key only for a timed verb a window uses as its
  `linger`; any other key refuses the whole content pack at load.

A visitor who does not walk in needs no life. Give the placement a
`present_when` with the day of the week:
`world.flag_set calendar.weekday.1 or world.flag_set calendar.weekday.6`.
Day 1 is weekday 1. The visitor comes and goes at midnight.
Do not use a character who has a life here: the life and its look attach to
each placed body of the character.

Several residents can use one schedule. Bind different places to its roles in
each life (`shop_with_a_morning_errand` has three shopkeepers).

For conditions or choices that a schedule window cannot express, give the
resident an HTN `domain`. It uses the same execution and travel systems. The
target of an action can be a role too: `target: Some("$home")`.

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

## Make a seat

A prop is a seat when its sheet has the point `contact:seat`. Give a couch
`seat_2`, `seat_3` and so on, one for each person. In the renderer, put them in
the `contacts` of the prop. `front` tells the sitter where to look. `approach`
is optional. The rooms need no list: any body whose sheet has `chair_sit_down`,
`chair_sit_idle` and `chair_stand_up`, and a seat landmark, can sit there.

Name the seat under `seats` only to give it a table. A listed seat takes the
Interact press before a person who stands near it. Any other seat gives the press
to a switch, a chest, or a person who is as near.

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

## Pass an office from one resident to the next

In `offices`, name the worn gear that shows the office and the held item that
the gear is while it changes hands. Put `seats` in the order of the turns. Each
seat has a character, the anchor of its `home`, and an anchor for a `guest`,
about one step from the home and on the same floor. Two seats can have the same
character: the home finds the body. Make the anchors with a `DebugLabel` that
has a name and no text.

At each of the `hours`, the holder walks to the next available seat, takes the
gear off, and gives it from hand to hand. Then the holder goes home without it.
`leg_minutes` limits the walk. If the walk or the handing over stops, the holder
keeps the office and goes home. `lines` are said during the handing over.
The walk goes on in rooms that are not live, and a save keeps the holder.

In a dialogue, use `verdict_pair("office.held_by", "<office>", "@talker")`.
See `mayor_of_mara_town` in the lives file. Give each character that can hold
the office a row in the gear's `fits` (`worn_gear.ron`).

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

Set `clears_the_road: true` for a party that fights. In a room authored
`dangerous`, each member with a fighting mind (`provoked_profile`) takes on
the nearest foe that it can notice, and goes on with the journey after the
fight. A blow in such a fight leaves the member at least one health. A boss
that sleeps wakes for the party, as it does for a player.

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

Add a test for each new day in
`game/ambition_app/tests/residents_keep_their_windows.rs`. Let the day run, and
check that the window happens in its hours. A test that only sees the resident
set off does not find a walk that is too long or a door that stops the body.
Add the room of a new lodger to `LODGINGS` in that file.

Use `capture_scene --art-snapshot` to inspect a resident's current
action, selected methods, claimed slot, observations, and last stop
reason. The snapshot also contains journey destinations and the progress
and wait reason of an unloaded leg.

See [the settlement plan](../planning/engine/radiant-npc-planning.md#settlement-routines-and-activities)
for shared activities, furniture, and offscreen simulation.
