# Asset preparation, device materialization and residency

**State:** OPEN. The stages, the single quality authority and the replacement of live art
are built. Residency scopes and early demand are open.

**Current authority:** this page owns the asset stages, quality and lifetime. The
[asset manager](../../systems/asset-manager.md) describes platform profiles and sources. The
[library plan](asset-library-editor-and-delivery.md) owns bundles and delivery.
[Room readiness](../../systems/room-transitions.md#readiness) owns the wait before a room is
shown.

## Contract

```text
DECLARED / DEMANDED   content says that an asset will be necessary
CPU PREPARED          the bytes are decoded
DEVICE MATERIALIZED   the GPU or provider resource exists
RESIDENT USE          a drawn entity uses it
```

Do not make one "loaded" flag from these stages.

- Content names a semantic asset. A family resolves it to a file. A consumer does not write
  paths.
- The demand ledger (`crates/ambition_asset_manager/src/image_stages.rs`) puts a road label
  on each demand, and the `[image]` report prints it.
- The simulation never waits for an image on this machine, and it never depends on the best
  picture.
- A resident asset has an owner. "It was loaded before" is not a policy.
- A generic diagnostic rectangle is only for an unknown kind. A declared prop waits with no
  sprite until its sheet is ready.

### Asset replacement and result lifetime review

The requested tier, the resolved tier and the picture in use are three facts during a
change.

- A consumer keeps its current picture until the new one is decoded and prepared in the
  render world of the same App. Then it changes the layout, the parts and the animator at
  one time.
- A newer request replaces a pending one. A late result for an old request is not used.
- The pose continues on the new sheet if the row name and its frame count agree.
- Each live room selects its own backdrop. Effects that play keep their pages until they
  end. A room that waits to be shown keeps its pages alive.
- When a producer retires, its derived answers retire too.
- Do not make one global revision or transaction service for all families.

### Quality is a presentation policy (Q84)

All sprite, effect, portrait and prop loaders read one quality selection. A loader that asks
for full resolution must state the reason at its call.

- There is no quality limit for one room. Do not add one in a loader.
- The potato tier is one sixteenth in scale for each sprite family (Q69). A portrait is
  different: each tier must fill its dialogue box and stay readable.
- A test that passes at full quality and fails at potato on a gameplay fact shows a gameplay
  defect.
- `build_sheet_variant` makes a tier from the full sheet. A target that cannot draw at a
  scale must refuse the request. It must not write a full sheet into a small tier.

### Products are laid out by what they are (Q82, Q83)

The directory says if a file is a source, a runtime product, a quality tier or an
intermediate. An editor file is not packaged. One request does not bring hundreds of
unrelated megabytes, unless they are one runtime unit. The
[library guide](../../../game/ambition_content_library/README.md) describes the roots, and
`runtime_groups` in the pack plan names the groups that ship.

## Open work

The A numbers are stable. Code and scripts cite them as "Open work 3, 4, 5".

### A1 — stage-specific observability

`image_stages.rs` records the road of a demand, but not who asked. Record the first
requester and its room or roster scope, one time for each product and before the load. Then
one table can answer why an image is in memory. Print a missing stage as missing.

### A2 — demand before first visible use, and no demand without a use

Find the assets whose demand is too near their first use, and ask earlier at the boundary
that already knows. Do not preload the game. The opposite fault also exists: on Android, a
match of four fighters decoded hundreds of images that it does not use, such as
`bakery_room_spritesheet.png`. `demand_rostered_character_sheets` is not the cause. Check
`demand_worn_character_sheets` and `prefetch_neighbor_room_preparation_system`. A match asks
only for its seats, its stage and its effects. Keep the catalog and the declarations.

### A3 — pace expensive completion, not declarations

Limit decode and upload work, not the declarations. State what occurs when the first use
comes before the work is done. `VISIBLE_UPLOAD_BYTES_PER_FRAME` is a starting value.

### A4 — define residency scopes and budgets

**The game can fill the graphics card, and then it stops drawing for good** (Jon,
2026-12-29). That run held 3,271 pictures (5.4 GB), and nearly half of them were never
drawn. Three parts, each of use alone:

1. A room keeps the sheets of its whole cast and of the casts of its neighbours
   (`RoomResidencyOwners` in `room_transition_assets.rs`). Load the sheets of a wide room
   and of a large neighbour by distance, as `far_art.rs` hides them.
2. Before the memory is full, drop what nobody draws. Character pages, effect sheets and
   boss sheets have no rule that removes them.
3. `render_recovery.rs` stops the drawing after `OutOfMemory`. Drop the unused art and make
   the renderer again one time, or tell the player and save. First check that a new renderer
   gets back the pictures that are only on the card.

| Owner | What stays in memory |
|---|---|
| Boot | Shared tiles, fallback art and core effects stay with the game assets. |
| Session | A new session checks the first room, its neighbours and the roster before it keeps old sheets. |
| Room | In a wide room, each entrance needs the cast near that entrance. Each active camera can request more sheets. A portal can show the full room. |
| Roster and live bodies | A seat owns its form and skin before the body exists. Live bodies keep their forms and skins across a room change. |
| Short effects | An effect keeps its own image while it plays. A character sheet keeps the effects of that character. The last owner can release a shared effect. |
| Optional providers | A boss sheet stays for its room, a neighbour or a live boss. A provider that keeps a separate handle must release it when the provider stops. |

There is no hard memory budget in pre-alpha (Q94). At a memory failure,
release the prefetched sheets before the single retry. File images can reload
through the asset server. A generated texture or mesh has no file. Keep the
source for a second upload. Measure the CPU memory cost separately from the
memory on the graphics card.

### A5 — eliminate accidental re-preparation/reload

A second request for one asset and tier uses the first work while it is alive. Test two
consumers, leave and return to a room, a character that comes back, a quality change and its
reverse, and a session reset.

### A6 — live quality switching

The replacement road is built for characters, props, effects and backdrops. An Auto mode is
possible later: it changes the effective budget from measured render time, reduces effects
before textures, and lowers quality only after continued pressure. It does not change window
DPI or UI size.

### A7 — explicit readiness semantics

A wait names the stage that it needs: a declaration, a drawable picture, or a first draw.

## Package size

Embedded library bytes and equal PNG payloads are shared. A lossless step must keep the
picture. Before you remove a product, find its consumers: wardrobes, effects and stages make
names at run time. Lower visual quality cannot change physics or the actors that are
available. Do not compare a packaged size with memory in use.

## Not in scope

No preload of everything, no quality selector in one loader, no scan of the catalog in each
frame, no wait of the simulation for the GPU, and no report that calls every missing picture
an I/O fault. A placeholder can also mean that no entity claimed the body.
