# Rain on a picture

**State:** a prototype is in the Rain Lab. A use on a route is open. Rain itself is in
[weather](../../systems/weather.md).

## Sandbox prototype

Take the Rain Lab door in the Sandbox basement, or start in `rain_lab`. The middle switch
gives drizzle, the right one a storm, and the left one clears the sky and draws the pictures
again. The sketch on the left loses its colour in streaks. The portrait on the right stays
under glass.

- [Prop sheets](../../../game/ambition_content/assets/data/prop_sheets/README.md#chalk-pictures)
  tells how to add a picture. `various.ron` has the two drawings.
- `crates/ambition_render/src/rendering/rain/chalk.rs` divides lines into grains once, and
  releases them in groups. It uses the existing colour meshes in both views.
- It uses the presentation clock and the open sky of the room. A roof has no effect on it. The
  pigment has no save or rewind state: a new room starts the picture again.

- The camera shows both pictures and the three controls at walking distance. The test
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
