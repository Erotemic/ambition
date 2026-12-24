# Authored techniques: installed support, checked flow and activation

**Scope:** move-scoped technique admission and execution: installed support, the
effect-reference traversal, `TechniqueFlow` version 1 and revision activation. It does not
define an encounter or dialogue sequencer.
**State:** built (packets A11 and A12). One item is open: A11c, which waits for the first
authored technique that a game ships through the reload road.
**Related:** [authoring and tools](authoring-and-tools.md), [extension model](extension-model.md).
Move-contact attribution (`landed_hit`) is a different subject, in
[`queue.md`'s A12 row](../queue.md#a12--finish-move-contact-attribution-and-reflection-identity---done-2026-09-19).

## Decisions

- An authored move becomes executable only after it is checked against the
  selected capability profile. The typed installation that supplies a
  technique handler also supplies its support declaration. Omitting a parameter
  schema cannot make a misspelled key valid.
- `TechniqueFlow` version 1 is a bounded, acyclic, move-local program. Its
  cursor and contact latches belong to one `MovePlayback` occurrence. It emits
  requests to existing domain owners and never owns body, projectile, capture or
  item state. No dynamic code loading, component access, recursion, blocking
  model calls or service lookup.
- Rejection preserves the last-good prepared definitions. A different
  mechanical revision activates at an explicit session or reconstruction
  boundary. No live arbitrary-world replacement.
- Trusted Rust providers are trusted code. A typed installer does not sandbox
  them.

## Trust levels and pipeline

| Input | Guarantee |
| --- | --- |
| Authored data and bounded `TechniqueFlow` | Passes structure, installed-support, parameter and reference validation before activation |
| Native Rust provider, validator or handler | Has application privileges; reviewed and tested, not proven safe by metadata |

```text
source decode and domain expansion
    -> collect final authored reference sites
    -> bind to a frozen installed-support profile
    -> structural + semantic validation
    -> checked flow / technique representation
    -> candidate prepared character or content revision
    -> headless fixture and review receipt
    -> explicit activation at a supported lifecycle boundary
```

Raw decoding can happen before App composition. Installed-profile validation
cannot: the support set exists only after selected capabilities declare it.

## Installed support

`ambition_entity_catalog::TechniqueSupport` is the pure authority. `declare`
refuses a second claim on a key and reports the key and the claimed owner; it
never compares check functions. The composition's table is
`InstalledTechniques` (`ambition_combat::technique`).
`combat_schedule::install_technique` adds the handler system and declares its
key in one call. `game/ambition_app/tests/installed_techniques_are_declared.rs`
asks the built app.

Refusals are distinct: unknown key (`TechniqueRefusal::Unknown`), unsupported
site (`WrongSite`), invalid parameters including non-finite numbers
(`BadParams`), parameters on a paramless technique (`UnexpectedParams`). A
disabled capability is `Unknown` by construction. `admit_at` refuses `NaN` and
infinities before any declaration's own predicate, because RON hydrates them and
a non-finite value poisons rollback-canonical state permanently. A domain rule
lives in one `problems()` that every authoring road reads.

`ParamSchemaRegistry` still exists in `ambition_entity_catalog`. It is not the
admission authority.

Rules:

- Paramless means the canonical empty parameter map, not ignored fields.
- Duplicate keys fail even when metadata matches. No last-write-wins, no
  function-address comparison. A replacement implementation is an explicit
  composition choice that omits the original offer.
- Freeze support before semantic preparation. A capability change makes a new
  profile and requires revalidation.
- A discovery catalog may describe available but absent capabilities; only the
  installed set authorizes a call.

## One exhaustive effect-reference traversal

`MoveSpec::effect_refs` returns every authored `EffectRef` with its
`EffectSite` path: `windows[w].volumes[v].on_hit`,
`windows[w].sustain_effect`, `events[e].kind`, `flow.nodes[n]`. Every level
destructures without `..`, so a new field is a compile error at the walk.
`admission_refusals` joins the walk to the installed table, and
`activate_staged_revision` refuses the whole candidate. The same traversal feeds
admission, forward and reverse references and discovery. Do not keep a second
list of effect-bearing fields.

Validate final expanded moves and keep prefab and override provenance. A
technique schema declares no nested references or enumerates them with paths.
Three parameters name another definition: `SummonRideParams::character_id`,
`DropBombParams::item_id` and `PlaceMineParams::item_id`. Bound a move's
expanded reference traversal to 1,024 sites and depth 16. These are engineering
limits, not measured costs.

## TechniqueFlow version 1

### Admission rules

1. A present flow has 1 to `MAX_TECHNIQUE_FLOW_NODES` nodes, starts at node 0 and every
   node is valid. An absent flow is an ordinary timeline move.
2. Every transition is in range. Edges are `u16`, the cursor's own width.
3. Every node is reachable from entry when both branches count.
4. The reachable graph is acyclic, even when another branch reaches `Finish`.
5. Every `Wait` timeout is finite and strictly positive.
6. Every `Emit` passes the installed-key, site, parameter and nested-reference checks.

`TechniqueFlow::problems` enforces 1 to 5. Repeat windows repeat timeline actions. A
bounded repetition construct needs an iteration budget, not a back edge or a VM.

### Admission is the line between authored and prepared data

A published `PreparedCharacterRegistry` holds no move whose flow has a problem.
`admission_refusals` is the one check that the boot barrier, a revision and a candidate
catalog all call. The boot barrier withholds only the character whose move is refused. A
reload revision is refused whole, and the last-good cast stays. The refusal names the
character, the move and the rule.

Decisions (Jon, 2026-12-11), under one condition: no published move definition bypasses
preparation. Each moveset that can carry a flow comes from a prepared definition; boss
attack tables have no flow.

- No stored `CheckedFlow` type. It would split `MoveSpec` in two and add nothing while
  each road is the admission road. If a production road builds a `MovesetContract` with a
  flow from something else, add a prepared move table from character preparation.
- The move start copies its `MoveSpec`. The cost is about a microsecond for each start. The
  copy stays unless a profile of a real fight shows it.
- Prepared fields stay public to read. The registry lends only `&`, so a published
  definition cannot be edited.
- No prepared revision is pinned on the playback, because a reload refuses a rollback
  across it. A host that rolls back across a reload would need that pin.

The interpreter has a step guard equal to the checked node count. An exhausted guard is an
invariant failure: report it and cancel through normal teardown.

### Execution semantics

| Operation | Behavior |
| --- | --- |
| Emit | Emit once on entry through the move-effect lane; advance |
| Branch | Test the occurrence's latch snapshot now; choose one successor |
| Wait already satisfied | Take the success edge, even when the timeout is also reached |
| Wait timeout | Take the timeout edge only when the signal is not satisfied |
| Wait unresolved | Keep cursor and elapsed time; return for this tick |
| Finish | Mark the flow done; the timeline, recovery and cancellation rules still own the move |
| Timeline end | Tear down normally even if a `Wait` is unresolved |
| Interruption, landing cancel, owner retirement | Normal move teardown; no detached flow |
| Repeat window wraps | Timeline windows rearm; the flow does not restart |

`MovePlayback::finished()` is `t >= spec.duration_s`: the timeline ends the
move. A broken flow costs authored intent, not a trapped fighter.

Advance the wait clock once per move update with the effective proper-time
delta after charge and hold adjustments. Accrue, then follow instantaneous
nodes; every taken edge resets elapsed wait. Contact has priority over timeout.
Contact signals are latched per move occurrence; two `Wait`s on one latched
signal can both succeed. Do not clear a shared latch on read.

While a body is held, the flow takes no new continuation, but the contact latch and the
live contributions stay. A charge hold can have action time and no timeline time, so test
the two separately. See [body action execution](../../systems/body-action-execution.md#time).

### Delivery phases

Move and flow emission happen before hit resolution. A hit confirmed in
Resolve updates the latch and is read at the next eligible flow update, never by
a same-tick rerun. A handler whose phase has passed supports next-tick delivery
or refuses that site at preparation. An emitted operation that can outlive the
occurrence is either independently owned after acceptance or cancelled with the
occurrence, and it carries move-instance and owner identity. Do not add
projectile expiry, self-hit, control leases or named signals to the version-1
latch set.

## Candidate revisions and activation

A rejected edit leaves the active registry, its generation, the content binding and live
`MovePlayback` references unchanged. Build the candidate beside the active one. An
accepted candidate records its source, profile, mechanical identity, validation result and
preparation version. Existing moves keep the definition they started with until a
supported boundary. In rollback, a new revision starts a new baseline.

**A11c (open):** take one real provider-defined technique through edit, profile validation,
headless test, review and explicit session-boundary activation, and refuse a stale apply
base. Each stage has a witness in `game/ambition_content/src/reload_tests.rs`, but those
techniques are declared in fixture tables. The trigger is a game that ships such a
technique. ⛔ Do not make a demo only to be the customer. Use an existing authoring tool,
not a new CLI.

## Witnesses

| Acceptance row | Guard |
|---|---|
| invalid or uninstalled calls cannot publish | `prepared::admit_and_finalize_cast` withholds the refused definition |
| a flow the interpreter cannot run cannot publish | `prepared_tests::technique_flow_admission::{a_character_whose_flow_cannot_run_is_withheld_and_the_diagnostic_names_the_move, a_revision_with_a_flow_that_cannot_run_is_refused_whole_and_the_last_good_cast_stays}` |
| nested references resolve | `prepared_tests::{nested_references, held_item_references}`, `the_techniques_that_name_other_definitions_declare_that_they_do` |
| rejection leaves the generation unchanged | `a_refused_revision_leaves_the_active_generation_unchanged` |
| shipped flows keep their traces | `every_shipped_flow_still_runs_the_trace_it_was_authored_for` |
| `Finish` keeps recovery | `a_finished_flow_leaves_the_move_playing_out_its_recovery` |
| `Wait` does not extend the move | `a_move_ends_on_its_timeline_with_its_flow_still_waiting` |
| a late connect is not credited to the next move | `a_late_connect_is_not_credited_to_the_move_that_replaced_the_one_that_earned_it` (`connected` and `blocked` only) |
| an edge wider than the cursor is refused | `an_authored_edge_wider_than_the_cursor_is_refused_at_the_boundary` |
| the shipped composition withholds nothing | `the_shipped_composition_withheld_nothing_at_its_barrier` |

`close_preparation_barrier_without_admission` is
`#[cfg(any(test, feature = "test-support"))]`, and only dev-dependency rows
enable `test-support`. A shipping app does not compile the bypass.

Diagnostics carry a stable code, stage, provider and profile, source definition
and path, expected contract, observed value and revision, sorted by source,
site and code.

## Forbidden regressions

- No executable service locator: `InstalledTechniques` maps a key to a
  declaration; the handler is an ordinary system.
- No scan of raw RON for strings named `key`.
- No last-write-wins registration.
- Do not advertise sandboxing or resource isolation from the 256-node bound.
- A loaded or procedural technique provider installs the same parameter and
  reference contract as its native counterpart. It does not rebuild the
  interpreter or keep a second validation registry.
