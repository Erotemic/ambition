# World facts, observations and memory — Engine 1.0 program

**State:** open. Durable facts, tactical memory (OBS1–OBS3) and the first
authored relationships and witnessed harm exist. General durable social
knowledge waits for a customer.

## Goal

Characters and tools can read **what is true, what happened, and what one actor
could know**. No LLM or dialogue generator has authority over the simulation.

> The simulation determines what is true. AI decides what characters think,
> want, say and try to do about it.

## Three layers

### World facts

`AmbitionGameSaveData` holds the durable typed families and bounded named
values. Its fields are private behind readers and named setters. A paired
setter keeps one fact whole. Do not move custody, actor health or knowledge
into named values because a value can encode them.
`scripts/measure/durable_fact_writers.py` lists the writers.

Authored rules read facts through the condition catalog. Each domain publishes
its conditions beside the systems that write the fact.

- The save is the durable mirror. A rule that asks "does the player hold X"
  reads the live hand. A condition reads the save only for a fact with no live
  form between sessions.
- `inventory_saved` and `minted_items` are restore mechanics. Do not publish a
  condition for them.
- The Yarn mirror holds only `visit_counts` and content `extras`. A new mirror
  field is a claim that the catalog cannot answer the question.
- The price that the guard reads is the price that the transaction reads
  (`ambition_items::shop::authored_price`).
- `drain_switch_activations` runs before `EncounterSimulation`, so an
  activation resolves on the next tick. The other order is a schedule cycle.

Open, with other owners:

- The merchant's question and charge bind the same subject:
  [O6a](authored-gameplay-logic-and-orchestration.md#o6a--bind-the-merchants-question-and-action-to-the-same-subject).
- An unanswered question stays unanswered through a dialogue decision:
  [O6b](authored-gameplay-logic-and-orchestration.md#o6b--preserve-an-unanswered-question-through-the-dialogue-decision).

Open here: a `reads: FactSource` field on `ConditionDescriptor`, so that each
condition states whether it reads the live form or the save. Add it with its
first reader, such as a condition inspector.

### Observations

An observation is a fact that a character could have perceived. There is no
general observation journal, and none is needed. The time of evaluation is part
of the fact: a past hour must not read who is in the room now. See the
[dormant NPC refinement](radiant-npc-planning.md#life2--admit-placement-and-historical-inputs-before-their-effects).
Unknown history is not an answered absence.

### Memory and belief

`WorldMemory` is tactical belief. It decays, it is rollback state, and a body
that changes live room forgets it. It is in no save family. Do not extend it to
hold durable knowledge: decay is right for sight and wrong for a grudge.

Durable knowledge of a resident is a world flag, `knows.<resident>.<fact>`
([knowledge.rs](../../../crates/ambition_platformer2d_actor/src/body/knowledge.rs)).
A fact with the `news.` prefix passes between related residents who meet.
Relationships are in
[social.rs](../../../crates/ambition_platformer2d_actor/src/body/social.rs).

## Evidence, estimates and policy have different meanings

| Value | What it does not establish |
| --- | --- |
| Authoritative outcome (a hit was blocked) | Who saw it |
| Admitted sight | The position after that cut, or the knowledge of others |
| Estimate (an extrapolated pursuit point) | A new sighting |
| Report from a crew member | That the listener saw it |
| Response policy (help an ally, retaliate) | A witnessed injury |
| Kept social fact | A copy of all tactical memory |

Do not build one generic evidence schema or one generic `WorldSnapshot`. Do not
record a transcript of all events to rebuild a small belief.

## OBS2 — preserve evidence meaning through memory and communication

- A seen death stops pursuit. A death that nobody saw changes nothing.
- A hit always makes its source hostile in memory. It replaces the position
  only when the older evidence is weaker.
- Only a direct sighting from the last step can be reported. Heard and struck
  rows are never told again.
- A report about the listener itself is refused.
- A seen death rejects an older report that the subject lives.
- `RememberedActor.pos` is an estimate, not a sample. The cut is a `SimTick`.
  Do not use confidence or wall time as provenance.

## Existing social state and its horizons

| Mechanism | Meaning | Kept |
| --- | --- | --- |
| `Grudge::Body` | Live retaliation against a real source | Live |
| `npc_<id>_hostile` | Hostility toward the player only; this limit is intentional | Save, and checkpoint restore |
| Crew sighting and rally | Tactical help | Live, decays |
| `PersistedDialogVisit` | A seat visited a node | Save; survives death |
| `ConversationsInRooms` | A live conversation | Rewind only |

### A later incident customer must choose what survives

A new authored response to a witnessed incident must first state:

- the native result that it uses, and who could observe it at that cut;
- whether the observer recognized a lasting subject or only a live body. A
  character kind is not recognition;
- whether it needs firsthand knowledge, a report, or either;
- what survives room retirement, death, checkpoint restore, room replay and a
  restart.

Start from `BodyHitResolved` when the claim is about a hit. A grudge or a swing
does not prove that a blow landed. A replay or a room load counts one incident
one time. Do not save each contact or a model summary as truth.

### Witnessed actions and local response

Residents can see harm to a friend and help. The rules:

- Use one path for a participant, an autonomous body and a directed body.
- Read the accepted result from the owner of the action. A blocked attack shows
  a threat. A claim of injury needs that outcome.
- A witness can see danger and not know its cause.
- An authored relationship gives a reason to help. A faction gives a default.
- A witness under attack can defend itself first. If it cannot help safely, it
  can warn others or withdraw.
- Urgency ends when the threat or the evidence is not current.
- Keep injury evidence separate from rally's guess that a fight exists.

Open: obstruction of line of sight, delayed help, and responses to a rescue or
other act of help. The customer is the
[Hobford case](../game/reactive-characters-and-dialogue.md#hobford-residents-who-witness-harm-to-a-friend).

## Consumers

- [Authored orchestration](authored-gameplay-logic-and-orchestration.md) reads
  facts as conditions and changes them through typed domain operations. An LLM
  is never the rule engine.
- A module gets the knowledge scope that its port states:
  [OBS3](agentic-character-runtime.md#obs3--resolve-observation-demand-across-controller-providers)
  and [domain contracts](extension-domain-contracts.md).
- An agent response needs a subject, session, revision and expiry check before
  action admission. A replay does not ask the model again.
- Scope comes from the live room, not from a universal fact bus.

## Open design questions

- Which events need durable history?
- How is observation permission decided outside tactical sight? Today a body
  sees what is in its viewport in its live room, not what line of sight allows.
- How long does durable memory last?
- Which facts are private to one participant in multiplayer?
- How are summaries made for LLM context without the loss of important detail?
