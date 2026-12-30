# Rain on the sprites

This is step 10 of [Rain and thunderstorms](rain-and-thunderstorms.md), on its own page.

**Status:** plan, 2026-12-29. Nothing is built.
**Jon asked:** "It would be nice if rain fell on the sprite themselves - at least in ultra. Let's keep cheap rain, but I would like nice looking rain too."
**Method:** the code was read at `88361e34c0`. Nothing was built, and no frame was made. A number marked **tune** is a first value to look at in the frames. A percentage
is the confidence in a statement that comes from reading. Costs are estimates.

## The result

In Ultra, rain breaks on the drawn shape of a body: small crowns stand along the hat, the shoulders and the arm that is held out. The top edges shine, water runs down the coat, and drops
fall from the brim and the elbow. A body that comes in from the rain is wet for 20 seconds. Below Ultra nothing changes.

## What exists now

| Fact | Where |
|---|---|
| Rain is meshes that the CPU builds for each view, with a plain colour material | `crates/ambition_render/src/rendering/rain/mod.rs`, `sheets.rs`, `cover.rs` |
| A drop of the front sheet ends on the **box** of a body, for the first 16 bodies | `Cover::add_body`, `Lands::Body`. So a splash floats beside a thin head, or in a hat (95%) |
| Props with a roof have a measured line; small props have none | `rooflines.ron`, `RainOn::Roof` |
| **The CPU has no pixels of a sheet** | images load `RENDER_WORLD` only: `ambition_sprite_sheet/src/game_assets/mod.rs`. So the silhouette must be read on the GPU (95%) |
| The current image of a body: page, rectangle, size, anchor, flips | `BodyImageReader::get`, `BodyImage` in `rendering/body_image.rs` |
| A body drawn from parts is one image only while somebody asks | `ComposedBodyDemand`; the atlas has 36 cells on a page. Compositing is the cost: 49 ms against 2.5 ms for 100 bodies on a software renderer (`rigged.rs`) |
| An overlay that covers a body in both renderers | `hit_flash.rs`, `hit_flash.wgsl`: a quad, a uniform rectangle, and a `MeshTag` for what changes each frame |
| Ultra | `ShaderBudget.allow_showcase_materials` is true in Ultra only |
| Android has no shaders for 2D materials | as `hit_flash.rs`: `#[cfg(not(target_os = "android"))]` |

**S143** (95%, open): `run_from_the_eaves` makes `turn = (seconds * rate).fract()`, and `rate` has the factor `0.8 + 5.0 * wet`. While the street dries, `rate` falls, and the total time times the lower rate goes
back. So the drops run up.

## Decisions

1. **One overlay quad for each wet body or prop**, with one new material. The shader reads the alpha of the current frame around each pixel. No depth pass and no new target.
2. **The S143 law: no rate changes with the weather.** Each cell has a constant rate. More rain makes more cells active, by a threshold. So the phase can use plain time and can never go back.
3. **What changes each frame goes in the `MeshTag`**, not in the uniform. A uniform that changes makes a new bind group for each body on each frame.
4. **The cheap rain stays.** In Ultra all five layers are drawn as now. Only the splashes on the box of a body are left out, and only for a body that has the overlay.
5. **Houses keep the roof rain.** A prop gets the overlay if it is in the open, drawn at 320 px high or less, and has no roofline.
6. Wetness is only for the eye. It is not simulation state, is not saved, and has no rollback.

## The setting

`crates/ambition_persistence/src/settings/video/quality.rs`: beside `ActorGlowQuality`,

```rust
pub enum RainOnBodies { #[default] Off, Drawn }
```

with `#[serde(default)]` in the budget. `Drawn` in Ultra only. The page of custom quality shows it as "Rain on characters". Android and a device with no showcase materials act as `Off`.

## The data

The material `RainOnBodyMaterial`, in a new file `rendering/rain/on_bodies.rs`. All uniforms are `vec4`, as in `HitFlashMaterial`, so WebGL2 can read them.

| Binding | Type | Content |
|---|---|---|
| 0 | `vec4<f32>` `uv_rect` | the frame on its page: min, max |
| 1 | `vec4<f32>` `size` | the frame in world px (w, h); the margin in px; flip bits |
| 2 | texture | the page |
| 3 | sampler | its sampler |
| 4 | `vec4<f32>` `seed` | a hash of the body (x); 0 or 1, shown (y), for the warm-up quad; the pull of the world in the frame of the body (z, w) |

The uniform changes only when the frame of the animation changes, as with the flash, or when the body turns.

The `MeshTag`, 32 bits, four bytes from low to high:

| Byte | Name | Range |
|---|---|---|
| 0 | `soak`: how wet the body is | 0 to 1 |
| 1 | `fall`: how hard it rains on it now | 0 to 1 |
| 2 | `way`: the direction of the rain in the frame of the body | an angle, 256 steps |
| 3 | `bright`: the light, with lightning and night, as `bright` in `rain/mod.rs` | 0 to 2 |

