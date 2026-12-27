# Enemy patterns: notice, space, telegraph, attack

Jon, 2026-10-30:

> "I want to really focus on building characters that notice, space, telegraph, attack similar to hollow knight enemies. This likely requires custom posing and custom art / expression animations for some of them. And we could introduce more variants, for instance, maybe the risen conscript had a variant where they are missing legs and crawl on the ground with their arms. Maybe we have a few facists with swords or clubs. We could improve the shielded shock trooper quite a bit with improved art and posing."

Primeval trail first, Castle Godwin second.

## The cycle

Each enemy reads in this order:

1. **Idle or patrol.**
2. **Notice:** a held beat with a startle pose.
3. **Space:** it keeps its own range.
4. **Telegraph:** a held windup pose, distinct from idle and walk.
5. **Attack.**
6. **Recover:** a window in which it can be punished.

Two enemies differ in their pattern, not only in their numbers.

## What the engine gives a character

| Want | Where | Field |
|---|---|---|
| notice beat | `MeleeTactics::notice_s` (brute, flyer, skirmisher) | stands, facing its foe, for that long on first sight; again after losing it |
| spacing | `MeleeTactics::footsies` | holds `hold_px` out, sways, commits after `wait_s` |
| pack spacing | `MeleeTactics::waits_its_turn`, `lurk_px` | hangs back behind an ally; waits beside a foe above it |
| hit and run | `BrainProfile::retreat_after_swing_s`, `MeleeTactics::flinch_back_s` | backs off after a swing / when hit |
| pacing | `BrainProfile::attack_cooldown_s` | the gap between swings |
| telegraph length | a move's `Startup` window or an action set's `windup_s` | the time the windup row plays |
| charge | a `Set` impulse with a `HoldVelocity` event, or `Lunge(rush_px)` | warning, then forward movement while the strike is live. The controller counts that movement in the reach. |
| pounce | `Lunge(rush_px, leap_speed)` | the charge leaves the ground: an arc under its gravity |
| attack by distance | a running attack (`attack_dash` in the character's moveset file) | a body in a run reads its running attack's reach and presses it (`BrainSnapshot::running`); standing, its standing attack |
| ranged tell | `BrainProfile::ranged_volley` (skirmisher) | `windup_s` of warning before it fires |
| eyes | `BrainProfile::watches` (`watching_guard`) | notices only what is ahead and in plain sight, not all that is near |
| dive tell | `MeleeTactics::dive_tell_s` (flyer) | lined up over its foe, it hangs that long before it dives |
| drop from a ceiling | `ReleaseGrip` move event (adhesive crawler) | ends the grip at the authored time. Gravity moves the body. |
| counter, fade | `MeleeTactics::counter`, `fades` | the shock warden's answer, the spectral wolf |

## What the sound gives a character

The catalog row's `cues` (`CharacterCues`, `sfx_registry` ids), so a telegraph is heard as well as seen:

- **`notice`:** plays as its notice beat begins.
- **`tell`:** plays as each strike's windup begins, and as a windup its brain times begins (a volley's, the hang before a dive).
- **`swing`:** plays as each strike comes out, in place of the engine's whoosh (`player.slash`).
- **`hit`:** plays when a strike lands, in place of the victim's hurt sound.

The strike sounds are folded onto its moves when its kit is prepared (`moveset_prefabs::voice_moveset`), its moveset file's moves too. A move keeps a sound it authored. The beats are played by `body::play_beat_cues`, off the brain's beat edges (`Brain::beat`).

The primeval trail and Castle Godwin rows state their cues (2026-10-30, the `enemy.<creature>.notice|tell|swing|hit` recipes). `scripts/measure/enemy_cue_reels.py` plays each row's cues in their timing, to judge by ear. Brutes, flyers, skirmishers and fighter engagement can emit notice beats. ENEMY-NOTICE (done 2026-11-18) gave the crew and the dojo theirs; a profile with no notice art or cue fights on first sight.

## What the art gives a character

Row names are the contract. A sheet without a row draws as before (`PinnedRow`).

- **`notice`:** pinned while the brain is noticing. A startle: head up and turned to the player, crest or frill raised.
- **`windup`:** pinned over a melee swing's startup, a skirmisher's volley windup, and a flyer's tell before its dive. A held pose is suitable for a variable-length tell. A row that matches the authored startup time can show the weapon rise and start to fall, as the Barrow Wight does.
- **`attack_side`:** the strike. It is played by the move's progress over the whole move, so the frames after the windup land on the strike and the recovery. A row alias (`ROW_ALIASES`) can name another clip, e.g. the raptor's `attack_side` is its `pounce`.

The pin system is `ambition_combat::telegraph_rows::pin_telegraph_rows` (`crates/ambition_combat/src/telegraph_rows.rs`). It runs after the fade rows, and leaves another writer's pin alone.

## The primeval trail (done 2026-10-30)

| creature | pattern |
|---|---|
| compsognathus | a darting pack: notices, takes turns, bites, skips back out |
| raptor | notices; backs well off after each strike; comes in at a run and pounces from ~200 px (its running attack); caught up close, it bites |
| emu | kick and run |
| ostrich, ostrich hen | strut just out of reach, then the kick, then away |
| cassowary | waits, waits, kicks hard |
| shoebill | the long stare (holds far off), then the lunge |
| pachycephalosaurus | scrapes a foot, charges about 210 px with its dome down, then stops to recover |
| triceratops | lowers its horns and paws the ground, charges about 250 px, then stops for about a second |
| dilophosaurus | coils before it spits, bites at close range, and steps back when Scout is inside its jaw reach |
| parrot, owl, swallows, vulture | hang over the player (0.25-0.6 s) before each dive, pitched nose-down, wings flared (their windup rows) |
| kiwi, chickens, penguins | skittish, or taking turns |

Tests: `game/ambition_app/tests/an_enemy_notices_then_telegraphs.rs`.

### Live review of the first two hunters

On Primeval Ridge, a CompSci-gnathus used to hit Scout with its body at
tick 150. Its bite at tick 161 could not do damage. It now stops for the
tell and deals damage only when its jaw closes. Standing Scout took
2 damage at tick 165 on Hard. The bite also hit in the other facing in
the hub. From `597,457@40` on the Ridge, Scout stepped out at ticks
156–165, stepped in at 168–171, and pressed attack at 173. The blade
hit at tick 175 during recovery. Scout kept full health.

The Raptor's standing bite uses its jaw. Its pounce stays low enough for
the claws to reach a standing target. Two adjacent strike regions follow
the low launch and the raised claws. They share one hit. The old pounce
damaged Scout through body contact before its claws could reach.
In the hub, the revised pounce took 4 HP from Scout in each facing on Hard.
On the Ridge, the raptor landed both a standing bite and a pounce. From
`2240,437.1@40`, Scout stepped back from the bite, returned, and landed a
blade strike at tick 126 at full health. In the flat review room, Scout
waited until both claw regions cleared before stepping in. The return
strike hit at tick 141 at full health. On the Ridge, the emu can still
reach Scout before the raptor does.

After a retreat, the raptor used to start a standing bite 166 px from
Scout. The controller was using running reach while it was moving away.
It now uses standing reach until it runs toward its target. In the same
take, the raptor turned and closed before it started the next pounce.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  primeval_ridge player target/raptor-pounce.png 864x486 \
  --renderer orthographic --player-at 2119,436.1@40 \
  --at-tick 94 --frames 22 --stride 3 --art-snapshot
```

### Ground birds

The Emu used to damage Scout on the first tick of its tell. The kick
then ran while Scout could not take damage. The Emu now plants its
support foot and hits with its raised foot. In The Run and on the Ridge,
the kick took 2 HP in opposite facings on Hard. From `558,428@40` in
The Run, Scout held left at ticks 96–104, held right at 115–119, and
pressed attack at 121. Scout hit during recovery at tick 123 and kept
60 HP.

The two ostriches share the same kick. They take longer to commit than
the Emu and do 4 damage on Hard. The Cassowary waits and delivers a
6-damage kick. The Kiwi's beak, the Shoebill's bill, and the three
kicks each have a strike region over the native contact pose. The
Kiwi's first peck replaced the contact hit on the Trailhead. The Shoebill
landed its bill strike on the flat review floor.

The Chicken and Hen lift their heads, plant their feet and peck down.
The beak dealt 2 damage on Hard in Refinery and Trailhead. The Penguin
raises and swings a flipper. In the Rookery, the flipper hit for 2 damage
from both directions. Other Penguins can reach Scout during a retreat.

### Aerial approach

The Treetops Vulture used to spend the rest of its dive above the
walkway while Scout stood below it. It now asks for the usual one-way
drop during a steep dive. It finishes the approach on the side from
which it started its strike. The bill is dangerous until the contact
pose ends. A stalled dive ends in recovery. The brain tests cover both
transitions.

On the Treetops walkway, the bill hit stationary Scout at tick 183 for
4 HP on Hard. Scout stepped left during the windup in the second take,
came back after the bill had closed, and hit the Vulture at tick 205
with 60 HP. The dive below the walkway also reached Scout. The game
ignored that hit during the protection from a separate enemy's strike.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  primeval_treetops player target/vulture-counter.png 864x486 \
  --renderer plane --player-at 2355.9,281.1@40 --at-tick 151 --frames 27 --stride 3 \
  --player-holds left@165 --player-holds none@185 --player-holds right@188 --player-holds none@202 \
  --player-holds attack@203 --player-holds none@204
```

The Treetops parrot strikes with its beak. The Canopy owl lands talons
first. On Hard, the first strike did 2 HP for the parrot and 4 HP for
the owl. Scout stepped out of each dive and returned a blade hit at
full health at ticks 162 and 240, respectively.

The swallows share a short peck. The European swallow used to pass the
center of Scout's body just before the attack and fly to the side its
beak faced away from. Its approach now uses the facing of the strike.
Both swallows landed their first peck in each direction on the flat
review floor. `a_diving_bird_aims_into_its_turn_band_with_its_committed_facing`
checks the approach.
The app tests passed the Rookery pickup and drop, the paired carry on
The Run, and the paired pickup and drop after a rollback at `c59316a162`.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  primeval_treetops player target/parrot-counter.png 864x486 \
  --renderer plane --player-at 664.94946,385.81702@40 --at-tick 103 --frames 27 --stride 3 \
  --player-holds left@119 --player-holds none@136 --player-holds right@141 --player-holds none@159 \
  --player-holds attack@160 --player-holds none@161
```

### Heavy charges

On The Run the Pachycephalosaurus plants for its tell, runs low, and
strikes with the dome. The dome hit stationary Scout at tick 118 for
6 HP on Hard. The charge also hit in the opposite direction on the
flat review floor. In the room take below, Scout jumped the charge
and struck from behind at tick 163 with 60 HP.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  primeval_run player target/pachy-counter.png 864x486 \
  --renderer plane --player-at 1252,436@40 --at-tick 91 --frames 29 --stride 3 \
  --player-holds jump@103 --player-holds none@128 --player-holds left@151 --player-holds none@159 \
  --player-holds attack@161 --player-holds none@162
```

In the Tar Pits, the Triceratops lowers its horns and gallops. Its horn
strike did 8 HP on Hard in each direction. It backs out when Scout is
inside its turning space. On the flat review floor, the next charge
turned toward Scout and landed. It stops at the Tar Pits ledge, and the
horns did no damage to Scout on the lower floor. In the take below,
Scout jumped the charge and struck at tick 175 with 60 HP.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  primeval_tar_pits player target/trice-counter.png 864x486 \
  --renderer plane --player-at 1924,542@40 --at-tick 104 --frames 35 --stride 3 \
  --player-holds jump@116 --player-holds none@144 --player-holds right@150 --player-holds none@172 \
  --player-holds attack@173 --player-holds none@174
```

### Dilophosaurus

The spit now leaves the mouth as the jaws open. The first shot in
each direction hit stationary Scout for 2 HP on Hard in the Tar Pits.
It also hit Scout on the upper walkway in The Run. At close
range, the dinosaur bites instead. On the flat review floor Scout
started inside its reach. It stepped back and landed its first bite at
tick 97. In the first test of the authored bite, it missed its first
five attempts from that position.
The controller waits for the bite and its recovery before it starts a
spit warning. `a_skirmisher_makes_space_and_finishes_a_melee_move_before_aiming`
checks this sequence.

In the Tar Pits, Scout jumped over the spit, closed the gap, and
interrupted the next bite at tick 162 with 60 HP. In a close start,
Scout stepped out of the bite and returned a hit at tick 89 with 60 HP.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  primeval_tar_pits player target/dilo-spit-counter.png 864x486 \
  --renderer plane --player-at 459.3976,554@40 --at-tick 89 --frames 29 --stride 3 \
  --player-holds jump@119 --player-holds none@146 --player-holds left@148 --player-holds none@157 \
  --player-holds attack@160 --player-holds none@161
```

## Castle Godwin (done 2026-10-30)

- **New characters:**
  - the crawling conscript (legless, drags itself on its arms; lurks, then a long-telegraphed lunge-grab);
  - the fascist swordsman (a quick sabre thrust from range);
  - the fascist clubman (club high for a long time, then a slam he is winded after).
- **Shock warden:** redrawn, with a planted guard.
- **Notice and attack warnings:** the base conscript, the enforcer, the warden, the attack hound, the failed prototype and the searchlight crawler use them too.
- **The attack hound** bites standing; coming in at a run it lunges (a crouch, then a low 180 px spring; `movesets/evil_attack_hound.ron`).

Tests: `castle_godwin_variants` (removed in the 2026-12-04 test rationalization, `docs/planning/test-suite-rationalization.md`).

### Conscripts

Plan: [the Risen Conscript digs himself out again](conscripts-dig-out.md).

In the Gatehouse baseline, the Risen Conscript hurt Scout on contact at
tick 117. The game then ignored its grab at tick 132. The Conscript now
plants for the warning, takes one step into the grab, and lowers its arms
in recovery. Its reaching hands hit at tick 118 for 2 HP on Hard. It
also landed a grab in the opposite direction on the flat review floor.
Scout stepped away in the Gatehouse and hit during recovery at tick 150
with 60 HP.

The Crawling Conscript reaches along the floor and lies flat
afterward. It backed out from a close start on the flat review floor
and hit at tick 150. It landed on the opposite side in a second take.
Scout jumped over the grab and returned a hit at tick 190 with 60 HP.
In the Catacombs, the Failed Prototype hit Scout before the crawler's
hands reached him. Scout was still protected from that hit when the
grab reached him at tick 294.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  castle_godwin_gatehouse player target/risen-counter.png 864x486 \
  --renderer plane --player-at 307.2917,662.5@40 --at-tick 94 --frames 25 --stride 3 \
  --player-holds left@109 --player-holds none@124 --player-holds right@129 --player-holds none@146 \
  --player-holds attack@148 --player-holds none@149
```

### Attack Hound

In the Gatehouse baseline, the Hound hurt Scout on contact before it
could finish its standing bite. Its jaws now deal damage at the snap.
The Gatehouse snap hit at tick 185 for 2 HP on Hard. The same snap
landed in the other direction on the review floor. Scout stepped away
and hit back in the Gatehouse at tick 208 with 60 HP.

The running lunge uses the raised jaws on launch and the lowered jaws
on landing. It crouches for the spring and draws its head back for the
standing snap. The lunge did 4 HP on Hard in each direction. On the flat
review floor Scout jumped it and hit during recovery at tick 152 with
60 HP.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  castle_godwin_gatehouse player target/hound-counter.png 864x486 \
  --renderer plane --player-at 881,671@40 --at-tick 160 --frames 22 --stride 3 \
  --player-holds left@174 --player-holds none@187 --player-holds right@193 --player-holds none@205 \
  --player-holds attack@206 --player-holds none@207
```

### Failed Prototype

The standing attack brings one claw down. The running attack rears,
then lunges with both claws. An early test of the running strike passed
over standing Scout at close range. The lower leap landed for 4 HP on
Hard in both directions in the Catacombs. The single-claw attack
landed from both sides on the review floor. Scout stepped away from it
and hit back at tick 137 with 60 HP. In the Catacombs, Scout ran out of
the lunge's path, returned, and hit during recovery at tick 152 with
60 HP.

The Hound and Prototype use the preparation in each attack clip. The
app tests check that both running attacks cover ground after the warning.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  evil_catacombs player target/prototype-counter.png 864x486 \
  --renderer plane --player-at 1081,482.25@40 --at-tick 95 --frames 24 --stride 3 \
  --player-holds left@100 --player-holds none@137 --player-holds right@139 --player-holds none@149 \
  --player-holds attack@150 --player-holds none@151
```

### Enforcer

The Barracks Enforcer used to hurt Scout on body contact before its
strike could land. Its overhand hits with the fist after a short step.
The running front kick raises the knee and commits from farther away.
The boot landed in both directions for 4 HP on Hard. Scout stepped
out of the overhand and hit back at tick 91 with 60 HP. On the review
floor Scout stepped out of the kick and hit back at tick 285 with 60 HP.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  castle_godwin_barracks player target/enforcer-overhand-counter.png 864x486 \
  --renderer plane --player-at 483.08337,663.6@40 --at-tick 40 --frames 24 --stride 3 \
  --player-holds left@49 --player-holds none@64 --player-holds right@76 \
  --player-holds attack@89 --player-holds none@90
```

