# Multiplayer and multiview: open work

**State:** OPEN / CONDITIONAL. Local join and leave, adaptive and fixed split,
rooms for each player, menus, dialogue and HUDs for each participant are built.
[Local multiplayer and views](../../systems/local-multiplayer-and-views.md) states
the contract. [Multiplayer](../game/multiplayer.md) owns the product rules.
This page also has the open work of the closed local co-op integration plan.

## Open work

| Work | Start when | Done when |
| --- | --- | --- |
| **M3: orientation of a shared view.** Two bodies can have opposite "down". The cast camera takes the first body that resolves. That is not a policy. | A shared scene has bodies with different gravity | The scene states its view frame and the input frame of each seat. A new press and a held press are proved through share, split and merge. |
| **M5: declared readouts.** `HudReadouts` is one value for the session. | See [open world](open-world-runtime-and-residency.md) | |
| **M6: local and remote players together.** The view, HUD and music code counts every seat as local. | The [hosted mode](hosted-prediction-contract.md) gets a player | A client draws and hears only its own seats |
| **Prompt for each view.** `ControlPrompt` and the banner follow the primary seat. | Two players need different prompts in play | Each view, or the shared screen, has a stated prompt rule |
| **Menu actions of a peer.** A menu change that enters in host `Update` is not a peer input. | Peer or hosted play uses that menu | The change is a stamped intent and a replay repeats it |
| **Cost of two views.** The cost of a second view is not measured on weak hardware. | A split is too slow in play | Compare one view, a shared view and a split |

## Views with other renderers

The [2D and 2.5D plan](presentation-order-and-25d-rendering.md) draws one
simulation in two views with different renderers. View policy stays shared. Only
the selected adapter writes the camera of a view.

## Acceptance for a change to these paths

- With joins off, each unclaimed pad drives the one player.
- A join on pad B makes one seat and one body. Pad A still drives player 1.
- The raw stick, the latched intent and the movement of player 2 agree.
- One view shows one room, its own backgrounds and its own HUD.
- A split and a merge move no body and drop no input.
- After a leave and a new join, no old camera, HUD or claim remains.
- At least one check draws the real app. A count of cameras is not a picture.

## Forbidden regressions

- No camera type with a player number, and no rule of one camera for each player.
- No transport state on an actor.
- No fallback from a missing named subject to the primary body.
- No simulation input from an eased camera rotation.
- No pause of a remote timeline by a local menu.
- No room cover across the view of another participant.
