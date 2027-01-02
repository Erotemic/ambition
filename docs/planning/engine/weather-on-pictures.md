# Rain on a picture

**State:** a prototype is in the Rain Lab. A use on a route is open. Rain itself is in
[weather](../../systems/weather.md).

## Sandbox prototype

Go to `rain_lab` or take the Rain Lab door in the Sandbox basement
between Breakables and Switch Lab. The sketch on the left loses its
colour in streaks. Glass protects the portrait on the right.

Press the active weather switch again to clear the sky and draw again.
You can also select another switch during a change. The red lever
shows the selected state. Each `ShowFlag` switch reads the world flag
that has the same id as the switch.

| Switch, from left to right | State of `weather_rain_lab` | Result |
| --- | --- | --- |
| Clear and redraw | `clear` | Stop the rain and restore the sketch. |
| Drizzle now | `drizzle` | Start light rain at once. |
| Storm now | `storm` | Start heavy rain at once. |
| Build drizzle | `drizzle_in` | Bring in clouds and change to light rain. |
| Build storm | `storm_in` | Change to heavy rain without a set lightning cue. |
| Lightning first | `storm_intro` | Start dry. Show lightning, play thunder, then start the rain. |

- [Prop sheets](../../../game/ambition_content/assets/data/prop_sheets/README.md#chalk-pictures)
  tells how to add a picture. `various.ron` has the two drawings.
- `crates/ambition_render/src/rendering/rain/chalk.rs` divides lines into grains once, and
  releases them in groups. It uses the existing colour meshes in both views.
- It uses the presentation clock and the open sky of the room. A roof has no effect on it. The
  pigment has no save or rewind state: a new room starts the picture again.

- The camera shows both pictures and the six controls at walking distance. The test
  `only_the_exposed_lines_wash_off` checks the two finishes and the new start.

## Open: second use

Put a temporary route sign on an upright wall. Give the player time to read it. In light rain,
thin threads of colour run down, and at the end the wall is bare. A second sign under glass
stays sharp. Start when a scene or a route asks for it. See
[story mechanics](../game/story-mechanics.md).

1. Use ordinary art first: a clear, a running and a bare state, one durable fact for the lost
   sign, and the existing placement conditions. Test `world.weather` before the wash starts. If
   this gives the result, keep it.
2. Give the place its own climate, and let one scene own the hold.
3. Keep collision and navigation on the wall, not on the picture.

A camera, a drop or a wet sprite must never decide that the sign is gone.

## If exposure must control play

Do this only when rain can stop, shelter can change, or a player can return to a picture that
is partly lost.

- Keep one value for the lost part of a picture. Add to it on fixed simulation ticks, in
  proportion to the rain. Dry weather pauses it, and a sealed surface takes no loss.
- State the exposure of the face in the placement. A roof above a picture and rain on a
  vertical wall are different questions.
- Use the save identity of the placement and the write path of its live room. Publish the
  completion once. Do not save pixels, and do not simulate unloaded rooms.
- Choose one rule for absence: pause, or settle the result on exit.

## Paint direction

- The eye reads a dry silhouette first. Water catches along the bottom of strokes, and thin
  rivulets start there at different times. Dense colour stays at the head. Trails are broken
  and translucent. The last grains hold in the tooth of the wall. A uniform fade loses this.
- On glass, narrow highlights and clear drops cross the image. The pigment stays fixed.
- The change must read at walking distance in 2.5D Medium, and in a still frame.
- Use one bounded quad for a picture. Use no full-screen pass, no entity for a drop, and no GPU
  readback.
