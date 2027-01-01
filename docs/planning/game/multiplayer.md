# Ambition multiplayer

**State:** Local co-op is in the game: two or three players, one room or several, with
a view for each. Online parties are not selected without a request from Jon.

Jon (2026-10-26): players can split up across rooms, coordinate in chat, explore on
their own and get a benefit when they regroup. Play must never need a central server
of a company. A peer can host the world for a time. See
[ADR 0035](../../adr/0035-distributed-multiplayer-without-required-services.md).

This document states Ambition-specific multiplayer product intent. Reusable
participant, networking, world-residency and multi-view machinery belongs in
[`../engine/multiplayer-and-multiview.md`](../engine/multiplayer-and-multiview.md).

## Product direction

Ambition should be architecturally capable of multiplayer without turning the
single-player game into a separate implementation.

A participant may be local or remote and controls an ordinary body. The body
owns its capabilities/inventory; possession changes control authority rather
than changing body ontology.

Desired play configurations include:

- solo, unchanged;
- local couch co-op;
- online co-op;
- mixed local + online co-op;
- shared-screen play when the party can be framed coherently;
- fixed split-screen;
- **adaptive split-screen** that separates when participants diverge and merges
  when they regroup;
- participants occupying different rooms when the game mode permits independent
  exploration.

A mode may instead impose party cohesion and prevent independent room travel.
That is product/ruleset policy.

## Presentation behavior

The default for ordinary local co-op is BG3-style adaptive split/merge:

1. when controlled subjects are close and one camera can frame them well, share
   one view;
2. as framing becomes poor, smoothly split into independent local views;
3. if participants cross into different rooms, split is mandatory unless one
   participant is intentionally following/spectating;
4. when compatible views regroup, merge with hysteresis so the screen does not
   chatter between states.

Exact thresholds, animation and layout are feel work. The engine needs only the
policy hooks and view-index model.

### Local co-op behavior decided in the 2026-10-24 playtest

These decisions apply to Ambition. Generic presentation and input contracts
remain in [`local-multiplayer-and-views.md`](../../systems/local-multiplayer-and-views.md).

- **Layout choice:** `Adaptive` remains the default. Add `Always Split`: with
  two joined local participants, each always has an independent half-screen
  gameplay view, even while standing together in the same room. The views do
  not merge in this mode. With one joined participant, the viewport is full.
  Changing this setting must not rebuild gameplay or change input claims.
  Keep split-distance feel tuning for later.
- **Dialogue:** the participant who starts a conversation drives its choices.
  When two local views are split, display the dialogue only in that
  participant's viewport; on a shared view, show it once and identify the
  controller. The other participant can continue playing. A single live
  conversation per session is the current limit; multiple independent story
  dialogues remain a separate decision.
- **Friendly fire:** local co-op defaults to **ON**. Allow the host to set it
  **OFF**. Player-caused attacks can hurt the other controlled player when on,
  subject to ordinary self-hit, invulnerability, and attack rules. Do not
  change AI hostility or authored Versus rules as a side effect. All peers
  must agree on the active damage rule.
- **Pause menus:** each local participant can open, navigate, and close its
  own menu in its own view. The offline game stops simulating while one or
  both menus are open. If both are open, each can still operate its menu and
  the simulation resumes only when both are closed. In a shared view, menu
  layout must keep each owner's controls distinct. This policy is provisional;
  the online pause rule is **not** decided and cannot let one client stop all
  peers without a shared protocol.
