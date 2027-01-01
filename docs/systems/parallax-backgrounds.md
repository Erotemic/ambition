---
status: current
related_docs:
  - docs/systems/room-looks.md
  - docs/systems/camera-and-visual-profiles.md
  - docs/concepts/generated-assets-audio.md
---

# Room scenery: parallax, terrain skins and motes

Room scenery is provider-owned presentation: parallax backdrops, collision-block
skins, decorations, ambient motes and optional atmospheric effects. Headless
simulation does not depend on these assets. Published images provide the art;
shaders may composite or modulate it.

## Select a theme

Author the LDtk level field `parallax_theme`. The conversion stores it in
`RoomMetadata::visual_profile.parallax_theme`, and
`ParallaxTheme::named_by_room_metadata` reads **only that field**.
`biome`, `visual_theme`, `music_track` and `visual_profile` do not silently
select a scenery theme. `ParallaxTheme::backdrop_of_room` uses `default` when
none is specified; skin and mote setup can choose not to dress an unnamed room.
This matters for games such as Mary-O that use their own room art.

A room can take another theme's background and keep its own skin: the level
field `backdrop` names the background layers' theme alone. The room where a
region's landmark stands in the play uses it. Level 1's gate clearing has the
country's skin and `backdrop: "hobford_gateside"`, the country's background
without the gate, so the gate is not painted far off behind itself.

Parallax assets are registered in the game's asset catalog. The theme key is
a content key, so new themes require corresponding published imagery and
catalog entries. `crates/ambition_sprite_sheet/src/game_assets/mod.rs` owns theme
lookup and the available asset variants.

## Author and publish art

Art sources live under
`tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/`:

| Art | Source | Published asset family |
| --- | --- | --- |
| Parallax and foreground layers | `backgrounds/` | `backgrounds/parallax_layers/{full,half,quarter,potato}/` |
| Terrain skins, decorations, fixtures and doors | `terrain/` | `room_dressing/` |
| Boss sky/space elements | `backgrounds/sky_parts.py` | `backgrounds/sky_parts/` |

Run `scripts/regen/backgrounds.sh` to publish the normal scenery families.
`scripts/regen/quality_variants.sh --backgrounds-only` produces lower-quality
parallax layers. Published/generated binaries are not checked into Git. The
boss-specific sky parts are positioned by their encounter presentation rather
than the generic parallax controller.

## Place backdrop layers in a room

