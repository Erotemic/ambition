# Presentation order and optional 2.5D rendering

**State:** the plane renderer and the card view share the order, the samples and
the scenery. The desktop rollout is complete. The device comparison and the
portal joins are open.

**Current authority:** [presentation order and renderers](../../systems/presentation-order-and-renderers.md)
states how the renderers work now.
[Parallax backgrounds](../../systems/parallax-backgrounds.md) owns room scenery.
[Characters from parts](../../systems/rigged-sprites.md) owns the body sample.
**Execution:** [PRESENTATION-COMPOSITION](../queue.md#presentation-composition--order-appearances-and-add-a-25d-view).

## Perspective-first rollout (selected 2026-12-11)

The maintainer selected side-on perspective as the artistic target and the
desktop default.

- Plane and orthographic stay supported, and stay near the head-on perspective
  composition where that is practical. Do not limit the perspective picture to
  copy the old 2D composition.
- Normal play has no yaw or pitch. The gravity roll stays part of the camera.
  Orbit, angled views and the comparison inset are inspection tools. The edge
  of a finite card in an orbit is not a defect.
- A plane-only build stays independent. It must not use a 3D camera.

## Rules to keep

- Do not carry scenery as a `Prop`. A prop gets its art size from its body box,
  so art with clear margins goes to the wrong place.
- Do not weaken the room bounds rule for gameplay entities. Only
  `PRESENTATION_ENTITIES` can be outside a room.
- Do not derive the place of world scenery from an observer, a viewport or a
  resolution. A sky or screen effect that follows the view must say so.
- Do not solve one global order graph. An order comes from the owner of the
  assembly, and ordinary objects do not pay for it.
- Do not make the gameplay engine generic over a renderer. Two concrete
  adapters with shared prepared values are sufficient.
- A second view must not calculate the animation again.
- The hidden source of a tinted card must not come back with an opaque
  fallback material. It draws a black square.

## Device performance and defaults

On a physical desktop GPU, a Steam Deck and an Android device, compare plane,
orthographic and perspective. Use matched rooms with the same framing, quality
and pose. Include an active portal and a split view. Record CPU and GPU time,
frame pacing, draws, passes, image bytes, sample reuse, and what a mode change
releases. Then decide the default of each device. Android, iOS and Steam Deck
use plane until then. One APK with `card_view` can select all three modes.

- The [Android baseline](../../../dev/ambition_dev_measurements/summaries/android-side-on-renderer-20261128.md)
  has one run for each room and mode, and no GPU attribution. Side-on drew fewer
  frames than plane there. Do not attribute the full difference to the 3D
  renderer.
- That run showed a black square on Scout. The cause is repaired in the source.
  Confirm it on the Pixel 5.
- The desktop numbers come from a software adapter. They are not device cost.

Procedure: [matched frame timing](../../../scripts/measure/README.md#matched-2d-and-25d-frame-timing).

## Other open work

- **Portal joins.** [Portals](../../systems/portals.md#rendering) owns the
  projection and capture for each observer, and the order across rooms. Test a
  scaled mouth, a turned mouth, and two views of one room with a carried body.
  Do not claim portal agreement from a room that has no active capture.
- **Plane-sprite fallback.** A card can still take its picture from a plane
  sprite while its art loads. The log target
  `ambition_render::card_plane_fallback` names it. Keep the log until a prepared
  frame exists for that state, then remove the fallback.
- **Blended art.** Portal intersections, group fades and filtered edges in
  perspective need a visual review when a customer shows a defect.

## Authoring and installation

Put the slots of a new assembly and its mesh or material binding beside the
owned art source. Do not make a universal scene export. Request a mesh or
material only when a view needs it. A Cargo feature adds a renderer, and a view
selects an installed renderer.

## Focused acceptance and cost boundaries

- Simulation facts are equal with either renderer, with both, or with none.
- Use visible parts and effects: Scout on the cart bed, with another actor
  beside it, in a jump inside, in the exit, in a flash and with a held item.
  Also use two carts that overlap, and two live rooms with one authored actor ID.
- Create and retire each view alone. The image demand of one view must not
  remove the sample of the other view.
- A numeric depth test alone does not prove the order. Inspect a capture.
