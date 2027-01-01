---
status: current
last_verified: 2026-12-17
related_docs:
  - docs/concepts/content-and-provider-boundaries.md
  - docs/tools/sprite-publication.md
---

# Add a new asset file

Shared named assets live in a game-selected content library; game-specific
assets belong in that game's asset tree. Engine crates provide formats,
resolution and execution, without owning game content.

| Owner | Example source root | Runtime reference |
| --- | --- | --- |
| Shared library | `game/ambition_content_library/` | `content://ambition_shared/sprites/foo.png` |
| Ambition game | `game/ambition_content/assets/` | `game://worlds/foo.ldtk` |

The content pack selects its libraries. Library manifests define source and
runtime roots, asset catalogs, publication stores and packaging selections.
Qualified references identify the owner. Unqualified paths are allowed only
when they resolve without a collision.

## Authored source and published product

Commit authored definitions, small source assets and generation recipes.
Generated runtime products, receipts and quality tiers belong under ignored
`generated/` roots. Do not commit them. Check the exact ignore rule:

```bash
git check-ignore -v <generated-path>
```

Before regenerating a supposedly missing product, check whether it exists
locally but is ignored by Git. When explicitly working in an authorized
worktree, the existing assets can be copied using:

```bash
python3 scripts/mirror_assets_for_worktree.py
```

For a missing generated product:

```bash
./scripts/regen/sprites.sh --plan --json
./scripts/regen/sprites.sh --target <target>
```

The target publisher selects immutable bundles. Consult
[sprite publication](../tools/sprite-publication.md) for the distinction
between an unregistered asset, a stale publication and an absent local file.

## Add new generated art

Generated art is a target of the sprite renderer. Do not write a script that
saves images into a crate, and do not embed images in a binary with
`include_bytes!`. A file that Git ignores is not on the other machines and
devices. The worked example is the saloon poker art:
`tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/props/poker_saloon.py`
and `poker_seated.py`.

1. Add a module in `targets/<category>/`. Discovery registers it. It declares:
   - `TARGET_NAME`: the name that `sprites.sh --target` uses;
   - `SHEET_FILES`: every file that `render` writes. Data sidecars are
     permitted, for example `<id>.puppet.ron`;
   - `INSTALL_SUBDIR`: the folder under `sprites/full/`, for example `poker`;
   - `PUBLICATION_TIERS`: `["full"]` when the game uses the files at one size,
     or when a sidecar holds pixel coordinates. The default is all four tiers.
   - `render(out_dir, **opts)`: write the files and return their paths.
2. Draw with `blending_draw`, not `ImageDraw.Draw`
   (`tests/test_no_raw_imagedraw.py`).
3. Publish all new targets in one run:
   `./scripts/regen/sprites.sh --target <a> --target <b>`.
4. Commit the target in the renderer submodule, push it, and commit the pin.

A target renders from a snapshot of its own sources. It cannot read the
products of other producers, such as published fonts. Pin an input from
outside the repository in the module: give its URL and its SHA-256, and cache
it outside the checkout (`poker_saloon.FONTS` does this).

## Add a font

Add a row to `game/ambition_content_library/authored/fonts.json`, with the
URL and the SHA-256 of a zip archive, or of one font file with `license_url`
and `license_sha256`. Add a catalog entry of kind `Font` in
`authored/catalog.json` (for example `font.poker_display`). Then run
`python3 scripts/regen/grab_font_assets.py`. Do not commit the font file.

## Load a product from game code

Resolve the library path, then load it with the asset server. This is the
same road on desktop, web, Android, Steam Deck and the single executable.

```rust
let path = catalog.try_image_path_for_load("sprites/full/poker/cards.png");
let data = catalog.try_library_path_for_load("sprites/full/poker/npc_fia.puppet.ron", AssetKind::RonData);
let font = catalog.try_path_for_load(&AssetId::new("font.poker_display"));
let handle: Handle<Image> = asset_server.load(path?);
```

