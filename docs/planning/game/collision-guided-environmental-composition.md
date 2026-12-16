---
status: proposed
source_snapshot: 122f90e8
related_docs:
  - docs/planning/game/art-and-ambiance.md
  - docs/systems/parallax-backgrounds.md
  - docs/systems/room-looks.md
  - docs/recipes/headless-room-verification.md
  - docs/recipes/ldtk-authoring.md
---

# Collision-guided environmental composition

## Intent

Make Ambition's traversable geometry belong visually to its environment. A
platform should read as a branch, balcony, masonry ledge, supported dock, or
spectral structure—not as a textured collision rectangle placed in front of an
illustrated background. Preserve the clean, predictable collision surfaces and
allow the artwork to project beyond them, extend behind them, and occasionally
pass in front of the actor.

The visual reference is the environmental layering and silhouette composition
of *Hollow Knight* and *Silksong*, adapted to Ambition's many different visual
languages. Organic silhouette breakup is appropriate in forests; straight lines
are appropriate in cities, laboratories, and engineered structures. The common
requirement is **coherent construction**, not a universal organic skin.

This is an art-and-presentation improvement built on the **existing** terrain
skin, art publication, room authoring, and prop layering systems. It is not a
request for another terrain simulator or generic procedural-world framework.

## What the current screenshots establish

The November 11 gameplay captures provide useful contrasts:

- **Pirate scaffolding and docks:** plank thickness, posts, diagonal braces,
  ropes, and railings already make rectangular platforms read as constructed
  objects. Preserve this approach and reuse the structural reasoning.
- **Red wasteland:** the grass fringe, bushes, stones, and soil fill integrate
  ground with the scene. The broad soil fill is repetitive, but the collision
  edge remains readable.
- **Ornate hotel halls and mathematical gate:** architectural ornamentation,
  arches, banners, doors, and landmarks are effective; long horizontal
  walking surfaces sometimes still resemble repeated trim strips.
- **Spectral hotel wing:** square checkerboard floating ledges contrast sharply
  with the haunted wallpaper, sconces, furniture, and spectral effects. Their
  structure should look native to that room rather than generic test blocks.
- **Pirate-port gate plaza:** the climb to the harbour balcony is visibly a
  stair made from successive rectangular ledges. It should read as one
  architectural connection, with coherent tread/nosing and supporting mass.
- **Cedar forest:** the ground dressing works, but floating wooden branches
  with repeated oval foliage have a shallow, mechanically repeated silhouette.
  Improve the branch/foliage relationship and variation at the scale of the
  whole platform rather than adding more evenly spaced shrubs.
- **City and lab interiors:** the illustrated environments already contain
  strong large-scale structure. Prefer foundations, support joins, beams,
  railings, drains, and material transitions to indiscriminate roughening.

The three acceptance scenes below intentionally represent three different
problems. The successful pirate scaffold and wasteland ground are comparison
references, not things to rebuild.

## Existing ownership and extension points

| Responsibility | Existing owner | What to reuse |
| --- | --- | --- |
| Collision blocks and one-way surfaces | Authored LDtk rooms, game content, core collision | Remain authoritative; art must not change gameplay contact |
| Room theme | `RoomMetadata::visual_profile.parallax_theme` | Explicit theme selection; do not infer it from biome names |
| Exposed spans and edge coverage | `crates/ambition_render/src/rendering/terrain_skin.rs` (`open_edge_spans`, `open_spans`, `lay_room_skin`) | Derive presentation structure from actual surfaces |
| Terrain pictures and loaded theme parts | `crates/ambition_sprite_sheet/src/game_assets/room_dressing.rs` (`RoomDressingPart`, `RoomDressingSet`) | Existing named, published asset identities and residency |
| Terrain mesh publication | `terrain_skin.rs` (`SkinQuad`, `SkinLayer`, `RoomTerrain`, `lay_room_terrain`) | Room-anchored texture coordinates, chunked meshes, dirty rebuilds |
| Decorative exclusions | `TerrainKeepOut`, `TerrainDecorDensity` | Preserve access to doors, spawns, interactive objects, and hazards |
| Authored room objects and art overrides | LDtk props, `EntityArt`, `PropDraw` | Explicit art direction where geometry does not decide meaning |
| Structural foreground/background placement | `ambition_render/src/rendering/world.rs` (`PropDraw::Structure`, `PropDraw::Enclosure`) and parallax/room looks | Respect established scene ordering and view composition |
| Terrain artwork and publication | `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/terrain/` (`skins.py`, `ornaments.py`, `decor.py`, related generators) | Publish textured assets through the selected content library |

