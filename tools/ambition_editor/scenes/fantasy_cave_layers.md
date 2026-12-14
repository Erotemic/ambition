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
