# World facts, observations and memory — Engine 1.0 program

**State:** OPEN. World truth and actor belief have different authorities.
The durable fact layer and tactical memory exist. The 2026-11-22 source
audit at `00bf92c22142` selected bounded corrections OBS1–OBS3 through the
existing perception and controller owners; OBS1 and OBS2 landed on
2026-11-23 and OBS3 is open. General durable social knowledge remains
customer-gated.

## Goal

Give systemic characters and agent tooling structured access to **what is true,
what happened, and what a particular actor could know**, without making an LLM
or dialogue generator authoritative over the simulation.

> The simulation determines what is true. AI decides what characters think,
> want, say and try to do about it.

## Three layers

### Authoritative world facts

Examples: door open, machine powered, item custody, actor alive/location,
encounter outcome, persistent world mutation.

**Current shape.** The durable fact layer is `AmbitionGameSaveData`: typed fact
families (flags, switches, items, wallet, occurrences, custody, minted items,
encounters, bosses, quests, dialogue visits, checkpoint, inventory-saved).
It also has bounded named world values for procedural mechanics. Its fields
are `pub(crate)` behind readers and named setters, so
no other crate writes a durable fact by assignment. Paired setters keep one
fact whole: `set_inventory` also sets `inventory_saved`, and
`set_durable_horizon` writes occurrences, custody and minted descriptions.
`scripts/measure/durable_fact_writers.py` lists who writes each family.

The native [world-value owner](../../../crates/ambition_platformer2d_runtime/src/world_values.rs)
already supplies named values, revisions, admitted writes and change delivery
at its stated read cut. The Bridge Warden is a real consumer. Keep that
supported mechanism; do not migrate typed custody, actor health or knowledge
into it merely because a named value can encode them. The
[causal-commit owner](causal-world-commit.md) governs independent-room writes.

Authored rules read facts through the condition catalog. Each domain publishes
its own conditions beside the systems that write the fact:

| Condition | Reads | Published by |
| --- | --- | --- |
| `world.flag_set`, `world.switch_on` | the save | `ambition_platformer2d_runtime/src/world_facts.rs` |
| `boss.cleared` | the save (keyed by authored encounter id) | `ambition_boss_encounter` |
| `encounter.cleared` | the save | `ambition_encounter_features` |
| `quest.active` | the save | `game/ambition_content` (the game publishes it) |
| `inventory.holds` | live ECS | `ambition_platformer2d_items/conditions.rs` |
| `custody.is_held` | live ECS | `ambition_held_items` |
| `wallet.can_afford` | live `BodyWallet` | `ambition_platformer2d_items/wallet_conditions.rs` |
| `body.can`, `body.fits` | live ECS | `ambition_abilities/body_conditions.rs` |

The save is the durable mirror of the rule-readable surface, not the surface
itself. A rule asking "does the player hold X" wants the live hand. The facts
read from the save are the ones with no live form between sessions (a cleared
boss, a set flag). `scripts/measure/authored_route_gates.py` counts which families
conditions read.

`wallet.can_afford` reads the price through `ambition_items::shop::authored_price`,
the same reading `<<buy_item>>` uses, so a price the guard refuses is a price the
transaction refuses. A no-wallet composition answers `Unanswerable`, not `false`.