`catalog` is the `Platformer2dAssetCatalog` resource. A product can be
missing: the producer did not run, or the content did not sync. The game
must stay playable with a placeholder. Write one warning that gives the
command that publishes the product (see `ambition_cards::skin`).

Do not remove a sheet because no file names it. Wardrobes, effects and stages
make the names of their sheets at run time.

## Check before you commit

```bash
git clean -ndX <crate>                                  # ignored files in the crate: there must be none it needs
python3 scripts/checks/check_no_tracked_binaries.py     # no binary is tracked, in any repository
```

A symlink or an empty file is not a binary. Do not use the file extension to
decide: `git ls-files -s` shows mode `120000` for a symlink.

## Breakable prop sheets

Put the intact pose in the `idle` row. Use `kind` on a `Prop` or `look`
on a breakable surface to select the sheet. Set `breakable` on a `Prop`
to enable damage for that placement. Automatic fracture uses textured
meshes that sample the frame on screen. In
`game/ambition_content/assets/data/fracture_materials.ron`, add the look to
`look_defaults` and select a profile. The profile sets the dust color,
bounce, spin, and sound cues. Use `material` to select a different profile
for one placement.

Use one LDtk placement for the visual and the damage volume. These fields
make a pot with one health point. It returns when the room loads and gives
three coins when a hit breaks it.

```yaml
level_id: breakable_wall_lab
entities:
  - type: Prop
    px: [245, 181]
    size: [32, 43]
    fields:
      id: example_pot
      kind: history_flame_pot
      breakable: true
      respawn: OnRoomReload
      reward: Currency
      reward_amount: 3
```

Save the example as `/tmp/prop.yaml`. Use a copy of the room to try the edit.

```bash
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools \
    entity add /tmp/prop.yaml --ldtk /tmp/sandbox.ldtk --in-place
```

The Sandbox has the fields in its entity definitions. To add a breakable
prop with no reward to a project that has only the base `Prop` fields, add
the `id` and `breakable` fields first.

```bash
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools \
    def update-entity Prop /tmp/sandbox.ldtk --in-place \
    --add-field id:String --add-field breakable:Bool
```

For a cellular prop, use the `cellular` fracture profile. It divides the
current displayed frame into a bounded rectangular grid, sends the cells
away from the hit and up relative to the room's gravity, and shrinks and
fades them without collision. The `dissolve_seconds` tuning field selects
this response; its default of zero keeps physical debris. The existing
room, time and quality limits still apply. Use automatic fracture and leave
`fracture_progress` at its default for the complete dissolution on the final
hit. No second destruction texture is necessary.

The six new Automaton looks have the cellular profile by default. For example:

```yaml
level_id: breakable_wall_lab
entities:
  - type: Prop
    px: [245, 181]
    size: [38, 36]
    fields:
      id: example_cell_cache
      kind: automaton_cache_crate
      breakable: true
      respawn: OnRoomReload
```

For an empty vessel, omit the reward fields. Set `reward` to `Health` and
give a quantity for a health pickup. For a catalog item, use `reward: Item`
and set `reward_item` to a stackable consumable ID such as `healthcell`.
Set `break_banner` only when a break must show a message. Use
`reward_trigger: Stand` or `Either` for a surface that accepts those causes.
Set `look` on a `BreakablePogoOrb` to select its intact sprite in the Sandbox.

For a deposit, use `max_hp: 3`, `fracture_progress: Depletion`,
`respawn: OnRoomReload`, `reward: ByDamageCurrency`, and `reward_amount: 5`.
Hits release shares of five coins. A room that remains live keeps the
current health. A new room instance starts at full health. A checkpoint
restore that rebuilds the room also takes back grants from the abandoned
attempt. Grants already in the checkpoint stay in the wallet.

In the Sandbox hub basement, take the **breakables** door on the bottom
floor between **cutscene lab** and **switch lab**. The **Breakable Props
Lab** door is just to the right of where you enter.

