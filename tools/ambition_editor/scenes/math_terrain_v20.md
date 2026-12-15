# Math Dimension: fractured terrain (V20)

This pass changes the exterior rock art for the mountain, highland, cavern,
and foreground targets. It does not change scene locations or solid outlines.

- Keep the primary affine and fractal shapes.
- Keep the top edges of the proposed solid surfaces and the terrain joins.
- Add small fractures to exposed edges. On solid terrain, put these fractures
  inside the original outline.
- Use small facets, mineral bands, and broken surface bands on flat XY cards.
- Use a darker palette on near-plane rock. Do not add objects to the player
  plane.
- Use the same target IDs and dimensions. The new texture function runs during
  asset generation, not during gameplay.

Use the V19 tunnel-mask scenes and the V12-V18 mountain and highland scenes
to examine the result. This pass does not add levels or change physics.