The current system already hides covered internal edges, anchors texture
patterns in room space, batches terrain quads, and rebuilds changed chunks when
terrain changes. It also gives individual blocks with `EntityArt` priority over
generated dressing. Preserve these behaviors. Some evergreen prose still
claims newly exposed edges are not re-trimmed after block removal; the current
`lay_room_terrain` implementation explicitly supports that invalidation.

**Dependency direction:** the gameplay/collision authority supplies geometry;
presentation derives visual structure and decoration. Presentation must not
write alternate collision, gameplay material, or traversal decisions.

## Design: structural composition before small detail

A visually convincing surface has three related aspects:

1. **Structural form:** the apparent mass and support relationship—a stone
   staircase, a suspended platform, a root-held shelf, a steel truss, a pier.
   This has the greatest influence on the silhouette.
2. **Surface treatment:** material fill, walkable cap, end treatment, underside,
   corners, joints, damage, or overgrowth. The current system is strongest here.
3. **Depth and accents:** supports and continuations behind the playable
   geometry; selected foreground railings, vines, roots, or posts; restrained
   atmospheric details. These reinforce the structure.

Avoid treating decoration count as a measure of quality. Several harmonious
large forms can be more effective than many small repeated ornaments.

### Geometric derivation: build only what the pilot needs

Start with the existing per-block exposed-edge logic. When a visual needs to
span blocks, derive **presentation-only continuous features**:

- coalesce adjacent collinear exposed spans where material and elevation match;
- identify exterior corners, ledge ends, steps, and interruptions;
- associate nearby faces so one formation can bridge multiple colliders;
- keep useful provenance to the source surfaces for invalidation;
- anchor deterministic variation to room coordinates or stable feature
  geometry, so subdividing one collision rectangle does not reshuffle the art.

This representation may be an intermediate value during `RoomTerrain`
preparation. It does not need a persistent ECS entity for every edge, tile, or
decoration. Do not implement a general polygon/topology library in advance.
Use the minimum grouping required by the first visible artifact.

Not every stair-shaped collection is a staircase, and not every isolated
platform is a balcony. Infer straightforward geometry, but use existing
**authored props/overrides** to select the intended structural identity when
it is ambiguous. Only introduce a small, presentation-only semantic authoring
field if the existing authoring vocabulary proves insufficient. Roles should
be independent of themes: the same `stair_run` or `supported_span` concept can
receive pirate masonry, hotel ornament, or mechanical construction from the
selected art palette. Do not create room- or biome-specific renderer branches.

### Artwork and composition

Prefer strong authored transparent silhouettes over synthetic geometric
noise. Existing rectangular `SkinQuad`s can carry transparent images with
irregular edges, so a new shader or generalized mask is not a prerequisite.
Explore:

- substantial underside pieces, corners, brackets, roots, stone masses, and
  structural continuations that give apparent thickness and support;
- large/medium/small variants with deliberate negative space and asymmetry;
- materials that transition coherently across adjacent blocks and through
  concave/convex corners;
- accents placed as clusters with controlled rhythm, not a repeated item at
  every fixed interval;
- background extensions and occasional foreground details whose depth
  relationship is authored intentionally.

Use `RoomDressingSet` and existing publication/catalog selection for normal
terrain pieces. The current `RoomDressingPart` is a finite named vocabulary;
do not add a new enum case for every variant, structural role, or biome.
Its structural roles (`RoomDressingPart::ROLES`: `side_trim`, `pillar`, `underhang`,
`pendant`, `ledge_end`, `trailing`, `motif`) name what a block's shape asks
for, not what one theme draws there, and each is laid at the size of its own
picture (2026-11-11; they were the hub's `arch`, `banner`, `ivy`,
`ivy_strands` and `emblem`). A theme gives a role its own art at its own size
with no engine change: the hub's underhang is an arcade, a forest's can be
the foliage under a branch. Use
existing parts and authored props first. If the pilot demonstrates a genuine
need for multiple theme-specific structural variants, introduce a small data
representation in the existing art/presentation ownership boundary, with
minimal additions to asset publication.

The Hobford, woodland, and Barrow Vault skins supply `side_trim`. The
picture's horizontal midpoint sits on the wall edge. The renderer repeats
the picture from a fixed room origin and cuts it where the wall joins
another block or crosses a dressing exclusion. The top cap and underside
cover the ends of the strip.

### Layering and gameplay readability

