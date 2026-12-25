# Barrows V11: Cairnfield scenery

One continuous study covers the existing `intro_barrow_cairnfield` room. The three review views are crops of the same placements. The scene uses flat XY elevations; independent Z placements supply the depth.

- Votive and Watch shoulders are broad turf banks behind the original doorway art and authored walking slopes. Exposed retaining courses are part of their elevations, not added gameplay ledges.
- Weathered memorial rows, ruined trilithons, low broken enclosures, heath and bracken extend the moor approach vocabulary into the old burial road. All separate monuments have explicit same-depth support relationships.
- Two levels of foreground banks contain attached vegetation and shale. They are below the important fixtures in the review views, not on the interaction plane.
- The continuous `fantasy_barrow_cairnfield_road_profile` illustrates the existing ground and both trapezoidal mounds. This is a reference drawing, not exported scenery or collision. The summit cairn art is a visual replacement candidate for the existing 64 by 48 cairns.

The source room is 2640 by 768. The road height is Y=-640. The Votive mound rises to Y=-576 over X=768..1408; the Watch mound rises to Y=-560 over X=1904..2544. The door centers are X=712 and X=1832. The two cairn positions and survey shelter are unchanged as reference placements. The blank wooden waymark is a reference to the existing sign; its text is supplied by the game.

All `reference-geometry`, `existing-fixtures` and `play-plane` cards are for offline review only. Runtime integration must use the existing collision and fixtures rather than import these reference cards. Reuse the embedded arch sprite instead of the old standalone hill sprite when integrating the new shoulders. The summit cairn candidate preserves the rectangular footprint; retain existing gameplay and make the visual replacement explicitly during integration. No LDtk, room generator, collision, dialogue, enemy or runtime code is changed here.

The three review views are centered on Votive (795,-470), the road (1430,-483), and Watch (2010,-468), each with view height 520. Scout is moved along the road only for the offline crops. The scene does not include every pickup, enemy, grass breakable, or debug label.

Render the saved scene with `python scripts/asset_inspector.py scene render fantasy_barrow_cairnfield_layered --out /tmp/cairnfield`.