Perspective shows backdrop cards from the side of the play plane. Each
finite card has a center, an extent and a depth in room units. The room
center is (0, 0) and positive Y points up. Positive depth is behind the
play plane. This sign is opposite to the sign for
[spatial scenery cards](#spatial-scenery-cards) and props. The card's texture fills its extent.

Set `spatial` on a backdrop recipe in `room_themes.json`. Each key is a
backdrop layer such as `near_background`. Set `center` and `extent` as
two numbers and `depth` as one number. The default layout uses the room
size and a 568 × 320 reference view. It sets a card's depth from the old
parallax factor at preparation. Camera movement and orbit leave the card
in its room. An orbit can show the edge of a finite card.

The 2D and side-on orthographic views project each card onto the play plane.
At eye distance D and card depth d, multiply the card size and its offset
from the view center by D/(D+d). The play-plane framing and roll then place
the projected card on the screen. A tilted view can show the actual card
depths. The perspective lens uses 22° by default. Zoom moves the eye.

A recipe's `at_infinity` names layers drawn at infinity: no parallax, so
what is painted on them keeps its place and size on screen as a moon does.
The card view stands them behind every card. The Western rooms draw their
sky so, with its gas giant (`frontier_planet_sky`); their studies' planet
cards are left out.

Repeating art has a fixed texture origin and texel density. A view crops a
section of the repeat. Authored sky scroll moves a row of cards with time.
Alternate-state skies and flat pictures use view-relative composition.
`room_sky.wgsl` aligns the clean and corrupted images in the side-on views.

The layer slot sets the paint order. The foreground draws in front of the
cast. Keep important cues clear of foreground art. A portal shows destination
cards and keeps the foreground in front of its opening. Each tier can limit
the number of available layers.
The asset residency policy keeps the images for live rooms and their
neighbors. `SpatialSceneryDepth` gives room props a physical depth apart
from their draw order and gameplay depth.

Place a recessed wall on an XY scenery card. Extend the card past the
side edges where the camera can see around them. Set `skirt` to extend
the art below its box and `foot` to select an opaque row near the bottom.
This keeps the wall pattern at its authored size. Use an XZ card where a
floor surface spans the distance from the front trim to the back wall.
Objects on the floor can sit on that surface at any depth between the
trim and the wall. If the cards draw the complete floor, give its `Solid`
a transparent `color` (`#00000000`). Check the floor joint and both ends
in the standard perspective view.

Use `capture_scene perspective_layering_exhibit player OUT.png --renderer
perspective --art-snapshot` to inspect the survey terrace. The snapshot
shows each card's position, extent, depth, order, and texture mapping.
To preview a recipe without the game, use the renderer's backgrounds
preview with `--room-size 1360,640 --room-themes PATH` and the recipe name.

## Spatial scenery cards

A room's spatial scenery is a list of flat illustrated cards at fixed
room-space places. The loader reads `<world>.scenery.json` by room ID
into `RoomSpec::scenery`. A card has a prop-sheet `kind`, a box, a physical `depth`, a `plane` (`xy`,
`xz` or `zy`), a paint order for cards at one depth, a tint, an opacity, a
haze, a repeat, a clip and an optional idle loop. It is presentation only:
it has no collision and no interaction, and its box can lie outside the
room (a mountain range behind a valley). Positive depth is toward the
camera, opposite to a backdrop recipe's `depth`. A prop's `scenery_depth` uses
the same sign as a scenery card.

The box is the whole logical frame of the art, untrimmed and repeated. The
published sheet can trim a frame to its opaque pixels; the renderer draws
the trimmed part at its offset in the logical frame, so the art keeps the
place its composition gave the whole frame.

The perspective renderer places each card from its room-space place
directly. The camera alone makes its size and parallax. A pan, a zoom or an
orbit cannot move a card. Cards at different depths paint in physical
order; cards at one depth paint in their authored order. The 2D view
projects each upright card head on from the eye of its view, an
approximation of the perspective picture.
Both views apply the haze of a card.

### Author a room's scenery

Compose the scenery in Scene Composer (`tools/ambition_editor/SCENE_AUTHORING.md`).
Then add a row to `game/ambition_map_assets/ambition_content/room_scenery.json`: the
room, its world file, the composition and the room point of the
composition's origin. Run:

```sh
scripts/regen/scenery.sh plan --room ROOM    # what the room receives, why a card is left out, and its cost
scripts/regen/scenery.sh apply --room ROOM   # replace the room's saved cards
scripts/regen/scenery.sh check               # rooms whose cards are not what apply writes now, and which cards differ (exit 1)
scripts/regen/scenery.sh audit               # cards whose foot shows in the air, or that cover a feature (exit 1)
scripts/regen/scenery.sh seams               # side edges where two rooms draw different landscapes (exit 1; --out DIR for pictures)
scripts/regen/scenery.sh edges               # straight cut edges of pictures that show in play (exit 1; --out DIR for pictures)
scripts/regen/scenery.sh ledges              # near ground drawn as a ledge where the room has no walk (a census)
scripts/checks/prop_support.sh                # props whose foot rests on nothing (exit 1)
scripts/checks/play_cover.sh                  # features under a prop drawn over the cast (exit 1)
scripts/regen/scenery.sh view --room ROOM --at X,Y   # the saved cards from a play camera, no build; gaps magenta
```

`view` draws the room's card file as the 2D view does (the head-on eye of
a view `--view-height` tall, 22 degrees), with collision and features over
it, and says how much of the room's open view no card covers. Judge a
scenery change with it before a capture; a capture needs a binary as new
as the content.