`SkinLayer` currently orders quads **relative to their block**. That does not
by itself provide arbitrary foreground occlusion of actors. For selected
large occluders, use or extend the existing world-prop draw-depth vocabulary
rather than assuming another `SkinLayer` value will render in front of all
characters. Respect room/camera selection and existing portal-capture
presentation when applicable; no portal-specific terrain implementation.

Preserve legible landing edges, hazards, one-way-platform tops, doors, and
interactables. Decorative overhangs may extend beyond colliders, but should
not systematically misrepresent where a character can stand, wall-jump, or
pass through. Foreground objects may partially hide an actor for depth, but
should not repeatedly conceal critical combat or movement information.

### Lifecycle and cost

- Compute structural grouping and composition on room preparation, affected
  terrain changes, or relevant art/theme changes. Do not do procedural
  placement in the per-frame actor update path.
- Reuse `RoomTerrain`'s batched quads, chunks, texture handles, and dirty
  updates. Keep ordinary rooms without dressing inexpensive.
- Redress the affected region when blocks are broken or replaced; preserve
  edge uncovering and neighboring visual continuity.
- Keep decoration deterministic for the same room geometry and authored
  inputs. Do not use world simulation RNG for presentation placement.
- Prefer atlas/mesh reuse and bounded decorative density to thousands of
  independent Bevy entities. Measure only if the pilot shows a real cost.
- Respect generated-versus-editor-owned LDtk room authority. Change the
  actual authoring source, not a generated copy that will be overwritten.

## Follow-up: prop placement in room previews

The Pirate Port waterfront audit needed the LDtk prop positions and the
published sprite rectangles in one image to check the tavern sign. The
geometry preview shows the prop boxes. The game capture shows the art
after the session starts. Consider an option in `room render` that draws
published props over the room geometry. Use the existing publication
index and prop draw modes. Include doors and climbable surfaces so an
author can check the relation between the art and the route.
At the east end of the waterfront, show the net decks over the facades.
The preview must use the game draw order where the decks cross the walls.
At the Pirate Port docks, show the game-drawn rungs over the brig art.
Use the climbable bounds to keep the shrouds clear of the rungs.
At Wreckers’ Reef, pass the fallen mast surface points to the art generator.
Show the mast edge, the decks at both ends, and the two ladders in the same view.
At Lighthouse Point, show the lookout on the oil deck and a standing body
below it. Use the same view to check both approaches to the lookout.
At Pirate Cove, show the door threshold and the ladder top in the same view.
Use the door bounds to place the sail pennant above the door.
At Pirate Sky Lookout, show the rigging walk in the same view as the
riders and the floor below it. Show the points where both ladders meet
the walk.
At the Shadow Dojo, show the practice floor, both steps, and the Duelist.
Use the floor and step spans to set the tatami and plank edges.
In the Cedar Forest, pass the gate bough surface points to the cedar art.
Show where the bough meets the last branch and the trail.
At Ume's Tea House, show the top tread, the loft edge, and both guest rooms.
Include Tsuru and the chest to check the space between the two interactions.
At the Mockingbird's shore, show the parked shark and its boarding span
with the mooring. Use the lift bounds to place the mooring posts.
In the Mockingbird's sky, show the shark spans when the arrival ferry
reaches the middle of the room. Include the first jump to each side.
At Primeval Trailhead, show the survey walk, the two steps, and the path
under the walk. Use the platform spans to place the plank edges.
At Primeval Run, use the spine surface points to draw the exposed bone.
Show the ledges at both ends and the space under the ribs.
At Primeval Rookery, show Twitchell on the hide deck and a standing
body on the trail below. Use the deck bounds to place its supports.
At Primeval Ridge, show the cache ledge, seep lookout, and canopy branch
with the two climbs. Use the climbable region bounds and kind to select
fixture art for vines and ladders.
At the Fossil Beds, use the same room crop for the current and candidate
wall art. Include the skull, survey grid, chest, and ladder at the game
camera scale. Let the preview select candidate art before publication.
At the Amber Vault, show the background beyond the chamber walls at wide
camera framing. Use the room's background override in the preview.
At Primeval Canopy, show the branch steps and the jump arc from each
takeoff point. Use the active movement profile and the actual landing
surfaces to show which steps a player can reach.
At the Smoking Mountain, show the foothold and each opening beside it.
Use the solid bounds and the damage region to align the basalt edge and
the lava surface.
At the Tyrant's Hall, show a body on each side ledge and on the ground
under it. Include the return door in the west view.
At the Treetops station, show the supply ladder and its deck attachment.
Include the jump from the ladder landing to the arch bridge.
At the Ranger Station, use the public room connections to draw the trail
map. Let the author omit secret exits and place the labels on the chart.
At the Gate Garden, use the same walking-surface anchor to place each
moonstone and its one-way surface. Show the two stones and both hilltops.
At Starlight Square, show the ladder and the beanstalk in the same view.
Pass the climbable bounds to the art generator to place the stalk.
At Starless Hollow, show the stone ramp, the chest shelf, and the floor
below the ramp. Show the first jump onto the ramp.
At Stardune Road, show the cargo step, spring, and route below them.
Use the spring impulse and the room exit to show where the launch ends.
At the Void Keep, show the ramp ends on both galleries and the space
under the raised entrance. Use the ramp points to place the stone edge
and the rail.
At Void Bridge, show the Lizard's facing and the range of the talk prompt
with the nearest chain posts and tea table.
At Void Rift, show the shard tops and the top of the hazard. Use the
hazard bounds to place the pool art below the breakable platforms.
The Site Office shows an outdoor backdrop through windows in an indoor
wall. Draw the room's selected backdrop under the props so authors can
check those openings in the preview.
The Observatory moves wall exhibits to the new landings. Show a player at
each landing in the preview so authors can check the view at playing scale.
Lecture Hall 101 also needs a standing player below the first row. Show the
body and the painted underside at the same scale to check the aisle clearance.
For the Nave, show the same approach with its lock open and closed. Use the
flags that open the lock to make both views.
For the Scullery, draw the pickup sprite and its collection area over the
pantry art. This lets an author check where to put the light for the key.
For the Narthex, show the player at each arrival door. Show Ramen-nujan's
talk prompt so an author can check how the door frame and lamp guide a visit.
Use the door bounds from the room to set the position of each crest.

