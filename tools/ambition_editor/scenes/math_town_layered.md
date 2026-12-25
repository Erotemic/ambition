# Math Town layered scenery, V1

Base: Ambition `77525f8245a5`, sprite renderer `cf8740b0e86b`.

The established Math Town palette (limestone, whitewash, lapis, terracotta,
bronze) and the actual Euclid Street and Tessellation Commons architecture
are retained. The new scenery is made of separate, static frontal XY cards.
No baked building side returns, floor tops, vanishing points, or perspective
projection. Background windows are noninteractive; the only new door cards
in the studies are stand-ins for actual LDtk loading zones. Scout is the
existing reference sprite, not a new character design.

## Scenes

- `math_town_euclid_street_layered`: lower Euclid Street, houses and aqueduct.
- `math_town_terraces_layered`: cafe, switchback stair, surveyor's office and
  retaining faces, including the existing passage beneath the first terrace.
- `math_town_summit_layered`: upper approach to the observatory.
- `math_town_tessellation_commons_layered`: existing pavilions and upper walk,
  mosaic retaining walls and planted borders.

The first three share one placement set and differ only in camera and Scout
position. Room X is scene X; scene Y = 1280 - room Y for Euclid Street and
560 - room Y for Commons. Z=0 is the play plane. Existing architecture is
placed from the current LDtk prop bounds and the source frame's measured
visible bounds at 2 px/world unit. The generator rejects drift exceeding two
world units. Existing room doors, collision, NPCs and navigation are not
modified. The preview omits NPCs, ladders, UI labels and runtime lighting.

## Layers

`math_town_layers.py` registers 16 independent procedural targets, including
faceted ridge variants, hills, cloud bands, two roofline blocks, limestone
retaining faces, mosaic friezes, a cutout arcade, hedges, cypress grove,
balustrade, and a door stand-in. The city sits on three rear elevations;
foreground planting is below the walking line. Upper terrace ornament is
on the retaining face rather than a near card covering the lower passage.
The existing facade, terrace and exterior modules expose opt-in source-frame
adapters; the original publication functions are unchanged.

## Review

From the Ambition root, using the sprite renderer's Python environment:

```sh
python scripts/asset_inspector.py scene assets 'math_layer'
python scripts/asset_inspector.py scene render math_town_euclid_street_layered --out .agent/scene_previews/math_street
python scripts/asset_inspector.py scene render math_town_terraces_layered --out .agent/scene_previews/math_terraces
python scripts/asset_inspector.py scene render math_town_summit_layered --out .agent/scene_previews/math_summit
python scripts/asset_inspector.py scene render math_town_tessellation_commons_layered --out .agent/scene_previews/math_commons
```

Or open the saved scenes in the browser Scene Composer. The recipes are
editable directly. `python tools/ambition_editor/scenes/build_math_town_studies.py`
recreates the initial V1 placements; do not rerun it over hand-edited studies
unless deliberately resetting them.

## Runtime boundary

This is a source-mode art and composition overlay. It does not edit the map
submodule, `room_scenery.json`, or the shared backdrop catalog, so it can be
reviewed independently of the Magic Dimension branch. After approval,
register the two rooms in the existing scenery transfer table, using origins
`[0,1280]` and `[0,560]` respectively and the lower-street and Commons recipes.
The `room-architecture`, `room-doors` and `play-plane` bands are stand-ins and
must not be duplicated. Review whether the new `ground` band should replace
or cover existing collision art. Use `math_clear_sky` as the sky and suppress
the old painted far/near layers; decide whether to retain the separate cloud
cards. Run the existing scenery plan and publication pipeline before applying
placements. Check runtime 2.5DP, lower passage visibility, and the upper walk.
No runtime game build or publication is claimed by this overlay.

## V2 — function ranges and Counting Gardens

The V2 overlay assumes V1 has been extracted. The four V1 compositions now
use two analytic function mountain cards, one a sum of Gaussian peaks and
one a sum of compact polynomial bumps with a sinusoidal term. The silhouette
is the graph and the body is the subgraph above a shared baseline. Subtle
sampled Riemann rectangles form the stone strata. The old faceted ridge
assets remain available. Two civic skyline blocks increase roofline variety.
A suspended intersection of two circles is an independent sky card, not a
claim about the topology or embedding of the Math Dimension's manifold.

Counting Gardens is an existing room between Tessellation Commons and the
Fractal Woods. The two new studies `math_town_counting_gardens_layered` and
`math_town_hackenbush_study` use its current walkway, trees, pavilions, and
collision terrace elevations. A red/blue/green Hackenbush grows in a rear
limestone bed. Its graph has explicit nodes, colored edges and ground roots
in `math_town_layers.py`; the left and right stalks are +1/2 and -1/2 under
normal blue-left/red-right Hackenbush rules. The central green-containing
component is not claimed to be a number. The present asset is static art,
not a cuttable game object; the graph data can support a later interaction.
The garden placement is a proposed first appearance, not a decision about
where the Surreal Lands are or how the manifold is globally connected.

