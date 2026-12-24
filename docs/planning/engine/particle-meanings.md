# Particle meanings

**State:** PROPOSED. Jon asked for this on 2026-12-24: "we need to figure out what
exactly each of these particle effects is trying to express and separate them so
they can be authored more deliberately." The inventory is from the code of that
date. The proposed looks are not ruled.

**Related owners:** [render, animation and VFX](render-animation-and-vfx.md),
[audio and VFX](../../systems/audio-and-vfx.md).

## The problem

The code that sends a burst selects its shape (`ParticleKind`), count, speed and
colour. It does not say what happened. This has two results:

- **One look has many meanings.** A change to `Dust` changed footsteps, shields,
  swimming, honey and room arrivals at the same time.
- **A look cannot be authored.** Most engine bursts are numbers in Rust. Mary-O
  and Sanic keep some of theirs in data.

## Inventory

### One burst with seven meanings

These senders use the same 16 blue-white sparks at speed 230: an NPC
conversation starts, a switch operates, a chest opens, an item is collected, a
breakable object respawns, an NPC becomes hostile, and a boss is killed by blows.

### `Dust`

| Meaning | Senders now |
|---|---|
| A foot meets or leaves the ground | jump, landing, skid, footstool, ledge roll, Sanic's run |
| A body hits the ground or a wall hard | knockdown, wall and floor splat, boss stomps and falls |
| A quick evasion | dodge roll, spot dodge, getup roll, tech (each with its own tint) |
| A power starts | shield up (blue), flight toggle (blue) |
| Water moves | swim stroke (blue) |
| A body leaves a ledge upward | ledge jump (green) |
| Something arrives or goes away | room arrival (cyan), reset, respawn platform |
| An enemy is squashed | Mary-O and Sanic enemies, boss minions |
| Something smokes | machines and thrusters of Mockingbird, Supreme Leader and Morinu |
| A liquid or a filling spills | Hunny's honey and stuffing |
| A success or a loss | Sanic's act clear (gold) and scattered rings |

### `Smoke`

The plume of a hard launch and the spray of a knockout, in Smash.

### `Spark`, `Streak`, `Shard`

| Meaning | Senders now |
|---|---|
| A blow has no effect | armoured hit, guarded hit, guard break |
| A skill succeeds | tech, ledge catch, air dodge |
| A boss changes phase or dies | boss encounter |
| Electricity, fire, magic, a ring | boss modules, by colour only |
| A dash starts; a body returns | `Streak` |
| Something breaks | `Shard`: bricks, monitors, walls, shields |
| Lava splashes; Mary-O's boss dies | `Shard` (orange) |

## Proposal

1. **The sender names the meaning, not the look.** For example `foot.land`,
   `evade.roll`, `world.switch`, `reward.collect`. It gives only facts: position,
   direction, strength and the character's colour.
2. **A data row gives each meaning its look:** shape, count, speed, size,
   lifetime, gravity and colour. A missing name is an error in the content check.
3. **A game can replace a row.** Mary-O, Sanic, Smash and Ambition share the
   names and do not have to share the looks.
4. **A meaning can have no particles.** Do not draw a burst where a sound, a pose
   or a banner already gives the message.

### Proposed looks

| Meaning | Proposed look |
|---|---|
| Foot on the ground | a few small squares, low, in the colour of the ground |
| Hard fall or splat | more squares, thrown along the surface, by impact speed |
| Evasion | a short smear along the movement, no cloud |
| Shield up, flight | a ring of light in the character's colour |
| Swim stroke | bubbles that rise |
| Water or honey | drops that fall |
| Room arrival, reset | lines of light, as the return of a fighter |
| Enemy squashed | one small pop, then nothing |
| Machine smoke | `Smoke`, small and slow |
| Conversation starts | nothing |
| Switch operates | one short flash on the switch |
| Item, chest | a sparkle that rises, warmer for a better reward |
| Object respawns | squares that close in, the opposite of a break |
| NPC becomes hostile | a sharp mark above the head |
| Boss killed | its own large effect, never shared |

## Order of work

1. Add the names, with rows that keep the present looks. The picture does not
   change.
2. Separate the seven meanings of the shared spark burst.
3. Separate `Dust`, movement first, then the boss modules.
4. Remove the road that lets engine code give numbers.

**Accept:** no engine sender gives a colour or a count; each name has one meaning
in one data table; a picture sheet shows each name for each game.
