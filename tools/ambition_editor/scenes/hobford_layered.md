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
so Scene Composer can settle or move them with their banks. The new planted
foreground cards contain their own soil and foliage; their opaque top stays
below the lower street. Do not raise foreground scenery into the walking or
climbing space. Keep the main architectural cards on the play plane.

Render the saved studies using `python scripts/asset_inspector.py scene render
hobford_center_layered --out .agent/scene_previews/hobford_center` (or select
one of the other two names). These recipes are visual authoring material,
not runtime room exports; the LDtk room, collision and navigation are unchanged.
