# ADR 0001: Use a layered repository knowledge base

## Status

Accepted and updated 2026-10-26; decision records are revisitable.

## Context

Ambition has code, ADRs, concept docs, recipes, active brainstorms, historical notes, dev journals, benchmark questions, and generated indexes. Older migration notes were competing with current guidance, and redirect stubs made `docs/` noisy for agents.

## Decision

Use this hierarchy:

1. `README.md` and `AGENTS.md` route the reader.
2. ADRs record durable architectural decisions and must stay modern.
3. `docs/planning/README.md` records the state of planning (amended 2027-01-01); `docs/planning/` records proposals, experiments, execution selection, and open questions.
4. `docs/concepts/` records durable terms, invariants, edit protocols, and validation anchors.
5. `docs/systems/`, `docs/recipes/`, `docs/tools/`, and `docs/mechanics/` contain current focused docs.
6. Design idea incubation lives in the separate private story repository, not in this repo. Most agents have it as a sibling checkout; builds, tests and scripts must not depend on it.
7. `dev/` stores engineering memory: postmortems and benchmark traps.
8. `.agent/` stores generated indexes.
9. Git history stores historical evidence (amended 2026-12-23).

Delete redirect-only stubs instead of keeping compatibility clutter. If an old note still matters, rewrite it as a current doc; otherwise delete it.

## 2026-10-26 amendment: evidence and decision precedence

An ADR records the rationale and status of a decision; an **accepted ADR is not irrevocable**. A maintainer may reopen even a previously explicit ruling. Treat an agent-authored plan, roadmap priority, or ADR assertion as a hypothesis until its claimed authority and source evidence are established. A previously accepted design is evidence of why an implementation exists, not an independent user constraint.

Separate in every architectural review:

- **Explicit maintainer requirement:** a statement the maintainer actually made; record its scope and distinguish firm constraints from tentative preferences.
- **Observed implementation:** a claim tied to current source and tests, with a date or revision; it may become stale.
- **Selected decision:** an accepted design, including alternatives and the conditions for revisiting it.
- **Proposal or experiment:** an open technical choice; documentation does not authorize code changes or imply feasibility.

When new evidence or maintainer direction contradicts an old ADR, amend or supersede it *in place* and update linked planning rather than layering an unacknowledged contradiction. Correct implementation-status claims before using them as a planning premise. The pages in `docs/planning/queues/` select the work; a proposed ADR or research plan does not silently enqueue a refactor.

New proposals [ADR 0035](0035-distributed-multiplayer-without-required-services.md) through [ADR 0039](0039-evidence-based-crate-boundaries.md) record the 2026-10-26 architectural reassessment. Their proposed mechanisms do not change the shipped system by virtue of being written.

## 2026-12-16 amendment: design incubation moved to the story repository

`docs/brainstorms/` was removed from this repo (commit `b0e6929d35`). Design idea incubation now lives in the maintainer's separate private story repository. Most agents have it as a sibling checkout, but some machines do not, so references to it are descriptive, never path links or build steps. Decision item 6 is amended in place per the in-place amendment rule above.

## 2026-12-23 amendment: retired directories

`docs/current/` and `docs/archive/` no longer exist. Items 3 and 9 are amended in
place. Delete a superseded document; Git history is the record.

## Consequences

Agents should read less by default and trust current docs more. Maintainers should actively prune stale docs instead of preserving every old plan at a live path.

## Current implications for agents

- Keep live docs routed and token-efficient.
- Delete redirect-only stubs instead of preserving flat-doc clutter.
- Delete stale plans. Git history is the record.