### Shock Warden

In the baseline, the Warden hurt Scout on body contact. The baton
now sweeps down into Scout's reach as the Warden steps forward.
The Warden takes a short step back when Scout is too close to swing.
The sweep landed in both directions for 4 HP on Hard. The Warden
keeps the shield low through recovery. Scout stepped away from
the sweep and hit the Warden at tick 149 with 60 HP in the Barracks.
The shield still stops a frontal strike before the baton comes up.
After a deflection, the shield moves forward before its face can
deal damage.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  castle_godwin_barracks player target/warden-step-punish.png 864x486 \
  --renderer plane --player-at 1551,667@40 --at-tick 75 --frames 28 --stride 3 \
  --player-holds right@103 --player-holds none@119 --player-holds left@129 \
  --player-holds attack@147 --player-holds none@148
```

### Swordsman and Clubman

The Swordsman draws back the sabre, then thrusts low along a narrow
lane. The Barracks thrust landed in both directions for 2 HP on Hard.
Scout stepped out of the lane and hit back at ticks 124 and 208 in
separate takes, each with 60 HP.

The Clubman holds the club overhead before the drop. The strike
follows the head through its descent and ends while the Clubman is
still bent over the club. It landed for 4 HP on Hard in the Barracks
and in the opposite direction on Searchlight Ridge. Scout stepped
out of the drop and hit during recovery at tick 117 on the Ridge
with 60 HP.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  castle_godwin_barracks player target/sword-counter.png 864x486 \
  --renderer plane --player-at 1839,551.6@40 --at-tick 71 --frames 25 --stride 3 \
  --player-holds right@84 --player-holds none@91 --player-holds left@107 \
  --player-holds attack@122 --player-holds none@123
```

### Searchlight Crawler

The Gatehouse crawler used to hurt Scout on contact before its
strike arrived. It now draws back its front claws as the lamp turns
red. The claws thrust forward, then plant again. The strike landed
for 2 HP on Hard in both directions in the Gatehouse and on the
Tower platform. Scout stepped out of the strike and hit back at
tick 125 with 60 HP in the Gatehouse. The renderer tests cover its
gait on floors, ramps, walls, and ceilings.

The crawler now uses its attachment frame to aim and pursue while it clings.
In the paired wall fixtures, Scout stood below the crawler and 5 px toward
the room. Both crawlers faced down and hit for 2 HP at tick 91 on Hard while
still attached. The Gatehouse floor check hit for 2 HP at tick 104.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  castle_godwin_gatehouse player target/searchlight-counter.png 864x486 \
  --renderer plane --player-at 1519,681@40 --at-tick 65 --frames 25 --stride 3 \
  --player-holds right@77 --player-holds none@85 --player-holds left@107 \
  --player-holds attack@123 --player-holds none@124
```

### Spectral Wolf

The wolf used to hurt Scout on touch during the warning. That hit
gave Scout immunity before the bite arrived. The wolf now plants its
paws as it becomes solid, springs with its jaws forward, and stays
visible through the landing. The lunges hit for 2 HP on Hard at tick
78 in the Gate Forest and tick 72 in the Founders' Crypt. Scout stepped
out and struck the wolf during its recovery at tick 102 with 60 HP in
the Crypt.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  evil_founders_crypt player target/spectral-wolf-counter.png 864x486 \
  --renderer plane --player-at 884.9424,484@40 --at-tick 42 --frames 26 --stride 3 \
  --player-holds right@57 --player-holds none@69 --player-holds left@82 \
  --player-holds attack@100 --player-holds none@101
```

### Iron Trooper

The Trooper now turns before it braces for a burst. The grip stays below
the barrel on both sides. The first bullet hit Scout at tick 90 to the
west and tick 88 to the east on Hard. The gun can also shove at close
range. Its housing supplies the strike region, which hit for 4 HP on Hard.
Scout stepped back and hit the Trooper during the shove recovery at
tick 93. Scout also jumped across the firing lane and struck from
behind at tick 138. Both counters started and landed with 60 HP.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  castle_godwin_barracks player target/iron-trooper-counter.png 864x486 \
  --renderer plane --player-at 2144,680@40 --at-tick 58 --frames 31 --stride 3 \
  --player-holds right@55 --player-holds right+jump@69 --player-holds right@96 \
  --player-holds none@102 --player-holds left@135 --player-holds attack@136 --player-holds none@137
```

## GNU-ton's works (2026-10-30)

The Bad Apple rears back, rolls forward, and sits dizzy. Its round
strike region follows the fruit during the roll. It hit for 2 HP on
Hard at tick 100 from either side in the Orchard. Scout jumped the roll
and hit it at tick 123 with 60 HP.

The Gravity Apple flares its rings overhead, then drops. The arc under
the fruit shows the strike. The controller counts its downward travel
and can commit while the fruit is still above Scout. The drop dealt
2 HP in both directions in the Orchard and in the Works approach on
Hard. Scout stepped away and hit back at tick 157 with 60 HP.
`a_move_holds_flight_velocity_until_steering_resumes` checks that the
flight controller respects the drop's velocity hold.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  gnu_ton_orchard player target/gravity-apple-counter.png 864x486 \
  --renderer plane --player-at 2667.5745,662@40 --at-tick 114 --frames 26 --stride 3 \
  --player-holds right@127 --player-holds none@137 --player-holds left@145 \
  --player-holds left+attack@155 --player-holds left@156 --player-holds none@158
```

## Intro Barrow

Body contact used to compete with the Shambler's swipe and the
Skeleton's sword cut. The Shambler now raises its hands, reaches, and
slumps. The Skeleton sets its feet before the cut and takes a short
step with the blade. Both strikes dealt 2 HP in both facings on Hard.
Scout stepped out and struck back with 60 HP at tick 166 in the Votive
and at tick 112 on the Bone Choir floor.

