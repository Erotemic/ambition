# The ability loadout: equipped variants in the inventory grid

**State:** built. This page owns the design: what is in the grid, what a story start
locks, and how the variants differ. The fields of a row are in
[equipment rows](../../systems/items-and-custody.md#equipment-rows).

Jon, 2026-10-29: keep the 24-cell grid. Some cells are ability variants that the
player equips, and only one of a group is in effect. This is different from a held
item. In the demo, every ability is unlocked.

- An ability with no row is a placeholder. The demo does not unlock it.
- The demo bag holds every real item. A load gives back the unique equipment of the
  starting bag that an old save lacks.
- A locked cell still takes the cursor. It is grey.

## The grid (`game/ambition_content/assets/data/items.ron`)

| Row | Cells |
|---|---|
| 1 | Fireball, Eye Laser, Lightning, Shuriken, Stance I, Stance II, Stance III ([combat stances](combat-stances.md)) |
| 2 | Precision Blink, Contextual Blink, Dash, Dash II, Dash III, Mark / Recall |
| 3 | Portal Gun, Grapple, Gun-Sword, Puppy-Slug Gun, Bomb, (empty) |
| 4 | Health Cell, Mana Cell, (Spare Battery\*), (empty), (Field Survey\*), (empty) |

\* = a key item. Its cell is blank. The exclusive groups are `projectile` (Fireball,
Eye Laser, Lightning, Shuriken), `stance` (Stance I, II, III), `blink` (Precision,
Contextual) and `burst` (Dash, Dash II, Dash III). Grapple and Mark / Recall are held
gauntlets. Saves name an item by `dialog_id`, so a cell can move.

## Equipment, and the QUEST page

Jon, 2026-10-30: items "that you just have, that you can't equip or do not
change your abilities in some way should not be in this 24 cell inventory
page, they can be stored in the quest page".

- Equipment is an ability, a held item or a consumable. The page is called EQUIPMENT.
- A key item is on the QUEST page under "CARRIED", with its count and description.
- Key items are not in the demo bag. The quests give them.

## The locks of a story start

An item's `unlocks` names the verbs that a player's own body has only while the
bag holds the item (`ambition_platformer2d_items::unlocks`). The development
bag holds all of them. A story starts with the sword and the ship.

| Verb | Item that opens it | How Scout gets it in the story |
|---|---|---|
| Dash | Dash, Dash II, Dash III | Open: no scene gives it |
| Air jump | Air Jump | Open |
| Blink | Precision Blink, Contextual Blink | Open |
| Flight | Flight | Open |
| Shot | Fireball, Eye Laser, Lightning, Shuriken | GNU-ton gives the Fireball, the Flying Spaghetti Monster the Eye Laser |
| Shield | Shield | Open |
| Roll and spot dodge | Roll | Open |
| Grab and throws | Grab | Open |

- Where Scout learns the open ones is for later (Jon, 2026-12-24). Until then
  god mode is how a story run gets them, and a new install has it on.
- God mode opens every lock: All Abilities lifts the limit, and Every Item
  reads the bag as holding each item.
- The limit is on the player's own body. A body that a player possesses or
  steers has its own kit: a bird flies while Scout cannot.
- A room can withhold a verb too (`withheld_verbs`). Both limits apply.
- The Guard box of the equipment page holds the Shield, the Roll and the Grab.
  Flight is in the Powers box.

**The guard kit.** A guard stops an attack, a grab goes through a guard, and an
attack beats a grab. The fights that need it are the two bosses planned as
platform fights.

- **Roll:** Shield and left or right. Shield and down is the spot dodge. The
  bare ground burst stays the dash. While the dash is locked, the bare burst
  rolls. The roll works without the Shield item.
- **Grab:** its own button, on the ground. Then attack to strike, or push a way
  to throw. Shield and attack is not a grab here, and does nothing.
- **Giants:** outside a declared ruleset, a grab holds nothing more than twice
  the height of its captor (`UNDECLARED_GRAB_HEIGHT_LIMIT`).
- **No foe raises a shield:** the CPUs of Ambition do not raise the fighter
  shield (`BrainProfile::raises_guard`), bosses included (Jon, 2026-12-24). The
  player has the shield, and that advantage is accepted. Smash CPUs raise it.

## The dash styles

Jon asked for a better dash: keep the old one, try new ones, and promote the one that
feels best.

| Item | Lends | What the burst does |
|---|---|---|
| Dash (`dash_1`) | nothing | The old dash, unchanged in the kernel. |
| Dash II (`dash_2`) | `surge_dash` | Leaves at 1.4× dash speed and eases down over 1.35× the dash time. It ends at 0.55× past the run, and that carry bleeds off at 650 u/s² while the stick holds the way. A jump during the burst ends it and keeps its speed in the air. |
| Dash III (`dash_3`) | `phase_dash` | 2× dash speed for 0.6× the time, unhittable for the burst plus 60 ms, and capped at the run when it ends (no slide). |

With any of them, the burst on the ground is a dash: "a dash on the ground should just
be a dash" (Jon). Shield and a direction is the roll. A Smash fighter still rolls.

## The blinks

- **Precision Blink** is one press, hold and release (Q179: no double tap). A release
  before the threshold is the short blink along the stick. A longer hold aims, and the
  release blinks there. Level 1 has no aim, level 2 aims at full speed, and level 3
  aims in slow time.
- **Contextual Blink** puts the body behind the nearest foe, and faces it. Level 2
  reaches further. In level 3 a second press slows time, and the stick picks the foe.
  With no foe in reach it blinks along the aim.

## The shots

- **Shuriken:** one star for each press, along the aim. It is free and does 1.
- **Eye Laser:** a straight ray from the visor while the button is held. A wall stops
  it, and it burns mana. When the bar is empty it stays off until the release.

## Bombs

Jon, 2026-10-29: a bomb is a stock in the bag. The player equips it, and each throw
takes one. At zero the hand is empty and the normal attack comes back. A thrown bomb
must feel like a bomb: weight, a bounce, and a blast on a hard contact.

- A hard throw goes off on contact. A soft one bounces and waits for its fuse.
- To stow a carried bomb adds it to the bag, if the bag has room.

## Grapple

Jon, 2026-11-27: "Grapple needs to be able to swing, it needs to be able to grab from a
distance, or potentially whip, it needs to be amenable to making a recovery move in
smash".

| Bites | Does |
| --- | --- |
| A solid above the body (within the swing's cap) | **Swing**: the body hangs on a rope from the bite. The rope's length is the distance at the bite, and the body's velocity at the bite becomes the swing's angular speed, so a running or falling grab keeps its momentum. The stick swings; up reels in, down pays out (bounded). Jump lets go with the swing's speed plus a hop; a second press of the grapple lets go with the swing's speed alone. A hit cuts it (no velocity of its own). |
| A solid level with or below the body | **Zip**: a pull toward the bite (the old behaviour, kept as the downward/sideways case). |
| An item | **Grab from a distance**: the item is pulled to the hand. |
| A foe | **Whip**: a hit at the line's end, and a small foe is tugged toward the body. |
| Nothing in reach | A miss sound; nothing spent. |

A Smash recovery uses the same rope. It winches itself in, and the ledge catches the
fighter.

## Open

Jon picks the dash that becomes the standard one. Nothing waits for it.
