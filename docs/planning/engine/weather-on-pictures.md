# Rain on a picture

## Sandbox prototype

Go to `rain_lab` or take the Rain Lab door in the Sandbox basement
between Breakables and Switch Lab. Use the middle switch for drizzle,
the right switch for a storm and the left switch to clear the sky and
redraw. The room has its own climate. The sketch on the left loses
its colour in streaks. The portrait on the right stays intact under
glass. Try a storm halfway through the wash.

- [Room generator](../../../game/ambition_map_assets/ambition_content/generators/rain_lab/make_specs.py)
  places the controls and both slates. [Picture data](../../../game/ambition_content/assets/data/prop_sheets/various.ron)
  holds the two drawings. See [prop sheets](../../../game/ambition_content/assets/data/prop_sheets/README.md#chalk-pictures)
  to add a picture.
- [Chalk rendering](../../../crates/ambition_render/src/rendering/rain/chalk.rs)
  uses the existing colour meshes in both views. It divides lines into
  grains once at placement. Nearby grains release in groups. The time
  to wash depends on rain intensity. The glass keeps a static portrait
  and moves only water. No new texture, shader or entity per drop is needed.
- This experiment uses the presentation clock and the open sky of the
  room. It assumes an exposed upright face. A roof has no effect on it.
  The climate switch uses the usual region flags. The pigment has no
  save or rewind state. Rebuilding the room starts the picture again.

The first camera view cut off the pictures. Map commit `aa683fd` keeps
both faces and all three controls in view at walking distance. We checked
the basement entrance, wash and reset in 2.5D and the storm in plane
view. Both captures used Medium quality. The test
`only_the_exposed_lines_wash_off` checks the two finishes and the reset.

## Second use

Put a temporary route sign on an upright wall. Give
the player time to read it. Thin threads of colour run down the wall in
light rain. At the end the wall is bare. Put a second sign under glass.
Water moves across it in a storm. Its edges and colours stay sharp.

This is a small test for [story mechanics](../game/story-mechanics.md).
It combines a permanent change to the world with a visual effect. It also
gives another platformer an ordinary use for the same work. A map maker
can change the sign, the finish and the weather without a Rust change.

## Try a second wall

Use a small existing test room with an exterior theme and an unobstructed
front face. Put the exposed and protected signs side by side. Use separate
placements for the wall and its pictures. Give each picture a stable id.
Keep collision, roof geometry and navigation on the wall. Put the contact
shadow behind the picture. Test the default perspective camera at walking
distance before making close views.

1. **Prove the change with ordinary art.** Author a clear, a running and a
   bare state. Use a scene with a cast hold so movement can continue. Use
   the existing climate and one durable fact for the lost sign. First try
   the existing placement conditions and removal command. Check both the
   current room and a later visit. If an ordinary authored sequence gives
   the required result, keep it. A single staged change needs no simulation
   of water.
2. **Prove the look.** Compare a short authored strip with a material on
   the same rectangle. Keep the strip if it reads well and meets the asset
   budget. Use the material when variable timing, reuse across pictures or
   texture cost warrants it. Both paths read the same progress.
3. **Prove reuse.** Have a second author put a washable race number and
   a protected badge on a different wall. Change the duration and artwork
   through data. Promote a shared surface response only if both examples
   need it. Keep the provider in charge of which changes matter to play.

## Existing owners and limits

- [Weather](../../../crates/ambition_time/src/weather.rs) already gives
  `Climates::now` and `Sky::rain`. A scene can hold a climate with
  `world.set_region weather_<climate> drizzle`. Use
  [`world.weather <climate> rain`](../../../crates/ambition_platformer2d_runtime/src/world_facts.rs)
  to observe the rain before starting the wash. The condition accepts
  `dry`, `rain` and `storm`. Drizzle counts as rain. Release the hold with
  `world.set_region weather_<climate> free`. A hold affects the whole climate, including other
  rooms. Give the test area its own climate. Let one scene own the hold.
  Release it on completion and interruption. Check a second live room.
  A room preview or `AskedSky` only changes the picture.
- [Rain](../../../crates/ambition_render/src/rendering/rain/mod.rs) draws
  lanes per view. [Cover](../../../crates/ambition_render/src/rendering/rain/cover.rs)
  uses their width and slant. [Water on bodies](rain-on-sprites.md) has
  a quality switch and a drawing budget. A camera, a drop, or a wet sprite
  must never decide that the sign is gone.
- [Prop sheets](../../../crates/ambition_sprite_sheet/src/prop_sheets.rs)
  have `SignInk::Chalk`. It selects a label style. Use an authored image
  for multicolour strokes. Keep glass and flowing water out of still art.
- [Scene beats](../../../crates/ambition_cutscene/src/lib.rs) give
  `Wait`, `Attempt`, `Branch` and `SceneHold::Cast`. The cast version
  lets other bodies move and has no skip or dialogue prompt. Use a normal
  room scene only if the game needs a skippable sequence. Make a required
  change survive the skip. A renderer cannot acknowledge scene completion.

## If exposure must control play

Try this small contract only when rain can stop, shelter can change, or a
player can leave during the wash and return to a partially lost picture.
These names describe proposed data. They are not accepted file fields.

| Input | Owner | Example |
|---|---|---|
| Surface, local rectangle, draw order | LDtk placement and picture definition | Front of a wall, below the glass |
| Image, runoff mask, finish | Published art and material | Porous chalk or sealed ink |
| Exposed or sheltered, climate | Room placement | Exposed exterior |
| Duration at reference rain, result | Game definition | Lose the sign after 6 seconds at drizzle |

Start with fixed exposure on the face. A roof above a sprite and rain on
a vertical wall are different questions. If a moving shutter matters,
use its existing open state. Defer geometric sampling until a moving
obstruction really needs it.

Keep one value for the lost fraction of a changing picture. Accumulate
rain on fixed simulation ticks. For the example, divide the tick duration
by 6 seconds and multiply by rain divided by the drizzle rate. Clamp the
total to one. Dry weather pauses it. A sealed surface takes no loss.
Use the owner's normal deterministic time representation. Bind climate
and placement at construction. Read one intensity per active climate per
tick. A completed sign needs no further updates.

Use the save identity of the placement and the live room's existing write
and rollback path. One simulation owns the value even in split screen.
Publish the completion once on the transition to one. Store only the
durable result after it commits. Preserve any partial value on save and
unload if the design admits it. Start with pause while unloaded. For a
scene that must finish during absence, settle the result on exit instead.
Choose one rule per use. Do not simulate unloaded rooms or save pixels.

## Paint direction

- Let the eye read a dry silhouette first. Keep broad warm and cool shapes
  apart. Use a few bright flecks of dry pigment against a quiet wall.
- Let water catch along the bottom of strokes. Pull thin rivulets from
  those points at different times. Keep dense colour at the head. Leave
  translucent, broken trails below. Let the last grains hold in the tooth
  of the wall. End on clean wall texture. A uniform fade loses the gesture.
- For the material trial, sample the source above each output point along
  gravity in wall space. Vary release time and width with a small stable
  mask. Use linear light and premultiplied colour for the blend. Give the
  quad room below the art for the longest run. Clamp sampling to the
  picture so an atlas neighbour cannot bleed into it.
- On glass, carry narrow highlights and clear drops across the image.
  Keep pigment fixed. Retain the silhouette under reduced flashes and in
  a still frame. Use the existing weather sound. Leave room for silence.

## Evidence to keep

| Check | Required observation |
|---|---|
| Headless, one view and two views | The same input gives the same final placement and completion tick. Reversing camera order changes neither. |
| Dry interval, save midway, rewind across completion | No loss while dry. The resumed run agrees with uninterrupted play under the chosen absence rule. No second reward or scene. |
| Glass and bare wall | Rain leaves the protected image intact. Loss of ink leaves the wall solid. A new image can occupy the same face. |
| Art review | Compare dry, first runs, peak colour, last trace and glass at the same distance in 2.5D Medium. Then check plane, low cost settings and a narrow screen. The change must still read with sprite wetness off. |
| Cost | Compare no sign, one active sign and a wall of signs in the same rain. Record CPU time, GPU time, draw calls, texture bytes and a second view against the [performance plan](performance-and-iteration.md). |

Cull by the existing room and camera bounds. Share textures across views.
Aim for one bounded quad per visible picture in the material trial.
Avoid full screen passes, per-drop entities, GPU readback, and per-frame
asset checks. If a weak device only shows authored stages, keep the
same timing and result. Report measurements with the device and profile.
