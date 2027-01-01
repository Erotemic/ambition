# Presentation order and optional 2.5D rendering

**State:** the plane renderer and the card view share the order, the samples and the
scenery. The portal joins are open.

**Current authority:** [presentation order and renderers](../../systems/presentation-order-and-renderers.md)
states how the renderers work. [Parallax backgrounds](../../systems/parallax-backgrounds.md)
owns room scenery. [Characters from parts](../../systems/rigged-sprites.md) owns the body
sample.

## Direction (maintainer, 2026-12-11)

Side-on perspective is the artistic target and the default for games and captures.

- Plane and orthographic stay supported by explicit selection. Do not limit the perspective
  picture to copy the old 2D composition.
- Normal play has no yaw or pitch. Orbit and angled views are inspection tools. The edge of
  a finite card in an orbit is not a defect.
- A plane-only build stays independent. It must not use a 3D camera.

## Rules to keep

- Do not carry scenery as a `Prop`. A prop gets its art size from its body box, so art with
  clear margins goes to the wrong place.
- Do not weaken the room bounds rule for gameplay entities. Only `PRESENTATION_ENTITIES` can
  be outside a room.
- Do not derive the place of world scenery from an observer, a viewport or a resolution.
- Do not solve one global order graph. An order comes from the owner of the assembly.
- Do not make the gameplay engine generic over a renderer. Two concrete adapters with shared
  prepared values are sufficient. Do not make a universal scene export.
- A second view must not calculate the animation again. Retiring one view must not remove
  the sample of the other.
- The hidden source of a tinted card must not come back with an opaque fallback material. It
  draws a black square.
- Simulation facts are equal with either renderer, with both, or with none.
- A numeric depth test alone does not prove the order. Inspect a capture.

## Open

- **Portal joins.** [Portals](../../systems/portals.md#rendering) owns the projection and the
  capture for each observer. Test a scaled mouth, a turned mouth, and two views of one room
  with a carried body. A room with no active capture proves nothing.
- **Plane-sprite fallback.** A card can take its picture from a plane sprite while its art
  loads. The log target `ambition_render::card_plane_fallback` names it. Remove the fallback
  when a prepared frame exists for that state.
