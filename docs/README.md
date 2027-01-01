# Ambition documentation map

Use this page to choose the smallest trustworthy packet. Do not read the whole
documentation tree.

## Ten-minute orientation

1. Read [`../README.md`](../README.md) and [`../AGENTS.md`](../AGENTS.md).
2. Read `.agent/README.md` (generated and git-ignored; build it with
   `python scripts/generate_agent_index.py`), then run:

   ```bash
   python scripts/agent_query.py overview
   python scripts/agent_query.py "<the user's task words>"
   ```

3. Read [`concepts/engine-mental-model.md`](concepts/engine-mental-model.md).
4. Read [`planning/vision.md`](planning/vision.md) and the relevant entry in
   [`planning/tracks.md`](planning/tracks.md).
5. Inspect one crate packet, one focused source owner, and the narrowest tests.

That is normally enough to begin useful work.

## Authority ladder

| Need | Authority |
|---|---|
| User intent for this task | the current user request |
| Project direction and live queue | [`planning/`](planning/README.md) |
| Accepted architectural decisions | [`adr/`](adr/README.md) |
| Durable vocabulary and invariants | [`concepts/`](concepts/index.md) |
| How other engines solve the same problem | [`related-work/`](related-work/README.md) |
| Current subsystem implementation notes | [`systems/`](systems/index.md), then source |
| Repeatable procedures | [`recipes/`](recipes/index.md) |
| Author-time tools | [`tools/`](tools/index.md) |
| Submodule policy (main, pins, the history split) | [`submodules.md`](recipes/submodules.md) |
| Current implementation fact | source, manifests, and tests |
| Current dependency version and compatibility | relevant `Cargo.toml`, workspace `Cargo.lock`, then version-matched upstream documentation |
| Localization | generated `.agent/` indexes |
| Failure history and engineering lessons | [`../dev/`](../dev/README.md) |
| Superseded evidence | git history |

Generated indexes locate likely owners; they do not override source. Planning
wins for intended direction. Source and tests win for current implementation.

## Durable engine concepts

Start with:

- [`concepts/engine-mental-model.md`](concepts/engine-mental-model.md) — the
  stable layer/data-flow picture.
- [`concepts/content-and-provider-boundaries.md`](concepts/content-and-provider-boundaries.md)
  — what providers own and how sessions activate.
- [`concepts/input-and-game-modes.md`](concepts/input-and-game-modes.md) — one
  control/action/prompt path.
- [`concepts/sim-presentation-seam.md`](concepts/sim-presentation-seam.md) —
  authoritative simulation versus derived presentation.
- [`concepts/testing-and-validation.md`](concepts/testing-and-validation.md) —
  how to prove a change.

Use [`concepts/index.md`](concepts/index.md) for the full focused list.

## Durable architecture

Architecture pages hold settled cross-domain boundaries rather than execution
plans:

- [`architecture/engine-architecture.md`](architecture/engine-architecture.md) — canonical current engine roles, dependency direction, authority/lifetime and composition model.
- [`architecture/architecture-boundaries.md`](architecture/architecture-boundaries.md) — policy/guardrail ownership.
- [`architecture/bevy-system-boundaries.md`](architecture/bevy-system-boundaries.md) — ECS query/SystemParam/phase boundary doctrine without parameter-ceiling packing.
- [`architecture/package-and-capability-boundaries.md`](architecture/package-and-capability-boundaries.md) — package extraction, Bevy plugin maturity, capability composition and residual actor-kernel doctrine.
- [`architecture/frame-awareness.md`](architecture/frame-awareness.md) — Jon's manifesto: state the frame that each spatial fact is relative to.
- [`architecture/spatial-model.md`](architecture/spatial-model.md) — backend-neutral world/spatial representation, geometry policy and reopen triggers.

Active migration/extraction work stays in `planning/`; once a campaign settles a
boundary, distill the rule here/concepts/systems/ADRs and remove its execution
diary from the live planning surface.

## Current system docs

System docs are intentionally fewer and shorter than the source. They explain a
current cross-crate flow or authority boundary that cannot be discovered from a
single module map. Exact symbol inventories belong in `.agent/`, not prose.

Start with [`systems/index.md`](systems/index.md). System pages describe
current behavior; move historical implementation diaries and future plans to
an appropriate planning or review location.

## Procedures and tools

- [`recipes/index.md`](recipes/index.md) — commands and repeatable workflows.
- [`tools/index.md`](tools/index.md) — author-time generators, validators, and
  reports.
- [`submodules.md`](recipes/submodules.md) — the submodule policy: every submodule on
  `main`, a lagging pin is a pin to update, and the intentional history split.
- **Generated assets** — spritesheets, portraits, backgrounds, quality tiers,
  music and the SFX bank are OUTPUT built from small authored sources that git
  does carry, which is why the outputs are ignored. One command rebuilds them
  all: `scripts/setup/generated_content.sh`. See
  [`tools/generated-visual-tools.md`](tools/generated-visual-tools.md),
  [`tools/generated-audio-tools.md`](tools/generated-audio-tools.md) and
  [`../scripts/regen/README.md`](../scripts/regen/README.md) — the last one
  lists the failure signatures of an assetless tree, which fail in crates you
  never touched.
- [`concepts/agent-native-authoring.md`](concepts/agent-native-authoring.md) — cross-tool contract for LLM-native content discovery, inspection, mutation, validation, provenance, and review.
- [`mechanics/index.md`](mechanics/index.md) — stable gameplay-mechanic contracts
  and expressibility tests.

A recipe must work on the current tree. A tool doc must name its real launcher,
dependencies, outputs, and whether it mutates checked-in content.

## Planning, incubation, and history

- [`planning/`](planning/README.md) is the master plan and live queue.
- Design incubation lives in the separate private story repository
  (`ambition_story`), not in this repo. Most agents have it as a sibling
  checkout; builds, tests and scripts must not depend on it.
- [`vision/`](vision/index.md) contains auxiliary vision notes; binding direction
  lives in `planning/vision.md`.
- There is no archive. Delete superseded reviews, migrations and handoffs when
  they stop being authority. Git history keeps them:
  `git log --diff-filter=D --name-only -- docs` finds a deleted doc, and
  `git show <sha>^:<path>` reads it. Do not recreate `docs/current/` or
  `docs/archive/`.

## Freshness rule

Prefer stable contracts over path-heavy inventories. A durable doc should state:

- who owns authority;
- the data flow and invariants;
- how another provider/controller/platform participates;
- how reset/restore/headless execution behaves;
- how to localize the current implementation and tests.

When exact paths are useful, verify them in the same patch and include a
`last_verified` date. Delete completed migration narratives rather than keeping
them in `systems/`.

After changing the documented API or workflow, compare the claims with the
current implementation. Use `python scripts/checks/check_doc_links.py` for
broken links, and regenerate `.agent/` navigation with
`python scripts/generate_agent_index.py` when the index inputs change.
