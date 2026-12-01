# Asset preparation, device materialization and residency

**State:** OPEN — the lifecycle model and quality authority are established.
Current work is stage-specific observability, demand timing, pacing of expensive
completion, explicit residency ownership, and robust live-quality/readiness
semantics.

This page owns the **current asset lifecycle contract and open packets**.

## Asset replacement and result lifetime review

**Source review, 2026-11-29, `c903d99e8c2e`.** The existing owners cover
declaration, quality selection, preparation and retirement. Four consumer
handoffs remain incomplete. Source traces and small branch models support
these findings; this review ran no native renderer, transition, GPU or
performance test.

| Boundary | Remaining work | Owner |
| --- | --- | --- |
| Character table to selected rig | First step landed 2026-12-01: a cache miss for a still-rigged character keeps the owner. A pending new tier had replaced the table row while the root retained its old tier; the rig lookup then missed and could remove the old drawable. | [A6: retain the selected rig](#retain-the-selected-rig-while-a-replacement-tier-loads) |
| Live rooms to parallax images | First step landed 2026-12-01: layer handles name their request, and the host reload runs with several rooms. The shared renderer had supported several rooms while runtime family replacement required one, and warm theme/layer keys had not identified the quality request they answered. | [A6: converge each live room](#each-live-room-must-converge-its-parallax-representation) |
| Selected images to a retained readiness answer | Equal character counts can describe different image dependencies. Pending and completed art work can keep a previous manifest before commit. | [A7: selected dependencies](readiness-driven-room-transitions.md#readiness-follows-the-selected-presentation-dependencies) |
| Rig producer to held-item and gear answers | A root's placed part answers can outlive the separate producer. Existing readers can consume the old position and handles. | [PVS-2: withdraw retired answers](runtime-rigged-sprite-animation.md#withdraw-part-answers-when-their-producer-retires) |

### Keep request, resolution and selected use distinct

A requested quality tier, its resolved fallback and the representation a
consumer currently uses are different facts during replacement. Preparation
proves a named stage for a particular dependency set. Residency keeps that
representation alive for its actual users. A cache of the latest requested
rows cannot also stand for every consumer's selected realization.

Carry these facts through the existing family and consumer owners:

1. Semantic demand names the content and requested quality/source selection.
2. The family resolves concrete products, including a missing-variant fallback.
3. A consumer retains its selected realization while a candidate prepares.
4. Readiness covers the dependencies that consumer is about to select.
5. Replacement or retirement withdraws the prior drawable and its derived
   answers when they are no longer current.

The immediate reorganization is at those boundaries. The parallax family
owns tier replacement for all live rooms. The body binder owns selection of
its animator and parts together. The readiness contributor owns the validity
of its work answer. The rig producer owns withdrawal of its published part
answers. Use their current identities, relations and handles. Do not put all
families behind a new global revision, cache or transaction service.

**Progress to preserve:** character requested/resolved tiers and worn-form
convergence, demand-owned retirement, per-live-room parallax ownership,
App-local GPU readiness, expensive-stage pacing, prepared rig bindings and
the shared local sample are implemented. The A6 and PVS sections below
separate these receipts from the remaining work. Shared embedded package
bytes remain a separate open change; this review adds no package measurement.

## Package size: order of work

The Android APK measured on 2026-11-23 is about 2.8 GiB. Its ZIP entries
contain 1,435 MiB of PNGs, 917 MiB of audio, and a native library compressed
to 367 MiB. The extracted native library is 1,475 MiB. Installation needs
space for both the APK and the extracted library, plus staging space.

Use this sequence. These are planned changes, not completed work.

1. **Share embedded library bytes.** Six provider/host generated libraries
   each embed about 180 MiB of common data. The Android binary contains six
   complete copies of the largest prepared part table. Give the library one
   owner for these bytes; provider packs keep their own selected content and
   overrides. This can remove about 900 MiB before native compression. Measure
   the APK reduction separately. Do not add mutable global content authority.
2. **Share identical image payloads.** The package has 15,184 PNG paths but
   13,747 distinct byte contents. Identical copies account for about 66 MiB;
   about 52 MiB comes from two GNUton boss sheet names. Preserve logical names
   and immutable library selections while the publication store shares bytes.
3. **Check runtime products and dependency closure.** Whole-frame sheets use
   about 585 MiB. Identify their actual consumers before removing any. Keep
   editor/reference products under their proper roots, and package the full
   selected game's reachable content, including gates and alternate forms.
   Do not use a first-room sample or a new filename exclusion list.
4. **Measure shared part images across families.** Run a small atlas-sharing
   trial before changing publication. Keep each binding's pivot, draw order,
   and motion. Keep runtime load units bounded. Existing generation already
   shares identical part images within a target and keeps motion in the full
   tier; do not repeat that work.
5. **Evaluate device quality and codecs after the lossless work.** Audio is
   already about one third of the APK, so visual changes alone have a limit.
   Lower presentation quality must not change physics or available actors.
   The character texel-density rollout remains on hold.

For each step, record compressed package bytes, installed bytes, startup time,
resident memory, and texture memory. Exercise the installed asset reader and
check visual parity for lossless changes. Use the existing
[delivery plan](asset-library-editor-and-delivery.md) and
[part-first plan](part-first-publication.md) for their respective owners.

**2026-11-29 source reconciliation:** shared embedded bytes remain open.
`embed_libraries` still prepares metadata under each calling crate's `OUT_DIR`
and emits that pack's own `include_bytes!` entries. Runtime
`LibrarySnapshot::import_embedded` correctly reuses an already selected library
identity; that does not give the generated binary bytes one build owner.
The package figures above come from the **2026-11-23 baseline**. Reduction
estimates remain projections; this audit adds no package or savings
measurement. Implement the shared immutable byte owner while preserving
provider selection/overrides, then measure the installed reader and package
again.

Performance conclusions that span the whole frame belong in
[`performance-and-iteration.md`](performance-and-iteration.md).

## Goal

A visible asset should be requested early enough, prepared/materialized under one
quality authority, and resident when needed without turning asset readiness into
simulation authority.

The engine must distinguish:

```text
DECLARED / DEMANDED
    semantic content says an asset will be needed

CPU PREPARED
    source bytes/metadata are decoded and usable for materialization

DEVICE MATERIALIZED
    GPU/provider resources exist

RESIDENT USE
    the prepared/materialized representation is actually used by a visible
    presentation entity / first draw
```

Do not collapse these stages into one boolean called “loaded.”

## Authority contract

### Content declares demand

Content/domain systems identify semantic assets. Presentation/asset services
resolve those identities to concrete representations.

A room or character should not hand-write filesystem paths in every consumer.

The [demand ledger](../../../crates/ambition_asset_manager/src/image_stages.rs)
stamps a road label on each content-art demand. The `[image]` census reports
that label so a load can be traced to its caller. Examples include
`character-sheet`, `parallax`, and `gate-terminal`. Read current labels from
calls to `note_demand`, `load_sheet_image`, and `load_sprite_pages`.

Prop loading and rendering share `ambition_sprite_sheet::prop_sheets::PropSheets`.
A declared prop waits without a sprite until its sheet is available. Only an unknown
kind uses the diagnostic rectangle. Props have visibility before their sprite
arrives, so gate phases can hide them. The existing refresh system binds the finished
image on the same entity. Guard: `a_declared_prop_waits_for_its_sheet_then_binds_on_the_same_entity`.

Gate visual updates follow the room-visual spawner. The generic loading-zone
door is hidden before the first draw. The visible-app gate test checks this on
each frame, including the frame that creates the room visuals.

### Quality has one authority

Every quality-aware materialization road consumes the active shared quality
budget/tier selection.

FX-sheet loading resolves its quality variant through the same tier authority.

A deliberately full-resolution narrow loader may opt out only with that policy
stated at the call site.

### Quality transitions are swaps

Changing quality requests a replacement representation and retires the old one
when the replacement is ready. It is not a “demote the existing asset in place”
operation.

Avoid transient states where a body loses its only usable representation while a
new tier is still materializing.

### Demand, readiness and simulation are separate

Simulation must not become dependent on whether a texture/material finished
preparing on this machine.

Readiness may gate visible presentation or a transition whose contract explicitly
requires presentation readiness. It must not change deterministic gameplay
outcome.

### Residency has an owner

A cache/resident asset remains because some declared owner/budget keeps it. “It
happened to be loaded earlier” is not a residency policy.

When eviction becomes necessary, the policy must name:

- owner/scope;
- budget/pressure signal;
- re-demand behavior;
- minimum representation/readability requirements.

### Products are laid out by what they are (Q82, Q83)

Rulings 2026-10-04 ([`../maintainer-decisions.md`](../maintainer-decisions.md)):
the directory and product layout says what an asset is (source/editor
artifact, runtime product, quality tier, generated intermediate), so a
packager works over meaningful roots instead of a long exclusion list. An
editor-only product that the runtime never consumes is not packaged or
resident, and it does not live where it can be taken for a shipping product.
Requesting one runtime product does not admit hundreds of MB of unrelated
products unless they are one runtime unit; this is a dependency/residency
rule, not a "one consumer" rule. A large shared SOURCE pack may stay; the
runtime boundary is what splits.

**Measured 2026-10-04 (queue row ASSET-PRODUCT-LAYOUT).**

- **Library root layout is complete (`8e1719cab`).** The shared library has
  named source, runtime, review, and quality roots. Selected runtime members
  define package inputs. See the [migration receipt](external-art-library-migration.md).
  The remaining residency measures below need a new baseline.
- Source and runtime products now have separate roots. The player tileset
  `sprite_player_robot_v3` (used only by the `PlayerStart` entity's editor
  tile) was the player's full-resolution runtime sheet, decoded by
  `bevy_ecs_ldtk` at boot; since 2026-11-20 every world points it at the
  robot's 2048x640 portrait page instead ([Q180](../maintainer-decisions.md)
  option (a)). An editor product under an editor root is still the cleaner
  home for editor-only tiles. Mary-O's
  `ldtk_editor_art_mary_o.png` feeds auto-layers and may draw at runtime
  (unverified); classify it before you move it.
- The ultrapack (`sprite_packs/`, 449 MB over four tiers, 183 targets) has one
  reader (`intro_cart`, `packed: true` in Ambition's `data/prop_sheets.ron`), and
  `scripts/measure/measure_pack_reachability.py` finds 444 MB (98.8%) unreachable.
  The runtime already loads only the pages a target's frames use
  (`load_sprite_pages`, `used_pages`); it is the PACKAGE that carries all of
  it, because the game selects the whole library. Split the runtime product by
  runtime unit (pages per target or target group), not the source pack.
  **Built 2026-10-15:** the runtime unit is a pack-plan group. The plan
  names the groups a runtime reader loads (`runtime_groups: [intro]` in the
  renderer's `data/pack_plan.yaml`). Each tier packs only those groups into
  `sprite_packs/<tier>/` (`--runtime-only`). A group packs onto pages of its
  own, so these are the pages the whole pack gave it: on the published
  sheets the full tier's page and catalog are byte-identical to the ones the
  earlier road cut out of a whole pack, and the full tier packs in 1.1 s
  (the whole pack was 126 s). The shipped packs went from 695 MB to 1.8 MB,
  and the reachability measure finds every shipped page reachable.
  Witnesses:
  `test_the_runtime_groups_packed_alone_are_their_pages_in_the_whole_pack`
  (renderer; poison: the stems ignored), and the publish's pack
  postcondition, which refuses a tier that packs a target of no runtime
  group or leaves out a runtime-group target with a published sheet.

**Tier-root audit (2026-11-20).** The library's tier ROOTS are named
(`library.json` `asset_roots`: `generated/runtime/{full,half,quarter,potato}`),
but the LOGICAL paths a publication records, and every reader, still name a
tier by a suffixed sibling of `sprites/` (`sprites_0_5x/`, `sprites_0_25x/`,
`sprites_potato/`) and of `backgrounds/parallax_layers/`. The full tier is the
bare `sprites/`. Only `sprite_packs/{full,half,quarter,potato}/` has the ruled
shape. The packager therefore still drops the reduced tiers by a path pattern
(`TIER_DIRECTORY` in `scripts/package/package_single_exe.py`), which is the
exclusion list Q82 retires.

The definition sites that must move together (58 files carry the suffixes; the
rest are tests and measures that read through these):

- Renderer (submodule): `publication_store.py` (`TIERS`), `products.py`
  (`TIERS`), `quality.py`, `publication.py`, `scenery_publication.py`,
  `content_library.py`, `provenance.py`, `design_history/census.py`.
- Runtime: `ambition_sprite_sheet` `sprite_tree.rs` (`TIERS`), `boss.rs`,
  `portrait.rs` (`tier_dir_of`), `lib.rs`, `character/mod.rs`,
  `character/sheets/mod.rs`, `sprite_packs.rs`; `ambition_asset_manager`
  `platformer_assets/mod.rs` (`scaled_logical_asset_path`),
  `art_publication.rs`, `asset_publish/{mod,manifest}.rs`;
  `ambition_platformer2d_assets` `platformer_assets/mod.rs`,
  `character_sprites/assets.rs`; `ambition_persistence` video `quality.rs`;
  `ambition_content` `presentation/dialog.rs`.
- Data: `game/ambition_content_library/authored/catalog.json` (34 tier ids),
  `library.json`.
- Scripts: `scripts/regen/generate_library_content.py`,
  `scripts/checks/check_quality_variants_are_fresh.py`,
  `scripts/content_status.py`, `scripts/maintenance/sweep_runtime_diagnostics.py`,
  the packager.

The move is one change across all of these AND the accepted publication: the
store's logical keys (`sprites/x.png` → `sprites/full/x.png`, and so on) change
with the readers, or the game draws nothing. A reader that accepts both
spellings would be a second system, so there is no staged road. Moving the
publication is a core-art publish, which this VM does not run (2026-11-11), so
the move waits for a machine that does.

### Quality is a presentation policy (Q84)

Ruling Q84 (2026-10-04): portraits take part in quality scaling like other
presentation assets. Each quality level provides the cheapest product that
still does the semantic UI job acceptably. That is a different bar from Q69,
which lets a potato sprite be humorously small: a portrait's job is to be read
in a dialogue box, so its reduced tiers are sized from its draw size
(`DialogLayoutProfile`, `game/ambition_content/src/presentation/dialog.rs`:
56×62, 82×94 or 104×120 px), not from the 1/16 sprite rule.

Built 2026-10-12. `scripts/regen/generate_visual_quality_variants.py` publishes each
tier of a portrait sheet as its own product: each frame cell resized on its
own, at the tier's factor floored so a frame covers the largest box
(`PORTRAIT_BOX_PX`, 104×120; a test holds it to the layout profiles), with a
manifest in the tier's rects. A 256×320 frame is 128×160 at `0_5x` and 104×130
at `0_25x` and `potato` (it was 16×20 at `potato`, a whole-image resize with no
manifest). The selected sprite generation retains the tier manifests, and
`baked_portrait_registry` reads that generation. A tier manifest is not a second
claim on its target. The dialogue draws the tier that the sprite budget loads
(`PortraitSheetRegistry::tier_portrait`, `effective_scale()`), and the full
product when a tier published none, as a character sheet does. Witnesses:
`each_quality_tier_draws_the_portrait_it_published` (ambition_content),
`the_portrait_manifests_of_each_tier_are_in_the_tree` (ambition_sprite_sheet),
`scripts/tests/test_portrait_tiers_fill_the_dialogue_box.py`. The
full-resolution-only patch is deleted. A quality change rebuilds an open
dialogue, as a font change does.

The broader rule: a quality mode may in time choose a cheaper implementation
of any presentation-only system (textures, particles, animation detail,
decorative populations, lighting, post-processing), not only a smaller
texture. Simulation and deterministic gameplay must not depend on the
highest-fidelity presentation; a test that passes at `Full` and fails at
`Potato` on a gameplay fact is a defect in the gameplay side. This is a design
constraint, not a plan to build each of those now.

## Current measured conclusions

These are the conclusions still used for architecture decisions.

### Global quality tiers are the current policy

There is no room-level sprite tier cap. Do not reintroduce one through a local
loader or materialization shortcut.

### Oversampling/weak-tier cost is real

Authored high-resolution art can be significantly larger than the presentation
requires on weak targets. The correct response is quality-tier selection and
materialization policy, not arbitrary runtime rescaling disconnected from the
asset catalog.

### The visible hitch is not equivalent to “texture bytes are not ready”

Measurements separated asset readiness from visible-entity/materialization
latency. A body can be known to simulation while its presentation entity has not
yet appeared.

Instrumentation therefore needs to report all lifecycle stages rather than
blaming every placeholder/hitch on I/O.

### One-body/one-path claiming and asset preparation are different problems

A placeholder that persists because the body has no claimed visual entity is not
fixed by changing texture tier or preloading more bytes. Preserve ownership
instrumentation alongside asset timing.

### Live quality changes must preserve a usable representation

The established quality-transition contract is replacement/swap. Keep current
art visible until the requested representation is ready unless a product policy
explicitly chooses a lower fallback.

## Current work

### A1 — stage-specific observability

For a named asset/body, make it possible to answer when each stage occurred:

```text
demanded
CPU prepared
materialization requested
materialized
presentation entity claimed/created
first resident use / first draw
```

Requirements:

- stable semantic asset/body identity in the trace;
- current requested/resolved tier;
- no inference from “asset server says loaded” to “drawable exists”;
- capture/report tooling should print missing stages rather than substituting a
  later timestamp.

Acceptance: a visible hitch can be assigned to one stage without reading source
and guessing.

### A2 — demand before first visible use

Identify assets whose first semantic demand occurs too close to first visible
use.

Move demand earlier only at a domain boundary that already knows the asset will
be needed. Do not preload the whole game to hide one transition.

Acceptance:

- demand lead time is measurable;
- no new game/session loads unrelated rooms/characters;
- headless simulation can omit visual materialization.

### A3 — pace expensive completion, not declarations

If a burst is caused by materialization/device work, pace or budget that stage.
Do not delay cheap semantic declarations simply to spread a later expensive
stage.

Any pacing policy must preserve deterministic gameplay and define what happens
when first visible use arrives before the preferred budget slot.

### A4 — define residency scopes and budgets

Before adding eviction, inventory the real owners:

- boot/core shared assets;
- current session/room;
- character/roster assets;
- short-lived VFX;
- optional provider assets.

For each scope, decide what may remain resident across room/session transitions
and under what pressure it is evicted.

Do not implement a generic LRU before these scopes are known.

### A5 — eliminate accidental re-preparation/reload

A second request for the same semantic asset/tier should join/reuse the existing
preparation whenever its lifetime allows.

Instrument and poison:

- duplicate demand from two consumers;
- room leave/re-enter;
- character reappearance;
- quality swap away and back;
- session reset.

The acceptance question is whether repeated expensive preparation was required
by lifetime/policy, not whether the same path string appeared twice.

### A6 — live quality switching

A quality change must:

1. update the requested quality authority;
2. demand replacement variants where applicable;
3. keep the current usable representation until replacement is ready;
4. atomically switch presentation to the new representation;
5. retire old residency according to policy;
6. avoid simulation changes.

Include prop, FX, and character sheets in the same acceptance surface.
**Progress reconciled 2026-11-29:**
[`load_prop_sheet_for_target`](../../../crates/ambition_platformer2d_assets/src/character_sprites/assets.rs)
now accepts quality, selects a reduced record and retains requested/resolved
tiers. The earlier always-Full loader diagnosis is retired. The
[prop demand owner](../../../crates/ambition_platformer2d/src/game_assets/sheets.rs)
still accepts any resident non-fracture source in `prop_sheet_ready`, and
the ordinary non-packed road passes a quality budget only for fracture art.
Complete demand and binding convergence through the existing prop owner.
Keep the original Eureka Gate Court Ultra-to-Potato gate-atlas case as native
acceptance; this review did not rerun it. Scaled loader support alone does
not close live prop replacement.

#### Retain the selected rig while a replacement tier loads

*First step landed 2026-12-01.* `bind_rigged_presentations` no longer reads
a miss in its latest-table cache as a retirement. When the root's bound tier
has no row, the root's current owner is the same character, and that
character still has rigged pages at some tier, the binder keeps the owner.
That case is a replacement tier still loading. The root binder moves the
bound stamp when the replacement is admitted, and the existing
pending/ready branch then swaps once. Baked-only art, another character and
a retired root still drop the parts.

A temporary unit probe (not kept) followed
`a_tier_change_keeps_the_old_parts_until_the_new_pages_are_ready` without
hand-moving `BoundSpriteQuality`. It published the raider's quarter tier
with pending pages and left the root bound at Full. With the check switched
off, the first update removed the old owner and left no presentation. With
it on, the old owner and its visible parts stayed through five pending
updates, and setting the stamp after the pages arrived swapped once to the
quarter owner.

Still open:
- The native acceptance with a real parts-only realization in the installed
  root/rig order, and GPU preparation separated from image loading.
- A superseding request with a late completion.

Run with this change (2026-12-01): `ambition_render` lib 553 passed, 1
failed, 1 ignored. The failure is inherited:
`an_oversized_frame_draws_its_parts_under_composition_demand` panics at its
first line, because `RiggedSpriteAsset::baked("falls_cascade")` finds no
published part rig: this machine's local publication store holds the
2026-11-19 `falls_cascade` bundle (`322d0dfae0df`), which has no part
table. It is not a code or origin change, and the binder is not reached. A
`./scripts/regen/sprites.sh --target falls_cascade --force` is the likely
repair. It was not run: the sprite-renderer checkout is behind its pin, and
a publish must not overlap readers of the store.
The app filters `quality rigged mary_o parts tier wear` gave 29 passed and 2
ignored. Not run: the full app suite.

**Open, reviewed at `c903d99e8c2e`, 2026-11-29.** A character table can
contain the requested replacement before a body is ready to draw it. The
root and rig binders must retain the same selected realization during that
window. This review traced source and ran a small branch model; it did not
run a native renderer or observe a blank frame.

The [materializer](../../../crates/ambition_platformer2d_assets/src/character_sprites/assets.rs)
publishes the new tier's handles into the character table while its images
load. The [root binders](../../../crates/ambition_render/src/rendering/actors/mod.rs)
correctly keep their old animator and `BoundSpriteQuality` until
`realization_is_ready` accepts all required images through `AssetServer` and
`Assets<Image>`. That existing check is not an `AppGpuPreparedImages` or
device-ready receipt. However, the
[rig binder](../../../crates/ambition_render/src/rendering/actors/rigged.rs)
clears its `(tier, target)` cache when `GameAssets` changes and fills it
from the latest table. It then looks up the root's old tier. That row is
gone, so `wanted` is `None`; the pending-pages branch requires
`wanted.is_some()` and cannot keep the old owner. The binder queues removal
of the old rig and selects the old animator's baked fallback.

For a [parts-only character](mary-o-part-realization.md), the fallback is
`NO_BAKED_IMAGE`. The new representation is pending and the old parts can
be removed without a drawable replacement. This is a composed consumer
gap in the existing swap contract. The
[production schedule](../../../crates/ambition_render/src/rendering/mod.rs)
orders rig binding after both actor upgrade and player quality refresh;
those earlier readers deliberately leave the old stamp unchanged.

The existing
[`a_tier_change_keeps_the_old_parts_until_the_new_pages_are_ready`](../../../crates/ambition_render/src/rendering/actors/rigged/tests.rs)
manually sets `BoundSpriteQuality.scale` to the new tier before its pending
loop. That proves retention when the new cache row is selected, but bypasses
the actual root-binder handoff. Preserve its covered branch. The
[visible quality tests](../../../game/ambition_app/tests/quality_change_keeps_each_character.rs)
also retain identity and eventual round-trip residency; their settled-state
checks do not establish uninterrupted drawing during the wait.

**Owner and removal.** The renderer must select one physical realization
for the root and its parts. Use the existing bound realization identity and
the current readiness decision. Keep the complete old drawable until the
replacement is admitted, then change the root's animator, pages, rig owner
and bound stamp coherently. Remove the interpretation of absence from the
latest tier cache as sufficient authority to withdraw the selected rig.
The cache may accelerate lookup; it does not own this lifetime decision.

Do not keep every old rig on every miss. A real change to baked-only art,
another character or a retired occurrence must still remove obsolete parts.
If a newer quality request replaces a pending candidate, its late completion
must not select the superseded candidate. Reuse the current requested and
bound realization facts; add no global history of every past tier.

**Native acceptance.** Use a real parts-only realization and the installed
root/rig binder order. Hold at least one required replacement page pending.
Do not hand-edit the root's bound tier. On every pending update, require the
old stamp and owner to remain and the body to retain visible part slots or
a valid composed image. `NO_BAKED_IMAGE` with no drawable parts is failure.
When the last required page arrives, require one coherent change on the
same body. A claim of uninterrupted visible drawing must observe the actual
drawable; separate delayed image loading from delayed GPU preparation in
that witness. Old pages may remain only while an actual consumer owns them.

Include a second request that supersedes the pending tier and a late
completion of that older request. Retain a same-tier source-generation
control: for this specific lookup, its new row remains under the old tier
and the existing pending branch can keep the owner. Also retain an already
ready replacement, an unchanged frame, and a genuine switch to baked-only
art or a different character. Reuse the direct/composed drawing and
settled-residency fixtures; this adds no alternate-rate or device matrix.

**Cost boundary.** Keep current-realization reuse, asynchronous loading,
the shared quality authority, requested-versus-resolved tier semantics,
and expensive-stage upload pacing. Retain the old representation only
while selected or used by another real consumer. Do not restore a load-start
ration, copy the whole roster, or rebuild every body's rig each frame.
This plan makes no frame-time improvement claim.

#### Each live room must converge its parallax representation

*First step landed 2026-12-01.*
- `ParallaxLayerSet` keeps, beside each handle, the background request it
  was loaded for: the tier's asset suffix and the scaled-variant preference.
  `ensure_theme_loaded` loads a layer again for a new request, and
  `has_drawn_layers` counts only handles for the current request. A layer
  the new request does not draw drops its stale handle, so Potato's flat
  backdrop no longer leaves the Full stack owned by the set.
- The shared renderer's per-live-room `ensure_active_room_parallax_theme`
  already asks this for every live room each frame, so each room now reloads
  its theme for a new request.
- `reload_visual_quality_assets_on_scale_change` takes `LiveRoomSpecs`
  instead of `SoleLiveRoomSpec`. The `Single` had skipped the whole reload
  of the other families while two rooms were live. It names the first live
  room's metadata for the rebuild, and the renderer loads the rest.

A temporary unit probe (not kept), with the packaged fixture catalog:
- the hub's High layers did not count as resident for Low or Potato;
- a Potato ensure added the flat layer and dropped the four stack layers
  (5 handles to 1);
- a second Potato ensure added nothing.

No control run: the replaced check was key presence alone.

Still open:
- Keeping the old backdrop drawn until the replacement is ready.
- The native two-room switch with selected image identities, and release
  after the last owner.

Checked 2026-12-01: `ambition_sprite_sheet` lib 162 passed / 2 ignored;
`ambition_render` lib 553 passed / 1 failed (the inherited
`an_oversized_frame_draws_its_parts_under_composition_demand` red named
above) / 1 ignored; `ambition_app` filters `parallax quality theme backdrop
two_players` 77 passed / 1 ignored. A medium-budget `capture_scene` of
`central_hub_complex` draws the hub backdrop from `parallax_layers_0_5x/`;
the first image census holds 10 parallax images both with this change and
with the previous set (control capture), so keying handles by request did
not add a startup reload. `capture_scene` cannot change quality mid-run, so
the live-change reload is covered by the unit lane only.

**Source audit, 2026-11-29 (`c903d99e8c2e`; native acceptance still open).**
Two players viewing two live rooms already have room-owned parallax panels;
the quality-dependent image owner has not completed that migration. The
host's `reload_visual_quality_assets_on_scale_change` replaces non-character
`GameAssets` families, but requires `SoleLiveRoomSpec`. Its `Single` parameter
prevents it from running while two room roots are live. The shared renderer
does iterate every live room, but `ParallaxLayerSet` keys images by
`(theme, layer)` alone. Both its warm-residency check and its insertion guard
accept a previous tier's handle as satisfying the new request.

Consequently a warm Full → Half change with two rooms live can rebuild their
panels from the same Full images. A Full → Potato change can load the Flat
images while the old Full stack stays strongly owned by the same theme's
layer set. This is a source-derived counterexample, not a fresh texture-memory
measurement. The existing one-room host reload is the working control.

Own replacement at the parallax asset-family boundary used by every live
room. Record which quality/source request a retained representation answers,
separately from the actual fallback images it resolved. A cached theme is
not sufficient evidence that the current request is satisfied. Keep the old
drawable representation until the replacement meets the required readiness,
publish the replacement, and release superseded handles according to the
existing owners. Apply the same identity to an empty/no-art result if it is
cached. Do not make this depend on picking one representative room or
rebuilding all of `GameAssets`.

Preserve the landed residency policy: `retire_departed_parallax_themes`
already keeps **every** live room's themes, alternates and door skins plus
one-hop neighbors, and runs only when the live room set or definitions
change. The native `a_theme_the_player_walked_away_from_leaves_assets_image`
guard asks whether images actually leave `Assets<Image>`, rather than merely
checking map removal. Character residency also already distinguishes
requested from resolved tier, retires unowned declared realizations, and
re-demands worn forms/skins under the active quality authority. Extend these
contracts; do not replace them with generic eviction or a new numeric budget.

**Native acceptance:** initialize the host's scale tracker in a one-room
visible composition, admit a second room of a different theme, warm both
Full representations, and switch to Half while keeping the room set fixed.
Assert each room's selected image paths/identities change,
including both local views; a layer-count assertion alone is insufficient.
Delay replacements and check the old backdrop remains usable. Exercise
Full → Potato → Half, missing reduced variants, two views sharing a theme,
and return to one live room. Verify obsolete image release after the last
owner lets go and retain the current room/neighbor retirement and re-demand
guards. An unchanged request must not mutate `GameAssets`, respawn all panels,
or re-request images each frame. No rendering work belongs in a headless
composition, and no quality swap may alter simulation.

**Source owners:**
[`setup_systems.rs`](../../../game/ambition_app/src/app/setup_systems.rs)
(`reload_visual_quality_assets_on_scale_change`),
[`ParallaxLayerSet`](../../../crates/ambition_sprite_sheet/src/game_assets/mod.rs),
the [shared parallax renderer](../../../crates/ambition_render/src/rendering/parallax.rs),
and [theme retirement](../../../crates/ambition_platformer2d/src/world_flow/parallax_residency.rs).

#### Adaptive quality

Keep the saved profile as the user's request. An optional Auto mode can use
the device default as its initial budget and adjust the effective budget from
measured render time. Exclude loading, pause, and time spent waiting for the
frame cap from the sample. Use the same `ResolvedVisualQuality` for manual
and Auto requests. Show the requested mode and effective budget in the
developer tools.

Change inexpensive render work first, such as effect detail. Require sustained
pressure before reducing asset tiers, and leave more time before increasing
quality. Use the same replacement path for manual and automatic requests.
Asset owners prepare the replacement, keep the current version drawable, and
discard obsolete requests. Apply a camera stack's raster changes together.
Keep window DPI and UI size independent of the adaptive render budget.

First verify repeated Ultra–Potato changes in 2D and 2.5D with the pause menu
open and after it closes. Record camera sample counts and peak texture memory
during each change. Include a run on the GPU that reported the failure.

### A7 — explicit readiness semantics

Every transition that waits on assets should state **which stage** it needs.
Examples:

- semantic simulation may need only catalog declaration;
- visible spawn may require a drawable-ready representation;
- screenshot/capture acceptance may require first draw;
- gameplay must not wait for GPU materialization unless the product contract
  explicitly makes visible readiness part of the transition.

Replace generic “assets ready” predicates when their callers require different
stages.

The [selected-dependency review](readiness-driven-room-transitions.md#readiness-follows-the-selected-presentation-dependencies)
adds the missing lifetime rule: a retained answer must still cover the
representation selected before authorization. Replace the character-count-only
refresh and completed-answer reuse when relevant dependencies change. Keep
the same work item, App-local device readiness and mechanical construction.

## Instrumentation expectations

Asset tooling should prefer generated/current facts over copied tables.

A useful report includes:

- semantic asset identity;
- source/variant selected;
- requested and resolved quality tier;
- stage timestamps/durations;
- bytes/pixels when relevant;
- owner/scope;
- current resident/use state.

Historical hall/tier tables are evidence, not live policy. Re-run the instrument
when a current number is needed.

## Explicit non-goals

- no room-level quality cap;
- no “preload everything” solution;
- no simulation dependency on GPU readiness;
- no generic eviction cache before residency ownership is defined;
- no second quality selector inside an individual loader;
- no treating every missing visual as an asset-I/O problem.

## Acceptance

The current architecture slice is complete when:

1. all important presentation asset roads use one quality authority;
2. demand/preparation/materialization/first-use are separately observable;
3. first-visible-use hitches have a named stage and owner;
4. expensive bursts are paced at the expensive stage;
5. residency ownership/budgets are explicit enough to support eviction if
   needed;
6. duplicate demand does not cause accidental duplicate expensive preparation;
7. live quality switching is replacement/swap and covers character + FX roads;
8. transitions wait on the readiness stage they actually require.

Potato stays at 1/16 linear scale for every sprite family (Q69 in
[`maintainer-decisions.md`](../maintainer-decisions.md)). The four
swing-fighter targets in `tools/ambition_sprite2d_renderer` (performer,
director, medic, officer) refuse a quality scale their sheet render cannot
honour, instead of writing a full-resolution sheet into a reduced tier
(renderer `84f5039`, 2026-11-28, validated with a refused 0.25 render and two
full renders). Their tiers come from the full sheet (`build_sheet_variant`).
It is a validation aid, not a quality policy.

## Prepared simulation content versus presentation residency

[A6/A8/A9](actor-monolith-work-frontier.md) rely on a hard separation: validated
mechanical content, immutable prepared definitions and device-ready presentation
resources have different readiness and lifetime rules. A visual tier swap must
not change body size, hurtboxes, authored occurrence identity or the active
technique program. Geometry validation must work in a render-absent profile.

Publish a complete accepted prepared revision to simulation. Do not let one actor
combine a new flow/geometry definition with a prior revision's references merely
because one asset completed loading first. Stronger hot-reload guarantees need
revision-pinning and failure fixtures, not a broad mutable content service.

No hard residency budget in pre-alpha (Q94, ruled 2026-10-19): a number waits
for hardware targets and representative content. Preparation may produce an
accurate byte estimate and eviction policy without a budget. Distinguish source bytes, decoded CPU data, device residency and active
simulation definitions in measurements; dependency count is none of these.