`way` has the slant of the front sheet, turned back by the rotation of the body. So on a body that walks on a wall the crowns are on its side, where the rain comes from. The flips are applied to the sample only,
not to the direction.

**Soak**, one number for each body, in a presentation resource keyed by its `Entity`:

```
open: soak = min(1, soak + fall * dt / 4)     // 4 s in full rain, tune
dry:  soak = max(0, soak - dt / 20)           // tune
```

`fall` is `sky.rain` when the top of the body is in the open by the `Cover` of the ground, the ledges and the shelters, and 0 when it is under them. It moves at most 4 per second, so a step under a ledge does not blink.
A body that is `submerged` has `soak` 1 and `fall` 0. A body that came from another room keeps its value. Remove the row with the body.

## The shader

`rendering/rain/on_bodies.wgsl`. Copy the vertex stage, `AMBITION_CARD_MESH` and `SRGB_OUTPUT` from `hit_flash.wgsl`. The quad is the frame made larger by the margin, 16 px on each side. All lengths are in world px.

```wgsl
fn body(p: vec2<f32>) -> f32 {        // alpha at p, px from the top left of the frame
    let uv = p / size.xy;
    if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) { return 0.0; }   // never the next frame of the page
    return textureSampleLevel(page, page_sampler, mix(uv_rect.xy, uv_rect.zw, flipped(uv)), 0.0).a;
}
fn cell(id: f32, salt: f32) -> f32 { return hash2(vec2(id + seed.x, salt)); }
fn turn(id: f32, rate: f32) -> f32 { return fract(globals.time * rate + cell(id, 1.0)); }  // rate: a CONSTANT
```

`rain` is the unit vector of `way`; `side` is at a right angle to it. For a pixel `p` with `a = body(p)`:

1. **Crowns** (`a < 0.5`). March along `rain`: 5 taps, at 2, 4, 6, 9 and 12 px. The first tap over 0.5 gives the height `h` above the edge. No hit: go to 3.
   The column is `id = floor(dot(p, side) / 7)`. It is active if `cell(id, 2) < 0.75 * fall`. `t = turn(id, 2.6)`; the splash lives while `t < 0.45`, and `u = t / 0.45`.
   Draw two drops that leave the middle of the column: `x = ±5u`, `h = 10u(1 - u) * 1.6`, radius 0.9 px, alpha `0.8(1 - u)`. Add a thin line at `h < 1.2` while `u < 0.3`.
   Count the columns in the px of the frame, not of the world, so a body that walks keeps its columns.
2. **Sheen and runs** (`a >= 0.5`). Two taps against `rain`, at 2 and 5 px. If one is clear, this is a wet rim: add the water colour `[0.66, 0.77, 0.92]`, alpha `0.55 * soak`.
   Everywhere: darken with black at alpha `0.14 * soak`. Runs: columns of 5 px, active if `cell(id, 3) < 0.35 * soak`; a bright mark 1 px wide and 7 px long goes down at 40 px/s
   (`turn(id, 40.0 / 90.0)` over 90 px), alpha 0.35.
3. **Drips** (`a < 0.5`). March against `down`: 4 taps, at 2, 5, 9 and 14 px. The first hit gives the distance `d` below a bottom edge. The column is 9 px, active if `cell(id, 4) < 0.5 * soak`. `t = turn(id, 0.7)`.
   While `t < 0.55` the drop hangs and grows at `d = 0..2`. Then it falls: `s = (t - 0.55) / 0.7` seconds, `d = 0.5 * 900 * s * s`, and it fades from 10 to 14 px.
   `down` is the pull of the world in the frame of the body, not `rain`: a drip does not lean. `way` has the slant in it, so `down` comes from the uniform: `seed.zw`, which changes only when the body turns.
4. Multiply the light parts by `bright`. Discard if alpha is under 0.01. The output is straight alpha, blend mode `Blend`.

A drop seems to leave the brim and go. It does not need to reach the ground: the front sheet has many others.

`globals.time` wraps after one hour in Bevy. At the wrap each drop jumps one time. This is accepted.

**Eaves.** Drops from the roofs of houses are the CPU drops of `run_from_the_eaves`. They need no new work, only the repair of S143.

## The systems

`rain_on_bodies`, in the set of the rain, after `BodyOwnedDrawableSync` and after the rig driver:

1. If the budget is `Off`, or no room is under rain and no body is wet: remove the overlays and stop.
2. List the visible bodies in rooms of a drawn view, with `fall` or `soak` over 0.01. Sort by distance to the middle of the nearest view, then by `SimId`. Keep 24 bodies and 24 props.
3. A body that is drawn from parts needs one image: call `ComposedBodyDemand::declare` in `ComposedBodyDemandSet`, for the nearest 12 only (**tune**). The others keep the box splashes. A demand that another reader makes is free for us.
4. For each: one entity with the quad, the material, the `MeshTag` and `BodySurfaceOverlay::for_body(body)`; `overlay_transform(1.2)`, with the size larger by the margin. The flash is at 1.5 and the glow at 0.5, so the
   flash is above the water. A hidden body, a body with opacity under 0.05, or one in a transit gets none.
