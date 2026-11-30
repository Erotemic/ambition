# Dialogue continuity — a conversation is sustained, not modal

**Jon, 2026-08-06, verbatim:**

> "I think I do want time to not stop when you are in dialog. So if you get hit
> in dialog, dialog needs to be interrupted I think. Or say you are falling and
> you talk to a the flying parrot, if you fall away from them dialog should also
> break, but if both character are capable of flying and hoverying and you stop
> to talk, then both characters should hover so they can have the dialog. A
> broken dialog can have some bark to indicate that it was broken."

D4 decided that dialogue does not stop the world. This page decides what must
exist because the world keeps running.

## The reframe

A modal dialogue needs nothing but a state flag: the world is frozen, so the
conversation cannot be disturbed. Once the world keeps running, a conversation
becomes a **sustained condition between actors that has to keep being possible**,
and three things follow that did not exist before:

1. **It can be broken.** By damage, and by the participants ceasing to be in a
   position to talk.
2. **It can be held.** Participants that are capable of holding station do so,
   *so that* the conversation stays possible.
3. **A break is an event with an outward sign** — a bark — because a conversation
   that simply vanishes reads as a bug.

Note the direction of (2). The hover is not a special case bolted on; it is the
general rule stated from the actors' side. A conversation asks its participants to
maintain a conversational stance, they comply if they can, and the ones that
cannot are carried off by ordinary physics — at which point (1) fires. The parrot
is not a parrot rule.

**It is symmetric.** "Both characters should hover" — not "the NPC waits
for the player". This is [relativity over player-centrism](relativity.md) applied
to dialogue: the flying parrot holds station for the same reason the player does,
and a grounded NPC talking to a hovering player is the same situation with the
roles swapped. Any implementation that reads "can the PLAYER still talk" has
already got it wrong.

## Current shape

The design is built in `crates/ambition_conversation`. `ActiveConversation` is
the simulation authority; holds and UI are projections of it.

- **Break on a hit: knockback, not damage.** `break_dialogue_on_hit_or_separation`
  tests `recoil_lock_timer > 0.0 || hitstun_timer > 0.0` on `BodyCombat`. A
  poison tick or chip damage does not move the bodies, so it does not end the
  conversation.