### Opt-in runtime transfer

The new `register_math_town_scenery.py` appends only missing Math Town rows
and refuses to overwrite a differing existing row. It does not ship a
replacement of the shared table, so Magic Dimension work can proceed in
parallel. The transfer excludes the preview's collision-ground stand-ins,
room architecture, door stand-ins and Scout; existing gameplay geometry
and props remain the authority. The three rows use the existing clear-sky
backdrop and independently placed scene cards. Run from the repo root:

```sh
python tools/ambition_editor/scenes/register_math_town_scenery.py --register
scripts/regen/sprites.sh --target $(python tools/ambition_editor/scenes/register_math_town_scenery.py --targets)
scripts/regen/scenery.sh plan --room math_town_street --room math_tessellation_commons --room math_counting_gardens
scripts/regen/scenery.sh apply --room math_town_street --room math_tessellation_commons --room math_counting_gardens
```

Review the plan before applying. All six source-mode studies rendered;
the registration script was checked for idempotence, and the three rows
resolved using source alpha masks (93, 79, 81 cards before the published-art
foot/skirt pass). No unknown target or lost Hackenbush placement was found.
Published art, actual LDtk writes, and in-game 2.5DP verification have not
been performed here. The source preview uses the CairoSVG fallback for
Scout. If published-art grounding changes the layout, review the room in
Scene Composer and adjust the recipe rather than hand-editing generated
SceneryCards. Keep the runtime ground art until a deliberate terrain pass.

## V3 - Mathematical architecture

Four new scenery targets give buildings mathematical shapes: an annular
archive with an open center, a hyperbolic tower, a triangular college with
recursive open spaces, and a glazed logarithmic spiral gallery. The names
are descriptive, not new story facts. These buildings have window bays and
stone supports. They stand behind the play plane. The openings show the
layers behind the buildings. They have no false entry doors.

The existing rose house, dome house, tower house, and observatory have new
facade details. The tower wall has a curved profile. The roof and balcony
contacts stay in place. The study generator checks the existing prop bounds
against the room entities. The room geometry and entry zones do not change.
The new `math_town_civic_skyline_study` shows the same street placements from
a wider camera. The three runtime transfer rows remain the same. Hylbert's
Hotel and its existing helix are not changed.

This is a review candidate. The street overview, Commons and Counting Gardens
rendered with the source-mode Scene Composer. No published assets or runtime
maps were changed. Scout uses the CairoSVG fallback in the previews.

## V4 - Linear geometry in the city

The two skyline targets now contain families of sheared buildings. The
walls and window bays use the same local coordinates. Some buildings also
have a small taper. The two civic targets now contain three ellipses made
with diagonal linear maps, and a hall built from a finite oblique lattice.
The lattice hall has an open central bay. These four targets replace the
previous skyline and civic art at the same frame sizes. No target or
placement is added. The shop, cafe, and surveyor's office use analytic
roof curves instead of straight gables. Their original roof extrema and
room entity bounds are retained. No gameplay geometry changes.

The four replacement scenic frames took 0.057 to 0.135 seconds each to
assemble at source density 1 in the review container. This is not a
measurement of full sprite publication. The renderer does not use meshes,
implicit surfaces, or additional recursion for this pass. The source
preview of four scenes completed after excluding cards whose projected
frame was outside the camera. Existing source-frame caching was used.
The study generator checked the current room prop bounds. No full game
build, publication, or runtime integration was performed.

After approval, the existing scenery transfer instructions apply. The
modified facade targets also need targeted publication if not already
published with these changes: `math_house_rose`, `math_house_dome`,
`math_house_tower`, `math_observatory`, `math_house_shop`,
`math_house_gable`, and `math_house_arcade`. Do not regenerate unrelated
characters or dimensions just to review these changes. This cumulative
review overlay assumes the V1-V3 candidates have not been applied.

## V5 - Architectural scale studies

Use a human-sized door as the scale reference. Scout is smaller than an
adult human. For ordinary buildings, match the interior and exterior door
sizes. Make the exterior mass large enough for the interior. Use the
interior room dimensions and floor heights as references. The interior
can be wider than the facade when the building has depth. Do not use the
Math Dimension's manifold as a general excuse for small buildings. Hylbert's
Hotel and other deliberately non-Euclidean buildings are exceptions.

The current street doors for the cafe, surveyors' office and observatory
are 33 x 64, 37 x 72 and 29 x 56 units. All three interior exit zones are
48 x 96 units. Their current facade widths are 203, 243 and 198 units.
Their interior room widths are 960, 1120 and 800 units. The new scale
studies use 48 x 96 entrance apertures and much larger building masses.
The cafe and office have affine wings with large windows and clerestories.
The observatory has a large elliptical dome over its telescope room.

