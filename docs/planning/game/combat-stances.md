# Combat stances

**State:** built. Three stances are in the grid. A retune waits for Jon's word.

Jon (2026-11-27): *"I was wondering if you could implement variants of the
players kit (if you don't have space in inventory you can remove any item that
doesn't actually do something interactive in game). But I want a combat stance
1, 2, and 3. with 1 being the current, and 2 and 3 being your proposed
versions. I still want something that feels like the knight or hornet, but
also its own thing, maybe a bit of marth / lucina in there. The combat stances
should replace the entire hit kit (a pogo is always available, potentially in
different forms), but the tilts, smashes, aerials might change."*

## The mechanism

A stance is an item, as the dashes are: three rows in one exclusive slot
(`stance`), so wearing one takes the slot from the others. Stance I is the
body's own kit (an empty row, as `dash` is the body's own dash).

A row **rebinds** verbs: `rebinds: {"attack": "lunge_thrust", ...}`. The moves
are authored in Scout's own table (`data/movesets/player_robot.ron`) under
their stance's prefix, so every move has one owner and the repertoire fold
(`ambition_characters::repertoire::effective_repertoire`) stays the one place
a body's kit is decided. A rebinding to a move the body's table does not have
changes nothing (a stance row on another character is inert), and taking the
row off gives the verbs back, as `lends` and `withholds` do.

A stance rebinds the whole home hit kit: `attack` and its directions, the air
attacks and their directions, and the three smashes. Specials, grabs and the
taunt are the character's and stay.

## The stances

Each has a pogo: its down-air bounces on what it strikes (`pogo_bounce`).

| | I — Edge (the current kit) | II — Lunge | III — Crescent |
| --- | --- | --- | --- |
| Feel | The knight: a 1-2 that roots no one, short and safe. | Hornet's momentum, Scout's own: thrusts that carry the body, reach over width. | Marth/Lucina spacing: wide arcs with a sweet spot at the tip. |
| Attack | Rise, fall, thrust (or rise-fall-rise-fall held forward). | A thrust that carries the body forward; a second press is a longer lunge. | A three-step string: a level arc, then up or down by the stick, then a finishing sweep. |
| Up | Overhead. | A corkscrew thrust straight up, tall and narrow (no lift: a lift on a move that repeats in the air is a climb). | A tall crescent overhead, tip at the apex. |
| Down (ground) | Low. | A sliding low stab. | A low sweep, tip far out. |
| Air | Rise / overhead / behind. | A whirl (hits on both sides), a rising thrust, a back-kick thrust. | A wide forward crescent, an overhead crescent, a back crescent. |
| Pogo (down-air) | Straight down slash. | A diagonal plunge that dives forward and down, and bounces. | A sweeping crescent beneath, wide, and bounces. |
| Smashes | Forward, up, down. | Forward: a charged lunge across the floor. Up: a pillar thrust. Down: a stab to both sides. | Forward: a big tipper arc (the kill). Up: a crescent column. Down: a two-sided sweep. |

The tip: in Stance III a move's farthest volume deals more and launches
harder than its root. A victim takes the first-authored volume that reaches it
(`StrikeRank`, as `authoring::tipper` builds one), so each Crescent strike
lists its tip first.

## Second pass: combos and identities

Jon (2026-11-27): *"I'm looking for things that give us multihit combos (might require
backend game or engine work) or distinctive feeling movesets for the character
attacks."*

A string can branch by the stick: a window with `press: Some(d)` names the move that a
press in that direction takes. A direction with no branch plays its own tilt.

### Stance II, Lunge: rushdown and drills

Identity: the needle. It closes ground, and once it touches a foe it keeps
touching it. Lunge hits come in drills (several autolinked pulses and one
release), and a confirmed hit routes into more.

| Verb | Move | What it is |
| --- | --- | --- |
| attack | `lunge_thrust` | Fast stepping thrust. On hit: the needle flurry. On whiff: the long lunge. |
| (string) | `lunge_flurry` | Rapid stabs, autolinked at the tip, looping while Attack is held (up to 0.6 s), ending in a push-out thrust. |
| (string) | `lunge_long` | The far lunge (as before). On hit it also opens the flurry. |
| attack_up | `lunge_corkscrew` | A rising drill: three autolinked pulses that carry the foe up, then a launch. On hit, cancel into jump: the juggle starter. |
| attack_down | `lunge_slide` | A sliding stab that pops the foe up. On hit: the corkscrew (up) or a jump. |
| attack_air | `lunge_whirl` | A spin of four autolinked pulses around the body; the last throws out. |
| attack_air_forward | `lunge_air_thrust` | A diving air thrust that carries forward. On hit it hops the body back up (bounce) and opens any air attack. |
| attack_air_back | `lunge_back_kick` | The air kill: a heavy back thrust with a sweet spot at the point. |
| attack_air_up | `lunge_corkscrew` | The same drill in the air (no lift: a lift on a move that repeats in the air is a climb). |
| attack_air_down | `lunge_plunge` | A diagonal plunge pogo. On hit it bounces and opens any air attack. |
| smash_forward | `lunge_smash_forward` | Needle rush: a charged drive that drags what it meets (autolink with carry) over four pulses and bursts at the end. |
| smash_up | `lunge_smash_up` | Pillar drill: pulses that pull the foe up the blade, then the launch. |
| smash_down | `lunge_smash_down` | Needle ring: alternating stabs to both sides, then both at once. |

Routes: thrust → flurry. Slide → corkscrew → jump → whirl → plunge →
(bounce) air thrust.

### Stance III, Crescent: spacing and a branching string

Identity: the swordsman's spacing. Most single hits are clean, and they hit
hardest at the tip. The string branches by the stick each step, and the
down-branch ends in the stance's one flurry. The air moves chain into
themselves on a hit.

| Verb | Move | What it is |
| --- | --- | --- |
| attack | `crescent_arc` | Step 1: a level arc, tip first. |
| (string 2) | `crescent_return` / `crescent_rise` / `crescent_dip` | Level, up or down by the stick. |
| (string 3) | `crescent_sweep` / `crescent_rise_finish` / `crescent_flurry` | Level: the big tipper sweep. Up: a launcher arc. Down: a multi-stab flurry that ends in a low finisher. |
| attack_up | `crescent_overhead` | A wide anti-air arc, front to back, with a tip at the apex. On hit, cancel into jump. |
| attack_down | `crescent_low` | A long, quick low poke. On hit, cancel into the string's first step. |
| attack_air | `crescent_air` | Two hits: a front arc and then a back arc (a spin). |
| attack_air_forward | `crescent_air_forward` | A fast forward crescent with low landing lag. On hit it cancels into itself (the chain). |
| attack_air_back | `crescent_air_back` | A back crescent, the stance's air kill, tip first. |
| attack_air_up | `crescent_air_up` | An overhead arc. |
| attack_air_down | `crescent_pogo` | A crescent beneath that bounces. The tip spikes. |
| smash_forward | `crescent_smash_forward` | The big tipper (as before, with more reach). |
| smash_up | `crescent_smash_up` | A column: small pulses pull the foe up the blade, and the tip launches. |
| smash_down | `crescent_smash_down` | Front, then back; the back is the stronger. |

**Numbers that work.** A pulse that holds a foe (`Autolink`) uses a pull of 7 and an
anchor at the middle of a small foe. A pull of 18 throws the foe past it. Keep the
`hitlag_scale` of these pulses at 0.2, or the striker stops on each one. Check each drill
against a low, flat foe in front of the robot.
