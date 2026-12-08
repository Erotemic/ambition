# Character discovery and integration campaign

**State:** closed 2026-12-08 (receipt below). Was: selected when the maintainer gives this document to an implementing
agent. Implement the campaign end to end. This is a bounded authoring-tool
campaign, not a proposal for a new runtime architecture or a request to add
characters to the game. It does not change the execution order of other
campaigns. Reviewed source: `a61ac21b309a8d418c72646f1a80806aa8066447`,
2026-12-08. Reconcile the observations below with the working checkout; other
agents may already have changed the cast or the renderer.

## Progress and closure receipt (Opus 5.5, 2026-12-08)

**Closed.** All six packages landed. The supported tools and guide are
[character discovery](../recipes/character-discovery.md). Commits:
renderer `b5724ca7` (actor hints in `products --catalog`); `40b87b7305`
(D1/D3 shared roster and Hall decisions); `d09f71f10f` (D2/D4/D5 `characters`
command); `d56b377428` (D4 editor and edit routing, D5 draft); this commit
(D6 guide, evaluation fixes, receipt).

- **One owner per fact.** `tools/ambition_editor/asset_index/cast.py` reads
  `pack.ron` and the declared catalogs (hosted, pack or repository scope,
  partial per pack), known uses (LDtk spawns, encounter waves, boss
  profiles/parts, Smash fighters and roster, versus seats) and the Hall
  policy. The Hall generator, `inspect_hall_sprites`, the CLI and the
  Characters tab all read it. `ron_spans.Document.value` is the typed RON
  reader (`pyron` drops enum names), so no third parser was added.
- **Removed duplicates.** The Hall generator's regex catalog readers, its
  static `PROVIDER_CATALOGS` list, its separate stand-in and wing scans, and
  `codegen_character_catalog.py` (a second missing-target discovery that
  guessed kits). On the real roster the new Hall path gave the same seats,
  order, dialogue and wings; the regenerated spec was byte-identical.
- **Kept separate on purpose.** The tools' `HUB_GAMES` copies the host's
  install list (`shell_host.rs`/`hub_games.rs` install plugins in code; a
  shared data file would need a Rust build to adopt). The Rust content check
  remains the owner of prepared rows and animation coverage; discovery rows
  it lacks are labeled `authored`. Browser preflight still uses the selected
  pack's context; the CLI prints `--profile <pack>` for other packs.
- **Census (hosted, this tree).** 874 rows (Ambition 847, Mary-O 14, Sanic 8,
  Smash 3, versus 2); 839 seated, 21 shown by a parent, 14 stand-ins; 630
  with a known non-Hall use (code-built rooms of four packs not read). 876
  renderer character products: 835 selected; unconnected published named
  designs `camel`, `crow`; unpublished `foldweaver`; 21 alternatives
  (including `authority_general` for `npc_general`); 13 support; 4
  unclassified; one unmerged draft (`npc_george_booul`). These are evidence,
  not defects.
- **Cost (12-core VM, load ~0.5).** Roster-only list 1.5 s cold, 0.46 s warm;
  first design query 6.2 s (renderer plan), inspect 0.56 s and summary
  0.75 s warm; fully cold summary 7.4 s. No Rust build, sheet scan, world
  lowering, PNG decode, Git history or preview. No game startup cost,
  publication requirement, generation obligation or validation gate.
- **Evaluation.** A Haiku agent given only the guide, `AGENTS.md` and the task
  found Solid Snake's Mary-O owner and Magic placement, George Boo'l's Smash
  row and draft, `authority_general` as alternate art, and named the edit for
  `camel`; it did not re-register anything, call the spectral-pulse preset a
  character or claim absence from partial evidence. It mistook designs for
  characters in the `unplaced` list and invented a `character_id` row field.
  Its confusions led to: display-name lookup, a full answer for one search
  hit, "no row, nothing to seat" and the Hall command in a design's next
  steps, draft paths in the summary, each use's source file, explained
  renderer notes, and a guide note that the two lists are independent.

### Closure corrections (review of `a80eb36ba8a3`)

- **Unknown publication stays unknown.** A design's publication is read from
  the selected index itself (`published.json`), not the renderer's empty
  selection; with no index it is `None`. `unpublished-art` lists only
  characters the index lacks or whose file is absent (none when the index is
  absent, with a note), and a named design of unknown publication goes to the
  `unknown` bucket with no generate step.
- **Next actions follow intent.** Only a named design is offered a catalog
  row, a draft and a Hall seat; unclassified designs are told to read their
  source; unknown ones to repair the evidence first.
- **Owner-routed preflight.** `preflight.owner_context` resolves the requested
  characters' declaring pack when the operation runs (CLI and browser share
  `prepare_scope`) and uses that pack's own check binary, found in the source
  tree (`src/bin/*content_check.rs` or a `<crate>_check` crate). Characters of
  two packs are refused, never prepared eagerly; versus has no check binary
  and says so. Inspection prints the preflight command.
- **Construction per context** (room, Hall, fighter, form/part) from the
  owners' rules, with a same-pack example for a route a character lacks
  (e.g. a row that states `locomotion_preset`). No mechanical validation.
- **Query paths.** `list --where drafts` works; `--game`/`--pack`/`--published`
  with the wrong scope or list exit 2 with the reason; a hint or lineage naming
  a character in another pack is alternative art in a narrowed scope, not a
  new design; a no-match search names similar characters outside the scope.