## Follow-up for room art generators

The Library of Endings staircase and the Möbius Mine switch mounts use
positions from the room layout in a separate art generator. A change to the
room can move a platform or switch away from its art. Consider giving art
generators the named bounds of these entities from the authored room. Use
the positions of the Library's ledges and the Mine's switches to check that
the same input works for surfaces and controls.
The Coil Lab rig also uses the positions of both gravity switches. Its
conduit and control panels must move with those switches.
The Temple Stair decks need the top of each ledge and the surface below
each support. Give both heights to the art generator from the room spec.
For the Durum Terraces, give the art generator the bounds of both stops of
the grain lift so the rails and the moving deck fit the same shaft.
In Brothlehem, preview the gate ring and its terminal with the posts of the
gate court. Show the ring both open and closed to check the space around it.
For the Curry House, show which shelf edges support a body. Show the udon
pickup and the tip jar at their authored heights in the same view.
For the Fizzy Flats, show the water cells, solid banks, and damage volumes
with the spring art. Use the solid bank edges to place the caps.
For the Fizzuvius Slopes, show the ladder cells with the ladder art.
Show where the ladder overlaps the one-way landing at the top.
For the Caldera, show the corks at both ends of each sweep with the
fixed stops. Show the top of the bubble lift and the rim in the same view.
For Ninja Village Street, show the dojo practice platforms with the
roof edges. Show the jump from the tea house roof to the top platform.
At the Gate Shrine, show a body under the stone stair. Display the stair
treads and the low road with the stonework to check the opening.
At the Village Dojo, show the exam trigger with the red strip. Show each
wave's spawn points in the same view as the floor and the beam.
At Bamboo Pass, show the bridge, the waterline, and the ford stones
with a body on each route. Check the space under the bridge for the body.
In the Customs Cellars, show the crate tops, barrel rack, and inspection
decks with their collision and guard spawn points.
At the Sail Loft, show the shelf edges, the ladder, and the patch kit
with the canvas bolts. Check that the flags remain visible below the deck.
At the Smugglers' Hoard, show the coin pile with its surface chain and
the chest's support point at the top.
At the Pirate Port Gate Plaza, show the sling at both stops with the
crate tops, loading platforms, and balcony.
In the Drowned Compass, pass the gallery and keg step bounds to the
art generator. Use the climbable bounds to place the ladder at the
west edge of the gallery. Show these parts together in the room preview.
The Noodly Cistern adds pipes and plates for each wheel. Give the art
generator the switch and gate bounds and the gate conditions. Keep the
pipe bends in the art so an author can route around labels.
The Celtic Frontier ramp also needs the `SurfaceChain` points. The points
give the art generator the height of each rail and support on the ramp.
The Staging Area scaffold is another case. Pass the ledge spans to the art
generator so each step gets planks and braces at its landing surface.
Pass climbable bounds too. The Patent Office gallery needs the ladder's
width and position to leave a gap in its rail.
For the Draft, use the inspection deck, ladder, and slab bounds to place
the scaffold and its supports. Show the parallax blocks in the same view
to check that visitors can tell which edges support a body.
In Authority Plaza, show a body on the street below the clock stairs.
Use the one-way ledge bounds to place each tread and the raised walk.
In the Manifest Office, use the bounds of the sorting counter and file
tray to place their tops. Show the Registrar's talk prompt below the
counter so authors can check the space for a conversation.
In the Callosum, use the cap bounds to place each synapse and the climbable
bounds to place the fibre bundle. Show the space to leave the bundle at
the top of the arch.
In the Neural Cathedral, use the lift stops and the gallery edge to place
the fibres behind the deck. Show the deck at both stops and a body at
each transfer.
In the Echo Chamber, show the balcony, the screens, and the speaking area
on the floor. Use the ledge bounds to place the balcony trim and the steps.
In the Weights, use the circuit ledge bounds to place each pad. Show the
path of a paper label from Stereotyping's muzzle to a body on the floor.
At Pad Three, use the ledge bounds for the cargo scale, loading walks,
and service steps. Show the hold entrance and the clerk's window so an
author can check where both routes start.
On Dry Dock's Main Street, show the pump walks with the ordinance board
so an author can check that the pipe and deck leave the text clear.
In the Wet Whistle, show the balcony and the bar top with their ledge
bounds. Show the talk prompt below the bar top from the floor.
At Bell's Livery, show the ladder cells beside the crate and the loft
edge. Use the ledge bounds to set where the boards and bales end.
At Saddle Lookout, use the ledge bounds to place the tops of the survey
decks. Use the slope profile to set the length of each support.
At Halfway Siding Station, show both ramps and the trunk stack. Use the
collision grid to place the lids after the tool rounds the ledge bounds.
On Halfway Siding's street, use the windmill's ladder bounds to place the end
of the deck rail. Check the clearance to climb down beside the deck.
At the Lie-Down Inn, show both gallery approaches and the talk prompts on
the floor. Use the top of the gallery to place the upstairs doors.
At the Halfway Trestle, show the hatches, the inspection walks, and the
fall between the walks. Show how long a falling body stays in the exit
zone at full fall speed so an author can check the crossing.
Show the terrain decor on the bridge deck. Let the author use
`TerrainKeepOut` to keep plants off the road deck and the inspection walks.
At Sprocket Row, show a body passing below the boiler and a body on top.
Use the collision face to place the bottom of the raised boiler.
On the Number 9 freight tail, show the roof and floor of each loading
car with the gangway between cars. Show the ladder ends and the clearance
for a body in each passage.
On the Number 9 sorting car, show the coin path above the solid roof. Show
the gangways from the ore hopper and to the flat car in the same view.
On the Rustler, show the footplate ramp and the clearance under the cab
roof. Show the Multi-Armed Bandit's fist and strike volume in the same frame.
In Clinker Flats Yard, show where the ladder meets the sloped tipple
road. Use the ladder bounds to place the rail opening above the tracks.
At the smelter, show the walking lane in front of the slag pots. Use the
ledge bounds to place the crane loading step and both gantry floors.
At Clinker Row, show the final text positions on the laundry notice. Let
an author group the lines of a sign so they keep their order and spacing.
At the gatehouse, show the body width on the watch ladder. Check that the
body clears the catwalk edge when it climbs down.
For the barracks bunks, use the climbable cells to draw the rungs. Use
the same bounds to place the brackets on each bed frame.
Track each prop's drawing inputs separately. A change to the bunk drawing
also marks the watch gallery for regeneration because both use one file.
In the lab tower preview, show which exits a body can reach from each
landing with its usual jump and climb.
In the throne arena, preview the steps with the light set for the sleeping
boss. Check that the deck edges are visible from the floor.
Use the same source for the throne arena and practice arena gallery
spans and props. Keep each arena's doors and encounter IDs in its room.
In the War Room, show the uplink arrival points and the height of each
firing line with the deck surfaces. Use the collision cells for the deck
tops. The editor can move an authored top to a grid boundary.
At Eureka's Gate Court, show where the street and raised walk meet the
quad. Show the gate and dialer clearance beside the first step.
In the quad, show the jumps between the raised walks and the drop to
the manhole. Show the sign positions with the ladder and door frames.
At the tether ground station, show the gallery ends and the car's
travel from the floor to the roof. Include the width of a rider at the
gallery height.
On the tether ascent, show the path of a body that leaves the car on
each side. Show where the body lands and how it reaches the opening.
Show the altitude signs from the car at their height.
At the terminus, show the arrival position, the gap at the shaft,
and the view through the window from the deck. Place the docking
bay sign beside the exit that loads that room.
In the docking bay, show where a body leaves the east ladder at the
hauler walk and enters the shaft to the observation deck. Use the ledge
spans to place the gantry braces and the gaps in the rails.
On the observation deck, show the planet from the floor and the center
of the viewing walk. Use the slope points to draw the floor and braces.
Show where holding Up joins the ramps.
On the service deck, show the top of each ladder and both sides of the
jump between the maintenance walks. Use the same platform bounds for the
preview and the floor edges in the prop art.
At Complaints, show the body width beside the forms crate and the east
exit. Check that a body can climb the crate before it enters the exit.
For the barracks trapdoor, show both ends of the shaft with the lever
open and closed. Use the same flag when the preview evaluates both ends.
Show where a ladder overlaps a gate. A body can climb through blocks
that overlap its ladder.
At the Prototype Workshop, show the chest's base on the receiving deck
and show where a body can stop to open it after the jump across the hoist
opening.
In the Guild Room, show the conversation prompts at the lectern and the
minutes desk. Show where a body on the floor can talk to either speaker.
At the Crooked Lantern, use the door and stair connections to check the
routes on the map. Show the map at the camera scale of a body on the
gallery.
In the Founder's Crypt, use the collision cells to place the sarcophagus
lid under the chest. Show which paths the floor guards can reach from
their start positions.
For route tests, load the room once. Restore the same start state for
each set of inputs so the guards and doors start in the same state.
In the ossuary, show the light from a visitor on each plinth. Check that
the text and the altar edge are visible at the room's light level.
On Searchlight Ridge, show the joint between the two rock sheets. Use
room coordinates on both sides and let the rock sheets overlap. Show
the end of each beam so an author can see where it fades into the sky.
On Gallows Hill, use the points of the `SurfaceChain` to draw the
terrace and place its piers. Show where a body can join the terrace
with Up and where the footpath continues below it.
In Lower Godwin, show where a body can leave the bell tower ladder to
reach each landing. Show the bakery door and the two talk prompts
below the loft in the same view.
In Crumb's bakery, show the floor route past the flour sacks and the
raised route above them. Show how much of the press the sacks hide
from each approach.
At the allotments, show both routes to the greenhouse roof and the
drop to the roof from the ridge. Show the gap above the Plot 13 ladder
and the clear space below the trellis.
On Searchlight Moor, show the water and the bank cells with the
boardwalk above them. Show the gaps where a body can leave the
boardwalk. Use the deck spans and the ladder cells to draw the
watchtower braces and the mast.
The Steam Plant has a ladder at each catwalk. Use the overlaps between the
ladders and the decks to place the gaps in both rails.
QED-TV had painted rungs over the themed ladder. Show the themed ladder in
the room preview so artists can leave that space clear.
The Test Range shelter needs the roof's bottom edge to draw the passage
at the same height as its collision clearance.
The Founders' Plaza café needs the resolved collision bounds. The IntGrid
set the old awning and balcony eight pixels above the painted tops.
The Hidden Way uses two sheets for one earth wall. Sample wall textures in
room coordinates so adjacent sheets can share the same texture at the joint.
In the Noodly Sanctum, show the boss and the attack effects over the room
art at the battle camera scale. Use the boss's movement to check the
contrast at both balconies and in the center. Include the top of the view.
The boss's eyes can go above it during the fight.
The Tape Room carriage gives its frame size and top anchor in the sprite
source and again in `platform_looks.ron`. Read these values from the
published sheet when the platform uses them. Keep the support span an
explicit value so the art can extend past the walkable edge.
The Smugglers' Tunnel uses a painted cable over the freight carrier. Give
the art generator the carrier's travel bounds so the cable stays above the
carrier across its full path.
The Noodly Belfry marks the travel of its three moving hazards. Give the
art generator the paths and the hazard bounds so the marks move when an
author changes a path.
Show encounter spawn boxes with the room hazards in the geometry preview.
In the Reliquary, the first knot of the last wave started inside a spike
tray. Its spawn came from the wave file.
The Inkfall Caverns and the Workshop Deeps use the same spike art for ink
and kiln fire. Let an author choose the look of each damage region. Use
the damage bounds to draw the surface up to the edge of each dry foothold.