The [Bone Choir gallery](#bone-choir-gallery) has the current
Archer take. The [Barrow undead](#barrow-undead) takes show the
Crawler and Wight in their rooms.

### Barrow rats

The Giant Rat rears and makes a short spring. The Plague Rat braces
on its hind paws and drives its shoulders into a grounded bite.
Previously both rats could damage Scout on body contact between bites.
Both now hit with the jaws in either facing. The spring took 2 HP in
the Cistern on Hard. The maul took 4 HP in the Bone Choir and Salt Run.

Scout stepped away from the maul and struck during recovery at tick
180 with 60 HP. In the Cistern, Scout stepped back and hit the Giant
Rat at tick 68. Scout also jumped the spring and struck at tick 74
with 60 HP.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  intro_barrow_cistern player target/giant-rat-counter.png 864x486 \
  --renderer plane --player-at 480.65277,408@40 --at-tick 40 --frames 20 --stride 3 \
  --player-holds jump@41 --player-holds none@60 --player-holds right@65 \
  --player-holds right+attack@72 --player-holds right@73 --player-holds none@76
```

## Puppy Slug

The slug hurts Scout when their bodies touch. It moves along surfaces.
The dream effect keeps the body edge and pale foot visible. The moving
pattern stays strong on the mantle. The faces outside the body fade
into the background.

A heavy strike stopped the slug at tick 75 on Hard in Salt Run and
Under-Town Pipes. Scout kept 60 HP in each take. Scout also jumped
over the slug and onto the platform in the pipes at full health.
In the shallow water in Salt Run, Scout's jump crossed the contact
region during the rise. Scout lost 2 HP at tick 59.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/puppy-slug-contact-review-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  intro_salt_run player target/puppy-slug-counter.png 864x486 \
  --renderer plane --player-at 1118.6672,376@40 --at-tick 40 --frames 22 --stride 3 \
  --player-holds left@45 --player-holds none@48 \
  --player-holds aim_left+attack@58 --player-holds none@59

AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  under_town_pipes player target/puppy-slug-clearance.png 864x486 \
  --renderer plane --player-at 556.66626,392@40 --at-tick 40 --frames 24 --stride 3 \
  --player-holds jump@43 --player-holds jump+left@53 \
  --player-holds left@77 --player-holds none@78
```

## Goblin Bruiser

The foreman pulls the club behind his hip and steps into a low sweep.
He holds the club back when he checks at close range with his free arm.
Scout can jump the sweep and strike after landing. A step out of the
forearm's reach gives Scout time to move in with a heavy attack.
[Freight Yard and Sandbox review](goblin-combat-progression.md#goblin-bruiser).

## Fretjaw

Fretjaw warns Scout with his free hand and raises the gavel. After
the strike he draws the gavel back in. Scout can step out and return
while he lowers it. Before provocation he offers the usual talk prompt.
[Cantina review](goblin-combat-progression.md#fretjaw).

## Dwarf Guard

The Guard stays peaceful until Scout strikes it repeatedly. The planted
strike lifts a gauntlet, drops it forward and leaves time to step back in.
The running strike braces the forearm before a short advance. Scout can
jump over the advance while the Guard stays on the ground.

The Guard blocked all three provoking hits in the two town rooms and
in the Sandbox. Its first planted blow landed from either side at tick
155 on Hard. Scout stepped out, returned with a heavy strike and stopped
the next drive during startup at tick 258. Scout kept 60 HP.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/dwarf-guard-combat-2026-12-12.md).

Run this take from the repository root with `capture_scene` built.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_dwarf_guard player target/dwarf-guard-clear.png 864x486 \
  --renderer plane --player-at 458,376@1 --at-tick 26 --frames 62 --stride 4 \
  --player-holds attack@36 --player-holds none@37 \
  --player-holds attack@72 --player-holds none@73 \
  --player-holds attack@111 --player-holds none@112 \
  --player-holds left@147 --player-holds none@156 \
  --player-holds right@158 --player-holds none@171 \
  --player-holds attack+aim_right@174 --player-holds none@175 \
  --player-holds right@224 --player-holds none@239 \
  --player-holds attack+aim_right@241 --player-holds none@242
```

## Pirate cutlasses

The Viper's old strike could hit below the raised sword. The revised
cut starts low and rises through a second contact region. It hit from
both sides at tick 110 on Hard in the Customs Cellars. Scout stepped
away and hit back at tick 133 with 60 HP.

The Quartermaster draws his sword overhead, cuts down, and recovers
with the blade low. The cut hit from both sides at tick 112 in the
Smugglers' Tunnel. Scout stepped out and hit during recovery at tick
134 with 60 HP. Both strikers use the shared turn-taking rule.

```bash
AMBITION_QUALITY_PROFILE=medium cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  pirate_customs_cellars player target/viper-counter.png 864x486 \
  --renderer plane --player-at 810,542.14996@40 --at-tick 80 --frames 24 --stride 3 \
  --player-holds left@102 --player-holds none@113 --player-holds right@116 \
  --player-holds right+attack@131 --player-holds right@132 --player-holds none@137
```

## Commodore Thermidor and his prawns

Thermidor (`npc_rival_captain`) is the lobster who boards Roo's ship in
[the Voyage of the Beagle](voyage-of-the-beagle.md). He is a `MeleeBrute`
with two attacks. `movesets/rival_crew.ron` has both.

- **Three Courses** (his running attack, so he serves it when he arrives):
  the claw goes back beside his ear and snaps; the anchor drags behind him
  and goes round low; the anchor waits over his hat and comes down into the
  deck. The warnings are 0.52, 0.64 and 0.76 s. After the first two he is
  open for 0.46 s, and after the last for 0.96 s, while he pulls at the
  anchor. Step back from the claw and the cleave, and jump the sweep.
- **Full Astern** (his standing attack, for a foe who is still within about
  107 px): he sits and coils for 0.88 s, then goes about 205 px along the
  deck tail first. After it he is dizzy for 1.18 s. Jump over him.

Until the last strike of each attack is over he has armor: a hit hurts him,
but it does not stop him, and he is drawn pale. When his colour comes back,
he is open.

Do not give him the `Fighter` brain. It was tried. `WorldView::floor_ahead`
reads one solid as the whole floor, so each joint in his deck was a ledge to
him, and he hopped beside it and did not attack.

The prawns (`npc_rival_deckhand`, `_blue`, `_tiger`) thrust a carving fork:
0.40 s of warning out of a run, or 0.52 s when they stand, then 0.6 s open.
They wait for their turn, and they step back for 0.6 s after each thrust. A
hold out of reach (`footsies`) was removed: a prawn with a wall behind it
could not get to its distance, so it never came in.

Measured on 2026-12-26 on the deck of `pvn_voyage_rival`, with a headless
player who has only the starting kit and 60 HP. A player who stands still lost
all of it to Thermidor in 48 s. A simple player who steps back, jumps the rush
and hits in the open time beat him in 26 s and lost 3 HP. The same player beat three prawns together in 5.6 s and lost 2 HP.

```bash
cd game/ambition_app && AMBITION_QUALITY_PROFILE=medium ../../target/debug/capture_scene \
  pvn_voyage_rival player ../../target/thermidor.png 1280x720 --player-at 520,590@40 \
  --command "encounter.start encounter:beagle.rival_captain@50" \
  --at-tick 220 --frames 110 --stride 5 --combat-overlay
```

## Pirate flintlock

The Lookout holds the pistol through aim, muzzle flash, and recoil.
The projectile leaves the barrel. In the Lighthouse, the shot dealt
2 damage at ticks 116 and 119 from the two sides on Hard. On the Reef
perch, the shot dealt 2 damage at tick 101 from each side. In the
Lighthouse, Scout jumped the shot and defeated the Lookout at tick 151
with full health. The Navigator shares the flintlock artwork and action.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene pirate_lighthouse_point \
  player target/lookout-shot.png 864x486 --renderer plane \
  --player-at 1376,808@40 --at-tick 66 --frames 26 --stride 3 --art-snapshot
```

## Mounted pirate gun-swords

Iron Mary and the Raiders stay in their aiming poses through release and
recoil. Mary's heavy gun-sword fires from its barrel with the same visual
and sound as the crew's gun-swords. In the Sky Lookout on Hard, her first
shot dealt 6 damage at tick 88 when Scout stood in its lane. Scout stepped
left at tick 67 and avoided the same shot. The Medium take shows the shot
follow the gun-sword's aim while Mary rides her shark.

## Woods spider and gargoyle

The Woods spider raises its front legs and drives its fangs forward. The
gargoyle raises its forepaw and rakes the floor. Their bodies can touch
Scout during the warning or recovery. The fangs and claws deal the damage.
In the old Cistern take, contact with the gargoyle's body dealt damage
before the first rake. In the revised take, the first rake dealt 4 damage
at tick 117 into standing Scout from each side on level ground. It also
hit from both sides on the Alder Descent. Scout on the raised west footing
in the Cistern was above the claw. The revised spider bite dealt 2 damage
at tick 100 or 101, depending on the facing.

Scout stepped out of the bite and hit the spider at tick 125 with 60 HP.
Scout stepped out of the rake and returned to hit at tick 145 with 60 HP.
The Medium clips show the spider's fangs and the gargoyle's forepaw at
first contact. A second Cistern clip shows the space to return during
recovery. Renderer tests cover the two poses.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene intro_barrow_cistern \
  player target/gargoyle-counter.png 864x486 --renderer plane \
  --player-at 1428,407.99997@40 --at-tick 96 --frames 28 --stride 3 --art-snapshot \
  --player-holds right@105 --player-holds none@113 --player-holds left@124 \
  --player-holds none@140 --player-holds attack@143 --player-holds none@144
```

### Giant Spider ceiling ambush

The Giant Spider follows Scout up the east wall in its Sandbox review
room. It grips the overhang and reaches down with its front legs for
the warning. It makes room near the wall and turns its feet down before
landing. Its falling body hit stationary Scout for 4 HP on Hard.
Scout stepped left during the warning, returned, and hit the spider
during its landing recovery with 60 HP. The ground fang lunge hit in
both directions in the Woods.
[Review measurements](../../../dev/ambition_dev_measurements/summaries/giant-spider-ceiling-2026-12-12.md).

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_giant_spider \
  player target/spider-counter.png 864x486 --renderer plane --art-snapshot \
  --player-at 920,288@40 --at-tick 228 --frames 58 --stride 2 \
  --player-holds left@253 --player-holds none@267 --player-holds right@297 \
  --player-holds right+attack+aim_right@307 --player-holds none@308
```

In the Salt Run the spider starts with its feet on the roof between the
two rats. It follows Scout along the roof before it reaches down and
drops. On Hard, Scout could cross the lane at full health. The drop hit
stationary Scout from both sides. Scout also stepped away, returned for
a hit during recovery, and left before the ground lunge. The Medium take
uses the spare lantern from the hatch.

```bash
AMBITION_QUALITY_PROFILE=medium LP_NUM_THREADS=2 target/debug/capture_scene intro_salt_run \
  player target/salt-run-spider.png 864x486 --renderer plane --art-snapshot \
  --player-at 212,168@12 --player-at 2729,376@40 --at-tick 74 --frames 41 --stride 2 \
  --player-holds left@87 --player-holds none@100 --player-holds right@134 \
  --player-holds right+attack+aim_right@146 --player-holds none@147 --player-holds left@155
```

## Drake and Kobold ledge spacing

After Scout jumped to the lower platform, the Drake repeatedly bit below
him. The Kobold ran back and forth below the upper platform. Both now use
the upward reach of their move and wait beside the platform. On Hard, the
Drake landed its bite at tick 307 after Scout left the platform. The Kobold
landed its thrust at tick 344 after Scout crossed both platforms and came
down to the floor. Both still step back to make room for their attack.
`a_lurker_waits_if_a_long_strike_cannot_reach_the_platform` checks this
decision for a long, low strike.

## Bellback and Manticore

Bellback stamps, lowers its horns, and charges along the ground. In the
Old Watch, the horn strike dealt 6 damage at ticks 122 and 123 from the
two sides on Hard. Scout jumped at tick 107 and hit during recovery at
tick 141 with full health. The Medium take shows the lowered head in
contact and the body clear of Scout during the jump.

The Manticore draws back a forepaw for its close strike. On the Alder
Descent, the paw dealt 4 damage at tick 99 from each side. Scout jumped
at tick 91 and hit back at tick 127 with full health. From farther away,
the Manticore aims its tail and locks a lane for one spine. The east shot
hit Scout on the step at tick 126. A jump at tick 103 avoided that shot.
On the west side, the sheep can intercept the shot. The aiming pose uses
time since the lane locked. The paw and the tail have separate warning
poses in the Medium takes.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene fantasy_mountain_descent \
  player target/manticore-counter.png 864x486 --renderer plane \
  --player-at 1141,632@40 --at-tick 83 --frames 21 --stride 3 --art-snapshot \
  --player-holds jump@91 --player-holds none@109 --player-holds left@119 \
  --player-holds none@124 --player-holds attack@125 --player-holds none@126
```

## Mountain imps

The Imp opens its mouth as the ember leaves. Its dark core and short spark
trail travel with the shot. In Mountain Ascent on Hard, the ember took
2 HP from standing Scout. Scout jumped across its path and hit the Imp at
tick 166 with 60 HP.

The Greater Imp braces its wings and opens its jaws twice during one
move. Each bolt leaves the mouth on the corresponding pose. A bolt took
4 HP from standing Scout in each facing. In Mountain Pass, Scout jumped
through the gap, avoided both bolts, and hit the Greater Imp at tick 149
with 60 HP. Touching the two imps does not cause damage.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  fantasy_mountain_pass player target/greater-imp-response.png 864x486 \
  --renderer plane --player-at 1594.0935,312@40 --at-tick 99 --frames 25 --stride 3 \
  --player-holds left@126 --player-holds left+jump@128 \
  --player-holds left+jump+attack@147 --player-holds left+jump@148 \
  --player-holds jump@149 --player-holds none@150
```

## Bugbear club

The Bugbear raises its club, plants its feet and strikes with the head of
the club. Three contact poses follow the drop down to the floor. In the
Sandbox room on Hard, the first strike took 4 HP from standing Scout in
both facings. Scout stepped out, returned after the club hit the floor
and dealt 4 damage at tick 191 with 60 HP.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_bugbear player target/bugbear-counter.png 864x486 \
  --renderer plane --player-at 331.51965,378@40 --at-tick 104 --frames 33 --stride 3 \
  --player-holds left@116 --player-holds none@135 --player-holds right@149 \
  --player-holds none@172 --player-holds right+attack@174 --player-holds none@175
```

## Dragon, Wyvern and Hydra

The Dragon raises its wings and releases one fireball from its mouth.
Scout jumped it in the open west lane and returned for a 4 HP hit
during recovery. An east shot can strike the platform.

In Brackenford's cave, the Dragon draws one paw back before a low rake.
It reaches down with its jaws on the next beat. Contact follows the
forepaw and muzzle. The rake hit standing Scout for 4 HP on Hard.
From farther away, Scout jumped into the bite and took 6 HP.
Scout could step clear of both and return for a hit
while the Dragon raised its head. The Dragon stays peaceful until
provoked.

In the Sandbox, the Dragon backed away from Scout on its rear flank
before it turned and used the rake.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/dragon-cave-combat-2026-12-12.md).

```bash
AMBITION_QUALITY_PROFILE=medium LP_NUM_THREADS=2 target/debug/capture_scene fantasy_dragon_cave \
  player target/dragon-cave-counter.png 864x486 --renderer plane --art-snapshot \
  --player-at 1417.742,360@40 --at-tick 146 --frames 37 --stride 3 \
  --player-holds right@45 --player-holds none@47 \
  --player-holds attack@52 --player-holds none@53 \
  --player-holds attack@81 --player-holds none@82 \
  --player-holds attack@110 --player-holds none@111 \
  --player-holds left@160 --player-holds none@177 \
  --player-holds right@213 --player-holds attack@232 --player-holds none@233
```

The Wyvern stays peaceful until provoked. It climbs, holds with its
wings open, then tucks them as it dives with its jaws down. The
descent dealt 4 HP from either side on Hard. Scout crossed under
the Wyvern as it committed and hit it at tick 241 with full health.
The ground bite is available to grounded controllers. The Sandbox
resident now uses the aerial approach.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/wyvern-dive-combat-2026-12-12.md).

```bash
AMBITION_QUALITY_PROFILE=medium LP_NUM_THREADS=2 target/debug/capture_scene npc_review_wyvern \
  player target/wyvern-dive-counter.png 864x486 --renderer plane --art-snapshot \
  --player-at 537,376@40 --at-tick 137 --frames 44 --stride 3 \
  --player-holds left@45 --player-holds none@47 \
  --player-holds attack@52 --player-holds none@53 \
  --player-holds attack@81 --player-holds none@82 \
  --player-holds attack@110 --player-holds none@111 \
  --player-holds left@211 --player-holds none@229 \
  --player-holds right@233 --player-holds none@236 \
  --player-holds attack@239 --player-holds none@240
```

The Hydra sends five jaws out in order. The first and fifth reach low,
with higher bites between them. Each jaw has its own contact region.
The first bite dealt 2 damage at tick 179 from either side on Hard.
Scout stepped past the first jaw, came back inside the reach of the
last jaw, and dealt 4 damage at tick 235 with full health.

Use the Sandbox rooms `npc_review_dragon`, `npc_review_wyvern` and
`npc_review_hydra`. In each room, I tested the resident after three
ordinary attacks. Each resident starts peaceful.

## Troll and Sphinx

The Troll draws one fist back before its running sweep and raises both
fists before its standing slam. The sweep dealt 4 damage on Hard. The
slam dealt 6. Scout drew out the sweep, moved back, then returned for a
4 HP hit at tick 244 with full health. Scout also avoided the slam and
returned for a 4 HP hit at tick 299 with full health.

The Sphinx plants its feet and holds its wings high before it
beats them down. A band of dust shows the gust at floor height.
The gust pushed Scout 20 px from either side without damage.
Scout jumped over it and hit from above. Scout also stepped
away and returned for a 4 HP hit at tick 227 with full health.

From a run, the Sphinx bends its forelegs and pushes into a
longer pounce. The front paw took 4 HP at tick 206 on Hard in
the east lane. Scout stepped out of the pounce and hit at
tick 250 with full health. In the full take, Scout countered
the gust and the pounce, then hit again before the next
pounce. The Sphinx was defeated by tick 431. A six-frame
local rollback check passed across the gust.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/sphinx-gust-combat-review-2026-12-12.md).

Use the Sandbox rooms `npc_review_troll` and `npc_review_sphinx`.
Both residents start peaceful and used these moves after three ordinary
attacks from Scout.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_sphinx player target/sphinx-fight.png 864x486 \
  --player-at 532,367@40 --at-tick 44 --frames 148 --stride 3 --art-snapshot \
  --player-holds left@45 --player-holds none@47 \
  --player-holds attack@52 --player-holds none@53 \
  --player-holds attack@81 --player-holds none@82 \
  --player-holds attack@110 --player-holds none@111 \
  --player-holds right@165 --player-holds none@177 --player-holds left@193 --player-holds none@205 \
  --player-holds aim_left+attack@210 --player-holds none@211 \
  --player-holds right@303 --player-holds none@318 --player-holds left@330 --player-holds none@344 \
  --player-holds aim_left+attack@347 --player-holds none@348 \
  --player-holds left@396 --player-holds none@409 --player-holds aim_left+attack@413 --player-holds none@414
```

## Cyclops Brute and Troll Brute

These residents fight after provocation in the Hall of Fantasy
Creatures. The Cyclops plants its feet, lifts its stone club, and
drops it. The Troll pulls its claws back before it rakes forward.
The contact regions follow the stone head and the Troll's hand.
Both can step back to make space for the strike.

On Hard, the first club hit took 6 HP at tick 209. The first rake
took 4 HP at tick 191. Each hit from either side. Scout stepped away
from the club and hit during recovery at tick 254. Scout jumped the rake and returned
for a hit at tick 209. Scout won at ticks 483 and 465 with 60 HP.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/brute-variant-combat-review-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  hall_of_fantasy_creatures player target/troll-brute-counter.png 864x486 \
  --renderer plane --player-at 1648,3413@40 --at-tick 149 --frames 32 --stride 3 --art-snapshot \
  --player-holds left@45 --player-holds none@50 \
  --player-holds attack@52 --player-holds none@53 \
  --player-holds attack@81 --player-holds none@82 \
  --player-holds attack@110 --player-holds none@111 \
  --player-holds jump@173 --player-holds none@185 \
  --player-holds left@191 --player-holds none@198 \
  --player-holds attack@207 --player-holds none@208 \
  --player-holds aim_left+attack@227 --player-holds none@228
```

## Lich gravebolt

The Lich raises one hand, gathers a green light and releases one bolt
from that hand. The bolt left at tick 204 and dealt 4 damage at tick
218 from either side on Hard. Scout jumped toward the Lich while the
bolt flew below, then landed a hit at tick 247 with full health.

Use the Sandbox room `npc_review_lich`. Scout provoked the resident with
three ordinary attacks, then stepped away to draw out the cast.

## AI Slop

The heap oozes along the ground. Touching the body deals damage.
The waving hand and the sparkles extend past the contact region.
Scout can clear the heap with an early jump or defeat it with one
blade strike before contact.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/void-duelist-combat-2026-12-12.md#ai-slop).

## Minotaur and Centaur

The Minotaur lowers its head before the charge. The head and horns
are the contact regions. The charge dealt 6 damage on Hard from both
sides in Brackenford and also hit in Hobford with the Ash Minotaur.
Scout jumped the charge onto a house roof and hit the Minotaur at tick
239 with full health.

The Centaur holds the arrow on the string until it releases from the
bow. In Millstream, the arrow left at tick 211 and hit standing Scout
for 4 damage at tick 216. Scout jumped across the shot and hit the
Centaur at tick 251 with full health. The close forehoof kick dealt
2 damage from either side. The Trail Centaur used the same kick in
Mountain Ascent.

## Kappa and Kitsune

The Kappa draws its webbed hands back and steps into a shove. The
hands dealt 2 damage at tick 166 from both sides on Hard. Scout
stepped away and returned to defeat the Kappa at tick 216 with full
health.

In the Sandbox shallows the Kappa can follow Scout into the water.
It gathers both hands below its chin before the higher sweep. Water
contact and the Swim ability select the sweep, even when the feet
touch the pool floor. The sweep took 2 HP on Hard from either side.
Scout swam out of reach and returned during recovery. The first
return hit landed at tick 256. The third hit defeated the Kappa
at tick 313. Scout kept all 60 HP.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/kappa-swim-combat-review-2026-12-12.md).

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_kappa player target/kappa-fight.png 864x486 \
  --renderer plane --player-at 522,376@40 --at-tick 206 --frames 39 --stride 3 --art-snapshot \
  --player-holds left@45 --player-holds none@47 \
  --player-holds attack@52 --player-holds none@53 \
  --player-holds attack@81 --player-holds none@82 \
  --player-holds attack@110 --player-holds none@111 \
  --player-holds right@118 --player-holds none@167 \
  --player-holds right@225 --player-holds none@237 \
  --player-holds left@241 --player-holds left+attack@254 --player-holds none@255 \
  --player-holds attack@282 --player-holds none@283 \
  --player-holds attack@310 --player-holds none@311
```

Up close the Kitsune lowers its shoulders, gathers its tails and
pounces with both forepaws. The paws took 2 HP at tick 161 from
either side on Hard. Scout can jump over the paws or step back.
A return strike defeated the Kitsune at tick 189.

At range the Kitsune gathers blue Foxfire at its muzzle, dips its
head and releases the shot. The first shot left at tick 202 and took
4 HP at tick 211 from either side on Hard. In a separate fight, Scout
stepped away from the pounce, jumped the shot and defeated the Kitsune
at tick 293 with full health. A six-frame local rollback check reproduced
the Foxfire release and flight.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/kitsune-pounce-combat-review-2026-12-12.md).

Use the Sandbox rooms `npc_review_kappa` and `npc_review_kitsune`.
Both residents showed their attacks after three ordinary hits from
Scout.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_kitsune player target/kitsune-fight.png 864x486 \
  --renderer plane --player-at 509,376@40 --at-tick 44 --frames 89 --stride 3 --art-snapshot \
  --player-holds left@45 --player-holds none@47 \
  --player-holds attack@52 --player-holds none@53 \
  --player-holds attack@81 --player-holds none@82 \
  --player-holds attack@110 --player-holds none@111 \
  --player-holds right@143 --player-holds none@175 \
  --player-holds jump+left@229 --player-holds none@253 \
  --player-holds aim_left+attack@276 --player-holds none@277
```

## Karasu-tengu and Daitengu

Karasu-tengu climbs above Scout and opens its wings with its sword
raised. It folds its wings into the descent. Contact regions follow the
blade until the wings open again. On Hard, the cut took 4 HP at tick
259 on the floor from either side and at tick 304 on the platform.
Scout crossed behind the cut and won at tick 293 from both sides with
60 HP. On the platform, Scout stepped clear, returned, and won at tick
334 with 60 HP.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/karasu-tengu-dive-combat-review-2026-12-12.md).

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_karasu_tengu player target/karasu-tengu-fight.png 864x486 \
  --renderer plane --player-at 510,377@40 --at-tick 154 --frames 65 --stride 3 --art-snapshot \
  --player-holds left@45 --player-holds none@47 \
  --player-holds attack@52 --player-holds none@53 \
  --player-holds attack@81 --player-holds none@82 \
  --player-holds attack@110 --player-holds none@111 \
  --player-holds right@119 --player-holds none@147 \
  --player-holds right+jump@154 --player-holds jump@177 --player-holds none@179 \
  --player-holds right@287 --player-holds none@298 \
  --player-holds left@308 --player-holds none@316 \
  --player-holds aim_left+attack@317 --player-holds none@318
```

The Daitengu sweeps its feather fan low. The fan dealt 2 damage and
pushed Scout away at tick 170 from either side. Scout stepped out
and then landed a 4 HP hit at tick 210 with full health.

At midrange Daitengu holds the fan in front, then snaps it forward.
The gust leaves from the fan and travels along the chosen line.
On Hard, the first gust left at tick 190 and dealt 2 damage at tick
205 from either side. Scout jumped the gust and landed the first
return hit at tick 227. After the master moved back, Scout closed the
distance again and won at tick 375 with 60 HP.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/daitengu-fan-combat-review-2026-12-12.md).

Use `npc_review_karasu_tengu` and `npc_review_daitengu` in the Sandbox.
Both residents fight after provocation.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_daitengu player target/daitengu-fight.png 864x486 \
  --renderer plane --player-at 510,376@40 --at-tick 159 --frames 75 --stride 3 --art-snapshot \
  --player-holds left@45 --player-holds none@47 \
  --player-holds attack@52 --player-holds none@53 \
  --player-holds attack@81 --player-holds none@82 \
  --player-holds attack@110 --player-holds none@111 \
  --player-holds right@119 --player-holds none@147 \
  --player-holds jump+left@184 --player-holds left@207 --player-holds none@212 \
  --player-holds attack@225 --player-holds none@226 \
  --player-holds attack@253 --player-holds none@254 \
  --player-holds attack@282 --player-holds none@283 \
  --player-holds attack@310 --player-holds none@311 \
  --player-holds left@322 --player-holds none@342 \
  --player-holds attack@343 --player-holds none@344 \
  --player-holds attack@372 --player-holds none@373
```

## Faeries

The residents in the Woods, Millstream, and Mountain Shelter fight
when provoked. Each faerie moves to Scout's height and holds its
outstretched hand before it sends out a mote. The mote follows that
line. At close range the faerie lifts its wings as it draws its hand
back. Scout can see the wings even when the bodies overlap. The
strike's contact region follows the painted hand.

On Hard, the first mote took 2 HP in each of the three rooms. In the
Woods it hit at tick 257 from either side. Scout jumped the mote,
struck during recovery, and won at tick 308 with 60 HP.
Scout can run behind the faerie during its cast to clear the mote.
The palm took 2 HP at tick 269 from either side when Scout stayed
within reach. Scout can step clear, return during recovery, and win
with 60 HP.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/faerie-level-combat-review-2026-12-12.md).

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  intro_woods player target/faerie-fight.png 864x486 \
  --renderer plane --player-at 1403,482@40 --at-tick 191 --frames 43 --stride 3 --art-snapshot \
  --player-holds left@45 --player-holds none@47 \
  --player-holds attack@52 --player-holds none@53 \
  --player-holds attack@81 --player-holds none@82 \
  --player-holds attack@110 --player-holds none@111 \
  --player-holds right@119 --player-holds none@142 \
  --player-holds jump+left@238 --player-holds left@256 \
  --player-holds left+aim_left+attack@267 --player-holds left@268 --player-holds none@278 \
  --player-holds aim_left+attack@291 --player-holds none@292
```

## Sea Serpent

The Sea Serpent backs up until its jaws can reach Scout, then lowers
its head and snaps. Its first snap took 4 HP at tick 204 from both
sides on Hard. Before the change, it tried to bite with Scout inside
the reach of its jaws. Scout jumped the snap, moved in and dealt
4 damage at tick 250 with full health.

From farther away, a light gathers in the mouth before the Sea Serpent
spits one fireball. The shot left at tick 253 and hit for 2 damage
at tick 256. Scout jumped the shot and hit for 4 damage at tick 290
with full health. Use `npc_review_sea_serpent` to reproduce the fight.

## Flying Sharks

A riderless shark holds its facing before it dives along the line it
showed. Its actual flight speed determines when it starts the chomp.
Only the closing jaws deal bite damage. The two Flying Shark forms
use the same move.

In `npc_review_burning_shark`, the riderless shark dealt 4 HP on Hard
from both sides. The first bites landed at ticks 90 and 83. Scout
jumped the first dive, dealt 4 damage at tick 135 with full health,
and the shark crashed at tick 186. The Sky Arena rider's shot still
dealt 4 HP at tick 147. Return from the Ogre room to run the
riderless fight again.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_burning_shark player target/shark.png 864x486 \
  --player-at 472.74976,376@40 --at-tick 43 --frames 50 --stride 3 \
  --player-holds jump@77 --player-holds none@81 --player-holds attack+aim_left@98 \
  --player-holds none@99 --player-holds attack+aim_right@110 --player-holds none@111
```

## Ogre, Orc and Kobold Shaman

The Ogre plants its feet and drops the club. The Orc advances a short
distance during its cut. The club heads hit from both sides on Hard.
The Ogre dealt 6 damage at tick 182 and the Orc dealt 4 at tick 162.
Scout stepped away and returned for hits at ticks 228 and 209 with
full health.

The Kobold Shaman charges the crystal on its staff, then points the
staff and releases a shard. The shard falls and can bounce once.
It dealt 2 damage in both directions on Hard. Scout jumped the first
shard and defeated the Shaman at tick 268 with full health.

Use `npc_review_ogre`, `npc_review_orc` and `npc_review_kobold_shaman`.
Each resident fights after provocation.

## Kraken Arm and Clay Golem

The old slams passed above Scout's standing hurt region. The Kraken
Arm now raises its tip, sweeps it down, and splashes water where it
strikes the deck. The Clay Golem holds both fists overhead, drops
them onto the floor, and leaves them down briefly before it pulls
them back. Their bodies can touch Scout without dealing damage.

In the Sandbox on Hard, the tentacle hit for 6 HP at ticks 225 and
215 from opposite sides. The fists hit for 6 HP at ticks 135 and
126. Scout stepped clear and hit the tentacle at tick 258 and the
golem at tick 169 with full health.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_kraken_arm player target/kraken.png 864x486 \
  --player-at 590.34607,376@40 --at-tick 188 --frames 26 --stride 3 \
  --player-holds right@208 --player-holds none@220 --player-holds left@236 \
  --player-holds left+attack@256 --player-holds left@257 --player-holds none@260
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_clay_golem player target/golem.png 864x486 \
  --player-at 585.2917,376@40 --at-tick 100 --frames 27 --stride 3 \
  --player-holds right@118 --player-holds none@131 --player-holds left@146 \
  --player-holds left+attack@167 --player-holds left@168 --player-holds none@173
```

## Loom Spider and Kiln Sprite

The Loom Spider raises its needles and opens its scissors. It takes
a short step as its needles come down. Its body can touch Scout
without dealing damage. In the old Workshop take, body contact
damaged Scout before the needle attack resolved. The revised needles
hit Scout in Workshop Deeps and from both sides in the Sandbox.
In a controlled take in the Cyclops review room, a tall drop played
`land_hard` at tick 68. A short drop played `land` at tick 112.

The east spider in Workshop Deeps can reel up to the scaffold on a
line. It hangs with its needles tucked, then extends the front pair and
lowers them into the lane it faced at the start. The line needs an
overhead anchor before the move can start. The descent dealt 4 HP from
both sides on Hard. Scout stepped away, returned, and hit it after it
landed with 60 HP.
[Review measurements](../../../dev/ambition_dev_measurements/summaries/loom-spider-silk-2026-12-12.md).

```bash
AMBITION_QUALITY_PROFILE=medium LP_NUM_THREADS=2 target/debug/capture_scene art_workshop_deeps \
  player target/loom-silk.png 864x486 --renderer plane --art-snapshot \
  --player-at 2400,936@40 --at-tick 109 --frames 54 --stride 2 \
  --player-holds right@150 --player-holds none@163 --player-holds left@183 \
  --player-holds left+attack+aim_left@192 --player-holds none@193
```

The Kiln Sprite holds its flame down in the vessel and spits a
single bright coal from its mouth. It recoils after the shot. On
Hard, the first coal hit at ticks 117 and 113 from opposite sides
in the Sandbox. The coal also hit in Workshop Deeps. Scout jumped
past the coal and defeated the sprite at tick 167 with full health.
Scout stepped away from the Loom Spider and hit it at tick 145
with full health.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_loom_spider player target/loom.png 864x486 \
  --player-at 520.31714,376@40 --at-tick 87 --frames 23 --stride 3 \
  --player-holds right@102 --player-holds none@114 --player-holds left@126 \
  --player-holds left+attack+aim_left@143 --player-holds left@144 --player-holds none@153
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_kiln_sprite player target/kiln.png 864x486 \
  --player-at 532.5906,376@40 --at-tick 71 --frames 34 --stride 3 \
  --player-holds jump@104 --player-holds left+jump@110 --player-holds left@119 \
  --player-holds left+attack+aim_left@130 --player-holds left@131 --player-holds none@141 \
  --player-holds attack+aim_left@144 --player-holds none@145
```

## Story Stacks

The Bookworm coils, then snaps at floor height. The Red Herring holds
low, then darts forward and climbs away. The Paper Tiger folds at the
shoulders before it pounces and lands on its front paws. The bite, snout,
and paws deal damage during their strikes. Body contact caused damage
before the old Bookworm and Herring attacks could land. The old Tiger
crossed the floor at 11 pixels per tick. The revised pounce starts at
4 pixels per tick and slows before the Tiger lands.

On Hard, all three struck from both sides in the Sandbox and hit a
stationary Scout with their strikes in Story Stacks. In the Sandbox,
Scout stepped away and hit the Bookworm at tick 123, the Herring at
tick 192, and the Tiger at tick 168. Scout kept full health in all
three takes.

The three Origami Birds on Sketchbook Cliffs are neutral NPCs. They
can talk and have no contact damage. Scout kept full health after
crossing the first bird. It held its spawn position in this test,
as it did in the baseline. Its flight route still needs review.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_paper_tiger player target/paper-tiger.png 864x486 \
  --player-at 590.6146,376@40 --at-tick 99 --frames 27 --stride 3 \
  --player-holds right@129 --player-holds none@139 --player-holds left@149 \
  --player-holds left+attack+aim_left@166 --player-holds left@167 --player-holds none@176
```

## Living Statue

The old slam passed over a Scout who stood on the same floor.
Body contact dealt the first damage in that take. The Statue now
rocks back on its plinth, falls forward, and stays down before it
stands again. Its shoulder and head deal damage during the impact.
It can resist interruption as it falls. The body can touch Scout
without dealing damage outside the strike.

On Hard, the fall dealt 8 HP from both sides at tick 107 in the
Sandbox. The shoulder hit at an 80-pixel offset. The face hit at
145 pixels. The shoulder also hit in the Sculpture Garden. Scout
jumped over the shoulder, landed at the base, and hit at tick 138
with full health.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_living_statue player target/marble-fall.png 864x486 \
  --player-at 560,369@40 --at-tick 71 --frames 29 --stride 3 \
  --player-holds jump@94 --player-holds none@108 --player-holds left@120 \
  --player-holds left+attack+aim_left@136 --player-holds left@137 --player-holds none@141
```

## Brush Knight and Squelch

The Brush Knight draws the brush behind its helmet. It takes a short
step and sweeps down with the paint on the bristles. The bristles use
four contact poses through the sweep. The Knight holds the brush low
before it resets. The old strike used a separate cone and also dealt
damage through body contact.

Squelch draws back both arms, then extends its hands. The two contact
regions follow the hands in the existing rig. Squelch stops when it
starts the strike and steps back after recovery.

Both attacks hit a stationary Scout in the Sculpture Garden. On
Hard in the Sandbox, the Knight dealt 6 HP from each side. Squelch
dealt 2 HP from each side. Scout stepped clear and countered the
Knight at tick 206 and Squelch at tick 127 with full health.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_brush_knight player target/brush-sweep.png 864x486 \
  --player-at 561.1363,370@40 --at-tick 128 --frames 30 --stride 3 \
  --player-holds right@153 --player-holds none@170 --player-holds left@182 \
  --player-holds left+attack+aim_left@204 --player-holds left@205 --player-holds none@213
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_squelch player target/squelch-swipe.png 864x486 \
  --player-at 538,367@40 --at-tick 78 --frames 22 --stride 3 \
  --player-holds right@91 --player-holds none@100 --player-holds left@112 \
  --player-holds left+attack+aim_left@125 --player-holds left@126 --player-holds none@134
```

## Resonant Reach

War Drum taps its skin with the rear mallet. The front mallet comes
down a beat later and leaves a small patch of dust. Only the front
mallet's strike does damage. Discord Note pulls its heads apart, dives,
then claps them. The burst at the clap can hit. The old Note dealt
body damage before its attack arrived. Feedback Wail draws in its
speaker cone and fires one sound ring from it. The ring travels along
the aimed path. The Wail slows down during recoil.

On Hard, the Drum's mallet, the Note's clap, and the Wail's ring hit
in the Resonant Reach. The ring hit a Scout on the middle chime
platform. It missed a Scout who fell away from the initial aim. All
three attacks also hit from both sides in the Sandbox. Scout stepped
clear and countered the Drum at tick 202 and the Note at tick 183.
Scout jumped the ring and hit the Wail at tick 114. Scout kept
full health through each return hit.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_war_drum player target/downbeat.png 864x486 \
  --player-at 567.5066,374@40 --at-tick 118 --frames 31 --stride 3 \
  --player-holds right@145 --player-holds none@161 --player-holds left@175 \
  --player-holds left+attack+aim_left@200 --player-holds left@201 --player-holds none@208
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene art_resonant_reach player target/resonant-wail.png 864x486 \
  --player-at 1614.7883,519.1614@40 --at-tick 55 --frames 20 --stride 3
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_feedback_wail player target/wail-counter.png 864x486 \
  --player-at 550.78845,362@40 --at-tick 62 --frames 24 --stride 3 \
  --player-holds left@86 --player-holds left+jump@87 --player-holds left@101 \
  --player-holds left+attack+aim_left@112 --player-holds left@113 --player-holds none@119
```

## Amphitheatre performers

The Stagehand raises his sandbag on its rope. The bag can hit at
the end of the swing. The Mime feels for a wall, pulls a rope, and
steps forward with both palms at torso height. The Critic draws the
tomato behind his shoulder, then throws it from his hand. When
Scout gets close, the Critic lowers his notepad and strikes with it.

On Hard, the sandbag and palms each dealt 4 HP from both sides in the
Sandbox. Scout stepped clear and returned a hit at tick 145 against
the Stagehand and tick 170 against the Mime. The Critic's notepad
dealt 2 HP from both sides. His tomato hit from both sides in the
Sandbox and on the Amphitheatre platform. Scout jumped the tomato
on that platform and returned a hit at tick 118. Scout kept full
health through all three return hits.

The Stagehand, Mime, and Critic also appear in the audition. Its
opening sends two Stagehands from opposite sides of the stage.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene art_amphitheatre player target/critic-counter.png 864x486 \
  --player-at 1933,740.99994@40 --at-tick 77 --frames 23 --stride 3 \
  --player-holds right@92 --player-holds right+jump@93 --player-holds right@102 \
  --player-holds right+attack+aim_right@116 --player-holds right@117 --player-holds none@121
```

## Will-o'-the-Wisp

The old Wisp dealt body damage while its flame was blue. The dart
arrived after Scout was already in hit recovery. The flame now
contracts and turns amber before it darts. The front of the flame
can hit during the dart. It cools as the Wisp pulls away.

The flare dealt 2 HP from both sides in the Starless Hollow and in
the Sandbox on Hard. Scout took damage at tick 160 in the east
take in the Hollow and at tick 176 in the west take. Scout stepped
clear in the Sandbox and defeated the Wisp at tick 199 with full
health.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_will_o_the_wisp player target/flare-dart.png 864x486 \
  --player-at 535.71216,355.80225@40 --at-tick 134 --frames 25 --stride 3 \
  --player-holds right@153 --player-holds none@163 --player-holds left@177 \
  --player-holds left+attack+aim_left@182 --player-holds left@183 --player-holds none@192
```

## Neural Cathedral and Weights

Intrusive Thought draws in its speech fragments before it barges.
The front of the cloud can hit as the cloud stretches forward.
In the old Cathedral take, body contact hit Scout before the barge.

Sunk Cost Fallacy holds the chest behind his helmet. He swings it
overhead, hits with the falling chest, then pulls it back along the
floor. The old strike hit a standing Scout while the chest was still
overhead. The revised strike hit in the Cathedral after the chest
turned down toward Scout.

Attention Head pulls its brackets in and fires one red pulse from
the optic. The pulse flies along the aimed path. The drone slows
down during recoil.

On Hard, the barge dealt 2 HP on the Cathedral's west bank and from
both sides in the Sandbox.
The chest dealt 6 HP from both sides there. The optic pulse dealt
2 HP from both sides there and hit on the walk in the Weights.
Scout stepped clear of the barge and chest and returned hits at
ticks 242 and 190. Scout jumped the pulse on the walk and hit the
drone at tick 117. Scout kept full health through all three return hits.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene neural_weights player target/optic-pulse.png 864x486 \
  --player-at 1266.9232,812.19904@40 --at-tick 56 --frames 27 --stride 3 \
  --player-holds left@91 --player-holds left+jump@92 --player-holds left@102 \
  --player-holds left+attack+aim_left@115 --player-holds none@116
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_sunk_cost_fallacy player target/chest-drop.png 864x486 \
  --player-at 582.2917,371@40 --at-tick 108 --frames 32 --stride 3 \
  --player-holds right@138 --player-holds none@151 --player-holds left@165 \
  --player-holds left+attack+aim_left@188 --player-holds left@189 --player-holds none@197
```

Anchoring Bias lifts the anchor on its chain and slams it forward.
The strike follows the iron on the way down. On Hard, the old hit
landed at tick 106 while the anchor was high. The new hit landed at
tick 141, on the descent. Scout stepped clear and hit at tick 179
while the chain went slack in the Cathedral.

Motor Neuron crouches and charges its coils before the drive ram.
The front of the body deals damage during a short burst of movement.
The ram can go past Scout and has a stop at the end. Scout jumped over
it and hit from behind at tick 170 in the Sandbox.

The Halo and Horns Effect opens the ring at its seams to show its
horns. The horns and brow can hit during the forward thrust. Scout
stepped clear and hit at tick 251 while it pulled back in the Sandbox.

Brainstorm builds a charge near its eye. One spark leaves the eye and
flies toward the place where Scout stood when the warning started.
The eye flash stays on the body. The flying spark shows where it can hit.
Scout jumped the spark, landed close, and hit at tick 228 in the Sandbox.

All four attacks dealt damage in the Cathedral. Each also hit from
both sides in its Sandbox room. On Hard, the anchor dealt 6 HP and
the ram, horns, and spark each dealt 4 HP.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene neural_cathedral player target/anchor-slam.png 864x486 \
  --player-at 800,524@40 --at-tick 110 --frames 28 --stride 3 \
  --player-holds right@125 --player-holds none@139 --player-holds left@149 \
  --player-holds left+attack+aim_left@177 --player-holds left@178 --player-holds none@179
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_motor_neuron player target/drive-ram.png 864x486 \
  --player-at 572.5,382.5@40 --at-tick 103 --frames 26 --stride 3 \
  --player-holds jump@116 --player-holds none@128 --player-holds right@145 \
  --player-holds none@151 --player-holds attack+aim_right@153 --player-holds none@154
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_brainstorm player target/storm-spark.png 864x486 \
  --player-at 600.3397,380.29626@40 --at-tick 164 --frames 25 --stride 3 \
  --player-holds jump@183 --player-holds jump+left@189 --player-holds left@191 \
  --player-holds none@203 --player-holds attack+aim_left@211 --player-holds none@212
```

## Records Processing

The Loan Shark lowers its head during a short rush. The jaws can hit
while they close. It stops and opens its ledger to recover.

Hedge Fund pulls its branch back before it swings. The leafy tip can
hit as it passes from above the head down to the floor. The old body
contact hit before the branch arrived. The branch now deals that damage.

Moving Goalposts narrows the frame before it steps in. The front
upright extends and can hit from its base to its bend. The frame then
folds back. Scout has time to step in as it folds.

On Hard, all three attacks landed in Records Processing and from both
sides in the Sandbox. The bite dealt 6 HP. The branch and the goalpost
each dealt 4 HP. Scout stepped clear and hit the Shark at tick 192, the
hedge at tick 160, and the goal at tick 213. Scout kept full health
through all three return hits.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene business_records_processing player target/goalpost-check.png 864x486 \
  --player-at 1402,550@40 --at-tick 152 --frames 27 --stride 3 \
  --player-holds right@168 --player-holds none@182 --player-holds left@197 \
  --player-holds left+attack+aim_left@211 --player-holds left@212 --player-holds none@213
```

## Crag Ibex, Chupacabra, and Lightning Elemental

The Crag Ibex paws the ground, lowers its horns, then rams. The two
strike regions follow the horns as it moves. The old ram hit while
the tips pointed up. Body contact could also hit during recovery.

The Chupacabra crouches and opens its jaws. It runs a short distance
as they close. The jaws now carry the strike. The old strike filled
a wider band in front of the animal during the same bite.

The Lightning Elemental gathers sparks in its claw. It sends one
small forked bolt toward the place where Scout stood at the start
of its warning. The bolt gives the player a visible point to avoid.

In their Sandbox rooms on Hard, both melee attacks dealt 2 HP from
either side. The bolt dealt 4 HP from either side. Scout stepped clear
of the ram and bite and hit at ticks 161 and 129 at full health.
Scout jumped the bolt before moving in and hit at tick 124 at full health.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_lightning_elemental player target/lightning-counter.png 864x486 \
  --player-at 549.2683,369.716@40 --at-tick 79 --frames 22 --stride 3 \
  --player-holds jump@86 --player-holds jump+left@99 --player-holds left@103 \
  --player-holds left+attack+aim_left@122 --player-holds none@123
```

## Cockatrice

The Cockatrice spreads its wings and draws its neck back before it
snaps low. The two contact poses follow the beak. The body can touch
Scout without dealing damage.

In `npc_review_cockatrice`, the bite dealt 4 HP from each side on Hard.
The first bites landed at ticks 159 and 151. Before the change the
west approach took body damage first and the bite did not land.
Scout stepped clear and hit during recovery at tick 185 with full HP.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_cockatrice player target/cockatrice.png 864x486 \
  --player-at 546.82184,376@40 --at-tick 126 --frames 24 --stride 3 \
  --player-holds right@143 --player-holds none@153 --player-holds left@163 \
  --player-holds left+attack@183 --player-holds left@184 --player-holds none@189
```

## Air, Fire, Water and Earth Elementals

The Air Elemental pulls back a ribbon of wind and lashes low. The
Fire Elemental lowers a hot tongue of flame. The Water Elemental
folds its crest into a slap. The Earth Elemental braces and drives
one stone fist down. Each strike starts when the part reaches the
strike lane. The bodies can touch Scout without dealing damage.

In the old flyer takes, body contact damaged Scout and the strikes
missed. The old Earth hit landed while its fist was raised. The
Sandbox takes used Hard difficulty.

| Elemental | First hit from east and west | Scout's return hit at full HP |
| --- | --- | --- |
| Air | 2 HP at ticks 209 and 207 | Tick 235 |
| Fire | 4 HP at ticks 184 and 183 | Tick 210 |
| Water | 4 HP at ticks 188 and 186 | Tick 214 |
| Earth | 6 HP at ticks 144 and 133 | Tick 170 |

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_air_elemental player target/air.png 864x486 \
  --player-at 567.5121,376@40 --at-tick 168 --frames 25 --stride 3 \
  --player-holds right@196 --player-holds none@205 --player-holds left@214 \
  --player-holds left+attack@233 --player-holds left@234 --player-holds none@242
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_earth_elemental player target/earth.png 864x486 \
  --player-at 576.0116,376@40 --at-tick 105 --frames 25 --stride 3 \
  --player-holds right@131 --player-holds none@140 --player-holds left@149 \
  --player-holds left+attack@168 --player-holds left@169 --player-holds none@177
```

## Surprise and Danger Elementals

The old contact hit gave Scout damage immunity before either strike
landed. Surprise now folds in its hand, opens its fans, and reaches
with its palm. Danger raises its blades, pauses just above the floor,
then travels about 32 px while the blades point forward. The palm and
the blades each have their own strike region.

In the Sandbox review rooms on Hard, the paper snap took 4 HP in
either facing. The charge took 6 HP in either facing. Scout jumped
over Surprise, landed behind it, and defeated it at tick 177 with
60 HP. Scout jumped above Danger's charge, struck during recovery,
and defeated it at tick 265 with 60 HP.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/surprise-and-danger-elemental-combat-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_surprise_elemental player target/surprise-counter.png 864x486 \
  --renderer plane --player-at 566.93726,388.09988@40 --at-tick 103 --frames 30 --stride 3 \
  --player-holds jump+left@120 --player-holds left@143 --player-holds none@144 \
  --player-holds aim_right+attack@160 --player-holds none@161

AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_danger_elemental player target/danger-counter.png 864x486 \
  --renderer plane --player-at 581.7459,386.88904@40 --at-tick 118 --frames 53 --stride 3 \
  --player-holds jump@154 --player-holds none@178 \
  --player-holds aim_left+attack@198 --player-holds none@199 \
  --player-holds left@228 --player-holds none@240 \
  --player-holds aim_left+attack@241 --player-holds none@242
```

## Truth Elemental

The old cast showed a square before a generic bolt left at an angle.
The Truth Elemental now moves to Scout's height. Its parentheses close
around two level rules that mark the shot. It holds that direction and
fires an ink square from the first release pose.

On Hard, the first eastbound square took 4 HP at tick 130. The
westbound square took 4 HP at tick 125. It also hit Scout on the
lower platform. Scout jumped the shot and won at tick 213 with 60 HP.
In a second take Scout ran inside the muzzle, hit the Elemental during
the warning, and won at tick 176 with 60 HP.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/truth-elemental-combat-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_truth_elemental player target/truth-jump-counter.png 864x486 \
  --renderer plane --player-at 615.9845,392.88354@40 --at-tick 92 --frames 46 --stride 3 \
  --player-holds jump@107 --player-holds jump+left@109 --player-holds left@131 --player-holds none@136 \
  --player-holds aim_left+attack@146 --player-holds none@147 --player-holds left@177 --player-holds none@188 \
  --player-holds aim_left+attack@193 --player-holds none@194
```

## Mummy and Metal Mine Elementals

The Mummy plants its feet, raises both arms, and lowers its hands for
the grab. Its hands define the reach of the strike. Mercury pulls
back, then extends a narrow spike. Bromine rolls its mass forward
and lashes down at Scout. Bismuth draws back its crystal fist and
punches. Uranium raises both fists, then strikes the floor. Its armor
ends as the ground strike ends. Argon gathers a violet curl at one
hand, then sends a low wave of gas. The gas fades during recovery.
The strikes follow the contact parts. The bodies can touch Scout
without damage.

| Enemy and room | First enemy hit on Hard | Scout's return hit at full HP |
| --- | --- | --- |
| Mummy, Nile Valley, east | 4 HP at tick 177 | Tick 197 |
| Mummy, Aksum and Kush, west | 4 HP at tick 154 | Tick 174 |
| Mercury, Mine Basin, east and west | 4 HP at tick 102 from each side | Tick 130 from the east |
| Bromine, Mine Vent, east and west | 4 HP at tick 108 from each side | Tick 138 from the east |
| Bismuth, Mine Assay, east and west | 6 HP at tick 121 from each side | Tick 148 from the east |
| Uranium, Lower Mine, east and west | 6 HP at tick 124 from each side | Jumped the strike and hit at tick 138 from the east |
| Argon, Mine Vent, east and west | 2 HP at ticks 199 and 207 | Tick 227 from the east |

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_nile_valley player target/mummy-clutch.png 864x486 \
  --player-at 2570,554@40 --at-tick 150 --frames 21 --stride 3 \
  --player-holds right@163 --player-holds none@178 --player-holds left@184 \
  --player-holds left+attack@195 --player-holds left@196 --player-holds none@228
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene science_mine_basin player target/mercury-thrust.png 864x486 \
  --player-at 955,616@40 --at-tick 84 --frames 17 --stride 3 \
  --player-holds right@90 --player-holds none@102 --player-holds left@109 \
  --player-holds left+attack@128 --player-holds left@129 --player-holds none@133
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene science_mine_vent player target/bromine-lash.png 864x486 \
  --player-at 705,580@40 --at-tick 89 --frames 19 --stride 3 \
  --player-holds right@95 --player-holds none@106 --player-holds left@115 \
  --player-holds left+attack@136 --player-holds left@137 --player-holds none@141
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene science_mine_assay player target/bismuth-fist.png 864x486 \
  --player-at 1107,485.5@40 --at-tick 103 --frames 19 --stride 3 \
  --player-holds right@108 --player-holds none@120 --player-holds left@127 \
  --player-holds left+attack@146 --player-holds left@147 --player-holds none@152
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene science_mine_lower player target/uranium-slam.png 864x486 \
  --player-at 1078,564@40 --at-tick 103 --frames 16 --stride 3 \
  --player-holds jump@113 --player-holds none@120 --player-holds left@121 \
  --player-holds left+attack@136 --player-holds left@137 --player-holds none@145
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene science_mine_vent player target/argon-wave.png 864x486 \
  --player-at 1369.649,579.024@40 --at-tick 175 --frames 20 --stride 3 \
  --player-holds right@182 --player-holds none@195 --player-holds left@207 \
  --player-holds left+attack@225 --player-holds left@226 --player-holds none@229
```

## Scorpion Man, Scurvy Ghost, and Soot Sprite

The Scorpion Man brings the hook down from over its head. It steps
into range before it plants its feet. The hook sets the reach. It
stays down through the strike. The Scurvy Ghost raises
its arms, dips its head, and snaps its gums. The Soot Sprite pulls in,
lights its ember, and rushes. Its ember moves to the front during
the rush, then goes out. Body contact between attacks does no damage.

| Enemy | First strike in each facing on Hard | Scout's counter |
| --- | --- | --- |
| Scorpion Man | 4 HP at tick 192 in the Fertile Crescent and tick 184 in Uruk | Stepped out and hit at ticks 218 and 210 at full HP |
| Scurvy Ghost | 2 HP at ticks 213 and 168 in the Age of Sail | Jumped and hit downward at tick 227 at full HP |
| Soot Sprite | 2 HP at ticks 197 and 205 in the Industrial Age | Jumped and defeated it at tick 210. A coin from the Robber Baron had already cost 2 HP. |

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_fertile_crescent player target/scorpion-sting.png 864x486 \
  --player-at 2507,552@40 --at-tick 164 --frames 20 --stride 3 \
  --player-holds right@174 --player-holds none@184 --player-holds left@197 \
  --player-holds left+attack@216 --player-holds left@217 --player-holds none@226
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_age_of_sail player target/ghost-bite.png 864x486 \
  --player-at 1861.0361,325.84576@40 --at-tick 194 --frames 17 --stride 3 \
  --player-holds jump@201 --player-holds none@208 \
  --player-holds aim_down+attack@224 --player-holds none@225
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_industrial_age player target/soot-rush.png 864x486 \
  --player-at 1540.9545,551.19586@40 --at-tick 177 --frames 15 --stride 3 \
  --player-holds jump@184 --player-holds none@192 \
  --player-holds aim_down+attack@207 --player-holds none@208
```

## Scarab Beetle

The beetle braces behind the ball, shoves it forward, and stops.
The strike follows the ball while it rolls. Scout can touch the
beetle or ball between attacks without taking damage.

On Hard, the ball took 2 HP at tick 166 in Aksum and Kush and
at tick 148 in the Nile Valley. These hits came from opposite
directions. In Aksum and Kush, Scout jumped over the ball and
hit downward at tick 180 with full HP.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_aksum_and_kush player target/scarab-roll.png 864x486 \
  --player-at 2055,551.99994@40 --at-tick 143 --frames 16 --stride 3 \
  --player-holds jump@154 --player-holds none@162 \
  --player-holds aim_down+attack@175 --player-holds none@176
```

## Terracotta Warrior and Desert Bandit

The Warrior raises the halberd with both hands. The strike follows
the head of the halberd down, then ends as the blade rests on the
floor. The armor ends with the chop. On Hard, the chop took 6 HP
at tick 160 in each facing on the Silk Road. Scout stepped inside
the blade and hit at tick 193, or stepped away and hit at tick 191.
Scout kept full health in both takes.

The Bandit pulls its saber back. It steps forward as the blade
reaches Scout's torso height. The cut took 2 HP at ticks 131 and
149 in the two facings. Scout jumped the cut and hit at tick 145.
Scout also stepped out and countered at tick 150 with full health.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_silk_road player target/terracotta-chop.png 864x486 \
  --player-at 1993,554@40 --at-tick 129 --frames 24 --stride 3 \
  --player-holds right@136 --player-holds none@148 \
  --player-holds aim_right+attack@176 --player-holds none@177
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_silk_road player target/bandit-cut.png 864x486 \
  --player-at 712,557@40 --at-tick 113 --frames 15 --stride 3 \
  --player-holds jump@119 --player-holds none@127 --player-holds left@133 \
  --player-holds none@141 --player-holds aim_down+attack@142 --player-holds none@143
```

## Inflated Coin

The coin swells and shakes before it moves. It rotates in its
plane during the ram, so the edge of the strike stays visible.
It loses air after the ram. Body contact between attacks does
no damage.

On Hard, the rim took 2 HP at tick 228 from either side on the
Timbuktu Coast. Scout stepped out of the ram and hit at tick 254
with full health.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_timbuktu_coast player target/coin-ram.png 864x486 \
  --player-at 982.1331,373.11395@40 --at-tick 203 --frames 20 --stride 3 \
  --player-holds right@211 --player-holds none@223 --player-holds left@241 \
  --player-holds left+attack@252 --player-holds left@253 --player-holds none@263
```

## Monsoon Squall

Two clouds start closer to the dhow so Scout can see their charge
and reach them from the deck. A cloud darkens and shows lightning
before it fires a drop from its mouth. The drop travels along the
line set at the start of the charge. The cloud can touch Scout
without dealing damage.

On Hard, the drop took 2 HP to the east at tick 129 on the shore
and to the west at tick 133 on the dhow. Scout jumped clear of the
first shore shot in a separate take. On the dhow, Scout rode clear
of the drop and hit the cloud at tick 159 with full health.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_timbuktu_coast player target/monsoon-dhow.png 864x486 \
  --player-at 1677.1042,520.38416@40 --at-tick 102 --frames 25 --stride 3 \
  --player-holds jump@144 --player-holds aim_right+attack+jump@157 \
  --player-holds jump@158 --player-holds none@166
```

## Free Radical

The Free Radical dives toward Scout and holds a gap as the front
dot charges. Two short arcs extend from the dot during the snap.
The strike moves forward with the arcs. Touching the body during
the approach or recovery does no damage.

On Hard in Eureka Test Range, a snap took 4 HP at tick 210 to
the west and at tick 397 to the east. Scout stepped out and
hit during recovery at tick 235 with full health. A jump over
the spark gave a second counter at tick 230 with full health.
The Medium capture shows the arcs from ticks 208 through 214
in the step test. The arc is gone at tick 217.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene eureka_test_range player target/free-radical-step.png 864x486 \
  --player-at 932.249,678.12836@40 --at-tick 187 --frames 24 --stride 3 --art-snapshot \
  --player-holds left@191 --player-holds none@208 --player-holds right@209 \
  --player-holds right+aim_right+attack@233 --player-holds right@234 --player-holds none@244
```

## Naga

The Naga pulls its claw back and drags the tips across the close lane.
When it has room to run, it rears with its jaws open and dives into a
bite. The claw and the jaws have separate contact regions and startup
poses. The tail follows the torso as the Naga changes posture.

In the Sandbox on Hard, the rake took 2 HP at ticks 64 and 65 from
opposite sides. The bite took 4 HP at ticks 124 and 105. Scout stepped
out of the rake and returned a hit at tick 81, then stepped out of the
bite and returned a hit at tick 150 in a separate take. Scout had full
health at both counters. A jump past each strike also gave a counter.
Both edge exits between the Lightning Elemental and Naga rooms worked
with Scout. Medium captures show the bite in the plane view and the
rake in the orthographic view.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/fantasy-monster-combat-free-radical-naga-2026-12-12.md).

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_naga player target/naga-counter.png 864x486 \
  --player-at 585.2445,376@40 --at-tick 89 --frames 24 --stride 3 --art-snapshot \
  --player-holds right@109 --player-holds none@129 --player-holds left@130 \
  --player-holds left+aim_left+attack@148 --player-holds left@149 --player-holds none@152