- **Renderer evidence.** Both product reports carry `failures` (renderer
  `f8c8b35d`); the CLI prints failures and warnings as such. An incomplete
  plan is cached with the interpreter's environment stamp, so a repaired
  environment rediscovers once and is then cached; `--refresh` discards
  caches.
- **One product discovery per build.** The build hands its inventory report
  (which already carries each target's actor metadata) to discovery; a traced
  build made one renderer product call, and the page's designs read "from the
  build's product report" with the CLI's buckets.
- **Re-evaluation.** No Qwen endpoint or local model was reachable; a Haiku
  agent repeated the task with the guide only, then again in a really
  degraded environment (`--renderer-python /usr/bin/python3`: two renderer
  modules fail to import `resvg_py`). Normal run: correct buckets (`camel`,
  `crow` unconnected; `foldweaver` unpublished), Solid Snake and George Boo'l
  explained by owner and manifest, the camel draft printed and nothing
  written. Degraded run: identical Hall and catalog facts; it withdrew the
  claim that the unconnected list was complete and made no registration or
  publication claim from the incomplete evidence. Its notes led to: a
  summary line that an incomplete plan's counts are a floor, the actor-hint
  line naming the game's id when they differ ("one character, not two"), and
  guide notes on option placement and the draft's gap comment.
- **Measured after.** Warm inspect 0.63 s, summary 0.72 s, roster list 0.47 s.
  Real preflight of Mary-O characters awaits `cargo build --release -p
  ambition_demo_mary_o --bin mary_o_content_check` (not built here).

## Goal and success condition

Make it easy for a human or a small coding model to answer these questions
without a game launch, a full art inventory, a hand-written parser, or prior
knowledge of which provider owns a character:

- What named characters and families can the renderer generate?
- Which named independent designs have selected art but no game identity?
- Which designs are alternate art for a character that already exists?
- Which registered characters have no known gameplay use outside the Hall?
- Which characters have no Hall exhibit, and what is the reason?
- Can I use a character in a room, as a stationary exhibit, or as a fighter?
  Which facts are present, which required inputs are missing, and which
  answers are unknown?
- What source should I edit, and what existing command should I run next?

The same facts must support a compact CLI, the inspector and Hall discovery.
Preserve provider ownership, procedural freedom, existing art review records,
actual placement behavior, and the distinction between an authored definition
and a prepared actor. Prefer one short, decisive command to an agent writing
another script that greps `character_catalog.ron`.

This campaign is complete when the answers are available through ordinary
supported tools, not only in an investigation report. Use small, integrated
changes. Do not wait for confirmation between phases. Choose implementation
seams after inspection; if a proposed implementation is more costly than its
benefit, use the simpler alternative and record the choice. Continue until all
required capabilities below work. Do not expand the campaign into a general
asset-management rewrite or a game-content registration campaign.

## Governing contracts

Read `AGENTS.md`, [agent-native authoring](../concepts/agent-native-authoring.md),
[ADR 0040](../adr/0040-correctness-by-construction-and-permissive-composition.md),
[character authoring package](engine/character-authoring-package.md),
[art inspector and character coverage](engine/art-inspector-and-character-coverage.md),
[asset authoring and prepared media](engine/asset-authoring-and-prepared-media.md),
and the [editor guide](../../tools/ambition_editor/README.md). Use the existing
navigation and test tools. The earlier inspector plan is implemented; extend
its owners rather than start another inspector or reopen all of its work.

1. This is discovery, not validation. No new runtime validator, admission
   rule, mandatory metadata, global census guard, startup scan, or automatic
   registration/placement requirement. An unused design is a normal state.
2. Do not put Rust gameplay requirements into the renderer's generator API.
   A recipe may make a novel sprite, part, study, or parameter variation
   without stating a character ID. Do not require a finite enumeration of an
   open family or a universal character lifecycle.
3. Read typed facts from their owner. Use exact declared references where
   available. Names, prefixes, renderer actor metadata, and similar images
   may help find candidates but must not establish a runtime relationship.
4. Do not add a second maintained roster, provider-schema list, art-product
   database, or manually maintained orphan list. Any materialized inventory
   is a disposable projection, with declared scope and source provenance.
   Resolve a fact once and carry it into each consuming view.
5. Keep existing mechanical construction checks and explicit strict
   authoring operations at their owners. Do not run those operations merely
   to answer an inventory question. Missing optional art or unclassified
   intent is not an error. Report unavailable evidence once, with a remedy.
6. Do not change character gameplay, replace the art of an existing character,
   merge drafts, register or delete characters, or move Hall seats merely to
   make the report look complete. Do not turn every orphan into a task.
   Preserve active work by other agents and the repository submodule policy.

## Verified starting point

These are observations of the reviewed snapshot, not permanent counts or test
assertions. The source archive contains authored files and map submodules,
but not the selected generated art store or a built Rust inspection binary.

### The five hosted packs and the two standalone packs

`game/ambition_app/src/app/shell_host.rs` installs the Ambition, Sanic, Mary-O
and Smash providers, and the versus composition when Mary-O and Sanic are
also installed. `hub_games.rs` defines `AMBITION_HUB_GAMES` and the installed
selection. The full hosted roster is not the Ambition provider alone, and the
repository-wide roster is not the full hosted roster.

The current Hall reader finds the following authored character rows (the
`characters` map only, not sibling maps):

| Pack root under `game/` | Namespace | Rows |
| --- | --- | ---: |
| `ambition_content/assets` | `ambition` | 847 |
| `ambition_demo_sanic/assets` | `sanic_demo` | 8 |
| `ambition_demo_mary_o/assets` | `mary_o_demo` | 14 |
| `ambition_demo_smash/assets` | `smash_demo` | 3 |
| `ambition_app/assets` | `versus` | 2 |
| `ambition_demo_pocket/assets` (not hosted) | `pocket_demo` | 1 |
| `ambition_demo_twintrack/assets` (not hosted) | `twintrack_demo` | 2 |

The 874 hosted rows include forms, parts and shared-art stand-ins. The current
Hall policy selects 771 MainHall, 65 Basement and 3 Giant exhibits. Reading
`NpcSpawn.character_id` in the actual `hall_of_characters.ldtk` gives 839
unique IDs, exactly the same set. There are no unnamed exhibits in the order
file under the current policy. Do not infer that every row is a body, that
these counts are completeness targets, or that an unseated row is a defect.

### Concrete cases to use as investigation controls

- Solid Snake, Snake Plant and Void Lizard are in the Mary-O catalog, with
  manifests `sprites/full/{solid_snake,snake_plant,void_lizard}_spritesheet.ron`.
  `register_mary_o_cast` documents cross-provider Hall use. The current
  `magical.ldtk` contains Solid Snake and Snake Plant in
  `magical_starlight_square`, and Void Lizard in `magical_void_bridge`. The
  Hall contains all three, Void Lizard in its boss wing. This disproves an
  earlier single-catalog orphan claim. The renderer's `solid_snake.py` even
  gives `npc_solid_snake` as its actor metadata ID; that hint is not the actual
  runtime ID. Do not register it again to make it appear in a browser.
- `smash_george_booul` in the Smash catalog uses `george_booul_spritesheet.ron`
  and has a Hall seat. `game/ambition_content/assets/data/character_drafts/npc_george_booul.ron`
  is an additional unmerged draft, not an admitted character. Read manifest
  membership, not merely files on disk.
- `authority_general.py` names `npc_general` in actor metadata. The actual
  Ambition row `npc_general` selects `absurd_general_spritesheet.ron` and is
  exhibited. The unused `authority_general` product is a candidate replacement
  design, not proof that the General is absent. Do not automatically switch it.
- Opus's `a61ac21b309a` added 20 character rows, Hall dialogue and seats, and
  one action-set preset. `npc_lacuna_alien`, `npc_triped_walker`,
  `barrow_crt_tv` and the Authority leaders are now exhibited. The preset
  `barrow_crt_tv_spectral_pulse` is not a character or a form. A row regex
  outside the `characters` map cannot tell the difference.
- `foldweaver` is an actual generator target with the actor hint
  `npc_foldweaver`. No catalog row selecting its sheet or Hall seat was found
  in this snapshot. It is a useful positive example of a named design not
  yet connected. Its actual selected publication is unknown here. Re-query
  the live checkout rather than assuming it remains unregistered.

### Confirmed seams and wasted work

| Owner / entry point | Current behavior to improve |
| --- | --- |
| `tools/ambition_editor/asset_index/sources.py::pack_dir`, `_content`, `content_watch` | Selects one pack, default `ambition`; recursively enumerates/stats all sheet files for the detailed report's cache. |
| `crates/ambition_content_cli/src/art.rs::describe` | Accepts one `PreparedContentPack`, exports catalog rows and requested actions, visits all sheet roots, then calls `asset_scope::describe`. Its `provider` field is the pack namespace. |
| `crates/ambition_content_cli/src/asset_scope.rs::describe` | Already exports lowered rooms, encounters, boss/art bindings, props and other owner data; converts each selected LDtk world to room specs. Useful for deep queries and preflight, but unnecessary for a roster-only query. |
| `game/ambition_content_check` | Composes Ambition and engine schemas only. Other games have their own pack/schema owners and check binaries. A loop invoking this one binary on every pack is not a solution. |
| `crates/ambition_characters/src/actor/character_catalog/registry.rs::assemble` | Owns runtime fragment assembly, provider ownership, duplicate identity handling, namespacing of profile/preset names and defaults. IDs are cross-provider identities. Reuse rather than reimplement these semantics in Python. |
| `game/ambition_content/src/character_catalog.rs::buildable_definitions`, `buildable_ids`, `rows_with_a_body_in` | Ambition's ordinary registered-definition selection starts with a locomotion or locomotion-preset field, then uses the actual sheet/body/facets. Some other rows are intentionally archetype/placement-backed. |
| `crates/ambition_platformer2d/src/lib.rs::PackCast::register`, `cast_definitions` | The demo path builds definitions from all rows and folds facets. A declared row and an actually prepared body are distinct facts even here. Do not generalize Ambition's filter to all providers. |
| `asset_index/inventory.py::assemble`, `collect`, `select` | Existing identities and relations; `registration` concerns producers, `game_use: referenced` includes catalog manifest references, not actual placements. `collect` reads detailed product status, previews and local paths; role tags and chronology assume one pack root. |
| `asset_index/usage.py` | Broad art-reference scan uses line patterns and basename/stem fallbacks, and sees tracked LDtk. Useful evidence of possible use, not proof of identity or complete gameplay use. |
| `asset_index/preflight.py::Context`, `content`, `prepare` | Existing scope-aware asset preparation. Can find character references in room specs and encounter waves. Its explicit repair mode can generate missing products. Do not turn a read-only roster into preflight or change repair scope accidentally. |
| `asset_index/edit_content.py::pack_sources`, `character_cast`; `ron_spans.py::Document` | Already reads manifest-declared source locations and edits the selected row without reformatting RON. The current edit API takes a single pack; extend routing by identity, not by guessing a file. |
| `asset_index/server.py`, `chronology.py`, browser `characters.js` and `inventory.js` | Cache/watch/edits/dates and partial failure UX need the same scope migration as the read view. Browser already uses namespace-qualified character keys and groups forms/parts. |
| `tools/ambition_ldtk_tools/ambition_ldtk_tools/generate_hall_of_characters.py` | Separate RON character map reader, static `PROVIDER_CATALOGS` list, `parse_catalog`, `provider_hall_entries`, `assemble_hall`, `art_and_boss_sources`. The order file orders eligible IDs; it does not create registration. The existing seating policy and generated world agree. |
| `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/products.py::catalog`, `publication.py::definition`, `registry/discovery.py` | `products --catalog` supplies named product plans without payload inspection, including the selected publication index. The plan's records do not necessarily include the richer source inspection/actor intent metadata. Discovery imports module targets and reads configs; it can be incomplete. |

The source-only `products --catalog` command ran in 11.18 s and returned
about 3.6 MB JSON, 3,728 product units, 876 with category `characters`, and
`complete: false`. The environment lacks `resvg_py`; discovery also reported
helper modules without a renderer function. The selected publication index
was absent (empty selection from `Store.selected`). These are observations in
this source-only environment, not a live production inventory or a time
budget. Category `characters` does not mean an independent character. An
empty selection in this environment must not support a claim that the user's
published art is missing. 36 existing inventory, preflight and Hall tests
passed. Rust compilation and a live inspector were not available to this
review.

## D1 - One source of character identity and composition facts

**Required.** Start here. Fix provider scope before adding orphan filters.

Find the smallest existing seam for exporting the character contributions of
selected providers without installing gameplay, opening a window, preparing
all worlds or decoding sprite pages. Compare these implementation routes:

- Preferred: owner-provided pack/cast declarations, with schema registrations
  from the providers, using existing lowered catalog data and the same pure
  fragment assembly/selection semantics as the host. Split or expose the
  small declaration/assembly operation if necessary, not an entire new host.
  Use the real pack selection and existing schemas; distinguish shipped
  embedded content from current disk-authored content.
- Acceptable incremental route: call the correct existing provider-specific
  export/checker for each declared pack and merge their typed facts with
  explicit ownership, using a single provider discovery seam. This must not
  multiply the global sheet scan by provider count. If the result only
  describes authored catalog rows, label it that way; do not claim actual
  merged runtime admission. Replace this route if the shared typed owner is
  a simpler solution.
- For partial authoring/unavailable checker: a focused source projection of
  declared `character_catalog` sources may be useful. Reuse the existing
  typed catalog reader or structured RON source-edit reader where practical.
  Identify the output as authored-only, not compiled or admitted. Do not
  add a third general RON parser or silently guess through malformed input.
  Preserve usable rows from available packs when another pack is unavailable.

Avoid a new broad schema registry or second manually maintained provider list
that will drift from the host. If a small shared provider declaration is
necessary, its actual host and tool consumers must use it. A standalone pack
inventory can discover explicit pack manifests in the repository, but that
is not evidence of installation. Do not admit a draft because it is near a
catalog file. Resolve external/library paths from the declared source owner.

Support three explicit scopes:

1. **Hosted** (normal default for character discovery and Characters tab): all
   five providers shipped by the ordinary hub. Name the selection. Support a
   selected subset using the existing host selection semantics, including the
   versus dependency. Do not silently let a different shell environment hide
   characters from the normal full-host authoring view.
2. **Pack**: an explicitly selected pack and its schema owner. Keep the current
   `--profile ambition`/`--profile PATH` use available for pack-specific tools.
3. **Repository**: all discovered authored packs, including Pocket and
   Twintrack, with hosted/standalone membership reported separately. This is
   an authoring view, not a claim that all packs can coexist in one runtime.

Keep provider ID, pack ID, pack namespace, stable runtime character ID and
inspector/review key distinct. For example, Mary-O's runtime provider is
`mary_o`, but its namespace is `mary_o_demo`. The existing inspector keys use
`namespace:id`; preserve them and review history. Attach source file (and row
or line where available), declared manifest, relations, provenance, facets and
selection evidence. Never use last-writer-wins on conflicting identities or
bare basenames across packs. Report ambiguous results as such. Reuse the
runtime's established authority, not another duplicate-ID validator.

**Done:** a single read-only query can locate all three Mary-O characters and
George Boo'l under their actual owners. An excluded standalone provider is
not falsely reported unregistered in the repository. Missing one pack/tool
reports partial coverage without removing the rows from other packs. No
renderer or world preparation is required just to get character identities.

## D2 - Relate product plans, selected art and named designs

**Required.** Extend the existing renderer product discovery and editor
inventory, not a second character database. Treat relations as many-to-many.
One generator may produce several products/characters; one character can
select several looks; one product can serve several characters. A body part
or a form can be its own generatable product without being an independent
character. Preserve intentional stand-ins, lineage eras and studies.

Expose these separate facts with sources, rather than a single status enum:

| Fact | Meaning / owner |
| --- | --- |
| Generator or named target | Source-discovered capability; source availability and discovery failures are separate. |
| Design intent | Named independent design, form/part/support, alternate design, family, study, or unknown; derived only from declared evidence. |
| Publication | Selected logical members/receipt, loose/local files if relevant, and evidence unavailable. Publication freshness is a different question. |
| Character declaration | A manifest-selected catalog row, including owner and relation facts. |
| Runtime definition evidence | Selected provider's buildable candidate / admitted definition when available. A catalog row is not proof of a prepared body. |
| Usage / Hall | Known authored references and exhibit decisions, separately from the above. |

Reuse `products --catalog`/`publication.plan`, selected publication member
mapping, `Target` metadata, explicit manifests, `form_of`, `part_of`,
`derived_from`, `design_history/lineages.yaml`, existing chargen `game`
metadata, sidecar actor hints and collection exclusions. Extend the *existing*
owner report with the minimum useful metadata if necessary. An actor hint
may identify a proposed character or an alternative art target, not prove
registration. The actual selected manifest and explicit relations are
stronger evidence. A `derived_from` relation is provenance, not inheritance
or automatic exclusion. Do not join by basename when logical paths differ.

Use optional annotations only where existing information cannot express a
useful distinction. Put them at the existing source (recipe/target/lineage or
character row, whichever owns the fact). Do not add a mandatory registration
record or create a parallel intent file for each generator. Do not add a
large cleanup/migration of every recipe: a small set of demonstrative examples
plus unknown for the rest is better. Let unclassified or parameterized
sources remain runnable. An open family advertises its supported entry
point/parameters and named examples; it need not emit an infinite list of
potential bodies. Preserve intentional collection exclusions and independent
reference publishing.

Produce compact buckets for **published independent designs with no known
character definition**, **unpublished named designs**, **unused replacement
or variant art**, **support products**, **unclassified candidates**, and
**unknown due to incomplete evidence**. Only claim an unregistered design
when the scope's relevant catalog discovery is complete and the join is
unambiguous. Otherwise say "no reference found in available sources".
Differentiate a selected bundle record from physical presence, complete
runtime products, and freshness. Do not call `Store.selected`'s empty result
on an absent index a full negative production census. Keep producer
registration separate from character registration in public labels and data.
Where existing fields change semantics, migrate consumers together rather
than adding long-lived aliases with ambiguous meanings. Preserve deep art
inspection and existing reports that users actually need.

**Done:** Solid Snake and George Boo'l are linked by their selected manifests,
not their IDs' spelling. `authority_general` is reported as an alternative
art candidate for `npc_general`, with the currently selected art shown.
Foldweaver (if still unlinked) is a named candidate with correct publication
and completeness evidence. A multipart boss and a transformation are not
reported as missing independent registrations merely because they have art.
A raw parameterized generator still works without any catalog edit.

## D3 - Placement, contextual construction and Hall decisions

**Required.** Make it possible to tell the difference between unused content,
a missing mechanical input, and an intentionally different form of usage.

### Known usage, not a reachability proof

Keep Hall exhibitions separate from non-Hall gameplay. Start with direct
character-ID fields in authored/selected LDtk worlds and known typed
references in the pack owners: encounter waves, boss profiles/parts, summons
and transformation bindings, roster/starting-character choices. Record the
kind of reference and location. A catalog's art reference is not a gameplay
placement. A boss specification is not proof that its encounter is placed.
An authored spawn or choice is not proof that a player can reach it.

Use the existing `asset_scope` and `preflight` owner projections where the
work is already available. For a lightweight placement query, read the
necessary structured LDtk fields without converting all worlds to runtime
room sets merely to count a reference. Reuse existing LDtk inspection code
where possible. Do not duplicate the LDtk lowering rules in a new Python
runtime model. Distinguish actual generated worlds from authoring specs;
record source/projection relationships without counting the same placement
twice. Resolve character IDs through D1. Any filename/stem fallback remains
a search hint, not a confirmed placement of a registered identity. Include
programmatically authored demo rooms where the existing owners expose
references; mark unsupported dynamic or programmatic sources as unknown.
Do not scan every Rust/Yarn string or attempt a call-graph analysis to prove
absence of dynamically spawned characters. A report can say "no known
non-Hall use in these sources" and list those sources.

### Contextual construction availability

Do not introduce a universal `placeable` Boolean or a new body-kind taxonomy.
Read or project the relevant facts from the existing provider, catalog,
prepared definition and facet owners. The first contexts are:

- Hall exhibit: existing exhibition policy and any known required body/art
  facts. Distinguish eligibility from an actual generated seat and from
  a successful spawn in a running game.
- Ordinary room placement: declared character ID, known body construction
  path, explicit placement/archetype dependencies, and relevant art or
  policy facts. Report a concrete blocker only if the existing operation
  would refuse or cannot produce its required input. If catalog data is
  usable through a placement-owned body path, report that, not "unplaceable".
- Smash/playable fighter: existing roster selection and fighter/ability
  facets. Report evidence of authoring or eligibility, not readiness for
  every match or good combat quality. A missing optional facet is not proof
  that composition cannot supply a usable fighter.
- Boss/part/form: the existing encounter or parent relationship is the
  relevant route. Independent placement need not be the intended use.

Investigate the actual constructor/definition selection if these facts
are not already exported. Prefer carrying an existing result to a tool or
extracting a small pure selection predicate shared by its actual consumers.
If answering an exact construction question requires expensive preparation,
link to the existing focused `preflight` or preparation operation and say
what remains unknown. Do not materialize every body or launch every room.
Do not call all missing animation rows, absent abilities or missing art
construction errors. Preserve permissive composition and existing local
failure semantics. Avoid a new parallel implementation of mechanical
requirements in Python or a checklist of everything an NPC must declare.

### Hall as a consumer, not another roster authority

Use the shared D1 identity projection for Hall roster discovery. Retain
Hall-specific policy, including MainHall/Basement/Giant slots, order wings,
forms/parts shown via parents, provider shared-art stand-in suppression,
chargen/boss wing selection, dialogue bindings and existing layout.
The order file controls order, not membership. Keep authored order for
unlisted rows where applicable. Do not silently broaden current stand-in
policy to collapse all distinct identities with shared art. If an explicit
provider/tier restriction cannot be represented, report the policy reason;
do not add arbitrary new restrictions to the generator.

Factor or expose the existing eligibility/selection decisions so that the
inspector can report them without writing a spec or world. Compare expected
seats with actual generated LDtk seats. Keep these distinct: selected and
seated, selected but not yet seated, intentionally represented by a parent
or stand-in, not in this composition, excluded by a documented policy,
unknown. Preserve an existing unresolved seat as useful evidence without
assuming why it is present. Reuse an existing generation command when a
Hall rebuild is the next useful action, but never regenerate it from a read
query. Use the same decision path when generation is explicitly requested.

Remove replaced Hall roster parsing and hard-coded discovery lists where
shared owner inputs cover their behavior. It is not necessary to rewrite the
layout or dialogue system. Do not introduce a build dependency cycle from
Hall tooling into the game runtime or make ordinary level authoring require
an expensive full inspector run. If a source-only path is needed before a
Rust exporter has been built, share that path and label its evidence scope;
do not leave two contradictory definitions of eligible exhibits. Compare
semantic seat sets, tier/wing/ordering and dialogue on an unchanged sample
before removing the old path. Do not commit mass generated map churn from a
no-op migration.

**Done:** the known Mary-O Magic placements, Hall seats, and George Boo'l's
Hall seat are discoverable with source/room references. A character used only
in the Hall is reported separately from one with a non-Hall placement. The
Hall reader and generator share roster and exhibition decisions. The
inventory distinguishes a missing seat from an intentionally represented
form/part. The construction answer does not promise what was not prepared.

## D4 - Compact CLI and the same inventory in the editor

**Required.** Make the command interface the first place an agent looks.
Use `scripts/asset_inspector.py`, the existing supported entry point, and
`tools/ambition_editor/asset_index`. Do not create a separate user-facing
character-inventory project. A small `characters` subcommand with explicit
identity-oriented semantics is preferred over changing `list` (currently a
product-unit query) into an incompatible mixture of rows and products.
The exact spelling can follow the existing CLI style. Implement and document
a small set of commands of this shape:

```bash
python3 scripts/asset_inspector.py characters summary
python3 scripts/asset_inspector.py characters inspect solid_snake
python3 scripts/asset_inspector.py characters inspect authority_general
python3 scripts/asset_inspector.py characters list --where unconnected --published
python3 scripts/asset_inspector.py characters list --where unplaced
python3 scripts/asset_inspector.py characters list --where missing-hall
python3 scripts/asset_inspector.py characters list --where unpublished
python3 scripts/asset_inspector.py characters list --scope repository --json
```

These commands are implemented as shown (`unregistered` became the
`unconnected`/`unpublished`/`alternatives`/`support`/`unclassified` design
buckets). They were proposed, not present at the reviewed commit. Choose one
coherent vocabulary, then update the examples to match what is implemented.
Give `inspect` both exact character identity and exact generator/product
lookup; support a name search for discovery. On multiple matches, return a
compact list with the type and owner of each match. Do not silently pick one.
Do not require the caller to know whether `solid_snake` is a generator target
or a character ID. Support scope/pack selection, a small result limit with
total count and an explicit continuation or full-output option, and stable
JSON for scripting. Always report partial/unknown coverage even for zero
results. Normal incomplete authoring should not be a nonzero exit status;
invocation/tool failure can be. A weak agent should not need to read a 3.6 MB
report to answer a query about one character.

Keep terse default text and JSON views. Show the exact source and next useful
command for a result; put deep art/actions, detailed dependency lists and
history behind explicit queries. For example, the essential facts should
fit into a screen:

```text
solid_snake (character; Mary-O provider; namespace mary_o_demo)
  Catalog: game/ambition_demo_mary_o/assets/data/character_catalog.ron
  Generator: solid_snake [source link]
  Selected art: sprites/full/solid_snake_spritesheet.ron [publication state]
  Known gameplay: magical_starlight_square (NpcSpawn)
  Hall: seated, hall_of_characters
  Construction: [owner evidence or unknown; not a spawn guarantee]
  Scope: full hosted; evidence: [which sources were read]
```

This is illustrative output, not a specification of every field. Never
fabricate the values in brackets. For an unmatched target, include the
candidate intent, reason and useful action, rather than immediately saying
"register a producer" or "register a character". For a draft, show the draft
source and selected existing owner separately. Exact IDs should resolve even
when case, display label or artist metadata differ.

### Editor migration

- Make Characters show the full hosted roster by default. Include provider
  filter and clearly labeled scope. A partially unavailable provider must
  not empty the roster from other available providers. Retain access to the
  detailed catalog evidence, review history, forms, parts, animation and
  lineage views. Keep named generated/published designs without catalog rows
  visible in a separate discovery/backlog view or filter, not fake catalog
  identities that can be edited as registered rows.
- Read character facts from D1-D3, using the same joins as CLI. Show whether
  an unlinked product is a possible new design, replacement, support art, or
  unresolved. Show actual Hall and known non-Hall usage and the reason for
  an absent seat. Prefer the existing Inventory/Characters surfaces over
  another complex navigation hierarchy. Use the same terms in CLI and UI.
- Migrate the single-pack assumptions in `sources`, `inventory`, `role_tags`,
  `chronology`, `catalog_page`, preflight context, server watches, edit routing
  and browser controls as needed. Separate a browse scope from an action
  scope: the preflight and character edit must select the actual pack of the
  requested identity. Use the exact declared source when editing; do not
  always open Ambition's catalog. Preserve namespace-qualified review keys,
  original source locations and the existing revision/transaction semantics.
  Do not make the full-host browse scope an instruction to regenerate every
  provider's missing art. Keep the existing explicit single-pack commands.
- Invalidate/refresh the right report when a provider's declared source,
  selection, producer definition, selected publication or actual world/Hall
  changes. A normal edit should not require restarting the inspector merely
  to observe new registrations. Keep already available read-only art views
  usable if a compiler or provider is unavailable. Do not show stale data as
  fresh or silently drop a provider. Preserve the server's existing policy
  for explicit builds and rebuilds; quick CLI discovery never starts Cargo.

**Done:** the user can find Solid Snake in the Characters tab and follow his
Mary-O source and Magic/Hall references; the command reports the same facts.
A harmless edit to a non-Ambition catalog is routed to its owner and appears
on refresh. Existing reviews and single-pack preflight work. Use a fixture
for edits so that the live content is not changed just for demonstration.

## D5 - Keep discovery cheap; reduce integration work

**Required.** Measure before tuning. Design query cost around the requested
facts rather than around a full inspector build. Target ordinary warm exact
queries in a fraction of a second and cold roster summaries in a few seconds
on the development machine, where practical; these are goals, not hard test
limits. Record actual numbers and bottlenecks. Do not block the campaign on
an arbitrary timing threshold. Compare apples to apples: the same scope,
complete renderer environment, selected inputs and evidence, cold/warm cache
state. The source-only timing above is not a baseline for production pixels.

Use a small number of projections through existing owners:

| Query | Needed work | Not needed |
| --- | --- | --- |
| Identity roster / exact owner | Declared packs and catalog facts | Renderer imports, worlds, sheet scan, media, Git history |
| Generatable designs | Source product discovery and minimal intent metadata | Render, rasterization, complete freshness audit |
| Integration / Hall | Above as needed; selected publication index, known usage, exhibition decision | Decode PNGs, hash every payload, convert every world, draw thumbnails |
| Detailed art / preflight | Existing requested metadata/coverage or focused prepared room/assets | Repeated full-library work per provider |
| Deep freshness and integrity | Existing opt-in owner operations | Running them by default in character discovery |

Select only necessary projections for each command. Split the catalog export
from the recursive sheet and room inspection in `art.rs::describe`. For the
full editor report, assemble selected character facts before scanning shared
sheet roots, not one global scan per provider. Prefer existing owner caches,
publication selection identity and ordinary source input stamps. Key by scope,
source/binary protocol and relevant input set; reuse unchanged pack/source
products. Do not add a universal incremental build system. Do not hash media
or revalidate immutable publication merely to prove cache consistency. Do
not recursively stat every PNG to answer a roster-only query. If a lightweight
source/selected-index reader can serve the request, do not run full `products
inventory`, preview metadata inspection, `asset_scope` room lowering, Git
chronology or a full browser index build. Explicit refresh can discard the
cache. Use existing content-check build instructions if a required executable
is unavailable; return partial evidence or a clear remedy without an implicit
Rust build. Investigate discovery warnings that cause false absence claims;
fix owner metadata/discovery if straightforward, but do not classify all
legacy products merely to force `complete: true`.

### Help the author act on a finding

Provide a focused next-action path using existing tools. For a genuinely new
named design, expose its generate command, source, known actor metadata,
manifest path and existing registration draft if present. For a registered
character without a body, describe which existing construction route/field
is known and link to an equivalent authored example. For a missing seat,
show the actual Hall decision and the normal generation command. For unused
replacement art, show the current selection and candidate, without applying
it. For a missing generated asset, point to the existing focused generation
or preflight command, not a full regeneration.

Investigate the renderer's actor sidecars, chargen `game` metadata and
`character_drafts`. If a useful draft cannot already be obtained, add a small
explicit opt-in draft operation using those existing facts and the appropriate
schema owner. It should produce a proposed row or focused source edit for
review; never auto-register, infer combat balance/lore, require the draft to
render, or overwrite an existing row. Omit unknown values or label unresolved
choices. Demonstrate on a genuinely unregistered named target selected from
current evidence (Foldweaver only if still applicable); write the example to
scratch output and do not commit a game registration. If the existing draft
workflow already provides equivalent functionality, document the supported
command rather than building another. This bounded investigation/assistance
is required; bulk authoring of drafts or automatic registration is not.

Physical reorganization is not a prerequisite. Give authors a character-
centric view that points into existing owner files. Move a source only if
there is a concrete duplication/ownership problem, an existing plan allows
it, and the old consumer can be retired. Keep provider independence and the
renderer as a separate reusable project. Do not move every character into
one folder, merge packs, require per-character manifests, or centralize art
and gameplay into one schema to make grep easier.

## D6 - Documentation, behavioral evidence and closure

**Required.** The new query must be easier to find than a catalog filename.

Write a short task guide in `docs/recipes/` (or the existing appropriate
owner guide). Keep the primary workflow to one screen. Link to the supported
commands from `tools/ambition_editor/README.md` and the existing navigation
entry for character authoring. Add a concise pointer in `AGENTS.md` if the
current routing cannot find it. Update the existing generated navigation
sources through their supported generation command rather than checking in
new indexes or duplicating the guide in several files. Remove superseded
instructions, including claims that the default Characters view covers only
Ambition if that is no longer true.

The guide must distinguish target IDs, actor hints, character IDs, pack
namespace, runtime provider, selected manifest, published members, actual
known usages, Hall selection and seating, and construction availability.
Show how to query exact identities, choose scope, handle ambiguous results,
interpret incomplete evidence, and follow an owner/source to an edit. Keep
the principle simple: when an observed character contradicts a negative
search, question the search scope and query the owner; do not invent a
fallback explanation. Do not require an agent to read this whole campaign
to use the finished tools.

Prefer focused existing behavioral tests and small fixtures, extending them
only for changed user-facing behavior. Useful owners are:

- `tools/ambition_editor/tests/test_inventory.py`, `test_asset_index.py`,
  `test_content_edits.py`, `test_preflight.py`, `test_character_preview_browser.py`;
- `tools/ambition_ldtk_tools/tests/test_generate_hall_of_characters.py`;
- the existing Rust content CLI, provider catalog assembly and prepared-cast
  tests for the actual exported facts.

Exercise a two-provider fixture with a shared art product, a differently
named identity, a draft outside the manifest, a part/form, a standalone
provider and one unavailable input. Demonstrate source-only behavior,
partial coverage, correct edit routing, and publication selection changes.
Verify the Hall decision/output behavior on the existing fixture and a
representative real roster; keep actual gameplay and dialogue unchanged.
Check that a roster-only query works without generated art, a game launch
or a full world/sheet export. Verify focused preflight still uses its
intended scope. A normal source edit must be discoverable on the next
appropriate refresh. Do not add a permanent source-shape guard, roster
count assertion, exhaustive asset census test or test that launches the
whole game just to answer an inventory question. Run the existing required
checks appropriate to the touched owners, not the entire workspace test
suite for each documentation change.

### Weaker-model exercise

Use a new context or a separate smaller-model agent if one is available.
Give it the finished short guide, the normal repo agent instructions and the
following task, not the implementation details or an answer key:

> Find named character designs that we can generate but have not connected
> to the game. Separate published designs, unpublished designs, alternate art
> and support products. Identify characters with no known non-Hall use,
> and characters absent from the Hall, with reasons. Explain why Solid
> Snake and George Boo'l can appear in the game despite misleading names
> or an apparent missing catalog entry. Identify what to edit to integrate
> one genuine missing candidate; do not actually register it.

Assess the answer against the current owner-backed inventory, not frozen
counts from this document. In particular, the agent should not register
Solid Snake a second time, conflate the General's alternate artwork with a
new identity, claim the spectral-pulse action set is a character, or infer
absence when its discovery is partial. It should identify the source it
would edit and distinguish the actual Hall from the predicted roster.
Record which commands it used, what was still confusing, and any tool/guide
improvements made as a result. Run the exact same short queries yourself
as a control. If Qwen or another local model is unavailable, do a fresh
context walkthrough or a manual exercise using only documented commands;
state that no real weak-model evaluation was performed. Do not add a model
service dependency or permanent evaluation infrastructure. An evaluation
failure is feedback for the discoverability design, not a content error.

## Execution sequence and scope control

This is a focused cross-owner campaign, not a single patch. D1 unlocks
D2-D3; D4 integrates their common facts. Do the necessary cost measurements
and cheap-query split as part of implementation, not after building an
expensive interface. Finish D5 assistance and D6 documentation/evaluation
before handoff. Each phase should land usable work and remove replaced
paths when the replacement covers their semantics. A reasonable scale is
several implementation passes or one sustained Opus campaign; actual work
will depend on how much provider/schema wiring needs extraction. Do not
spend a campaign on an ideal universal content graph if a small reusable
projection suffices. The minimum viable campaign is not just a script that
joins RON stems. It includes the hosted scope, source-aware design and
usage distinctions, read-only Hall decisions, usable CLI and browser, safe
owner-specific action routing, cheap queries, and the task guide.

Keep a concise progress section here while working; add receipts with the
actual commit and remaining issue, following `docs/planning/README.md`.
Do not modify the sole execution queue unless the maintainer requests that
coordination. If a deeper reorganization or a new runtime facility would be
required, use available evidence to give a truthful narrower answer and
record the residual; do not make that larger project a blocker. Do not
quietly drop any of the required user-facing capabilities. No approval
prompt for ordinary implementation choices. Work in the assigned checkout,
respect other agents, commit the relevant changes and update submodule pins
as required by `AGENTS.md`. Attribute commits to the actual implementation
model, not the model that wrote this plan.

### Closure report

Report these items in a concise receipt and the handoff:

1. Supported commands and the exact scopes they select, with short actual
   output for the Mary-O cases, George Boo'l, the General, a part/form and
   a genuine missing or unresolved candidate.
2. A current census summary and its evidence limits; list the most useful
   integration candidates without registering them. Separate unlinked art,
   unused alternatives, no-known-gameplay-use, absent Hall seats and
   construction blockers. Do not present uncertain cases as defects.
3. Which duplicate discovery/selection paths were removed, which owner
   remains for each fact, and any remaining justified separate paths.
4. Cold/warm query timings with environment and input scope, and the actual
   work avoided. Confirm no new game startup cost, publication requirement,
   generation obligation or permanent validation gate was introduced.
5. Editor and Hall behavior checked, existing tests run, real model exercise
   or its limitation, docs updated, and remaining blockers/uncertainty.

The primary success measure is that a weaker agent can discover the correct
facts and act on them without reconstructing the engine's composition model.
The secondary measure is simpler and cheaper authoring infrastructure, not
more checks or a larger catalog of rules. Leave the game free to construct
interesting combinations that the inventory author did not anticipate.