### Terrain under water

The Viking North fjord put the same grass and barrels on the channel bed
as on the banks. Use the water bounds when the terrain system selects
decoration for a floor. A theme can use bare stone or sediment on the part
below water and keep its usual ground cover on the bank.
Show the effective swim impulse in the room preview. In the Smugglers'
Tunnel, an omitted field used the movement default of 240. The LDtk
entity definition showed a default value of 760.
In the Tar Pits, show the liquid surface art with the bank edges. Let
authors select a liquid material for a region when a room needs both water
and tar. Use the same swim region for both materials.

The Site Office timber skin needs both published textures and entries in the
asset catalog. Use the terrain product plan to list the missing catalog
entries for a new skin.

## Three visual acceptance scenes

Use **the same practical camera compositions before and after**. Source room
identities and likely authoring entrypoints are given to avoid reconnaissance
work; verify ownership before editing LDtk outputs.

### A. Pirate-port staircase — coherent adjacent geometry

- **Room:** `pirate_port_gate_plaza`.
- **Authoring source:**
  `game/ambition_map_assets/ambition_content/generators/pirate_port/make_specs.py`;
  see `stair_1`, `stair_2`, `stair_3`, `harbour_balcony`.
- **Current appearance:** a sequence of stacked, plain rectangular blocks
  climbing into the balcony.
