# Participant and semantic action system: open work

**State:** OPEN / NARROW. Seats, contexts, the admitted input, interruption and
weapon readiness are built.
[Input, control and UI](../../systems/input-control-and-ui.md) states the contract.
The `ControlFrame` workspace policy cites this page: only the input layer can hold
the global device frame.

## P2 — finish provider actions at composition boundaries

A provider can declare an action, bind a key and get `SemanticActionPressed`. No
production gameplay reads that message. Start this work with the first real
customer.

A host system that reads the message and changes a body directly is wrong. The
recorded input and the peer input would not contain the cause. Decide these at
the first customer:

| Question | Rule |
| --- | --- |
| UI or gameplay | A UI command stays a host event. A gameplay request goes into the [admitted input](../../systems/input-control-and-ui.md#the-admitted-input-of-a-tick). |
| New value or old slot | Use an existing semantic slot if it says the action. Add a bounded value only for a new meaning. |
| Subject | The body that the participant drives at that tick |
| Gesture | State press, hold, release and how samples join |
| Meaning | It belongs to the prepared content of the session. The key stays local. |
| Acceptance | The body still decides. A sent action is not an accepted action. |

Do not put strings or a list of actions into each input frame. Do not add a
second callback registry. `ambition_input` does not learn about bodies.

## P3 — prompts for several views

[Multiplayer and multiview](multiplayer-and-multiview.md) owns this choice.

## Tentative curved-world held direction

A held stick keeps the world direction that it had when it was pressed. On a
planet that turns under the body, a player can expect the current local frame.
This is not decided. A scene that needs it must state its policy, and a held full
circuit must prove it. Do not infer the policy from the angle of a tick. See
[curved surfaces](curved-surfaces-and-local-gravity.md#cv4-a-round-world).

## Controller routing debug view — OPEN

Jon asked for this on 2026-11-03: a developer view like PipeWire that shows
controllers, participants and the connections between them.

- Show the keyboard, shared sources, free channels, claims of disconnected pads,
  local and remote ownership, and the body and context of each participant.
- Show a device with no connection. Say why Start joins or pauses.
- Read the existing tables. Do not add a routing table. The first version changes
  nothing.
- Check it with a primary pad, an unused pad, a disconnected claim and two
  players. The graph must agree with the body and the menu that get the input.

## Known limit

`install_autoplay` on a `RenderFrame` host publishes after the admitted input, so
a recording is one tick late. No shipped composition records on that host. If one
does, publish inside `LocalInputPublication`.

## Forbidden regressions

- No gate on `GameMode` to decide which seat has gameplay input.
- No context for a vehicle. A rider still drives a body.
- No neutral frame as proof of a release, and no zero `dt` as proof of a lost
  driver.
- No transform of the raw stick by a portal or a body.
- No universal reset of gestures when an interface opens.
- An input test that needs a feature must name it. A plain crate test can skip
  the input modules.
