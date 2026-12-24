# Authored gameplay logic and orchestration

**State:** open capability. Conditions, commands and their preparation exist.
A shared form for reusable rules is not chosen. **Scope:** how authored content
asks semantic questions and requests semantic actions without a universal
scripting engine. The [work queues](../queues/README.md) select work.

```text
authored source -> preparation and validation -> condition or command
    -> the owning domain evaluates or reduces it -> authoritative simulation
```

The shared layer owns description, preparation and discovery. Domains own
mutable state and the decision of *when* to ask or act.

## Current authority

- **Conditions** query domain facts through a registered vocabulary. **Commands**
  publish a typed request to the domain that owns the change. Neither reaches
  arbitrary components. Customers: gated walls and switches, dialogue, encounter
  signals, and cutscene beats ([story sequences](story-sequences.md)).
- `PreparedCondition` and `PreparedCommand` are immutable. Preparation resolves
  the id, the arity, the parameter kinds and typed references. Runtime does not
  parse authored text again. One road prepares arguments for every surface
  (`prepare_authored_arg`).
- One condition line is one question, or questions joined by only `and` or only
  `or`, or one question after `not`. There are no parentheses. A line that mixes
  the joins is refused.
- A condition is asked of the world, of one subject or in one live room. All
  parts of a line use the same scope. A room question reads the room's held
  writes before the committed save, because the room's rewind takes them back. A
  question without a room or subject form is not answered for another scope.
- A room's sequence state belongs to that live room. Do not read it with
  `single()`. Mary-O's level end and its departure are per room.
- A defeat that no hit caused goes through `UnstruckDefeats::defeat`
  ([CR3](../../systems/hit-reception.md#a-defeat-that-no-hit-caused)). Do
  not write zero health in an authored rule.

### Flag names

A misspelled `world.flag_set` name would answer `false` for ever. The guard
`scripts/tests/test_every_gated_flag_has_a_writer.py` reads each flag question
in the worlds, cutscenes, scripts and dialogue, and finds its writer. When you
add a new road that writes flags, teach the guard that road. Do not build a
runtime registry of flag names; it would be a second list.

### No universal sequencer

Cursors, boss patterns, Yarn flow, encounter machines and one-shot commands are
different control shapes. They do not share one program counter or behaviour
tree. `TechniqueFlow` is the bounded sequencer inside a move, and its admission
is owned by [authored technique admission](authored-technique-admission.md). Do
not extend it into a world or dialogue machine. A global quest is not a fake
move. Arbitrary algorithms belong to the
[procedural tier](extension-model.md).

A behaviour-tree library can become one domain's backend later. Do not expose
its syntax as content. Its blackboard is not gameplay authority: a cursor, a
cooldown or a branch memory is registered state of an explicit occurrence.

## O6 — bind invocation roles through the existing call boundary

A scene or a conversation binds its participants and its room through the
prepared-call boundary. A raw string cannot make a reference. Keep required
roles, optional roles, fixed cohorts and live population queries distinct. Bind
an actor that spawns later at its creation. An initiator, a speaker and an input
owner are not interchangeable.

Scene and conversation roles are built (SS7 in
[story sequences](story-sequences.md)). **Open there:** each admitted playback
owns its own occurrence before its roles bind
([owner](story-sequences.md#own-each-admitted-playback-before-binding-its-roles)).
Do not add a global name registry or a target-query language.

### O6a — bind the merchant's question and action to the same subject

One rule selects who pays: `payer_among`. The payer is the body that drives the
conversation's seat, or the one primary body when the conversation has no seat.
Two candidates name no payer. The question (`can_afford`, `wallet_balance`) and
the purchase use this rule, each at its own time. Store no payer between them,
because possession or a spend can change the answer. A subject that cannot be
resolved is unanswerable; it does not become a question about the primary body.
A display fallback is not a balance.

### O6b — preserve an unanswered question through the dialogue decision

A question has three results: satisfied, not satisfied and unanswerable. A
Boolean loses the third, and `not` turns a missing answer into `true`.

- A Yarn gate that has another arm reads the verdict word
  (`verdict(id, arg)`, or an alias such as `can_afford_verdict`).
- Test `"unanswerable"` first, and refuse there. The negative arm tests
  `"not_satisfied"`. `!= "satisfied"` and a catch-all `else` are not
  substitutes.
- Only a gate with no other arm can use the Boolean form.
- One answer is bound once for one decision. It is not a shared Yarn variable.

The dialogue lint refuses shipped content that breaks these rules
(`no_shipped_gate_reads_an_unanswered_question_as_no`).

## Open work

1. **A shared rule form.** Wait for a second real customer. The result can be a
   small form, or the proof that prepared calls and domain control flow are
   sufficient.
2. **A steered projectile.** It has steering leases, expiry, self-hit and
   release rules. It needs typed lifetime and occurrence signals before authored
   flow can express it. Do not represent it with cleared contact latches or
   string signals.
3. The identity of a playback occurrence (O6, owned by story sequences).

## Acceptance for a new slice

1. A real authored customer.
2. Preparation refuses an invalid id, arity or type, and names the source.
3. Runtime holds prepared values.
4. The owning domain is the only writer.
5. Occurrence memory has an explicit rollback and lifetime owner.
6. A hard-coded or per-tick interpretation path is deleted.

## Forbidden regressions

- Reflection over components, or mutation of components, from authored content.
- A registry that absorbs the authority of the domains.
- A demo rule that writes `BodyHealth`, or that registers a cutscene inside a
  simulation tick.
- A second list that says a handler is installed.
