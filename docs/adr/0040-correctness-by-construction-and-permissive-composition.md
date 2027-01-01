# ADR 0040: Correctness by construction, permissive composition, and player-first execution

## Status

**Accepted direction (2026-12-06); the startup plan was authorized 2026-12-07.** This records
maintainer guidance. It establishes policy, not a claim that the current
implementation already satisfies it or permission to start a new campaign.
The startup work is done. Its rules are in [Startup rules](#startup-rules).

## Context

Ambition is intended to support combinations of mechanics that their authors
did not anticipate. A validator's expectation of a particular composition is
not necessarily an invariant of the simulation. Rejecting or silently repairing
a suspicious combination prevents the author from seeing what actually happens;
the result may be desirable gameplay. The cost of defensive checks, tests,
registries, and independent sources of truth is part of the architecture's
complexity, not external to it.

The December 6 desktop release startup trace reports 5.54 s before the first
frame, whole-world advisory diagnostics and large amounts of metadata and asset
preparation before gameplay. The trace does not attribute that time to
validation alone. Some known repeated work can be removed without a new
framework. [Startup rules](#startup-rules) has the rules that the work established.

## Decision

**1. Model mechanical requirements, not anticipated gameplay.** A body with
capabilities, an authored room, and an action should be valid when the
mechanics have well-defined semantics. Do not restrict a capability to its
original customer (boss, match, character category, dimension) merely because
that is where it first appeared. A novel but representable composition is not
by itself a defect. Do not add a permissive bypass alongside the authoritative
construction or action path: make the path itself general enough.

**2. Prefer construction to detection.** Establish facts through typed values,
private construction, ownership, explicit lifecycle boundaries and authoritative
operations. Carry the result forward. If a check is required solely because two
representations can disagree or a writer can bypass an authority, prefer
eliminating that cause. Remove redundant detectors when the stronger construction
contract actually exists; do not remove the last protection of an invariant
based on an intended future refactor. Cheap local checks are welcome when useful:
checked lookup, bounds, compatibility, finite values, and ordinary operation
preconditions need not become separate validation passes.

**3. Diagnose rather than prohibit when meaningful execution is possible.**
Preserve the supplied configuration and its observable consequences. A warning
should name the object or source, the observed fact, and the violated assumption
or effect. Prefer a loud, actionable warning to refusal or silent correction;
rate-limit or deduplicate repeated findings rather than flooding a frame log.
An author's explicit rule is still a rule: do not weaken a required mechanical
precondition merely because a caller wants to proceed.

| Finding | Default disposition |
| --- | --- |
| Mechanically coherent but unexpected combination | Execute normally; warn only if useful to the author |
| Suspicious layout, unreachable-looking route, or unused optional contribution | Advisory diagnostic, preserve the authored behavior |
| Missing optional dependency | Report it and use defined absence/fallback semantics |
| Failed local operation with well-defined failure | Reject/contain that operation, report if actionable, continue unrelated play |
| Ambiguous authoritative identity, unconstructible required state, incompatible rollback or save restore | Refuse the affected candidate/operation before destructive publication; retain valid state where supported |
| Native failure with no safe containment | Fail-stop with useful diagnostics; no promise of arbitrary recovery |

Where a malformed field can be ignored without ambiguity, warn about exactly
what will not take effect; do not silently claim that it was installed. Where
no meaningful value can be constructed, refusal is appropriate. An explicit
strict authoring/packaging tool may elevate advisory findings without redefining
runtime mechanics. Warnings and strict authoring policy should share the owning
compiler/rules, not become two competing semantic implementations. Expected
budget enforcement, normal dynamic loading, and successful fallback without a
problem are not warning-worthy just because a fast path was not taken.

**4. Trust established facts; verify at the right boundary.** Validate new or
changed external input at ingestion and reuse the prepared result for as long
as its relevant inputs and compatibility remain valid. Shipped content should
not require repeating comprehensive authoring diagnostics or source preparation
on every launch. Keep genuinely necessary decoding, resource bounds, identity,
compatibility, and transactional checks. An artifact, cache or build stamp is
not authority for a different set of inputs. Do not add a whole-content hash or
certification framework just to avoid a redundant pass. Development diagnostics
and strict packaging verification remain useful, but are not player startup
requirements. Prefer opportunistic checks during necessary work to global scans.

**5. Make work follow actual demand.** Launch cost should primarily depend on
what the player needs to start playing, not total linked experiences, world size,
or the number of unrelated assets. Registration, installation, activation and
residency are distinct; do not assume they all must occur at launch. Preserve
meaningful reveal/readiness and deterministic publication. Speculative preparation
must earn its cost; it must not delay needed work or require loading every
possible future combination. Dynamic acquisition and ordinary bounded local
failure are legitimate runtime behavior, not reasons to forbid composition.

**6. Keep verification proportional and observable.** Use the cheapest evidence
that establishes the actual claim, including static reading, existing tests,
targeted measurements and playthroughs. Prefer tests of meaningful behavior to
source-shape and inventory checks. No new permanent guard, diagnostic census,
validation inventory or compliance framework merely to enforce this ADR.
Diagnostics must not introduce authoritative gameplay writes or change replay
outcomes. Distinguish the cost of checks from the cost of essential initialization
and rendering; measure before claiming a speedup.

## Relationship to existing decisions

- [ADR 0026](0026-immutable-prepared-content-and-exact-session-identity.md):
  exact mechanical identity, atomic candidate selection and rollback compatibility
  remain required; an advisory finding is not failed admission.
- [ADR 0029](0029-direct-gameplay-reveal-is-readiness-gated.md): retain coherent
  first reveal, but require only the dependencies actually necessary for it.
- [ADR 0030](0030-spawn-provenance-is-data.md): raw-command construction currently
  needs postconditions; the enduring obligation is the roster/relation guarantee,
  not repeated verification of a structurally guaranteed fact.
- [ADR 0032](0032-authoring-is-declarative.md): ownership, typed resolved
  references and known facet disposition remain; declarative content need not
  prescribe every legal composition. Preserve honest absence semantics.
- [Decision principles](../planning/decision-principles.md) and
  [testing and validation](../concepts/testing-and-validation.md) describe how
  to exercise engineering judgment without accumulating guardrails.

## Consequences and scope

Do not mechanically convert every error to a warning, ignore missing required
capabilities, weaken exact state compatibility, or publish partial authoritative
state. This decision does not grant generic undo for native side effects. It also
does not require making a new diagnostic subsystem or a broad validation audit.
Apply the policy when relevant mechanisms are changed. This ADR does not change the queue.

## Startup rules

- An ordinary launch does not run the whole-world content audit. The authoring
  tools and the reload run it.
- An experience prepares its world when its route is selected. The launcher and
  other games do not pay for it.
- Independent files are parsed on all cores. The texts of the published sheets
  come from one pack that is named by content (`published_cache`), because
  thousands of file opens cost more than the parse.
- Dialogue compiles, and the character digest encodes, on their own threads.
- An effect sheet loads at boot only if the game always needs it.
- Tests wait for `ambition_app::app::readiness`, not for a number of frames.
- Compare two builds in one session, and profile time off the CPU too.
- The first query for a route builds the navigation graph of the hub in one
  simulation tick. To move that work, keep the tick on which the answer appears.

**A prepared content artifact is not selected.** Jon, 2026-10-16: do not
implement, test or measure one unless Jon asks for it, or no other planning work
is left. A measurement or a nearby task does not give permission. If it is
selected, use the one compiler and `ContentArtifact`, publish through the
candidate road, refuse an unknown required section, take the expected digest from
a trusted build, and stop if the launch is not clearly faster.
