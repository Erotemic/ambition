# Hobford: room-aligned scenery studies

The three `hobford_*_layered.json` recipes are different camera crops of the
same scene. They reference the current `intro_hobford` room in `fantasy.ldtk`
and the room-coordinate architectural art in `hill_village_props.py`.

Scene X is room X. Scene Y is the lower street's room Y minus the room Y;
the lower street is Y=0 and the upper street is Y=304. Z=0 is the play
plane. The lower buildings keep their original logical frames, translated
by the existing room's vertical band offset; the terrace and upper buildings
keep their room-coordinate frames. No room architecture is independently
scaled or moved. The lower street, steps, roof walk, upper street and tower
therefore retain their existing relationship. Door cards are static visual
stand-ins centered on the real LoadingZones; runtime door skins, labels,
characters and interactable entities are not reproduced in full.

The valley landforms and planted rear banks are behind the architecture.
Trees and shrubs use explicit support relationships on the two rear depths,
so Scene Composer can settle or move them with their banks. The settlement
hillside rises toward the upper street; the orchard follows its actual crown.

V3 uses overlapping rural turf shelves and stone-faced retaining shelves at
foreground depths of 42--48, transitioning to town masonry near the terrace.
A second set of sloping banks at depths 122--133 provides near-camera framing.
The soil, coping, turf and rooted plants of each shelf share its crown profile.
The highest opaque point of every foreground card is below Y=0. These are
scenic elevations, not collision platforms. Do not raise them into walking
or climbing space. Keep the main architectural cards on the play plane.

All three front views use the same placement data except for the camera and
Scout's reference position. Preserve the original room-coordinate architecture
and door placements when adjusting scenery.

Render the saved studies using `python scripts/asset_inspector.py scene render
hobford_center_layered --out .agent/scene_previews/hobford_center` (or select
one of the other two names). These recipes are visual authoring material,
not runtime room exports; the LDtk room, collision and navigation are unchanged.

V4 adds cultivated hillside scenery at five independent rear depths/banks.
Barley, vegetable and fallow strips, dry-stone field boundaries, pruned
orchard trees and distant farmstead silhouettes are registered in
`fantasy_hobford_cultivated.py`. Each separately placed crop, tree, wall
and farm building has a same-depth support constraint; the scene's 53
contacts settle on the actual opaque crown of the supporting elevation.
The established near shelves, all play-plane cards and all door positions
are unchanged. Farm buildings and fruit are visual scenery, not new
interactable entities or traversal destinations. The three crops of the
scene remain authoring references for future runtime spatial placement.