- **Target:** one visually continuous architectural stair/landing assembly,
  with aligned nosings, edge ends, supporting wall or brackets, and material
  continuity into the balcony. The physical step layout is unchanged.
- **Demonstrates:** grouping across neighboring blocks, intentional joints,
  correct structural end treatments, an authored stair role if needed.
- **Success:** the player can visually understand the route and the assembly
  reads as constructed architecture rather than a pile of independently
  decorated collision rectangles.

### B. Spectral wing — a thematic suspended-platform language

- **Rooms:** `math_hotel_eigen_gallery` and/or
  `math_hotel_spectral_gap` (start where the camera shows several floating
  ledges clearly).
- **Authoring source:**
  `game/ambition_map_assets/ambition_content/generators/math_town/haunted_wing.py`;
  see `gallery_ledge_*` and `gap_step_*`.
- **Current appearance:** checkerboard platforms with sharp rectangular
  silhouettes, disconnected from the haunted interior's ornate visual
  language.
- **Target:** authored spectral/hotel structural treatment: substantial
  undersides, ornamental edge caps, brackets or other support language,
  restrained supernatural accents, and optionally a little depth-crossing
  foreground detail. Avoid making every platform visually identical.
- **Demonstrates:** one reusable structural role dressed differently by a
  theme, readable platform silhouettes, controlled foreground/background
  overlap.
