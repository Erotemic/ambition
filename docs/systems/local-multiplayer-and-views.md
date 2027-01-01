---
status: current
last_verified: 2026-12-23
---

# Local multiplayer and views

Two local players use the same engine as one player. There is no `player2` type.
[Multiplayer](../planning/game/multiplayer.md) owns the product rules. Open work
is in [multiplayer and multiview](../planning/engine/multiplayer-and-multiview.md).

## Separate identities

```text
device -> participant seat -> body it drives -> live room of that body
                                   |
                                   v
                      view -> camera -> picture
```

- A device can disconnect. The seat stays.
- A body can die, change form or be possessed. The participant stays.
  `DrivingParticipant` is the assignment.
- A view is not a participant. A shared view shows several bodies, and a
  spectator view has no driver.
- A view is not a room. Use its `PresentsView` link. Do not take the first
  camera or view of a query.
- A picture is not a position. Do not move a body to correct its sprite.

If a body animates and does not move, look at the input of that seat. If
`BodyKinematics` moves and the picture does not, look at the presentation.

`PrimaryPlayerOnly` is correct for single-player tools and demos. Before you use
it in shared simulation, ask whether the fact is per participant.

## Join and leave

A local join is optional. Start on an unclaimed pad joins a second participant.
The simulation makes the body, so a rollback restores the join. It refuses the
join if no candidate place is clear. A leave is a stamped intent: it retires the
body, puts down what it holds and releases the pad. A disconnect is not a leave.

## The robot of each seat

The character belongs to the seat, not to the order of joining. Seat one is
Scout, seat two is Jem and seat three is Dill. A guest can select a free robot
in the pause menu.

- All three have the abilities, moves, health and 48 px body box of Scout, so
  each room that Scout can pass, they can pass.
- A player who leaves and comes back is the same robot.
- While a player is a robot, the resident with that name is not in the room.
  `party.has` checks this. There is never a second Jem beside Jem.
- Use `player()` in Yarn, `{player}` in scenes and `player_is` in a rule. The
  name is that of the seat that opened the talk. A costume or a possessed body
  does not change it.

## Views

`ambition_sim_view` selects the views. `ambition_render` makes the cameras.

- `LocalViewLayout` is `Adaptive` or `AlwaysSplit`. It changes no seat, body,
  room or checksum.
- `AdaptiveSplit` opens a view when the bodies move apart and closes it after
  they stay near for a time. Two live rooms always give two views.
- A split changes only the views and placements that it made. It does not write
  over a placement of the composition.
- `resolve_camera_observation` selects one framing for each view first. Focus,
  zoom, blink and placement history come from that selection. If a named subject
  is gone, the view shows nothing. It does not fall back to the primary body.
- `ReferenceFrameSource` states whether a view follows the player's camera
  setting or an authored policy.
- One gameplay camera draws each view. Render bands keep rooms apart.

### A drawing with a place in each view

A parallax panel or a room backdrop needs one entity for each view that shows its
room. Implement `FollowsEachView` and call `follow_each_view`. A placing system
reads `ViewSights`. It does not ask for the main camera.
`check_main_camera_readers.py` lists the remaining readers of a main camera.
`capture_scene --split` photographs a split.

## Surfaces

Each surface has three separate facts: who controls it, where it shows and what
it stops.

| Surface | Control and place | What it stops |
| --- | --- | --- |
| Dialogue | The seat that opened it, in its view | That seat |
| Menu | Its owner, in its view | The offline game, until the last menu closes. Never a remote timeline. |
| Room cover | The participant who crosses | That view |
| Vitals HUD | Each participant (`ViewHudFacts`, `SharedViewHudFacts`) | Nothing |

An action from a menu or an item names its participant. A missing binding does
nothing. It does not use the primary body.

## Damage between players

`ParticipantFriendlyFire` is fixed when a session is prepared, and peers must
agree on it. It covers driven allies only. Rooms and matches with their own rule
keep it. It does not change the targets of AI characters. An attack keeps the
side that launched it (`AttackAllegiance`), also after its owner loses control or
is gone. A reflection gives it the side of the reflector.

## Tests

`local_play_modes.rs`, `two_players_two_live_rooms.rs`,
`each_view_draws_its_own_followers.rs` and
`the_screen_splits_when_two_players_drift_apart.rs` in
`game/ambition_app/tests`. A count of cameras does not prove that a pane is
drawn. Use a rendered test for that.