```

## Siren

Small arcs draw in at the mouth during the breath. A bright pair of
arcs travels out after the note. The echo slows, turns to face the
other way, and travels back along the same line. The Siren draws
back a claw and steps into a short rake when Scout is close.

In the Sandbox on Hard, the echo took 4 HP at ticks 122 and 128
on opposite sides. Scout jumped over the first pass at the east
start and took 4 HP on the return at tick 163. At a closer east
start, Scout jumped toward the Siren, hit at tick 136, and moved
past her with full health through the first echo. The rake took
2 HP at tick 83 on each side. Scout stepped out of a rake and
hit at tick 96 with full health.

Take the east exit from the Naga room to reach the Siren.
Scout can swim out of the shallows and return to the dry floor.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/siren-echo-combat-review-2026-12-12.md).

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_siren player target/siren-echo.png 864x486 \
  --player-at 585.5,376@40 --at-tick 74 --frames 39 --stride 3 --art-snapshot \
  --player-holds jump@110 --player-holds left+jump@111 --player-holds left@124 \
  --player-holds aim_down+attack@131 --player-holds none@132 --player-holds left@144 --player-holds none@174
```

## Kelpie

The Kelpie raises one front hoof for the stamp. A small splash
marks the hoof's contact with the floor. When the Kelpie has room
to run, it draws back its neck, then lowers its jaws and lunges.
The jaws strike ahead of the front legs.