In the Sandbox Breakable Wall Lab, use the floor for pottery, glass, the
fern, and the pogo target. Jump to the shelf for metal, woven bags, crystal,
and the platform that drops a heart when you stand on it. The cracked wall
leads to the wooden crate, timed barrel, and the room with both deposits.

For authored cuts, add polygons in `look_patterns` and use `AuthoredCuts`
in `look_styles` or the placement's `fracture_style`. The corners of the
sampled frame are (0, 0) and (1, 1).
Use convex cuts with positive signed area. Their shared edges must cover
the frame. Set `ParticlesOnly` for a dust burst. Set `fracture_progress` to `Cracks` to
show the seams as health decreases. Set it to `Depletion` to remove pieces
in order from the top. Set it to `None` to keep the intact frame until the
last hit.

If a broken prop leaves other props, add its look to `data/break_remains.ron`.
Use the full frame for `frame` and the centre of each piece for `at`.
Give each piece a prop look, a square size, and a clockwise angle in radians.
Set the outward speed, upward speed, and fraction of the blow in `throw`.
Draw only the empty shell in the fracture row: each loose piece must appear
once. The pieces are props that can break too. They stay in the room of the
broken prop. For ordinary pots and crates, use drawn fragments, not loose
pieces. To update the packing cases,
run `python -m ambition_sprite2d_renderer.targets.props.math_packing_luggage --remains`
in the sprite renderer and replace the eight case rows with the result.

For a sparse sprite, use the rect of its canonical idle frame from the
Full sheet record. Run the tool with the Python environment of the sprite
renderer. Put its output in the look's pattern. The coverage rows
describe which cells can contain visible pixels.

```bash
python scripts/regen/fracture_coverage.py <page.png> --rect <x> <y> <w> <h>
```

To use a baked `fracture` row, set the look's style to
`AuthoredPresentation` in `look_styles`. Use the intact frame's logical
canvas for the pieces and put the large pieces first. Frame trim sets the
size and pivot of each piece. The pieces use the same swept motion as
automatic cuts. If the row is absent, the renderer cuts the intact frame.

Publish the sheet and its quality variants with the sprite tools. In
`capture_scene`, use a room that loads the look. This example applies
the authored cuts to the mine seam.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features capture \
    --bin capture_scene -- science_mine_pocket 534,424 /tmp/stone.png \
    --fracture 60:mine_seam_wall:534,424,48,112:17:cuts --at-tick 60 --frames 24
```

The preview uses the room's effect handlers and leaves the breakable state
unchanged. Frame a clear part of the room to see the pieces on their own.

Use `--rigid-fracture` with a `physics_debris` capture build to inspect
rigid motion in `door_lock_lab_beyond`. This room uses only solid boxes
for collision. The `-` look uses neutral pieces. Remove `--rigid-fracture` for a
swept capture of the same preview.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game \
    --bin capture_scene -- door_lock_lab_beyond 236,155 /tmp/rigid.png \
    --rigid-fracture --fracture 62:-:230,140,80,70:181 --at-tick 69 --art-snapshot
```

## Runtime loading and packaging

Prefer semantic catalog references when available. For direct loads, use the
qualified scheme:

```rust
let image: Handle<Image> = asset_server.load("content://ambition_shared/sprites/foo.png");
let world: Handle<LdtkProject> = asset_server.load("game://worlds/foo.ldtk");
```

Register sources before the engine creates asset readers. Image quality is
presentation policy; physics and simulation must not depend on which texture
tier is available.

The package guard composes only the sources selected by the pack and library
manifests. It stores library assets under `__libraries/<id>/` so runtime
references remain stable. To inspect its interface:

```bash
python3 scripts/package/package_asset_guard.py compose --help
```

Check the newly added asset in its intended game or with a focused package or
content validation command. Broad integration suites are not the default for
an asset change; use them when the changed reference affects a shared loader
or packaging contract.
