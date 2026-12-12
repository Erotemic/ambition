# GNU-ton portal entrance and view diagnosis

## Entrance

The entrance pair used GNU2's collision height. In the science arena, its
opening extended from y=742 to y=1286. The horns extend above that range
during the walk. The art and the collision body have different extents.

Measure the complete entrance walk from the published part frames. Use the
boss's render basis and anchor to put those bounds in world units. Use the
same center offset and length at both ends so the pair keeps its translation.
Keep the walk active until the trailing art clears the exit. The revised
opening extends from y=614 to y=1480. The Medium perspective capture shows
the horns during the walk across the seam.

The carry camera frames the current world bounds of each visible sprite in
the family. A horn drawn by a child of the rig can extend above the collision
box. The carry camera includes that child when it sets the image bounds.
The regression test puts a sprite above a body through two parent transforms
and checks that the capture reaches the top of the sprite.

## Release

The practice replay left the player at x=35.66 beside the entrance at x=16.
The player's collision body was in front of the aperture. Its approach latch
still named the aperture after GNU2 had completed the entrance. The release
code treated the latch as proof that a body occupied the aperture.

For release and issuer loss, check the mapped collision material at the
aperture. Keep a released pair while material reaches through. The test
`a_released_pair_waits_for_carried_material` checks release and issuer loss
with a body across the plane and with the same body in the approach band.
The entrance pair was gone by tick 1464 in practice and 1458 in Science.
The [held-pair review](../../docs/planning/engine/portal-implementation-review.md#r5--retain-held-pair-lifetime-and-request-identity)
owns this lifetime rule.

## Sky edge

At practice tick 1272, the scholar's c130 window shows a dark region inside
the pane on the right. The pane and its UVs cover that region. The rays in
that region pass to the right of the opaque sky card at z=-1350, beyond its
edge at x=1874. A capture with windows off uses the same body poses. The dark
region disappears. Extend the opaque boss sky in room space. The portal and
main cameras use the same card placement.

## Inspect the window

The F1 portal outline shows the aperture line, the live pane and its source
frame. The pane uses the actual mesh. The source frame is dimmer. The F3
portal inspector can turn these outlines and the line-of-sight rays on or off.
The blue and gold preferences multiply the window image by a tint.

Use `capture_scene` with `--art-snapshot` to record the pane's actual polygon,
capture UVs, tint, exit plane and aperture owner. The same snapshot gives
each transit's body, position, velocity and animation pin. The
[observer plan](../../docs/planning/engine/portals-one-transit-for-every-mover.md)
and [similarity plan](../../docs/planning/engine/portal-parts-similarity-and-chirality.md)
own the chart that supplies these values.

Replay the entrance at Medium quality in perspective mode. Use
`gnu_ton_arena`, `--player-at 900,1200@35 --player-at 154,1040@1170`,
`--player-holds left@1171 --player-holds none@1177`, and
`--boss-blow 270x15 --boss-blow 661x20`. Sample from tick 1176 through
tick 1560. For a pane comparison, change `--portal-effect cones` to
`--portal-effect off` at the same shot tick. This keeps body carry enabled.
