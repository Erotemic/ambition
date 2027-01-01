# The inside of a railway car

**In progress.** The passenger lines have working end doors. See the remaining work below.
**Related:** [trains that feel right](trains-that-feel-right.md) (motion, engines), [the railway](seamless-railway.md) (lines, timetable).

Jon (2026-12-26): "for the train cars, [...] we don't treat them like one-way platforms. We keep track of how you entered the interior of the car.
Otherwise, like just dropping down from the top platform, you should fall in front of it. So it like makes it a real 2.5D sort of thing. Oh, in the interior of the
car has painted windows. We can just use real windows for that. [...] you only get to the interior of the car if you go in through one of the side doors is the trick."

## The rule

A body is **in** a car or it is not. It goes in only through a door at an end of the car, and out only through a door.

| Where the body is | Floor of the car | Roof | What is drawn |
|---|---|---|---|
| Not in the car | Not there: it falls past, in front of the car | A one-way platform, as now | The near wall is closed and the body is in front of it |
| In the car | A floor | A ceiling: no jump out through it | The near wall fades |

So down and jump on the roof drops you in front of the train, onto the station platform (`PLATFORM`, 620) or the track (`RAIL`, 720), and the train goes on behind you.

## In the game

- Renderer `45327675` cut real windows and removed the false doors.
  The 11 sheets passed the quality check.
- `a07077c213` tracks entry through each end door. A shared gangway can
  give access to both coaches. The rollback state includes both approaches
  and the current cabin. The collision system uses the same room for
  everyone. It applies the floor and ceiling to the passengers through
  the gate and barrier lists. The cover, melee, talk, pickup, shot and
  loose item systems read that state. See
  [LDtk authoring](../../recipes/ldtk-authoring.md#a-car-with-end-doors).
- `2bd9b94677` connects the belt, High Belt, Night Mail, fight practice,
  freight loading cars and the copy in the Hall. The loading cars use
  the common deck. A brake wheel 64 px above the deck caught the first
  jump from the station. Its top is now 82 px above the deck
  (maps `ea31b2a`, renderer `5045915f`).
- `the_western_line` checks both doors on one gangway, the climb and
  drop, a jump at speed, shots and the dropped gun. The swing check puts
  one target on each side of the wall. A four-frame GGRS run crossed the
  moving door and kept the rider aboard.

- Maps `2ed262a` and renderer `2bd33a6c` give the parked passenger
  coach, the two brake yard cars and the Rustler box car separate
  walls and floors. The roof of the Rustler car is a platform.
  Medium perspective captures show the walls open on entry.
- A jump from the platform 12 px below the door kept the jumper
  outside. A teleport and Mark/Recall within the outline of the
  same car each cleared the passenger state.
- In `7dc4476a0e`, the floor supports the front foot of a body that
  enters from a gangway. The dog followed its leader into the coach
  and back onto the gangway. A portal crossing within the same coach
  cleared the passenger state. Death and respawn also cleared it.
  A blink inside the car kept the passenger state.

## Remaining work

- Check an exchange of positions when a move can exchange two bodies.
  A change of controller alone must leave the passenger with the body.

The `train_lab` rooms use an open wagon. The `railway` autoplay uses
`Sweep` to cross the stage. Neither uses the old boarding jump.
`frontier_line_box` stays closed.

## Decided

The near wall has a door drawn at each end, facing the player. Those doors do not work, and a car does not get one (Jon, 2026-12-26: "there could be cases where those
doors work. I don't think the train cars are one of them."). Step 1 takes them out of the picture. Another building can have a door that faces the player.
