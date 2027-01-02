# Write a rule for a session or a room

See [Three lives](../../examples/three_lives.rhai) for a complete module.
It starts a game with three lives. Each room reports a loss. The session
sets `game_over` when the last life is gone. A load keeps the count.

Import `"ambition/std.rhai"` as `std`. Add `std::on(event, handler)` to
the entries of a script. The handler reads `this.trigger`. Set `writes` on
the entry if it changes a record.

## Session events

Use a record with `attachment: "session"`. A replay of one room does
not run these handlers again.

| Event | When it runs |
| --- | --- |
| `game_began` | At the start of a fresh game |
| `game_loaded` | At the start of a game from a save |
| `room_entered` | Once for each seat that enters a room instance |
| `every 0.25` | Each quarter second of active simulation time |

A room entry gives the seat, the room name, the previous room if known
and `is_first`. The last field is true on the first visit by this seat to
this room name in the session. A second seat can enter a room that stays
open for the first seat.

## Room events

The room owns the handler and its records. These events follow the room
through a rewind. Use `add_world_count` to tell the session about a loss.
The session applies the change when the room can no longer take it back.

| Event | What the handler receives |
| --- | --- |
| `body_defeated` | The room, cause, player status, seat if known, and available object references for the body and attacker |
| `all_players_down` | The room where the last active participant went down |
| `player_returned` | The seat and room of a player who came back |
| `every 0.25 in a room` | The interval and the room |
| `block_struck` | The name, side, point of contact and available body reference |

Use a positive interval in seconds. A timer can run once per tick.
A block reports a new contact on a side. A body that stays on that
side does not produce a stream of events. The room reports up to 16
defeats and 16 new block contacts per tick.

```rhai
fn open() {
    let hit = this.trigger;
    if hit.block != "prize" || hit.side != "bottom" { return; }
    this.requests.push(request("set_block", #{block: hit.block, gone: true}));
    this.requests.push(request("create_item", #{item: "apple", at: hit.at}));
}
```

Use a unique block name and a held item from the game's catalog.
To change the block, replace `gone: true` with `kind: "solid"`,
`"one_way"`, `"bonk_only"` or `"hazard"`. The edit lasts for the life
of the room instance. It leaves the source map intact.

The commands `actor.defeat <who>` and `world.defeat_players` request a
defeat without a hit. The second command applies to the participants
in the caller's room. The death rules still control the response.