On Hard, the stamp took 4 HP at tick 96 on each side. The bite
took 6 HP at ticks 138 and 139. Scout jumped the stamp and hit
at tick 111. In a full fight Scout ran inside the bite and hit
at tick 168, then stepped out of the stamp and returned for the
last hit at tick 258. Scout kept 60 HP. The Kelpie also pursued
Scout into the shallows and stamped there.

The east exit of the Siren room leads to the Kelpie. After the
fight, Scout left and returned. The Kelpie was alive at its start
position at tick 460.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/kelpie-combat-review-2026-12-12.md).

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_kelpie player target/kelpie-fight.png 864x486 \
  --player-at 635.5,376@40 --at-tick 100 --frames 60 --stride 3 --art-snapshot \
  --player-holds left@110 --player-holds none@129 --player-holds aim_right+attack@151 \
  --player-holds none@152 --player-holds left@200 --player-holds none@215 \
  --player-holds right@216 --player-holds none@232 --player-holds aim_right+attack@241 --player-holds none@242
```

## Winged Kobold

The Winged Kobold holds above Scout before it dives. It folds its
wings and retracts its feet in the approach. The talons strike
forward and down. The Kobold brakes and folds its feet again
before it climbs.

The east exit of the Kelpie room leads to the Winged Kobold.
On Hard, the talons took 4 HP from each side. Scout can move
across the strike after it commits and hit during recovery.
Scout countered from both sides and won with 60 HP.
Scout left through the west exit and returned. The Kobold
was alive at its start position with no active strikes.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/winged-kobold-combat-review-2026-12-12.md).

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_winged_kobold player target/winged-kobold-fight.png 864x486 \
  --player-at 324.4124,340.97467@40 --at-tick 86 --frames 111 --stride 3 --art-snapshot \
  --player-holds right@158 --player-holds none@179 --player-holds aim_left+attack@183 --player-holds none@184 \
  --player-holds left@361 --player-holds none@382 --player-holds aim_right+attack@386 --player-holds none@387
```

