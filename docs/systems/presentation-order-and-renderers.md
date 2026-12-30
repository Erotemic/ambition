# Presentation order and renderers

The simulation is 2D. Two renderers can draw it: the plane renderer (Bevy 2D)
and the card view (Bevy 3D, Cargo feature `card_view`). The card view draws
head on with an orthographic or a perspective camera. A renderer reads facts
and never writes them, so the choice cannot change combat, collision, control,
portals or rollback. Headless hosts install neither.

Select a renderer with `--renderer plane`, `orthographic` or `perspective`, or
in the Renderer panel of F3. The game, `capture_scene` and film checks start in
side-on 2.5D perspective. Select `--renderer plane` for 2D. Check the
renderer in the log when you compare pictures. A build without the
`card_view` feature can only draw the plane. The plane can omit effects
that need 3D geometry or depth. Keep controls and navigation usable in
both views.

## Four facts that are not the same

| Fact | Owner | Rule |
| --- | --- | --- |
| Mechanical depth (`DepthPlane`) | Simulation | It excludes bodies from contact and targeting. Do not change it to put art behind a panel. |
| Room and view visibility (`RenderLayers`) | View isolation | A mask. It does not give a paint order. |
| Paint order | Presentation | Which drawing covers another. |
| Physical depth of a card | Card view and room scenery | Perspective and parallax. It is not a 2D z value. |

Do not use a 2D z value as a mesh depth, and do not add a larger z offset to
bring an effect forward. State the role of the effect.

## Paint order

- **One body is one order block.** The block holds its parts, its held and worn
  art, and its flash. Two bodies on one plane never interleave by part.
  `order_block_tie` gives each body a tie that is fixed for its life.
- **An active rider sits in the block of its mount**, one seat over it. Use the
  active relation. `RidingOn` alone stays after the mount dies.
- **An outside hides who is in the thing.** A prop sheet's `cover` is drawn over the
  sheet's picture (`rendering/covers.rs`). It is behind each body that is not in the
  thing, and over each actor that is. It fades while a player is in the thing, so a
  player is never behind it. How to state one:
  `game/ambition_content/assets/data/prop_sheets/README.md`.
- **A vessel owns its seats.** A seated body goes one block under the near side
  of the vessel, with everything that it wears, holds or flashes. A room with
  several vessels orders each vessel as a whole (rear, riders, near side), then
  the next one. Do not order each panel against each body: two occupied vessels
  that overlap would make a cycle.
- **Every sort is total.** `sort_world_2d` and the sort of the card view end
  with a `DrawTie`, then the entity. A family that draws several overlapping
  pieces at one depth gives them a `DrawTie`. Without it, the pieces can swap
  between frames.
- **An attached drawing takes its depth from its owner's drawn root**, not from
  the player plane. This applies to held items, ropes, strings and tethers.

## One sample, two renderers

`RiggedLocalSample` is the whole local pose of a rigged body for this frame. It
is made once, before a renderer reads it. A sheet body, a prop and a platform
prepare one frame (`PreparedSpriteFrame`), and a mesh effect prepares one
`PreparedPlanarMesh`. Both renderers read these values. Neither reads the draw
entities of the other.

- A new world drawing uses a prepared frame, a prepared planar mesh, or a sprite
  marked `WorldSprite`. It then draws in both renderers and through portals.
- A writer of a drawing that a body owns joins `BodyOwnedDrawableSync`. Folded
  meshes and portal carry read the result after that set. Do not order an effect
  against a private system of another module.
- `fade(composite(parts))` is not `composite(fade(parts))`. A body that fades,
  or that a reader needs as one picture, is composed first.
- The plane renderer binds a 2D sprite or mesh only while a plane camera or a
  capture needs it.
- To find a scenery card that still takes its picture from a plane sprite, set
  the log target `ambition_render::card_plane_fallback` to debug.

## Views and cameras

`PresentedViewFrames` frames each view once: room, centre, roll and scale. Each
renderer places its own cameras from that frame. One view has one world
renderer. Do not stack a 2D and a 3D camera to mix the depth of one scene. The
interface and the comparison inset are separate passes.

The gameplay camera does not yaw or pitch. The orbit (middle drag) is for
inspection, and the engine crate `bevy_card_orbit` owns it for every 3D view.

Scenery has a fixed place in its room. The perspective view draws it there, and
the plane and orthographic views project it with the same head-on framing. No
observer moves or scales world scenery. A sky or a screen effect can follow the
view when its author says so. See
[room scenery](parallax-backgrounds.md#place-backdrop-layers-in-a-room).

## Portals

- A window draws at `PORTAL_WINDOW_Z`, over every drawable of the play plane and
  under the atmosphere in front of it. The part of a body behind the face is
  covered by the window, and the carry draws that part at the exit.
- Exit pieces keep the body order, vessel slot and local order of their source.
- Each observer has its own projection and capture. A view of one room must not
  reuse the capture of another room.

See [portals](portals.md).

## Check a change

Capture the same room, focus, zoom, tick and quality in each renderer with
`capture_scene --renderer`. Compare each picture with the intended scene, not
only with the other picture. For cost, use the
[matched timing recipe](../../scripts/measure/README.md#matched-2d-and-25d-frame-timing).
The work that is left is in the
[presentation plan](../planning/engine/presentation-order-and-25d-rendering.md).