- **Room crossing:** a participant's routine door or loading-zone transition
  must not black out, cover, reset, or interrupt an unrelated participant's
  viewport, controls, or gameplay, even when they are in different rooms.
  With shared views, the presentation must separate the affected view before
  showing a private loading cover, or use another presentation that does not
  cover the other player's image. A peer
  crossing commits on the shared input timeline and holds no other peer; see
  [peer room commits](../../systems/peer-rollback.md#a-room-crossing-between-peers).
- **Debugging:** F1 diagnostics must use the viewed room and participant, not
  the primary player's room. Developer-only graphics must obey the same
  room/view isolation rules as gameplay graphics.

These are product rules, not a request for `player2` variants of engine systems.

## Configurable party travel

Independent exploration with adaptive split and merge is the default, and
`Always Split` is a separate view option. The leader-following view, the prompt
to return and the return on Select are optional.

Keep view choice and travel rules separate. A game can configure these travel
rules for a group:

- **Independent:** each member crosses alone.
- **Leader:** the designated leader brings the group. Other members cannot
  activate a loading zone. A forbidden walk or edge exit blocks that member.
- **Any member:** a member who activates a zone brings the group.
- **All members:** each required member must agree to the same source zone and
  destination. Moving away cancels that member's agreement. Conflicting zones
  do not form an agreement. No member is held in an entry animation while the
  group is still deciding.

The favored-primary preset selects the leader view and leader travel. Other
games can select another combination through their own data and rules. A party
role is explicit. Do not infer it from camera presence or device order.

A group crossing is one admitted operation. Prepare the destination once and
transfer all selected bodies through the shared room application. Validate the
complete transfer before applying it. Keep body and item ownership, room
residency, safe arrival placement, and confirmed effects on the common path.
Use rollback state for group agreement and cancellation. Peers must agree on
the mechanical travel policy; local camera geometry must not decide it.

The return action must not also fire the existing reset action on Select.
Participant-scoped prompts must identify the correct binding. Cover joins,
leaves, possession, a member in another room, and a blocked arrival. A policy
change must not recreate bodies or lose held items.

Acceptance: default independent travel still works; the leader view stays
shared; return moves only its requester; leader and any-member travel move the
selected group once; a follower cannot cross a forbidden edge; all-member
agreement cancels on departure; conflicting exits do not commit; replay and
peer confirmation preserve the same group, room state, and item ownership.

### Gate connection lifetime

Maintainer request, 2026-11-03. A dialed gate connection must work in both
directions. A traveller must not close it behind the next participant. Close
both ends only through a dial-device hangup or after the shared idle timeout.
Active passages and pending crossings keep the connection open. This rule also
applies in single-player. The default idle timeout is 30 simulation seconds;
the gate catalog can set another positive duration.

## Room and world consequences

Different-room play cannot assume one globally active room. Ambition already
supports multiple live room roots and separately controlled bodies. Persistent
world facts, item custody and ordinary room crossing use shared session
semantics; **remote replication, independently rewound regions and late joining
remain separate unimplemented network capabilities**. Extend from concrete
customers rather than building a general open-world streamer by default.

## Game-state questions to answer during implementation

These are product questions, not reasons to block the engine architecture:

- which story interactions pause only one participant versus the whole party;
- how dialogue choices work when participants are in different rooms;
- whether critical quest transitions require party regrouping;
- rejoin behavior when another participant remains alive elsewhere. Death is
  decided (Q151, 2026-10-03): an ordinary death is local to the dying
  participant and the affected room, and another participant's live room and
  accomplishments stay; only an explicit whole-session reload rewinds
  everything. Amended 2026-10-19: only a full-party wipe (every active
  participant dead) rolls the session back to the checkpoint; a death beside
  a living participant resets nothing. Later on 2026-10-19 (Q153): the
  default is independent players in one persistent world, and each
  participant respawns by the single-player respawn-location policy, for
  itself; respawning beside a living partner is an optional, configurable
  policy (built: the Gameplay setting "Respawn Beside Partner"). Joining is ruled (Q153, 2026-10-19):
  solo by default, with every device on Player 1; an opt-in setting accepts
  a second player through an explicit join gesture, and a menu action
  removes them (built);
- inventory transfer/trading rules between controlled bodies;
- save ownership and join/leave policy for remote participants;
- how far shared quest/world causality extends when players explore separately.

Use concrete Ambition content to answer them rather than inventing a universal
multiplayer narrative framework up front.

## Parties and rooms that work

Two local seats keep their own input, attacks, safety anchors and heal routing.
Each seat crosses its own doors. A door that one player crosses opens a second live
room and leaves the other one live. A carried item crosses whole. A shrine heals
each driven body in its own room, and the checkpoint stays one fact. A conversation
holds only the talker. Witnesses: `two_players_two_live_rooms.rs`,
`multiplayer_smoke_tests.rs`, `the_screen_splits_when_two_players_drift_apart.rs`.

The split opens when a body leaves 0.9 of half the size of the shared view. It closes
when every body is within 0.5 of that size for 1 second. A match that frames a
declared cast does not split by distance.

`PrimaryPlayerOnly` is correct in single-player tools and demos. When you touch a
shipped simulation site that uses it, ask whether the fact is per participant.

## Known limits, not selected

- Two views of one room share the portal eye of the first view. Windows do not
  recurse across two live rooms that share a channel, and sky captures by channel can
  mix the skies of two rooms. These are new portal features.
- The declared `HudReadouts` (Mary-O's coins, Sanic's rings) stay per session.
- An online participant, and a party with local and remote players. Feed a remote
  participant through the same control seam. Keep the view layout local to the client.

## Relationship to other games

TwinTrack is the strongest acceptance customer for independent views/reference
frames. Smash is a strong N-participant combat customer and may become a
first-class game, but its arena rules usually keep fighters together and
therefore do not prove Ambition's multi-room requirement.
