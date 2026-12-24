# Content generations, incremental preparation and development reload

**Scope:** the road from an authored artifact to an active content generation,
and the development reload that uses it. The
[extension model](extension-model.md) owns the architecture.
[Construction](construction-and-reconstitution.md) owns materialization.
[Capability linking](capability-linking-and-prepared-facets.md) owns the
planned contribution and linking API. The
[work queues](../queues/README.md) select work.

## The contract

An ordinary content edit changes the running result without a host build. A
failed edit does not select built-in defaults, publish half a revision, consume
a gameplay reset or erase the developer's scene. The system reports the exact
artifact that it uses.

## Current topology

| Part | Owner |
| --- | --- |
| File watch | `ambition_content::content_watch` (`ContentSourceWatch`) |
| Request and its answer | `ambition_content::reload::request_reload`, `ReloadRequest` |
| Waiting candidate | `reload::PendingGeneration`; preparation reads `PendingGenerationInputs`, not the App-wide selection |
| Publication at one boundary | `reload::commit_content_generation`, `content_identity::publish_session_content` |
| Module files and module reload | `ambition_platformer2d_runtime::extension_composition`, `ambition_extension_host::reload` |
| Code and content that change together | `game/ambition_app/src/app/source_pairing.rs` |
| Packs of the SDK and the demos | `ambition_platformer2d::content::live_reload`; each App's `PackSelections` |
| Sprite sheets, rigs, flipbooks, portraits, sprite packs | `ambition_platformer2d::content::sprite_reload`, `ambition_sprite_sheet` |

The mechanical road is **scenario reconstruction**: the active route is prepared
again against the candidate. It is not a save migration, and it does not swap
definitions in the middle of an attack.

## Admission rules

- `reload::participates` lists the families that can reload. A changed family
  that is not in the list refuses the candidate. A new family is refused until
  it declares a publisher.
- A candidate that is mechanically identical to the selection is `Unchanged`.
- The newest admitted candidate replaces the waiting one. A candidate that is
  equal to the live content is a revert: it cancels the waiting one. A refusal at
  admission (stale base, speculating timeline) cancels nothing. A refusal after
  admission cancels the waiting one, because that one describes a disk state
  that no longer exists.
- The content graph (rooms, music, dialogue, quests, cutscenes) is judged at the
  request, before a candidate is staged. An error refuses.
- A question whose answer can change while a candidate waits is asked again at
  the activation gate. Its refusal is an `ActivationRefusal` value that names
  the real reason.
- A generation cannot drop a character that a live body wears.
- Rows shared with other providers are prepared before the selection. A refusal
  there refuses the reload.

### Quest progress

A save records "steps `0..k` are done and step `k` is current". That number has
a meaning only against the step list that it was recorded with. A candidate
book must keep step `k`, and must keep the **conditions** of steps `0..=k`.
Descriptions, later steps, the title, the summary and `auto_start` are free. An
incompatible book is refused. It is never clamped or rewritten. This is a
policy; to change it, change the rule in `candidate_quest_book`.

The quest registry is session state. The next session derives it from the pack
and the save, so the commit does not edit it.

### Cutscene rows

Several providers share the cutscene library. A candidate row whose id a foreign
provider holds is refused at the request and at the gate, because the commit
cannot refuse. A playing cutscene holds its own copy of its script.

## Representations and owners

| Value | Owner and contents | Must not be |
| --- | --- | --- |
| Portable section | Pure domain schema: canonical values, references, codec version | Callbacks, `Any`, entities, loader policy |
| Checked fragment | The domain's validator: typed local data and unresolved imports | A claim that host support exists |
| Linked value | The owning binder: immutable, with its resolved imports | Live health, inventory or playback |
| Candidate generation | The lifecycle coordinator: the complete selected view | A partly published set |
| Active selection | The session owner: the generation and its activation epoch | A process-global mutable selection |
| Live state | The body, item, world and extension owners | A copy inside a content cache |

## Link one selected generation

A binding pass receives an explicit immutable view of the definitions, metadata
and profile facts that it uses. It must not read the selection from the `World`
in the middle of preparation. Capture the selected files once, and bind
mechanical metadata to that snapshot. A moving library head can request a new
preparation; it cannot retarget a waiting or active binding.

Content linkage is not body specialization. Equipment, form and ruleset changes
specialize admitted definitions with the same pure functions. They do not make a
content generation.

Symbol references can be cyclic. A cyclic computation is refused with its owner
and source path. A successful parse, a resolved name and an installed executor
are three different facts. Missing mechanical input is never a default.

A cache key has the source digest, the codec and validator versions, the
dependencies and the profile facts. The dependency graph includes deletions,
collection membership and failed optional lookups. A domain without a precise
description prepares its whole section again and does not claim a hit. A field
with uncertain mechanical influence is mechanical. Reuse of prepared values
still gives one candidate, one decision and one visibility boundary. The disk
cache proposal stays on hold in
[prevalidated content artifacts](prevalidated-content-artifacts.md).

## Identity