## Oriotoko

Oriotoko stays at rest until Scout provokes it. It steps back
when Scout stands too close to its sweeping hand. The fold in
its face opens as it raises the hand. Its other hand stays
on the floor. The extended fingers deal damage in the low
lane. The hand closes and retracts during recovery.

Scout provoked Oriotoko with three ordinary hits in the Sandbox.
The sweep took 4 HP at tick 195 from both sides on Hard. Scout
jumped and hit at tick 199 with full health. A step outside the
sweep and a return strike dealt 4 HP at tick 239. In the rendered
fight, a second return strike defeated Oriotoko by tick 440.

The review room is east of the Winged Kobold. A take in the
Void Heart confirmed that an approach alone leaves Oriotoko at rest.
The resident stayed defeated after Scout left and returned.
Use a fresh save or the capture command to repeat the fight.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/oriotoko-combat-review-2026-12-12.md).

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_oriotoko player target/oriotoko-fight.png 864x486 \
  --player-at 513,370@40 --at-tick 44 --frames 138 --stride 3 --art-snapshot \
  --player-holds left@45 --player-holds none@47 \
  --player-holds attack@52 --player-holds none@53 --player-holds attack@81 --player-holds none@82 \
  --player-holds attack@110 --player-holds none@111 \
  --player-holds right@171 --player-holds none@188 --player-holds left@208 --player-holds none@220 \
  --player-holds aim_left+attack@222 --player-holds none@223 \
  --player-holds right@360 --player-holds none@368 --player-holds left@407 --player-holds none@419 \
  --player-holds aim_left+attack@421 --player-holds none@422
```

## Barrow undead

The Crawler pauses, raises one arm, and slides along the floor.
Shorter pauses let it threaten Scout from beyond close range.
The arch stops a high jump. Scout can step back during the lunge
and return while the Crawler lies low. In the Watch Crypt, Scout
can jump over it and strike from behind.

The Shambler reaches with its hand. Scout can retreat and hit while
the hand comes back. The Wight raises its stone maul. In the Tally
Vault a light hit left the swing in motion, and a heavy hit in a
separate take interrupted it.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/barrow-undead-combat-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  intro_barrow player target/barrow-crawler-counter.png 864x486 \
  --renderer plane --player-at 1422,424@1 --at-tick 98 --frames 37 --stride 3 \
  --player-holds left@130 --player-holds none@136 \
  --player-holds right@154 --player-holds none@166 \
  --player-holds attack+aim_right@167 --player-holds none@168
```

## Ghoul Skulker

From a stand he rakes with one hand. From a run he crouches, leaps and lands
with both arms out: the crouch is the warning, and Scout can go under the leap
or step back from the landing. The regions are at the drawn hands, seen in the
overlay on 2026-12-26. He has no place in the world yet, only in the Hall.

## Bone Choir gallery

The Skeleton Archer holds its bow level while it draws. The arrow
stays in that lane after release. The stone below the balcony blocks
the old downward shots, so the archer waits for a target on its level.
Below the gallery the sword skeleton advances along the aisle.

Scout can jump the arrow and close for one heavy strike. The archer can
swat with its bow when Scout starts within close reach.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/bone-choir-combat-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  intro_barrow_bone_choir player target/bone-choir-archer-counter.png 864x486 \
  --renderer plane --player-at 934.5,248@1 --at-tick 102 --frames 32 --stride 3 \
  --player-holds jump+right@122 --player-holds right@139 --player-holds none@141 \
  --player-holds attack+aim_right@162 --player-holds none@163
```

## Treant branch and roots

The Treant plants for its low branch sweep. It backs up if Scout stands
inside the branch's reach. The sweep hit from each side in the Old Watch.
From farther away, the Treant plants its roots, cracks the ground ahead,
and raises spikes there. The crack remains visible during the windup.
Both Uproot lanes dealt 6 damage at tick 139 on Hard. Scout stepped
toward the trunk ahead of the spikes and hit at tick 153 with full health.
Scout also jumped the branch and hit during recovery at full health.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene fantasy_old_watch \
  player target/treant-response.png 864x486 --renderer plane \
  --player-at 1062,392@40 --at-tick 107 --frames 24 --stride 3 --art-snapshot \
  --player-holds left@120 --player-holds none@138 \
  --player-holds attack@151 --player-holds none@152
```

## Hotel ghosts

The Eigenghost gathers its shroud, then stretches its bright eigenvector
toward Scout. The vector dealt 2 damage at tick 143 from each side in the
Shifting Entry on Hard. Scout stepped back, then returned and hit at tick
173 with full health.

The Spectral Perturbation draws in its shards and dives down and forward
with its core exposed. The dart reached Scout at tick 179 from each side
in the Eigen Gallery. Scout stepped out after the dart began, returned,
and defeated the ghost at tick 231 without taking damage.

The Decomposing Specter holds its claw high and sweeps through two lanes.
The lower lane dealt 4 damage at ticks 107 and 110 from the two sides in
the Shifting Closet. Scout stepped out, then hit the specter at tick 129
with full health. Contact during approach leaves Scout unharmed for all
three ghosts.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene math_hotel_eigen_gallery \
  player target/ghost-dart-response.png 864x486 --renderer plane \
  --player-at 1643.7727,513@40 --at-tick 154 --frames 31 --stride 3 --art-snapshot \
  --player-holds right@166 --player-holds none@193 --player-holds left@196 \
  --player-holds none@212 --player-holds attack+aim_left@214 --player-holds none@215
```

## Quantum Die and Dealer's Hand

The Quantum Die forms a twin and stretches a thread toward it. The
twin flashes where the pulse strikes. The original die dims, then
recovers in place. The Dealer's Hand cups a die before it throws.
It holds its fingers open while the die tumbles through the air.
Approach contact leaves Scout unharmed in both fights.

On Hard, stationary Scout took 2 HP from each attack on both sides.
Scout stepped out of the twin pulse and defeated the Quantum Die
with a return strike at full health. A jump past the throw gave
Scout an opening for the overhead blade from either side.
Both rooms are in the Sandbox combat review route.
[Measurements and replay inputs](../../../dev/ambition_dev_measurements/summaries/spectral-dice-combat-2026-12-12.md).

## Cactus Cat, Snake Eyes, and Card Shark

The three Sandbox residents stand down until Scout provokes them.
The Cactus Cat crouches, crosses a short gap with its front paws
raised, then lands. Scout can jump over the pounce and strike from
behind. Snake Eyes rattles while it draws back. It keeps its coil
in place through the bite. Scout can step back, wait for the fangs
to retract, then return.

Card Shark bends to snap at Scout in close combat. At range it fans
and flicks one card at body height. Scout can jump the card and
reach Card Shark before the next throw. The bite and the card use
different poses. Both attacks reached Scout from either side on Hard.
[Measurements and replay inputs](../../../dev/ambition_dev_measurements/summaries/western-monster-combat-2026-12-12.md).

## Power Creeps

The five Sandbox rooms show the family's progression. I pulls its
head back and snaps. II raises one paw for its rake or drops low
for a rush. III alternates forepaws in its standing attack. IV rears
before Thunderclap or leaps with both paws extended. V follows its
slam with a low discharge, uses its paws on landing, and charges a
bolt in its mouth before firing along a fixed path.

The move and its art now use the same attack frames in the running
game. The wing pounces reach the floor before their recovery frames.
Scout can double jump over IV and turn for a hit. V keeps its stride
if it chooses a running attack. A step away from
the pounce draws the breath. Scout can run past the locked path while
the shot is in flight and reach the dragon during the recovery.
[Measurements and replay inputs](../../../dev/ambition_dev_measurements/summaries/power-creep-combat-2026-12-12.md).

## Gnome defenders

The three gnomes defend themselves after provocation in their home rooms.
The Hobford resident turns its shoulder into a planted punch. The
Cooperage Tinker uses a short jab. The Cottage Forager raises its boot
and kicks at ankle height. Each strike uses the reach of the hand or
boot in its contact pose. The gnomes can give ground after a strike.

In the Hard replays, all three attacks reached Scout from both sides.
Scout stepped out of the punches and jumped the low kick, then defeated
each defender with a counter at full health.
[Measurements and replay inputs](../../../dev/ambition_dev_measurements/summaries/gnome-defender-combat-2026-12-12.md).

## Steppe Wolf and Aurochs

The Steppe Wolf crouches, springs forward, and bites. In First Farmers of
Europe, the bite dealt 2 damage at tick 83 from each side on Hard. Scout
stepped out of the lunge and hit the wolf at tick 105 with full health.

The Aurochs paws the ground, charges with its horns low, and lifts its head
during recovery. The horns dealt 6 damage at ticks 136 and 137 from the
two sides. Scout stepped away during the charge and hit at tick 177 with
full health. The Medium takes show contact at the jaws and horns.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_first_farmers_of_europe \
  player target/aurochs-response.png 864x486 --renderer plane \
  --player-at 1259,532.99994@40 --at-tick 112 --frames 28 --stride 3 --art-snapshot \
  --player-holds left@119 --player-holds none@145 --player-holds right@147 \
  --player-holds none@172 --player-holds attack@175 --player-holds none@176
```

## Steam Automaton

The Steam Automaton builds pressure, drives its piston down into Scout's
lane, then stops to vent. The piston dealt 6 damage at tick 130 from
both sides on Hard in the Steam Plant. Scout walked out of the strike
and returned to hit at tick 176 with full health. Cabinet contact is
safe. The Medium take shows the piston reach Scout's torso.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene eureka_steam_plant \
  player target/steam-piston-response.png 864x486 --renderer plane \
  --player-at 1734,888@40 --at-tick 100 --frames 30 --stride 3 --art-snapshot \
  --player-holds right@112 --player-holds none@138 --player-holds left@142 \
  --player-holds none@165 --player-holds attack@174 --player-holds none@175
```

## Jaguar and Tiger

The Jaguar crouches, pounces with its forepaws, and backs away after its
short landing. The Tiger holds its crouch longer, crosses farther, and
takes longer to recover. Their forepaws are dangerous while extended.
Scout can pass an idle cat safely.

On Hard, the Jaguar dealt 4 damage from each side at tick 94 in First
Maize. The Tiger dealt 4 from each side at tick 110 in Joseon. Jumping
over the first pounce let Scout hit the Jaguar at tick 125 and the Tiger
at tick 150. Scout had full health at both counters.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_first_maize \
  player target/jaguar-response.png 864x486 --renderer plane \
  --player-at 1798,559@40 --at-tick 77 --frames 20 --stride 3 --art-snapshot \
  --player-holds jump@88 --player-holds none@105 --player-holds left@111 \
  --player-holds none@117 --player-holds attack@123 --player-holds none@124
```

## Coconut Crab and Coral Crab

The Coconut Crab raises its large claw before a long snap. The Coral Crab
brings both claws up and snaps sooner with the large one. In the old Coral
Crab take, its body hurt Scout before the claw closed. The shell is safe
to touch. Claw damage now starts on the first closed frame.

On Hard the Coconut Crab dealt 4 damage at tick 106 from either side in
Lapita Voyagers. The Coral Crab dealt 2 at tick 83 from either side in
the Austronesian Islands. Scout jumped the Coconut Crab's snap and hit
at tick 149. A short hop let Scout hit the Coral Crab at tick 103.
Scout had full health at both counters.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_austronesian_islands \
  player target/coral-crab-response.png 864x486 --renderer plane \
  --player-at 2379,560.99994@40 --at-tick 64 --frames 20 --stride 3 --art-snapshot \
  --player-holds jump@75 --player-holds none@79 --player-holds left@86 \
  --player-holds none@97 --player-holds attack@101 --player-holds none@102
```

## Cave Lion, Clouded Leopard, and Smilodon

The Cave Lion drives its forepaws forward, then has a long landing.
The Clouded Leopard bounds sooner and backs away. Smilodon closes the
gap before it crouches. Its low pounce puts the bite after takeoff,
when it lowers its head and closes its jaws.

On Hard, all three dealt 4 damage from both sides. The Cave Lion hit
at tick 110 in Ice Age Europe. The Clouded Leopard hit at ticks 98
and 105 in Taiwan. Smilodon hit at tick 122 in Beringia. Scout jumped
their attacks and hit back at ticks 138, 121, and 149, respectively.
Scout had full health through every counter. The Medium takes show
the initial leap and the lower bite of Smilodon.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_beringia \
  player target/smilodon-response.png 864x486 --renderer plane \
  --player-at 1507,1191@40 --at-tick 101 --frames 20 --stride 3 --art-snapshot \
  --player-holds jump@111 --player-holds none@131 --player-holds left@133 \
  --player-holds none@139 --player-holds attack@147 --player-holds none@148
```

## Exploding and Dividing Mites

The mites rear back and close their mandibles into a short bite. The
Exploding Mite commits quickly. The Dividing Mite holds its tell longer.
Its halves recover faster. Only the closed mandibles deal damage while
the mites are alive.

On Hard, the Exploding Mite's bite took 2 HP from either side in the
Volatile Cache. The Dividing Mite took 2 HP from either side in the
Collider. Scout jumped the first Collider bite and hit at tick 118 at
full health. A separate strike killed the parent. The Medium take
shows two halves emerge, approach Scout, and bite.

