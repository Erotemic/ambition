# Natural Fantasy cave studies

These four studies give the natural caves their own scenery, separate from
Barrows masonry. They use the procedural `fantasy_cave_layers` targets.
All scenery cards are flat XY elevations. The Z position supplies depth.

| Study | Room reference | Material |
| --- | --- | --- |
| `fantasy_cave_storm_shelter_layered` | `fantasy_mountain_shelter` | Warm fractured stone, roots, moss |
| `fantasy_cave_dragon_layered` | `fantasy_dragon_cave` | Large warm stone vaults and deep recesses |
| `fantasy_cave_slatewater_adit_layered` | `fantasy_slatewater_adit` | Dark folded slate and mineral deposits |
| `fantasy_cave_slatewater_reservoir_layered` | `fantasy_slatewater_reservoir` | Wet slate, calcite and water |

The wall faces, transparent fissure rims, roof silhouettes, buttresses,
foreground shelves, mineral formations and rock tiles are independent assets.
The quartz seam is a separate asset for placement on a solid rock face. Do not
place it across an aperture. The decorative roof, shelf and mineral cards
have no collision. Keep solid reference geometry at Z=0. Keep decorative
object-like scenery outside that plane. Use the declared support relations
for hanging and grounded mineral forms. The reference tiles can fill exact
rectangles with `repeat` and `clip_rect`.

The reference rectangles cover the existing Collision IntGrid cells in
`game/ambition_map_assets/ambition_content/worlds/fantasy.ldtk`. The reservoir
water uses the existing animated water assets. The breakable platform in the
dragon cave and existing shelter entrance art are visual references. Scout
is a scale reference. These studies do not show all actors, chests, loading
zones, pickups or light-source fixtures. The preview lighting is not runtime
lighting. These files do not change collision, room layouts or progression.

To view a study, run `python scripts/asset_inspector.py scene render NAME --out
DIR` from the repository root. Use the Scene Composer to place, attach and
preview additional cards. These studies do not require a Barrows overlay.

## V2 rock profiles

Rock faces now use beds of unequal thickness with interrupted seams and
branching faults. Large openings have different asymmetric outlines. Alternate
roof and shelf assets reduce repeated silhouettes. The tile reference uses
unequal continuous beds. All original asset IDs and logical sizes remain valid.
The four studies retain their collision references. The support positions were
recalculated from the new visible profiles.

## V3 rock materials and formations

Granite uses local mineral grain, weathered patches and broken joints instead
of repeated beds. Slate uses thin inclined beds. Limestone uses rounded
calcite growth and vertical mineral streaks. Larger cavern openings show
rock stacks and stalagmites on separate rear shelves. A column can reach a
ceiling; a stack or stalagmite can end below it. The Dragon cave roof layers
leave more open space than the Storm Shelter. The Slatewater Reservoir has
limestone and wet slate, while the adit has more directional slate.

All V2 target IDs and logical sizes remain valid. The additional 13 targets
are separate flat XY cards. Supports use the visible alpha profiles at the
physical depth of each parent. The four scene studies keep their existing
reference geometry, water volumes, and interactive placements. The reference
rock tiles are updated art, not new collision tiles.

## V4 large landforms and scenic cascades

The `fantasy_cave_landforms` module provides open-bottom natural vaults,
unequal rock benches, projecting slate roofs, an eroded shelter roof,
grounded distant spires, rimstone masses and two animated water curtains.
The two tiers of the reservoir cascade share a scenic depth and attach to
their supporting rock. Water curtains use the existing rock alpha profiles
and scenic waterline for their endpoints. The additional rear pool is
decorative, not a gameplay water volume. Source preview lighting is not
a runtime light assignment.

Keep the animated streams separate from the stationary stone. Use depth
placement rather than baked perspective, and keep all original play-plane
reference geometry intact.

## V5 surface finish and depth treatment

The existing rock painters use material grain at logical resolution. Granite
has large worn cleavage faces and small mineral inclusions. Slate has thin,
interrupted laminae. Limestone has vertical mineral runnels. The stone finish
changes color near the existing contour and does not change its alpha mask.
Moss follows the opaque crown in broken mats. The reference terrain tiles
use periodic grain and interrupted joints. The waterfall frames retain
their source and receiving heights and add water filaments and impact foam.
The scene studies use a cool distant color and a broad preview light on the
nearer rock. These are preview colors, not new runtime lights. All existing
asset IDs, support relations, and reference geometry remain. Move the rear
spire and shelf pairs in front of the opaque rear wall. This makes them
visible through the nearer vault openings.
