# Asset library, editor and content delivery

**State:** metadata-only publication and the common selected-file contract are built. The other
slices wait for a trigger.
**Related work:** [asset authoring, caches and delivery](../../related-work/asset-authoring-caches-and-delivery.md).

## Scope and owners

This plan owns the life of a file-backed asset, from authoring to a selected runtime product and
then to a release. It also owns the queries of a future asset editor. It does not make a second
runtime loader, content compiler or package system.

- [Asset manager](../../systems/asset-manager.md): `AssetId`, profiles and the Bevy source boundary.
- [Content generation and reload](content-generation-and-reload.md): semantic generations.
- [Asset preparation and residency](asset-preparation-and-residency.md): demand, upload, lifetime.
- [Authoring and tools](authoring-and-tools.md) and [the asset inspector](../../tools/asset-inspector.md):
  tools and their interfaces.
- [Sprite publication](../../tools/sprite-publication.md) and
  [generated audio](../../tools/generated-audio-tools.md): the producers own their sources.
- [Project build and distribution](project-build-and-distribution.md): the complete release.

## Product contract

- A developer adds a sprite, a cue or a sound, publishes it, and restarts the native game. This
  needs no Rust build when code and schemas did not change. A static web or installed release can
  embed its selected content.
- An old usable product stays usable. Staleness and missing provenance are diagnostic facts. They
  cause no automatic rebuild and no refusal. A developer can list stale items and the reasons.
- Normal selection trusts local metadata. Do not hash all files at startup, in an inspector query
  or in each publication. A release can run an explicit deep audit, and reuse its result.
- A media file that cannot load keeps the active version or uses a placeholder. Mechanical content
  has its own admission rules.
- Cleanup cannot remove a selected or pinned version. A running game can still read paths of a
  version after the selection changed.
- No step needs a central service or an online connection for a local game.

## Four boundaries

1. **Selected files and editor inventory.** A selected runtime file is not a loose file in the
   workspace. Python and Rust agree on the selection. The inspector can show more, and marks it.
2. **Logical address and physical address.** Content uses `content://<library>/<logical>`. A
   prepared sprite handle can use `content://<library>/__art/...`, which pins a bundle.
3. **A game's closure and the shared library.** A release includes its library members and its own
   content, such as LDtk worlds. Do not send the whole store.
4. **Preview and release audit.** A preview does not hash the library. A release can.

The host selects the source of each library (`EmbeddedPack::select_libraries`). Packs import
identities, and supply a default only when the host made no selection.

## Four operations

- **Author.** Sources are authoritative. An editor queries a derived, read-only index, built in
  parts. It is not a startup dependency of the game.
- **Produce.** Run only the requested producer. Write to staging, hash new bytes at most once, and
  publish a selection from the manifests. Keep the old selection if the commit does not complete.
  The batch policy belongs to the producer. Keep built, accepted and selected apart.
- **Select.** A selection maps logical paths and quality to accepted versions. The runtime reads
  one coherent selection. A later development overlay needs visible precedence, and must not
  change a pinned release.
- **Deliver.** Transfer the missing bundles, then change the local selection. Transport addresses
  are not product identities.

`publication_store.Store` in the sprite renderer does accept, publish and audit. `scripts/sync_assets.sh`
moves accepted content between development machines.

## Identities

Do not merge these concepts. Reuse present identifiers, and add a stable source ID only when an
editor needs a rename.

| Concept | What it identifies |
| --- | --- |
| Source identity | An editable source object or recipe |
| Logical asset ID | A role that the game requests. It stays across versions and moves |
| Product identity | An exact generated bundle. It does not change after acceptance |
| Selection identity | A set of selected product versions |
| Content epoch | Mechanical data that a session admitted |
| Location | A local file, a static bundle or a remote transport |
| Residency | A loaded CPU or device representation |

## Three kinds of dependency

One untyped edge cannot answer all three questions.

| Relation | Question | Authority |
| --- | --- | --- |
| Definition use | Which named definition does this value refer to? | `PreparedContentPack.resolved_references` |
| Preparation observation | Which inputs changed this computation? | The compiler or producer that did it |
| Derivation and selection | Which recipe made these bytes, and which version loads? | The producer's receipt and the selection |

- A producer that selects a fallback because a file is absent records the lookup. It also records
  the members of a directory that it lists. The sprite recipe records an absent file, but not yet
  directory members or the target policy.
- A playback description belongs to the audio that it was published with. New timing cannot be
  paired with old audio.
- A selection of media is not an admitted gameplay generation. A failed move edit must not publish
  new collision facts because its image succeeded.

## Open slices, each with its trigger

| Slice | Do it when |
| --- | --- |
| L0. Cost inventory | Startup or publication time obstructs real work. Measure each stage before a new cache |
| L3. Fast preview composition | A web preview that hashes all selected files costs real time. The release audit stays |
| L4. Selection receipts and pins | Old bundles use useful storage, or a rollback needs a pin |
| L5. Content updates | A second installation needs content-only updates. Transfer a full game closure, and install the selection last |
| L6. Editor mutations | A real operation needs a safe rename or a batch change. One source owner performs it |
| L7. Other transports | A release needs HTTP or a CDN. Logical identities do not change |

An atlas change of a whole parent bundle still starts a rebuild of each target that reads it. To
separate the members that a target reads is also open.
