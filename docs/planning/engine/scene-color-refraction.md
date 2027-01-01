# Scene color sampling and ordered refraction

**State:** not built. The maintainer asked for a general renderer capability. Eve is the
first customer: her concealed body, and the pane of her *Prism* special, which has facets now
and does not bend the picture behind it. The method and the quality rules are proposals.

**Owners:** [presentation order](../../systems/presentation-order-and-renderers.md)
owns paint order. [Render and VFX](render-animation-and-vfx.md) owns effects.
[Portal views](../../systems/portals.md) owns projection and capture.
[Moveset reviews](../demos/moveset-reviews.md#the-look-of-eves-moves) owns Eve's look.

## Goal

Eve's concealment fades her body and draws moving facets in its mask. The background
shows through, but it does not move. With refraction, the edge of a column behind her
changes position inside her silhouette and stays in place outside it. An object in front
of her does not bend. She looks normal when the effect is off. The present look stays as
the fallback.

Do not change collision, AI perception, identity or combat for this picture. Glass,
crystal, water, heat and barriers can use the same capability. Ordinary glow and
particles do not need it.

## Why it needs a renderer change

A sprite shader cannot read the picture that it draws on. It needs a completed copy of
the scene up to its place in the paint order:

```text
draw what is behind -> copy the scene -> draw the refracting surface from the copy
    -> draw what is in front -> post-process -> interface
```

What exists and what does not:

- `screen_pass.rs` gives a camera pass a source and a target. It runs after the scene. A
  mask there would bend the foreground, and could sample the body itself.
- `BodyImageReader`, `BodyImage` and `BodySurfaceOverlay` give the body mask, with its
  region, anchor, flip and opacity. Use them. Do not make a second silhouette.
- `sort_world_2d` and `sort_by_card_depth` own the transparent order. A capture point
  must keep that order and must not add a new z value.

## Contract

A request names: the exact live source and room; the view, projection and portal path;
the place in the paint order; the mask and its geometry; the optical values; and the
completed source image for this frame.

- Content states the material and its values. It does not state a pass order or a texture
  ID. The simulation holds no texture or view.
- The body, its residual color and the surface are one appearance. Copy the scene before
  all of it.
- The mask is the alpha of the picture, not the concealment opacity. Do not multiply the
  effect two times.
- One composed mask serves all the parts of a body.
- A disabled effect asks for nothing. A missing source uses the present look for the whole
  appearance. Never use an old frame, the picture of another observer or a blank texture.

## Order of work

### RC1 — one surface, one visible customer

Start with the head-on perspective view. Use Eve in front of a striped wall and a column,
with a transparent prop behind her and an actor in front. Split the transparent phase at
her place in the order: draw the first part, copy, draw her, continue with the same depth.
Do not draw the world two times and do not clear the depth.

- A copy of the opaque pass is not sufficient, because it does not contain a transparent
  prop. A mask after the scene is not a substitute.
- A sample that moves can cross the edge of a foreground object. Compare depth and refuse,
  limit or fade that sample.
- One surface for each view is sufficient. Others use the fallback. Plane and orthographic
  can use the fallback until they have a correct capture.

### RC2 — material and coordinates

- Two coordinate systems: the sprite position selects the facet and the mask; the screen
  position selects the scene sample. Do not use atlas coordinates for the screen.
- Respect roll, zoom, render scale, projection, flip and portal clip.
- Replace the covered scene color. Do not add it a second time. State the color space, and
  apply the tone map one time. Resolve a multisampled source.
- Fade the shift near the edge of the view and the mask. Never sample another split view.
- Facet color and color separation are two controls. Use little separation.

A single sample is an approximation. It cannot show what is hidden or outside the screen.
That is acceptable for the first customer.

### RC3 — more surfaces, portals and lifetime

- If one surface is behind another, the front one can need the result of the first. Share a
  copy only when their regions do not overlap. Limit the copies for each view, with a stable
  priority. The rest use the fallback.
- In a portal, the source is the scene behind each piece in its own projection. Do not
  project the main camera's picture. Do not make a cycle between a portal view and a copy
  that uses it. An open window must continue to update.

## Cost and quality

Use the resolved visual quality. Copy only when a visible surface needs it, one time for a
view, and never to the CPU. Reuse and release the textures with the view. Mobile, web and low
quality keep the present look. Measure GPU time and texture memory with zero, one and two
surfaces before you select a smaller source or fewer samples.

## Review

- Walk behind and in front of a column and a transparent prop, on and off. The background
  moves only inside the silhouette, and an actor in front leaves no ghost in the mask.
- Compare the three projections, a second view and a portal. A path with no support shows the
  fallback.
- Change size and quality, and leave the room. The sources go away.

Deliver RC1 first. New stealth rules and new sprites are not part of this plan.