**A cut edge must not show.** A landform goes on in the world; its picture
stops at a straight cut. `edges` measures the cuts from the published art and
names those a player's camera sees: the card on one side of the line, something
deeper and different on the other. A card's skirt (its foot row carried on
down) has straight sides of its own, which it names `skirt left` and `skirt
right`. `apply --room` runs it on the rooms it
wrote, and `dress.sh` on the cards an edit touched. To repair one, cover it,
move the card, leave it out (`exclude_ids`), or give the room's row
`"carry_on": {"card id": {"left": 1}}`, which continues the mass past its cut
with its mirror image (`"lap": 50` overlaps them more, where a slit shows). A
picture whose straight side is its real shape (a wall, a tablet) goes in
`tools/ambition_editor/scenes/art_edges.json`, once for every room; a cut that
someone looked at and kept goes in the row's `edges_ok`
(`{"card id side": why}`). It reads the cards, not the light or the backdrop.
Background: the [calibration](../planning/game/scenery-edge-visibility-audit.md).

**A path that crosses a room edge crosses one landscape.** `seams` looks at
each side edge that two rooms share by a pair of `EdgeExit`s from one world
camera on the edge, once with each room's cards, and names the edges where
the two pictures differ. To repair one, give a room's row
`"joins": [{"room": NEIGHBOUR, "until": X}]`: it carries the neighbour's
cards at their places in the world up to its own x `X`, and leaves out its
own cards on that side. Keep the better-composed room as it is and join the
other to it; close what the neighbour's composition cuts off past its own
view (a lake's end) with a card of the neighbour's. In a room with two roads
at different heights, set `fit.floor` to the upper road and `follow_floor`:
fitted to the lower one, the upper road sees empty sky. Join the neighbour
that only the lower road meets with `"keep_behind": DEPTH`, which keeps the
room's own cards deeper than that for the upper road. A second join of the
same neighbour with `"only_behind": DEPTH` and an `until` farther in carries
only its far hills, so they change where trees or rock hide the change. Add `"below": Y` or
`"above": Y`, which joins only the cards on that side of a room y. A room right
over or under another joins it the same way (the ridge over the workshop's
yard); `"keep_ids"` names the room's own cards that stay past `until`. Two rooms that are meant
to look unlike each other (a cave mouth) go in the left room's `seams_ok`
(`{"right room": "why"}`). The ground is not part of it: rooms with
different biomes change their terrain skin at the edge. Inside one room a
`LookZone` (LDtk entity, field `terrain`: a theme) gives the ground in it another
skin: Garrett's barn on its hill, in `intro_wake_room`. Its `music_track` is
heard while a player stands in it, in place of the room's music: a track, or
`cue:state` for one state of an adaptive cue.

**One room of many levels has a row for each level.** Levels that share an
`activeArea` are one room, and each keeps its own cards. Only one of the rows
has a `backdrop`: a room has one sky, and the world does not load when two
levels state it. The Western's railway belt is 14 levels with 14 landscapes.

**One room can have several landscapes.** Its row dresses the rectangle
`"area": [x, y, w, h]`, and each entry of `"areas"` is a row for another, with
its own recipe, fit and joins and a `name` that begins its card ids. `"between":
[x0, x1]` (room x) keeps the cards whose middle is there, so one landscape
gives way to the next as two joined rooms do. The workshop's falls and the
lane's hills are one room this way.

**The art must not lie about the play.** The renderer draws every feature
(hazards, hazard cells, breakables, pickups, chests, switches, spawns) over
the room's scenery; three things can still hide play or fake it, and each
has a check. A card in front of the play plane that covers half a
feature's box is left out by the transfer and named by `audit`. A prop
drawn over the cast (`draw: Enclosure`, or `over: Cast` in its sheet) over
a feature is named by `play_cover.sh`. Ground drawn just behind the play
plane with a crest where the room has no walk reads as a ledge the player
can stand on (the Noodly scullery's lasagne stack, 2026-12-21): `ledges`
lists every such card to look at in the game, and a row with
`"ground_in_play": false` leaves out a floating card rather than give it
such ground. Look at what `ledges` names before acting: a niche or a dais
can be meant. A ledge looked at in play and kept goes in the row's
`ledges_ok` (`{"card id": "why"}`), and `ledges` stops naming it (`floats_ok` does the same for `audit`).

`prop_support.sh` asks each prop to stand on collision, a slope, water or
another prop's drawn top (a decoration is drawn at its sheet's aspect, so a
table drawn by its width can be lower than its box). Props that hang or are
mounted are listed by kind in `ambition_ldtk_tools/prop_mounts.json`, or end
their placement name in `_hung` or `_mounted`; a prop that rests on
something only the room's art draws (a painted shelf) is listed there by
`room:kind`, with its reason. A prop that is the art of a
platform or block (a surface across its top or inside it) and a foot sunk
into the ground both pass.

`apply` updates the room's sidecar cards. It can also remove props
listed in `replaces` and set the room's `backdrop` field. A room generator keeps a
room's cards when it makes the room again. The bands of a composition that
stand in for the room's own geometry, fixtures, doors, breakables and
mechanisms are left out (`STAND_IN_BANDS`), and so is every card that a
left-out card supports. A card in front of the play plane is left out when
its opaque art reaches into the room's play: in a column it covers, the
span from the ceiling's underside to the deepest walkable surface (cells,
`Solid` and `OneWayPlatform` entities, filled `SurfaceChain`s). A
perspective camera only pushes such a card away from the centre of view,
so a card clear of the play in room space stays clear in play.

