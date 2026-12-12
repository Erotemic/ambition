# Goblin combat progression and fighter move selection

The Raider's cuts, the Forest Spearman's thrust and haft jab, and the
Brute's maul drop and shoulder check have live combat evidence. The
three roles can fight together. The fighter's ground smashes and aerials
use the contact poses of the blade or boot.

## Direction

Develop the challenging combat baseline first. Make each enemy's attacks useful,
readable and punishable. Tune reaction times, decision frequency, damage and
encounters for other difficulty levels after the challenging baseline is fun.
The platformer and the fighter use the same bodies, rig and attack authoring.
Do not maintain a simplified artwork library for the first enemy.

## Roles to develop

| Role | Threat | Response | Next experiment |
|---|---|---|---|
| Raider | Standing cut and running cut | Interrupt the load or evade the cut | Retreating slash |
| Pipe Lookout | Low boot kick and an advancing point thrust | Jump the kick or step out of the thrust and return | |
| Cave Dagger | Close cut and low running thrust | Step out of the cut or jump the thrust | [Paired fight reviewed](#cave-dagger-and-goblin-shaman-together) |
| Frost Sword | Advancing cut and a cut with a step back | Jump the advance or step out and follow the retreat | [Paired fight reviewed](#frost-sword-and-desert-skirmisher-together) |
| Desert Skirmisher | Level arrow and a bow shove with a step back | Jump the arrow or step out of the shove and follow | [Paired fight reviewed](#frost-sword-and-desert-skirmisher-together) |
| Shaman | Fixed ward pulse and a close staff knock | Step inside the marked circle or jump it. Step away from the staff | [Paired fight reviewed](#cave-dagger-and-goblin-shaman-together) |
| Moor scavenger | Level gun-sword shot after a planted aim | Jump past the barrel and follow the recoil | [Upper approach reviewed](#scavenger-from-the-mound) |
| Forest spearman | Running point thrust and standing haft jab | Leave the point's lane or step away from the haft | [Ledge pursuit and retreat](#forest-spearman-on-steps) |
| Brute | Armored maul drop and running shoulder check | Read the weapon or shoulder before choosing when to evade | Low sweep |
| Bruiser | Low stone-club sweep from a run and a close forearm check | Jump the low sweep or step out of the check | [Freight Yard and Sandbox review](#goblin-bruiser) |
| Fretjaw | Planted gavel rap after provocation | Step out of the rap, then strike during recovery | [Cantina review](#fretjaw) |
| Veteran swordsman (proposed) | Parry, riposte and a choice of cuts | Bait the defense; vary attack timing | Reuse shared guard and strike paths |
| Captain (proposed) | Mixed group pressure and strong individual moves | Manage space and isolate the leader | Shared coordination, not a goblin-only scheduler |

A rank is a set of capabilities, not just a health multiplier. The spearman
and brute can appear in parallel. Weapon, body and AI profile need not identify
the same rank. Retain all three Smash skins.

## Current pass

- The raider and forward tilt use the same sword-cut pose family.
- The Forest Spearman holds through the chamber, steps forward with the point,
  and keeps his feet in place during recovery. The 400/120/400 ms move clock
  matches the sprite. He grips the longer shaft with both hands. The point
  supplies the running attack's hit region. From a standing stance he turns
  the shaft and jabs with its cap. Scout can step out of the shorter lane.
- The brute raises the maul with both hands in the standing attack. In the
  running attack he keeps the maul back, lowers the armored shoulder, and
  rushes for 140 ms. The shoulder deals half the maul's damage. A hit can
  interrupt it during the tell or rush. Both attacks have a planted recovery.
- The fighter's selected tackle and dirt kick have dedicated clips. Keep the
  capture effect and the tackle's explicit body volume. Remove its blade VFX.
  Keep the dirt kick's non-damaging sand push independent of its foot strike.
- The fighter's flail starts behind the body, passes over the head, and
  finishes in front. Four adjacent windows read the knife's published
  regions and share one hit record. The recovery leap strikes upward
  with the raised blade. Both dives use the boot-first pose and a narrow
  region below the body. The full-meter dive spends the meter on entry.
- The fighter's forward tilt names the published `slash` row instead of the
  absent `attack_side` row. No move duration or damage was retuned in its RON.
- Blade and hammer head landmarks are shared by the artwork and attack-volume
  author. Include the active contact pose and the sweep between contiguous
  active frames, not the sweep from a non-active windup. Where a unique config
  binding supplies start/end markers, use those markers for the art volume.
  The kick uses the displayed foot placement, not a generic line from the knee.

## Goblin Bruiser

The Freight Yard foreman takes a step into a low club sweep from a run.
At close range he keeps the club back and checks with his free forearm.
The strike regions follow the stone and the bent arm.

On Hard, the sweep dealt 4 damage from both sides. The forearm dealt 2.
Scout jumped the sweep and struck after landing. In a close take,
Scout stepped back from the forearm and returned for a heavy strike.
Scout kept full health through both counters. The route from the Woods
through the Freight Yard also reached and defeated the foreman.
[Measurements and replay inputs](../../../dev/ambition_dev_measurements/summaries/goblin-bruiser-combat-2026-12-12.md).

## Fretjaw

The Cantina host walks and talks before provocation. In combat he
raises the gavel and warns with his free hand. His feet stay in place
through the rap. Scout can step clear and strike as he lowers the gavel.
On Hard the gavel hit from both sides. Scout stepped out of the strike
and defeated Fretjaw at full health.
[Measurements and replay inputs](../../../dev/ambition_dev_measurements/summaries/fretjaw-cantina-combat-2026-12-12.md).

## Forest Spearman on steps

The Spearman jumps onto the lower step and lands before he jabs.
He follows Scout onto the upper step and can jab there too. Scout
can step back on the upper step and return for a heavy strike.

After an unopposed jab near the west lip of the upper step, the
Spearman backs off the lip and falls to the step below. Check whether
his voluntary retreat can hold the floor while the target stays above.
[Inputs and measurements](../../../dev/ambition_dev_measurements/summaries/forest-spearman-steps-2026-12-12.md).

## Live review

- In `intro_moor` on Hard, Scout started at x 2038 or x 1930 on simulation
  tick 40. The original spear first hit at tick 252 from the east and
  missed from the west through tick 310. The revised spear hit at tick 84
  from the east and tick 86 from the west. From x 1995 it first steps
  back. No body-contact hit occurred.
- From x 2038, hold right on ticks 66 through 77, then left on ticks 88
  through 103. Attack left at tick 102. Scout takes no damage during the
  first thrust and hits the spearman at tick 104 during recovery.
- The Sandbox has one opponent each in `npc_review_raider`,
  `npc_review_forest_spear`, and `npc_review_goblin_brute`. Enter each
  room directly with `capture_scene`, or follow the east exit from
  `npc_review_kobold`. The same floor and platforms let Scout test both
  approaches under the same conditions. All three can hit a stationary
  Scout under the lower platform at `686,376@40`. The Forest Spearman
  also hit at the top of the Moor's east slope from `2108,520@40`.
- The workshop raid passed all four `the_raid_brute_takes_the_case`
  tests before and after the sword and maul changes. The first solo Raider
  run on Hard showed a body-contact hit at tick 110. The sword hit at tick
  117 was ignored during the resulting immunity. The revised running cut
  hit at tick 119 without an earlier body hit.
- From `394,376@40`, Scout starts behind the Raider and within its turn
  band. The revised Raider backs up, turns, and hits with the standing cut
  at tick 71. The previous Raider missed each standing cut through tick
  310 in this take.
- In the solo Raider room, Scout started at `538,376@40`. Hold right on
  ticks 110–117 and left on ticks 126–139. Attack left at tick 133.
  The running cut misses and Scout lands the recovery strike at tick 135
  with full health.
- In the solo Brute room, start at `538,376@40`. Jump at tick 88 and
  hold through 104 in the maul-only revision. Hold left on ticks 88–102,
  then attack right at 123.
  Scout lands behind the maul and takes 4 HP from the Brute at tick 140
  with full health. The unopposed maul deals 4 damage on Hard from each
  side.
- At the same Brute start, an attack left at tick 58 stops the maul during
  its tell. An attack at tick 66 also removes 4 HP, but the Brute keeps
  the maul in motion and hits Scout at tick 107. Scout also interrupted
  the Raider's running cut and the spearman's thrust before contact.
- With both attacks, the Brute first uses the shoulder from `538,376@40`
  and first uses the maul from `522,376@40`. The spearman still lands the
  running thrust at ticks 84 and 86 in the Moor. From `410,376@40` in the
  review room, the standing haft jab first hits at tick 59.
- From `1995,518@40` in the Moor, the spearman steps back and lands
  the haft jab at tick 67 on Hard. The scavenger pair further east can
  enter the same fight if Scout leads the spearman off the mound.
  Body contact from a scavenger took 2 HP at tick 154.
- From the same haft setup, hold right on ticks 51–58 and left on ticks
  61–76, then attack left at 69. The jab misses and Scout hits at 71 with
  full health. From the shoulder setup, hold jump and left on ticks 74–90
  and attack right at 103. Scout crosses the rush and hits at 108 with
  full health. From the maul setup, hold jump on ticks 65–82 and left on
  ticks 67–80, then attack right at 108. Scout hits at 125 with full health.
- With Scout on the lower step at `686,304@40`, all three opponents
  jump up to it and land a strike. First contact is at tick 241 for the
  Raider, 234 for the spearman, and 265 for the brute.
- All four raid-brute story tests passed. They cover the case transfer
  during normal play and after a skip with rewind enabled. In the normal
  Workshop replay, the raiders started planted cuts at ticks 737 and 749
  and a running cut at tick 814.
- In the Hard Workshop replay, Scout moved left for 26 ticks after the
  Brute entered. The Brute started a shoulder check at tick 1201, hit Scout
  for 2 HP at tick 1221, and used a planted maul on the next approach.
- The west Moor pair used to fire on tick 62 and damage Scout on body
  contact. Each scavenger now braces for half a second and fires one shot
  down its committed aim lane. On Hard, the first shot hit for 4 HP on tick
  82. Scout jumped over the lane and dealt 4 damage to the lead scavenger
  at tick 114 while still at full health. The plane and orthographic takes
  show the gun at the far hand during the aim and discharge. The held
  gun-sword supplies the projectile and firing clock.
- From `2410,616@40`, Scout jumped over the eastern scavenger. The
  gun-sword stayed aimed left when its wielder turned right. The
  shot traveled left at tick 91. Scout hit at tick 93 with full health.
- The Sandbox group room starts the Raider on the floor to the left,
  the spearman on the lower step, and the brute on the floor to the
  right. The group reaches Scout under the step on Hard. The Raider's
  running cut first hit at tick 128 from `525.87244,376@40`.
  Scout stepped out and hit the Raider at tick 143 with full health.
  From `610,381@40`, Scout cleared the haft and hit the spearman at tick
  163 with full health. The brute used its shoulder and its maul in the
  same group take. Both side exits between the group room and the solo
  Brute room loaded the next room.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene intro_moor player target/moor-pair.png 864x486 \
  --player-at 744,616@40 --at-tick 53 --frames 28 --stride 3 --art-snapshot \
  --player-holds jump@64 --player-holds left+jump@67 --player-holds left@78 \
  --player-holds none@83 --player-holds attack+aim_left@97 --player-holds none@98
```

Use this take to inspect the spear point with the strike overlay.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene intro_moor player /tmp/spear.png 864x486 \
  --player-at 2038,520@40 --at-tick 64 --frames 23 --stride 3 --combat-overlay --art-snapshot
```

To review the group, take the east exit from `npc_review_goblin_brute`
or enter the group room directly.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_goblin_group \
  player target/goblin-group-response.png 864x486 --renderer orthographic \
  --player-at 610,381@40 --at-tick 112 --frames 22 --stride 3 --art-snapshot \
  --player-holds right@140 --player-holds none@149 --player-holds left@154 \
  --player-holds attack+aim_left@161 --player-holds left@162 --player-holds none@170
```

To review the shoulder check and Scout's jump over it, use this take.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene npc_review_goblin_brute player /tmp/shoulder.png 864x486 \
  --player-at 538,376@40 --at-tick 64 --frames 27 --stride 2 --art-snapshot \
  --player-holds left+jump@74 --player-holds none@91 \
  --player-holds attack+aim_right@103 --player-holds none@104
```

Scout also advanced against the group with the moving blade string.
From `247.8724,376@40`, Scout held right on ticks 44–80 and pressed
attack on ticks 55, 72, 89 and 106. The Raider took hits at ticks 57
and 113 and hit back at tick 99. The Spearman reached Scout at tick
230 after Scout held his position.

### Scavenger shot lane

In the west pair, the second Scavenger once aimed left but fired up and
right when Scout crossed close to it. The Scavenger now locks a level
direction. The held gun and the sword use that direction through release.
The gun still kicks the Scavenger away from the shot.

On Hard, the second Scavenger hit stationary Scout for 4 HP from each
side. From `848,616@40`, Scout jumped behind its gun during the warning.
The sword traveled right at tick 122. Scout hit the Scavenger at tick 140
with full health. The plane take shows the escape and counter. The
orthographic take shows the sword hit Scout at floor height. Scout
defeated both west Scavengers at full health by crossing the shots
and following their recoil. The last hit was at tick 512 on Hard.
The gun-sword follows the hand during the defeat pose.
[Combat measurements and full replay](../../../dev/ambition_dev_measurements/summaries/moor-scavenger-shot-lane-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  intro_moor player target/scavenger-lane.png 864x486 \
  --renderer plane --player-at 848,616@40 --at-tick 84 --frames 35 --stride 3 \
  --player-holds jump@89 --player-holds left+jump@90 --player-holds jump@109 --player-holds none@110 \
  --player-holds aim_left+attack@123 --player-holds none@124
```

#### Scavenger from the mound

Scout descended the east slope and jumped over the first sword. Scout
followed the Scavenger's recoil and hit it at tick 130. The Raider
landed a cut at the same tick. Scout kept 58 of 60 HP in the Hard take.

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  intro_moor player target/scavenger-upper-approach.png 864x486 \
  --renderer plane --player-at 2300,590@1 --at-tick 36 --frames 41 --stride 3 \
  --player-holds right@34 --player-holds none@68 \
  --player-holds jump@77 --player-holds right+jump@78 \
  --player-holds right@93 --player-holds none@100 \
  --player-holds aim_right+attack@113 --player-holds none@114
```

### Cave Dagger

The legacy kit stood still when the Sandbox placed it as an enemy. The new
combat profile closes to dagger reach and can climb the lower step. The
standing cut damages on the forward blade pose. The running thrust keeps
its narrow contact lane until the front foot stops.

On Hard, the thrust dealt 2 HP at ticks 98 and 73 from opposite sides.
The planted cut hit at tick 59. Scout stepped out of the cut and hit at
tick 71 with full health. Scout also jumped the thrust, hit at tick 140,
and defeated the Cave Dagger at tick 206 with full health.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/cave-dagger-combat-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_cave_dagger player target/cave-dagger-clear.png 864x486 \
  --renderer plane --player-at 500.69452,376@40 --at-tick 78 --frames 49 --stride 3 \
  --player-holds left+jump@90 --player-holds jump@102 --player-holds none@108 \
  --player-holds aim_right+attack@123 --player-holds none@124 \
  --player-holds right@173 --player-holds none@185 --player-holds aim_right+attack@189 --player-holds none@190
```

### Frost Sword

The legacy kit stood still when the Sandbox placed it as an enemy.
The new combat profile pauses outside sword range, then closes. It
advances with a running cut. At close range it swings and steps back
without turning away. Both moves use the published blade poses during
contact.

On Hard, the advance hit from both sides. The retreating cut dealt
2 HP at tick 71 from both sides and left room for Scout to step in.
Scout stepped out and hit at tick 116 with full health. In a second
take, Scout jumped the advance, hit at tick 158, and won at tick 245
with full health. The Frost Sword also climbed the lower step and hit
Scout on it.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/frost-sword-combat-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_frost_sword player target/frost-sword-clear.png 864x486 \
  --renderer plane --player-at 552,376@40 --at-tick 95 --frames 60 --stride 3 \
  --player-holds left+jump@108 --player-holds jump@120 --player-holds none@126 \
  --player-holds aim_right+attack@141 --player-holds none@142 \
  --player-holds aim_right+attack@228 --player-holds none@229
```

### Desert Skirmisher

The legacy Skirmisher stood still in the Sandbox fight. The current
Skirmisher plants its feet, draws the bowstring to its rear hand, then
fires along a level lane. At close range it pushes with the bow and
steps back. Scout can step out of the push and strike during the
retreat. The shove starts contact when the bow comes forward.

The shot leaves the side where the draw started. If Scout crosses the
archer before release, the arrow still leaves the bow on that side.
The draw, release and recovery use one move clock.

On Hard, Scout stepped out of the shove and hit on tick 80. Scout
then jumped the arrow and defeated the Skirmisher on tick 217 with
full health.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/desert-skirmisher-combat-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_desert_skirmisher player target/desert-skirmisher-clear.png 864x486 \
  --renderer plane --player-at 503,376@1 --at-tick 20 --frames 71 --stride 3 \
  --player-holds right@22 --player-holds none@33 --player-holds left@37 --player-holds none@55 \
  --player-holds aim_left+attack@63 --player-holds none@64 --player-holds left@156 \
  --player-holds left+jump@164 --player-holds none@174 \
  --player-holds aim_left+attack@200 --player-holds none@201
```

### Frost Sword and Desert Skirmisher together

The room east of the Desert Skirmisher puts the Frost Sword in front
of the archer. Both Goblins engage when Scout starts at x335. The
Frost Sword hit a stationary Scout on tick 87. The first arrow
reached Scout on tick 101. Scout jumped both attacks and hit the
Frost Sword on tick 136 with full health. A second arrow hit on
tick 167 when Scout stayed in place after the counter.
The Hard headless take defeated both Goblins with 47 of 60 HP.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/desert-skirmisher-combat-2026-12-12.md#paired-fight).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_frost_and_bow player target/frost-and-bow-counter.png 864x486 \
  --renderer plane --player-at 335,376@1 --at-tick 65 --frames 46 --stride 2 \
  --player-holds right+jump@80 --player-holds right@92 --player-holds none@93 \
  --player-holds aim_left+attack@119 --player-holds none@120
```

### Cave Dagger and Goblin Shaman together

The room east of the Dwarf Guard places the Cave Dagger in front.
From the west, Scout can jump the dagger and then step between the
Shaman and its marked ward. A closer start makes the dagger and ward
threaten the same lane within three ticks. Scout jumped both and landed
a counter on the Shaman.

In the full Hard take, Scout hit the Cave Dagger first, stepped past the
ward to hit the Shaman, then finished each Goblin with a second heavy
strike. The Dagger fell at tick 254 and the Shaman fell at tick 320.
Scout kept 58 of 60 HP.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/dagger-and-ward-combat-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_dagger_and_ward player target/dagger-and-ward-clear.png 864x486 \
  --renderer plane --player-at 335,376@1 --at-tick 37 --frames 101 --stride 3 \
  --player-holds right+jump@49 --player-holds right@61 --player-holds none@62 \
  --player-holds attack+aim_left@87 --player-holds none@88 \
  --player-holds right@165 --player-holds none@182 \
  --player-holds attack+aim_right@184 --player-holds none@185 \
  --player-holds attack+aim_left@237 --player-holds none@238 \
  --player-holds right@288 --player-holds none@299 \
  --player-holds attack+aim_right@303 --player-holds none@304
```

### Pipe Lookout

Under-Town Pipes uses a lookout with the original Goblin's sword
and rig. The lookout plants one foot to kick low or brings its
blade forward for a short advance. It pauses outside the player's
reach, then returns to that distance after a strike.

The original Goblin dealt 24 HP with its charged swipe on Hard.
The new attacks each deal 2 HP. Scout can jump over the kick or
move out of the thrust and return for a heavy strike. Scout
defeated the lookout at tick 170 with 60 HP. The lookout turns
on the east bank when Scout crosses from the raised stone.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/pipe-lookout-combat-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  under_town_pipes player target/pipe-lookout-clear.png 864x486 \
  --renderer plane --player-at 1432,456@1 --at-tick 28 --frames 53 --stride 3 \
  --player-holds left@59 --player-holds none@69 \
  --player-holds right@75 --player-holds none@84 \
  --player-holds attack+aim_right@85 --player-holds none@86 \
  --player-holds right@136 --player-holds none@152 \
  --player-holds attack+aim_right@153 --player-holds none@154
```

### Goblin Shaman

The Shaman raises its staff and marks a circle above the floor. The
Shaman stays in place while it casts. The ring lights up when the
ward can hit. At close range the Shaman uses a staff knock with a
short reach.

On Hard both attacks hit from either side. Scout can step inside
the circle, jump across it, or interrupt the cast before it pulses.
Scout stepped inside, hit on tick 96, and won on tick 168 at full
health. The Shaman could also climb the lower step and land a staff
hit on top.
[Combat measurements](../../../dev/ambition_dev_measurements/summaries/goblin-shaman-combat-2026-12-12.md).

```bash
AMBITION_SPRITE_WATCH=0 AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_goblin_shaman player target/goblin-shaman-clear.png 864x486 \
  --renderer plane --player-at 584,376@1 --at-tick 47 --frames 45 --stride 3 \
  --player-holds left@58 --player-holds none@71 --player-holds aim_left+attack@79 --player-holds none@80 \
  --player-holds left@139 --player-holds none@148 --player-holds aim_left+attack@151 --player-holds none@152
```

## Fighter review

The Raider skin's low cut hit the robot for 3 damage on action tick
4 from 22 px ahead. It cleared the robot at 44 and 65 px. The low
cut has one short contact window. The larger directional smashes
and aerial sweeps use separate windows for their contact poses.

The flail contacts the target at 0.10 seconds from 37 units behind, and
at 0.183 seconds from 36 units ahead. It misses at 64 units ahead. All
three skins give the same result. Against the robot, the Raider skin
deals 7 damage once at every contact distance, including a target placed
2 units from the fighter. The rising leap reaches the target above the
fighter for all three skins. The full and empty meters each produce a
successful dive hit on the stage. The full-meter branch spends 60.
The Smash suite on `d71b61da1b` passed 18 unit and 62 integration tests.

The forward air starts its cut high and follows through low. Each
contact region opens on its own pose. A Medium home-clock take hit
Scout once on frame 3. In Smash, all three skins dealt 6 damage once
at `30,-52`. They missed at `30,-38` and `76,-48`. See
[movement attack clocks](goblin-movement-attacks.md#authored-contact-clocks).
The forward cut, rising cut, and low kick also use their active poses
for contact. The rising cut reaches a target ahead and above, where the
former sweep missed. All three skins give the same results.

The ground smashes use one blade region per contact frame. The forward
chop now hits the grounded target at `(42, 0)` for 16. The rising smash
hits above the Goblin at `(2, -26)` for 15. The low smash hits in front
at tick 61 and behind at tick 64 for 14 in the same test setup. It used
to hit on either side at tick 61. These results agree across all three
skins. The rear cut launches away from the Goblin. See
the [ground smash clocks](goblin-movement-attacks.md#ground-smashes).

The neutral spin, back kick, upward cut, and downward stomp each hit
through their own contact poses. The back kick and downward stomp
miss targets outside their lanes. All three skins gave the same result
on the stage. See the [aerial takes](goblin-movement-attacks.md#aerial-attacks).

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/moveset_takes --characters goblin --skin goblin_raider \
  --target player_robot_v3 --verbs special --target-offsets '36,0;-37,0;2,0;64,0' --out /tmp/flail.json
AMBITION_QUALITY_PROFILE=medium target/debug/moveset_render --character goblin --skin goblin_squat \
  --verb special_air_down --target-offset 12,6 --frames 24 --stride 2 --overlay off --out /tmp/goblin-dive
AMBITION_QUALITY_PROFILE=medium target/debug/moveset_takes --characters goblin --skin goblin_raider \
  --target player_robot_v3 --verbs attack_air_forward --target-offsets '30,-52;30,-38;76,-48' --out /tmp/goblin-chop.json
```

## Selected attacks

Use the standing and running attacks for each platformer role. The
solo and group takes cover the Raider's approach, the spearman's
point and haft, and the brute's shoulder and maul.

The three Smash skins share one fighter. The selected specials are
the scrap flail, headlong charge, scramble leap, dirt kick, and
dive stomp. The alternate shiv lunge, rock toss, and play-dead clips
remain available for experiments.

## Remaining work

- When a strike pose or contact clock changes, use the debug volumes
  to check each active window. The runtime samples sheet geometry at
  the start of each window. The windows of one swing share its hit record.
- Alternate-facing publication and anatomical chirality migration
  follow the [directional anatomy plan](../engine/directional-anatomy-and-chirality.md).

## Acceptance checks

- All active contact frames draw the damaging part within the volume. No damage
  volume covers the end of windup just because a visual trail begins there.
- Whiffs are punishable. Facing, weapon grip, support feet and recovery remain
  readable. Use shared pose and IK systems.
- A spear threatens a narrow lane; a maul threatens a larger vertical arc; a
  tackle grabs with its body, not a blade; sand pushes without a second hit.
- Each enemy can be fought on both sides, near a ledge, under a platform and in
  a group. No unexplained passive contact damage on the new spear fighter.
- Test the hard-mode baseline with Scout and without Dennis. Retain the existing
  story tests and full fighter movement vocabulary. Test selected moves with
  all three skins, generated volumes, part atlases and actual runtime playback.
