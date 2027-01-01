---
status: current
last_verified: 2026-12-29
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
  With no safe side, the initiator stays where it is.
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

## Who looks at whom

`body/attention.rs` has the one system that turns bodies to a partner. Each kind of talk
adds claims to `AttentionClaims`, and `turn_to_attention` takes the best one of each
body (`AttentionSource` is in the order of priority). Do not write `facing` in a source.

- `Stance` says the posture of a body and whether it can turn. The seat, the bed or the
  task states it each tick. A body with none stands, and turns whole. One with a pose of
  a scene (`Posed`) keeps its side.
- A body that moves, fights, is hurt, is dead or is very wide does not turn. A sleeper
  attends to nobody.
- After the talk the body looks on for 1.5 s, and then turns back to where it looked
  before (`TurnedAside`, rollback state).
- In a conversation the initiator and the talker look at each other (`claim_the_talkers`),
  and a body that joined looks at the talker. After it, each one that nobody drives turns
  back. A body on a chair with a back, in a bed or at a task keeps its side.
- `actor.face` wins over the talk until the conversation or the cutscene lets go of the
  body (`FacedByScript`).
- A character with one front keeps its side: `in_talk: KeepsSide` in its catalog row. Give
  it to a sign, a cabinet or a screen. A mirrored drawing of a person is right.
- A cutscene that takes the body ends the memory of where it looked.
- In a cutscene the roles within 300 px of the last speaker look at that one, and the speaker at the nearest of them
  (`listeners.rs` of the cutscene playback). A body that a player drives turns too while the scene holds it. `actor.face` and `actor.pose` win.
- The sources are the overheard scenes, the cutscenes, the cue at a table (`gathering.rs`), the
  hand-over of an office (`office.rs`) and a resident's `say`. In a conversation, all other members look at the current speaker
  (`talk_spacing.rs`). The speaker looks at the initiator. When the initiator speaks,
  the initiator looks at the original talker.

Jon, 2026-12-27: "We should really have characters that are interacting with each
other look like they are interacting with each other", and "correctness by default is
what we really want". So an author names who talks and writes the lines, and the engine
finds the posture, the side and the row.

- Being named in a scene is the opt-in to turn. A standing body that no talk names turns
  only when its author asks for it (Jon, 2026-11-24).
- Missing art gives the author a warning. It is never an error, and it never stops a scene.
- Do not use `turn_to_visitors` for residents who talk to each other. It turns them to the
  player.
- Do not write a fixed `Left` or `Right` where the default is right.

The body that speaks is drawn so in any posture (`social_row`): the talk row of its
posture (`talk`, `chair_talk`, `lie_talk`), or else the face of `talk` on the row it has,
or else its own row. The face goes on only when both rows draw the head from the same
side. `TalkingBodies` says who speaks now. It is presentation: the mouth follows the
letters of the box, the overheard line or the speech bubble.

## Overheard scenes

People near a player talk to each other, and the player keeps control. The scenes are in
`game/ambition_content/assets/data/overheard.ron`, and its header says how to write one.

- The simulation plays one scene for each live room (`RoomTalks`). All the players in the
  room hear the same line. Each machine types it at its own speed.
- Two people who have a scene look at each other before anybody hears it, when they stand
  within 160 px. During a line, the listeners look at the speaker.
- A line belongs to one body. Of two bodies of one character, it is the one nearest to the
  other speakers. `"@name"` names one by the `id` of its `NpcSpawn`.
- A patroller stands still for the talk (`ControlHold::Talk`). A body on a journey does
  not start one.
- Defaults are right for each posture. `stage`, `far` and `acts` change them. The content
  validation warns when the art or the places do not allow the right picture.
- An overheard line has its own caption and takes no input. A conversation hides the
  caption. A bark is drawn on the HUD of each view, at the resolution of that view, so it
  stays sharp when the camera scales.

## Callers: people who come aboard, talk, and fight

A `callers` row in a cutscene file makes a whole visit from one entry: who comes, what
they say, and which encounter their fight is. `ambition_cutscene::callers` writes out
the scenes. The first customer is the rivals of Roo Badely
(`cutscenes/roo_rivals.ron`).

- **Bring one.** Set the row's `called_by` fact for the next one who has not been, or
  `<series>.<caller>.comes` for one by name. A talk does it with `world.set_flag`
  (`voyage_mary__bookings`), and `capture_scene` with `--flag`. One visit runs at a
  time: a second caller waits.
- **The visit.** The hail, the caller lands (`encounter.start`), the talk, the fight with
  those in `beside`, and the farewell, which makes peace with the `crew`. A friend in `beside` can
  have a place to meet the caller at (`meets_at`) and one to go back to (`home`). With `gives_in`, the caller stops at a share of
  health, talks, and leaves alive.
- **After it.** `<series>.<caller>.been` stays on. The encounter is reset, so the same
  caller can come again.
- **Add one.** A row in the list, the waves of its encounter (the first wave has the
  caller one time), and an `EncounterTrigger` of that id in the room, out of reach. No
  code. For talk with no fight, use an overheard scene.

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
