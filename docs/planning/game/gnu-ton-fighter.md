# GNU-ton as a fighter, and a boss that fights back (started 2026-10-11)

Jon, 2026-10-11: integrate GNU-ton as a Smash character; in his boss fight
he fights back on the shoulder platform like a Smash character; he needs a
full expressive moveset. "It lets us shift to the next big thing that
ambition really needs improvement on: combat feel. If we can prove combat
feels good in smash that is the big win, because that translates to good
single player combat. But it also blends this pattern style boss with a
fighting style boss."

This document is the state of that push and what comes next. The fight's
design is in `bosses.md`; what is not elegant in the fight is in
`gnu-ton-fight-debts.md`.

**Current priority (2026-12-07):** the [combat quality campaign](../demos/smash-combat-quality.md#62-gnu-ton-is-the-real-combat-customer)
makes this fight an early product customer, not a later transfer task.
The material below records earlier implementation and measurements; check
current source. Improve the playable GNU-ton kit and the actual CPU duel
together. The conductor retains encounter phase and giant choreography;
use shared fighter observations, decisions and body actions for the
scholar where they fit. Replace scripted combat choices that prevent a
good fight. Retain boss-specific health, legal actions and counterplay.
The portal recovery concept is protected; other fighter moves and visuals
are open to redesign under [current design constraints](../demos/moveset-reviews.md#1-current-design-constraints).
Do not infer that a playable Smash move must be available in every boss
phase. Show a real improved duel against Scout before closing this work.
Exercise the shared [attack coverage and spacing slice](../demos/smash-combat-quality.md#41-attack-coverage-and-engagement-spacing-fq1-priority)
on the actual shoulder platform: can he approach to useful range, hit
Scout at plausible distances and heights, and miss when Scout evades?
Use the same resolved geometry and range convention for his playable and
boss kit where applicable; keep phase-specific tuning explicit.

In a free Phase 2 shoulder duel, the encounter cursor keeps issuing orders
to the giant while the fighter brain controls the scholar. The conductor
can take control again for a scripted action. The sequence resumes from
its current step.

The independent cursor keeps the giant's orders active. The fighter view
includes the moving shoulder supports. At handoff, construct the brain
with its room's authored difficulty rung so that it retains the input
budget set during the approach. In the arena replay, Scout interrupted
the first neutral aerial. GNU-ton then used two rising quill strikes that
reached Scout in the next engagement. Longer exchanges, defense and the
scholar's recovery still need work.
[Arena and normal attack measurements](../../../dev/ambition_dev_measurements/summaries/smash-shoulder-combat-and-normals-2026-12-09.md)

After a Phase 2 handoff, the scholar keeps fighter control if either
fighter leaves the shoulders. A scripted launch or phase action can
still take control. Fighter control resumes after that action without
waiting for Scout to board again. The stomp boarding route remains open after use.
The exit points up and toward the center of its shoulder so that Scout
can move clear before falling. Check how long Scout can stay in reach
in the arena and whether he can follow the scholar's recovery.
Action at a Distance can select a landing column in the arena from
the current supports. On the Smash stage it also offers repositioning
when the caster is already above safe ground.
The first Phase 2 stomp now gives Scout a boarding route before the
detached fists attack. The scripted buck that follows damage belongs to
the mounted opening. After a scripted interruption, the scholar keeps his
opponent habits and input budget and starts a new perception history.
Portal placement and fighter perception both read the giant's carried
supports. The fighter can also see a landing surface directly below a
long fall, beyond its local view. In the 65 s arena replay, Scout boarded
at 16.05 s and the scholar used one portal cast during fighter control.
He landed two forward aerials and a low tilt before the phase changed.
The formation-gated Enrage trial gave no shared fighter time in that
phase.

**Fighter authority through the enrage (2026-12-09).** The trace showed
the cause: the gate `!scholar.enraged` blocked the shared fighter in the
whole phase, and the conductor's scripted launch then threw the scholar
across the hall (to x = 57 and x = 2759) before its portal recoveries.
Now the shared fighter controls the scholar from the first Phase 2
handoff to the end of the fight. The conductor takes him back only for
the clamp, the call, his arrival, eureka, the giant's buck and the
finale. Changes:

- The scholar's body takes a blow as a fighter while the shared fighter
  controls him (`BlowResponse::Staggers`: launch, hitstun, hitlag).
  Under the conductor he takes it standing, as before. Before this, each
  hit under fighter control dealt damage with no reaction, so the two
  fighters stood and traded blows.
- A fighter on the hall floor fights a foe on the floor near him. If the
  foe is not there for 1.2 s, the conductor's return pair takes him back
  to the giant. That pair stays open 4.5 s, so the player can follow.
  This return did not occur in the measured runs.
- GNU2's portal punch can come while the scholar fights.
- His fighter rung is authored (`gnu_ton_duel.fighter_level`, 7).
- The enrage holds 40% of his health (it was 28%). Phase 1 keeps its
  third.

Seed 0 of the 90 s aggressor replay: Scout boards at 16.0 s, the shared
fighter controls the scholar for 7.1 s of Phase 2 and the whole enrage
(12.9 s), and the boss falls at 39.6 s. Scout takes 11 hits.

**Phase 1 pursuit (2026-12-09, second pass).** Every return pair to the
giant now stays open 4.5 s, in Phase 1 too, so the player can follow him
up. The buck failure with long pairs had two causes, and neither was a
crossing of his own pair:

- The buck volume sat over the reared back, and a rising shoulder does
  not carry its rider up. The volume now reaches from the back at rest up
  past the reared back. It stays in the world while he flies
  (`riding_hitbox` v3, `follows_owner: false`): the buck is the giant's
  strike, not his.
- The walking-entry exit hung inside head height over the shoulder, so a
  standing body straddled it. It now hangs clear of a standing head.

The arena player now also takes a sideways punch pair up to the giant.
In 90 s replays 5 of 6 seeds finish (32–78 s); the sixth boards again
and stops one hit short of Phase 2. The stranded return has an app test:
he returns, the pair stays open, and the player follows.

Open:
- The scholar does not threaten Scout much, and nobody has played it.
- A fighter that jumps into an open return exit on the shoulder goes
  back to the floor. That is ordinary portal behavior; watch for it in
  play.
[Phase 1 pursuit and Flywheel measurements](../../../dev/ambition_dev_measurements/summaries/gnu-ton-phase1-pursuit-and-flywheel-2026-12-09.md)
[Arena and strike-track measurements](../../../dev/ambition_dev_measurements/summaries/smash-sustained-duel-and-strike-tracks-2026-12-09.md)
[Persistent portal and arena measurements](../../../dev/ambition_dev_measurements/summaries/smash-persistent-portals-and-scout-aerials-2026-12-09.md)

## One man, three sheets, one table

- **The drawing.** One SVG rig (the renderer's `gnu_ton_scholar_villain`:
  the "D2" scholar, 19 bones). Three targets publish rows from it:
  - `gnu_ton_scholar_villain`: his ten boss rows (no reader in the game).
  - `gnu_ton_scholar_fighter`: 94 fighter rows. The sheet of the roster
    fighter `npc_gnu_ton`.
  - `gnu_ton_scholar_boss`: the ten boss rows, then the rows of the duel.
    The sheet the boss body wears (`boss_art_keys.ron`, `gnu_ton_rider`).
- **The table.** `game/ambition_content/assets/data/movesets/gnu_ton.ron`:
  28 moves (a jab string of three, three tilts, three smashes, five aerials,
  dash attack, taunt, five specials, the grab kit). The roster fighter plays
  it. The boss keeps the nine scripted attacks. During fighter control
  he can use the normal attack bindings, their unbound follow-ups, the
  book smash, and Action at a Distance. The source `MoveSpec` supplies
  timing and cancel windows for those moves. The encounter sets hearts,
  fixed launch and reach for his larger body.

## The fighter (`npc_gnu_ton`)

A light, fast fencer with two tools. The quill is long and thin: reach and
speed, little hurt, no finish. The book is short and slow: the finish. His
specials are his laws: Opticks (a flash, the same launch at each percent), a
fluxion (he goes forward through you), levity (a save), the Third Law (a
counter whose reaction is a strike), universal gravitation (down, in the
air).

First cut. The table was derived from the patent clerk's for its format, and
each move's times, hurt, launch and reach were set for this body. No number
was tuned by a hand on a pad; what the match does with them is measured
below ("In the match, against his template").

**His smash attacks are the giant's** (Jon, 2026-10-11: "bayonetta style
smash attack where the gnu hand pops out and punches out of a portal ... in
the smash game that is, obviously he doesn't get those in the ambition
game"). He opens the line of a portal (before him, on the floor, over the
ground) and the fist of his giant comes out of it and goes back.

- The art is a sheet of his own, `gnu_ton_vfx` (the renderer's
  `targets/props/gnu_ton_vfx.py`): rows `gnu_fist_forward`, `gnu_fist_up`,
  `gnu_fist_down`. The fist is the boss fight's (`giant_art.fist`), so the
  two games show one giant.
- **The sheet has no portal in it.** It has the fore arm and the fist, cut
  where the line is. The engine draws the line: `bosses/gnu_ton/
  fist_lines.rs` puts a `PortalLightLine` (the portal presentation's look
  line, as at the giant's shoulders in the boss fight) where the arm is cut,
  for as long as the row plays. (The first cut of the sheet had a line
  painted in it. Jon: "we should not be authoring 3d black holes for
  portals. Use the portal presentation tool even though these are fake
  portals.")
- The move's `Vfx` event starts the row after the charge hold, so the fist
  is fully out when the move goes live. The hit volume is the fist's (the
  forward smash reaches 134 from him; his book reached 72).
- In the boss fight the same move is a blow of his book: `duel_spec`
  drops the event and puts the volume back at the book's reach.
- The fist is a picture and a box. It is not a body: nothing can strike it
  or stand on it.

**His weight.** `data/fighters/npc_gnu_ton.ron`: 0.86, a light fighter. His
table's damage is percent already, so the facet names no move.

## Three phases (Jon, 2026-12-09)

The encounter is three phases, each adding a source of pressure:

- **Phase 1, boarding** (42 → 30 hp). GNU1 punches and kicks through pairs. Every
   pair stands fully open at least 3 s (`blows::OPEN_AT_LEAST`; the fist
   holds harmless in the far line after its hit), so the player sees it,
   reads it, and can go up through it to the giant's back. On the back the
   scholar duels briefly; the third blow and GNU1 bucks the player off. His
   return pairs stay open 4.5 s for pursuit.
- **The turn** (`ch::arms::TURN`, 4.2 s, the encounter's
   `transition_seconds`): an apple rain while the view widens to the whole
   giant, then the clamp. Two side lines open, the arms go in, each fist
   punches out of its side line (a live hit), and the lines snap shut on the
   wrists with a flash at each seam, a heavy blow and the giant's flinch.
- **Phase 2, the platform fight** (30 → 13 hp, the longest). The shared fighter owns
   the scholar; GNU1 never bucks; its loose fists keep their moves around
   the fight. The view frames the giant and the room its fists rest in
   (`frame_exhibition`, `FrameAlongside::region`), so it stays wide.
- **GNU2's entrance**: called in the beat before the enrage. The view goes
   to the west wall while its steps sound nearer behind it (1.7 s), then the
   pair opens and it walks through.
- **Phase 3, the enrage** (13 → 0 hp): the scholar fight, GNU1's fists, and GNU2's
   portal punches (same 3 s rule, `blows::strike_for_open`).

## The boss fights back

With the giant's arms on it (phase 1) and the player on its back, or over it
in a jump, the back is a platform and he is a fighter on it. His conductor
(the module) says where he is and what he does; a native system
(`bosses/gnu_ton/duel.rs`) plays the move on his body. The giant does not
punch then: he is the fight.

- **He goes to the player.** Out of his reach he walks; from far he runs,
  and he strikes out of the run (his dash attack, with a slide to the
  player).
- **He chooses a move that can reach the player.** He scores the same strike
  bounds his body uses. He checks how long the move will commit him and
  whether the player's damage protection will expire before contact. The
  shoulder repertoire uses the first jab. The playable fighter can continue
  into the jab string on hit.
- **He rolls through the player** (each fifth choice at his elbow), with his
  book up in the middle of the roll, and strikes from the other side. With
  no room behind the player he rolls away.
- **His book is up between his moves** (`ambition.boss.guard`; the row
  `shield_hold`). A blow on it is a clang and no health. For each move the
  choreography says how long he is open: the move, and a time after it
  (`DUEL_MOVES`). So the way to hurt him is the way to hurt a fighter: make
  him miss, and strike before the book comes up.
- **He reads the player's blow.** After the reaction time, he can guard a
  strike whose active volume can meet him in the player's committed facing
  frame. He can strike during a nearby swing that faces away or during the
  recovery of a swing he guarded.
- **A blow launches him**: away from the blow, in an arc, with no guard and
  no move until he has his feet again. The launch grows with each blow since
  the giant last threw (300, 450, 600 px/s), with the hearts of the blow, and
  with the part of his health he lost. The first blow moves him a step, the
  third throws him off the back.
- **Thrown off the back, he comes back**: he rises to its nearer end (the
  row `special_up`). A blow on the way launches him again.
- The third blow: the giant throws the player, as before.
- With the player gone from the back for 1.1 s, or when the arms go into
  their lines, he hops to his saddle.

The conductor calculates the scholar's launch from the damage, strike
side, gravity, back platform, and hall floor. It also sets the roll cadence.
Shared fighter launch and landing reactions remain an open item in the
debts document.

To photograph a blow with no player that swings: `capture_scene
--boss-blow TICK[xHEARTS]`.

## Combat feel: what was measured

**A move must hit when its picture hits.** A row is slaved to its move
(frame = progress x frames). `scripts/measure/measure_move_art_sync.py` compares the
live part of each move with the part of its row where the limb is out.

- First measure: 10 of his 18 strikes were live BEFORE the picture's limb
  was out (the jab: live at 0.05 to 0.10 s, the quill out at 0.11 to 0.19).
- Cause 1: each attack clip of the rig had ONE rhythm (anticipation at 24%,
  contact at 48%, follow-through at 72%). A contact at the middle of a clip
  can not be a fast jab. Now each clip has its own (`BEATS` in the pose
  library): a jab's contact is at 26%, a smash's anticipation is 36% long
  and its contact is a snap.
- Cause 2: the table's windows were the clerk's, scaled. Seven moves had
  their live window moved to the picture's.
- Now: 4 of 18 under half (`smash_down`, `air_back`, `levity`,
  `air_neutral`). For `air_back` and `smash_down` the measure reads the
  wrong side (it measures reach against the first frame, any way); those
  need a look, not a number.

**A take of each verb** (`moveset_takes`, the sandbag at 40 px, 0 %; ticks
of 1/60 s; measured 2026-10-11 after the changes above):

| Verb | Live at | Result |
|---|---|---|
| jab | 4 | a string of three (`jab`, `jab_2`, `jab_3`) that cancels on hit; the second starts in the hitstun of the first |
| tilts (forward, up, down) | 5, 4, 3 | each hits |
| smashes | 44 to 46 | includes the take's charge hold |
| aerials | 4 to 7 | each hits but the forward air |
| specials | 6 to 14 | each hits |

The forward air does not hit in the take: the fighter is OVER the sandbag
then (0.2 px to the side), and the box starts 10 px before him. That is the
take's staging. A fighter who jumps at a standing one is hit.

**In the match, against his template** (2026-10-13). The real Smash match,
each move pressed beside the passive training sandbag (48 px tall, the
robot's height) at 0 %, recorded by
`moveset_takes --characters npc_gnu_ton,special_patent_clerk,npc_alice
--spacing 40`. Ticks of 1/60 s. *Start*: from the move's first frame to its
first live box (a smash's charge hold taken out). *Total*: the frames the
move played. *Adv*: on hit, the sandbag's hitstun (read on the first tick
after its hitlag) less the ticks the attacker still plays after the
contact; hitlag freezes both, so it cancels.

| Move | GNU-ton start / total / adv | Clerk (his template) | Alice |
|---|---|---|---|
| jab | 4 / 8 / +2 (the string goes on) | 4 / 22 / −12 | 3 / 14 / −6 |
| forward tilt | 5 / 19 / −7 | 7 / 26 / −10 | 4 / 19 / −7 |
| up tilt | 4 / 16 / missed (see below) | 6 / 23 / −9 | 4 / 19 / −7 |
| down tilt | 3 / 15 / −6 | 5 / 22 / −10 | 4 / 17 / −8 |
| smashes (f, u, d) | 19, 17, 15 / 73, 69, 70 / −4, −1, −6 | 23, 21, 19 / 79, 76, 78 / −9, −7, −11 | (no charge) |
| aerials (n, f, b, u, d) | 4, 7, 6, 4, 6 / 17–26 / −3 to −6 | 5, 7, 8, 6, 9 / 24–32 / −8 to −12 | 3–6 / 19–23 / −3 to −6 |
| neutral, side special | 10, 14 / 32, 32 / −12, −7 | 13, 12 / 40, 40 / −16, −17 | 10, 7 / 40, 35 / −18, −17 |
| counter (Third Law) | 10 / 36 / −17 | 12 / 39 / −18 | — |

What it says:

- **He is the light, fast fencer the design asks for.** His moves start 0
  to 4 ticks before the clerk's (the side special, the fluxion, is the one
  that starts later: 14 to 12) and end 3 to 8 ticks sooner (the jab 14,
  because it goes on into the next jab). Beside Alice, the other quick kit,
  he is within a tick of her on the ground; in the air his forward air (7)
  is 3 ticks slower than hers and the others are within 1.
- **His jab string is a string.** The jab is +2 on hit, and the next jab
  starts in the hitstun of the one before.
- **His smashes are his finish.** After the charge they start in 15 to 19
  ticks and launch 178 to 223 px/s at 0 % (the clerk's: 185 to 208).
- **His up tilt could not hit a short foe who stood beside him.** Its box
  hung 0.5 px over the sandbag's head at 34, 20 and 5 px, so against the
  robot it was a move that never hit. Its box now comes down to that head
  (`each_ground_strike_of_gnu_ton_hits_a_short_foe_beside_him`, the
  clerk's up tilt as the control). The boss's flourish on the giant's back
  is the same move.
- **At 0 % a light hit is minus on hit for each fighter**, because the
  hitstun of a light hit at 0 % is 2 to 8 ticks. That is the engine's
  hitstun law at low percent, not a number of his table.

What a measure cannot say: whether it feels good. That needs a hand on a
pad and a window (Next, 1).

**What the engine has for feel** (it is a real model, not a gap): hitlag
from damage (`hit_response.rs`, 0.070 s at 11 damage, 0.5x to 1.5x), a
whole-match freeze, hitstun from launch, the launch law with growth, rage
and stale moves, DI / SDI / ASDI, screen shake by launch, a launch trail, a
finish zoom, an impact flash, slash arcs, hit and swing sounds.

**What it does not have** (found on the way; each is a feel lever):

- No per-move hitlag or shake multiplier: a heavy and a light hit differ
  only by their damage (`smash-parity-inventory.md`, row S0.3).
- **His strikes draw his own stroke** (done 2026-10-12): the sheet
  `gnu_ton_slash`, a stroke of ink as a pen makes it (`attack_vfx` of
  `npc_gnu_ton`; the second character with a sheet of his own, after the
  robot). Before it each strike drew the red stand-in of a character with no
  art. The game stretches the sheet onto the hit volume, so a narrow volume
  (the up tilt) has a narrow stroke. The boss body wears no catalog
  character; it says whose art draws its strikes (`StrikesAs`). The smashes
  draw no stroke: the fist is their picture. No apple and no page yet.
- The sheet publishes no hit polygons for him, so his reach is the table's
  box and not the quill in the picture.
- **An effect's frame is stretched and fades.** `draw_effect_clip` draws
  each frame into one square, so a frame the sheet trimmed to another shape
  is stretched (each effect sheet is trimmed). And `update_effects` fades
  each effect from its first instant (`alpha = 1 - t`), so the fist is at
  about 0.6 when it lands. For the fist the sheet is published with whole
  frames (`whole_frames` of the publisher) and declares that its frames own
  the fade (`FxSheet::fade`). Each other effect is as it was: a change of
  those needs a look at each. Debt 14 of `gnu-ton-fight-debts.md`.
- Rows that no state of the Smash game asks for: `hit_heavy`, `launch`,
  `turnaround`, `walk_stop`, `land`. (The boss fight draws `launch`, `fall`
  and `land` itself.) A held guard draws `idle` (the sheet has no `block`
  row by that name).

## Next

1. **Play it.** Nothing here was seen in a window on a GPU. The numbers of
   the fight on the back (`choreography.rs`, `arms`: speeds, the launch, the
   roll, how long he is open) are a first cut for a hand to tune.
2. **More answers to the player**: he guards a blow he reads and punishes a
   blow that is over. Not built: a roll on a tell, a guard that BREAKS, a
   grab for a player who holds his own guard.
3. **A fighter's body under the boss's encounter**: the engine's launch (the
   blow's own vector, DI, a tech), in place of the conductor's path.
4. His aerials and his specials in the fight on the back (he has no jump
   there).
5. **Hit polygons from the rig** for the quill (the stroke is then the
   shape of the strike, not of a box), and an effect of his book (a page).
   The fist has its own sound to get: it plays the giant's stomp.
6. **The fist as a thing of the fight**: a charged smash that makes the fist
   larger; a fist that a strong hit can clang with.
7. **The hall**: a row in the hall of characters and a hall dialogue.