Run `python tools/ambition_editor/scenes/build_math_town_scale_studies.py`
to rebuild the four studies. The new terraces are a layout proposal. The
current LDtk street is not large enough to use these buildings in their
current locations without changing the layout. After approval, allocate
sufficient frontage and align the entry zones, return spawns, walk surfaces,
and any roof platforms. Do not replace the map before review. The new
studies are not in the runtime scenery transfer. No new runtime doors,
room geometry, or interior assets are changed in this candidate.

## V6 - Inhabited foundations and the sky below

The existing Math Town map generator already describes a toroidal town
attached to the rest of the dimension, with the wrap discovered later.
The design is a rectangular fundamental domain with the left/right and
top/bottom edges identified by translations: (x,y) ~ (x+W,y) ~ (x,y+H).
No reflection, rotation, or gravity reversal at either seam. The periods
W and H are intentionally not set by these local scenery studies. Make
both loops long enough that a player does not immediately recognize the
wrap. The base town has toroidal topology; enterable interiors and the
connection to the rest of the Math Dimension are attached to it.

The foundation is a large inhabited masonry complex rather than a solid
cliff. The surface buildings retain the V5 human-scale doors. A continuous
undercroft has enclosed bays, windowed bays and open loggias. The front
elliptical arches are scenic cutouts, not collision barriers; preserve
visibility of the player when walking behind their piers (fade or split
foreground pieces if necessary). Four proposed doors have 48 x 96 unit
apertures; assign actual rooms and matching return spawns before publishing
these placements. A floor opening and ladder lead down to a suspended
lattice gallery. Below the gallery, staggered platforms begin a longer
sky descent. The lower sky has its own distant affine districts, clouds,
projected tesseracts, and near cloud wisps. All new art is frontal XY.
The recursive trees use only four branching levels, and the tesseract
uses 16 vertices and 32 edges under a fixed linear projection.

`python tools/ambition_editor/scenes/build_math_town_undercroft_studies.py`
rebuilds six cameras of the same local layout. The surface, undercroft,
shaft, gallery, descent and overview are proposals, not new map rooms.
The new targets are static single-frame cards. No runtime registration,
collision, door transitions, or wrap logic is changed. For integration,
use the existing map generator and room transition system where possible;
reserve enough space for the expanded frontage and the undercroft routes.
Keep the seams in long visually continuous sky or district passages, with
matching floors, camera, velocity and backdrop continuity. Do not put a
normal death/reset boundary across the intended vertical wrap route. Use
wrapped or paired background placements at the seam, not a visible reset.
The actual traversal distances, seam implementation, room destinations,
collision and platform reachability remain to be designed and playtested.
Do not change unrelated dimension maps or shared scenery registrations.

## V7 - Free-floating mathematics

The upper and lower skies are populated with mathematics that does not
need a physical support or architectural purpose. Eleven static targets
include a projected icosahedron, torus, Mobius strip, trefoil knot, seventh
roots of unity, Petersen graph, five-petal rose, oblique lattice, integral,
sigma and infinity. Existing loci and tesseracts remain. Solid objects
use fixed orthographic projections of bounded constructions; they are not
runtime meshes. The torus has 24 x 10 faces, the Mobius strip 64 quads, and
the trefoil 180 samples. All targets have a single idle frame and reuse
normal flat-card publication. No new dependency, animation, collision,
interactive pickup, or procedural generation at runtime is introduced.

`build_math_town_studies.py` adds upper sky cards at four depth bands.
`build_math_town_undercroft_studies.py` adds lower sky cards at four depth
bands and two additional cameras (`math_town_upper_sky` and
`math_town_deep_sky`). Positions are stable in world space. The near
forms frame the sky, not the walking surfaces. These are local scenery
studies; actual torus periods are still unspecified. When implementing
wrap, repeat the backdrop placements by the same period as the town so
there is no discontinuity in parallax at the seam. Hylbert's Hotel may
use an infinite cyclic cover (retain an integer winding count for room
identity rather than reducing it modulo the town period); this is a
future gameplay design, not implemented in this overlay.

The V7 review uses scenery-only source previews: the unrelated Scout SVG
rasterization timed out and was excluded from the review render, but the
scene recipes retain Scout. All eleven new targets assembled successfully
in isolation. No full sprite publication, runtime registration, LDtk
changes, or toroidal traversal implementation was performed. The V7
cumulative overlay includes V1-V6 for review; it does not assume they
were applied. Publish only the needed math targets when integrating.

## V8 - Mathematical typography

Replace only the integral, sigma and infinity artwork with filled,
matte typographic silhouettes. The integral uses a smooth symmetric
Bezier outline; the sigma is a filled summation glyph; the infinity
sign has two transparent counters. No font dependency, tube shading,
new target, frame-size change, or scene placement change. All other
V7 assets remain unchanged. The three source frames and the upper and
deep sky scenery-only previews rendered successfully. Runtime publication
and traversal are still outside this review candidate.
