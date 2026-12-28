---
status: current
last_verified: 2026-12-23
---

# Contextual interaction

One Interact press selects one thing: a talk, a switch, a chest, a door, a mount or a
seat. An opportunity, the attempt to take it, and the domain's accepted result are three
different values. The prompt shows the first. Gameplay owns all three. A new mechanic
offers an opportunity and keeps its own typed request, admission and consequences. ⛔ Do not
add an executable registry or a central enum that interprets each payload.

## One selection

`select_interactions` runs in `PlayerInput` after the input commit, for each driven body and
the controlled subject. It writes `InteractSelection`, which is derived rollback state. The
function states the precedence: what the press reaches, then a rider's door before a
dismount, and boarding before a door for a body on foot. Priority never comes from plugin
order, display text or an enum ordinal.

- The voice of a platform (`voice_of` on an `NpcSpawn`) is offered only while the
  platform stands in its other form (`MovingPlatformState::has_stood_up`). Its body is
  not drawn: the platform is what the player sees.
- A talker is offered only when `conversation_entry` answers that the pair has a
  conversation a seat can open. The opening uses the same decision.
- `ambition_sim_view` only names the selection for the prompt. A composition with no prompt
  plugin selects and acts the same.
- A preview has no side effect and reserves nothing. A script or an AI can call the native
  operation with an explicit target.
- Seats and saddles are offered through values (`SeatOffers`, `BoardFacts`), so the
  selection does not name their domains.

## One consumer for each press

Each owner acts only on the attempt that the selection gave it, and tests it again at its own
phase. A higher target that appears later does not steal the attempt, and no lower target
takes its place. The outcome decides the press:

| Outcome | Press |
| --- | --- |
| Accepted | Spent one time, at the owner's acceptance |
| Refused, target lost, or a busy lifecycle slot | Stays in the buffer for the next selection, until it expires |

- Each operation keeps its own gesture set. An Up door shortcut must not toggle a portal or
  board a mount, and a kept tap is not a new edge.
- The portal color toggle acts only on a new Interact edge with nothing selected. It spends
  the press only when the generator toggled.
- An accepted `board` or dismount spends the press, so a door does not take the same tap on
  the next tick.
- Two bodies can select one free talker. The conversation owner accepts one, and the other
  waits for the next selection.

## Touch through an opening

`InteractReach` takes the body's admitted motion. When an opening cuts the body, only an
admitted part can touch a chest or a switch, with strict overlap. Facing and preference are
read through that part's map. ⛔ A refused query reaches nothing physical; it never falls back
to the root box. The front of a turned body comes from its material projected on its side
axis, not from the world-axis box.

## Short replies

A character with `barks: (on_interact: [...])` in the catalog offers a Talk with no Yarn
node. The press gives a speech bubble. No conversation starts, no body is held and no flag
changes. A named conversation node has priority, and the general voice fallback does not
enable a reply.

## Limit

No test exercises the retirement, possession or room replay of a selected attempt.

## Limits

- The interaction observer draws the root box of a body, not the parts that are
  present at that place.
- No test covers an interaction across retirement, possession and a room replay.
