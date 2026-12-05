# Asset preparation, device materialization and residency

**State:** OPEN — the lifecycle model and quality authority are established.
Current work is stage-specific observability, demand timing, pacing of expensive
completion, explicit residency ownership, and robust live-quality/readiness
semantics.

This page owns the **current asset lifecycle contract and open packets**.

## Asset replacement and result lifetime review

**Source review, 2026-11-29, `c903d99e8c2e`.** The existing owners cover
declaration, quality selection, preparation and retirement. The review found
four incomplete consumer handoffs through source inspection. The table
records the current state of each handoff.

| Boundary | Current state | Owner |
| --- | --- | --- |
| Character table to selected rig | Landed 2026-12-02. The binders use the root's selected layout and wait for App-local GPU preparation before the handoff. | [A6: retain the selected rig](#retain-the-selected-rig-while-a-replacement-tier-loads) |
| Live rooms to parallax images | Landed 2026-12-02. Each live room keeps its selected backdrop until the new request has drawable pages. The local views and portal copies use that room's selection. | [A6: converge each live room](#each-live-room-selects-a-drawable-backdrop) |
| Selected images to a retained readiness answer | Equal character counts can describe different image dependencies. Pending and completed art work can keep a previous manifest before commit. | [A7: selected dependencies](readiness-driven-room-transitions.md#readiness-follows-the-selected-presentation-dependencies) |
| Rig producer to held-item and gear answers | Direct producer removal also withdraws placed part answers. Reader leases stay on the root. | [PVS-2: withdraw retired answers](runtime-rigged-sprite-animation.md#withdraw-part-answers-when-their-producer-retires) |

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
the shared local sample are implemented. See the A6 and PVS sections below
for the work that remains.

## Package size: order of work

The Android APK measured on 2026-11-23 is about 2.8 GiB. Its ZIP entries
contain 1,435 MiB of PNGs, 917 MiB of audio, and a native library compressed
to 367 MiB. The extracted native library is 1,475 MiB. Installation needs
space for both the APK and the extracted library, plus staging space.

Use this sequence.

1. **Share embedded library bytes.** The November Android binary contained
   six copies of the common library. The shared content library crate now
   prepares the bytes once. A pack links that owner when it declares the
   same manifest. The native and served views retain their asset paths and
   use the same metadata bytes. Other manifest selections and overrides stay
   with their pack. Five matching PNGs went from six copies each to one.
   The Android native library went from 1,475 MiB to 610 MiB extracted and
   from 367 MiB to 158 MiB compressed. The full APK grew by 434 MiB with
   the newer asset selection. The installed reader test and APK audit pass.
   Device checks remain open.
   [December package measurements](../../../dev/ambition_dev_measurements/summaries/2026-12-02-shared-embedded-content.md)
2. **Share identical image payloads.** Bundle members and installed entries
   now share published PNG bytes by SHA-256. Logical names, bundle addresses,
   and lineage stay intact. The December 2 comparison kept the same asset
   selection and verified every asset. It saved 67.0 MiB in the asset tree and
   68.7 MiB in the APK. One matching pair spans a game file and a library
   member. Device checks remain open.
   [PNG sharing measurements](../../../dev/ambition_dev_measurements/summaries/2026-12-02-published-png-sharing.md)
3. **Check runtime products and dependency closure.** Whole-frame sheets use
   about 585 MiB. Identify their actual consumers before removing any. Keep
   editor/reference products under their proper roots, and package the full
   selected game's reachable content, including gates and alternate forms.
   Do not use a first-room sample or a new filename exclusion list.
   The GNUton comparison layers moved to review and saved 118.2 MiB in
   matched Android staging. The retained sheets keep their exact bytes.
   [GNUton comparison sheet measurements](../../../dev/ambition_dev_measurements/summaries/2026-12-02-gnu-ton-review-sheets.md)
4. **Measure shared part images on hardware.** The
   [two-form trial](../../../dev/ambition_dev_measurements/summaries/2026-12-02-western-sprites-and-authoring.md#shared-pages-for-the-two-forms)
   found savings at Full of 7.21 MiB for the Train Robber forms and 2.81 MiB
   for the Mechanical Bull forms. Each pair now publishes one shared page
   and a private page for each form. Measure installed package size, one-form
   entry and transform frame cost on hardware. Keep each binding's pivot,
   draw order, and motion. Keep runtime load units bounded.
5. **Evaluate device quality and codecs after the lossless work.** Audio is
   already about one third of the APK, so visual changes alone have a limit.
   Lower presentation quality must not change physics or available actors.
   The character texel-density rollout remains on hold.

For each step, record compressed package bytes, installed bytes, startup time,
resident memory, and texture memory. Exercise the installed asset reader and
check visual parity for lossless changes. Use the existing
[delivery plan](asset-library-editor-and-delivery.md) and
[part-first plan](part-first-publication.md) for their respective owners.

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
  option (a)). The portrait page remains a runtime product. Mary-O converts
  its world to room data and draws its terrain through the game's terrain
  renderer. Its LDtk auto-layer preview atlas now lives under
  `game/ambition_demo_mary_o/authoring/editor_art/`.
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
shape. As of 2026-12-05, the standalone packager selects full quality from the
accepted publication and the declared loose roots before it hashes the files.
It finds the reachable pack pages by their library-scoped logical names.
The accepted library produced 14,007 standalone full-quality sources.
The selection kept both reachable full-quality pack pages.
The runtime logical path change remains open.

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

Change the readers, producers, and accepted publication together for each asset
family. The sprite sheet move still needs those changes. The selected sprites
will use `sprites/{full,half,quarter,potato}/`.

**Publication trial (2026-12-05).** The selected store had 33,759 tier keys
with distinct destinations. The members were present across 4,062 bundles.
An isolated store accepted the GNU-ton apple and three reduced tiers of the
hub sky at the proposed keys. The audit matched the digests and tiers of all
17 runtime members.

**Parallax cutover (2026-12-05).** The producers, catalog, launcher, room readers
and editor use `backgrounds/parallax_layers/{full,half,quarter,potato}/`.
The migration selected 822 runtime members at each tier with their digests
preserved. An existing generated library can move its accepted files with
`python3 scripts/regen/migrate_art_tier_paths.py parallax --apply`. A fresh
publication uses those paths directly. The migration keeps the original
generation evidence so that the producer can still report stale art.

**Sprite publication trial (2026-12-05).** An isolated store moved 30,471
runtime members to named tiers and checked the digests of every member in
the selection. The four atlas bundles kept their catalogs and pages and
rebound all 16 selected parent references. Package selection found 10,632
full-tier members and the full atlas for a full-only bundle. The all-tier
selection found all moved members and all four atlases.

The LDtk cutover uses `tileset rebind` for the PlayerStart portrait page and
Fantasy's painted lab tileset. The trial checked 23 world files and preserved
every JSON value apart from 24 tileset paths and four cached layer paths. Apply
those paths when the runtime selects the named sprite tiers.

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

The [prop demand owner](../../../crates/ambition_platformer2d/src/game_assets/sheets.rs)
requests the active tier for ordinary sheets. It keeps the current sheet
until the replacement pages load and the render world prepares them.
The native test `eureka_gate_keeps_drawable_pages_during_a_quality_change`
checks the ring and glyphs during both directions of an Ultra and Potato
switch. The old pages retire. The selected ring atlas occupies 154 MiB at
Ultra and 0.70 MiB at Potato.

The [Eureka gate measurements](../../../dev/ambition_dev_measurements/summaries/2026-12-02-eureka-gate-atlas.md)
compare the baked ring with a direct-part atlas in a live gate. They also
record the size of an exact frame-region copy layout. Use the direct-part
candidate for the hardware test. Measure copy and synchronization time and
concurrent output count if a region copy path is considered.

#### Retain the selected rig while a replacement tier loads

Landed 2026-12-02 in `ca8922d3a`. The player and actor binders wait for each required
image to load and, in a rendering App, for its App-local GPU preparation
stamp. The part binder follows the layout in the root's bound stamp.
The previous rig stays drawable during a replacement request. A retired
sheet or an admitted change to baked art withdraws the previous rig.

`a_parts_only_player_waits_for_gpu_upload_and_skips_a_superseded_tier`
holds GPU upload while the Full robot atlas decodes. The player
keeps its Potato rig, then selects Half when Medium supersedes Ultra.
The late Full upload never binds. Both old and superseded pages retire.
`a_rig_follows_the_roots_selected_layout_at_the_same_tier` checks replacement
layouts at one tier, including a switch to baked art. Keep the root and
part binders on one realization. Keep readiness App-local.

#### Retain effect sheets until their replacements are ready

Landed 2026-12-02 in `aac822bfd`. The effect sheet owner keeps the selected
atlas during a quality change or a sheet reload. It publishes the replacement
after decode and App-local GPU preparation. The host's room art reload leaves
effect sheet selection to this owner. Playing effects keep their page handles
until they end.

`a83a06767` keeps the pages in a room's readiness manifest alive during
reveal. A page swap can no longer leave the room waiting on a released image.
Prefetch records the same identities without holding the textures.

`live_effects_keep_their_pages_while_new_effects_follow_visual_quality`
holds uploads for a core burst and a character-owned effect in the live app.
It checks old and new instances, same-tier reload, and old page retirement.
The two sheets use 4,354,048 bytes at Full and 39,936 bytes at Potato after
the Full instances end. These counts are texture payload bytes.

#### Each live room selects a drawable backdrop

Landed 2026-12-02 in `163d0da4e`. Each live room retains its selected
backdrop until the replacement pages are ready in the App render world. Its
local views, portal copies, and authored sky states use that selection. The
candidate cache holds one background quality and records empty results for
that request. A new request releases old candidates. Selected backdrops and
room reveals keep the pages they use until they end.

`two_live_rooms_keep_their_backdrops_until_replacements_upload` reproduced
early selection before the fix. The fixed Vulkan run checks Full to Half,
an abandoned Potato request, the flat backdrop, and a return to two views of
one room. It checks selected image identities and the retirement of old
pages. The packaged catalog fixture checks a Half request that shares Full
images and releases unrelated Full themes.

The published hub, corrupted hub and basement themes have 40,370,304 bytes
of RGBA data at Full, 10,092,576 bytes at Half, and 12,288 bytes at Potato.
These counts cover the image payload of the three themes.

The offscreen App check passed again on 2026-12-05 with the RV3 portal
surface changes. It kept the old pages while each replacement was held and
released them after the new pages were selected.

Keep the room and neighbor retirement policy. A backdrop must use the
room's selected pages until its replacement is ready.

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

[Room readiness](readiness-driven-room-transitions.md#readiness-follows-the-selected-presentation-dependencies)
now follows the selected images until authorization. A replacement or loss of
readiness can reopen the same load work item. Image upload checks use the
App-local render state. First draw is a separate check.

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
