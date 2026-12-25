# Inspection, diagnostics and workbench

**State:** OPEN. Machine-readable inspection has priority. A graphical editor
does not. Nobody has selected this program; a customer pulls each piece.
**Capability bar:** [`godot-class-2d-capability.md`](godot-class-2d-capability.md).

## Goal

The engine explains itself. An agent or a person can learn the current runtime
and content state without repository archaeology or a set of unrelated debug keys.
The product is structured introspection: facts that a tool can query and compare
without a screenshot. A later graphical view reads the same facts.

## Authority is distributed; discovery is composed

- **Rejected:** a central runtime census of every domain that each new domain
  must edit.
- **Required:** each domain owns its meaning and contributes read-only
  descriptors to a composed index. Nothing in the index is authoritative.

## Static contracts before live inspection

Source reading is a supported way to understand the engine. A runtime inspector
explains one execution. Make the declaration carry the meaning:

- a work gate is distinct from the subjects that its writer can change
  ([SC1](capability-and-runtime-composition.md#sc1--select-rule-subjects-inside-the-work-gate));
- a strike and each contact keep their move origin
  ([combat](../../systems/hit-reception.md#origin-of-a-strike));
- an animation role names its source row before the dense lookup
  ([rig binding](runtime-rigged-sprite-animation.md#bind-semantic-roles-to-named-source-rows)).

A static index states which roots and syntax it read. Do not report unseen code
as absent ([A2](authoring-and-tools.md#static-source-coverage)).

## Current surfaces

- **`[census]` lines**, with `AMBITION_PROFILE_CENSUS=1`, on stderr. They cover
  the machine (entities, schedules, draws, phases) and the world (`rooms`,
  `verdicts`). A census prints a row for an absent state, so absence is visible.
- **Structured why-not.** A condition that is not satisfied reports the term, the
  object and its observed state (`WhyNot`). `check_absence_contracts.py` enforces
  it.
- **`AuthoredVerdictLog`**, a bounded ring of each authored question and command.
  A composition that wants it inserts the resource. Rules:
  - An invocation is `(id, args)`, not `id`.
  - Nothing in the simulation reads it. The order of entries from different
    systems is not deterministic, so assert on contents.
  - It is not rollback state, but it is not independent of rollback. The timeline
    plugin replaces the batch of a resimulated frame and marks confirmed frames.
- **Geometry.** [`docs/systems/developer-tools.md`](../../systems/developer-tools.md#authoritative-geometry-observations)
  owns F1 and the same answers headless. It reports the effective query geometry,
  not only the authored geometry.
- **Moves.** The [moveset observatory](../moveset-inspector.md) owns combat
  comparison.
- **Tools:** `scripts/agent_query.py`, `scripts/ecs_inventory.py`,
  `scripts/measure/non_ecs_inventory.py`, `scripts/measure/core_import_census.py`.

## Open work

Add a surface when a real diagnosis needs it. The questions that have no
structured answer yet, or only a partial one:

- Which definition produced this body or item, and why was a reference rejected?
- Who controls this body, which view observes it, and why does it have this
  capability?
- Where is this persistent object, and which room owns it?
- What did this character observe, and why did it choose this action?
- Which capabilities and providers are installed, and what do they need?
- Which generation is active, and why was a candidate refused? Read the owner's
  status ([generation and reload](content-generation-and-reload.md)), not a file
  time or a cache entry.

A failed operation reports its authority, subject, source field, rejected
precondition and stage.

Open design questions: reflection, typed inspectors or both; a query interface or
report files; how much history to keep; what a shipping build can afford; which
parts are generic enough for their own Bevy crate.

## Acceptance

An agent diagnoses a failed gameplay, content or build task without reading
private modules first. Structured answers exist for installed providers and their
dependencies, provenance and unresolved references, live session and entity state,
cause and why-not, rollback participation, build or preparation failure, and
performance attribution.

## Forbidden regressions

- No inspector that needs each internal type to be public.
- No second catalog that claims support for a handler which nothing installed.
- No arbitrary `World` mutation as an authoring interface.
- No diagnostic front end with its own combat or geometry model.