- **Success:** these platforms look like pieces of the haunted hotel, while
  their traversable tops remain immediately legible.

### C. Cedar forest — organic silhouette and variation

- **Room:** `ninja_village_forest`.
- **Authoring source:**
  `game/ambition_map_assets/ambition_content/generators/ninja_village/make_specs.py`;
  see `BRANCHES`, `branch_*`, and `forest_floor`.
- **Current appearance:** wooden ledges with regular overlapping green ovals
  underneath; the foreground ground is better integrated.
- **Target:** convincingly branching wooden masses, varied foliage clusters,
  sparse dangling vegetation or roots, tapered and asymmetric edges. Preserve
  a clean readable walking surface and plausible connection to the trees.
- **Demonstrates:** larger-scale irregular art composed along exposed spans,
  variation based on the whole formation, and stable deterministic placement.
- **Success:** the player reads the upper route as tree branches rather than
  horizontal planks with repeated ovals pasted underneath.

**Positive comparison scenes:** the existing pirate scaffold/docks and red
wasteland ground. Do not regress their visual quality or impose organic
silhouettes on straight architectural materials.

## Implementation order

1. **Capture baseline views.** Play or use `capture_scene` for the three
   named rooms. Keep camera, viewport, and visual quality comparable for
   after-images. Determine which assets and presentation mechanisms are
   actually being selected. See `docs/recipes/headless-room-verification.md`.
2. **Deliver one visible pilot with existing mechanisms.** Start with the
   spectral wing's floating ledges (strongest contrast), producing and
   publishing genuinely better art. Use the current edge logic, skin pieces,
   and authored props. Identify the *specific visible defect* that cannot
   be solved this way, if any.
3. **Extract a minimal reusable composition mechanism.** Only if needed by
   the pilot, coalesce exposed spans into structural features and let a
   theme/palette choose treatments. Reuse the current `RoomTerrain`
   batching/invalidation and avoid alternate render or collision authority.
4. **Apply the same mechanism to the harbor steps and forest branches.**
   Favor one reusable mechanism with different authored assets. Add the
   smallest optional authoring controls required to distinguish structures.