In the Volatile Cache, Scout killed a mite at tick 59. The fuse burned
while the corpse slid away. Following the corpse cost 6 HP at tick 117
on Hard. Staying outside the blast kept Scout at full health through
detonation. The Medium take shows the fuse and burst.
The three `a_mite_becomes_its_finale_when_its_death_row_ends` integration
tests passed.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene volatile_cache \
  player target/mite-fuse.png 864x486 --renderer plane \
  --player-at 354.3657,466@40 --at-tick 49 --frames 28 --stride 3 --art-snapshot \
  --player-holds attack+aim_left@42 --player-holds none@43 \
  --player-holds left@74 --player-holds none@112
```

## Void Coliseum

### Void duelists

The Pointed Polygon draws its sword back and sends the point along
the lunge. The Pugnacious Polygon reaches with one hand and draws its
arm back during recovery. The Void fighters use the same poses as
their source fighters.

The lunge dealt 4 HP on either side of the swordsman on Hard. Scout
jumped it and landed a hit at full health. In the Coliseum, the
brawler can catch standing Scout, pummel him, and throw him down.
Scout can jump the reach and return with an aerial strike. In the
Wastes, Scout stepped away from the opening haymaker and returned
with a heavy strike. The brawler can also drop from above.
[Combat measurements and inputs](../../../dev/ambition_dev_measurements/summaries/void-duelist-combat-2026-12-12.md).

### Projectile Polygon

The Projectile Polygon's charge shot leaves at the height of the
charge light. The damage region follows the dark core. The image
keeps its shape at all charges.

On Hard, the charge shot dealt 2 HP to a standing Scout on either
side of the same ledge. Scout jumped the shot while moving in and
hit with the downward blade at tick 92 at full health.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene magical_void_coliseum player target/void-shot.png 864x486 \
  --player-at 774,1032@40 --at-tick 55 --frames 26 --stride 3
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene magical_void_coliseum player target/void-shot-counter.png 864x486 \
  --player-at 774,1032@40 --at-tick 58 --frames 19 --stride 3 \
  --player-holds jump+left@74 --player-holds jump+left+attack+aim_down@88 \
  --player-holds jump+left@89 --player-holds left@92 --player-holds none@97
```

## Unlit Void Star

The Unlit Void Star is a moving contact hazard. In the Void Wastes,
standing Scout lost 2 HP on contact at tick 86 on Hard. Scout jumped at
tick 77, moved left from ticks 83 to 102, and landed behind the star at
full health. The star kept moving along the floor.

## Shift Operator

The Shift Operator raises her key, turns it down, and sends four
chevrons along a sloped lane. Three samples of that lane supply the
strike. Her trailing plaques are safe to pass through.

In Shifting Checkout on Hard, the wave dealt 2 damage at tick 174 from
the right and at tick 171 from the left. Scout crossed behind the key
before it released and hit at tick 189 with full health. The Medium
take shows the key and chevrons reach Scout's height. When Scout crosses
behind her, the key and the live strike keep their direction until the
move ends. `a_live_attack_clip_keeps_the_strike_direction_when_the_body_turns`
checks the shared pose rule.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene math_shifting_checkout \
  player target/operator-response.png 864x486 --renderer plane \
  --player-at 665.8837,540.5739@40 --at-tick 138 --frames 24 --stride 3 --art-snapshot \
  --player-holds left@153 --player-holds none@168 --player-holds right@181 \
  --player-holds none@186 --player-holds attack@187 --player-holds none@188
```

## Saltwater Crocodile, Gharial, and Black Caiman

The saltwater crocodile holds a wide gape before the bite. The gharial
uses a quick snap with a small step. The caiman drives forward and
closes its shorter jaws. The tooth row supplies each strike for two
frames. The body and tail do no contact damage.

On Hard, a standing target took 4 damage from either side at tick 145
in Dong Son, tick 122 in Dhaka, and tick 128 in Amazonia. Scout swam
out of the Dong Son bite and hit at tick 197 with full health. Scout
jumped the other two bites and hit at ticks 146 and 150 with full health.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_dong_son \
  player target/crocodile-response.png 864x486 --renderer plane \
  --player-at 1598,592@40 --at-tick 120 --frames 31 --stride 3 --art-snapshot \
  --player-holds right@133 --player-holds none@155 --player-holds left@158 \
  --player-holds none@186 --player-holds attack@195 --player-holds none@196
```

## Hippo, Woolly Mammoth, and Indus Unicorn

The hippo lowers its jaw into the bite after a wide gape. The mammoth
plants a forefoot, keeps its trunk curled, and sweeps the front bend of
the tusk through Scout's lane. The unicorn paws the floor, presents
the horn tip, and lifts its head during recovery. Only the strike parts
deal damage. The unicorn keeps its painted outline and seal death row.

In Ishango on Hard, the hippo bit for 6 at tick 149 from either side.
In Ice Age Europe, the mammoth's tusk dealt 6 at tick 146 from the
right and 148 from the left. In the Indus Cities, the horn dealt 4 at
tick 127 from either side. Scout jumped each first strike and hit at
ticks 175, 183, and 155 respectively with full health. A short hop
over the mammoth cleared the low part of the sweep. Scout took the
last rising pose on the descent.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_ice_age_europe \
  player target/mammoth-response.png 864x486 --renderer plane \
  --player-at 1857,521@40 --at-tick 120 --frames 25 --stride 3 --art-snapshot \
  --player-holds jump@139 --player-holds jump+left@149 --player-holds jump@154 \
  --player-holds none@159 --player-holds attack@181 --player-holds none@182
```

## Cave Bear and Diprotodon

The cave bear rears, steps forward, and brings its paws to the floor.
The diprotodon rocks back, lowers its head, and shoves with its muzzle.
The mass of each animal gives it armor during the drive. Its recovery
leaves time for a return strike.

In Ice Age Europe on Hard, the bear's paws dealt 6 at tick 146 from each
side. The old attack first hit at tick 250 in the same setup. In Sahul,
the first revision of the diprotodon's head shove passed above Scout.
The lowered muzzle dealt 6 at tick 150 from each side. Scout jumped
the first strike and hit the bear at tick 177 and the diprotodon at
tick 183 with full health.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_sahul \
  player target/diprotodon-response.png 864x486 --renderer plane \
  --player-at 2085,541@40 --at-tick 126 --frames 25 --stride 3 --art-snapshot \
  --player-holds jump@140 --player-holds none@156 --player-holds right@161 \
  --player-holds none@170 --player-holds left@174 --player-holds none@176 \
  --player-holds attack@181 --player-holds none@182
```

## Water Monitor, Megalania, and King Cobra

The water monitor lifts its head and tail, then snaps with a short step.
Megalania opens its jaws high and lunges close to the floor. The cobra
spreads its hood, draws back, and drops into the fang strike. The tails
and bodies do no contact damage.

On Hard, the water monitor bit for 2 at tick 110 in Srivijaya, Megalania
bit for 4 at tick 105 in Sahul, and the cobra hit for 4 at tick 129 in
Angkor. Each hit from either side. Scout jumped the first attack and
hit during recovery at ticks 138, 133, and 160 with full health.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_angkor \
  player target/cobra-response.png 864x486 --renderer plane \
  --player-at 1326,536@40 --at-tick 103 --frames 24 --stride 3 --art-snapshot \
  --player-holds jump@112 --player-holds none@126 --player-holds left@130 \
  --player-holds none@140 --player-holds attack@158 --player-holds none@159
```

## Ninja duelists

The swordsman raises the blade over his far shoulder for the guard cut.
When he closes at speed, he draws the blade close and steps into a straight
thrust. The blade supplies each hit region. The dark, eye-band, and
blue-scarf forms share a move table and draw their own swords.

The part-based character kit publishes blade samples by clip name. It
keeps the standing hurtbox. The shared publication test checks that
the manifest contains the active shape and the empty frame.

All of the duelists can throw shuriken (`duelist_shuriken`): the free hand
goes up by the temple, then opens twice, and a star leaves each time. Only
the Blue Scarf does it by himself. His policy (`ninja_star_thrower`) holds
the middle distance, throws level, and cuts whoever comes inside.

Zorlack 65536 has a star of his own (`oni_windmill`, `zorlack_windmill`): as
wide as an arm, spun over his head for 0.66 s, thrown low. It goes out 230 px
and comes back to his open hand 1.40 s later, and it can hit once each way
for 2. He is rooted until he has it. The answers: a jump over it each way, or
over it once and at him. Closer than the star, he uses the cleaver. He is
last in Bamboo Pass (x 2060), on open ground, and an eye-band duelist has
his place on the lookout. In live takes, the star hit a Scout who stood
still at 170 px both ways, and two jumps cleared it.

In Edo on Hard, the guard cut dealt 2 at tick 79 from either side.
Scout stepped away and hit during recovery at tick 115 with full health.
In Bamboo Pass, the running thrust dealt 4 at tick 92 from either side.
With the normalized frame boundary fix (`cbda11de6a`), it dealt 4 at
tick 89 from either side. The same jump and return strike still worked.
Scout jumped it and hit at tick 113 with full health. Backing away on the
left also left a safe return. The right edge can drop Scout into a hazard.
In direct stage takes, both attacks hit at a requested 53 px and missed
at 130 px for each of the three forms.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene ninja_bamboo_pass \
  player target/duelist-thrust-response.png 864x486 --renderer plane \
  --player-at 734,799.1@40 --at-tick 68 --frames 24 --stride 3 --art-snapshot \
  --player-holds jump@76 --player-holds none@86 --player-holds left@92 \
  --player-holds none@98 --player-holds attack@111 --player-holds none@112
```

## Oni residents

The Blue Oni, Green Oni, and Oni Gatekeeper in the Hall of Fantasy
Creatures fight after provocation. The Blue Oni draws its fist back,
bends its knees, and punches at Scout's height. The Green Oni swings
its kanabo down. The Gatekeeper holds its kanabo high for a longer
warning before a heavier drop. The clubs have space to swing after
the oni backs away from a close target.

The fist and club heads supply the contact regions. A ground strike
can reach a shorter target at the full horizontal distance its move
defines. An oni can resume its strike after it lands.

On Hard, the first strikes took 4 HP for the Blue Oni, 4 HP for the
Green Oni, and 6 HP for the Gatekeeper. Each hit from either side.
Scout stepped away from the Blue Oni's fist and won at tick 263 with
60 HP. Against the Green Oni, Scout jumped the club, returned for a
hit at tick 212, and won at tick 285 with 60 HP. Scout stepped away
from the Gatekeeper's drop, closed the gap after each heavy hit, and
won at tick 363 with 60 HP.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/oni-resident-combat-review-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  hall_of_fantasy_creatures player target/oni-green-win.png 864x486 \
  --renderer plane --player-at 1644,3105.5@40 --at-tick 139 --frames 52 --stride 3 --art-snapshot \
  --player-holds left@45 --player-holds none@47 \
  --player-holds attack@52 --player-holds none@53 \
  --player-holds attack@81 --player-holds none@82 \
  --player-holds attack@110 --player-holds none@111 \
  --player-holds jump@161 --player-holds none@174 \
  --player-holds left@180 --player-holds none@188 \
  --player-holds aim_left+attack@195 --player-holds none@196 \
  --player-holds left@232 --player-holds aim_left+attack@252 --player-holds none@253 \
  --player-holds attack@283 --player-holds none@284
```

## Oni Leader

In Bamboo Pass, Zorlack used the fast stage jab as his first attack.
Scout took 6 damage on Hard two ticks after the start of the jab.
Zorlack now lifts his sword for an overhead cut from a planted stance.
When he runs to close the distance, he holds the blade low and cuts up
as he steps in. Each clip shows its own tell. Both cuts use sampled
blade geometry.

On Hard, the overhead cut dealt 8 at tick 97 from either side.
The rising cut dealt 6 at tick 96 from the approach to his left.
Scout stepped back from the overhead cut and hit at tick 117 with
full health. Scout jumped the rising cut and hit at tick 123 with
full health. In a complete fight from the right, Scout took one cut,
followed the leader to the left, and won at tick 229 with 52 HP.
The Smash stage uses his fighter jab, dash attack and aerial repertoire.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene ninja_bamboo_pass \
  player target/oni-rising-cut-response.png 864x486 --renderer plane \
  --player-at 1589,540.6@40 --at-tick 78 --frames 24 --stride 3 --art-snapshot \
  --player-holds jump@87 --player-holds none@104 --player-holds right@111 \
  --player-holds none@115 --player-holds attack@121 --player-holds none@122
```

## Macaques

The two macaques used to run through Scout on the grab. Body contact
sometimes dealt damage before the attack. The Japanese macaque now
crouches and gives a short, low reach. The rhesus crouches, makes a
short jump, and brings its hands down as it lands. The hand samples
cause the damage. The body can touch Scout safely.

On Hard, the low reach dealt 2 at ticks 82 and 83 on opposite sides
in Jomon. The jump dealt 2 at tick 90 from either side in Company Raj
and from the right on the Dhaka platform. Scout stepped back and hit
during recovery at tick 103 in Jomon and tick 115 in Company Raj and
Dhaka. Scout kept full health in each response. The rhesus stayed on
the platform through repeated jumps.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_company_raj \
  player target/rhesus-response.png 864x486 --renderer plane \
  --player-at 2588,558@40 --at-tick 63 --frames 25 --stride 3 --art-snapshot \
  --player-holds left@77 --player-holds none@88 --player-holds right@106 \
  --player-holds none@111 --player-holds attack@113 --player-holds none@114
```

## Llama and Taotie Spirit

Each actor used to draw a second glob in its attack clip. The projectile
that dealt damage started at the body. The release now shows a small
flash or drops at the mouth. One projectile leaves that point and
travels toward the point selected during the tell.

In the Andean Highlands on Hard, the llama fired at tick 98 and dealt
2 damage at ticks 103 and 108 from opposite sides. Scout jumped the
near llama's shot and landed a return strike at tick 124 with full
health. The second llama can shoot into the same lane.

In Shang Court, the Taotie Spirits start lower so Scout can see the
first tell from the floor. The orange shot dealt 2 damage at tick 126
from the left and tick 128 from the right on Hard. Scout jumped to the
first spirit and hit at tick 120 with full health. Only the two spawn
positions changed in the room.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_andean_highlands \
  player target/llama-response.png 864x486 --renderer plane \
  --player-at 1732,552@40 --at-tick 77 --frames 23 --stride 3 --art-snapshot \
  --player-holds jump@90 --player-holds jump+right@92 --player-holds right@100 \
  --player-holds none@109 --player-holds attack@122 --player-holds none@123

AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_shang_court \
  player target/taotie-response.png 864x486 --renderer plane \
  --player-at 1182.7365,552@40 --at-tick 72 --frames 24 --stride 3 --art-snapshot \
  --player-holds jump@94 --player-holds jump+left@96 --player-holds jump@115 \
  --player-holds none@116 --player-holds attack@118 --player-holds none@119
```

## Asian Black Bear

The old lunge carried the bear about 44 pixels past Scout in Jomon.
The bear now raises its near forepaw for a high swipe and follows
through low. Each active frame reads the shape of the drawn paw.
The lunge now ends about 18 pixels short in the same setup.

In Jomon and Silla, the first swipe dealt 4 at tick 127 on Hard from
opposite sides. In Joseon it dealt 4 at tick 123 from closer range.
Scout stepped back in Jomon and returned a hit at tick 148 with full
health. The cave bear's drop still dealt 6 at tick 146 in Ice Age Europe.

The first active sample now starts at its exact normalized frame
boundary (`cbda11de6a`). In Jomon the raised paw has a strike volume at
tick 121. It passes above grounded Scout. The lower sample reaches him.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_jomon \
  player target/moon-bear-response.png 864x486 --renderer plane \
  --player-at 1844,552@40 --at-tick 84 --frames 27 --stride 3 --art-snapshot \
  --player-holds left@111 --player-holds none@123 --player-holds right@132 \
  --player-holds none@143 --player-holds attack@146 --player-holds none@147
```

## Tanuki and Capybara

The tanuki raises its coat, springs low and brakes. Its cheeks and
muzzle carry the strike. On Hard in Heian and Meiji the first bound
dealt 2 at tick 117 from opposite sides. In Heian it stopped 34 pixels
short of stationary Scout after the hit. The old rush ended about
105 pixels beyond Scout. Scout jumped the bound and defeated the
tanuki with a return strike at tick 157 with full health.

The capybara lowers its head and takes a short step. Its muzzle carries
the headbutt. The capybara in Rio used to run off the promenade after
the first attack. It now stays on the floor through tick 420 in the
same setup. The first headbutt dealt 2 at tick 139 in Palmares and
tick 142 in Rio on Hard. Scout stepped out and hit at tick 162 in
Palmares. In Rio, Scout jumped and hit at tick 175. Both responses
left Scout at full health.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_heian \
  player target/tanuki-response.png 864x486 --renderer plane \
  --player-at 649,552@40 --at-tick 91 --frames 26 --stride 3 --art-snapshot \
  --player-holds jump@102 --player-holds none@120 \
  --player-holds attack+aim_left@140 --player-holds none@141

AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_palmares \
  player target/capybara-response.png 864x486 --renderer orthographic \
  --player-at 1004,552@40 --at-tick 110 --frames 24 --stride 3 --art-snapshot \
  --player-holds left@117 --player-holds none@131 --player-holds right@147 \
  --player-holds none@158 --player-holds attack@160 --player-holds none@161
```

