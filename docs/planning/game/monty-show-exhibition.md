# The Monty show as an exhibition

## Maintainer direction (2026-11-30)

The Monty Hall show is a staged show, not a series of text boxes. The
camera pans. Sliding door panels go up, as on the television show, in
place of the room doors. Drum rolls play, with real pauses. A goat door gets
a goat and a "wah wah wahhh" loss sound. The car door gets "A NEW CAR",
flashing lights and the boss card. Then the car drives out onto the set and
hits Monty Carlo, who flies off with smash knockback. He did not expect the
car to attack. The fight is on the same stage. All of it is scripted in
Rhai. Each feature that the show needs must be reusable for later cutscenes
and sequences.

## The decisions

Each engine piece goes to its domain owner. No piece names Monty.

| Piece | Owner | What it gives a later scene |
| --- | --- | --- |
| C1 composed scenes | `ambition_cutscene`, `story.play_cutscene@3` | A script sends a whole scene (RON beats, roles, seen flag) with `scene`. It is read and its lines are prepared when it is asked for, and it plays with the library's playback, skip and rewind. |
| C2 `Sound`, `Branch` beats | `ambition_cutscene` | A scene plays a cue (everywhere or at a point). A scene decides when it reaches a beat, from a condition line, so it can follow what happened in it. |
| C2 `actor.talk_to` | `ambition_platformer2d_actor` (interaction) | A scene or a script gives the show to a conversation at a named node. Yarn asks the questions; the script stages the answers. |
| C3 set pieces | room props (render + rollback state on the room root) | A named prop slides, blinks or shows, from a command. Door panels, curtains, lights, signs. |
| C4 live presence | room construction | A boss whose `present_when` turns true while its room is live arrives then, with its authored identity. |
| C5 `wakes_when` | `ambition_boss_encounter` | A boss sleeps until a condition holds, so a scene can finish before the fight. The condition replaces its wake radius. |
| C6 `actor.launch` | `ambition_platformer2d_actor` | A smash-style knockout: the body tumbles, passes through solids and leaves the room. |

The program rule stays: no universal sequencer, no coroutine runtime, no new
language. The room story (`story_tick`) is the sequencer. It reads flags,
composes a scene for each stage of the show, and hears each scene end.

## The show

1. Talk to Monty and say "Let's play!". Yarn sets `monty_new_show`. The
   room story fades the screen to black, makes the stage ready (panels down,
   nothing behind them, the case locked), fades back in and opens `__deal`.
   Yarn deals the round (the car door from the show number), asks for a
   pick, and sets `monty_pick_N` and `monty_host_G`. The conversation ends.
2. The room story sees the pick. Its scene pans to door G, plays a drum roll,
   raises panel G on a goat, plays the bleat and the crowd, pans back, and
   gives the show back to Monty (`actor.talk_to`, the switch node). The goat
   arrives behind the panel (`arrives_in: Behind`) and steps forward when
   the panel is up (`actor.plane`). Panels, headers and bulbs are drawn over
   the backdrop bodies and under the player and the host.
3. Yarn asks "switch or stay" and sets `monty_final_N`. The conversation ends.
4. The room story's reveal scene: a long drum roll, a pan to door N, panel N
   goes up.
   - Goat: bleat, sad trombone, the crowd's "aww". The car door opens too,
     and Monty says the consolation line.
   - Car: the lights flash, the fanfare and the crowd play. The scene ends
     and the car wakes (`monty_car_go`): its boss card says A NEW CAR!, it
     drives out of its alcove at the contestant and hits Monty
     (`actor.launch`, `world.sound hit.impact.kill`). Monty flies straight
     up with a platform fighter's launch: the spark blast, a plume of smoke,
     and the knockout blast where he goes out of the room. The fight starts
     on the stage. The car hurts to touch while it is awake
     (`body_damage: 1`). It never drives into a wall: where a drive, a slide
     or a jump would reach one, a portal pair opens there and it comes out of
     the other wall. A charge brakes once it is past the contestant and comes
     back while its strike lasts. Each pair stays open for four seconds after
     the car is out, and the contestant can use it. From phase 2 a wall
     portal also leads up and down: the leap comes up out of the floor under
     the contestant, and the enraged dive comes down out of the ceiling over
     them, into a portal that opens in the floor to catch it, and out of the
     far wall, level (`car_leap`, `car_dive`; `bosses.md`). When the car is
     totaled, the lights flash and the crowd cheers.
5. No checkpoint: the flags hold the show. A retry or a return comes back
   to the stage with the panels up and the car awake. A new show brings the
   open panels down; the stage then takes away what stood behind them.

## The stage

The ballroom becomes one 1440 x 800 stage, seen at zoom 1.6. The three closets are
removed. Three numbered panels hang over three alcoves under a header
valance. Stage bulbs line the header. Each alcove has a goat placement and a
car placement, each `present_when` its flag.

## Sounds to author

`tools/ambition_sfx_renderer/sounds/active/`: a drum roll, a sad trombone, a
panel slide, a goat bleat, a crowd cheer and a crowd "aww".
`boss.new_car.horn_fanfare` exists. Landed as `show.drumroll`,
`show.reveal_crash`, `show.sad_trombone`, `show.panel_slide`,
`show.goat_bleat`, `show.crowd_cheer`, `show.crowd_aww` and
`show.ko_twinkle`. The car's `land`, `crash` and `total` were made deep
(2026-12-01: they read as a tink): a slam, a sub tone, a rumble and
falling parts, no bells; the total ends on its horn dying. Each portal move
has its own tell: the jump's honk, the leap's engine under the floor with a
rising whistle (`boss.new_car.leap_tell`), the dive's falling whistle
(`boss.new_car.dive_tell`).

## Status

- C1 to C6, `world.sound` and the `CameraPan` zoom: landed.
- The content: the stage (`make_specs.py` `hotel_ballroom`, the
  `math_ballroom_props.py` art), the Yarn rounds and
  `rhai/monty_show.rhai`: landed (2026-11-30).
- Known limit: a car beaten once stays beaten. Its encounter is cleared,
  and a cleared boss is built defeated (`PersistedFates`), so a later win
  behind the same door has no fight.