5. **Art-direct and playtest.** Review screenshots at gameplay scale, walk
   and jump through the scenes, and iterate on edge readability, silhouettes,
   repetition, support logic, depth, and composition. Prefer changing
   artwork/placement over adding algorithmic infrastructure when the visual
   problem is primarily artistic.
6. **Finish integration.** Verify broken/replaced blocks, asset publication
   and reload, default art in unthemed rooms, and normal quality profiles.
   Address measured performance issues if they arise. Leave unrelated
   scenery and generic renderer code intact.

### Progress (2026-11-11)

- **Roles.** The ornament parts are structural roles laid at their
  picture's size (see *Artwork and composition*).
- **Pilot B, the spectral wing, is done with existing mechanisms plus one
  extension.** The haunted wing has its own dressing theme, `math_haunted`
  (`terrain/skins.py`; its roles are `terrain/hotel_roles.py`). Its floating
  ledges are ordinary one-way ledges, faced with the hotel's checker
  (`hotel_ledge`), held up on carved corbels, with ghost lanterns or
  medallions in their bays, volutes at some ends and cobwebs, drips or a
  broken chain below them. The floors keep `hylbert_floor_strip`; the fill
  under them is plum marble, not the town's terracotta.
- **The visible defect the pilot found:** every room prop draws over the
  terrain (scenery is at `WORLD_Z_DUMMY + 0.55..0.95`, blocks at 0). A room
  whose walls are prop art (the wing's wallpaper panels) hid every skinned
  ledge in front of it, which is why the districts paint their walk lines
  into prop art. A prop-sheet row can now say `backdrop: true`
  (`prop_sheets.ron`): that kind draws behind the blocks, in front of the
  parallax (`BACKDROP_Z_*` in `rendering/world.rs`).
- **Scenes A and C are art changes in their district props** (the doc's
  "prefer changing artwork over infrastructure when the problem is
  artistic"): their walkable structure is drawn by the prop that holds it
  up, so the skin is not where the fault was.
  - **C, the cedar forest:** each bough tapers from its trunk to a twig and
    forks into side twigs; its needles hang in a few clumps of different
    shapes with gaps between them, and moss trails from it
    (`village_cedar_*`, `ninja_village_props.py`). A scenery prop's box is
    its art's body box, so the forest's cedar props took new boxes.
  - **A, the plaza stair:** one flight of coursed ashlar instead of three
    blocks, slab treads with nosings, a stringer climbing its flank, an iron
    handrail, and a pier carrying it into the balcony's end
    (`port_harbour_house`, `pirate_port_props.py`), in the old footprint, so
    the room is unchanged.
- **Still open:** a playtest review by the maintainer; the colliders'
  plank skin shows by about 8 units at the west end of each plaza tread (it
  did before; the prop is drawn that much east of its collider); the
  generator drift found on the way (the full `ninja_village` apply rewrites
  the street, the hidden way and the bamboo pass, and the full `math_town`
  apply stops at the LDtk-owned gate hall).

The ordering is a guide to producing useful work, not a gating bureaucracy.
An agent may combine steps and continue autonomously through reasonable
reversible decisions. Do not pause an overnight task over a minor art choice.

## Acceptance and completion

The feature is ready for maintainer playtesting when:

- The three named scenes visibly improve in a side-by-side gameplay capture;
  the improvement is in **structural composition and layering**, not just
  the number of small decorations.
- Collision, platforming, camera behavior, hazards, door access, and game
  state remain unchanged. The visuals communicate gameplay affordances.
- The same presentation concepts work for architectural, spectral, and
  organic environments without room-specific renderer branches.
- Published art and optional manual overrides fit the existing game/content
  library pipeline; missing dressing retains the existing fallback.
- Dynamic changes preserve sane terrain boundaries and nearby visual joins.
- Ordinary rooms do not acquire a per-frame dressing or collision cost.

Use screenshots and real playtesting as the main acceptance evidence. Run a
focused existing check if changes affect a consequential engine invariant.
Do not manufacture a permanent suite of tests for individual decoration
placements, source-text policy, or pixel-exact composition.

## Out of scope for this pass

No new physics geometry; no generic procedural level generator; no second
asset registry or ECS terrain hierarchy; no per-biome rendering plugin; no
shader-dependent foundation; no automatic redesign of every room; no broad
revision of unrelated backgrounds, dialogue, UI or portal mechanics. Future
large-format structural art or animated foreground props are welcome if the
pilot reveals a concrete need, but are not prerequisites for delivery.
