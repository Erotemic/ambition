---
status: current
last_verified: 2026-10-09
related_docs:
  - docs/planning/engine/platformer-navigation-and-reachability.md
  - docs/systems/room-looks.md
---

# NPC navigation

A body can go from one place in a room to another: it walks, jumps and drops
between the surfaces it can stand on. The first body that does this is the
companion dog in the basement of the central hub. Nothing in the system is
about the dog.

The design, its rules and its limits are in
[`platformer-navigation-and-reachability.md`](../planning/engine/platformer-navigation-and-reachability.md).
This page is for an author.

## How a character gets it

Give the character a `Roam` brain preset in
`game/ambition_content/assets/data/character_catalog.ron`.

```ron
"companion_dog_roam": Roam(
    speed: 54.0,          // walk, px/s
    trot_speed: 105.0,    // to a point more than 160 px away
    rest_min_s: 1.2,      // the rest at each place
    rest_max_s: 4.0,
    company: 0.25,        // how often the next place is beside the player
    stay_within: 520.0,   // farther than this from the player: go to the player
    playful: 0.2,         // how often it runs four places with no rest
    notice_radius: 120.0, // at rest, it faces a player this near
),
```

The character needs the `Walk` and `Jump` abilities. A run-up and a jump are
at the body's top speed (`run_speed` in its `locomotion`).

## What the dog does

- It starts with a rest. At each place it rests for a time by chance.
- It goes to places by chance among those it can reach, at a walk when the
  place is near and at a trot when it is far. A run-up and a jump are at its
  top speed.
- It keeps near the player: more than `stay_within` away, its next place is
  beside the player, when a route goes there. A player in the hall above the
  basement has no route to them, so the dog roams.
- In a playful mood (`playful`) it runs four places with no rest.
- It sits down when it has stood idle for 1.5 s, and it is on its feet at once
  when it moves. This is presentation (`CharacterAnimator::note_idle`). A sheet
  does it when it has `sit_down`, `sit_idle` and `stand_up` rows and sets
  `sits_on_ground`. Without `sits_on_ground`, the body does not sit by itself.

## A hostile body

A `MeleeBrute` can go to a foe on another surface by the same routes. Set
`navigates: true` on its brain profile (`autonomous_profiles` in the
catalog), which is the road a hostile or provoked body's brain is built by.
A `MeleeBrute` catalog preset also accepts `navigates`. A character can enable
it in its inline `autonomous_profile` or use a named profile that enables it.
To find these profiles, search `character_catalog.ron` and `characters/` for `navigates: true`.
The named preset `pirate_boarder_heavy` does **not** enable it; add the field
there if that preset should navigate.

A brute routes toward a foe it is already chasing, when the target is on a
different reachable surface. Without a route it falls back to its normal
chase behavior. Navigation is constrained by the **body's** movement and the
room's surfaces, so enabling the flag does not guarantee every target can be
reached. Check a representative encounter in the actual room.

## How to make a room that a body can navigate

A body goes only where its own jump reaches. The numbers are the body's, not
the player's. The dog (64 px tall, run speed 120) rises 89 px in a jump. The
default player body rises about 130 px.

- Put a step no more than about 70 % of the jump above the last one. For the
  dog that is 64 px (four tiles).
- A one-way platform above a floor is a step: the body jumps up through it.
- A solid block is a step when the body can stand next to its end.
- A body walks off an end to drop. It also drops through a one-way platform to a
  surface under it.
- A hazard block takes its part of a floor out. The body does not stand there.
- A platform that moves is not a place to go.
- ⛔ Keep the end of a low step away from a door. A body that arrives through
  a door falls a short way to the floor. If the end of a step is next to the
  door at head height, the body grabs it as a ledge and hangs there. Measured
  in the hub basement: a step 64 px above the floor whose end was 1 px from a
  door caught each arrival through that door; with its end 17 px or more
  outside the door's sides it does not. A step is a ledge to the player, as
  each platform is.

The basement of the central hub has twelve one-way stones in 64 px steps for
this; the three lowest are two tiles wide, to fit between the doors (`central_hub_basement` in `sandbox.ldtk`).

Three more dogs roam test rooms off the basement, each with the companion
dog's `Roam` preset (the placements are in these rooms of `sandbox.ldtk`):

| Dog | Room | Its places |
|---|---|---|
| Honey (`npc_dog_honey`) | `basement_treasure` | the floor, and the long one-way strip 48 px over it |
| Roadie (`npc_dog_roadie`) | `quest_lab` | the floor, and three one-way stones in 64 px steps at the east side |
| Bezoar (`npc_dog_bezoar`) | `crawl_lab` | both floors and the top of the block: two one-way stones at each end of the block are the steps (a dog does not fit the crawl gap) |

The stones of the two labs were painted for the dogs (2026-10-13).

To paint a step:

```bash
cd tools/ambition_ldtk_tools
python -m ambition_ldtk_tools.edit.intgrid paint --level central_hub_basement \
    --px 560,864 --size 64,16 --value 2
```

## How to see what a body can reach

Photograph the room with the navigation overlay:

```bash
cargo run -p ambition_app_tools --features game --bin capture_scene -- central_hub_complex 950,1500 out.png 1500x1584 \
    --fit-room --warmup 900 --nav-overlay
```

The overlay draws the graph each navigating body is advised from: a green line
for each standing surface, a yellow arrow for each hop (take-off to landing),
an orange arrow for each drop, a magenta cross at the place a body is going
to, and a cyan cross at the place beside its target. A room with no navigating
body has no graph, so the overlay draws nothing there. In the game, the
developer menu has the same overlay as the "Navigation Graph" toggle
(`DeveloperTools::show_navigation`). The code is
`crates/ambition_dev_ui/src/navigation_overlay.rs`.

A test can read the graph: `RoomNavigation::graphs()` (a resource of the
session) gives each `NavGraph`, with its `surfaces`, its `links`, the body's
`apex_rise`, and `reachable_from(surface)`.

## A player's seat that navigation drives (autoplay)

`AMBITION_AUTOPLAY=<game>` makes the player's own body go where the game's
policy says, by the same graphs and the same follower as a brain, through the
player's seat (`ambition_platformer2d::autopilot`). It is for unattended
profiling and soak runs. A game writes an `AutopilotOrder` each frame in its
policy (`scripted_input::AutoplayPolicy`, gated by `autoplay_is(<its id>)`):
`Idle`, `Press(frame)` for a press of its own, or `GoTo(NavGoal::Stand(point))`.
Mary-O's policy (`ambition_demo_mary_o::autoplay`) takes the cosmic form and
goes to the foot of the pole or the top of a castle's switch.

A player differs from a brain in three ways, each a part of navigation:

- It runs at its top speed and stops by its own braking (`ApproachLaw`,
  measured in the kernel). A brain walks to a leg's start at its pace.
- When a leg ends in the air (a foe's touch, a block that breaks), it comes
  down where it can (`NavGraph::landing_in_reach`), with an air jump if it
  has one.
- The graph covers what it collides with that does not move (contributed and
  gate solids too, less the blocks taken out) and avoids the room's overlap
  exits.

The log says what the autopilot does (`[autopilot] status=...`, and a line
for each death and each stall, with the leg). A surface that moves is not in
the graph yet: a body on a moving platform waits on it.

## Validation

```bash
cargo test -p ambition_platformer2d_world --lib navigation
cargo test -p ambition_characters --lib roam
cargo test -p ambition_app --features rl_sim --test app_it companion_dog
cargo test -p ambition_demo_mary_o_app --test mary_o_it autoplay
```
