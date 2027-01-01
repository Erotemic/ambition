# Character authoring package

**State:** the ownership rules are current. No field has a named bypass, so no
migration is open.

## Goal

A character's authored facts should be discoverable as one coherent package,
while engine/ruleset capabilities own the schemas and runtime meaning of the
facets they understand.

The rule is:

> Character-specific values live with the character. Reusable semantics live in
> engine/ruleset capabilities. A game selects supported facets; it does not
> rewrite the character after registration.

This is an ownership and authoring boundary, not a universal character ontology.

## Current architecture

The repository already has important pieces of the target:

- `PreparedCharacterDefinition` is the resolved immutable runtime-facing
  character definition. It carries body facts, hurtboxes, abilities, autonomous
  policy, authored movesets, presentation references and validation results.
- standing height is a catalog fact of the character; art quality scales
  presentation and never changes gameplay height
  (`quality_change_keeps_each_character.rs`);
- ordinary Smash move repertoires are character-authored `MovesetContract`
  values rather than one shared fighter kit;
- `ambition_characters::smash_fighter::SmashFighterFacet` is a typed,
  `deny_unknown_fields` platform-fighter facet with content-pack validation and
  runtime lowering;
- the Smash content pack selects a character's fighter facet without making the
  engine own that named fighter;
- prepared-content validation records which vocabularies were checked and which
  authored references failed, rather than dropping that information after
  preparation.

The first facet is intentionally incomplete as a universal representation. Its
module explicitly does not absorb the ordinary authored repertoire merely to
make every fighter fact use one file format.

## Ownership model

### Character authoring owns

