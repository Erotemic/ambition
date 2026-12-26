# Character combat quality and coverage

**State:** active product campaign. The maintainer reports that
many characters do not attack when provoked, or attack with a red cone instead
of convincing art. This page owns the NPC-KIT-1/2 follow-through and the
broader attack-quality pass. The 2026-12-07 [Smash combat quality campaign](../demos/smash-combat-quality.md)
precedes broad creature attack production. Small urgent missing-kit or
missing-depiction fixes can proceed. Use proven fighter mechanics and the
shared review loop in the later family batches; keep the home encounter
acceptance on this page. GNU-ton's actual fighter duel and reuse of Alice's
chargen motion on a new playable Fia are early campaign proofs. Do not
wait for full roster polish before applying improvements to Ambition. The
[early attack coverage and spacing slice](../demos/smash-combat-quality.md#41-attack-coverage-and-engagement-spacing-fq1-priority)
owns the shared investigation: use its proven contact regions, motion and
spacing fixes under home rules, with actual creature anatomy and counterplay.

**Evidence:** static review of the supplied Ambition source archive
`ddaf4c617e3f` (2026-12-06). The archive can omit generated products. See the first vertical slice for live Ambition evidence and the prepared
roster report.

Related owners: [enemy patterns](enemy-patterns.md), [goblin combat](goblin-combat-progression.md),
[robot combat feel](robot-combat-feel.md), [combat model](../engine/combat-model.md),
[expressive moves](../engine/expressive-move-capabilities.md),
[body action execution](../../systems/body-action-execution.md),
[fighter brain](../engine/fighter-brain.md),
[render, animation and VFX](../engine/render-animation-and-vfx.md),
[rigged animation](../engine/runtime-rigged-sprite-animation.md),
[moveset observatory](../moveset-inspector.md), and
[actors, brains and content](../../systems/actors-brains-and-character-content.md).

## The first salt mine rat

**Defense fixed in `0ab3944a98` and `26dddcdd02`.** Sir Cumference could
not select Compass Sweep. The attack now matches his action set and the
party reacts sooner. In a controlled [Act Zero](act-zero.md) encounter in
`intro_salt_run`, the first rat bit Duckworth. Sir Cumference turned and
killed it. All five survived without help from Scout.

Check the party on the outward and return trips with ordinary threats.
Keep real damage and death possible. With an injured or missing member,
check aid, retreat, regrouping, travel after reload and later invitations.
Release a fallen traveler's claims. Do not restore a dead resident to fill
an empty place or report success for the whole party. Keep the departure
bear's survival rule local to that fight.

## Fia's rotational techniques

Give Fia the same stance and weight transfer before and after the Void.
Start with a planted foot. Turn the hips and shoulders, then let the hand,
foot, or held opponent follow the turn. Use effect arcs to show the path
and release. Base Fia uses the red of her headband. Void forms add
stronger effects to the same technique.

Sweep the Bench starts close and low. As Fia turns over the lead foot,
the second contact reaches farther and sends the target outward. Use this
move to check that the contact changes with the turn. Develop a backward
throw that releases behind her and a timed redirect that changes the
direction of incoming motion. Give each a distinct use in play. Keep the
same timing, reach, and damage for each Smash look.

Sofia's work on rotations gives the techniques their structure. Oiler
(Euler) teaches Fia the wider mathematics. Show her skill before she
learns to use the Void. See `ambition_story/docs/storylines/characters/fia-family.md`.

## Resume the fantasy roster review

1. Review the rest of the dragon family in its own terrain. Use the
   Sandbox step for the Wyvern and Hydra and open water for the Sea
   Serpent. Check that changes in height give each body a useful choice
   of attack. Retest the Giant Spider and Loom Spider only if related
   wall, ceiling, or anchor behavior changes.
2. Use the authored fantasy rooms and the prepared roster to find the
   next bodies with missing or weak combat behavior. Use
   [Enemy patterns](enemy-patterns.md) to locate the existing live
   takes. Check each creature's intended response, attack range and
   recovery. Record new live evidence in the family section below.

For each selected creature, record a hit and a full-health response with
Scout on Hard. Use Medium for a rendered warning, contact, and recovery
sequence. When a room controls the encounter, test there as well as in
the Sandbox. Keep renderer and Cargo jobs bounded in memory, and run
one Cargo writer per target. The roster review stays open until the
combat-capable fantasy characters meet the checks in section 7.

## 1. Product goal

A character's attacks must express what the character is and what it can do.
The player must be able to see the threat, learn how to avoid it, and exploit
its recovery. The same body must use the same capability whether an NPC brain,
a human, a fighter brain, or a scripted controller drives it. A peaceful
blacksmith can defend himself without becoming an enemy on sight. A bull
should lower its horns and charge, not emit a red wedge from its torso. A
refrigerator should open its door and release cold air, not swing a sword.

A small, well-authored kit is sufficient for an ordinary person. An enemy
needs a distinct encounter pattern. A recurring rival or boss can have a much
larger vocabulary. Do not fill a fixed number of fighter slots for every
species. Do not make all characters attack: a dummy, harmless pet, fleeing
prey animal, passive machine or scripted display can have different intended
responses. Some can defend or escape without doing damage.

The measure of progress is a better fight in Ambition, not a larger moveset
file, an increased number of green tests, or the percentage of characters
with an attack-VFX sheet.

## 2. What the current source tells us

A static scan of the catalog's top-level character rows finds 374 buildable
rows (a locomotion or locomotion-preset field), 83 of those explicitly select
`default_action_set: "peaceful"`, and 28 name an `attack_vfx` sheet. These
counts are a starting point, not counts of broken attacks. The catalog also
has rows that are not buildable; forms, seating policies, held gear, admitted
techniques, prepared defaults and aliases can change the effective answer.
The scan did not resolve any of those. A sheet reference does not prove that a
particular strike emits a valid effect. Its absence does not prove that a
physical attack has no visible art.

| Observation | Source owner | Meaning |
| --- | --- | --- |
| A peaceful action set has no attacks. | `crates/ambition_characters/src/brain/action_set/mod.rs` | This is a capability declaration, not a statement of whether an actor wants to fight. Preserve the valid no-attack case. |
| Provocation changes disposition and installs the resolved provoked mind on the existing body. | `crates/ambition_platformer2d_actor/src/body/actors/provoke.rs` | It reads the live repertoire. It does not give a body new attacks, change its health pool or change its faction. No resolved policy means no provocation. |
| The repertoire combines the identity kit, worn equipment and hand. | `crates/ambition_characters/src/repertoire.rs` | `ActionSet` and `ActorMoveset` come from one fold. A held item can replace attack verbs. Inspect the effective pair, not just one RON field. |
| Rally checks for an attack kit and a provoked policy before it recruits a peaceful NPC. | `crates/ambition_platformer2d_actor/src/body/rally.rs` | A missing kit can also prevent an ally from helping. A nonempty move table is only a coarse indication of an offensive option. |
| Moves have a clip, windows, gates and events. | `crates/ambition_entity_catalog/src/lib.rs` | `MoveSpec`, `MoveWindow` and `HitVolume` already express most of the proposed attacks. Use the ordinary move runtime. |
| A clip can resolve through its fallback chain. A notice or windup can pin another row. | `crates/ambition_sim_view/src/anim_index.rs`, `crates/ambition_combat/src/telegraph_rows.rs` | A named attack can play while the actor draws a generic pose or an idle fallback. Inspect the selected row and its clock. |
| The pale swoosh is production fallback art, separate from the debug overlay. | `crates/ambition_render/src/rendering/unauthored_volumes.rs` | It draws a live body-anchored strike while the strike has no available depiction. |
| `DepictedByOwner` already describes one strike. | `crates/ambition_combat/src/strike.rs` | Boss conduct paths and native hit volumes use this marker. |
| A volume's `vfx` tag emits a slash message from the resolved hitbox. The message identifies the live strike. | `crates/ambition_combat/src/moveset/mod.rs`, `crates/ambition_render/src/rendering/slash_visuals.rs` | A prepared slash can cover its own strike. Other strikes from the same body keep their fallback. |

Examples of buildable rows with a peaceful kit in the original scan include
`cyclops`, `troll`, `kobold_spearman`, `kobold_shaman`, `dwarf_guard`, `sphinx`,
`kappa`, `kitsune`, `mechanical_bull`, `train_robber`, `card_shark`, `cactus_cat`
and `snake_eyes`. Their default disposition and intended combat behavior are
separate questions. The drake, dragon and other dragon forms already have
body-specific moves in `assets/data/movesets/dragon_family.ron`; their next
improvement can be depiction, vertical coverage or attack selection rather
than the addition of a generic kit. The refrigerator's `cold_blast` is an
existing timed, directional melee volume. It does not need to become a
projectile merely to have cold-air artwork.

## 3. Design rules for a good attack

### 3.1 Author the fight before the attack

For each character, first describe its intended response to danger and its
way of fighting. A useful short description names the following:

- Intent: initiates, defends, helps allies, flees, or deliberately does not
  fight. This is design intent, not a new mandatory catalog field.
- Threat: what body part, weapon or force can harm a foe? At what height and
  distance? What space can the opponent safely occupy?
- Choice: what causes it to commit, switch attacks, reposition, or disengage?
- Tell and answer: what can the player see or hear before contact? Can the
  player step back, jump, duck, interrupt, block or move behind it?
- Cost: what makes a missed or completed attack punishable? What happens at
  a ledge, on landing, on interruption or if the target moves away?

Use the established notice, space, telegraph, attack and recover cycle from
[enemy patterns](enemy-patterns.md). Not every attack needs a long stationary
windup. A quick defensive jab can be short. A devastating charge needs a
stronger tell and a larger commitment. An idle animal can startle and flee.
Do not create enemies that differ only in health and damage.

### 3.2 Pose and physical action first

Start from the character's actual anatomy and equipment. Reuse the sprite
renderer motion, IK, rig, held-item, landmark and part-painting primitives.
Prefer an expressive existing row or a variant of a shared motion over a new
standalone animation system. Customize joint range, grip, foot placement,
body twist, silhouette, reach, pace and follow-through for the body. A shared
skeleton is not a reason for every character to perform an identical attack.

The artist should be able to identify at least an anticipation pose, the
point of greatest threat, and a recovery pose in a rendered strip. During a
punch, the shoulder and hips turn, the fist extends, and the other arm
balances the body. A kick uses a support foot. A bite visibly closes jaws.
A spear thrust uses a grip that stays connected to the shaft. A heavy hammer
has a weight shift, an impact and a slower return. A charge has a readable
acceleration and a stop or turn cost. A magical caster shows where the effect
starts, not just a floating effect at the target.

Author in code and publish through the existing sprite pipeline. Keep the
rig, component poses, frame anchors, source coordinate system, chirality and
part ordering as existing authorities. Do not bake a combat effect into idle
art. For a temporary prototype, a baked attack clip can be useful if the
current runtime and publication path support it; keep the normal part-based
path as the preferred production form. Inspect both facings at actual gameplay
scale, not only large turnaround sheets. A mirror is not a cure for an
incorrect asymmetric grip.

### 3.3 Make the native timeline describe the action

Use `MoveSpec` windows and events for one attack occurrence. The move's clip
phase, active window, motion events, launch, recovery and permitted cancels
must agree. Use the owner's proper-time clock. A brain's earlier decision to
prepare an attack is not the same event as the move's Startup. A global
`windup` row must not hide the distinct tell of a second move. If the native
pin path does not preserve that distinction, repair the selection at the
existing pose owner using the selected move as the customer. Do not add a
second attack animator or a brain-owned damage clock.

Choose timings from the intended action and then play it. As initial tuning
ranges, an ordinary defensive jab can have roughly 0.15-0.25 s of startup,
a short 0.06-0.12 s strike, and 0.2-0.35 s of recovery. A giant overhead slam
can have 0.45-0.8 s of startup, 0.1-0.2 s of impact and 0.5-0.9 s of recovery.
These are examples, not schema defaults, requirements or test thresholds.
Inspect the published row and actual runtime phase before setting windows.
A moving strike can preserve some steering; a heavy planted strike can root
it. Use existing impulse events, movement gates, landing rules, capture,
projectile and technique mechanisms only as needed.

### 3.4 Make visible reach and effective geometry agree

Choose the damaging region from the actual movement and intended mechanic.
Use body-local axes, committed facing, the selected motion frame and existing
transform paths. Keep damage volumes separate from ordinary hurtboxes and
from cosmetic trails. A slash can intentionally extend beyond a weapon if
the effect visibly covers that extension. A short unarmed jab cannot silently
hurt a foe two body widths away. A giant's high bite can legitimately miss
Scout below it; give the giant a low attack or a movement choice rather than
quietly enlarging every high attack.

Use the existing sprite geometry source where a generated track supplies the
right shape. Where there is no suitable track, author a rect, circle or other
supported native shape to fit the move. The current `MoveStrikeBody::hitbox`
samples sprite geometry at the window's entry; do not promise continuous
per-frame collision merely because the renderer has per-frame samples.
For a moving contact path, start with the existing window and sweep semantics.
Preserve authored empty samples, pulse contact memory, proper-time playback,
portal behavior and the existing hit-area policy. If an actual move requires
more accurate dynamic contact, use the open combat geometry owner, not an
independent animation-driven hit detector.

The observatory must draw the accepted runtime strike, not a reconstruction
from the image. Compare it with the actual rendered frame. Design gameplay
coverage separately from exact visual contours; a generous readable threat
with a suitable attack lane is more useful than a narrow pixel-true trace.
Use the fighter campaign's contact sweep on a few home-rule witnesses at
multiple distances and heights. Check smaller and moving targets, and
intentional escapes and misses. Do not enforce pixel-perfect overlap, a
universal coverage ratio or a universal reach, or derive collision from
alpha bounds. Do not silently enlarge a high attack to compensate for an
NPC that never chooses its useful low attack.

### 3.5 Give each threat its own depiction

There are three common sources of visible attack coverage:

| Source | Examples | What must read clearly |
| --- | --- | --- |
| Body or equipped weapon | Fist, claw, jaw, horn, club, spear | The damaging part follows a visible path; the pose and active volume agree. |
| A direct attack effect | Blade crescent, breath, steam, spectral lash, shockwave | The effect shows the origin, direction, extent and active interval of the threat. |
| A separate gameplay occurrence | Thrown card, fireball, falling object, summoned creature, persistent hazard | The spawned occurrence has its own motion, lifetime, collision and presentation. The initiating pose explains its release. |

A move can use several of these. A punch can have a small air streak and a
contact spark. A sword can have a physical blade and a supernatural crescent.
A flame attack can have a brief harmless anticipation plume. A hit flash is
not a replacement for the pre-contact threat. A cosmetic effect is not a
second attack. Distinguish a harmless trail that fades after contact from a
persistent hazard that remains dangerous.

Do not assign a red or white generic crescent to everything. Shared families
of blade swishes, dust, blunt impacts, bite snaps, spectral clouds and
mechanical sparks are useful if their scale, shape, origin and timing fit.
Do not reuse Scout's custom blade silhouette as universal sword art. Use
contact feedback by surface/material when supported. Reuse the SFX and VFX
providers and their event/limiting policies. Do not change the damage result
when audio or rendering is disabled.

#### The shared strike sheets

A character that has no sheet of its own takes the one of its kit
(`ActionSetPreset::attack_vfx` in `character_catalog.ron`). There are seven,
all in the renderer's `shared_strike_fx.py`: `fist`, `claw`, `bite`, `peck`,
`blade`, `servo` and `spirit`, each with `_strike_fx` after it. To give one
character a different sheet, write `attack_vfx` on its own row. It wins.

A sheet whose attack row has another name than `attack_side` needs
`attack_clip` on the row (`attack_clip: Some("cleave")`). Without it the
character strikes and does not move. These have no attack row to name, so they
still stand still: Architect, Vault Keeper, Merchant Prototype, Straw Man,
Steel Man, Curator, T-71, NDR-115, Lucy, Genghis Can and Can't, the General,
the Pulse Voyager captain, the President's portrait and Void Star.

If the picture of the attack already shows the swing, write a moveset with
`depicted_by_owner` in place of a sheet, and put the volumes where the weapon
goes. `movesets/pirate_heavies.ron` and
`movesets/long_weapons.ron` are examples. Before it, the two bruisers
hit at the chest and their hammer landed 60 units farther out.

On 2026-12-26 the ground attack of 304 fighters was filmed with
`--combat-overlay`, and the reach of the picture was compared with the live
box. The large differences are fixed. One is open: Sir Cumference's Compass
Sweep hits from 0.18 s, and his sword comes down at 0.30 s. The timing is
tuned for the party of Act Zero, so change the picture and not the move.

A character must state how it moves (`locomotion` or `locomotion_preset`).
Without it the game does not register the character, and its moveset is not
used. A content test now refuses a moveset like that.

## 4. Two small engine repairs, if the pilots need them

### 4.1 Select fallback per strike occurrence, not per owner

The production fallback serves a real purpose: it makes an unfinished or
unrepresented attack visible. Keep it available, and keep the debug geometry
independent. Do not just change the tint, remove the pass, make it invisible,
or globally suppress it for a body that has one good attack.

Native hit volumes now have a default-false `depicted_by_owner` field. Strike
creation copies this fact to the existing `DepictedByOwner` marker. The
Cyclops club drop and the Drake bite use it. A native regression test checks
that a marked volume leaves fallback available for an unmarked volume from
the same owner and window.

Each slash cue now identifies its strike. Presentation keeps the stand-in
until the slash has a valid row and its image is available. On a medium
quality take of Pointed Polygon's thrust, the old renderer showed one slash
and left the second volume blank. The current take shows the slash and one
stand-in once the image loads. An isolated copy of the pack names a missing
sheet and shows two stand-ins for the same attack. The strike snapshot
records both live volumes in each case.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  npc_review_cyclops player target/thrust.png 864x486 \
  --character pointed_polygon --player-holds special@60 --player-holds none@61 \
  --at-tick 66 --frames 7 --stride 2 --art-snapshot
```

### 4.2 Inspect why the normal controller cannot use a move

Follow the real path from target/perception through controller options,
contextual verb resolution, action admission, playback and contact. Distinguish:
no suitable target, no policy, empty kit, wrong move for posture, unresolved
verb, a held item masking a slot, insufficient range, unreachable target,
resource/gate denial, interruption, and a genuine miss. Do not solve an AI
failure by spawning a private attack or granting new verbs on provocation.
A character that successfully flees or deliberately stays passive is not a
failure.

The existing fighter option and body action forecast owners must use the same
reach, posture and admission facts as execution. Prefer an existing brain
profile with suitable tactics. A simple defender can use a simple policy;
not all NPCs need the full fighter search. When a valid move is never tried,
inspect the existing choice and reject facts and repair the specific seam. Do
not design a new universal planner, per-species Rust brain, or a new movement
kernel. On a raised platform or behind a wall, a failure to land a hit is not
by itself a bug. In a clear, reachable lane the actor should be able to take a
useful action, rather than repeatedly pressing a forbidden move.

## 5. NPC-KIT-1: an on-demand combat coverage and inspection pass

Extend the existing moveset observatory and prepared-roster export rather
than start a new application. The previous NPC-KIT-1 plan requested a census
of real prepared, placeable NPCs. Expand it to distinguish mechanical and
presentation gaps, and use it to choose content work. Do not block the first
playable repairs on a full-world scan or a finished GUI.

Run the prepared-roster report with the Ambition provider:

```bash
cargo run -p ambition_app_tools --features capture --bin moveset_export -- \
  --coverage --out target/combat-coverage.json
```

The first report had 851 prepared definitions. It found placement records for
838 of those definitions. It includes placement overrides, kit sources, verb
bindings, gates and published clip candidates. Live equipment resolution,
aggression and rally eligibility, controller acceptance and contact still need
scenario evidence.

A cheap inventory reads the selected Ambition provider's admitted prepared
cast, not the Smash seating floor. Report the stable identity/form, where the
character is placed when that information is available, resolved autonomous
and provoked policies, aggression/rally eligibility, intrinsic and effective
verbs, moves and gates, and the source of the kit. Distinguish a candidate
move from one actually reachable through an admitted verb. Record the held
item/gear/body mode for live examples. Include explicit unknowns rather than
silently substituting a floor, guessed placement or zero result. Group related
forms and visual skins, but retain their differing capabilities and art.

For selected moves, join the published clip/alias/anchor/geometry metadata and
the authored events and effect references. Record requested and resolved
clip, geometry source, contact-producing window or technique, and the intended
presentation source. Mark what the static join cannot establish. For example,
a valid row may still have poor poses, a fallback row may be adequate, and a
valid technique reference does not prove that it executes in a given scenario.

Use `moveset_export`, `moveset_takes`, `moveset_render`, the existing real move
exercise, and combat observation read models where they already answer a
question. The [observatory plan](../moveset-inspector.md) defines the distinction
between input-path and direct-move inspection. The current default take host
is Smash: do not assume it proves Ambition NPC behavior. Use its home/provider
option if it provides the required body context, or the real headless Ambition
room harness. An inexpensive direct-move take answers a mechanical question;
a separate AI take answers whether the live character uses the move.

Use a compact report with separate columns for:

| Dimension | Example outcomes |
| --- | --- |
| Design intent | defend / initiate / escape / deliberately passive / not reviewed |
| Capability | empty / usable candidate / gated or masked / unresolved |
| Controller | not exercised / chooses and accepts / no viable choice / refused |
| Contact | not exercised / connects / valid whiff / wrong geometry or timing |
| Art | missing / generic placeholder / authored pose / authored effect / needs review |
| Evidence | static / real headless take / production render / actual playtest |

Allow multiple gaps on the same row. Record the revision, provider, fixture,
selected form and evidence source. Keep generated reports outside live planning
and regenerate on demand. An optional roster review can compare before/after
results. Do not create a second authoritative catalog or a score that treats
intentional passive characters as failures. Do not mandate a full roster
render or a monotonically increasing authored-moveset count. Do not add a
startup scan, repeated validation of unchanged assets, or a permanent test
for each reported content row.

## 6. NPC-KIT-2: deliver real attacks in small batches

### First vertical slice

Start with these four witnesses on the current checkout. Reproduce before
editing. A replacement is acceptable if the original already works on HEAD;
keep the same distinct failure classes.

| Character | First useful delivery | What it proves |
| --- | --- | --- |
| `cyclops` | A planted overhead club drop. The rig holds the club high, strikes low, and recovers in place. | A peaceful-disposition body gains an authored kit and retaliates without a spawn or mind/body rewrite. |
| `kobold_spearman` | A braced two-handed thrust with a narrow band at the spearhead. The controller steps back when Scout is inside it. | Both facings preserve the spear grip. The normal controller can create space and land the thrust. |
| `drake` | Retain its existing authored lunging bite and inspect actual jaw/forepaw timing. Mark the body-depicted strike only when the art covers the live volume. Improve the recovery or geometry if necessary. | Ordinary native moves can lose the red fallback without losing visible danger. Existing good combat need not be rewritten. |
| `barrow_refrigerator` | Keep the existing cold-blast mechanic. Make the door opening and the freezing air release read over its existing attack interval. Use a dedicated cold-air effect or the existing rig depiction if it covers the threat; do not hide a volume extending beyond the art. | Effect-depicted attacks remain legible while physical attacks can be body-depicted. The recent cabinet art is preserved. |

Do not make all four use one brain or shared attack sheet. Render short
before/after strips and play these in the actual Ambition mode. An early
working pair (one missing kit, one placeholder) is more useful than a long
report with no gameplay changes. Keep each content patch small enough for the
maintainer to play and tune. Land the common depiction seam separately if
needed, but include a real consumer with it.

**Rendered Ambition review, medium quality.** Capture the Sandbox room with
`capture_scene npc_review_cyclops player cyclops.png`. The east edge leads to
`npc_review_drake`, then `npc_review_kobold`. Scout crossed each connection in
both directions with ordinary movement inputs.

- The Cyclops waited until three Scout attacks provoked it. Scout took 3 damage
  at the low point of the club swing. In the opposite facing, Scout stepped
  out of the hit region and kept 60 HP, then removed 1 HP from the Cyclops
  during recovery. The club impact uses a rock contact sound and a small dust
  puff. Audio balance still needs a listen in play.
- The Drake's jaws covered the active volume in the rendered take. Scout
  stepped out from under the shoulder before the bite and took 2 damage. The
  original close-range take missed repeatedly. With the optional backstep,
  the Drake created its own space and dealt 2 damage to stationary Scout
  from the same initial position.
- The Kobold waited until three Scout attacks provoked it. It then created
  space and landed a 2-damage thrust at the spearhead. The second facing
  showed the same tell and contact. Scout stepped out of the lane and took
  no damage, then reduced the Kobold from 6 to 5 HP on the way back in.
  The Drake and Kobold wait beside the high platforms and resume their
  attacks when Scout returns to the floor.
  [Ledge takes](enemy-patterns.md#drake-and-kobold-ledge-spacing).
- In `intro_barrow_reliquary`, grounded Scout stood below the original cold
  stream. The door now opens during the windup. The lower shelf emits the
  stream through a matching hit region that deals 3 damage to standing
  Scout. The authored plume reads in the plane and orthographic card views.
  Scout stepped outside the stream, then reduced the refrigerator from 9
  to 8 HP during recovery. Moving close on return cost Scout 1 HP from
  cabinet contact. Audio balance still needs review.

To repeat the refrigerator contact check, run the capture tool at medium
quality. Add `--renderer orthographic` for the card view.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  intro_barrow_reliquary player target/fridge.png 864x486 \
  --player-at 1604,440@40 --at-tick 76 --frames 25 --stride 4
```

### Subsequent batches: common mechanisms, individual combat identity

**Intro Barrow appliances.** The hair dryer used to direct its stream over
Scout in the Watch Crypt. The nozzle now pitches down and the narrow hit
region follows the stream. Standing Scout lost 2 HP in the same setup. In a
second take Scout avoided the stream and reduced the dryer from 3 to 2 HP.
Cabinet contact on return cost Scout 1 HP. In the Tally Vault, the
microwave's visible pressure rings already covered its hit region. Its
authored pulse now shows without a second red sweep.

In the Wheelworks, the sewing machine's needle passed above Scout's
damageable torso. The needle now strikes at sewing-plate height and
retracts sooner. The new jab took 2 HP from grounded Scout. A jump cleared
the full jab, and the return strike reduced the machine from 4 to 3 HP.
Scout lost 1 HP during the return.

The washer's two floor crests cover its two active regions. Standing
Scout took 3 damage from either side. After the red stand-ins were
removed, Scout jumped the right-hand crest, kept 60 HP and reduced the
washer from 7 to 6 HP during recovery.

The vacuum's first suction pulse used to start 0.75 s of damage immunity.
Ground braking stopped the launch before Scout moved. The receiver now
uses the windbox reaction to accept the push without starting damage
immunity (`9621b6bb9f`, `repeating_wind_allows_the_following_strike`).
The hose shows the intake lane and the snap at the nozzle. Scout can
touch the cabinet safely. Standing Scout moved 23 px or 26 px toward
the nozzle in the two facings, then took 2 damage from the snap. Scout
jumped over the intake lane and landed behind the vacuum before the snap.
A recovery strike reduced the vacuum from 5 to 1 HP. Scout kept 60 HP.
The attack set uses the authored move. After the recovery strike, the
vacuum waited for floor contact.

```bash
AMBITION_QUALITY_PROFILE=medium target/debug/capture_scene \
  intro_barrow_wheelworks player target/vacuum.png 864x486 \
  --player-at 1622,488@40 --at-tick 116 --frames 20 --stride 4 \
  --player-holds jump+left@119 --player-holds jump@134 --player-holds none@140 \
  --player-holds aim_right+attack@168 --player-holds none@169 --art-snapshot
```

In the Tally Vault, the blender's cabinet contact moved Scout out of the
whirl before the first active frame. The whirl now owns the damage and
its low vapor rings show the two strike regions. The first whirl took 2
HP from standing Scout on each side. From `1626,424@40`, Scout jumped at
tick 101, released jump at 122, and pressed `aim_left+attack` at 139.
Scout kept 60 HP and defeated the blender with the recovery strike.

The toaster's old rush used a strike region ahead of the case and entered
the spent pose during the rush. The authored move now braces, rams with
the hot front edge, and stops for recovery. The controller counts the
charge distance when it selects the move. The ram took 2 HP from stationary
Scout from either side. From `1368,424@40`, Scout jumped at tick 90, released
jump at 115, and pressed `aim_left+attack` at 129. Scout kept 60 HP and
defeated the toaster during its recovery.

The table lamps use the shade's light fan for their flash. The ceramic
lamp's cabinet contact used to move Scout out of the flash. Both lamps
now deal 2 damage with the flash in either facing. Scout jumped the brass
flash and defeated the lamp at full health. In the Watch Crypt, a jump
across the ceramic lamp led to the upper platform. From `1024,408@40`,
Scout instead moved left at ticks 94–99, returned at 112–119, and pressed
`aim_right+attack` at 121. Scout kept 60 HP and defeated the ceramic lamp
while it recovered.

**Barrow undead.** The Wight's old strike region was above the stone at
impact. Its authored slam follows the stone down and keeps both feet
planted through recovery. The slam took 2 HP from standing Scout on
either side. Scout stepped out, returned after the impact, and reduced
the Wight from 6 to 2 HP while keeping full health.

In the Watch Crypt, the crawler's body used to damage Scout while it
slid forward in its windup. Its attack now anchors the windup and moves
with the low reach of the claw. The lunge took 1 HP from standing Scout
in either facing. Scout crossed behind the raised hand, returned once
the lunge stopped, and defeated the crawler with full health at the
time of the recovery strike.

The same take exposed a crawler that restarted its attack and damaged
Scout at zero HP. Move admission and playback cleanup now use the
body's live participation. The replay kept Scout at 60 HP through tick
310 with zero live crawler strikes after defeat. Regression guard
`a_defeated_body_loses_its_move_and_cannot_start_another` checks both
admission and strike cleanup.

The Shambler now plants its feet and reaches with its hand. The Skeleton
steps into a sword cut. The Archer draws an arrow at range and swats
with its bow up close. The attacks land from both sides where tested,
and Scout can evade and hit each enemy during recovery with full health.
[Live review](enemy-patterns.md#intro-barrow).

The Crawler now raises its arm sooner from outside close range.
Scout can retreat under the low arch or jump the lunge in the Watch
Crypt. A light hit leaves the Wight's maul in motion. A heavy strike
interrupts it.
[Barrow counter takes](enemy-patterns.md#barrow-undead).
The Bone Choir Archer now draws and fires along its gallery. Scout
can jump the arrow and strike before the Archer recovers.
[Gallery review](enemy-patterns.md#bone-choir-gallery).

The Giant Rat springs with its jaws open. The Plague Rat keeps its weight
on the floor and drives its shoulder into a bite. Their jaws now deliver
the damage. Scout avoided both and hit each during recovery.
[Rat takes](enemy-patterns.md#barrow-rats).

**Goblin weapons.** In the Moor on Hard, the Forest Spearman now closes to
his actual point reach. He landed the first thrust from each side. Scout
stepped outside it and returned for a recovery hit at full health. The
Raider's running cut now moves with his feet and uses the sword lane. The
original body contact made the first sword hit ineffective. The Brute's
maul traces a vertical arc and leaves time to jump behind him. The solo
Raider and Brute takes each show a recovery hit at full health.
The spearman's new haft jab and the brute's shoulder check each land
through the ordinary stance selection. All three Goblin roles can climb
the lower review-room step and hit Scout on top.
[Setup and input timings](goblin-combat-progression.md#live-review).

The Moor Scavenger's gun-sword fires in the direction of its warning.
Scout can jump behind the barrel and close during recoil.
[Moor shot and counter](goblin-combat-progression.md#scavenger-shot-lane).

The Cave Dagger closes to use a short cut or a running thrust. Scout
stepped out of the cut and jumped the thrust. The Cave Dagger climbed
the lower step and cut Scout on it.
[Cave Dagger takes](goblin-combat-progression.md#cave-dagger).

The Frost Sword holds outside sword range, advances with one cut, and
steps back with the other. Scout jumped the first attack and stepped
out of the second in separate takes.
[Frost Sword takes](goblin-combat-progression.md#frost-sword).

The Desert Skirmisher draws and releases a level arrow. It can use
its bow to push Scout at close range, then step back. Scout can
step out and strike during the retreat.
[Desert Skirmisher takes](goblin-combat-progression.md#desert-skirmisher).

The Goblin Shaman now marks and pulses a fixed circle ahead of its
staff. Scout can step inside the circle to attack or step away from
the close staff knock.
[Goblin Shaman takes](goblin-combat-progression.md#goblin-shaman).
When the Cave Dagger and Goblin Shaman threaten the same lane,
Scout can jump both strikes. Scout defeated the pair on Hard.
[Paired review](goblin-combat-progression.md#cave-dagger-and-goblin-shaman-together).

**Goblin Bruiser.** The Freight Yard foreman pulls his stone club back
for a low sweep. Up close he checks with his free forearm. Scout can
jump the sweep or step out of the check, then return for a strike.
[Live review](goblin-combat-progression.md#goblin-bruiser).

**Fretjaw.** The Cantina host raises his gavel after provocation. He
plants his feet for the strike. Scout can step clear and hit as he
lowers the gavel.
[Cantina review](goblin-combat-progression.md#fretjaw).

**Dwarf Guard.** The resident raises a gauntlet for a planted blow. It uses
a short forearm drive from a run. Both town placements block the same
three strikes before the Guard retaliates. Scout can step out of the
planted blow, return for a counter, and defeat the Guard at full health
in the Sandbox.
[Live review](enemy-patterns.md#dwarf-guard).

**Pipe Lookout.** The Under-Town Pipes Goblin uses a planted kick and a
narrow thrust. Scout can jump the kick or step out of the thrust and
return for a heavy strike.
[Pipe Lookout takes](goblin-combat-progression.md#pipe-lookout).

**Primeval hunters.** The CompSci-gnathus and Raptor now use their jaws
and claws for damage. Both used to harm Scout with their body before
their visible attacks could hit. The CompSci-gnathus plants before its
snap. The Raptor uses a lower pounce and its standing bite. When it
reverses after a retreat, the controller uses the reach of the standing
attack until it runs toward its target.
[Live review](enemy-patterns.md#live-review-of-the-first-two-hunters).

**Ground birds.** Body contact interrupted the Emu's own kick at the
start of the tell. The Emu, ostriches, and Cassowary now strike with
their raised foot. The Kiwi and Shoebill use their beaks. All six
opponents landed their authored strike. Scout stepped out of the Emu's
kick and struck back at full health.
[Live review](enemy-patterns.md#ground-birds).

**Vulture.** The Treetops dive crosses the one-way walkway when Scout
stands below it. The Vulture completes its approach through the bill
strike before it climbs. The bill landed on the walkway. Scout then
evaded the same attack and hit during recovery at full health.
[Live review](enemy-patterns.md#aerial-approach).

**Parrot, owl, and swallows.** The parrot strikes with its beak and the
owl strikes with its talons. Scout evaded and punished both in their
rooms. The swallows share a bill strike. The dive now aims that strike
using its committed facing when the bird passes over Scout.
[Live review](enemy-patterns.md#aerial-approach).

**Heavy dinosaurs.** The Pachycephalosaurus and Triceratops charge
with their heads lowered and stride through contact. Their bodies used
to hurt Scout independently of the attack. The dome and horns now
deliver the hit. Each charge landed in both directions. Scout jumped
both charges and reached each dinosaur during recovery at full health.
[Live review](enemy-patterns.md#heavy-charges).

**Dilophosaurus.** The bite uses the closing jaws, and the spit leaves
the open mouth. The controller steps back from inside the bite reach
and waits for the bite to end before it starts a new spit warning.
The Tar Pits takes exercised both attacks in both directions.
[Live review](enemy-patterns.md#dilophosaurus).

**Castle Godwin conscripts.** The Risen Conscript and Crawling
Conscript plant before they grab. Their hands deliver the hit. Both
landed their grab in each direction. Scout stepped out of the Risen
Conscript's grab and hit during recovery at full health in the Gatehouse.
[Live review](enemy-patterns.md#conscripts).

**Attack Hound.** The standing snap and running lunge use the jaw
poses for contact. Scout stepped away from the snap and jumped the
lunge, then hit during recovery at full health in each take.
[Live review](enemy-patterns.md#attack-hound).

**Failed Prototype.** The standing attack uses one claw, and the
running attack lunges with both. The lower trajectory reaches a
standing target in the Catacombs. The warning changes with the attack.
[Live review](enemy-patterns.md#failed-prototype).

**Enforcer.** The standing overhand draws back the fist. The running
kick raises the knee and steps into boot range. Scout stepped out of
the overhand and returned a hit at full health in the Barracks.
[Live review](enemy-patterns.md#enforcer).

**Shock Warden.** The Warden lowers its shield as it raises the
baton. The shield stays down through the sweep and recovery. A
blocked frontal strike still triggers a shield bash. Scout stepped
out of the sweep and hit the Warden while the shield was low.
[Live review](enemy-patterns.md#shock-warden).

**Castle Swordsman and Clubman.** The sabre threatens a narrow
lane. The club follows the descending head and leaves the Clubman
bent forward in recovery. Scout avoided and punished each attack.
[Live review](enemy-patterns.md#swordsman-and-clubman).

**Searchlight Crawler.** The lamp marks the warning. The front
claws thrust while the other legs hold the chassis in place.
The strike landed in both directions in the Gatehouse and on the
Tower platform.
[Live review](enemy-patterns.md#searchlight-crawler).

**Spectral Wolf.** The wolf becomes solid to show the lunge. Its jaws
can hit only during the bite. It stays visible through the landing so
Scout can step in and hit it before it fades.
[Live review](enemy-patterns.md#spectral-wolf).

**Iron Trooper.** The Trooper braces and fires through one lane.
At close range it pushes with the gun housing. Scout can jump the
burst or step away from the shove, then hit back.
[Live review](enemy-patterns.md#iron-trooper).

**GNU-ton's apples.** The Bad Apple rolls along the floor. The Gravity
Apple strikes below its body. Scout jumped the roll and stepped away
from the drop. Both attacks leave time for a counter.
[Live review](enemy-patterns.md#gnu-tons-works-2026-10-30).

**Pirate cutlasses.** The Viper rises from low guard. The Quartermaster
brings his cutlass down into a low lane. Each cut follows its weapon
and leaves time for Scout to hit back.
[Live review](enemy-patterns.md#pirate-cutlasses).

**Pirate Lookout.** The Lookout aims, holds the pistol while it fires,
and recoils after the round leaves the muzzle. Scout jumped the shot
and hit during recovery. [Live review](enemy-patterns.md#pirate-flintlock).

**Mounted pirates.** The Raiders and Iron Mary keep their aiming poses
at release. Mary's rounds leave the held gun-sword on her shark.
[Live review](enemy-patterns.md#mounted-pirate-gun-swords).

**Woods spider and gargoyle.** The spider drives its fangs forward.
The gargoyle brings a forepaw down into the ground lane. Scout can
avoid either strike and hit during recovery at full health. The
gargoyle's rake passes below Scout on the raised Cistern footing.
[Live review](enemy-patterns.md#woods-spider-and-gargoyle).

**Spider traversal and ambush.** The Giant Spider stalks, lunges, and
recovers on the ground. A short and a tall drop in the Cyclops review
room confirmed the fall, soft landing, and hard landing poses in the
game (sprite source `f9db8d02`). The ceiling warning pose keeps the rear
legs on the surface and reaches down with the front legs. The Giant
Spider uses the crawler body for both moves. The drop starts from a
ceiling grip, releases on the warning beat, and ends on landing with a
recovery. A motion test checks that the ground lunge still moves and
stops at the edge with steering rooted.

In the review room the Giant Spider climbed the east wall, waited under
the overhang, and dropped. Scout could step out, return, and hit it
during recovery. The fang lunge hit in both directions in the Woods.
Near a wall, it now moves along the ceiling until it has room to turn.
The Medium take at `fc674d93ee` shows its feet down before landing.
In the Salt Run the spider starts on the roof (`4958e96b63`). Scout can
walk under the warning and pass, or step clear and hit it after landing.
The spare lantern at the hatch makes the warning clear in the cave.
[Live review](enemy-patterns.md#giant-spider-ceiling-ambush).

The Loom Spider already stabs with its needles and scissors. It folds its
needles during a fall and compresses them on landing (sprite source
`d59d25a5`). A controlled short and tall drop in the Cyclops room played
both landing rows. With a scaffold overhead, it reels up on its thread,
hangs, and lowers itself with both front needles extended. The east spider
in Workshop Deeps hit from both sides. Scout stepped clear and hit during
recovery at full health. The ground lunge still works without an anchor
(`d7cedfd4a1`). [Live review](enemy-patterns.md#loom-spider-and-kiln-sprite).

**Bellback and Manticore.** The goat lowers its horns before charging.
The Manticore uses a forepaw at close range and locks a tail shot from
farther away. Scout jumped over each close strike and hit during recovery.
[Live review](enemy-patterns.md#bellback-and-manticore).

**Mountain imps.** The Imp spits one compact ember. The Greater Imp holds
one lane for two visible releases. Scout jumped across each attack and
hit during recovery at full health.
[Live review](enemy-patterns.md#mountain-imps).

**Bugbear.** The club drops through three contact poses. Scout can step
back from the drop and return while the Bugbear pulls the club up.
[Live review](enemy-patterns.md#bugbear-club).

**Dragon family.** The Dragon releases a fireball or rakes low and
then bites high. The forepaw and jaws give two contact beats in
Brackenford's cave (`3b0c9d9721`). The Dragon backs away to turn when
Scout is close behind it (`28474db45c`). The Wyvern climbs, shows its
wings, then tucks them for a diving bite (`edcbd1ab39`). Scout can
cross under the dive and hit while the Wyvern climbs away. The Hydra
uses five jaws with separate contact regions.
[Live review](enemy-patterns.md#dragon-wyvern-and-hydra).

**Troll and Sphinx.** Both residents fight when provoked. The Troll uses
a running fist sweep and a standing slam. The Sphinx plants its feet
for a low wing gust and pounces with its front paw from a run.
Scout can jump the gust or step clear and strike during recovery.
[Live review](enemy-patterns.md#troll-and-sphinx).

**Cyclops Brute and Troll Brute.** The Cyclops lifts its stone club
overhead and drops the head to Scout's height. The Troll pulls one
hand back and rakes forward with its long arm. Both make room to
strike when Scout is close. Scout stepped out of the club drop,
jumped the rake, and won both fights with full health.
[Live review](enemy-patterns.md#cyclops-brute-and-troll-brute).

**Lich.** The peaceful resident retaliates with one gravebolt after a
visible cast. Scout can jump the bolt and return for a full-health hit.
[Live review](enemy-patterns.md#lich-gravebolt).

**Minotaur and Centaur.** Both Minotaurs use a charge with contact at
the head and horns. Both Centaurs use an aimed bow and a close forehoof
kick. Scout can jump the charge and the arrow and return for a hit.
[Live review](enemy-patterns.md#minotaur-and-centaur).

**Puppy Slug.** The dream effect hid the edge of this contact hazard in
Salt Run. The effect now preserves the pale foot and the outline as the
slug crawls along the floor and walls. Scout can stop it with a heavy
strike or jump to the upper platform in Under-Town Pipes.
[Live review](enemy-patterns.md#puppy-slug).

**Kappa and Kitsune.** The Kappa uses a webbed shove on land and
gathers both hands for a higher sweep in water. Scout can swim out
of reach, return during recovery, and defeat it at full health. The
Kitsune pounces with its forepaws up close and gathers Foxfire at its
muzzle from farther away. Scout can clear both Kitsune attacks in
one fight and win at full health.
[Live review](enemy-patterns.md#kappa-and-kitsune).

**Karasu-tengu and Daitengu.** The swordsman climbs, opens its wings,
and dives into a sword cut. It can reach Scout on the review platform.
Scout can cross the dive or step out of reach and return during recovery.
The master raises its fan and sends a gust from midrange. At close
range the fan sweeps low and pushes Scout away. Scout can jump the
gust and strike during recovery.
[Live review](enemy-patterns.md#karasu-tengu-and-daitengu).

**Faeries.** The woodland, millstream, and mountain residents fight
after provocation. They move to Scout's height before they cast. The
hand shows where the mote will go. At close range the faerie lifts
its wings and strikes with its palm. Scout can jump the mote,
close the gap, and strike while the caster recovers.
[Live review](enemy-patterns.md#faeries).

**Sea Serpent.** The serpent makes space before it snaps. The jaws
and the fireball have separate tells. Scout can jump either attack
and hit during the opening.
[Live review](enemy-patterns.md#sea-serpent).

**Flying Sharks.** A riderless shark hangs before it dives. It starts
the bite when it can reach Scout during the charge. Scout can jump
over the jaws and hit while the shark pulls out of the dive.
[Live review](enemy-patterns.md#flying-sharks).

**Ogre, Orc and Kobold Shaman.** The Ogre drops its club from a planted
stance. The Orc steps into its cut. The Shaman launches a shard from
its staff crystal. Scout avoided and punished each attack.
[Live review](enemy-patterns.md#ogre-orc-and-kobold-shaman).

**Kraken Arm and Clay Golem.** The tentacle rises over its hatch and
strikes the deck. The golem raises both fists and strikes the floor.
Each attack can hit a standing Scout. Scout can step clear and return
a hit while the creature pulls back.
[Live review](enemy-patterns.md#kraken-arm-and-clay-golem).

**Loom Spider and Kiln Sprite.** The spider raises its front needles,
takes a short step, and stabs. The sprite heats its vessel before it
spits a coal. Scout stepped away from the needles and jumped the
coal, then hit both creatures at full health.
[Live review](enemy-patterns.md#loom-spider-and-kiln-sprite).

**Bookworm, Red Herring, and Paper Tiger.** The Bookworm coils before it
bites. The Red Herring holds low before it darts. The Paper Tiger folds
before it pounces. Scout stepped past each attack and hit during recovery.
[Live review](enemy-patterns.md#story-stacks).

**Living Statue.** The Statue rocks back and falls onto its front edge.
Its shoulder and head can hit during the fall. Scout jumped the shoulder,
landed near the base, and hit before the Statue stood up.
[Live review](enemy-patterns.md#living-statue).

**Brush Knight and Squelch.** The Knight steps into a brush stroke.
Squelch draws both arms back and swipes. Scout stepped clear of both
strikes and hit during recovery.
[Live review](enemy-patterns.md#brush-knight-and-squelch).

**War Drum, Discord Note, and Feedback Wail.** The Drum taps its skin
before it drops the front mallet. The Note pulls its two heads apart
before they clap. The Wail draws in the speaker cone and fires a sound
ring. All three attacks hit in the Resonant Reach.
[Live review](enemy-patterns.md#resonant-reach).

**Stagehand, Mime, and Critic.** The Stagehand hits with the sandbag.
The Mime pushes at torso height. The Critic strikes with the notepad
at close range and throws the tomato from his throwing hand.
[Live review](enemy-patterns.md#amphitheatre-performers).

**Will-o'-the-Wisp.** The flame pulls in, flares, and darts a short
distance. The front of the flame deals damage during the dart.
[Live review](enemy-patterns.md#will-o-the-wisp).

**Intrusive Thought, Sunk Cost Fallacy, and Attention Head.** The cloud
draws in its speech fragments before it barges. The diver hits with
the falling chest. The drone fires a red pulse from its optic. Scout
avoided each attack and hit during recovery.
[Live review](enemy-patterns.md#neural-cathedral-and-weights).

**Anchoring Bias, Motor Neuron, Brainstorm, and Halo and Horns Effect.**
The anchor hits on the way down. The drive ram starts after the coils
charge. The storm releases one forked spark from the eye. The halo
splits before the horn dive. Each attack landed in the Cathedral and
from both sides in the Sandbox.
[Live review](enemy-patterns.md#neural-cathedral-and-weights).

**Loan Shark, Hedge Fund, and Moving Goalposts.** The Shark lowers its
jaws for Scout's height. The hedge hits with the leafy tip. The goals
hit along the front upright as they extend.
[Live review](enemy-patterns.md#records-processing).

**Void duelists.** The sword lunge keeps the point forward. The collar
grab shows a reach and recovery. In the Coliseum it catches standing
Scout. Scout can jump either attack and return a hit.
[Live review](enemy-patterns.md#void-duelists).

**Void Projectile Polygon.** The shot leaves at the height of the
charge light. A standing Scout can take a hit. Scout jumped the shot
and hit the Polygon from above.
[Live review](enemy-patterns.md#void-coliseum).

**Spaghetti Event.** The noodle coils across its face before the snap.
The arrow tip carries the strike. Scout stepped past its reach and hit
while the noodle pulled back.
[Live review](enemy-patterns.md#spaghetti-event).

**Crag Ibex, Chupacabra, and Lightning Elemental.** The ram follows
the lowered horns. The bite hits with the closing jaws. The elemental
sends a forked bolt from its gathering claw.
[Live review](enemy-patterns.md#crag-ibex-chupacabra-and-lightning-elemental).

**Cockatrice.** The wings open as the neck draws back. The beak can hit
only during the low snap. Scout stepped away and hit while the wings
folded.
[Live review](enemy-patterns.md#cockatrice).

**Air, Fire, Water and Earth Elementals.** Each strike shows its own
contact part. The flyers use wind, flame, or foam at the end of the
dive. The Earth Elemental plants and brings down its stone fist.
Scout stepped out and countered each strike.
[Live review](enemy-patterns.md#air-fire-water-and-earth-elementals).

**Surprise and Danger Elementals.** Surprise gathers its folds before
it opens into a quick hand strike. Danger lifts both blades, descends,
and drives forward with the blades out. The damage begins with the
visible strike. Scout can cross the paper snap or jump above the
charge and strike during recovery.
[Live review](enemy-patterns.md#surprise-and-danger-elementals).

**Truth Elemental.** The Elemental moves to Scout's height and forms
parentheses around a marked firing lane. Its ink square leaves on the
first release pose. Scout can jump the square or run inside the muzzle
before it fires, then strike during recovery.
[Live review](enemy-patterns.md#truth-elemental).

**Mummy and Metal Mine Elementals.** The Mummy lowers both hands for
its grab. Mercury extends a narrow spike, Bromine lashes down and
forward, and Bismuth punches. Scout stepped out of those attacks and
returned with full health. Uranium strikes the ground with both
fists. Scout jumped over the strike and hit during recovery.
Argon charges a hand, sends a wave of gas, and pulls the gas back.
Scout stepped out of the wave and hit during recovery.
[Live review](enemy-patterns.md#mummy-and-metal-mine-elementals).

**Scorpion Man, Scurvy Ghost, and Soot Sprite.** The hook strikes
after the tail comes down. The Ghost lowers its mouth before it
bites. The Sprite lights its ember and rushes with the front of
its body. Scout can step out of the sting and jump the two dives.
[Live review](enemy-patterns.md#scorpion-man-scurvy-ghost-and-soot-sprite).

**Scarab Beetle.** The beetle braces behind the ball before the
shove. The moving ball carries the strike. Scout jumped over it
and hit the beetle as it stopped.
[Live review](enemy-patterns.md#scarab-beetle).

**Terracotta Warrior and Desert Bandit.** The Warrior's two-handed
chop follows the blade down to the floor. Scout stepped inside its
reach and hit after the chop. The Bandit lowers its saber and takes
a short step during the cut. Scout jumped over the cut and hit
downward at full health.
[Live review](enemy-patterns.md#terracotta-warrior-and-desert-bandit).

**Inflated Coin.** The coin swells before the ram, turns as it
strikes, and deflates during recovery. Scout stepped outside the
rim and returned with full health.
[Live review](enemy-patterns.md#inflated-coin).

**Monsoon Squall.** The clouds spawn lower above the dhow. The
cloud darkens before it fires one visible drop on the locked
line. Scout rode past the drop and jumped from the deck to hit
the cloud.
[Live review](enemy-patterns.md#monsoon-squall).

**Free Radical.** The dot charges before the forward spark. The
spark is the only part that does damage. Scout stepped out or
jumped over the spark and hit during recovery in Eureka Test Range.
[Live review](enemy-patterns.md#free-radical).

**Naga.** The Naga draws back a claw for a short rake. From a run
it lifts its head, opens its jaws, and dives forward to bite. Scout
stepped out of each attack and returned during recovery.
[Live review](enemy-patterns.md#naga).

**Siren.** The Siren draws in a breath and sends one echo along a
set line. The echo turns and comes back. Scout can jump toward
the Siren, strike, and move past her before it returns. A short
claw rake covers the close lane.
[Live review](enemy-patterns.md#siren).

**Kelpie.** The Kelpie raises one hoof for a close stamp. From a
run it draws back its head, then drops its jaws into a longer
bite. Scout can jump the stamp or move inside the bite. Scout
used two counters to defeat it at full health.
[Live review](enemy-patterns.md#kelpie).

**Winged Kobold.** The Kobold pauses above Scout, folds its wings
for the dive, and extends both talons at the bottom of its approach.
Scout crossed the strike and hit during recovery from both sides.
[Live review](enemy-patterns.md#winged-kobold).

**Oriotoko.** The resident defends itself after provocation.
It raises one hand, opens the fold in its face, and sweeps
forward while the other hand stays on the floor. Scout jumped
the sweep and hit from above. Scout also stepped clear and hit
during recovery.
[Live review](enemy-patterns.md#oriotoko).

**Chicken, Hen and Penguin.** The chickens peck with the beak. The
Penguin strikes with the raised flipper. Hard-mode takes checked
contact in the field.
[Live review](enemy-patterns.md#ground-birds).

**Driver Ants and Horse Archer.** The lead ants close their jaws after
a short rush. The archer releases from the bow and can defend with the
horse's front hoof. Scout avoided the rush and the arrow and returned
for hits at full health.
[Live review](enemy-patterns.md#driver-ants-and-horse-archer).

**Treant.** The branch sweeps the close ground lane. The roots crack
the floor farther ahead before the spikes rise. Scout can jump the
branch or step inside the spike lane and hit during recovery.
[Live review](enemy-patterns.md#treant-branch-and-roots).

**Hotel ghosts.** The Eigenghost stretches its vector, the Spectral
Perturbation dives through a low lane, and the Decomposing Specter
sweeps its claw. Scout can avoid each attack and return during recovery.
[Live review](enemy-patterns.md#hotel-ghosts).

**Quantum Die and Dealer's Hand.** The die links to a twin that marks the
pulse. The hand cups and throws a die, then stays open. Scout can step
out of the pulse or jump past the throw and return for a hit.
[Live review](enemy-patterns.md#quantum-die-and-dealers-hand).

**Cactus Cat, Snake Eyes, and Card Shark.** The cat crouches before a
paw-first pounce. Snake Eyes draws back and bites from its coil. Card
Shark fans a card at range and bites close to its body. Scout can
cross the pounce, step out of the bite, or jump past the card and
return for a strike.
[Live review](enemy-patterns.md#cactus-cat-snake-eyes-and-card-shark).

**Power Creeps.** The snap, claw rake, twin swipe, Thunderclap,
wing pounce and lightning breath have separate tells. The two largest
pounces follow the height of the paws. Scout can step out of a landing
and close while the dragon commits to its shot.
[Live review](enemy-patterns.md#power-creeps).

**Gnome defenders.** The cottage resident plants a punch, the Tinker
jabs, and the Forager kicks low. Each uses the contact frame of its own
pose. Scout can bait each strike after provocation and return for a hit.
[Live review](enemy-patterns.md#gnome-defenders).

**Steppe Wolf and Aurochs.** The wolf springs and bites, then backs away.
The Aurochs drives its horns through the ground lane and stops for a head
toss. Scout can step clear of either attack and return during recovery.
[Live review](enemy-patterns.md#steppe-wolf-and-aurochs).

**Steam Automaton.** The pressure gauge and piston share a charge, strike,
and vent cycle. The piston strikes at Scout's torso height. Scout can
step out and return during the vent at full health.
[Live review](enemy-patterns.md#steam-automaton).

**Jaguar and Tiger.** The forepaw reach follows the pounce. Scout can
jump the attack and hit during landing recovery. The Jaguar can retreat
sooner. The Tiger covers more ground and leaves a longer opening.
[Live review](enemy-patterns.md#jaguar-and-tiger).

**Coconut Crab and Coral Crab.** Each crab raises its claw, snaps in the
ground lane, and scuttles back. The larger crab takes longer to commit.
Scout can jump both strikes and return during recovery.
[Live review](enemy-patterns.md#coconut-crab-and-coral-crab).

**Cave Lion, Clouded Leopard, and Smilodon.** The lion uses a long
forepaw strike, the leopard a quick pounce, and Smilodon a lower leap
with a delayed bite. Scout can jump each and hit during recovery.
[Live review](enemy-patterns.md#cave-lion-clouded-leopard-and-smilodon).

**Mites.** The mandibles give each bite its own tell and contact. Scout
can jump the bite and hit during recovery. The Exploding Mite burns
its fuse after death. The Dividing Mite's halves approach and bite
after the split.
[Live review](enemy-patterns.md#exploding-and-dividing-mites).

**Shift Operator.** The key sends the chevrons down to Scout's lane.
Their visible path supplies the contact shape. Scout can cross behind
the key and hit during recovery.
[Live review](enemy-patterns.md#shift-operator).

**Crocodilians.** The saltwater crocodile holds its jaws open, the gharial
snaps with a short step, and the caiman lunges. The closed jaws supply
the hit regions. Scout can swim out of the long bite or jump the two
land bites, then hit during recovery.
[Live review](enemy-patterns.md#saltwater-crocodile-gharial-and-black-caiman).

**Hippo, Woolly Mammoth, and Indus Unicorn.** The hippo opens wide and
chomps, the mammoth sweeps its tusks low, and the unicorn paws the floor
before driving its horn forward. Scout can jump each strike and hit before
the animal can attack again.
[Live review](enemy-patterns.md#hippo-woolly-mammoth-and-indus-unicorn).

**Cave Bear and Diprotodon.** The bear rears and drops its paws. The
diprotodon lowers its muzzle and drives forward. Scout can jump each
strike and hit during recovery. The attack parts supply the hit regions.
[Live review](enemy-patterns.md#cave-bear-and-diprotodon).

**Water Monitor, Megalania, and King Cobra.** The small monitor uses a
short snap. Megalania shows its teeth before it lunges low. The cobra
spreads its hood before it drops into the fang strike. Scout can jump
each strike and hit during recovery.
[Live review](enemy-patterns.md#water-monitor-megalania-and-king-cobra).

**Ninja duelists.** The swordsman cuts from a planted guard and thrusts
when he closes at speed. Each attack has its own blade samples and
recovery. The three duelists share the move table and use their own art.
[Live review](enemy-patterns.md#ninja-duelists).

**Oni residents.** The Blue Oni bends its knees and throws a short,
low punch. The Green Oni raises and swings a kanabo. The Gatekeeper
holds its kanabo high for a heavier drop. The club users move back
when Scout stands inside the swing. Scout can step away or jump
before a strike and return as the oni recovers.
[Live review](enemy-patterns.md#oni-residents).

**Oni Leader.** In Bamboo Pass, Zorlack lifts his sword for a heavy
cut or draws it low and steps into a rising cut. The tell and the
recovery differ. Scout can clear either strike and return a hit.
[Live review](enemy-patterns.md#oni-leader).

**Macaques.** The Japanese macaque reaches low. The rhesus jumps
forward and reaches with its palms. The attack windows follow each
hand pose. Both stop close enough for a return strike.
[Live review](enemy-patterns.md#macaques).

**Llama and Taotie Spirit.** Each shoots one visible projectile from its
mouth. The llama braces on the floor. The spirit glows before it fires
and comes down toward jump range between volleys.
[Live review](enemy-patterns.md#llama-and-taotie-spirit).

**Asian Black Bear.** The bear rises and draws its forepaw back. A short
step carries the high swipe into a lower follow-through. Scout can
step back, let the paw pass, and hit while the bear lowers its body.
[Live review](enemy-patterns.md#asian-black-bear).

**Tanuki and Capybara.** The tanuki raises its coat before it bounds.
The capybara braces before its short headbutt. Scout can jump the bound
or step out of the headbutt and hit during the recovery.
[Live review](enemy-patterns.md#tanuki-and-capybara).

**Sulawesi Warty Pig.** The pig lowers its snout and paws the ground,
then raises its tusks in a short hook. Scout can clear the reach with
a step back or a jump and return a hit.
[Live review](enemy-patterns.md#sulawesi-warty-pig).

**Hyena and Giant Moa.** The hyena raises its mane and snaps before it
retreats. The moa lowers its neck, plants one foot and kicks with the
other. Scout can step away from the bite or jump the kick and return a
hit during recovery.
[Live review](enemy-patterns.md#hyena-and-giant-moa).

**African Grey Parrot and Haast's Eagle.** The parrot pecks with its
bill. The eagle reaches with its talons and starts its dive in view.
Scout can cross the committed line and hit as either bird climbs away.
[Live review](enemy-patterns.md#african-grey-parrot-and-haasts-eagle).

**Howler Monkey and Asp.** The howler rises and throws fruit from its
hand. The asp widens its hood and sends a straight shot from its mouth.
Scout can jump each shot and hit the enemy during recovery.
[Live review](enemy-patterns.md#howler-monkey-and-asp).

**Frigatebird.** The frigatebird raises its wings and folds them for
the dive. Its long bill hooks forward and closes. Scout can cross the
strike and hit the bird as it climbs away.
[Live review](enemy-patterns.md#frigatebird).

**Green Iguana.** The iguana raises its throat fan and coils its tail.
The tip sweeps down to the floor. Scout can step out of the whip and
return a hit as the tail comes back.
[Live review](enemy-patterns.md#green-iguana).

**Silk Moth and Locust Swarm.** The moth lifts its wings, folds them, and
strikes with its head. The swarm bunches before the leading insects stream
forward. Scout can cross the moth's dive or step out of the swarm's path
and hit on the return.
[Live review](enemy-patterns.md#silk-moth-and-locust-swarm).

**Noodling.** The bell curls its front noodles and then lashes with
them. Scout can jump past the snap and hit during recovery.
[Live review](enemy-patterns.md#noodling).

**Doodle Imp and Ink Wisp.** The imp crouches and scratches with its
raised claws. The wisp swells, then sends an ink drop from its mouth.
Scout can step out of the scratch or move across the ink lane and jump
back to the wisp.
[Live review](enemy-patterns.md#doodle-imp-and-ink-wisp).

After the slice, use the inventory to select about 5-10 related characters per
batch. Reuse poses, motion recipes, hit geometry helpers, sound families and
brain profiles only when the movement and tactic are genuinely shared.
Expand a family through actual authoring needs, not through a large new
abstract taxonomy. The following are candidate directions, not commitments
to every listed ability or story behavior.

| Family / batch | Example attack vocabulary and counterplay |
| --- | --- |
| Unarmed people | One defensive punch or shove, optionally a kick for trained fighters. Civilians can retreat after a defensive strike or flee outright; guards hold their ground. Use shared humanoid rig and existing stance/equipment paths. |
| Armed people and small fantasy folk | Spear thrusts keep a narrow lane; swords show a directed cut; miners swing a pick; clubs and hammers commit to an overhead or side blow. A shaman casts a visible shot from the staff, not from the torso. A merchant need not know staff magic. |
| Heavy humanoids | Troll arm sweep and stomp, giant low swat and overhead slam, ogre club. Strong weight transfer, long recovery, safe gaps at the sides. Do not make every attack hit the entire floor. |
| Quadrupeds and wildlife | Bite low, horn rush, hoof kick, pounce, defensive nip. Flight or retreat is appropriate for prey. A horse can kick behind, a bull can lower its head, and a boar can scrape the ground and rush. Use actual leg/jaw poses and support geometry. |
| Fantasy/PVN creatures | Sphinx pounce and wing gust, kitsune foxfire and evasive movement, kappa short grapple or water burst, tengu dive or weapon cut where appropriate. Wind, fire and capture use native capabilities; do not invent a bespoke magic engine. |
| Western cast | Mechanical Bull head-down charge and buck; its minotaur form can use a mechanical shoulder or punch if and when that form is playable. Train Robber train-form rush and robot-form heavy strike, Card Shark thrown cards and bite, Cactus Cat needle volley and pounce, Snake Eyes a bite and a readable dice special. Forms must have their own executable kit, with intentional transformations through the existing form path. |
| Flying bodies | Hang, bank, dive, overshoot, recover; some have a ranged spit or a talon grab. Respect the real flight capability and vertical reach. Winged art alone does not grant flight. |
| Aquatic bodies | Mantis shrimp punch, hermit crab claw, octopus arm lash, jellyfish contact field with a visible boundary. Respect water and land movement. A sting can be a sustained occurrence only when its damage cadence and danger are clear. |
| Automatons and computer enemies | Piston punch, beam with charging indicator, segmented mechanical lunge, distinct logic-bomb warning and discharge. Prefer visible machine parts and existing ray/projectile/motion authorities. |
| Haunted appliances and objects | Toaster ejects toast, vacuum pulls or lashes with a hose, washer spins or spills, blender shows its whirl, hair dryer blows air, sewing machine thrusts a needle or thread, lamp illuminates a defined spectral threat. Keep the authored cabinet/body and possession rig. Pull and shove can be non-damaging unless their gameplay says otherwise. |
| Named characters, fighters, bosses | Develop signature moves from the character's story and abilities. Improve the ordinary kit before special encounters; reuse the same body moves in Smash when appropriate, with its own verb bindings and game policy. Preserve encounter-specific orchestration and boss parts where they are actually needed. |

Prioritize characters that appear in the playable world and visible Hall
prototypes that are clearly designed to fight. Within a family, fix missing
basic attacks and severe visible gaps before adding specials. For an existing
well-authored move, improve only the failing dimension. Do not turn a
content campaign into wholesale changes to the combat kernel, fighter ladder,
portal physics, rendering architecture, or every sprite's art style.

## 7. Completion means gameplay evidence, not validation volume

For each batch, perform the cheapest useful checks in this order:

1. Inspect the edited source and render the changed clips with the existing
   sprite tools. Look at a readable windup, active pose and recovery in both
   facings. Verify the actual selected clip, not just the generator output.
2. Run one representative direct-move take per new mechanical family, with
   accepted geometry and an opponent that can be hit. Check an intentional
   whiff or out-of-range case. Use a short foe for tall/low attacks. For
   projectiles inspect the actual spawn/flight/contact facts. Review output
   with overlay on and off. Keep test geometry out of normal production art.
3. Exercise ordinary AI in a live Ambition room: passive before provocation
   where intended, then a valid attack after it. For a selected enemy,
   exercise spacing, tell, commit and recovery. Verify actual move acceptance
   and at least one attainable contact, not just hostile disposition. Use
   deliberate avoidance as a separate check. Where relevant, test a ledge,
   a platform, a change of facing or an interruption; do not expand every
   combination into a permanent test matrix.
4. Play the changed characters with Scout at the intended difficulty. Inspect
   timing, hit feel, readable gaps and audio. Compare 2D and 2.5D when a
   presentation change affects both; preserve portal/body-frame behavior.
   If the agent cannot play or render the game, report exactly what the
   headless/preview evidence establishes and leave the playtest open.

Retain the existing ranger retaliation and rally witnesses from NPC-KIT-1/2:
`cargo test -p ambition_app --test app_it npcs_fight_beside_you` is the previous
focused command; confirm the current test target and feature configuration
before running it. They cover safe-room retaliation, actual danger-room ally
participation and safe-room nonparticipation; keep the existing faction,
room, foe-removal and restore behavior. Add a focused native test only for a
new durable invariant, such as a per-strike depiction fact surviving restore,
or a proven execution/forecast mismatch. Do not add tests that enforce
particular artwork, attack counts, timings, a win rate, or arbitrary coverage
percentages. Temporary probes and visual takes can be discarded or retained
as review artifacts without becoming permanent CI tests.

The roster inventory and quality findings are warnings by default. A valid
move with odd reach, an unsupported pose, an intentional whiff, unexpected
compositions, or incomplete art must remain observable and playable when
safe. Use explicit, useful diagnostics at author time. Do not automatically
replace the authored choice with a supposedly correct one. Hard failure is
for data that cannot be constructed or executed safely, under the existing
admission contracts. Do not add a new hard-fail roster completeness gate,
per-spawn verifier or startup audit. Keep prepared content immutable and reuse
its resolved facts.

A batch is ready to land when the affected characters demonstrate the intended
response, can use their intended attacks in a reachable situation, and show
the danger and recovery. Remaining art/AI limitations are named, not hidden
by a fallback suppression or a passing test. The campaign can close when the
intended combat-capable roster is reviewed, has useful fighting patterns, and
its remaining placeholders are deliberate prototype debt, not unexplained
red volumes or inactive attackers. A character intended to flee or remain
passive can be complete without an offensive kit.

## 8. Scope and handoff

- Ambition provider owns character combat identity, tuning, poses, moves and
  the selection of existing controller profiles. The sprite renderer owns
  generated artwork and its native metadata. The engine owns the generic
  execution, contact and presentation semantics, not species-specific code.
- The existing observatory owns take/export/inspection improvements. The
  combat, actor-action, brain and rig planning pages retain their native
  contract work. Link to those owners when a pilot exposes a real gap.
- No ADR is proposed: the current body/control, prepared-content and
  simulation/presentation decisions already support this direction. If a
  pilot demonstrates a contradictory contract, document that specific
  decision before changing it.
- Recheck HEAD and select the first vertical slice. Land each bounded batch
  independently; review the actual poses and the game behavior, not just the
  list of files. Promote executable work through the existing planning queue
  when selected. Do not maintain a second execution ledger here.