5. Write to the rain a set `DrawnWet`. `rain/mod.rs` does not call `add_body` for a body in this set. The set is empty below Ultra.

**2D.** `install_planar_material::<RainOnBodyMaterial>(app)`, and a warm-up quad, so that the first rain does not stop the game to build a pipeline.

**2.5D.** Implement `CardMaterialSource`, and add `install_card_mesh_material::<RainOnBodyMaterial>(app)` to the list in `card_view/world_mesh.rs::install`, beside `HitFlashMaterial`. The quad stands on the card of the body. `draws_on_card` is
true for a whole image only: a body in parts is composed first, so there is no `RiggedParts` case. The crowns are in the plane of the card, as the drops are.

**Split screen.** There is one overlay for each body, not for each view. Each view draws the same entity. `soak` is counted one time in a frame, also if two views see the body: use the `Cover` of the
first view, in the order of the seats, that shows it. The limits of 24 are for the whole screen.

**Portals.** `BodySurfaceOverlay::for_body` carries the overlay with the body. A body cut by a portal shows a cut crown for a few frames. This is accepted.

## Cost

| Part | Estimate | Limit |
|---|---|---|
| CPU: list, sort, tags | 0.05 ms for 48 | 0.3 ms |
| GPU: at most 10 taps for a pixel, about 60,000 pixels for a body at 1080p, 48 quads | 0.4 ms on a desktop card | 0.8 ms |
| Composed bodies: up to 12 cells | the largest part, and not known | measure; lower the 12 first |
| Memory | no new target; at most one atlas page | - |

To save pixels, end the marches at the first hit, and do not draw the crowns when `fall` is 0 or the drips when `soak` is 0.

## Steps

Each step is one commit.

1. **Repair S143.** It is also in the [static code review](../static-code-review.md). The agent that repairs it takes it out of both pages. `ViewRain` gets `drips: f64`. Each frame: `drips += (0.8 + 5.0 * wet) * dt`. In `run_from_the_eaves`, `own = 0.7 + 0.6 * dice(seed, 51)`, `turn = (drips * own + dice(seed, 52)).fract()`, and `rate = (0.8 + 5.0 * wet) * own` stays for the ages.
   Test: with `wet` that falls from 1 to 0 in 20 s, sampled at 60 per second, no drop of an eave has a smaller `y` than in the last frame, except when it begins again.
2. **The setting, `Soak`, and `DrawnWet`,** with no drawing. Tests: in the open, soak goes to 1; under a ledge it goes down and `fall` is 0; with two views it goes up as fast as with one; at High there is no row and the street mesh is the same as before.
3. **The material in 2D,** with crowns and sheen. Test: a body with a test image (a T shape) at Ultra has one overlay with the rectangle of its frame; a new frame changes the rectangle; the tag changes and the material does not when only the rain changes.
4. **Drips and runs.** Frames to look at: Scout, the hatted Hattie, a wide prop.
5. **2.5D, composed bodies, and split screen.** Tests: the overlay is on the card; 20 bodies in parts make at most 12 demands; the stop of the rain removes all overlays after the soak is 0.
6. **Measure and set the numbers.** Write them in the parent page.

Frames: `AMBITION_QUALITY_PROFILE=ultra capture_scene --weather storm`, in Hobford and in Math Town, by day and by night, in 2D and in 2.5D; and one at `medium`, which must be the same as before. The name of each picture has the profile in it.

## Traps

- Never multiply the total time by a number that changes. This is S143. `fall` and `soak` go in thresholds and alphas only.
- An active cell that stops must not vanish in the middle: compare the threshold with a soft edge of 0.1, and use it as an alpha.
- Do not clamp the coordinate at the edge of the frame: a foot at the edge would make a line of false body below it. Outside the frame is empty.
- A baked frame can have a margin of its own, or none. The larger quad covers both cases.
- A sheet with pixel art has a nearest sampler. The marches still work, and the crowns are not pixel art: round their px to the size of the art's pixel for such a sheet (`SpriteContent::is_pixel_art`).
- A body can change from parts to one image. The rig holds the composed image for some frames, so a body at the limit of 12 does not blink; but keep a body in the list until it is 2 places beyond the limit.
- Do not wet a body that is a hologram, a ghost, or a picture in a gallery room indoors: `fall` is 0 indoors, and `soak` is 0 for a body that never was in the rain.

## Out of scope

Wet ground under each foot, reflections in the coat, water in the simulation, umbrellas (a carried umbrella is a good later step: it is a cover), snow, and splashes on houses from the shader.

## When it is done

In Ultra, the crowns are on the shape and not on the box, in both renderers. A body dries under a roof. No drop goes up. Below Ultra the frames are the same as before, except for the eaves, which are repaired.
