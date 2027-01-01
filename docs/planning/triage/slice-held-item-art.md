# Web selection can omit the picture of a starting item

**P2 · Static review at `f2b3c809fe`** (2027-01-01)

Select a room with no other source of a Gun-Sword. Add `("gunsword", 1)` to `starting_items`. The bag receives the item, but the web selection can remove its held picture from the manifest. Both current demo files start with `swordstance`. This example uses a custom selection.

## Cause

The report adds the inventory id `gunsword` to `input.items`. The item catalog maps it to the held id `gun_sword`. The report compares its keys directly with the held art table. The content build copies the same keys into `Distribution.items`. `held_visuals::entries` then drops the `gun_sword` entry even if another asset kept the image file. A desktop build without `AMBITION_SLICE_INPUTS` skips that filter.

## Correction and check

Resolve inventory ids through the item catalog before selecting the held art. Keep direct held ids from ground placements and characters. Inspect the report and the resulting manifest for `gun_sword` and its PNG. Compare with `bomb`, whose two ids match.

**Owner** — [Small Ambition demos](../../recipes/web-build.md)

**Trigger to promote** — When a demo adds a held item to its starting bag.

## Evidence from the repository root

```bash
rg -n 'starting_items|input.items|lowered_held_item_art' game/ambition_content_check/src/inputs.rs
rg -n 'report\["items"\]|entries.retain|starting_items' game/ambition_content/{build.rs,src/start_profile.rs,src/items/held_visuals.rs}
rg -n 'gunsword|gun_sword' game/ambition_content/assets/data/{items,held_item_art}.ron
```