A row can also name `replaces` (decorative prop kinds the composition
supersedes; `apply` removes them and the room generator leaves them out,
never a breakable), `include_ids`, `copies` (mirrored repeats for a room
wider than its composition), `drop_play_plane` and `foreground_below` (for
a generic composition: no object-like art on the interaction plane, and no
foreground above the walk line). `recede_play_plane` moves a generic
composition's play-plane art (its paths, mesas and dressing) behind the
play plane instead of leaving it out. `light_from_composition` lowers the
room's `darkness` to the composition's declared light; it never raises it.
A card that no view from inside the room can see is not carried, nor one
that play would magnify more than 4 times past its art (its scale times the
perspective growth at its depth; a row can set `max_magnification`): a
study framed from far away, such as a city overview, has near cards that a
room's camera sees as blur. Cards of a singleton band (`sky`: a planet, the
clouds) are not repeated by `copies`; a row can name its own with
`singleton_bands`. A study that carries its own planet takes a sky without
one (`frontier_open_sky`, not `frontier_planet_sky`).
`include_bands`, `exclude_bands` and `only_bands` choose bands; `only_bands`
takes a background alone (a district whose frontages must be real doors).

A generic composition, one not made for the room, takes `fit` instead of an
origin. Its reference actor stands on the room's main floor (the commonest
walkable floor that is not the room's bottom) at the room's centre, or at
`fit.x`, `fit.walk` and `fit.floor`. Mirrored copies cover the room's
width. With `fit.follow_floor` each card stands on the lowest floor under its own
width, so no part of its foot floats above the ground in front of it, and
the lift fades with depth to none at `follow_depth` (500) behind the play
plane, so a slope raises its near ground and leaves the distance in place.
`fit` also recedes the play-plane art and keeps the foreground below the
walk line unless the row says otherwise.

Nothing may stand in the air. A landform whose art stands on a flat cut
foot carries a `skirt` (from its last solid row, `foot`): the renderer
continues that row down past the room's foot, so the cut never shows as an
edge. A card stands on its ground: the composition's support, or else the
landform nearest in depth behind it whose opaque ground holds its foot, and
moves with it on a slope. After the transfer, `ground_the_floating` checks
every card from camera centres across the room (`floating_feet`): a card
whose foot shows in the air gets a copy of the nearest landform behind it,
crest at its foot; what still floats is left out, with what stood on it.
The sky's cards and hanging art (art from the top of its frame) are exempt.

