# Asset preparation, device materialization and residency

**State:** OPEN. The stages, the single quality authority and the replacement of
live art are built. Stage traces, early demand, pacing, residency scopes and
package size are open.

**Current authority:** this page owns the asset stages, quality and lifetime. The
[asset manager](../../systems/asset-manager.md) describes platform profiles and
sources. The [library plan](asset-library-editor-and-delivery.md) owns bundles and
delivery. [Room readiness](../../systems/room-transitions.md#readiness)
owns the wait before a room is shown.

## Contract

```text
DECLARED / DEMANDED   content says that an asset will be necessary
CPU PREPARED          the bytes are decoded
DEVICE MATERIALIZED   the GPU or provider resource exists
RESIDENT USE          a drawn entity uses it
```

Do not make one "loaded" flag from these stages.

- Content names a semantic asset. A family resolves it to a file. A consumer does
  not write paths.
- The demand ledger (`crates/ambition_asset_manager/src/image_stages.rs`) puts a
  road label on each demand, and the `[image]` report prints it.
- The simulation never waits for an image on this machine, and it never depends
  on the best picture.
- A resident asset has an owner. "It was loaded before" is not a policy.
- A generic diagnostic rectangle is only for an unknown kind. A declared prop
  waits with no sprite until its sheet is ready.

### Asset replacement and result lifetime review

The requested tier, the resolved tier and the picture in use are three facts
during a change.

- A consumer keeps its current picture until the new one is decoded and prepared
  in the render world of the same App. Then it changes all of it at one time: the
  layout, the parts and the animator.
- A newer request replaces a pending one. A late result for an old request is not
  used.
- The pose continues on the new sheet if the row name and its frame count agree.
- Each live room selects its own backdrop. Effects that play keep their pages
  until they end. A room that waits to be shown keeps its pages alive.
- When a producer retires, its derived answers retire too.
- Do not make one global revision or transaction service for all families.

### Quality is a presentation policy (Q84)

All sprite, effect, portrait and prop loaders read one quality selection. A loader
that asks for full resolution must state the reason at its call.

- There is no quality limit for one room. Do not add one in a loader.
- The potato tier is one sixteenth in scale for each sprite family (Q69). A
  portrait is different: each tier must fill its dialogue box and stay readable.
- A test that passes at full quality and fails at potato on a gameplay fact shows
  a gameplay defect.
- `build_sheet_variant` makes a tier from the full sheet. A target that cannot
  draw at a scale must refuse the request. It must not write a full sheet into a
  small tier.

### Products are laid out by what they are (Q82, Q83)

The directory says if a file is a source, a runtime product, a quality tier or an
intermediate. An editor file is not packaged. One request does not bring hundreds
of unrelated megabytes, unless they are one runtime unit. A large source pack can
stay whole; its runtime product is divided. The
[library guide](../../../game/ambition_content_library/README.md) describes the
roots, and `runtime_groups` in the pack plan names the groups that ship.

## Open work

The A numbers are stable. Code and scripts cite them as "Open work 3, 4, 5".

### A1 — stage-specific observability

For one asset or body, report when each stage occurred: demanded, prepared,
requested on the device, materialized, claimed by an entity, first drawn. Include
the requested and the resolved tier. Print a missing stage as missing.
**Accept:** a visible hitch has one named stage without a source search.

### A2 — demand before first visible use

Find the assets whose demand is too near their first use, and ask earlier at the
boundary that already knows. Do not preload the game. The
[Android startup page](android-smash-startup-assets.md) is the first customer: it
asks for too much.

### A3 — pace expensive completion, not declarations

Limit decode and upload work, not the declarations. State what occurs when the
first use comes before the work is done.

### A4 — define residency scopes and budgets

List the owners: boot, session, room, roster, short effects, optional providers.
State what each keeps across a change and what removes it. Do not write a general
LRU before that. There is no hard memory budget in pre-alpha (Q94); a number
waits for target hardware and representative content.

### A5 — eliminate accidental re-preparation/reload

A second request for one asset and tier uses the first work while it is alive.
Test two consumers, leave and return to a room, a character that comes back, a
quality change and its reverse, and a session reset.

### A6 — live quality switching

The replacement road is built for characters, props, effects and backdrops. Open:

- Change Ultra to Potato and back, many times, in plane and card views, with the
  pause menu open and after it closes. Record camera sample counts and the peak
  texture memory. Include the GPU that failed.
- **Adaptive quality.** An Auto mode uses the device default and then changes the
  effective budget from measured render time. Do not count loading, pause or the
  frame limit. Manual and Auto use the same selection. Reduce effects before
  textures. Lower quality only after continued pressure, and raise it more slowly.
  Do not change window DPI or UI size. Show the requested mode and the effective
  budget in the developer tools.

### A7 — explicit readiness semantics

A wait names the stage that it needs: a declaration, a drawable picture, or a
first draw. Replace a general "assets ready" test when its callers need different
stages.

## Package size: order of work

Embedded library bytes and equal PNG payloads are already shared. For each step,
record package bytes, installed bytes, startup time and memory. A lossless step
must keep the picture.

1. **Device checks** of the shared library bytes, the shared PNG payloads and the
   native library, on an installed APK. An installation needs space for both the
   APK and the extracted library.
2. **Runtime products.** Whole-frame sheets are a large group. Find the consumers
   before you remove one. Use the reachable content of the full game, with its
   gates and alternate forms, not a sample of the first room or a new exclusion
   list.
3. **Shared part pages.** Two characters publish one shared page and private pages
   for each form. Measure package size, the entry of one form, and the frame cost
   of a change of form on hardware.
4. **Codecs and device quality**, after the lossless work. Audio is a large part
   of the APK. Lower visual quality cannot change physics or the actors that are
   available. The texel-density work is [on hold](character-texel-density.md).

## Not in scope

No preload of everything, no quality selector in one loader, no wait of the
simulation for the GPU, and no report that calls every missing picture an I/O
fault. A placeholder can also mean that no entity claimed the body.