| Identity | Purpose |
| --- | --- |
| Source revision and provenance | Which author input made a value |
| Section digest | Reuse and verify exact canonical data |
| Mechanical generation digest | Definitions, code, schemas, ports and policy |
| `ContentEpoch` | Refuse a stale App-local plan |
| `PeerContentIdentity` | Which content, in the vocabulary that peers share |
| Session and rollback timeline | Live state and the replayed history |
| Construction attempt | Candidate work and its cleanup |

- `ContentEpoch` and `PeerContentIdentity` are one pair. Mint them together.
  Two Apps with the same definitions agree on the second, however many times
  each reloaded.
- `ContentBinding::Content` is `#[non_exhaustive]`. Use
  `ContentBinding::content` or `content_unstated`. "No road stated the content"
  and "not from content" are different answers.
- A construction plan has two bindings: `expected_live` (staleness) and
  `incoming` (the stamp on each root). Only a content replacement can state two
  generations. A door, a death or a reset uses the running one.
- Canonical bytes state tag order, widths, sequence and map order, strings and
  numeric rules. Never hash Rust memory, `Debug` output, timestamps, local paths
  or file order.
- Saves use neither `ContentEpoch` nor executable addresses. A digest gives
  identity, not trust.

### Module discovery must distinguish failure from removal

Only a complete observation of the module directories can authorize a removal.
Only `NotFound` means absent. A read error names the path and the operation,
leaves the watched set, the generation and any staged candidate unchanged, and
is tried again at the next poll. An unreadable module side cannot authorize a
content-only candidate from the same look. `enumerate_module_files` is the one
enumerator for startup and reload.

## Reload policy by class

| Class | Action |
| --- | --- |
| Diagnostic only | Refresh diagnostics |
| Presentation only | Asset reload, if no simulation reader depends on the bytes |
| Immutable mechanical definitions | Replace at a barrier after each live binding has a retain, rebind or retire policy |
| State, schema or body construction | Reconstruct the scenario |
| Host or port change | Rebuild the engine |
| Unsupported migration | Refuse, or require an explicit restart |

A refusal reports **unchanged**. A rebuild of the pinned old scenario reports
**recovered**. If neither is possible, report **stopped** and keep the
simulation disabled. Publication is one visibility barrier: no system, observer
or extractor sees half of a generation. Remote sessions keep their generation.

### SDK/demo publication — admit owner products before selection

The publication unit is an owner's prepared product, not a schema. A
`Restater` states the schemas that it reads, prepares its product read-only and
returns a commit that cannot fail. The publication prepares each affected owner
once. Only when all admit does it select the pack, run the commits and count the
publication. One refusal keeps the old pack and every product, and names the
owner. Packs that publish in the same frame commit in turn, so the second
prepares against the first one's rows.

Each App holds its own selection. `EmbeddedPack::prepared` is only the compiled
source and is never replaced. Bind `SelectedPacks` once in a system and pass the
row down. Do not make each leaf accessor query the world.

### Sprite source identity and live presentation refresh

- One published sheet generation holds sheet text, records, rigs, flipbooks,
  landmarks, portraits and pack catalogs. Do not give one of them its own
  `OnceLock`.
- Two files that give the same logical key are refused with both paths named.
- The look and the preparation run off the frame. A table with a file that does
  not parse is refused with the file named, and the accepted generation stays.
- A sheet feeds simulation: body size, hurtboxes, attack volumes, landmarks. A
  table that changes mechanics waits for the end of the session, and then the
  casts are stated again (`SheetDerivedRestaters`). A table that changes only
  where frames are drawn from is published at once.
- A bound body, prop or effect binds again when its realization belongs to an
  older generation, not only when its quality tier changes.
- Packaged builds use the baked tables.

## Open work

1. **The linking pilot.** Bind a character, one selected facet and the sheet
   metadata of its body through one owner operation at boot and at reload.
   Remove that facet's central entry in `fold_character_facets` and the
   spawn-time string resolution. [Capability linking](capability-linking-and-prepared-facets.md)
   owns the API. Accept it with one edit that changes sheet metadata, a move
   table and the manifest: an invalid move keeps the active generation; the
   correction publishes all three together; a host without a required technique
   refuses.
2. **Restated schemas inside a live session.** Publication is between sessions.
   A path inside a session must state what happens to active `MovePlayback`,
   cooldowns, attached capabilities and derived caches.
3. **Stage timings.** Measure source read, preparation, construction,
   activation, reset and first observed behaviour separately
   ([M0](extension-iteration-evidence.md#m0---edit-to-observable-result-method)).

Accepted limits: a change to the world files needs a restart. A partial pack
without `ambition_rules` keeps the old tuning with a log, because the reload
fixtures compile partial packs; to refuse it is a contract change.

## Forbidden regressions

- One family at the new generation while another changed family serves the old.
- A struct literal of `ContentBinding::Content`, or a default
  `PeerContentIdentity` in place of an unstated one.
- An ordinary construction road that can state two generations.
- An agreement guard with no disagreement arm. `f(a) == f(b)` also passes for a
  constant `f`.
- A watcher event as ordered simulation input.
- A failed candidate that falls back to a compiled table.
- A partial directory scan that removes a module.
- A content refusal after the first visible mutation of a publication.
- A hitbox that changes in the middle of a timeline as a "visual reload".
