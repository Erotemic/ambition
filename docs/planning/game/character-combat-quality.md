# Character combat quality and coverage

**State:** most of the cast has an attack, a pose and an effect. This page owns the rules
for a good attack and the characters that are left. See also
[enemy patterns](enemy-patterns.md), [robot combat feel](robot-combat-feel.md) and the
[Smash combat quality campaign](../demos/smash-combat-quality.md).

## The first salt mine rat

Sir Cumference can defend the party: in `intro_salt_run` he turns and kills the rat, and
all five survive. Keep real damage and death possible. Release a fallen traveler's claims.
Do not restore a dead resident to fill a place, and do not report success for the whole
party. The survival rule of the departure bear is for that fight only.

## Goblin roles

A rank is a set of capabilities, not only more health. The platformer and the
fighter use the same bodies, rig and attack authoring. `MOVEMENT_ATTACKS` in
`_goblin_motion.py` of the sprite renderer owns the contact frames.

| Role | Threat | Response |
|---|---|---|
| Raider | Standing cut and running cut | Interrupt the load or evade the cut |
| Pipe Lookout | Low boot kick and an advancing thrust | Jump the kick, or step out of the thrust |
| Cave Dagger | Close cut and low running thrust | Step out of the cut, or jump the thrust |
| Frost Sword | Advancing cut, and a cut with a step back | Jump the advance, or follow the retreat |
| Desert Skirmisher | Level arrow, and a bow shove with a step back | Jump the arrow, or step out of the shove |
| Shaman | Fixed ward pulse and a close staff knock | Step inside the circle or jump it |
| Moor scavenger | Level shot after a planted aim | Jump past the barrel and follow the recoil |
| Forest spearman | Running thrust and standing haft jab | Leave the lane of the point |
| Brute | Armored maul drop and running shoulder check | Read the weapon or the shoulder first |
| Bruiser | Low club sweep and a close forearm check | Jump the sweep, or step out of the check |
| Fretjaw | Planted gavel rap after provocation | Step out, then strike in recovery |

For each of them: damage starts and ends with the contact pose, a miss can be
punished, and the fight works from both sides, near a ledge, under a platform
and in a group.

## Fia's rotational techniques

Give Fia the same stance and weight transfer before and after the Void.
Start with a planted foot. Turn the hips and shoulders, then let the hand,
foot, or held opponent follow the turn. Use effect arcs to show the path
and release. Base Fia uses the red of her headband. Void forms add
stronger effects to the same technique.

Sweep the Bench starts close and low. As Fia turns over the lead foot,
the second contact reaches farther and sends the target outward. Use this
move to check that the contact changes with the turn. Keep the same
timing, reach, and damage for each Smash look.

Her moves are in `movesets/fia.ron`: Idler Gear takes a blow on the palm and leads the
attacker past her, and Flywheel throws from her hip. Sofia's work on rotations gives the
techniques their structure. Oiler (Euler) teaches her the wider mathematics. Show her skill
before she learns to use the Void.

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

Hitting a peaceful character changes its mind, not its kit (`provoke.rs`). So a character
with no moves cannot answer, and it cannot help an ally.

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

The fields are in
[an attack that the player can read](../../systems/actors-brains-and-character-content.md#an-attack-that-the-player-can-read).
If the picture already shows the swing, mark the volume `depicted_by_owner` and put it where
the weapon goes. `movesets/pirate_heavies.ron` is an example. When the time of a move is
tuned for a fight, change the picture and not the move.

## 6. Families of attack

These are directions, not commitments.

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

## 7. How to check a character

1. Look at the tell, the contact and the recovery in both facings.
2. Hit an opponent, and miss one that is out of reach. Use a short foe for a tall attack.
3. In a live room, provoke a peaceful character. It must use the move and be able to land
   it.
4. Do not add a test that fixes art, a number of attacks, a time or a win rate.

A character that flees or stays passive by design is complete without an attack.

## Open

- **The Mechanical Bull and the Train Robber have no moves (P1).** They stand in
  `frontier_livery` and `frontier_sprocket_row`. Both forms of each have
  `default_action_set: "peaceful"` and no moveset, so a hit gets no answer. Give the bull a
  charge with its head down and a buck, and the minotaur form a punch. Give the train form a
  rush, and the robot form a heavy strike.
- **Attacks with no pose (P2).** These strike while they stand still: the Curator, Lucy,
  Genghis Can and Can't, the Pulse Voyager captain, the General, Straw Man, Steel Man, the
  Architect, the Vault Keeper, the Merchant Prototype and the President's portrait. Draw one
  attack row for each, and name it with `attack_clip`. Do the Curator, Lucy and Genghis Can
  first, because they stand on story routes.