- **Break on separation: one talk reach.** A conversation breaks when the
  other body leaves the talk reach of the initiator
  (`ambition_interaction::talk_reach`: the collision box grown by
  `TALK_REACH`, 32 px, on the side axis of the body's frame). Interact opens a
  conversation in the same reach, the Talk prompt offers one in it, and the
  door's "a nearer talk keeps the press" rule asks it. To change the range,
  change that one function. A door that the speaker stands in and that is
  nearer than the other body keeps the press
  (`LiveRoomSpecs::nearest_door_under`, asked from both sides).
- **Spacing (Jon, 2026-10-07):** when a conversation opens, the initiator
  walks (`CommandedMove`) to `TALK_GAP` (16 px, inside the reach) from the
  other body's side, so the two stand apart and face each other
  (`features::ecs::talk_spacing`, record `TalkSpacing`). It uses its own side,
  or the other side when only that one is safe. A side is safe when nothing
  solid, hazardous or springy is on the way and there is floor under each
  half body width. With no safe side, the two only turn to face each other.
  A pet during the conversation takes over the walk.
- **Bark on a break:** the second participant speaks a
  `ConversationCutBark`, only for separation (`reason.wants_its_own_bark()`). A
  hit break emits no cut bark, because `npc_hit_bark_line` already fires. The
  line and pool are a cast question.
- **Holding station:** a conversation zeroes its participants' movement intent
  (the spacing walk above is a scripted move, not intent).
  A grounded body then stands still, a flying body hovers
  (`integrate_flight_clusters` decays to rest under neutral input), and a
  falling body with no flight keeps falling and breaks the conversation. No
  per-case rule exists. `can_hold_station(&AbilitySet, grounded: bool)`
  (`ambition_platformer2d_core/src/abilities.rs`) predicts the result; nothing
  enforces it. Do not force `fly_enabled` on and restore it later: that is a
  memo, and a memo is rollback state.
- **The other participant:** `project_conversation_hold` claims it with
  `HeldByConversation` and `ControlHold::Conversation`, and the release removes
  only that claim. Note: `ActiveConversation::talker()` is the body being talked
  to, not the one talking; the initiator is `initiator()`.

## More than two participants (2026-11-14)

The customer is the rural opening: goblins interrupt the Creator talking to
Scout. The witness is unrelated to it: Coulomba joins Nikobolt's
conversation in the coil lab
(`a_third_character_joins_a_conversation_and_leaves_it_by_the_rules`), and
the unit tests beside the rules (`crates/ambition_conversation/src/tests.rs`).

- **Members.** `LiveConversation` holds the opening pair (`initiator`,
  `talker`) and `joined`, the bodies that came in after, in the order they
  came. Joining does not change the instance id: the narrative does not
  restart. `ActiveConversation::participants()` is all of them;
  `held()`/`holds(body)` is everyone but the initiator. Every member is held
  (`project_conversation_hold`), and a held NPC's life stops its plan
  (`interrupt_talked_to_lives`).
- **Joining.** Authored: `<<command "conversation.join" "npc_alice">>` brings
  the nearest living body of that character within earshot, in the
  conversation's room; a body farther off is refused with the reason, because
  the next tick's rule would take it out again. `conversation.leave` takes a
  member out. Both are authored commands, so a Yarn line reaches the
  simulation through the narrative-input ledger at a stamped tick, and a
  switch or a room line can ask them too.
- **Interruption.** A hostile body (`ActorDisposition::refuses_talk`, the
  rule that already refuses it a conversation) that comes within earshot of
  a member breaks in, when the conversation's node has `<node>__interrupted`
  authored: it joins, and the conversation goes on from that node as a new
  instance (`ActiveConversation::interrupt`), so the text box starts it. Any
  other hostile that arrives while that node runs joins without starting it
  again. A node with no interruption authored keeps the old rule: a threat
  ends the conversation by striking somebody.
- **Leaving.** Each member leaves on its own: knocked back, gone (despawned
  or dead, `BodyHealth::alive`), or out of reach. The pair is linked by the
  talk reach, as before; a joined body by `EARSHOT` (128 px) of any member
  still in it. The conversation ends when the initiator leaves or fewer than
  two bodies are left. When the talker leaves and others stay, it goes on
  with no talker (a joined body is not promoted: a verb that acts on the
  talker acts on nobody). Only the leaving that ends it can bark, and only
  for separation, as before.
- **Rollback.** Membership is part of `ActiveConversation`, a cloned rollback
  resource: the entity-set probe names every member, and a restore remaps
  every handle. `ConversationsInRooms` logs a membership change like any
  other, so a room's rewind puts the members back.
- **Speakers.** Who says a line is still the line's speaker and
  `<<present_speaker>>`; membership is who the world holds and breaks.

Not yet: in single-player `GameMode::Dialogue` the gameplay-gated systems
stop, so a threat that is not already within earshot does not walk up while
the box is open; content brings it with `conversation.join` or spawns it in
earshot. Interact on a member of a live conversation by another seat does
not join it.

## Music requested by a conversation

The [gameplay music review](music-gameplay-review.md#mus5--retain-the-source-and-lifetime-of-a-gameplay-music-request)
finds a remaining presentation handoff at `fd607443742c`. Yarn's `music`
command writes one global track slot, although the runner already identifies
the participant and live room, and the native session owner is available. Audio selection
later assigns the current heard room, and listening focus can clear the
request before its actual owner leaves.

MUS5 carries the issuing context into the existing music candidate owner.
Preemption does not retire that request. Dialogue closure also does not
retire it: the authored Automaton challenge needs the music afterward.
Use its declared source-room departure, owned clear/replacement and
session/context lifetime. A different instance of the same room definition
must not inherit it. Keep music as presentation state and preserve the
implemented radio/fight/narrative order. This source finding does not reopen
conversation membership, holds or the completed native conversation receipts.

## What this does not change

`RoomTransition` and `Cutscene` stay globally world-stopping. A room is loading,
or a scripted beat owns the screen; neither is a conversation between actors.
The per-experience opt-in to stop the world for dialogue also stays: both
behaviors must be expressible, and this page sets the default.

## Ending rules for cutscenes and dialogue

- A final conversation line closes on its confirm. Runner completion keeps
  text visible only when that text has not received a confirm.
- **A cutscene has one ending.** Skip and completion both call `end_cutscene`
  (`crates/ambition_platformer2d_runtime/src/cutscene.rs`), which sets
  the script's `seen_flag` and clears the runtime and presentation. If the flag
  is not set, `should_play` runs the cutscene again on each visit. A script with
  no `seen_flag` writes nothing. Tests guard both cases.
- **A dialogue close has one description.** The three close roads
  (`DialogState::close`, the `pending_close` drain in `bridge.rs`, and
  `confirm_or_advance`'s runner-finished branch) all call
  `DialogState::clear_conversation_presentation`. Each road keeps its own runner
  request. `every_field_is_cleared_by_a_close_or_rewritten_by_the_next_start`
  (`crates/ambition_dialog/src/runtime.rs`) destructures `DialogState`
  exhaustively, so a new field does not compile until it is classified. The six
  fields that survive a close are all rewritten by `DialogState::start`.
