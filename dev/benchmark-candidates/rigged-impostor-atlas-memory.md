# Memory for rigged sprite atlases

GNU-ton's portal fight can request several large sprite images in one frame.
The images use 1152 × 1152 cells in the rigged sprite atlas. The old growth
rule opened 1 × 1, 2 × 2, and 3 × 3 pages for the first six cells. This
reserved space for 14 bodies. Each page uses two RGBA8 output textures.
Each of its two active cameras also gets two full-size scratch textures
from Bevy. The image census counts the output textures only.

Limit the edge of an atlas page to 2048 texels. Keep the same cell
resolution. A page in the largest class holds one body. Release each empty
page and keep the indices of occupied pages. A new page can reuse a vacant
index. Existing sprites keep their textures.

To measure this, capture `gnu_ton_shoulders` in perspective mode at Medium
quality. Place the player with `--player-at 900,1200@35`, apply
`--boss-blow 270x15 --boss-blow 661x20`, and run to tick 1160.
Count the runtime-generated 1152 × 1152, 2304 × 2304, and 3456 × 3456 images
per allocation frame. On llvmpipe at 640 × 360, the original run made
three bursts. Each burst allocated 141.75 MiB of RGBA8 atlas outputs.
With the page limit, each burst allocated 18 outputs of 1152 × 1152
texels, for 91.125 MiB. Both runs used a software graphics adapter.
