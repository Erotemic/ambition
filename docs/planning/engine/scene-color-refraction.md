# Scene color sampling and ordered refraction

**State:** proposed, 2026-12-14. Eve is the first customer. The maintainer
requests a general renderer capability and a planning document. The capture
strategy and quality policy below are proposals, not completed work.
Source review: `afa7f7000eef` and the Eve optical camouflage V1 overlay.
No new GPU implementation or performance measurement was made for this plan.

**Owners:** [presentation order](presentation-order-and-25d-rendering.md)
owns scene and local order; [render and VFX](render-animation-and-vfx.md)
owns effects; [portal views](portals-one-transit-for-every-mover.md) owns
projection and capture lifetime. [Eve's optical camouflage](optical-camouflage.md)
owns her visual direction and future concealment state. This is an extension
of these systems, not a new presentation engine or execution queue.

## Customer and goal

Eve can toggle an innate optical camouflage ability. V1 fades her current
body picture and draws moving prismatic facets through its alpha mask.
Ordinary alpha blending lets the background show through, but it does not
change the position of anything behind Eve. For true refraction, a column
edge behind her must change position inside her silhouette. The same edge
must stay unchanged outside it. A column or actor in front of her must not
be bent by her effect.

Use the existing hood, pose, facing, cloak and equipment picture. The visual
must turn off cleanly. Eve must look normal when concealment is off. The
current iridescent transparency remains a valid low-cost approximation.
Do not change collision, the AI perception model, character identity or
combat admission to implement this visual. The eventual ability state drives
the visual; the Hall's temporary skin selector is not an engine requirement.

The reusable feature is access to scene color at a declared position in the
presentation order. Other customers can use it for glass, crystal, lenses,
water, heat haze, magical barriers and energy fields (including Mallory's).
Not every effect requires refraction. In particular, keep ordinary glow,
particles and broad camera distortion on their existing paths.

## The source texture is a separate input

A sprite fragment shader normally receives the sprite image, its UVs and
material parameters. Alpha blending combines the result with the destination
color after the shader runs. It does not give the shader the destination as a
readable texture. The shader must not sample the color attachment into which
it draws. A completed, sampleable source image and a distinct writable color
attachment solve that problem.

Conceptually, for one view and one refractive surface:

```text
Draw the background and objects behind the surface
                    |
                    v
       Capture / resolve scene color C_before
                    |
                    v
   Draw the refractive surface with its own mask
    (read C_before, write a different attachment)
                    |
                    v
 Draw the remaining foreground and ordinary effects
                    |
                    v
         Camera post-process, then UI
```

This is a dependency on the already presented scene, not an independent
camera aimed at the same room. Retain the same sampled pose, time, camera,
projection and order for both the source and the final picture.

## Current source and the missing seam

- `crates/ambition_render/src/screen_pass.rs` implements a typed
  `ScreenPass` and calls `ViewTarget::post_process_write()`. It binds the
  current texture as a source and draws to the other texture. The current
  Spirit, Void and Filter stages run after tone mapping in the Core2d and,
  with `card_view`, Core3d post-process schedules. This establishes a useful
  camera-local texture and binding pattern. It does **not** give a body
  shader the scene before that body. A late mask over the final scene would
  also distort foreground objects, and could sample the body itself.
- `screen_pass/fields.rs` and `view_in_target` provide view projection and
  viewport handling examples. `spirit_field.rs` already provides localized
  screen ripples with quality gating. Keep that broad post-process effect
  separate from ordered refraction unless its contract changes explicitly.
- `rendering/body_image.rs` provides `BodyImageReader`, `BodyImage`, and
  `BodySurfaceOverlay::for_body`. The image has its texture region, anchor,
  transform, flip and opacity. Rigged bodies can request one composed image
  before the rig driver. Use this to obtain Eve's mask; do not reconstruct a
  second character silhouette or change her actual collision bounds.
- `rendering/vessel_order.rs::sort_world_2d` and
  `rendering/card_view/paint_order.rs::sort_by_card_depth` are the existing
  transparent draw-order owners. `BodySurfaceOverlay` stays in its owner's
  order block, and uses the body portal relationship when enabled. A capture
  boundary must preserve these semantics, not allocate a global magic Z.
- `game/ambition_content/src/presentation/optical_camouflage.rs` and its
  `shaders/optical_camouflage.wgsl` from V1 implement the current fallback
  with body-image sampling, time and opacity. These are the pilot content
  adapter and material, not the place to implement a private capture engine.

## Shared contract

A scene-color request identifies a refractive draw or an ordered group of
refractive draws. Its source is the composited color of the same view up to
that group's declared insertion point. Distinguish these facts:

| Fact | Meaning |
| --- | --- |
| Occurrence | Exact live source and room/session; not an NPC name or authored ID. |
| View | Observer, render target, viewport, projection, frame and, for a portal, directed capture path. |
| Order boundary | Position in the prepared appearance order, with stable tie and local slots. |
| Mask and geometry | Current texture alpha, UV region, anchor, facing, placement and clip. |
| Optical parameters | Displacement field, transmission, tint, dispersion, glints and strength. |
| Source lease | Completed sampleable image, extent, format and identity for this frame and boundary. |

Names in this table describe roles, not a required public API. Keep the
source lease in the renderer. Publish a shared optical request through the
existing prepared appearance route so plane and card consumers can lower it
to their own render passes. Do not put textures or view handles in simulation
state. Content declares the material and optical parameters, not Bevy pass
order or texture IDs.

The original sprite, any residual visible color, and the refractive surface
form one appearance. Sample the scene before that appearance, not after its
residual body draw. If necessary, compose the residual body and the optical
surface in a single material. The unchanged scene outside the mask must pass
through. The alpha of the sprite image defines coverage, independently of
its concealment fade. Do not multiply the mask by the residual body opacity
and accidentally weaken the effect twice. Use the current composed mask for
multiple body parts so they do not each refract the same scene.

A disabled effect needs no source request. A missing or unready source must
select the current transparency fallback for the whole affected appearance.
Do not switch to a stale frame, a different observer's picture or a blank
texture. Do not retain a scene-color image as a simulation or asset-library
object.

## Ordered rendering strategy

### RC1 - One refractive boundary, one visible customer

Start with the normal head-on 2.5D perspective view, the primary artistic
target. Use Eve in the Hall or a small scene with a striped wall, a column
behind her and a separate object or actor in front of her. The selected
first implementation must produce visible displaced background detail,
not just a new infrastructure API. Keep 2D and 2.5D orthographic supported;
use the same optical meaning on all three paths. They may use the existing
fallback until the correct capture path is available.

Inspect the current resolved Bevy render phases and attachment capabilities
before choosing the backend mechanism. A mid-phase split at a declared
transparent order boundary, with a source copy or resolved intermediate
texture, is the preferred initial route. Render the ordered prefix, end its
pass, make a sampleable source, render the optical surface into the output,
and continue the suffix with the existing depth and color state. Do not
clear prior color/depth or draw ordinary world geometry twice. If the
existing phase API cannot express a split cleanly, use explicit ordered
passes or an intermediate composite with equivalent semantics. Reuse the
existing phase ordering and prepared draws; do not introduce a separate
world renderer for this material.

For the first slice, admit one supported boundary per view, with a visible
fallback for other requests. A capture of the opaque/background pass alone
is not sufficient if an ordinary transparent actor or prop behind Eve is
absent from it. The pilot must include such an object. A whole-scene
post-process mask is not a substitute for the required ordered prefix.

In perspective, a simple prefix is correct for ordered cards and surfaces
whose relevant fragments are behind the refraction plane. A scene with
opaque 3D meshes can already contain foreground pixels at the proposed
boundary. Preserve the actual depth test and make source sampling safe:
use a depth/coverage-aware source or a correctly partitioned scene when
needed. A displaced sample can also cross a foreground edge even if the
undisplaced fragment passes the depth test. Reject, clamp, or fade that
sample when its depth is in front of the refractive surface. Do not claim
correct refraction of arbitrary intersecting meshes from a color-only copy.
For cases that the first slice cannot represent, use the fallback rather
than show the wrong object through the surface.

### RC2 - Material and coordinate contract

Use two independent coordinate systems. The sprite-local coordinate chooses
facets, mask, normal/displacement and animation. The screen coordinate
chooses the source scene sample. A fragment can derive the second coordinate
from its projected position and the source viewport. Do not use sprite-atlas
UVs as screen UVs. Do not use an unprojected world coordinate for the source
texture. Respect camera roll, zoom, target resolution, render scale,
projection, image flip and portal clipping.

Illustrative WGSL (not a drop-in Bevy material):

```wgsl
let mask = textureSample(sprite_image, sprite_sampler, atlas_uv).a;
let offset_px = facet_offset(local_uv, effect_time) * strength;
let source_uv = source_uv_from_fragment_position(fragment_position);
let uv = safe_source_uv(source_uv + offset_px / source_extent_px);
let refracted = textureSample(scene_before, scene_sampler, uv).rgb;
```

The output combines the sampled color, transmission, residual sprite color,
prismatic tint and glints. Mask the result against the destination with the
correct blend law. For example, in a matching linear color space a premultiplied
replacement is `mask * optical_color` with alpha `mask`. It replaces covered
scene color with the refracted color, rather than adding it a second time.
Preserve existing antialiasing at the silhouette. Define the source format
and color space at the selected pass, and apply tone mapping exactly once.
Resolve multisample color to a compatible sampleable texture where required;
retain the depth/coverage state for the subsequent draws. Do not assume
that a late, tone-mapped `ViewTarget` can serve an earlier HDR material.

Eve's triangular facets provide a small direction field. Neighboring facets
can bend a straight edge by slightly different amounts. A small optional
channel separation samples red, green and blue at different offsets; use it
sparingly. Iridescence changes the facet color; dispersion changes the scene
sample. They are distinct controls. Fade the displacement at the view border
and mask boundary when necessary to prevent clamped-edge smears. Source UVs
must never sample another split-screen viewport or outside a portal capture.
If the source region is cropped, reserve a guard band for the maximum offset
or reduce the offset near its edges. Begin with a small displacement at normal
camera scale; tune it in play, not as a fixed gameplay measurement.

A single scene-color sample is a screen-space approximation, not ray tracing.
It cannot recover hidden surfaces, reconstruct offscreen scenery or show a
physically correct path through arbitrary overlapping transparent solids.
These limits are acceptable for the first customer. Avoid a full optical
simulation unless a later customer needs it.

### RC3 - More surfaces, portals and lifetime

When the first customer is working, extend admission to multiple boundaries.
If A is behind B, B may need to sample the scene including A's completed
result. The dependency is acyclic in the established paint order. Surfaces
at one boundary can share a snapshot only when that approximation is valid:
for example, their expanded sampling regions do not overlap or the material
explicitly accepts a common source. Do not use one early snapshot for all
surfaces and call it exact ordered refraction. Bound the number of captures
and give requests a stable, view-local priority under budget pressure.
Over-budget requests retain their fallback. Do not implement arbitrary
recursive self-refraction.

Portals need the same contract in their own view. A body crossing an aperture
can have multiple clipped presented pieces. The source must be the scene
behind each piece in its actual projection and directed portal path, not a
main-camera screenshot projected into another room. A portal picture can be
part of the captured background once its dependency is complete. Do not
create a capture cycle between a scene source and the portal view that uses
it. Follow the existing portal admission and retirement rules, including the
rule that an open portal captures its current presented frame. A portal
capture that cannot admit the optical work uses the fallback; it does not
freeze an open window. Preserve the directed clip and occurrence identity
across room transitions, comparison views and local multiplayer.

## Cost and quality

Use `ResolvedVisualQuality` and the existing view policy. Begin with one
on-demand source per view. Reuse compatible scratch textures, release them
according to their view lifetime, and invalidate/recreate on extent, format
or sample changes. Never copy the scene once per body part or once per frame
when no visible surface needs it. Do not read the source back to the CPU.
Share snapshots when the order contract permits it. A bounded lower-resolution
source, a smaller guarded region, reduced sample count or single-channel
refraction are potential optimizations. Compare actual images and costs
before choosing any of them. Keep the V1 transparency and shimmer available
for mobile, web, low tiers and unsupported cases. Do not make the selected
fallback depend on a different simulation state.

Measure the additional GPU work and transient texture memory in the existing
visual capture and performance tools, with one and two active surfaces.
Record view size, format, MSAA, renderer and quality. Include no-active-effect
cost. Do not promise a frame-rate budget before these measurements. Do not
make global renderer conversion, full-cast migration or a new render graph
framework a prerequisite for Eve.

## Playable result and review

Use the Hall's existing conceal/reveal controls first. Expose a temporary
inspection mode that can show the source image, mask and final composite and
adjust displacement, facet scale, transmission and dispersion. In ordinary
play the effect should be restrained: a warped glimpse of the background,
faint prismatic edges, and smooth activation/reveal. Keep the blue eyes,
hood and body art of visible Eve unchanged.

Collect a small number of useful captures or a brief playable comparison:

- Toggle on/off while walking past a column and a transparent prop. The
  background shifts inside the silhouette, not outside. An actor in front
  remains in front, with no sampled ghost of that actor inside the mask.
- Compare perspective, orthographic and plane at normal gameplay framing.
  Check a second viewport and a portal when those backends are enabled.
  Unsupported paths must show the defined fallback, not an incorrect sample.
- Exercise a second surface, a resize or quality change, and room exit.
  Check that sources follow the correct view and are retired. A disabled
  effect adds no capture work.

Use focused checks for the source/order/lifetime invariants when they are
cheap and useful. Do not add a large speculative test corpus or require
maintainer playtest approval to mark an implementation slice complete.
A native capture demonstrates the visual; the maintainer can refine the
look through ordinary playtests. The next agent should deliver the visible
RC1 slice before attempting all subsequent work. No stealth mechanics or
new character sprites are part of this plan.
