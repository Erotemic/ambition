# Audit: which Smash moves are boring

**Status:** OPEN. The audit is done, and Jon has answered on the up specials. (Jon, 2026-12-29.) Read from the move files; nothing was run or watched.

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

## Up specials

**Jon has read these (2026-12-29).** Build what is here. The Goblin's rocket is approved ("great"), and so is Galwah's new one.

Rules for all:

- **No two fighters go up in the same way.**
- **The plain version must reach the ledge.** Pressed with no skill, no speed and no timing, it goes at least as high as the present push. A clever use gets **more**. No clever use is needed to live. (Jon, on Emmy: "The basic unpowered version needs to be able to get you to the ledge.")
- It catches an edge beside it while it rises, as Scout's does (`ledge_catch: Snap` with a window).
- The CPU can use it: the recovery planner reads the height and the drift from the move.

All numbers are first guesses: **tune**.

### PCA: the Spaceship

(Jon: "The glider is fun for PCA, but probably a spaceship is better for an up B, because he uses the glider as his regular B".)

- **Built** (2026-12-30): `smash.flight` (`ambition_fighter_specials::flight`) moves a body along a drawn way.
- He rides a **lightweight spaceship**, the one of the Game of Life. It is a real pattern: `lwss` is in `ambition_cells/src/pattern.rs`, and `life_spaceship` is a character with art.
- It moves in cell steps, 12 px each 1/30 s, up and forward at 60°. The stick bends the way by 25°. It lasts 0.7 s. It hits what is before it (damage 8).
- Jump or attack leaves it early. It flies on alone for 0.5 s and still hits.
- **His regular B is the glider already** (corrected 2026-12-30). On a Smash stage neutral B is `pca_shadow_ball`: a tap launches a Conway glider, and a hold charges it to the ball that Jon asked for (2026-10-18). `cellular_pulse` is only his kit outside Smash. It stays as it is. Open for Jon: should the tap's glider walk on a diagonal and bounce one time?
- Side B gets the pulse: he lunges and the cells round his hand freeze who they touch. Cut the freeze from 1.2 s to 0.7 s, because it now comes with a lunge.

### Mallory: Strange Ascent, the butterfly ("yes, please")

**Built** (2026-12-30) for Malice and Heart of Gold. The Analyst keeps her push.

