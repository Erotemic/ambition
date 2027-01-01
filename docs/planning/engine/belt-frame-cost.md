# Make the railway room cheap

**State:** partly built. The long ticks are gone. The room is still live as a whole.
Jon, 2026-12-24: on the railway "my framerate drops dramatically from over 100 fps on
toothbrush to 20-30." "They're loading too much. Especially because I was moving fast
across the desert." The game had 4 CPUs of its own.
**Rules for the cost of a tick:** [execution cost](../../concepts/execution-cost.md#a-slow-tick-costs-more-than-once).

The railway is one room, `frontier_belt`: 14 stretches, 57,344 px wide.

## Rules that the room has now

Keep these when you change the room or its systems.

- **Route maps.** In a room wider than 7,680 px, a map has links only in the band of the
  body and the band on each side (`NavBand`). A map that needs the movement kernel is built
  on another thread and used a fixed time after the question (`map_ticks`, `AwaitedMaps`).
  So each peer uses it on the same tick, and a rewind restores the question. Do not use a
  map as soon as it is ready: peers would differ.
- **Doors.** In a wide room, the room behind a door is prepared only when a player is near
  the door and is not fast (`door_is_approached`). A passenger is as fast as the train.
- **Sleep.** A body that only wanders sleeps when each player is far
  (`wanderer_wake_radius`). A resting body reuses its step (`SettledMotion`). Decide from
  simulation state only, never from a camera. A passenger on a moving car is not at rest.
- **Scenery.** `far_art.rs` hides art that no view reaches. Ask each view, not the player:
  a split screen, a portal and the map also look at the room.
- **Catch-up.** A local game runs at most four ticks in a frame (`limit_local_catch_up`).

## Open

1. **Make only the near stretches live.** This is the last large step. It is a choice for
   Jon: see [the seamless railway](../game/seamless-railway.md).
2. **Load the pictures of a wide room by distance.** `prop_asset_for_kind` asks for each
   prop of the room when it starts. Load what is near a view, and keep the art of a train.
   Bring a picture back before a fast train or a ship can see it.
3. **Do no work for platforms out of view.** `sync_moving_platform_visuals` writes a
   transform and advances a sheet for each drawn platform in each frame. Write only a
   change.
4. **Make still floors part of the ground.** Most platforms of the room are hidden floors
   with a speed of 0. `RoomCollision` adds each one to the shapes of the room in each tick.
   Do this in the engine for each platform that can never move, so that no map changes.
5. **Start fewer systems in each tick and each frame.** This is the same cost in a small
   room.
6. A trip out of the band asks for a map of the whole room, so that body waits 15 s once.

## Tools

- `hall_bench --room frontier_belt` measures a tick. `--cross 600` carries a player from one
  end to the other, and `--route-maps` times the maps.
- `scripts/measure/profile_desktop.sh --no-tracy` measures the game. Give it 4 CPUs
  (`taskset -c 0-3`) for the case that Jon had. A capture does not count while the VM works.

## Done when

- A fast crossing on 4 CPUs has no frame over 33 ms.
- A frame in the room takes at most 1.2 times the frame of a small Western room.
- `the_western_line` passes, and a rewind across a body that wakes gives the same state.