Nothing ends in the air at its top either. A card behind the play plane
whose art hangs from a flat cut (a ceiling's mass, `Heads`) and has no cut
foot gets a `~crown` copy from `apply`: the card's art clipped to its first
solid band and stretched up past every view of the room, as a skirt goes
down. A mesa's flat top or a body of water under its cap has a cut foot,
and is not crowned.
A row can turn the grounding off with `"ground_floating": false`.

Use `scripts/regen/scenery.sh edges --room museum_first_gallery` to look for visible cuts
in the saved scenery. This also works for rooms built by a map generator
without a transfer recipe. Add `--out /tmp/edges` for pictures. The check
uses front views. For a joint between a wall and a floor at different
depths, also inspect an angled view with `capture_scene --card-orbit 47,30`.

`scenery audit` runs the same check on what `apply` would write and names
each card whose foot shows in the air (exit 1): a periodic check after a
study changes, not one for every build.

A composition larger than its room (the Western capital's city) is placed
by `plane_z`, the depth of the room's play plane in the composition, and
`play_plane_exclude_bands` leaves out the bands the room draws itself there
(its ladders).

`apply` reads each world file once and writes it once. `plan` gives each
room's cost: cards, the draws the card view makes of them, the cards with an
opaque interior and the boxes' overdraw at the room's centre. Run `check`
after a study or its art changes: it names the rooms to apply again.

The haze is a blend of sRGB values, as the composer draws it. A room that
lights itself (`darkness`) does not apply the composition's `card_ambient`
a second time.

A row's `backdrop` names the base theme of the room's sky. The tool writes
the room's recipe to `data/scenery_backdrops.json` in the content library:
the base's sky as one card behind the deepest card, and none of the base's
painted layers, which the composition replaces.

Use dark tints on foreground cards that frame the route. Keep the art near
the play plane bright and clear. Use softer pictures for distant shapes.
The sprite renderer's `soft_art` uses the same painted source as the clear
picture and filters it with premultiplied alpha. Set the radius in source
pixels. Allow for the added border when you set the card's anchor. Runtime
views sample the published picture with the usual scenery material.

The Family Graves, Reedwater, and the mountain route use this treatment.
In the Family Graves the front rock frames the roof and floor. The near
arches stay clear and the deepest rock faces have the softest edges.

### Cost

A card is drawn again only when it, its visibility, its idle frame or its
sheet changes; a still card costs no per-frame work. The pieces of a
repeated card are one mesh, and a run of still, coplanar cards adjacent in
paint order that differ only in place (a composition's mirrored copies) is
one `SceneryBatch`, drawn once. The 2D view's copy of the cards exists only
while the 2D view draws the room. The shader skips clear texels and, for a
card without haze, the sRGB round trip.

A card deeper than the card view's out-of-order bands (50 units behind the
play plane) can carry its art's opaque interior (`core`: up to four
rectangles of the frame, written by `scenery apply` from the published
frame). The card view draws the interior first, in the opaque pass: its depth
hides the parts of deeper cards and the sky behind it before they are
shaded. It discards any texel that is not opaque, so a stale interior (art
republished without a new `apply`) only hides less.

The interior stands a little in front of its card, so the card is not shaded
there a second time. It stands behind the card if another card is painted
over it in the same plane, or if the wind bends it.

A still card also carries its `cover`: rectangles of its frame, on a
32-cell grid grown one cell, whose union holds all of its art. The card view
draws only those, so the clear part of a large card is never rasterized.
Unlike `core`, a stale cover can cut art: run `scenery check` after
republishing a study's art. The haze uses polynomial sRGB transfer
functions, within 2.5 of 255 of the exact blend.

Measured 2026-12-14, release `capture_scene`, 960x540, perspective, on the
agent VM's software renderer (not a GPU):

| Room | cards | draws before / after | scenery systems before / after | frame, scenery off / before / after |
|---|---|---|---|---|
| `noodly_cistern` | 184 | 714 / 125 | 417 / 25 µs | 13.7 / 24.5 / 21.3 ms |
| `fantasy_reedwater` | 153 | 153 / 51 | 215 / 16 µs | 12.5 / 22.2 / 20.8 ms |
| `intro_gate_clearing` | 132 | 132 / 34 | 180 / 14 µs | 11.7 / 17.6 / 18.0 ms |

Opaque interiors then gave (same setup): Cistern 21.3 to 20.9 ms,
Reedwater 20.8 to 20.9 ms, Gate Clearing 18.0 to 17.2 ms, High Meadow 14.8
to 13.4 ms, with pictures identical.

Covers then took Cistern to 20.3 ms (the others within noise), and the
approximate sRGB transfer functions took Cistern to 18.3 ms, Reedwater to
18.9 ms, Gate Clearing to 16.4 ms and High Meadow to 13.3 ms: the exact
`pow` forms had cost 1.4 to 2.6 ms.

The quality budget's `parallax.scenery_depth` leaves the deepest cards to
the sky on a weak device (maintainer's decision, 2026-12-14): `low` draws
cards to 2500 units behind the play plane, `potato` to 1200, the other
profiles every card. Measured as above: Reedwater 18.9 ms against 16.1 ms
at potato, Gate Clearing 16.4 ms against 15.2 ms; `low` looks the same as
`medium`. The approximate haze transfer functions are kept (same decision).

What remains scales with pixels, as rasterized in software (Cistern adds
3.0 ms at a quarter of the pixels, 8 ms at full size): the cards' boxes
cover the view 4 to 10 times over at the room's centre, most of it deeper
than 300 units, and most of that translucent edge and canopy no rectangle
of opaque interior covers. Turning off the card camera's 4x MSAA saved
0.7 ms and half-size textures about 1 ms, so neither is the cost. A GPU
fills that far faster; a phone is the place to measure it.

The Sandbox room `perspective_layering_exhibit` remains the small layering
exhibit. Its towers are `Prop`s with the older `scenery_depth` field, which
places a prop's card at a depth without the scenery-card vocabulary.

## Terrain and room fixtures

`ambition_render/src/rendering/terrain_skin.rs` derives decoration from
**authored collision blocks** rather than from a separate gameplay mesh.
A theme may provide fills, edges, one-way platforms, blink walls, hazards,
ladders, water and themed doors. Without a published skin, the ordinary
block/fixture artwork remains.

- Skins and trims are anchored in room coordinates so adjacent blocks share
  continuous patterns. `anchored_pieces` owns the slicing rules.
- `TerrainKeepOut` prevents decorative props from occupying authored doors,
  spawns and other reserved locations. `TerrainDecorDensity` controls spacing;
  zero disables decor. Its `rooms` says whether each room gets the scattered
  decor or only one that sets the level field `scatter_decor`. Ambition uses
  the second: its props are placed by hand.
- Decorative glows are authored sprites, not simulation lights. Decorations
  must not be mistaken for interactive world objects.
- Optional water backplates sit behind gameplay and in front of parallax.
  Water tint and surface presentation remain separate.
- Authored LDtk tile paint and `EntityArt` can override the generated
  dressing. The look's own skins take precedence when a room has a `palette`.
- A prop sheet can declare `repeat_width` in room units. The prop box sets
  the height. Each horizontal repeat starts at a multiple of that width
  from the room's left edge. The renderer crops the pieces at the prop's
  edges. Adjacent boxes with the same height and top edge share one pattern.
- Surface trims are generated at presentation time. If a block is later
  removed, the removed block's trims go with it; the remaining neighbors do
  not automatically acquire newly exposed trim.

## Interior rooms and dressing skins

### Draw order and camera movement

Choose the motion first. A board fixed to a wall must move with the
wall. Put both on the play plane. For a view through an opening, draw
the view first. Leave the opening clear in the wall art. See
`intro_wake_room` in the
[Hobford generator](../../game/ambition_map_assets/ambition_content/generators/intro/make_specs.py).
The wall sits just behind the jamb. The fence starts under the post.
The [valley composition](../../tools/ambition_editor/scenes/workshop_western_falls.json)
shows through all three windows and the doorway. Keep the cliff,
falling water and pool at one depth. Use paint order for their overlap
so a pan cannot separate the spray from the pool. Check the view from
the cart and from both sides of the door in 2D and perspective.

In the 2D view, `backdrop: true` on the prop sheet puts the prop in front
of rear scenery cards and behind terrain. Ordinary props draw in front of terrain. The sheet's `over`
setting and the placement's `Enclosure` setting can put a prop in front
of bodies. Within a band, put the prop that must cover its neighbor
later in the entity list. This changes their draw order without
changing camera motion or collision.

For adjacent boards or tunnel sections, set `draw` to `Structure` and
give each prop the full frame dimensions in room units. This keeps
the texture samples inside the frame. Match the color and slope at
each joint. Continue the light of a nearby lamp across the joint.
Check the result with a joint near the center of the view.

For physical depth, see [spatial scenery](#spatial-scenery-cards).
A spatial card has a numeric depth and a separate paint order.
The optional `scenery_depth` of a prop controls its position in the
spatial renderer. It does not move a prop between 2D draw bands.

### Room surfaces

A collision block takes its surface from the room's scenery theme. The engine
resolves a theme's block art through content-library catalog entries keyed
`room.dressing.<theme>.<part>`. A skin provides eight parts: the five
block-surface parts `cap`, `fill`, `oneway`, `side` and `under`, and the three
structural parts `structure_post`, `structure_beam` and `structure_rail`.

A skin does not need its own art. A catalog entry can point at published tile
art, so a skin can reuse tiles another theme already published. The two timber
interiors do this: `fantasy_timber_interior` (the Hobford interiors) and
`ninja_timber_interior` (the ninja village interiors) both alias the shared
workshop timber tiles. A skin can also name a `door` and a `door_opening`: the
ninja village interiors use the sliding paper door of the village. Register a skin by adding its eight entries to
`game/ambition_content_library/authored/catalog.json`.

An enclosed building is an interior room. Give it:

- `parallax_theme` set to an interior dressing skin, so the floor, walls and
  ceiling draw interior art instead of the biome's outdoor ground.
- `bg` set to a dark fill, so a gap shows a dark interior instead of sky.
- Its wall as **props** whose sheet row has `backdrop: true`. Other scenery draws
  in front of the one-way platforms and hides a loft's floor.
- Furniture as **props** on the play plane, near the player.

Do not place furniture on a backdrop card. A backdrop card is background art at
depth, so furniture on a card draws far behind the player. See
[composable backdrops](../recipes/composable-backdrops.md).

## Motes, shadows and view limitations

`rendering/ambient_motes.rs` uses theme-specific `MoteStyle` and a
presentation clock. Motes are visual only. Each view that frames the room
draws its own motes in a field around its own camera, as each view draws its
own parallax panels (`rendering/per_view.rs`). Lowest-quality parallax
settings omit motes.

`rendering/ground_shadows.rs` implements optional ground sprites, gated by
`ground_shadows` of `game_look`. No shipped game currently enables them. They follow
screen-down and static ground rather than arbitrary local gravity; do not
assume them correct for rotated-world rooms.

## Inspecting a theme

The `hall_of_biomes` sandbox area contains comparable theme exhibits, authored
by `game/ambition_map_assets/ambition_content/generators/hall_of_biomes/make_specs.py`. Change its
`BIOMES` table when introducing a new exhibit. Inspect a targeted room through
`capture_scene` or the running game; see
[headless room verification](../recipes/headless-room-verification.md).

The hall generator creates the doors on both sides of each connection. The
Central Hub has its own door, `hall_of_biomes_door`, with a different position
from the generator spec. For a future room-only apply, let the spec refer to
an existing door by its ID. Check the reciprocal link without changing the
door in the other room.

Scene imagery, parallax transforms, terrain dressing and motes are distinct
layers of presentation. A change to one should not require rebuilding its own
shadow collision or alternative room simulation.