- 1.0 s, two loops: she goes up round the left wing or the right wing of the butterfly, and crosses the middle once.
- The stick in the **first** 0.1 s picks the first wing. A small tilt at the crossing picks the second. So there are four ways, and a foe cannot know which.
- She leaves the line behind her for 0.8 s in two colours; it hurts a little (damage 2, up to 3 times), and the crossing hurts more (7).
- With no stick: right wing, then left, and she ends straight over the start, 240 px up.
- **Hers are the chaos butterflies** (Jon, 2026-12-29): the two-winged curve of the Lorenz attractor, drawn in thin bright lines. Never a living insect: those are Wren's.
- **The butterfly effect is her theme.** Her other three specials use it: [the three specials](../engine/mallory-probability-techniques.md#the-three-specials-jon-2026-12-29), approved.

### Emmy: Conservation

**Built** (2026-12-30): `smash.momentum_lift`, and the ring that fills while she falls (`emmy_ring_fx`, five steps).

- **Plain:** the rise that she has now (940 px/s). It reaches the ledge from the same places as today.
- **Powered:** her speed at the press is kept and turned up. Each 100 px/s of fall adds 7% of height, to 35% at most. Sideways speed adds drift in the same way.
- A ring round her fills with her speed while she falls, so the player sees how much she has.
- Never less than plain. A press at the top of a jump is a plain one.

### Carl Stargan: Slingshot ("great")

**Built** (2026-12-30). A tap goes straight up at once; held, he circles.

- A small planet appears 60 px up and before him. He circles it for at most 1.5 turns, 0.35 s each.
- Letting go of B, or a jump, sends him along the line of flight at 900 px/s. A dotted line shows the way.
- Never let go: he leaves straight up after one turn. That reaches the ledge.
- The planet hits who is near (damage 4) and stays 0.5 s.

### Ramen Nujan: Divergent Series

**Built** (2026-12-30). The first three hops come with a tap too.

- Hops of 1, 1/2, 1/3, 1/4 ... of 190 px. Each needs a press within 0.25 s after the top of the last. The fraction is written in the air at each hop, and is a step that hurts.
- Holding B gives the first three without timing: 350 px. With presses it goes on, to 8 hops: he cannot live for ever.

### Wren: wing beats ("should have like 3 or 4 jumps")

**Built** (2026-12-30): `air_jump_falloff` in the movement tuning, four air jumps and the gust of the up special. Each beat throws feathers and butterflies (`air_jump_vfx`).

- **Four air jumps**, each a wing beat, smaller each time: 100%, 85%, 70%, 55%. `air_jumps` in her body tuning gives the count; the falling height is new.
- Up B is then one large beat with a gust: it pushes foes down and away, and she glides while B is held (fall speed 90).
- Each beat throws feathers, and small butterflies that fly off by themselves for 1 s. They only look nice. **Hers are real butterflies** (Jon, 2026-12-29): living ones, with soft wings, each a little different.
- She is light (0.86), so she flies far when she is hit. That is the price of four jumps.

### Shadow Oni: he sets himself on fire

**Built again** (2026-12-30), after Jon played the first one:

> Zorlack lighting himself on fire should like actually have him be surrounded by flames in like a Dragon Ball Z sort of way. And it should be red fire, not necessarily black fire. Maybe a little bit of black fire. [...] it has like no control over it and doesn't really get up to the edge if he's under it.

- 0.16 s: he burns. The fire is full, red with a black edge and a yellow heart. It streams back along his flight, and rises when he is slow (`direction: Wake`; Jon, 2026-12-30). It is the look `oni_fire`, of the one [fire system](../../recipes/preview-ignition.md), and no sheet of its own.
- What is on fire can fly (the lore of Pirates versus Ninjas). He flies at 510 px/s for 0.72 s, or to 0.95 s while B is held. The stick turns him in a curve (540° per second), and he rises with any stick but down. With his head against the underside of the stage he goes out round the edge, if it is within 120 px.
- **Side B is the windmill star** (Jon, 2026-12-30): one motion, 8 damage on the way out and on the way back, one star at a time. His story fight keeps `iaijutsu` there.
- He carries a foe who touches him: seven light hits, then one that sends the foe up. He can catch the ledge for the whole flight.

### Oiler: the Geyser stays, with new art

**Built** (2026-12-30): one column with its own art, `oiler_geyser_fx`.

(Jon: "the geyser needs new art, or at least better rendered art. I think it might be rendered too slowly, but probably new art.")

**He is right on both** (read from source, 95%). The stream (`oil_geyser_stream`, `oiler_vfx.py`) is 12 pictures of 56 ms: **18 pictures a second.** It is drawn on a 128 px picture and enlarged **3.5 times**, so it is blurred. And three copies are started, 0.22 s apart, one over the other,
each from its first picture.

- New art: a column in three parts, a foot that swells, a middle that repeats, and a crown that breaks into drops. Draw it at the size of play. 30 pictures a second. The middle moves up by texture, so its height can change with him.
- Black oil with a brass light on one side, thick, with bubbles. At the end it falls back and leaves a slick.
- The column stays 1.0 s. Who is in it is lifted at 260 px/s, foes too. He rides the crown and can jump off.
- One effect that follows, in place of three.

### Bob: Steam Pack

**Built** (2026-12-30): `smash.thrust`. A tap burns 0.5 s, so it is a plain rise.

- A tank of 0.6 s. Hold B to burn it, in any direction, 520 px/s. Let go to fall and burn again. The steam pushes foes away from the nozzle (damage 2, no more than 4 times).
- Held straight with no thought it reaches the ledge.

### Patent Clerk: the Elevator

**Built** (2026-12-30), with the floor that stops a blow from below (`floor` of `smash.flight`).

- A box with a floor and a grille closes round him in 0.12 s and rises 260 px in 0.5 s. A blow from below stops at the floor. Who is in the box rides too, and is thrown out at the top (damage 9).
- The doors open. He can step out to either side.

### Clause: Leaves by the Triangle ("can also be buffed")

**Built** (2026-12-30): `smash.two_doors`. The foe comes out upside down for as long as it cannot act.

- As now, and the triangle stays for 1.5 s at the start and a second one at the top. A foe who touches the lower one falls out of the upper one upside down, and cannot act for 0.3 s.
- Rise from 800 to 860. Damage from 4 to 7. One pair at a time.

### Goblin: the Scrap Rocket (new)

**Built** (2026-12-30). It bangs early when a blow ends the flight (`on_struck`).

(Jon on the first idea, running up walls and faces: "seems hard to make work".)

- He straps a bent rocket to his back and lights it. It splutters for 0.15 s, then goes up for 0.6 s on a wobbling way: the wobble is always the same, so it can be learned. The stick leans it by 30°.
- It bangs at the end (damage 9, a small ring). The bang does not hurt him. If he is hit on the way, it bangs early.
- Easy to build: pushes on the clock of the move, and one hit at the end.

### Galwah: Radical Ascent

**Built** (2026-12-30): `smash.radical_ascent`. The steps are one-way ground for everybody.

**Approved in this form** (Jon, 2026-12-29, from a GPT review that he passed on). The first version had steps √2, √3 and i. That is a true tower, but no step needs the one below, so their order means nothing. In this one it does. "The mathematics determines what the player can do."

**The mathematics.** Start with 0. Each step is `x(n+1) = ±√(2 + x(n))`: √2, then √(2 ± √2), then √(2 ± √(2 ± √2)), each with a sign in front. Each root is made **from** the one before, and each has two values. **The player chooses the sign.** Three choices give eight ends, and those are exactly the eight
roots of `((x² − 2)² − 2)² − 2 = 0`. They are also `2·cos(π/16)`, `2·cos(3π/16)` and so on, so all are real and none is farther than 2.

**The value is the place.** The step stands at `x` times 60 px from where he began, and 85 px over the last one. Checked by calculation:

| Choices | Steps at (px) | Use |
|---|---|---|
| + + + | 85, 111, **118** | The way back to the stage: hold toward it. It comes ever nearer to 120, never past |
| + + − | 85, 111, **−118** | Back across at the last moment |
| + − + | 85, −111, **23** | Nearly straight up, with one wide swing |
| + − − | 85, −111, **−23** | The same, to the other side |
| − + + | −85, 46, **100** | |
| − + − | −85, 46, **−100** | |
| − − + | −85, −46, **67** | |
| − − − | −85, −46, **−67** | |

So **the last choice picks the side, and the first two pick how far.**

- **A trap in the controls.** If plus is always right, holding left ends at −67 and holding right at 118: he comes back to the stage well from one side only. So **plus is toward where the stick points at the press**, or where he faces if it is at rest. The other way is minus.
- **With no stick: + − +.** Three quick vaults, and he ends nearly over the start, 255 px up. This is the plain version, and it must reach the ledge.
- The widest vault is 196 px sideways (+ then −). If that looks like flying and not like a leap, make 60 px smaller. Do not change the ratios.
- Each vault takes 0.18 s. The sign is read when his foot leaves a step.

**What you see**

- Before each vault **both** steps show as thin glowing lines, with + and −. The one that he takes becomes solid. The other goes out.
- **The bar of the root sign is the platform**, 56 px wide. Its hook hangs at the left end. Do not write the whole expression: draw one more hook inside for each level (one, two, three), and only the sign that was chosen.
- When he lands on the third step, the eight roots show for a moment as eight small points on a line, and his lights up.
- **He is a runner of roofs.** Three different vaults: a hand vault, a twist, and a kick off the bar into the last leap. He looks pleased with himself. This is the best place in his kit for his character.

**The steps**

- They stay 1.2 s and go out from the bottom up. **They do no damage.** They hold anyone: a foe can follow him, a partner can use them, and a step can be a place to fight from. They are one-way: you can jump up through them.
- The small hit of now (3) stays, on the kick into the last leap.
- One tower at a time. If he is hit, the steps that he made stay for their time.
- A step that would be inside a wall is not made: he leaps to the height without it.

**To build:** a made one-way platform with a life in ticks, which any move can place. No move can do that now (75%): `smash.place_spring` is the nearest model. It is rollback state, and a CPU must see it as ground. **Test** the eight ends by number, the mirror of the two sides, a foe on a step as it goes out, and a return from both edges.

### The polygons

- **Projectile: Recoil** ("looks good"). She aims for 0.15 s and fires a real shot; the kick sends her the other way at 780 px/s. With no stick she fires straight down. **Built** (2026-12-30).
- **Pugnacious: the Long Uppercut** ("looks good"). If it lands, the foe goes up with him and he slams them down (damage 5 and 9). If not, it is the uppercut of now. **Built** (2026-12-30).
- **Pointed: the spin, better** ("I do like the spin. I like the Link sort of one"). Now: five boxes of the same size, a blink of a slash for each. New: she turns three full times, both swords out, and rises **as** she turns, not in one push. In the air it draws foes in and carries them up; the last hit sends them away.
  On the ground it does not rise: a wide low spin, damage 2 five times and 6 at the end, that can be charged for 0.6 s. One long blade trail as a flat ring, which closes in the last turn. Keep Jon's four cases ([reviews](moveset-reviews.md)). **Built** (2026-12-30): she turns and rises together. Open: the held spin on the ground.

### GNU-ton and Alice

- **Alice: as she is.** ("Already fine.")
- **GNU-ton: his portals, and gravity** ("That's actually kind of cool"). The exit pulls foes toward it for 0.5 s, 150 px round, 300 px/s at most. It ends with a small push down. An apple falls out after him. **Built** (2026-12-30): `smash.gravity_well`.

## The eight with one body

Jon: "otherwise these look pretty good". Give each a rule for the whole set, not 13 new inventions:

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

**Built** (2026-12-30). `smash.left_blow` is the echo and the sign, and `smash.slick` is the oil. Carl's planet is `carl_moon_fx`, and its three boxes are one swing.
Open: to feel each of them in play. The numbers are first guesses.

## Better hits, for everyone

- **A swing moves.** Give a swing three boxes that follow the drawing, one after the other. The format has this now: more windows in one move. **Built** for each move that has a clock in `fighters/*.ron` and takes its area from the drawing: `move_timing_over` gives it up to three keys, end to end.
- **A good spot.** A second, smaller box with more damage, its own spark and sound: the tip of a blade, the end of a kick.
- **A strong hit is seen and heard:** a longer pause, a small shake, its own effect and its own sound.
- **Each fighter has one colour and one shape of effect.** No plain white arc for a scholar who writes symbols.

## Order

1. [The blinks](blinks-that-go-where-you-aim.md), step 1: two small faults.
2. [Eve](eve-uses-her-invisibility.md).
3. **One fighter at a time, the whole kit:** the up special, the rule of the attacks, the effects. In this order: PCA (with his glider), Mallory, Carl, Emmy, Ramen Nujan, Oiler (new geyser), Shadow Oni, Wren. Then the others.
4. The neutral, side and down specials of the plain ones. **Designed so far: PCA's and [Mallory's](../engine/mallory-probability-techniques.md#the-three-specials-jon-2026-12-29). The others are the talk with Jon.**

For each fighter: film it before and after with the inspector, check that the recovery still comes back from the same places, and run 20 CPU matches to see that no one move wins them all.
