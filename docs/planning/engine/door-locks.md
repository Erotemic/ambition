# Door locks: an engine lock on a door, with a default look a game can replace

**Queue row:** [DOOR-LOCKS](../queue.md#door-locks--lock-a-door-until-a-condition-or-a-key).
**Direction:** Jon, 2026-12-03.

## What Jon asked for

> We should also add an engine system that can lock a door with perhaps a
> default presentation, but something that can be customized in games. I
> envision a few types of locks: vertical bars hard locking a door until a
> trigger is met (bars on the doors should be animated, oot style, they come
> down or raise up and have an sfx), or there can be a lock on the door that
> requires a key, also oot style, so there is a x-styled chain with a lock in
> the middle and opening it has an animation that retracts the chain and has
> the lock fall off. We should also have a developer override so I can
> navigate freely: when god blink mode is on, I can use a door even if its
> locked. Or maybe its better to just have a god traversal mode, or maybe a
> second boolean for developer bypass door locks.

## What already exists

- A **door** is a loading zone with `LoadingZoneActivation::Door`. A
  selected Use press (`select_interactions`, I2) on it records a room
  crossing in `ambition_platformer2d_session` (`rooms/systems.rs`), and in a
  game that declares `ZonePassageRules` the body plays its passage (door
  opens, the body walks in). Portal zones already refuse a crossing at one
  admission point (`portals.lets_through`). A lock refuses at the same
  point.
- A **lock wall** (`LockWall`, `ambition_platformer2d_world::gated_lock_walls`)
  is a wall that stands until its `gated_by` condition is true. The
  condition is a name the authored-logic registry publishes (a flag,
  `boss.cleared <placement>`, ...). The bars lock reads the same condition
  vocabulary; it does not invent a second one.
- **Mechanism doors** (`mechanism_doors.rs`, `world.set_door`) are scripted
  walls, not passages; they are not this system.
- **Key items** exist (`category: KeyItem`: the Bronze Ward Key, the Crown
  Key). The key lock consumes one.
- **God Blink** is an ability lent through the developer ability mask
  (`contribute_editable_ability_mask`).

## The design

### Lock state is the engine's

A door may carry one lock, stated by the game per loading zone the way its
gate portals are (`door_locks` rows, `DoorLockRows` in
`ambition_platformer2d_world::rooms::door_lock`: `Bars(until: "<condition>")`
or `Key(key: "<item id>")`). The engine owns:

- the lock's state (`DoorLockPhases`, rollback state): `Locked`, `Opening`
  and `Closing` (with their elapsed time, so the animation is a pure function
  of rollback state), `Open`;
- the admission (`CrossingAdmission`, the one question every road that
  crosses a zone asks, portals included): a locked door refuses the crossing
  of a player and of an NPC's errand. A player's press on it is spent on the
  refusal, which plays the rattle (`world.door.locked.rattle`), so one press
  is one rattle; a short "Locked" prompt is still to come;
- persistence: an opened key lock stays open in the save (a world flag the
  lock owns); a bars lock follows its condition, so it needs no save of its
  own.

### Every kind of door (Jon, 2026-12-03)

> locked doors should support side loading zones and the more traditional
> interior / exterior doors.

A lock goes on any loading zone:

- a **door** (`Door`: an interior or exterior door, used with a press)
  refuses at the press, with the rattle;
- a **side exit** (`EdgeExit`: the room's edge) and a **walk zone** (`Walk`)
  take no press, so a locked one is a wall for every body near it, the
  player's too (`contribute_loading_zone_walls`): the player walks up
  against the bars across the opening. It plays no rattle, since nothing
  was pressed. The bars of a side exit are drawn across the opening at the
  room's edge.

### Bars: locked until a condition holds

Vertical bars stand in the doorway while `until` is false. When it turns
true they rise (a timed animation with its sound); if it turns false again
they drop (the "trapped in the room" beat). The door is usable only while
the bars are fully up.

### A key lock: a chained X with a padlock

Two chains cross the door in an X with a padlock at the middle. A body that
holds the key sees the door's interaction as **Unlock** (the interaction
selection offers it in place of Use). The press spends one key, plays the
opening (the chains retract, the padlock drops and falls away, with its
sounds), and the lock is then open for good. Without the key the press
plays the refusal. Unlock is a separate press from going through; the door
is used normally afterwards.

### The default look, and a game's own

The engine ships a default presentation: renderer targets for the bars
(rows `down`, `rising`, `up`, `dropping`) and the chain lock (rows
`locked`, `opening`), and the sounds the bank already has
(`world.gate.rise`, `world.gate.fall`, `world.lock.open`,
`world.door.locked.rattle`, and `world.door.padlock_fall` for a key lock's
chains and padlock). A game replaces them per lock style through data (an
art key and sound ids per kind, the way a door's own look is themed), not
by code. Presentation reads the lock state; it never decides it.

### The developer bypass

God mode's **Bypass Door Locks** power (the Developer page's God Mode submenu,
persisted like the other toggles): with it on, and god mode on, a locked
door is used as if open, and the lock is left as it was (nothing is spent
or flagged). It is a separate power, not part of God Blink: God Blink is an
ability grant on a body, while a lock bypass is a world rule, and Jon may
want one without the other. The simulation reads it as
`DeveloperPowers::open_locked_doors`, admitted as a mechanical edit
(2026-12-15); the developer tools only propose it.

## Slices

Done 2026-12-03: the first locks in real rooms, the sandbox's
`door_lock_lab` (map generator `generators/door_lock_lab`; its rows in
Ambition's `data/door_locks.ron`). The lab's door is on the hub's ground floor
(`central_hub_main`, `door_lock_lab_door`). Its key comes back three seconds
after it is taken, and a switch with the action `ResetDoorLocks` locks key
locks again: those its `target_encounter` names (comma-separated zones), or,
with none, every key lock in the switch's room. It clears each lock's flag,
and a key lock's phase follows its flag both ways. The lab has one by the
chained door and one in the room behind it (witness:
`a_key_lock_locks_again_at_its_switch`). The prompt at a locked door says what the press does
(`InteractOperation::Unlock` for a key lock, `Locked` for bars; the crossing
takes all three door operations). The default look (`ambition_render`
`rendering/door_lock_visuals.rs`): plain iron bars that slide up into the
lintel with `world.gate.rise` and drop with `world.gate.fall`, and two chains
in an X with a brass padlock that draw back and drop away; Ambition loads its
pack's `data/door_locks.ron` (empty so far). DL3's simulation (a press on a locked door reaches the
game as `DoorLockPressed`; `answer_door_lock_presses` in the runtime spends
one key from the bag for a key lock and sets its flag, with `world.lock.open`,
or rattles; the "Unlock" wording of the prompt is still to come), DL4 (god mode's "Bypass Door Locks" power, on
`DeveloperTools::god_mode`, read by the simulation as
`DeveloperPowers::open_locked_doors` since 2026-12-15), DL1, and DL2's simulation (the phase tick; its art and
sounds are still to come). A key lock opens when its world flag
`door_lock_open.<zone>` is set (`key_lock_open_flag`); DL3's Unlock press
sets it. A lock seen for the first time starts open or shut as its condition
says, without its animation, so a loaded save shows an opened lock open.

1. **DL1 — the lock and its admission.** Lock state on the door zone,
   authoring fields, refusal at the crossing (press kept, rattle, prompt),
   rollback registration. Witness: a locked door refuses, an open one
   passes.
2. **DL2 — bars.** The condition, the rise and drop timing, the default art
   and sounds.
3. **DL3 — the key lock.** The Unlock interaction, spending the key, the
   opening animation, the saved open state.
4. **DL4 — the developer bypass.** The switch and its use.
5. **DL5 — a game's own look.** The data override, exercised by one game
   that restyles a lock.

## Acceptance

In a real room: a door with bars refuses until its condition holds, then
the bars rise and the door is used; a key door refuses without the key,
offers Unlock with it, spends one key, plays the opening and stays open
after a save and load; the developer bypass uses either door without
changing it; a rewind across an opening replays the same animation.
