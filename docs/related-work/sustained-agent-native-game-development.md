# Sustained agent-native game development

**Checked:** 2026-12-04. **Scope:** Levy Street's October 2026 retrospective and
World of ClaudeCraft, including the original commit and selected implementation,
authoring, and workflow files from its public `main` branch. This is related
work on how to build and maintain a substantial game with coding agents, not a
comparison of the games' entertainment value.

## The Ambition question

Can a human-directed, heavily agent-authored game remain a coherent, extensible
software project as the prototype grows into an engine, a large body of content,
and a product with multiple execution targets? What development conventions,
authoring representations and executable boundaries help agents continue to
contribute after the initial burst of code generation?

This is directly relevant to Ambition's
[agent-native authoring](../concepts/agent-native-authoring.md),
[architecture boundaries](../architecture/architecture-boundaries.md),
[headless environment](headless-simulation-and-agent-environments.md), and
[coordinated agent workflow](../tools/agent-worktrees.md). The question is not
whether an LLM can produce a small playable demo. It is whether sustained work
by agents can build a maintainable game without making every subsequent feature
more expensive to implement, understand and verify.

## Sources and strength of evidence

- Levy Street, [*What building games with AI taught us about AI engineering*](https://levystreet.com/research/building-games-with-ai/),
  last updated 2026-10-19. A first-party retrospective by the studio that made
  the games, not an independent benchmark or peer-reviewed experiment.
- [World of ClaudeCraft](https://github.com/levy-street/world-of-claudecraft),
  public repository. Inspected `main` at
  [`d2b91e0884cb269422c28d0b42d2a30a01de130a`](https://github.com/levy-street/world-of-claudecraft/commit/d2b91e0884cb269422c28d0b42d2a30a01de130a)
  (2026-11-16). Repository links below are pinned to that commit, except the
  initial commit and the historical examples explicitly identified. `main` is
  a release surface; the latest release branch is the development base according
  to the [contribution instructions][agents]. We have not audited every branch.
- [Pokémon Claude Red repository and README](https://github.com/levy-street/pokemon-claude-red),
  checked 2026-12-04 to clarify the other game in the retrospective. Only the
  README was reviewed for that project; do not confuse its implementation with
  World of ClaudeCraft's.
- Ambition side: repository snapshot `02c512ba7c20` from 2026-12-04, and the
  local concept/architecture documents linked below. These identify the relevant
  Ambition contracts; this is not a fresh audit of all their implementations.

The external observations below distinguish the authors' historical reports,
checked source, and our engineering judgments. No external game was built or
played for this review. No productivity multiplier or maintainability advantage
is inferred from the number of commits.

## 1. What the retrospective actually reports

Levy Street contrasts a persistent MMO, World of ClaudeCraft, with a short
Pokémon Red remake project. It reports a roughly two-day first playable MMO
(10–12 June 2026, Claude Fable 5), followed by about four months of development
and approximately 19,900 commits from 60 contributors as of 19 October. The
remake was directed by the studio using Claude Opus 5.5 over 24–27 September.

Its six lessons are that architectural choices outlast rapid prototypes;
repository instructions need executable enforcement; authoritative input data
beats model recollection; automated players should explore content; repeatable
randomness enables diagnosis; and derived reference documentation should be
generated. It also emphasizes human responsibility for design, balance, rights,
moderation and releases, and notes that distribution channels can fall behind.
These are the authors' observations, not a controlled comparison with a
human-only project. [Retrospective][article].

### Independent checks on the history

The [initial commit][initial], dated 2026-06-10 05:57 UTC, has 16,589 added lines
in the GitHub commit statistics, across 45 changed files. Its message credits
Claude Fable 5 and describes the shared simulation, three hosts, procedural
presentation, unit and integration checks, and a multi-bot dungeon run. This
corroborates a substantial initial code drop; it does **not** independently
measure elapsed agent effort, implementation correctness, or human contribution.

Agent-attributed work demonstrably continued beyond the prototype. For example,
[desktop authentication frame compatibility][desktop-fix] and its
[regression test][desktop-test] are both dated 2026-11-04 and explicitly credit
Claude Opus 5.5. A read of the 20 commits returned from the pinned main tip
found six explicit Claude Opus 5.5 co-author trailers, alongside merges and
untagged commits. This tiny release-tail sample establishes ongoing model
attribution, not the proportion of AI-written code. The October retrospective's
commit and contributor counts are historical and self-reported; no full-history
AI-attribution census or current total is asserted here.

**Relevance:** this is a concrete related project at the level of the development
method, with a months-long public history, not just another one-prompt demo.
However, a commit count conflates task granularity, merge policy, generated data,
and human/agent contribution. Comparing its total directly with Ambition's total
would not establish either game's productivity or sophistication.

## 2. One simulation across different hosts

**Checked external implementation.** World of ClaudeCraft is a browser-first
3D classic-era MMO with desktop and mobile shells, not a platformer engine.
Its [README][woc-readme] describes a shared TypeScript simulation used in three
contexts: offline browser, authoritative multiplayer server and headless RL.
[`src/sim/types.ts`][types] defines a fixed 20 Hz tick. The shared simulation
uses seeded randomness and avoids the browser/rendering dependency direction.
Online clients submit commands and reflect server results; they do not own
combat, loot or economic outcomes.

There are two important seams, not one universal interface:

| Boundary | World of ClaudeCraft | Ambition comparison |
| --- | --- | --- |
| Internal simulation decomposition | `Sim` coordinator and `SimContext`; systems consume shared state/callbacks through that context | Domain-owned ECS systems, stable contracts, explicit schedule/composition and state ownership |
| External world interaction and read surface | `IWorld`, composed of domain facets; renderer/HUD use the offline `Sim` or online `ClientWorld` implementation | Shared observation models (`ambition_sim_view`), input/action ports, effect contracts and provider composition |
| Headless execution | `Env` wraps the same `Sim`, controls action/step cadence, observations and episode rewards | `Platformer2dSimHarness` drives the real simulation using programmatic inputs |
| Multiplayer authority | Server resolves canonical outcomes, client mirrors state | Deterministic rollback with explicit authoritative state, speculative/confirmed effects and room-scoped simulation responsibilities |

Source: [simulation module guide][sim-guide], [`IWorld` declaration][iworld],
[headless environment implementation][env], and Ambition's
[simulation observation comparison](simulation-observation-and-read-models.md)
and [rollback comparison](deterministic-simulation-rollback-and-replay.md).

The internal and external boundaries solve different problems. `SimContext`
provides functions with controlled access to a central mutable object; `IWorld`
abstracts the execution host for consumers. The external facade has a
[structural parity test][world-parity] that checks member kinds and data
readability for offline and online implementations. It does not invoke all
commands or prove semantic parity by itself. The separate
[trace/RNG parity harness][trace-parity] supports behavior-preserving changes.

**Ambition judgment.** Both projects reject a separate toy simulation for tests
or bots. Ambition should keep its smaller domain seams and independent
presentation rather than reproduce a single mutable world class or a giant
combined query/command interface. A server-authoritative MMO's 20 Hz simulation
is not evidence that our action physics should run at 20 Hz, or that we should
replace rollback with its networking model. The shared-core idea is the
transferable part; tick rates, authority protocol and integration topology
are different constraints.

## 3. Make the architecture discoverable and enforceable

**Checked external practice.** The root [CLAUDE.md][claude] supplies canonical
project conventions, while the [AGENTS.md][agents] entry point adapts those
conventions to Codex. Directory-local instructions explain the subsystem being
edited. The latter also documents scoped reviewer roles, a shared QA procedure,
current-source inspection, and verification by the parent session rather than
accepting subagent reports as proof. These are operating instructions, not
proof that every agent follows them.

A concrete response to accumulated code is the project's module-first policy:
new logic should generally be extracted behind an existing interface rather
than enlarge an existing coordinator. A [monolith budget test][monolith]
sets per-file size ceilings for known large logic modules; successful extraction
lowers the ceiling. Declarative data is deliberately exempt. The
[architecture test][architecture] checks direct forbidden imports and host or
nondeterministic dependencies; it explicitly documents limitations of its
per-file inspection. These enforce particular restrictions, not all possible
violations of determinism or modular design.

**Ambition judgment.** We already have a more appropriate mechanism for many
structural properties: crate dependency direction, type visibility, optional
capability composition, domain-owned registration, and the isolated workspace
policy suite. See [architecture boundary guardrails](../architecture/architecture-boundaries.md).
The useful comparison is the attempt to prevent backsliding when many agents
extend a shared system. It is not a reason to enforce arbitrary global line
counts or create a new crate for every helper. A small file with unclear
ownership is no better than a long coherent one. Cheap guards should encode
recurring harmful states with a clear explanation and be retired when the
underlying type/API boundary makes the defect impossible.

Their default task workflow isolates work in per-task worktrees based on the
active release branch. Ambition explicitly permits coordinated shared-tree work
and requires authorization for a separate worktree. Those are distinct choices.
The common requirement is to know which tree was tested, who owns integration,
and what the merged result proves. The companion
[agent-scale verification comparison](agent-scale-verification-and-test-selection.md)
examines the gate architecture more deeply.

## 4. Code-authored assets and structured source data

World of ClaudeCraft's initial commit described a procedural world without a
shipped art library. The later [README][woc-readme] describes a mixed production
pipeline: procedural terrain and effects, generated model factories and GLB
exports, curated external model kits, generated fallback icons and commissioned
or curated art. Music and SFX have authoring and publication tooling. It is
important not to repeat the initial "no assets" claim as the later project's
asset policy.

The [image-to-GLB runbook][glb] is particularly relevant to Ambition's sprite
renderer work. It separates reference intake and rights, semantic description of
recognizable parts, procedural model construction, export/optimization,
validation and real in-game review. The reusable source factory and exporter
remain in the repository; working reference analysis and previews need not be
shipping assets. An authoring assistant skill can help without becoming a build
dependency. The [`asset_budget.mjs` script][asset-budget] also measures file
sizes by asset family and identifies large files against configured budgets.
Its particular thresholds are not evidence of actual current asset size or of
runtime GPU memory.

The other game in the article, Pokémon Claude Red, is a more radical rendering
example: its [README][pokemon] describes a software framebuffer and procedural
shape descriptions used for species art, with semantic map cells and data
converters drawing on a reference disassembly. Its ability to derive multiple
views from a compact description resembles our desire for part-based sprite
families. However, a fan remake has a pre-existing world and rule reference;
Ambition must author an original world. The Pokémon source is not presented
as licensed reusable code in the article. Do not copy its implementation or
protected content without establishing rights.

**Ambition judgment.** Our producer repositories already treat sprites, music
and sound as authorable code. The relevant improvement is to make compact
semantic descriptions, shared rig/part libraries, preview generation and
publication inexpensive and consistent across them. Do not confuse source
compactness with runtime efficiency: a small procedural factory can emit a huge
number of redundant frames or files. Measure source, generated products,
publication cardinality, live CPU/GPU residency, and cold/warm authoring time
separately. This reinforces the existing
[asset authoring/cache](asset-authoring-caches-and-delivery.md) and
[asset addressing/publication](asset-addressing-runtime-profiles-and-publication.md)
comparisons. It also motivates reusing intact atlas textures for cosmetic
fracture rather than baking duplicate fragment textures.

The World of ClaudeCraft README distinguishes its [MIT-licensed code][license]
from separately licensed media and unlicensed branding. The preamble of its
[credits register][credits] confirms that individual media licenses control
and that unlisted media are not implicitly MIT-licensed. We did not inspect
every asset entry. Source visibility does not grant
permission to redistribute each art asset. In Ambition, keep reference rights,
producer/source attribution and the lineage of published artifacts discoverable.
No external asset or source code is proposed for import by this note.

## 5. Automated players as development tools, not another game

World of ClaudeCraft has an actual headless process interface. The
[`Env` implementation][env] applies an action and advances `Sim.tick()` under a
configurable frame skip; the [observation module][obs] defines indexed actions
and numerical observations. Its [headless guide][headless-guide] documents the
line-delimited JSON protocol and explicit scope limits (for example, not every
profession action is exposed to RL). Sharing the simulation therefore does not
mean every host exposes every command, and its determinism depends on the
selected inputs and clock policies.

The [`crypt_raid.mjs` driver][raid] instead exercises the real multiplayer
server with five scripted clients, including party formation, instance entry,
combat and a boss. This is a different and valuable acceptance boundary from
stepping a local RL episode. The retrospective's reported automated traversal
and fuzzing in Pokémon Claude Red similarly concerns development verification,
not trained agents as an essential gameplay dependency.

**Ambition judgment.** Use the shared simulation harness, provider content,
action pipeline and observations for deterministic room traversal, encounter
exercises, random action fuzzing, and machine-readable witnesses. Use real
visible/device acceptance where controls, rendering or game feel are the
question. A driver can explore many authored scenarios without requiring a
new permanent full-app test for every one. Keep compact replay inputs and
failure evidence; promote the most consequential general regressions to the
owner-level suite. This complements rather than supersedes the
[headless environment comparison](headless-simulation-and-agent-environments.md).

## 6. Generate factual documentation, preserve human design intent

The [Guide generator][guide-gen] builds a published reference from simulation
content tables. Its implementation also distinguishes a spoiler-safe reference
from full internal game facts, and offers temporary-output and check-only modes
for freshness checks without modifying the tree. That is a better example than
claiming that every generated document is automatically correct: correctness
still depends on the input authority, projection logic and freshness gate.

**Ambition judgment.** A generated registry view, capability inventory, quest
or room graph, content catalog, asset provenance report, or command reference
can remove a great deal of agent archaeology and hand-maintained duplication.
Design rationale, story intent, subjective art feedback and decision history
should remain human-directed documents, not outputs reverse-engineered from
whatever happens to compile. Maintain a clear distinction between normative
intent and a generated description of implementation. The existing
[agent-native authoring contract](../concepts/agent-native-authoring.md) already
sets the direction; the external example gives it a practical product reference.

## 7. What this changes for Ambition

This comparison supports existing decisions rather than forcing a redesign.
The important open pressures are:

| Question | Actionable comparison | Evidence to seek in Ambition |
| --- | --- | --- |
| Can a fresh agent find the right implementation owner? | Shared canonical guidance plus local subsystem context | Time to locate a real content/engine seam and make a correct bounded change |
| Can agents verify their work cheaply? | Pure modules, scoped gates and explicit deep validation | Edit-to-verified latency, retained test value and selection misses |
| Can the project preserve behavior through extraction? | Trace and RNG-order witnesses around refactoring | Reproducible before/after scenario traces, appropriate rollback facts and semantic comparisons |
| Does procedural art stay cheap as content grows? | Source factories, scoped previews, optimization and budget tools | Generated artifact fan-out, reuse, runtime residency and authoring latency |
| Can tooling and bots exercise the real game? | One simulation in distinct hosts and scripted multiplayer clients | Same production rules, explicit action/observation contracts, bounded reproducible acceptance scenarios |
| Can multiple agents integrate safely? | Scope-specific review and exact-candidate validation | Identified test tree, known-red baseline recovery, merged-tree verification and ownership |

The two projects have different game genres, stacks, concurrency policies and
simulation authority models. Neither a larger Git history nor a stricter set of
agent instructions demonstrates superior maintainability. The most interesting
future comparison is sustained **intent-to-validated-change efficiency** on
representative changes, paired with independent quality checks and recurring
maintenance costs. Avoid rewarding the raw amount of generated code or tests.

**Decision status:** related-work evidence only. No Ambition engine, authoring,
branch, testing or publication policy is changed by this document. The separate
[verification note](agent-scale-verification-and-test-selection.md) identifies
specific experiments worth considering during ongoing test rationalization.

[article]: https://levystreet.com/research/building-games-with-ai/
[initial]: https://github.com/levy-street/world-of-claudecraft/commit/3387f8b6941579b9ad00853f8b18a775e97ef202
[desktop-fix]: https://github.com/levy-street/world-of-claudecraft/commit/43671ef014c5463dec85d5b41af524c8b91d438a
[desktop-test]: https://github.com/levy-street/world-of-claudecraft/commit/a3bb9d23c8bced5d65415634a6657b02bcff4a05
[woc-readme]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/README.md
[agents]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/AGENTS.md
[claude]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/CLAUDE.md
[types]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/src/sim/types.ts
[sim-guide]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/src/sim/CLAUDE.md
[iworld]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/src/world_api.ts
[env]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/headless/env_server.ts
[obs]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/src/sim/obs.ts
[headless-guide]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/headless/CLAUDE.md
[world-parity]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/tests/world_api_parity.test.ts
[trace-parity]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/tests/parity/harness.test.ts
[architecture]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/tests/architecture.test.ts
[monolith]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/tests/monolith_budget.test.ts
[glb]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/docs/image-to-glb-asset-workflow.md
[asset-budget]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/scripts/asset_budget.mjs
[license]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/LICENSE
[credits]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/CREDITS.md
[pokemon]: https://github.com/levy-street/pokemon-claude-red
[raid]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/scripts/crypt_raid.mjs
[guide-gen]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/scripts/wiki/build_content.mjs