**Open correction at `f41218979625`:** sharing the price parser does not bind
the same purse. The condition and `wallet_balance()` still read the primary
body; a live merchant command charges its conversation's input-owner body.
[O6a](authored-gameplay-logic-and-orchestration.md#o6a--bind-the-merchants-question-and-action-to-the-same-subject)
uses the existing subject evaluator and retains source attribution. World
questions remain global; a missing required subject must not select a
different body. A shop offer also needs the
[item owner's exchange decision](item-custody-and-accounting.md#a7-exchange--one-rule-for-an-offer-and-its-accepted-exchange),
which includes stack capacity and exact payout.

The native third verdict must survive its consumer.
[O6b](authored-gameplay-logic-and-orchestration.md#o6b--preserve-an-unanswered-question-through-the-dialogue-decision)
corrects the Yarn adapter's Boolean collapse. `Unanswerable` cannot authorize
a negative gameplay arm through `not` or a catch-all `else`. This is missing
domain/subject evidence, not character belief or a new world-fact family.

`dialog_visits`, `checkpoint`, `minted_items` and `inventory_saved` publish no
condition. Do not publish one per field: `inventory_saved` and `minted_items`
are restore mechanics no rule should ask about.

**The Yarn mirror.** `ambition_dialog::YarnStateMirrorData` holds only
`visit_counts` (dialogue's own bookkeeping) and content `extras`. Every other
Yarn function asks the catalog live or reads the live component
(`wallet_balance()` reads `BodyWallet`). A new mirror field is a claim that the
catalog cannot answer the question, and the burden is on the field. Enumerate
the authored verbs bound over a field, not only the field.

**Switch writers.** The save's switch family has two writing roads, disjoint
by action kind: `drain_switch_activations` (`ambition_platformer2d_interaction/src/switches.rs`)
and `apply_wave_encounter_effects` (`ambition_encounter_features/src/systems.rs`,
which greens every switch of a completed encounter). The activation queue is a
cross-tick channel: the drain is ordered before `EncounterSimulation` by its
consumers, and `apply_switch_effects` pushes in `GameplayEffects`, so an
activation resolves on the next tick
(`a_switch_activation_is_drained_on_the_tick_after_it_was_pushed`). Ordering the
drain after the push would be a schedule cycle.

**Open: which source a condition reads.** When a fact has both a live form and a
durable row, the choice is implicit in each evaluator (`boss.cleared` argues
its choice in its docstring). A `reads: FactSource` field on
`ConditionDescriptor` would force the choice, but nothing would read it yet. Add
it with its first consumer: the condition inspector showing the source, a guard
that durable gates do not use live-reading conditions, or agent tooling that
filters by source.

### Observations/events

Structured facts that a character or system could have perceived: saw body X,
heard event Y, received item Z, witnessed gate opening. No general durable
witness representation exists. Saved provocation and per-seat dialogue
visits are narrower policies/history, described below; neither records
which character witnessed an event.

Time of evaluation is part of this distinction. The
[dormant NPC refinement](radiant-npc-planning.md#life2--admit-placement-and-historical-inputs-before-their-effects)
finds that past-hour `Present` currently reads who is in the room now. Name
that reconstruction-time approximation, supply supported historical facts,
or decline the evaluation. Unknown history is not an answered absence. The
planner's predicted postconditions are likewise not settled world truth.
This bounded customer does not require a general observation journal.

### Memory/belief

Actor-specific retained interpretation of observations. It may be incomplete,
stale or wrong without changing world truth.

**Tactical belief is built.** `WorldMemory` (`ambition_characters::perception`)
is the per-controller belief that outlives the viewport: keyed by actor id,
refreshed for what is seen, decayed for what left view, forgotten below a
confidence floor. Each row carries observed liveness and its evidence
source (sight, report or hit) and `SimTick` cut (OBS2). Its `update` is pure. It is rollback state, and it records the
live room it was formed in, so a body that changes live room forgets it. It is
in no durable save family.

Durable social knowledge ("this NPC knows you stole the thing") is a different
mechanism. `WorldMemory` decays by construction, which is right for sight and
wrong for a grudge. Do not extend `WorldMemory` to carry durable knowledge.

## Evidence, estimates and policy have different meanings

The reusable boundary is the evidence an observer actually acquired. A
shared live snapshot makes acquisition cheap; it does not authorize every
reader to know every row. An exact observation needs a subject in a live
room, an admitted source/read cut and the facts that source establishes.
The decision may then use a prediction or an interpretation of those facts.

| Value | Example | What it does not establish |
| --- | --- | --- |
| Authoritative outcome | Native reception reports a protected strike or actual damage | Who saw it or recognized its source |
| Admitted sight | This observer attended to this body's position and living/dead state at this cut | Its current position after the cut, or another observer's knowledge |
| Estimate | Pursuit point extrapolated from the last admitted position and velocity | A new sighting that may be reported as firsthand |
| Report | A crew member reports a named subject from a particular sighting | That the listener saw it, or that the caller's foe is automatically the listener's foe |
| Response policy | Join a crew member's fight; retaliate against a striker | A witnessed injury or a durable reputation fact |
| Retained social fact | A selected character remembers a recognized incident across a specified reset boundary | A permanent copy of every tactical memory row |

These are distinctions in existing domain values, not a request for one
generic evidence schema. `PerceptionPeer`, `WorldMemory`, crew calls,
native hit reception and saved provocation already have their own owners.
Let each carry the minimum fact its actual reader needs. Borrow shared peer
rows for acquisition; retain only the bounded evidence needed after that
cut. Do not record an all-event transcript to reconstruct a small belief.

## OBS2 — preserve evidence meaning through memory and communication

**Prerequisite and neighbor:** [OBS1](bounded-perception-and-attention.md#obs1--make-attention-the-native-evidence-admission-boundary)
corrects which exact rows are admitted. This packet corrects what an
admitted row or report means. The pure values stay in
[`ambition_characters::perception`](../../../crates/ambition_characters/src/perception.rs);
native collection, combat settlement and crew delivery stay in
[`body::perception`](../../../crates/ambition_platformer2d_actor/src/body/perception.rs).

**Landed 2026-11-23, `4488b2d65`** (rollback schema 530 → 531).

| Was | Now |
| --- | --- |
| `SeenActor`/`RememberedActor` had no liveness; cheap acquisition did not test it. A visible dead foe refreshed memory to confidence 1 and became `target_alive = true`. | Both carry `alive`. A seen corpse is admitted and disconfirms a prior living belief; `last_known_hostile`, cheap acquisition and attention ranking skip the dead. An unobserved death changes nothing. |
| `struck_by` went through `hear`'s whole-record confidence comparison, so a more confident non-hostile sighting discarded the hit's hostility. | `struck_by` merges two facts: the hit always sets `hostile_to_self`; position, liveness and cut are replaced only by less confident evidence. |
| `hostiles_in_view` meant confidence ≥ 1. A possessed caller stopped folding, kept confidence 1 and reported its old sight from a new position. | `direct_reports(cut)` returns only `Sight` rows from the preceding step's `SimTick` cut. A skipped decision does not extend eligibility; heard and struck rows are never retold. |
| `hear_crew` excluded the caller, not the subject, and copied the caller's `hostile_to_self`. | A call whose subject is the listener (its own peer id) is refused. Adoption is the named assistance policy (`hostile_to_self: true`, source `Report`, original sight cut). |
| `hear` compared confidence only. | An observed death at the report's cut or later rejects the report; otherwise confidence decides. Reports of one subject come from one cut, so delivery order is free. |

Guards: `an_observed_death_disconfirms_pursuit_and_an_unobserved_one_does_not`
(both native roads, with a nearer corpse and a farther living foe),
`stale_memory_cannot_mint_a_fresh_crew_report` (frozen caller moved in the
room; controls for continued sight, lost sight and hearsay),
`a_crew_report_never_makes_its_subject_target_itself` (third ally assists,
subject refuses, delivery order permuted), and in the pure owner
`an_attributed_hit_keeps_its_hostility_beside_a_better_sighting` and
`an_observed_death_rejects_an_older_living_report`. The existing room-change
guard (`a_crew_call_is_not_heard_in_another_live_room`) still holds.

Unchanged: hit memory settles in `CombatSet::Settle` before the snapshot
([receipt](../../../dev/benchmark-candidates/hit-memory-must-settle-before-snapshot-2026-11-01.md));
`shares_sightings` and the crew's assistance; saved `npc_<id>_hostile`;
room clearing; borrowed ids; in-place dead reckoning.

**Standing rules.** `RememberedActor.pos` is the pursuit estimate, not a
retained sample. A separate sample is not stored because its only reader,
the direct report, accepts only a row whose cut is the last fold's step,
which is still unextrapolated. Do not use confidence, wall time or a new
global serial as provenance; the cut is `SimTick`. Live hostility policy
stays with targeting/aggression: the next direct sight replaces a hit's
hostility with the relation's answer, which a retaliation grudge carries.
Driven-body scouting, if content wants it, is an OBS3 observer consumer;
do not rebuild a tactical view merely to invalidate an old report.

## Existing social state and its horizons

The code already supports useful narrow social policies. Preserve them.

| Current mechanism | Actual meaning | Retention boundary |
| --- | --- | --- |
| `Grudge::Body` and prepared provoked mind | Live retaliation against an actual source | Live targeting/aggression; may settle when an endpoint is down/gone |
| `npc_<id>_hostile` | Saved NPC hostility that reconstruction can restore as `Grudge::Faction(Player)` | Save-backed flag, included in checkpoint fact restore and room-write retraction |
| Crew sighting and rally | Tactical assistance; rally infers an active fight from a grudge or swing | Live/decaying state, not a witness history |
| `PersistedDialogVisit` | A seat has visited a dialogue node | Saved seat history; deliberately survives death/checkpoint fact restore |
| `ConversationsInRooms` | Room-local continuity of live conversation authority | Rewind horizon; not a durable transcript |

Sources: [aggression](../../../crates/ambition_platformer2d_actor/src/body/aggression.rs)
and its [Player-only durability guard](../../../crates/ambition_platformer2d_actor/src/body/aggression/tests.rs),
[rally](../../../crates/ambition_platformer2d_actor/src/body/rally.rs),
[checkpoint facts](../../../crates/ambition_platformer2d_session/src/fact_horizon.rs),
[saved dialogue visits](../../../crates/ambition_persistence/src/save_data.rs),
and [conversation continuity](../../../crates/ambition_conversation/src/rooms.rs).
The saved hostility restriction is intentional and tested. It is not a newly
found failure to remember the original attacker.

### A later incident customer must choose what survives

No native theft-witness, recognized-person reputation or general incident
store was found in the inspected owners. A later authored response such as
“I saw that body strike this person” must first specify:

- the native incident/result it uses, and who could observe it at that cut;
- whether the observer recognized a lasting social subject or only a live
  body occurrence; a character kind or dialogue name is not recognition;
- whether the reader needs firsthand knowledge, a report or either;
- what survives room retirement, body death, checkpoint restore, independent
  room replay and process restart.

Start from [native reception](../../../crates/ambition_damage/src/lib.rs)
and its [reporter](../../../crates/ambition_damage/src/reception.rs) when the
claim concerns a hit. `BodyHitResolved` distinguishes protected, blocked
and damaged results and retains source/target context before retirement.
`ActorStimulus::DamagedBy` is already a retaliation interpretation:
protected strikes can produce it without HP loss. A grudge or a swing can
support rally policy without proving that a blow landed.

Those native outcomes still do not say which bystander saw or recognized
them. Admit only the selected observer's evidence, then promote the specific
recognized incident to an appropriate retained owner if later dialogue
needs it. Existing declared durable module records are one possible owner,
not proof that all memory should become script state. Reuse CR1 for final
reception meaning and causal world commit for cross-room commitment.
Do not persist `WorldMemory`, every contact, or a model-generated summary as
simulation truth. This is a future feature gate, not OBS2's completion bar.

### Witnessed actions and local response

The first rally extension handles damaging melee and contact hits in
rooms marked dangerous. An available body can rally to help a
faction ally when both bodies involved in the hit are inside its
perception extent and the attacker is in range. It uses its existing
fighting policy and keeps a short-lived threat. Later work can add
personal relationships, line-of-sight obstruction, delayed help, and
retained knowledge for dialogue.

Use the same observation path for actions by a participant-controlled body,
an autonomous body, or a body under story direction. Start with a witness
who sees one body attack another. Read the accepted result from the owning
action or damage system. Use perception to establish what this witness
could see and whether it could identify the source. A witness can notice
danger without knowing who caused it. A blocked attack can show an
immediate threat. A claim of injury or death requires that outcome.

Use the witness's relationship to each body. Friendship, a crew bond, or
a duty to protect can give a reason to help. A shared faction can provide
a default. An authored relationship can give two witnesses in that
faction different reasons to act. The same rules can apply to adventurers
protecting a friend, an imp defending its crew, or a guard helping a
resident. A later activity can use the same boundary to respond to an
observed rescue or other act of help.

Use the resulting observation in the current threat and action decision.
An imp that attacks a friend can become a higher-priority threat to the
witness. A witness under immediate attack can keep defending itself and
reconsider help when it has an opening. A witness that cannot safely
intervene can warn others, help the injured body, or withdraw if its
policy permits. Consider danger to the witness and the victim, the
witness's current action, and whether it can reach or help the victim.
Re-evaluate when conditions change. Let the extra urgency expire when
the threat or evidence is no longer current. Reuse native action
admission and stable ordering when targets have the same priority.

Threat priority applies to the current situation. A lasting change in
trust or dialogue requires retained knowledge of a specific incident
and a relationship policy that uses it. The current rally and
`Grudge::Body` paths can direct a body toward a live opponent. Use them
and the existing perception and targeting paths to locate the point
where help can be considered alongside self-defense. Keep actual injury
evidence separate from rally's inference of a fight. Use Radiant for
changes to the resident's activity after the immediate danger passes.
Keep incident data with the affected observers who need it. A replay or
room load must count the same incident once.

Start with the [Hobford case](../game/reactive-characters-and-dialogue.md#hobford-residents-who-witness-harm-to-a-friend).
Demonstrate the same response path with autonomous and participant
attackers. This scope needs local assistance and one retained knowledge
case. Additional kinds of observations and consequences can use their
own outcomes and readers as they are added.

## Why this matters

- reactive dialogue without giant quest-stage switches;
- agentic character planning constrained by reality;
- explainable LLM context instead of dumping raw ECS state;
- social/knowledge gating that remains separate from physical capability gates;
- debugging of "why does this character believe that?".

## Deterministic authored orchestration is both a consumer and a producer

[`authored-gameplay-logic-and-orchestration.md`](authored-gameplay-logic-and-orchestration.md)
will read world facts and observations as rule **conditions**, and will set or
clear facts and publish observations as rule **effects** — through explicit
semantic domain operations.

That makes it a demanding early customer of whatever fact/observation
representation this program picks: a fact that cannot be named in an authored
condition, or whose change cannot be observed, is not usable by a rule.

The governing rule above is unchanged by this. Authored rules alter
deterministic world state through semantic operations; **LLM character
intelligence never becomes the authoritative rule engine.** Simulation determines
reality; AI determines what characters think, infer, want, say, remember and
attempt.

## Candidate crate / Bevy shape

Do not begin with a universal key-value fact database. Prefer typed domain facts
and a narrow observation/projection seam. A common journal/memory crate should
emerge only if several domains need the same retention/query semantics.

An LLM adapter must sit above deterministic world state, not below it.

## Open design questions

Answered for the tactical-belief slice (see
[`bounded-perception-and-attention.md`](bounded-perception-and-attention.md)),
open for the general program:

- Observation permission for a body perceiving other bodies is viewport
  containment within its own live room, not line-of-sight
  (`peer_is_visible_to_body`). The omniscience escape is a policy.
- The remembered-actor set is rollback state (`WorldMemory` has a
  `from_snapshot` road), so attention ordering carries an id tiebreak.
- The rich view's kept set is bounded at `TACTICAL_ATTENTION` (16).
  [OBS1](bounded-perception-and-attention.md#obs1--make-attention-the-native-evidence-admission-boundary)
  closed the native memory/admission bypass for `TacticalWorld`. Retention
  over time is separate open work.

Open:

- Typed facts/components versus an extensible fact registry?
- Which events deserve durable history and which are ephemeral messages?
- How is observation permission determined for the general program?
- How long should memories persist, and what is saved?
- Which additional contradictions need representation beyond OBS2's observed
  liveness, source/freshness and attributed-hit rules?
- What facts are private to a participant in multiplayer?
- How are summaries generated for LLM context without losing critical detail?

## Knowledge reduction at the observation boundary

A consumer of a published fact needs less knowledge of its producer. An observation view may expose a
stable, scoped consequence without handing its reader the producer's mutable
resources, broad context or callback. Keep fact identity, observer memory and
live simulation authority distinct.

An agent response based on an observation needs subject/session and revision or
expiry checks before normal action admission. Replaying accepted intentions must
not rerun external observation/model queries. Multi-instance scope comes from the live room
(`InRoomInstance`), not from a universal world-facts bus.

## Procedural callers receive the appropriate knowledge contract

A portable module is not automatically omniscient. An actor controller consumes
its granted observation/knowledge projection; an explicitly authorized world-rule
module may consume wider authoritative facts. Diagnostic inspection is a separate
read-only role. [Domain contracts](extension-domain-contracts.md) records that
scope with the port, including instance, coordinate frame, phase and missing data.

This is a direction, not a claim that all current controller ports implement
it. `ActorThink.target` currently supplies the target's live position.
[OBS3](agentic-character-runtime.md#obs3--resolve-observation-demand-across-controller-providers)
adds an explicit limited-knowledge choice and resolves native/module demand
before one perception projection is prepared. The SDK delivery label
`Observation` does not establish that an actor perceived the value:
`WorldValuesPort`, body queries and whereabouts already expose intentional
authoritative reads.

World truth, an observation and a belief remain different values. Do not create
one generic WorldSnapshot that silently gives limited-knowledge brains every
fact or makes gameplay rules read stale beliefs. Caches pin their source revision
and read cut; restoring or clearing a derived cache cannot change the outcome.