## Sulawesi Warty Pig

The rush used to carry the pig through Scout. Body contact could
consume the hit before the attack reached Scout. The pig now paws the
ground, steps forward and hooks upward. The two strike samples follow
the tusk as it rises.

On Hard in Sulawesi, the hook dealt 4 at tick 84 with Scout on the
right and at tick 117 with Scout on the left. Scout cleared the hook
with a step back and hit at tick 116 with full health. A jump and
return strike defeated the pig at tick 125 with full health.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_sulawesi \
  player target/warty-pig-response.png 864x486 --renderer plane \
  --player-at 2129.625,552@40 --at-tick 57 --frames 24 --stride 3 --art-snapshot \
  --player-holds right@65 --player-holds none@80 --player-holds left@98 \
  --player-holds none@110 --player-holds attack@114 --player-holds none@115
```

## Hyena and Giant Moa

The hyena used to run through the target, and body contact could deal
damage before its jaws arrived. It now rocks back, drives with its
rear leg, and snaps. The strike follows the muzzle as the jaws close.
In the Cradle, Ishango, and the Southern Coast on Hard, the first bite
dealt 2 at ticks 141, 124, and 142. Scout cleared the bite and hit at
tick 165 in the Cradle and tick 150 in Ishango with full health.

In Aotearoa, the giant moa's old kick could pass above Scout while its
body did the damage. It now plants one foot, draws up the other and
kicks through a high and then a low pose. The toes carry the strike.
The first kick dealt 4 at tick 145 from either side on Hard. An early
jump landed in the second contact pose. Scout cleared both poses with
a later jump and returned a hit at tick 176 with full health.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_cradle \
  player target/hyena-response.png 864x486 --renderer plane \
  --player-at 1856,552@40 --at-tick 110 --frames 23 --stride 3 --art-snapshot \
  --player-holds left@121 --player-holds none@135 --player-holds right@149 \
  --player-holds none@161 --player-holds attack@163 --player-holds none@164

AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_aotearoa \
  player target/moa-response.png 864x486 --renderer plane \
  --player-at 760,552@40 --at-tick 103 --frames 30 --stride 3 --art-snapshot \
  --player-holds jump@133 --player-holds none@154 --player-holds right@157 \
  --player-holds none@164 --player-holds attack@174 --player-holds none@175
```

## African Grey Parrot and Haast's Eagle

Body contact used to deal damage before either bird struck. Each bird
now shows its wing tell before the dive. The parrot's beak carries
the short peck. The eagle reaches with both sets of talons. The
dangerous shapes follow the bill and feet in the active frames.

In Kongo on Hard, the parrot's first peck dealt 2 at tick 140 from each
side. Scout crossed the dive line and hit at tick 153 with full health.
In Aotearoa, the eagle starts 100 pixels lower so its tell fits in the
camera. Its first stoop dealt 4 at tick 179 from either side on Hard.
Scout crossed under its approach and hit at tick 200 with full
health. Only the eagle's height changed in the room.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_kongo \
  player target/parrot-peck-response.png 864x486 --renderer plane \
  --player-at 1378.309,455.816@40 --at-tick 95 --frames 27 --stride 3 --art-snapshot \
  --player-holds right@130 --player-holds none@140 --player-holds left@148 \
  --player-holds attack@151 --player-holds none@152

AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_aotearoa \
  player target/eagle-stoop-response.png 864x486 --renderer plane \
  --player-at 1166.0952,409.69608@40 --at-tick 63 --frames 49 --stride 3 --art-snapshot \
  --player-holds left@165 --player-holds none@179 --player-holds right@188 \
  --player-holds none@196 --player-holds attack@198 --player-holds none@199
```

## Howler Monkey and Asp

The howler holds its fruit through the windup and three release
frames. The projectile takes over at the hand and falls as it flies.
The asp slows its approach, raises its hood, and spits from its mouth.
Both lock their aim during the tell. Body contact no longer deals damage.

On Hard, the howler's first shot dealt 2 damage at tick 109 in the
Maya City and tick 85 in the Olmec Heartland. Scout jumped its shot
and hit it at tick 133 with full health in Maya City. The asp's first
shot dealt 2 damage at tick 138 in the Nile Valley and tick 132 in
Benin City. Scout jumped the spit, closed the gap, and hit the asp at
tick 155 with full health in the Nile Valley.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_maya_city \
  player target/howler-throw-response.png 864x486 --renderer plane \
  --player-at 1748,552@40 --at-tick 81 --frames 20 --stride 3 --art-snapshot \
  --player-holds jump@91 --player-holds right@108 --player-holds none@128 \
  --player-holds attack@131 --player-holds none@132

AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_nile_valley \
  player target/asp-spit-response.png 864x486 --renderer orthographic \
  --player-at 764.705,552@40 --at-tick 97 --frames 26 --stride 3 --art-snapshot \
  --player-holds jump@120 --player-holds right@141 --player-holds none@151 \
  --player-holds attack@153 --player-holds none@154
```

## Frigatebird

The frigatebird raises its wings in the tell, folds them in the dive,
and closes its bill during the strike. The open and closed bill poses
set the danger regions. A brush against the body does not deal damage.
The Nauru placement starts 220 pixels lower. The full tell is visible
above the floor. The placement keeps its identity.

On Hard the bill dealt 2 damage at tick 142 in Nauru from either side
and at tick 178 from the shore in Wayfinders. In Nauru, Scout crossed
under the bird and hit at tick 157 with full health. A step away and
return hit at tick 162 with full health.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_nauru \
  player target/frigatebill-response.png 864x486 --renderer orthographic \
  --player-at 1375.0242,552@40 --at-tick 65 --frames 36 --stride 3 --art-snapshot \
  --player-holds left@129 --player-holds none@142 --player-holds right@146 \
  --player-holds attack@155 --player-holds none@157
```

## Green Iguana

The iguana lifts its head and tail before the whip. Three regions follow
the end of the tail from above its head down to the ground. The iguana
recovers before it takes a short step back. Scout can pass the body
between strikes without taking damage.

On Hard, the whip first dealt 4 damage at tick 152 in First Maize and
at tick 147 in Maya City. Maya City previously dealt 2 damage by touch
before the first whip. Scout stepped out and hit during recovery at
tick 171 with full health in First Maize. An early jump landed in the
low end of the whip.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_first_maize \
  player target/iguana-whip-response.png 864x486 --renderer orthographic \
  --player-at 851,552@40 --at-tick 112 --frames 27 --stride 3 --art-snapshot \
  --player-holds left@138 --player-holds none@152 --player-holds right@154 \
  --player-holds attack@169 --player-holds none@171
```

## Silk Moth and Locust Swarm

The moth lifts its wings and then folds them as it dives head first.
Only the head pose supplies the strike. The locusts draw into a tight
cluster before they stream forward. The leading insects supply the
contact region. Lower placements in Yellow River and Mehrgarh put each
first warning in view. The two placements keep their identities.

On Hard the Yellow River moth's dive dealt 2 at tick 158 from either
side. Scout crossed under the strike and hit it at tick 175 with full
health. In Mehrgarh the swarm's first strike dealt 2 at tick 151. Scout
stepped out, returned and hit at tick 172 with full health. The swarm
also landed the strike in the Fertile Crescent.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_yellow_river \
  player target/moth-dive-response.png 864x486 --renderer plane \
  --player-at 733.2674,514.00464@40 --at-tick 68 --frames 38 --stride 3 --art-snapshot \
  --player-holds right@148 --player-holds none@160 --player-holds left@164 \
  --player-holds attack@173 --player-holds none@176

AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene history_mehrgarh \
  player target/swarm-stream-response.png 864x486 --renderer orthographic \
  --player-at 1090.4761,460.6615@40 --at-tick 77 --frames 35 --stride 3 --art-snapshot \
  --player-holds right@143 --player-holds left@154 --player-holds attack@170 \
  --player-holds none@174
```

## Driver Ants and Horse Archer

The front ants lift their heads, rush a short distance and close their
jaws. The first bites dealt 2 damage on Hard at tick 180 in Benin and
at tick 158 in Kongo. In Benin, Scout stepped back, returned and killed
the swarm at tick 223 with full health.

The Horse Archer draws, releases an arrow from the bow and lowers the
bow during recovery. The arrow hit at tick 99 on Hard in Kamakura.
Scout jumped the arrow and hit at tick 121 with full health. The horse
can also kick with a raised front hoof. The hoof landed for 2 damage
in Kamakura and on the Mongol Steppe, from opposite sides.

## Noodling

The bell draws its front noodles back before the dive. Two active
poses set the strike region at the ends of those noodles. Once the
noodles pull back, the bell climbs away. Body contact is safe between
strikes.

On Hard the snap first dealt 2 damage at tick 113 on the Durum
Terraces and tick 135 in the Noodly Belfry. Before the change the
Terraces take dealt the first damage by touch. Scout jumped across the
snap on the Terraces and hit at tick 131 with full health.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene noodle_durum_terraces \
  player target/noodling-snap-response.png 864x486 --renderer orthographic \
  --player-at 723.8628,715.438@40 --at-tick 92 --frames 20 --stride 3 --art-snapshot \
  --player-holds jump@101 --player-holds right+jump@106 --player-holds right@115 \
  --player-holds none@119 --player-holds attack+aim_left@129 --player-holds none@130
```

## Spaghetti Event

The Event winds its arrow-tipped strand across its face. It plants
its feet, cracks the strand, then pulls it back. The strike follows
the arrow from high to low. The loose strand and the body are safe
to touch outside the snap.

In the old Belfry take, Scout lost 2 HP to body contact at tick 64
on Hard. The first swipe arrived at tick 88, during hit immunity.
The new whip dealt 4 HP at tick 115 in the Belfry and at tick 113
on the Fizzuvius Slopes. It also hit from both sides in the Sandbox.
In the Belfry, Scout stepped away from the tip and hit at tick 144
while the strand pulled back. Scout kept full health through the hit.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene noodly_belfry player target/spaghetti-whip.png 864x486 \
  --player-at 323,1202@40 --at-tick 79 --frames 26 --stride 3 \
  --player-holds right@104 --player-holds none@114 --player-holds left@125 \
  --player-holds left+attack+aim_left@142 --player-holds left@143 --player-holds none@144
```

## Doodle Imp and Ink Wisp

The imp raises its arms and ducks before it scratches high and then
low. The imp can take turns in its group. The wisp swells before it
spits. Its ink drop has its own shape and flight, and its bite uses
the front of the body. Passive body contact deals no damage for either
enemy.

On Hard the leading imp's scratch dealt 2 damage at tick 100 in
Sketchbook Cliffs and at tick 136 in Inkfall Caverns. Scout stepped out
and defeated the leading imp at tick 118 with full health. In Inkfall
Caverns the ink first dealt 2 at tick 211 in the stationary take. Scout
stepped out of the locked shot, jumped back and hit the wisp at tick 220
with full health.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene art_sketchbook_cliffs \
  player target/doodle-imp-response.png 864x486 --renderer plane \
  --player-at 712.9689,936@40 --at-tick 68 --frames 24 --stride 3 --art-snapshot \
  --player-holds left@88 --player-holds none@101 --player-holds right@103 \
  --player-holds attack+aim_right@116 --player-holds right@117 --player-holds none@119

AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene art_inkfall_caverns \
  player target/ink-wisp-response.png 864x486 --renderer orthographic \
  --player-at 1829.6545,870.55524@40 --at-tick 173 --frames 25 --stride 3 --art-snapshot \
  --player-holds right@193 --player-holds none@206 --player-holds jump@207 \
  --player-holds left+jump@208 --player-holds attack+aim_right+jump@218 \
  --player-holds left+jump@219 --player-holds jump@220 --player-holds none@233
```

## Shared tactics in play

- The Raider, Forest Spearman and Goblin Brute use the same backstep. It
  also makes space to turn when a target crosses behind the body within
  its turn band. The solo Raider used to cut away from Scout in that
  position. It now backs up, turns, and lands the standing cut.
  `a_brute_that_backs_out_makes_room_to_turn` checks the decision.
  The spearman now selects a haft jab from standing range and a point
  thrust during pursuit. The brute commits to a shoulder check after a
  run or uses its armored maul from a planted stance. All three opponents
  climb the review room's lower step and land a strike on top.
  [Hard-mode takes](goblin-combat-progression.md#live-review).
- The Moor Scavenger keeps a level firing direction once it braces the
  gun-sword. Scout can cross behind the barrel during the warning and
  strike while the Scavenger recoils.
  [Moor shot and counter](goblin-combat-progression.md#scavenger-shot-lane).
- The Cave Dagger uses a cut when planted and a narrow thrust when it
  runs. Scout can retreat from the cut or jump over the thrust.
  [Cave Dagger takes](goblin-combat-progression.md#cave-dagger).
- The Frost Sword pauses just outside reach. It commits to a running
  cut or uses a short cut that keeps the blade forward as it steps back.
  [Frost Sword takes](goblin-combat-progression.md#frost-sword).
- The Desert Skirmisher draws a level arrow and holds that direction
  through release. It pushes with the bow at close range and steps
  back after contact.
  [Desert Skirmisher takes](goblin-combat-progression.md#desert-skirmisher).
- The Goblin Shaman casts a pulse inside a warning circle. Scout can
  step between the circle and the caster. The Shaman uses its staff
  when Scout is close.
  [Goblin Shaman takes](goblin-combat-progression.md#goblin-shaman).
- The Cave Dagger can thrust into the Shaman's ward lane. Scout jumped
  both hazards and landed a counter.
  [Paired review](goblin-combat-progression.md#cave-dagger-and-goblin-shaman-together).
- The Pipe Lookout uses a low kick when Scout is near and a blade thrust
  after closing the gap. Both give Scout time to move back into range.
  [Pipe Lookout takes](goblin-combat-progression.md#pipe-lookout).
- **Skirmisher notice: done 2026-11-10.** A skirmisher reads its profile's
  `tactics.notice_s` (`SkirmisherCfg::notice_s`). On first sight it stands
  and faces its foe for that long, without moving or shooting, then fights,
  and it notices again after it loses the foe. The beat goes through the same
  projection as every other controller (`Brain::is_noticing`: the `notice`
  row and the notice cue). The dilophosaurus is authored: `notice_s: 0.4` and
  its `enemy.dilophosaurus.notice` cue, a recipe it already had. Witness:
  `a_skirmisher_notices_its_foe_before_it_moves_or_shoots`.

  The pirate and ninja audit (2026-11-10) missed that the crew's sheets had
  had `notice` and `windup` rows since 2026-10-30; only the cues and the
  beat were missing. Since 2026-11-18 the crew's skirmishers notice: the
  raider, Iron Mary, the lookout and the navigator (`notice_s` 0.4, 0.5 and
  the rangers' 0.35; the hail `enemy.pirate.notice` and the heavy's bellow
  `enemy.pirate_heavy.notice`). Since 2026-11-18 the melee crew notice too:
  the strikers (the quartermaster and the cutlass viper, 0.35 s) and the
  brutes (Broadside Bess and Salt Annet, 0.5 s) moved from `Smash` to
  `MeleeBrute`, whose `MeleeTactics::notice_s` carries the beat. Their kit is
  one cutlass stroke, so `Smash` chose among nothing: measured from 200 px,
  the swing cadence is the same (a windup every 44 ticks) and the first
  windup comes sooner (110 vs 139 ticks for a striker, 158 vs 191 for a
  brute), after the beat. Their sight is now their aggro radius (`Smash`
  ignored it). The dojo's Shadow Duelist and Blue Scarf left the
  `melee_brute_striker` preset for the `ninja_duelist` profile (`MeleeBrute`,
  0.3 s, the shadow oni's alert as their cue). Witness:
  `the_crew_and_the_duelists_are_seen_and_heard_noticing_before_they_wind_up`.

  A `MeleeBrute` used to notice again after every swing and every stun: the
  shared AI holds its intent through a windup, strike, recovery or stun, and
  the brute read that as losing its foe. It loses its foe now only when the
  AI is idle or patrolling. The dojo's heavies (the Ninja Heavy, the Bruiser
  and the Wrestler) followed the same day: `notice` and `windup` rows, a
  grunt `enemy.ninja_heavy.notice`, and the `ninja_heavy` profile (0.5 s).
  The admiral needs no beat: every room that places it stands it still, and
  provoked it fights as `Smash`. The other skirmisher profiles have no
  notice art or cue yet and keep fighting on first sight.
  ENEMY-NOTICE.
- **Running attacks need an approach.** Holding in a band slows the
  body. The Enforcer can use its running kick after it leaves that
  band and closes the distance.
