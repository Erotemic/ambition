# Math Dimension foreground studies (V19)

These scenes use independent XY scenery cards. The collision proposals do
not change. No new room, loading zone, actor, or interactive object is
part of this change.

The near rock has no walkable rim. Mineral banks include the rock that
supports the minerals. Affine and Cantor plates can float. The Cantor
plates show one, two, and four separated elements.

The gallery and shaft have intermediate rock faults and nearer ceiling
and mineral cards. The archipelago and affine highlands have suspended
plates at different positive Z values. Keep the open route visible.

## Tunnel mask

The three `math_cantor_tunnel_mask_*` scenes use the same Cantor gorge
scenery and the same flat passage at Y=0. The camera and Scout move from
X=40 through X=240 to X=440. The opaque curtain is in front of the
passage, not on its collision plane. X=240 is a proposed visual seam,
not an actual room boundary.

For runtime integration, place the same near-plane shape on both sides
of an aligned EdgeExit. Preserve its position relative to the world
path and the appearance of the floor and roof. Check both directions
with the runtime camera. Do not add collision to the curtain.
