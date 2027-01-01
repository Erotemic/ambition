# Room rewind can restore a fine without its expiry time

**P2** — only a session whose rooms rewind alone (a hosted world) can meet it.

In a region with a time limit, rewind one room to a point after an offence and before payment. The fine returns. It can remain due indefinitely because the clock has no starting minute. Rewind across a pardon also leaves the one-time pardon spent.

## Cause

`charge` sets `last`. `close` removes it and can insert a key in `pardons`. `retract` removes the payment row and `resume_open_cases` restores a pursuit. Neither restores the minute or retracts the pardon. The expiry condition in `advance` requires `last.get(...).is_some_and(...)`. A later charge can also replace the minute of a charge that survives rewind.

## Correction and check

Restore the time and pardon state from the changes that survive the room rewind. Preserve changes in other rooms. Compare the expiry time with a run without payment. Repeat with `let_off` and check `can_let_off`. Use a room rewind for these checks. A full resource restore takes a different path.

**Owner** — [guards and jail](../game/guards-and-jail.md)

**Queue** — 5, [simulation and scripts](../queues/engine-simulation-and-scripts.md).

## Evidence from the repository root

```bash
rg -n 'register_room_write_retractor|last\.|\.last$|pardons|resume_open_cases|fn (close|retract)|forget_hours' crates/ambition_npc_lives/src/{lib.rs,law.rs,law/{commands,pursuit}.rs}
```