- stable character identity and authoring context;
- character-specific body/presentation source;
- character-specific authored moves and geometry, including semantic
  landmarks (hands, muzzle, feet, head, held-item sockets, weapon grips,
  rider/mount anchors, contact points). Landmarks are optional package slots
  that simulation and presentation both read; see
  [`runtime-rigged-sprite-animation.md`](runtime-rigged-sprite-animation.md#semantic-landmarks-q41)
  (Q41);
- character-specific VFX/SFX references or recipes where they are genuinely
  part of the character's identity;
- ruleset-specific facet values such as platform-fighter capture/body policy;
- source provenance and review artifacts.

### Engine/ruleset capabilities own

- schemas and semantic meaning;
- validation and lowering;
- runtime types and simulation behavior;
- content compatibility/fingerprint rules;
- generic authoring primitives and diagnostics.

### Game/provider composition owns

- which characters/facets are admitted;
- which capabilities are installed;
- match/world policy and participant assignment;
- bindings between provider content and the current experience.

A game should not become a second character database.

The character's source can span SVG, motion, procedural code, and gameplay
facets while remaining one discoverable package. The
[sprite tool design](../../../tools/ambition_sprite2d_renderer/docs/design.md) selects the
upstream sprite boundary: SA1 identifies editable source and disposable
projections; SA2 resolves motion units independently of raster size. A shared
pose edit must name the other bindings it affects. A rig editor must not
silently write a generated projection as if it were that source. Neither
packet moves combat semantics into the sprite submodule or makes motion IR
mandatory for procedural characters.

[Composable actor resources](composable-actor-resources.md) applies this same
ownership split to resources. Character authoring can state which optional
resources a character has. A capability owns the meaning of a resource role and
its fill/spend policy. Composition binds the capability role to the character's
resource. The final prepared actor/resource composition carries the resolved
layout and bindings; runtime systems do not search authored names again.

## Rules for a change

### A1 — migrate a field only when it has a named bypass

Before you move another fact, find a concrete character value that has one authoring source
but is authored again, patched or derived again at game or runtime composition. Search two
ways: who writes a character fact that they do not own, and which character facts does
construction derive again. A geometry fact has three parts (collision size, render quad and
quad offset); to close one of them is not to close the seam. A slice names the current
source, the duplicate road to delete, the target owner, the preparation path and the test
that proves the old authority is gone.

No named bypass is open now. These are not residuals: a demo mechanic keyed on identity
(Mary-O's power tier), a character that sets its own facts where it is constructed, and a
fighter that authors no body and plays on the ruleset body. A stand-in can keep an
incomplete kit (Q89).

Rules that completed slices established:

- A room demands a character, and the sprite table keys a sheet, by character ID only.
  ⛔ Do not restore a display-name lookup or fallback.
- Height comes from the catalog's standing height. Weight comes from the fighter facet.
- A body that a sprite authors is constructed through the same geometry call as the pose
  pass.

### A3 — preserve one preparation authority

There is one published `PreparedCharacterDefinition`. Nothing downstream derives it again from
a parent, a patch or a name search. A new serialized facet defines its schema version and
compatibility before it becomes a public format.

Preparation keeps a decision until the native owner has used it. No consumer rebuilds a
decision from the absence of a derived field. Invalid required data refuses admission, and an
explicit absence is a valid authored choice.

## Shared versus ruleset-specific facts

Standing height has enough evidence to be a shared character fact. Other facts
remain ruleset-specific until multiple consumers prove shared semantics:

- physical mass/weight;
- locomotion hull policy;
- default movement tuning;
- intrinsic capabilities versus ruleset grants.

Do not generalize those merely because several games use the same character.

## Do not pre-generalize

Do not introduce, without a concrete customer:

- one universal character file;
- one universal rig or animation model;
- one hurtbox model every game must consume;
- one physical `mass` with universal gameplay meaning;
- one repository per character;
- runtime Python dependencies;
- a general sampled vector-field attack representation;
- a full-roster flag-day migration;
- a graphical editor that duplicates unresolved semantics.

## Falsifiers

The boundary is wrong if any of these become necessary:

- a game-owned table rewrites ordinary character facts by character id;
- authoring tooling must define runtime simulation semantics;
- importing a character forces installation of every facet the character has;
- authoring one ordinary use of an existing mechanic requires editing unrelated
  engine registries;
- migration leaves two independent live truths for the same character fact;
- abstraction reduces expressive character-specific mechanics in order to make
  the data look uniform.

## Second homes

For a field of `PreparedCharacterDefinition`, ask whether the character catalog
holds the same fact, and whether a disagreement is reported.

| Field | Second home | State |
| --- | --- | --- |
| `kit`, `death_traits`, `mount`, `id` | None | One authority |
| `provider` | The catalog's owner map | One authority. `ProviderDisagreement` checks the map |
| `sheet` | The catalog row's sheet and manifest | Two authorities. `SheetDisagreement` watches them |
| `autonomous_profile` | The catalog's named profiles | One resolution, in preparation |
| `movement_tuning`, `motion_model` | The catalog row | One authority. Preparation folds the row in |

- The wear road reads the prepared cast only, with no fallback. A body that is
  told to wear an unknown id keeps its previous character (Q103).
- Before a field moves, list its readers with
  `scripts/measure/measure_field_readers_by_seal.py PreparedCharacterDefinition`.
  The last member list is `dev/prepared_definition_members.json`.
- `ambition_app_tools` writes several fields into the moveset bundle, which has a
  schema id. A move of such a field changes a versioned schema.
- Preparation keeps the name of only the provoked policy
  (`provoked_profile_id`). A named autonomous policy then looks like an inline one.

## Definitions, preparation and live actors are different responsibilities

Authoring schemas and immutable definitions do not own live actor query and mutation. Body
builders combine prepared definitions into a body, and brain policy and move execution read
them during simulation. For each migrated field name its author, prepared form, activation
boundary, runtime projection and persistent identity. Mechanical geometry never derives from
the resident texture quality. Shape and profile differences are policy, not a reason for a
separate player actor. The pure-compiler and portable-artifact work is in
[fast iteration](fast-iteration-implementation.md).
