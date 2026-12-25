# Capability linking and prepared facets

**State:** IN PROGRESS. L1 and L2 are in source. L3 and L4 have open parts.
Nobody has selected them.
**Related owners:** [composition](capability-and-runtime-composition.md),
[content generations](content-generation-and-reload.md),
[actor effects](actor-effects-and-modifier-composition.md),
[actor resources](composable-actor-resources.md) and
[public SDK](public-sdk-1.0.md).

## Decision

A game composition is a linked set of domain contributions. Each owner supplies
its authored vocabulary, its prepared values and its native interpretation.
Preparation resolves their relations before a body or session uses them. Keep
the content compiler, native plugins, typed construction and the hidden-candidate
publication. Do not add a second registry beside `SchemaRegistry`.

## Keep four questions distinct

| Question | Owner |
| --- | --- |
| What can this executable provide? | Cargo features and linked code |
| What did this App install? | The native composition |
| What does this experience need, or this room permit? | Game and room rules |
| What can interpret this authored value? | The selected domain's offers |

The relation is many-to-many. A tool can understand a schema and not install its
service. Diagnostics keep the cases apart: unknown, not built, not installed, not
permitted here, and invalid input.

## Link one selected generation

| Stage | A failure leaves |
| --- | --- |
| Declare: definitions, typed imports, unbound fragments | The active generation unchanged |
| Aggregate: each owner's fragments, with a conflict policy | No partly combined value that can run |
| Link: values bound to the selected imports, rules and mechanical asset facts | No value with an unresolved required reference |
| Admit: the installed services can interpret the values | The previous session and generation unchanged |
| Activate: one publication of the hidden candidate | The old selection or the complete new one |

### Inputs and identity

Linking reads one explicit immutable view: definitions, rules, installed offers
and the generation. It includes the versions of the sheet metadata that geometry
depends on. It does not read the catalog that is in `World` at that moment,
because an App can prepare a new generation while a session runs the old one.

| Binding time | Result |
| --- | --- |
| Content preparation | Linked definitions in one admitted generation |
| Body construction, or a change of equipment, form or ruleset | A specialization for that body. It does not change `ContentEpoch`. |
| Simulation read cut | Current permission, amount, hold and cooldown |

Keep source location apart from mechanical identity. A moved file changes a
diagnostic; a changed hurtbox changes the mechanical digest. A cycle of names is
legal. A cycle of computed values needs a domain rule or a refusal.

## Prepared facets follow semantic owners

Combat prepares the action repertoire, a resource owner prepares pools, a mount
owner prepares mount terms. They share the character and the generation key, not
one growing struct and not a generic property map. Current eligibility is read at
its simulation cut; do not store a permission of this tick in a facet. Keep a
prepared value while live state or rollback history can refer to it.

### Candidate inputs without a universal field bag

An owner contributes its prepared candidate value to the generation and gives a
typed view to the consumers. The coordinator sequences validation and
publication. It must not gain a new catalog field for each capability, and
`PendingGenerationInputs` must not become a map of `Any` services. Start with
explicit typed fields in the selected native composition.

## Native services contribute a complete contract

A selected service brings its initialization, systems, milestones, state
declarations, preparation support, ports and retirement together. The extension
host lowers request reducers in installation order, so a change of order can
change gameplay. Replace a hidden order with its real prerequisite; do not sort
by name.

## Dependency direction

`authoring and link tools -> domain value contract <- native execution adapter`

Both sides use one validator. Extract a package only for an independent consumer,
a supported absence or a measured rebuild benefit. Do not move all schemas into
one foundation crate.

## Bounded implementation slices

### L1 — One owner compiles the equipped action repertoire

`PreparedCharacterDefinition::scale_moveset` is the one place that applies a
character's scale. It is all or nothing: one bad facet refuses the whole scale,
so a body never uses one game's damage with another game's verbs. `WornKit::of`
is the only compiler of the kit. The body reads the cast of its session
(`SessionCast`), not the published cast.

#### Select attack families before materializing moves

`effective_repertoire` selects the source of each family (identity, winning
equipment grant, or the hand) and then builds only the selected families. Keep
these laws:

- Replacing one family does not change the bindings, geometry, timing or scale of
  the other. A move that a retained verb uses survives.
- An explicit empty slot is an answer. It does not expose the inherited charge.
- Equal numbers do not erase a change of source.
  `charge_stream_owns_the_press` decides who owns the press, and input, prompts
  and readiness all ask it.
- To let go of an item computes the earlier choice again from durable inputs.
- A rebuilt table does not cancel an accepted charge, buffered shot or refire.
- A character's scale interprets its own table. Do not apply it again to a weapon
  or equipment move.

**Open:** show that an equipment change leaves `ContentEpoch` unchanged. The
geometry half of
[CLIP3](../demos/smash-expressive-fighter-poses.md#clip3--preserve-source-motion-under-ruleset-retiming)
stays with its owner.

### L2 — Link one candidate across two mechanical owners

A candidate that changes a moveset and a catalog row publishes both or neither.
Construction reads the admitted cast, so a body cannot mix two generations. A
candidate records the mechanics digest of the sheets that it was prepared
against, and activation refuses it if that digest changed. A sheet change that
only moves frames does not refuse.

### L3 — Make one installed service an honest optional contribution

Cutscene playback is the example: one plugin brings its whole contract, and
`unoffered_content_capabilities` decides both the installation and the admission
of its content. Playback publishes `SceneHold` and `ScenePresentation`, so its
readers do not link the cutscene crate.

**Open:** a room's `entry_cutscene` and a cutscene volume are authored in the
world, not in a pack. A composition without playback does not refuse them. Do this
when a shipped game leaves playback out.

### L4 — Prove the selected compile closures

**Open.** For each real cut, use an independent manifest outside workspace
feature unification.

| Consumer | Question |
| --- | --- |
| Minimum body and world | Did the omitted service leave, and its path through construction? |
| Combat | Can it run without named bosses or authoring tools? |
| Schema and link CLI | Does it avoid the ECS adapter? `ambition_engine_schemas` imports full capability crates today. |
| Portable procedural module | Is it free of the host and of Bevy? |

A smaller graph proves absence. It does not prove a faster build.

## Acceptance

Consumers know less: one owner compiles each facet, linked values carry their
resolved imports, a new capability adds no field to each constructor, and an
omission leaves no dummy catalog.

## Forbidden regressions

- No universal property bag or central enum of all domain schemas.
- No service locator during a simulation tick.
- No generated type for each combination of capabilities.
- No merged actor state for health, equipment, movement and effects.
- No lifecycle transaction beside hidden-candidate publication.
- No crate-splitting campaign before a real consumer improves.
