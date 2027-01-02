# Bosses (game content)

**State:** the fights on this page are built. This page owns their design. The
engine rules are in
[boss encounter architecture](../../systems/boss-encounter-architecture.md).
The source owns the numbers.

## The design language

> Every boss is a failed objective function.

A boss is a character whose flawed optimization the player reads, exploits and
out-learns. Its defeat is the player demonstrating a better policy than the
boss's.

## What every fight shows

- **The boss is in view** ([staging](../../systems/boss-encounter-architecture.md#the-staging-of-a-fight)).
- **The danger is lit before it hurts.** A hazard that has no picture of its
  own gets an attack mark, from a conductor or a technique. A hazard that
  outlasts its move gives the mark a `hold_s`.
- **A blow is drawn as its owner's.** A geometry strike uses the character's
  `attack_vfx` sheet. One that goes out all round the body is a ring.
- **The arena is the boss's own place.** A practice arena takes the biome and
  parallax theme of the story room.
- **The health bar names the boss,** so its floating name is hidden in a fight.

**The fall and the reward.** A boss whose fall ends the fight takes
`slow_motion_finish`. GNU-ton and the bossofthegame do not: each has a staged
ending of its own. A boss's chest (`reward: DropChest`) falls where the boss
fell and stays until it is opened. Write a reward that `grant_pickup` can
spend: a `Custom` id pays nothing. The Barrow King, Mother Lode and the Gram
Reaper drop no chest on purpose, because their rooms open onto what they
guarded (the grave goods, the ore behind the seam, the treasury). A chest does
not land on a `MovingPlatform` floor, such as the Reaper's ballroom tiles.

## The Perfect Cell-ular Automaton (the exemplar)

He is not a special-case boss. He starts as a person who talks, and he fights only
if the player chooses "Challenge". He has one body and one control road, peaceful
or hostile.

- **Concept:** a cellular automaton. His ranged tool is a Conway glider.
- **Kit:** melee, jump, flight, the glider, a blink to evade, the aerial dive and
  perch, and `cellular_pulse`. The glider, the blink and the flight are abilities of
  the body, so a player who possesses him has them.
- **Place:** his own ring, `perfect_cellular_arena`. He also stands in
  `hall_of_characters`.

`imperfect_cellular_automaton` is a separate character who wears the same move
table. He stands in `automaton_arena`.

## Bosses with no section of their own

- **Clockwork Warden** reads the player's patterns. To beat it, break the pattern.
- **Great Puppy Slug** is the small boss of Hobford's salt mine. It comes back when Scout
  rests (`respawn: OnRest`).
- **Mother Lode** is in the cavern at the bottom of the Science Dimension's Elemental Mine.

## The Tyrant King (T-rex) — rework (2026-10-05, Jon)

**The fight: a pattern boss, metroidvania style** (Jon, the same day: "I don't
like the stand under his feet gimmick … make it a polished excellent 2d
metroidvania pattern based boss fight"). No safe spot: his body hurts to
touch, and every place you can stand is answered by some move. Each move is
learnable: a distinct tell (pose, sound, dust or shine), one honest dodge, and a
recovery that is the punish window. Damage comes from reading him, not from
hiding.

- **Phase 1 — The Hunt.** *Snap bite* (you are in front: the head rears, the
  jaw glints, he lunges one stride; dodge back or jump the lunge, then hit the
  lowered head). *Charge* (you are far: a roar and a foot scrape, then he runs
  the hall and cannot stop; get on a ledge or jump the lowered head. He hits the
  wall and is stunned with stars, the long punish window). *Tail whip* (you are
  behind: the tail coils, then sweeps low; jump it, punish the turn).
- **Phase 2 — The Quake.** *Stomp* (he rears onto one leg and stamps, and a
  shockwave runs the floor both ways; jump it). *Rock fall* (a crash or a stomp
  shakes rocks from the ceiling, with dust and shadow tells). *Ledge snap*:
  standing on a ledge is no refuge, because he snaps up at it. The bite becomes
  a double.
- **Enrage — Extinction.** A roar that blows you back and shakes the ceiling,
  charges that turn once and come back, and a leap that lands where you stood
  with a quake.

**Body.** One world box, sized from the art. His feet are on the floor. The player
hits the hulls of his head, body, tail and legs, frame by frame. His mouth, tail tip
and stamping foot hit the player, from the same art. `ambition_content_modules::trex`
conducts him. The engine's `ambition.combat.body_hold` gives the jaw grab: seize,
shake, throw, and mash to get out.

| phase | attack vocabulary | opening / escape |
|---|---|---|
| Hunt | `trex_bite`, tail whip, ledge snap, charge into wall | dodge bite/tail, leave ledge, punish the lowered head or stunned wall crash |
| Quake | double bite, stomp with shockwaves and falling rocks, jaw grab, bird call | jump shock, move from shadow, mash free of the jaw; punish recovery |
| Extinction | blowback roar, aimed leap/quake, returning charge and raptor call | evade marked landing and charge reversal; punish the crash |

The called flock changes its kind of bird on each call. At most four minions live.

## The Hunny Horror — the hug (2026-10-14, Jon)

A stuffed bear the size of a door, **sweet at rest and horrific when it attacks or is
angry**. He has no red shirt (it is not in the public-domain bear) and no scars
(Jon). He is in `hunny_horror_arena` only.

**The rule of the fight: his face is the tell.** Sweet, he is harmless: his
body does not hurt to touch while he walks or sits. Every attack turns him
into the monster first (fur up, glowing eyes, teeth), and only then does
anything hurt.

**Distinct from the T-rex** (Jon: "make sure that this boss feels distinct from the
trex"). He does not charge a wall, flop on the floor or bring down the ceiling.

| move (pattern key) | what it is | the dodge | the punish |
|---|---|---|---|
| swipe (`hunny_swipe`), maul from phase 2 (`hunny_maul`) | claws in front, the maul twice | back off / jump | after the follow-through |
| hug (`hunny_hug`) | arms open wide and a giggle; caught, squeezed and thrown | do not stand in the open arms; mash out | |
| honey (`hunny_spit`) | globs lobbed in arcs; each lands in a puddle that SLOWS any actor in it (it does not hurt) | leave the landing spots; jump the puddles | |
| red balloon (`hunny_balloon`) | a red balloon in his paw; he rises on it over the room, lets go and pounces at where you are; the balloon floats on and pops on the ceiling | move off your spot as he lets go | he sits dazed where he lands, bees round his head: the long window |

Each cycle ends with the balloon; enraged, it comes twice a cycle and the
honey five globs at a time.

The slow is an engine ability (`BodyCombat::slow`, `ambition.combat.slow_bodies`).
His music is `hunny_horror_lullaby`: a music box that goes wrong.

## Wolfenstein — the leash (proposed 2026-10-17, Jon: "really make it something special")

[The Wolfenstein fight and the shared aura](wolfenstein-fight-and-aura.md) owns the
work on both halves of this fight. This section owns his identity.

**Jon's rulings (2026-10-17):** he is a biped, and "some of these all 4s concepts are
good". He fights upright and goes down on all fours to stalk, to gather a pounce and
when he is spent. He has his own music: a stiff march that detunes into a howling
theremin theme.

**The look (Jon, the same day):** the Frankenstein half must read: "make
the whole body a lot more muscular, think lurch from The Addams family,
probably bigger though ... big green hands"; "a full coat ... I'm okay with
the coat being open or ripped to show chest and abs"; "he needs to have the
armband"; the head bigger, in proportion; a hand pose for each attack; the
slash trails drawn from the claw tips. The lightning plays off the bolts in
his neck. Art is hand authored; particles and shaders may add light and pop,
cheaply, and the fight must work with them off.

**His failed objective: obey.** The regime sewed a wolf into a soldier and
gave it orders. The soldier obeys; the wolf cannot. Each phase, the leash is
looser. He runs on electricity (the bolts in his neck), and each big move
spends charge. He over-commits to the order and to the hunt. When the charge
is spent he goes flat: that is the long punish window, at the end of each
cycle.

**The arena is his laboratory throne room** (`castle_godwin_throne`, 1920 x
896): the iron throne, two Tesla coils, two side galleries and a high gallery.
The coils are part of the fight.

**How it starts** (Jon, 2026-11-11: "he should likely be on a bench with a sheet
covering him to start, (sleeping so no tongue and dead droopy eyes), waiting, and then
he powers up").

| phase | name | how he moves | what changes |
|---|---|---|---|
| 1 | The Order | upright, a heavy lurch at you | drilled and slow; one move at a time; long tells |
| transition | The leash breaks | staggers to the coils | lightning hits him, his stitches flare, a howl |
| 2 | The Wolf | hunched low, fast | lunges in chains, the wall bound, the pack |
| enrage | Insanity | twitching, faster | chains of 3 |
| death | | | the charge dies out; a short howl, then "Sorry." |

### The moves (each is a `Special` that the `wolfenstein` conductor performs)

| key | what it is | the tell | the dodge | the punish |
|---|---|---|---|---|
| `wolf_rake` | claw rake, a step on each blow; 2 blows (phase 1), 3 with an overhead last (phase 2 on) | the arm cocks back, a snarl | back off, or jump over him after the first blow | after the follow-through |
| `wolf_hammer` | two fists high, slam; a shock runs along the floor both ways (2 in enrage) | he rises on his toes, fists up (long) | jump the shock | his fists stick in the cracked floor; he pulls them out |
| `wolf_lunge` | low, then a bite lunge across most of the room; he skids and turns | he drops low, hackles up, jaws open | jump over him, or go up to a gallery | the skid and the turn |
| `wolf_bound` (signature, phase 2 on) | a lunge into the wall, he kicks off it and lunges back | the same drop, and a look at the wall | jump the first lunge, then jump again | he lands in a crouch, out of breath |
| `wolf_howl` | head back, a ring that pushes you off him; phase 2 calls two Failed Prototypes once; enrage calls lightning | a deep breath, the chest heaves | walk out | the howl itself (he stands still) |
| `wolf_galvanize` | hands on his bolts; sparks mark three spots (one under you, galleries too); lightning strikes them | the sparks on the floor | leave the marks | his arms shake after it |
| `wolf_flatline` | the charge is spent: he sags, his head drops, the bolts sputter; then a coil arc jolts him back up | the bolts flicker out | none needed | the long window (about 2 s, shorter later, never under the floor) |

A cycle is chosen, not fixed: each phase is `Select` arms on where you are
(near: rake or hammer; far: lunge; above: galvanize; behind: howl), and each
cycle ends in `wolf_flatline`. Body contact hurts only while a strike is live: not in
its tell, and not in the window after it.

**Distinct from the T-rex and the Hunny Horror:** no charge into a wall with a
daze (T-rex), no pounce from above with a daze (the bear). His window is a
scheduled one that the tempo of the cycle builds to, not a stun from a
mistake. The wall bound uses the wall. It does not crash into it.

The fight must work with particles and shaders off.

## The Inugami — the wolf unsewn (Jon, 2026-10-20)

The Inugami is Wolfenstein's head, freed from the obedient body. He falls, his neck
stitches rupture in red fire, and the head rises with its own title, health, save
record and chest. It sleeps until he is cleared (`wakes_after`).

- **The look.** The head and its fire glow red. Four blue hitodama go round it **only
  while it is warded**. The encounter must work with shaders off.
- **Morinu** (`npc_ninja_morinu`) is a green-eyed ninja with a white scarf and paper
  talismans. She is **not** the Shadow Oni Leader. She casts; she does not cut the
  head.

**The sequence.**

1. **Throne room duel.** It has no ward. The health bar starts after the rise.
2. **Ward and escape.** The hitodama kindle, and no blow hurts it. It crashes
   through the east gate, then lets the player through.
3. **The chase.** The route goes right, down a shaft, and left under the castle.
   Its lunges and lightning drive the player forward. Contact alone does no damage.
4. **Morinu's spell.** In the last hall she puts out the ward.
5. **The hall fight.** Phase 2 and the enrage.
6. **The last stand** (Jon, 2026-11-11). At its last hit point it bursts, unhurtable
   again. Morinu's great seal holds it, and the next blow kills it in hell's fire.
7. **Return route.** Morinu opens the bars of the old drain in the west wall of the
   last hall (`castle_godwin_way_out`), and the drain's mouth in the gatehouse. The
   copy in the Hall of Bosses has an open door.

**Attack language.** It hunts as a dog: it gathers before a lunge, pounces jaws
first onto a marked floor, lashes a broken ghost leash (its slack is the punish
window), and howls a ring. `inu_storm` marks the floor and calls lightning. It is not a
generic fireball boss.

**Movement.** It does not teleport, and it does not go through an obstacle. A camera
never decides where it is.

### Open: the new order of the fight

Jon played the fight and changed its order. Story source (private): `arcs/castle-godwin.md`, "Encounter sequence". <!-- cite-ok: ambition_story path -->

1. **No duel in the throne room.** The ward burns from the rise, and the head grows at once. Give the change and its
   music time to be seen. Step 1 of the sequence above goes away.
2. **Morinu comes before the music starts to run.** She tells the player to run, and why: the dog needs exercise.
3. **She leads the chase.** She goes ahead by grapple, can be seen for most of it, and calls short hints.
4. **The last hall looks like a dead end.** The dog is tired, so her talisman works now. Then the hall fight and
   the last stand stay as they are.
5. **A retry starts at the rise** and not at Wolfenstein. Check this after the change.

Keep the three stages of Wolfenstein, his tells and both pieces of music. His jumps are too erratic: measure
how often and how far he jumps in each stage, then make them fewer and readable.

## The Supreme Leader — total control (built 2026-11-21)

The ruler of the Nazi Dimension's regime, from the concept sheet
`assets/concept_art/misc/Supreme Leader Character Design Sheet.png`. He is
**not** Wolfenstein, and he is not fought in Castle Godwin (which is not the
capital). Ruled 2026-11-26 ([Q182, Q183](../maintainer-decisions.md)), for now: he
is called by his title, and he is fought in the existing Hall of Bosses
encounter; the capital, the story route to him and his history come later
with that story content.
The regime fought the Gate Authority to a stalemate; the fight does not
retell it.

**The failed objective function: total control.** He tries to control every
part of the battlefield. His orders go through a **Command Uplink**, a mast
he calls down into the room; while it stands a tether runs from its dish to
his sceptre and he cannot be hurt while he gives an order. The plan is
brittle: break the uplink and his orders still go out, but nothing answers
them. He stands with a hand to his ear, shouting into it ("report"), open to
every blow. The player beats him by turning his own system into his
weakness, not by out-damaging a wave of summons: there is one uplink at a
time, and the uplinks never come back by themselves.

**The look.** A long black coat with a broad crimson front band, a
cream stripe and a gold edge; a high collar flaring behind his head; a
crimson cape lined in cream; a gold aiguillette; black gloves, crimson
cuffs, tall black boots. Dark swept-back hair with one grey streak, clean
shaven. The regime's sigil is an invented mark, a winged arrow rising on a
gold disc. No real uniform, insignia or person is copied. His sceptre is a
gold staff whose ring holds a crimson orb: a gate device.

### Phases

| phase (HP) | name | his network | what changes |
|---|---|---|---|
| intro | the address | the first uplink comes down at the west end | he addresses the room, arm thrown out; his name card |
| 1 (100–65%) | the Command | the west uplink, its lines firing east | the lines and the decree (orders), precision and the sweep (his own) |
| beat | the Contingency | the west uplink is sent away; a new one comes down at the east end | the lines now come from the other side |
| 2 (65–30%) | the Disruption | the east uplink | the crossfire and the gate step join; the decree marks five places, precision fires four bolts |
| beat | the Emergency Powers | the uplink is drained into his sceptre and goes | he grows (1.1x); a red crackle stays on him |
| enrage (<30%) | the Emergency Powers | none: no order needs one now | the Mandate and its overheat; chained gate steps; five bolts |
| defeat | | | he goes down on one knee on his sceptre, defiant; the orb opens a gate behind him and he falls back through it. He is beaten and gone, not dead, and the regime stands |

No phase is an invulnerability phase: his guard holds only while an order
runs through a standing uplink, and only the beats between phases (1.8 s)
are not fought.

### The moves (each a `Special` that `ambition_content_modules::supreme_leader` performs)

| key (seed) | what it is | the tell | the dodge | the window |
|---|---|---|---|---|
| `sl_lines` (sweep) — order | the uplink's low line down the room (22 over the floor), then its high line (104) 0.55 s later | he points at the uplink; red sight lines from both pods to the wall | jump the low line, be down again before the high one; or be behind the uplink, or on a ledge | the rest after it; with the uplink broken, the whole order is a "report" window |
| `sl_decree` (projectile rain) — order | reticles under you and either side (five in phase 2); a shell falls on each, one after another | the sceptre raised; red reticle lines from the ceiling | leave the marks | the rest after it |
| `sl_crossfire` (beam) — order, phase 2 | the high pod's sight line follows you, locks, and fires along the lock | the tracking line, then a lock flash and cue | leave the locked line | the rest after it |
| `sl_precision` (spread volley) | the sceptre levelled; 3/4/5 bolts that lead you | the aim pose and its sight line | dash or walk across them; a parry turns each one back on him | the rest after it |
| `sl_sweep` (slam) | the sceptre wound back and swung through everything in front of him | the wind-up | back off, or be behind him | his follow-through (0.45 s) and the rest |
| `sl_gate_step` (dash through), phase 2 on | a violet ring opens past you; he steps out of it and sweeps toward you | the ring growing, his cape swirling round him | leave the ring's side of you | the follow-through |
| `sl_mandate` (zone denial), the signature, enrage | the orb's beam swept from high in front of him down to the floor at his feet, 720 long | feet planted, sceptre out in both hands, the orb blazing; a sight line along the first angle and its full reach | get behind him, or past its reach | the sceptre overheats and vents: the long window (1.8 s rest) |

He is in the War Room (`hall_supreme_leader_war_room`), which has one door, from the
Hall of Bosses. This is his one placement, so it is a real encounter and it is saved.
The uplink takes six blows, then eight.

## A NEW CAR! — straight-line momentum (Jon, 2026-11-29)

The prize of Monty Carlo's game show in Hylbert's Hotel (`math.yarn`
`hotel_monty_carlo`). A contestant who wins goes through the door that hid
the car to see the prize. The name card says **A NEW CAR!**, and the car
drives in at the contestant. The art is GPT's `math_show_car`: the same red
convertible as the plain prize, with headlamp eyes, a grille mouth and
damage rows. The music is `drive_on_down`; the ballroom keeps
`the_cost_is_correct`.

**The failed objective function: maximum speed, minimum steering.** The car
optimises speed toward the contestant and nothing else. It goes in straight
lines only. To change direction it must brake, skid and turn round, and when
it lands from a jump it spins out. The player wins by reading which line it
will take, getting off that line, and hitting it when it cannot drive: in
the air, and while it brakes or spins out. On the ground at speed, its steel
turns every blow (its guard).

**Defeat: totaled.** The last hit crumples it: the hood flies up, the tyres
go flat, steam and smoke, an explosion. The math dimension loves totals, so
the wreck shows `TOTALED!` and Monty adds it to tonight's tally.

### Phases

| phase (HP) | name | what it does | what changes |
|---|---|---|---|
| intro | the reveal | the name card; the car revs, honks and drives in from the closet's far end | |
| 1 (100–66%) | the test drive | charges from wall to wall; donuts | the plain lines: jump over it, hit it while it brakes and turns |
| beat | the upgrade | horn fanfare, flash | the portals come |
| 2 (66–30%) | the stunt drive | drives into a portal in the wall ahead and jumps out of a portal that opens in the air at the side, or up out of one in the floor under the contestant | stay low or jump, as the height of the exit portal tells; hit it in the air and when it spins out |
| beat | the springs | its wheels sprout coil springs (a bounce, a boing) | |
| enrage (<30%) | the suspension | charges that spring up off the floor near the contestant; portal jumps that spring again when they land; a dive out of a portal over the contestant into one in the floor, and out of the far wall | a squat and a coil glow tell each spring: on a spring, stay low and run under it |
| defeat | totaled | | the wreck, `TOTALED!`, the explosion |

### The moves (each a `Special` that `game/ambition_content/rhai/new_car.rhai` performs)

| key | what it is | the tell | the dodge | the window |
|---|---|---|---|---|
| `car_charge` | a straight run to the far wall at speed; it brakes and skids at the end | it faces you, revs twice and holds (the `windup` row), exhaust smoke, a honk | jump over it (it is low), or be past its end | the brake, the skid and the turn round (`brake`, `boss_turnaround`): its guard is down |
| `car_donut` | donuts on the spot: a ring of tyre smoke that hurts | the front wheels turn in, the rear tyres smoke | stand clear of the ring | it is dizzy after (`recover`) |
| `car_portal_jump` (phase 2 on) | it drives into a portal in the wall ahead; the other end opens in the air at the side, and it comes out in an arc. A high end: it flies over the middle. A low end: it comes in flat across the floor | the exit portal opens first, at the height that tells the dodge; a rising whoosh | high: stay low; low: jump | in the air (its guard is down), and the spin-out when it lands |
| `car_spring_charge` (enrage) | a charge that springs up off the floor before it reaches you | a squat on the springs and a yellow coil glow, with a coil sound, 0.5 s before | stay low and run under it; a jump meets it | the hard landing and spin-out after |
| `car_leap` (phase 2 on) | it drives into a portal in the wall; the other end is in the floor under you, and it comes up out of it nose first | the floor end opens first, under where you are, and a column is marked over it | leave the column | in the air, and the spin-out when it lands |
| `car_dive` (enrage) | it drives into a portal in the wall; the other end is high over you, and it comes down out of it nose first. A portal opens in the floor under it to catch it; its other end is in the far wall, and the car comes out of it on the floor, level, going the way it went in | the ceiling end opens first, over where you are, and a column is marked under it | leave the column; the catch in the floor is a way out too | the brake, the landing and the spin-out after it comes out |

### Where and how

- **The arena** is the show's stage, `math_hotel_ballroom`. The car comes in through
  one of the three doors (`arrives_in`) after the contestant wins the round that hid
  it. See [the Monty show](monty-show-exhibition.md).
- **A new try.** The story banks a won round with a checkpoint. A contestant whom the
  car kills comes back to the stage with the car there.
- **A charge goes where there is room to drive.** If the contestant is against the
  wall behind it, it charges the long way across the room.
- A car that still spins out when its strike comes goes when it can.

## Overflow — the counter (built 2026-12-23)

Jon (2026-12-23): "It might be nice to be able to put it in there and
actually have it be a fun boss." and "put him in neural".

**The idea.** A number hangs by him. It holds eight bits. Each
attack he makes adds 14, and each point of health that he loses adds 9. The
higher the number, the more each attack throws. Past 255 it goes round to
000, and he falls to the floor, open, for 4.5 seconds. The player's own hits
bring the opening nearer and make the way there harder. After the first
time round, a shot of his fan that leaves by one side of the room comes in
at the other side; a light shows the place half a second before.

| Move | What it is | A fuller number |
| --- | --- | --- |
| `ov_shift` | a fan of shots, the middle one at where you stood when it began | adds two shots for each 104 |
| `ov_claws` | he stoops to the floor beside you, both claws out to the sides at once | they reach further |
| `ov_burst` | he comes part of the way down to you, and a ring of light opens off his body | the ring is wider |
| `ov_flood` | from the second phase: values fall across the room, all but a lane beside you (the light on the floor stops there) | no change |

The story fight is in the Register (`neural_register`,
[the Mind in Automaton](automaton-dimension.md#the-mind)). The eight cells on its wall
show the number in binary. The conductor is `rhai/overflow.rhai`.

## The Mockingbird — air chase (proposed 2026-10-06, Jon; built 2026-10-06)

A big mecha jet with a hooded, skull-like face, a lipless grin, rigid wings with
missiles, and two claws.

- **The chase.** It holds one side of a sky that never stops, and chases burning
  flying sharks. The sharks are the player's footing. The fight must work for a
  player who cannot fly.
- **The way in and out** (Jon, 2026-10-06). A shark swoops down to the shore room and
  carries the player up. A shark catches a player who falls. The chest falls to the
  shore.
- **Its guard.** A hit clangs unless it dives, hangs winded, flies home, or makes the
  low pass of its strafe.

Jon, 2026-10-09: "After enough damage the mockingbird needs to light itself on fire
(not because it is damaged, but because it is angry). That is phase 2. Then after more
damage it triggers phase 3 where the red fire turns into blue fire (cold fire) and the
mockingbird gets even angrier. The mockingbird also needs to shoot lightsabers from
its mouth, which are also on fire. And it turns out that the only way to kill a
mockingbird is by hitting it with the moon."

- **Phase 2:** red fire, and three burning lightsabers that fly out and come back.
- **Phase 3:** cold fire, and the fight climbs into space. No blow of the player hurts
  it now. The sharks stay.
- **The moon** crosses the room on a marked lane. It kills the bird if it reaches it
  while it dives or hangs winded. So the player lures a dive onto the lane. The bird
  never goes there by itself.
- Space is made of authored parts (`backgrounds/sky_parts.py`), not a shader (Jon,
  2026-10-24: "perhaps we should be using part-based spritework there").

## The hall of bosses: its own instances, and life switches (proposed 2026-10-06, Jon)

- **Every boss has a copy in the Hall** (Jon, 2026-11-11: "Gram reaper (and more
  generally all bosses) should be in the hall of bosses, and we should have a check
  that fails if they aren't").
  `every_boss_of_the_shipped_rooms_has_a_copy_in_the_hall` is the check.
- Each copy has its own room and placement. Hall progress never clears a story
  placement.
- A room states `practice` if its boss has a story room. A practice boss gives a small
  purse, and no gauntlet, ability or quest step. A boss that is only in the Hall is a
  real encounter.
- The life switches show the live saved state. Green to red kills with no reward. Red
  to green brings the boss back.

## GNU-ton — Standing on Shoulders

GNU-ton fights on the shoulders of the giants. The fight joins a pattern boss with a
platform fight (Jon, 2026-10-11: "it also blends this pattern style boss with a
fighting style boss"). In the Science world, fight him
in `gnu_ton_shoulders`. The entry ledge and the tree platforms are in `science.ldtk`.
The Hall of Bosses leads to `gnu_ton_arena`. It uses the tree placements,
apples, and one-way platforms from the Science arena.

- **Attached arms.** The first hammer shows an outlet that the player can jump
  into. The return path puts the player near the right shoulder. Later blows
  select the exit from the target's position. The arm and its hit volume use
  the same portal pair. The outlet clears the other aperture, the walls, the
  floor, and the giant's body. The portal opens during the tell. The limb
  swings through it on the strike, and the impact cue plays when the limb
  hits a body or touches a solid surface.
- **Clamp.** Both openings appear before the giant extends its arms. The lines
  close around the arms, the giant reacts, and the first detached strike shows
  how the fists can move away from it. The room's views frame the giant during
  the change. The fight music decreases in level during the clamp.
- **Detached arms.** Pendulum, fluxions, and Newton's cradle give different
  paths to evade. A hoof stomp sends a wave toward the target. Jump over the
  wave and enter the portal behind it to board the giant. The return mouth
  opens above the fighters on the shoulder. The giant's walk and buck keep
  its body on the floor. Its animated back moves with its pose.
- **Apple rain.** Each source mouth is above a tree platform and below a branch
  with authored apples. The projectiles fall through these mouths and leave
  the outlets above the target. The outlets stay open after the last wave.
  Jump into one to land on a tree platform above the giants. Drop from the
  island as a giant passes below to reach its back. The first completed rain
  can trigger GNU-ton's golden apple and his fall to the floor.
- **The duel.** Attack GNU-ton directly. The fists carry attacks and do not
  share his health. Detached fists turn strikes aside and can lift the fighter
  who strikes them. The scholar uses the fighter move table for strikes and
  uses its strike coverage to choose a move. He can walk along a shoulder,
  roll, jump the neck, and strike while crossing it. The giant stops for a
  pursuit portal. GNU-ton drives his body through after the portal system
  confirms the pair is open. A strike during the tell can stop the maneuver.
  The player can follow before the pair closes. If a blow throws GNU-ton
  off the giant, he uses a portal to return. He falls through it in the air
  or enters it from the floor, then lands on a shoulder. A return pair
  stays open 4.5 s, so the player can follow him up; its exit hangs clear
  of a standing body on the shoulder.
- **GNU2.** After the call, the second giant walks through the entrance pair
  from its cell. It takes a position beside the first giant. The stomp route
  can board it, and GNU-ton can change giants during a duel. GNU2 throws a
  portal punch at a player near the floor during a rest in the first
  giant's attacks. Its hidden fist bodies follow it through the entrance.
  During a punch, the fist and its hit volume pass through the attack pair.
  Both giants are standing surfaces. GNU-ton's defeat
  clears the encounter and opens the way home.

**Three phases** (Jon, 2026-12-09). Each adds a source of pressure.

1. **Boarding.** The giant punches through portal pairs. Each pair stays open for at
   least 3 s, so the player can read it and go up through it. On the back the scholar
   duels, and the third blow makes the giant buck.
2. **The platform fight**, the longest. The turn comes first: an apple rain, then the
   clamp. The shared fighter brain owns the scholar, and the giant never bucks.
3. **The enrage.** GNU2 walks in before it. The player meets the scholar, the fists of
   the first giant and the portal punches of GNU2.

**The rules of the duel.**

- The conductor takes the scholar only for a scripted act: the clamp, the call, his
  arrival, eureka, the buck and the finale. The fighter brain has him at all other
  times.
- Under the brain he takes a blow as a fighter: launch, hitstun and hitlag. Under the
  conductor he stands.
- He picks a move that can reach the player. He can read and guard a strike, and he
  is open during his move and for a time after it. So make him miss.
- Each pair to the giant stays open for 4.5 s, so the player can follow him.
- His portal recovery is protected. Other moves can change.
- Use the same geometry and range for his Smash kit and his boss kit.

**His body parts.** "The armless thing for when we do portals and disjoint arms should
be the exception, not the rule" (Jon). The giants are drawn with whole arms unless an
arm is in a portal.

**GNU2 is an escort.** No hit lands on it, it has no bar, and it falls with GNU-ton.

**In Smash** his smash attacks are his giant's fist, out of a portal. In this fight he
has the book (Jon, 2026-10-11: "obviously he doesn't get those in the ambition game").
The portal there is the engine's line: "we should not be authoring 3d black holes for
portals. Use the portal presentation tool even though these are fake portals."

GNU-ton and each giant are separate combatants (`fights_beside`). Neither rides the
other, and his conductor poses him on the shoulder. At the end he yields, and the
player can talk to him (`gnu_ton_at_rest`, `ambition.boss.yield`). See
[encounter debts](gnu-ton-fight-debts.md) for work on the art and its places.

## The Smirking Behemoth — its eye beam (2026-10-13, Jon)

Jon: "his eyes glow, but they should shoot some sort of laser beam or projectile at the
player". He shoots from the eye as he walks, with the `eye_beam` look. The pillar by
the door is cover.

## Mode Collapse music (Q148)

The final game wants a track of its own: a loop that degenerates. It is
`mode_collapse_boss`, in all four phases.

## The fights against the fighter brain (2027-01-01)

`fight_discovery --policy fighters`, levels 2, 5 and 9, two seeds for each, 120 s at most.
The player has 60 health. This measures a player who only strikes and dodges. It is not a
rating of the fight.

| Boss | Won | Hits taken (median of a level) | Time to win |
|---|---|---|---|
| Clockwork Warden | 6 of 6 | 5 to 6 | 20 to 23 s |
| Overflow | 6 of 6 | 6 to 11 | 35 to 50 s |
| Mode Collapse | 6 of 6 | 6 to 9 | 45 to 58 s |
| Marshal Gallus | 6 of 6 | 13 to 19 | 60 to 70 s |
| Barrow King | 5 of 6 | 4 to 5 | 28 to 34 s |
| T-rex | 5 of 6 | 19 to 28 | 71 to 106 s |
| Flying Spaghetti Monster | 5 of 6 | 28 to 48 | 96 to 118 s |
| Mother Lode | 2 of 6 | 5 to 16 | 43 s |
| Mockingbird | 0 of 6 | 21 to 24 | |
| Wolfenstein | 0 of 6 | 36 to 38 | |
| Gram Reaper | 0 of 6, six defeats | 8 to 9 | |
| Great Puppy Slug | 0 of 6 | 1 to 5 | |

- The slug stops at 13 health until it eats. The brain does not feed it, so the fight does
  not end. That is the rule of the fight, and not a fault.
- The Warden is the easiest fight here, and it gets quieter in its second phase. Mode
  Collapse does too. The Gram Reaper does the most damage for each hit.
- GNU-ton, Tad Large and the bossofthegame have no row: the brain does not climb, and a
  scene starts the other two.

## Papa Bear and the coal

In part. He turns into `npc_coal_bear_elemental`, one size larger, when he fights the player in the salvage yard
(`west_the_bear_resists`). The story also has a battle at his own coalfield, where he fights on the side of the town. That one is
not built. He takes in loose coal, and with each heap he is larger, heavier and
harder to hurt. He can burn, throw hot pieces, and mend with more coal. Show the growth in three sizes at least. Place:
[the coal town](western-story-places.md#a-coal-town). Story source (private): `arcs/western-power.md`. <!-- cite-ok: ambition_story path -->

## The God of the Shell

Not built, and optional. A large shelled creature that the ghost pirates worship; a giant hermit crab is the liked look.
The attacks are jokes about Unix shells: Bash (a slam), Fish, C Shell, Secure Shell (a closed guard). The shell breaks at the
end. The reward is a permanent upgrade with an aura of its own, which a death does not take away. Why he fights and where he lives are
open; try the coast by [the ghost ship](world-composition.md#the-ghost-ship). Story source (private):
`adventures/god-of-the-shell.md`. <!-- cite-ok: ambition_story path -->

## A gate to defend

Not built. An opponent fits a part to a ring. If the part is fitted, the gate closes. If the player wins, the gate stays open. The fight needs an objective that both sides can see: the
part, its progress, and a way to stop it. First place: `eureka_gate_court`. Story source (private):
`arcs/`, the scene at Science. <!-- cite-ok: ambition_story path -->

## Open

- **Hall copies that pay the story reward (P3).** `practice` is false for
  `trex_arena`, `gnu_ton_arena`, `flying_spaghetti_monster_arena` and
  `overflow_arena`. Each of those bosses has a story room now.
