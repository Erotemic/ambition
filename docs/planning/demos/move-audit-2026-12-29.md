# Audit: which Smash moves are boring

**Status:** the audit is done; the replacements are **proposals**. (Jon, 2026-12-29.) Read from the move files; nothing was run or watched.

> Up Bs in general in the game are all pretty boring and very samey. ... I kind of want to do an audit of how interesting / boring the moves are and see if we can think of better moves that we could do, because I think a lot of them have pretty weak, boring hitboxes and probably weak special effects.

The [protected concepts](moveset-reviews.md#1-current-design-constraints) stay. Eve has [her own page](eve-uses-her-invisibility.md), and so do [the two blinks](blinks-that-go-where-you-aim.md).

## What the files show

**1. Eight fighters have the same body of attacks.** The Admiral, Oiler, the Goblin, Emmy, Carl Stargan, the Patent Clerk, GNU-ton and Ramen Nujan have 13 normal attacks each. **Twelve of the 13 have the same hit shapes and the
same damage, number for number.** Only the dash attack differs. The names are the same too (`tilt_forward`, `smash_up`). On a Smash stage their speed and launch differ (`move_timing` and `move_knockback` in `fighters/*.ron`), and their
drawings differ. The hit does not. The Shadow Oni shares some of them.

**2. A normal attack is nearly always one still box.** Of 268 normals on the grid, 246 have one hit shape, and 4 have anything more than a hit: a status, an effect, armour or a reflection. A sword that sweeps and a fist that pokes are the same rectangle for a few frames.

**3. Seventeen up specials are one push upward with one hit at most,** between 720 and 940 px/s:

> Shadow Oni, Bob, Oiler, Galwah, Mallory, Eve, PCA, Goblin, Emmy, Carl, Patent Clerk, Ramen Nujan, Clause, Wren, and the Pointed, Projectile and Pugnacious Polygons.

The Projectile Polygon adds a tether, and the Pointed one five hits. The others with an idea: the Admiral (shark), the Medic (chicken), Geppetto and the Performer (wire), Alice and GNU-ton (portals, and the **same** move: one effect, one box, one damage), the Director and Scout (blinks).

**4. 47 of the 100 specials that could be checked are only a hit, or a hit and a push.** All four of Mallory's, and three each of Emmy, Wren, Carl, PCA, the Goblin and the Pointed Polygon.

**5. Effects.** Galwah has no named effect on any normal. Most of the others have one to three kinds of slash for 13 attacks. PCA (13 kinds), Bob (8) and Alice (7) are the good examples.

Not scored: George (his kit is Rust), Mary-O, the runner and Fia (their kits borrow most moves). Scout's specials were read only in part.

## What reading can and cannot tell

| I can tell from the files | I cannot tell |
|---|---|
| Which moves are copies, or one box and a push | If a move is **fun** |
| Size, time, damage, launch, and the angle | If a hit **feels** strong: the pause, the shake and the sound together |
| Which effect, sound and status a move names | How the effect **looks**, or if it hides the fighter |
| If a rule in the code is wrong (the blinks) | If the drawing and the box agree. That needs a rendered frame |
| If a move does what its name says | If the CPU uses it well: that needs matches |

**What would help most:** the [moveset inspector](../moveset-inspector.md) makes picture sheets with the boxes drawn on. An agent on a machine with the art can put the sheets of one fighter in `dev/`. They can be judged from the pictures: weak effects, boxes beside the
drawing, dull poses. That is most of the right column. Fun is Jon's.

## Up specials: a proposal for each

One rule: **no two fighters go up in the same way.** Height and drift must stay enough to come back; the present push is the measure.

| Fighter | The idea |
|---|---|
| Ramen Nujan | **Divergent Series.** Hops of 1, 1/2, 1/3, 1/4 ... Each press in rhythm gives the next. It never ends, and each is smaller |
| Emmy | **Conservation.** Her speed is kept and turned up. The faster she falls, the higher she goes |
| Carl Stargan | **Slingshot.** He goes round a small planet and leaves when you let go. Where you let go is where you fly |
| Patent Clerk | **The Elevator.** A box closes round him and rises. Whoever is in it comes too. No blow from below gets in |
| PCA | **The Glider.** He rides one, in steps, on a diagonal. When he jumps off, it flies on and hits |
| Mallory | **Strange Ascent.** Two loops, like a butterfly. A small push of the stick early sends her round the other loop |
| Oiler | **The Geyser stays** for 1 s as a column of oil. Anyone in it is lifted, foes too |
| Bob | **Steam Pack.** Hold to burn. Short bursts in any direction until the tank is empty. The steam pushes foes down |
| Galwah | **Window Visit.** A window opens over him and he climbs out on its ledge. It stays 1 s: he can stand and strike from it |
| Goblin | **Scramble.** He runs up whatever he touches: a wall, or a foe's face, and leaps again from it |
| Clause | **Leaves by the Triangle.** The triangle stays 1.5 s. A foe who steps in comes out at the top, upside down |
| Wren | **Three wing beats**, each its own press, and a glide while you hold |
| Shadow Oni | **The Kite.** He opens a kite and hangs from it: slow, steerable, and he can drop blades |
| Projectile Polygon | **Recoil.** She aims and fires a real shot; the kick sends her the other way |
| Pugnacious Polygon | **The Long Uppercut.** If it lands, the foe goes up with him and he slams them down |
| GNU-ton | Keeps his portals, but **gravity** is his: the exit pulls foes toward it for 0.5 s. Alice keeps the plain pair |
| Pointed Polygon | Keeps the spin. It draws foes in from both sides (Jon's four cases) |

## The eight with one body

Give each a rule for the whole set, not 13 new inventions:

| Fighter | The rule of the attacks |
|---|---|
| Admiral | A cutlass: long and slow. The tip does more, the hilt less |
| Oiler | Tools, and oil. A low hit leaves a slick for 2 s on which feet slide |
| Goblin | Short, quick and low. His third hit in a row is a bite that holds |
| Emmy | Symmetry. Each blow hits on both sides, at the same time and distance |
| Carl | Small planets circle him. The hit is where the planet is, so it moves through the move |
| Patent Clerk | Late. Each blow has a weak hit now and an echo 0.3 s after, in the same place |
| GNU-ton | Weight. His hits send foes **down**; in the air that is a danger |
| Ramen Nujan | He writes symbols. Each stays in the air 0.4 s and still hits |

## Better hits, for everyone

- **A swing moves.** Give a swing three boxes that follow the drawing, one after the other. The format has this now: more windows in one move.
- **A good spot.** A second, smaller box with more damage, its own spark and sound: the tip of a blade, the end of a kick.
- **A strong hit is seen and heard:** a longer pause, a small shake, its own effect and its own sound.
- **Each fighter has one colour and one shape of effect.** No plain white arc for a scholar who writes symbols.

## Order

1. [The blinks](blinks-that-go-where-you-aim.md), step 1: two small faults.
2. [Eve](eve-uses-her-invisibility.md).
3. **After Jon has read the two tables:** one fighter at a time, the whole kit: up special, the rule of the attacks, effects. First Ramen Nujan, Emmy and Carl: the three with the clearest idea. Then Mallory and PCA.
4. The neutral, side and down specials of the 47 plain ones. **Not designed yet: this is the talk with Jon.**

For each fighter: film it before and after with the inspector, check that the recovery still comes back from the same places, and run 20 CPU matches to see that no one move wins them all.
