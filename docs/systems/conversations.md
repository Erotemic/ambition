---
status: current
last_verified: 2026-12-23
---

# Conversations

A conversation does not stop the world. It is a condition between bodies that must
stay possible. Jon, 2026-08-06:

> "I think I do want time to not stop when you are in dialog. So if you get hit in
> dialog, dialog needs to be interrupted I think. Or say you are falling and you talk
> to a the flying parrot, if you fall away from them dialog should also break, but if
> both character are capable of flying and hoverying and you stop to talk, then both
> characters should hover so they can have the dialog. A broken dialog can have some
> bark to indicate that it was broken."

The rules are symmetric. No rule reads "can the player still talk". `RoomTransition`
and `Cutscene` do stop the world, because they are not conversations. An experience
can also choose to stop the world for its dialogue. A talk that a scene opened holds
the world; one that a press opened does not, with one player or more
(`gameplay_goes_on`). So an enemy that can reach a talker attacks, and the hit ends
the talk.

`ActiveConversation` in `ambition_conversation` is the simulation authority. Holds and
UI are projections of it. See [dialogue authoring](../recipes/dialogue-authoring.md)
for the text.

## Reach, spacing and hold

- `ambition_interaction::talk_reach` answers whether two bodies can talk. Opening, the
  Talk prompt, the break rule and "a nearer talk keeps the press" all ask it. To change
  the range, change that function.
- A press to talk to a sleeper wakes the sleeper. The sleeper gets up, and then the talk
  opens with no second press (`seating::wake_to_talk`). A seated resident talks from the
  chair.
- When a conversation opens, the initiator walks to a small gap from the other body,
  on a safe side. A side is safe with no solid or hazard on the way and a floor below.
  With no safe side, the two only turn to face each other.
- A conversation holds the movement intent of its members. A grounded body stands, a
  flying body hovers, and a falling body with no flight falls and breaks the
  conversation. There is no rule for each case. ⛔ Do not force `fly_enabled` on and
  restore it later: that memo is rollback state.
- The hold is a claim (`HeldByConversation`, `ControlHold::Conversation`), and the
  release removes only that claim.
- `initiator()` is the body that opened the conversation. `talker()` is the body that
  is talked to.

## Members

- Bodies can join after the pair. `conversation.join` brings a living body within
  earshot, and `conversation.leave` takes one out. A join does not restart the
  narrative.
- A hostile body within earshot breaks in when the node has `<node>__interrupted`
  authored. The conversation then goes on from that node as a new instance.
- Each member leaves on its own: knocked back, dead or gone, or out of reach. A joined
  body is linked by earshot of any member. The conversation ends when the initiator
  leaves or fewer than two bodies stay. A joined body is not promoted to talker.
- Membership is rollback state. The speaker of a line is a different fact.

## Breaks

- Knockback breaks a conversation. Damage alone does not: a poison tick moves no body.
- Only a separation speaks a `ConversationCutBark`. A hit already has its own bark.

## Ending rules

- A final line closes on its confirm.
- The close roads of a dialogue all call `clear_conversation_presentation`. A new field
  of `DialogState` does not compile until the close test classifies it.
- A cutscene has one ending. Skip and completion both call `end_cutscene`, which sets
  the script's `seen_flag`. Without that flag, the cutscene runs again on each visit.

## Limits

- In single-player `GameMode::Dialogue`, a threat that is outside earshot does not walk
  up while the box is open. Content brings it with `conversation.join` or spawns it
  within earshot.
- Interact on a member of another seat's live conversation does not join it.
- For who owns and releases music that a conversation requests, see
  [music playback](music-playback-diagnostics.md#selection-owners-and-releases).
