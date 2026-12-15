# Math Dimension mountains: routes (V22)

This pass changes the solid geometry in the mountain scene studies and
in the corresponding collision proposal. It does not change LDtk rooms.

## Cantor Gorge

The floor and the two 144-unit-high tunnels stay in the same locations.
A stepped rock on the gorge floor connects the two tunnel entrances to the
climb. Use different widths, depths, and elevations for the wall terraces.
The root and the tip of each terrace are contiguous solid strips.

At the middle crossing the route divides. The west and east branches
both reach the suspended Cantor knot. The upper route leads to either rim.
The knot can float in the Math Dimension. The other ledges connect to the
cliff walls, not to a decorative card.

The collision proposal records the solid strips, masses, entry paths,
and two sequences of landings. The maximum ascent between the recorded
landings is 64 world units. The maximum horizontal edge gap is 80 units.
The authoring check uses the default jump speed, gravity, and run speed
to check the gap and rise. It does not simulate the game. A separate
approximate rectangular-body trajectory check during review was useful
to identify overhead rock. Check the routes in the game when placed.

## Takagi Mountains

Each pair of ridge samples stays in its original horizontal interval.
Move the internal boundary to make the step widths 32, 48, or 64 units.
The tree and mineral positions use the current strip bounds.

The saddle has an upper rock bridge and a lower route. The solid deck
and the solid ridge have at least 64 world units of vertical clearance
where they overlap. The rear arch support is visual rock at a separate
world depth. Do not give that rear card collision.

## Authoring

The scene and collision generators use one set of terrain definitions.
Run the mountain study generator to change the generated scene JSON and
the collision proposal together. Do not replace local hand edits unless
that is the intended change.

Review math_cantor_gorge_split, math_cantor_gorge_foot,
math_takagi_mountains_bridge_upper, and
math_takagi_mountains_bridge_lower with the existing mountain views.
The V19 tunnel-mask views use the unchanged floor-level seam and the
same foreground cover.
