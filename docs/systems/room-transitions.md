---
status: current
last_verified: 2026-12-23
---

# Room transitions and readiness

A room transition changes the simulation at one commit. Preparation, the commit
and the picture are separate steps.
[Live rooms](live-rooms.md) describes which rooms stay live.
[Construction](construction-and-session-lifetimes.md) describes the candidate
that the commit publishes. Open work is in
[room-transition loading](../planning/engine/room-transition-loading.md).

```text
intent -> captured inputs -> prepared plan -> readiness and authorization
       -> commit -> presentable -> cover goes out
```

| Host | Authorization |
| --- | --- |
| Eager or headless | The lifecycle boundary |
| Hosted world | The confirmed tick of the crossing |
| GGRS peers, ordinary travel | Matching tokens on a shared frame |
| GGRS checkpoint restore or rebuild | The confirmed lifecycle barrier |

A resident can change the destination while the plan is prepared. The commit then
refuses the stale plan. The host keeps the request and the cover, captures the
inputs again and prepares again. The number of attempts has a limit.

## Readiness

One authority decides readiness:
`poll_room_transition_asset_readiness_system`. It reads the images that the
first frame draws, through GPU preparation, and the characters that the room
demands. The loading screen reads that result. It never makes a room ready.

- **A loading screen appears only when the room is not ready at the door.** Jon
  ruled this on 2026-10-04. There is no minimum display time, and no room
  authors a wait.
- Demand starts at once. Do not limit how many characters start in a frame.
  The pacing is on GPU upload bytes (`RenderAssetBytesPerFrame`), and only while
  a player sees the frame.
- The player sees the work by name and a spinner. Show a percentage only if the
  total is known.
- A changed image selection opens the readiness answer again.
- Local audio and local art are presentation facts. They cannot gate a peer.

The prefetch prepares the neighbors with the nearest doors, up to a small limit.
A prefetched plan is valid only for the continuity inputs that it used.

## The cover

The cover hides the change of room. A game states a cut, a fade or a
wipe in its `game_look` (`transition`), and the game of the room that is entered
chooses. In Rust, `RoomTransitionStyles` can pick one for each change. The
default is a fade to black.

- The commit waits for a whole cover, across one drawn frame.
- The cover goes out when the room is presentable. `PresentationSettling` names
  what is not drawn yet. A cover that waits too long goes out with a warning.
- A cover belongs to the view of the participant who crosses. It cannot hide or
  stop another participant.

`a_ready_room_shows_no_loading_screen.rs` and
`neighbor_prefetch_prepares_rooms.rs` in `game/ambition_app/tests` hold these
rules. A headless time is not a time that a player sees.
