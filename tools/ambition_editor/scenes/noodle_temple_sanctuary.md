# Noodly Temple nave shrine study

This scene is an offline composition. It does not replace `noodly_sanctum`
or change room passages, collisions, puzzles, or the Flying Spaghetti Monster
actor. The existing temple plan puts a shrine in `noodly_nave`.

Use `noodle_temple_sanctuary.json` with `asset_index.scene_preview`. All cards
are flat elevations. The arch has an open center. The colander window has
transparent holes. The deity relief is a shallow carved stone heightfield derived from the existing boss idle geometry, not an actor. Its directional shading is baked into the flat elevation; it does not introduce runtime geometry or collision.

The front and rear architectural groups have separate depth planes. Floor
contacts use opaque profiles. The contact report is in
`noodle_temple_sanctuary_contacts.json`. Floor extensions overlap their end
borders to keep the floor continuous in the oblique preview. Mounted
ornaments use the same depth as their wall or column and a later paint order.

The palette uses golden pasta, teal mosaic tiles, and localized warm light.
All new targets use one idle frame. Existing liquid and vegetation targets
are unchanged. The lighting is an offline preview feature.
