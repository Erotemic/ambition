# Door locks

**State:** built. The engine has bars and key locks for each kind of door, a default look, and a
developer bypass. Rooms use them through `data/door_locks.ron`. One item is [open](#open).

## Direction (Jon, 2026-12-03)

> We should also add an engine system that can lock a door with perhaps a default presentation,
> but something that can be customized in games. I envision a few types of locks: vertical bars
> hard locking a door until a trigger is met (bars on the doors should be animated, oot style,
> they come down or raise up and have an sfx), or there can be a lock on the door that requires a
> key, also oot style, so there is a x-styled chain with a lock in the middle and opening it has an
> animation that retracts the chain and has the lock fall off. We should also have a developer
> override so I can navigate freely: when god blink mode is on, I can use a door even if its
> locked. Or maybe its better to just have a god traversal mode, or maybe a second boolean for
> developer bypass door locks.

> locked doors should support side loading zones and the more traditional interior / exterior doors.

## Contract

- A row of `door_locks.ron` (`DoorLockRows`) gives one loading zone one lock:
  `Bars(until: "<condition>")` or `Key(key: "<item id>")`. The condition uses the same
  vocabulary as a lock wall.
- The engine owns the phase (`DoorLockPhases`, rollback state): `Locked`, `Opening`, `Open`,
  `Closing`. The animation is a function of the phase and its elapsed time.
- `CrossingAdmission` is the one question that each road through a zone asks, portals included. A
  lock refuses there, for a player and for an NPC.
- **Bars** follow their condition both ways. The door is usable only while they are fully up. They
  need no save of their own.
- **A key lock** offers **Unlock** to a body that holds the key. The press spends one key and sets
  the flag `door_lock_open.<zone>`. Going through is a second press. The flag keeps the lock open in
  the save.
- A press on a locked door plays one rattle, and the prompt says Locked or Unlock.
- A side exit or a walk zone takes no press. When locked, it is a wall for each body near it
  (`contribute_loading_zone_walls`), and it plays no rattle.
- A lock that is seen for the first time starts open or shut, without its animation.
- A switch with the action `ResetDoorLocks` locks key locks again: those that its
  `target_encounter` names, or all in its room.
- Presentation reads the lock state. It never decides it.

## The developer bypass

God mode has the power **Bypass Door Locks** (`DeveloperPowers::open_locked_doors`). A locked door
then works as if it is open, and the lock does not change. Nothing is spent or flagged. It is
separate from God Blink: God Blink is an ability of a body, and a bypass is a rule of the world.

## Open

- **DL5 — a game's own look.** The look and the sounds are fixed in `door_lock_visuals.rs`. Let a
  game replace them by data for each kind of lock, when a game wants it.
