# How to make a good fighter

**State:** live method. Smash is the controlled test of combat for Ambition: the result must help fights in the main game,
bosses first. No Smash pass is selected. Jon's move intent is in [moveset reviews](moveset-reviews.md), and the tools are in
[the moveset inspector](../../../tools/ambition_moveset_inspector/docs/inspector.md).

## 1. The product target

Make a good fighter easy to author, fun to control and good to fight. A
shared humanoid rig must yield useful poses and attacks on another body
without a new animation system or extensive manual work. A CPU must be
able to use the same combat capabilities in a boss encounter, not only in
a stock match. GNU-ton on his giant is a primary customer, and adding Fia
is a concrete authoring test. Smash quality is important because it tests
these capabilities under controlled conditions.

A player must want to fight another round with the same fighter. The player
must be able to move with purpose, choose an attack for the situation, see
what happened, respond to the opponent and learn from a loss. A character
must have a reason to choose more than one attack. The opponent must have
an answer to its strongest options. A powerful move is useful if its cost
and counterplay are clear. Exact competitive balance can wait.

A good fighter is the combination of movement, normals, aerials, specials,
defense, recovery, reactions, sound and art. The combination must work in a
fight. A long list of executable specials, a good contact sheet or a CPU
win rate is not that proof. Keep Ambition's distinct movement rules and
explicit design constraints. Replace provisional mechanics and content
when a better solution exists.

### 1.1. Use a proven game as a reference, not as a specification

Super Smash Bros. Melee is an older game with good combat. Age is not a
reason to dismiss its solutions. Treat its source as primary evidence of
how its mechanics work and a strong reference when Ambition's behavior is
not yet good. It is not the authority on Ambition's intended behavior.
Aim for a modern platform fighter with responsive controls, readable
combat, useful movement, precise commitments and meaningful counterplay.
Do not require players to learn awkward inputs to get basic control.
Preserve a high skill ceiling through decisions, timing and movement.

The implementing agent often has a Melee checkout at
`/home/joncrall/code/melee`. Use the
[combat mechanics reference](../../related-work/smash-melee-combat-reference.md)
for source locations and the
[Ultimate reference](../../related-work/smash-ultimate-fighter-reference.md)
for modern movement and timing measurements. Compare a suitable fighter
or action, not only a roster average. Use the old source to understand
mechanical relationships and the newer game to inform control and tuning.
Neither reference sets Ambition's damage, speed, geometry or frame values.

Before a substantial change to movement, input, action transitions, attack
coverage, spacing, hit response, defense or recovery, or when a fighter
has a weak exchange:

1. Identify the actual problem in Ambition and the gameplay effect wanted.
2. Read the relevant Melee path when the checkout is available. Follow
   the transition and its callers, not only the matching function name.
   Check the modern reference when it gives relevant measurements or
   control behavior. Look for useful distinctions that Ambition omits.
3. Choose a disposition: adopt the behavior, adapt it to Ambition, retain
   a better existing solution, or defer it for a stated reason. A difference
   is not automatically a defect. A missing classic mechanic is not a task
   unless it helps a current fighter or exchange.
4. Implement through the existing body, action, movement and combat owners.
   Use ordinary inputs to compare the old and new Ambition behavior in a
   real exchange. Measure the relevant intervals or movement when needed.
   Record the reference path, the decision and the result in the commit.

Do not wait for a complete Melee audit. Do not repeat a comparison for each art or data adjustment.
If the reference checkout is absent or a value depends on missing game
data, state the limit and continue with the available evidence. Do not
make Melee a build, test, runtime or submodule dependency. Do not copy
decompiled source, game data or assets into Ambition.

Modern control conveniences (such as a forgiving buffer or a convenient
short hop) are candidates, not automatic additions. Retain the tactical
cost of a committed action even if its input becomes easier. In particular,
separate animation length, action permission, motion, attack windows and
landing consequences. Do not require L-canceling, a particular dash dance
or other Melee-specific techniques as acceptance criteria. Keep portals,
local gravity, body-relative motion, time domains and game-specific rules
in the shared architecture. Do not translate a C motion-state table into a
new global body state machine.

## 2. Redesign authority

### 2.1. Authority to replace provisional work

The current protected concepts are the short list in
[moveset reviews](moveset-reviews.md#1-current-design-constraints). Almost
all existing attacks are provisional, including most with prior maintainer
feedback. Earlier comments and tests are evidence of past decisions, not a
requirement to keep their output. Preserve current protected concepts, known
character identity, narrative facts, deliberate game rules and architecture
invariants. The agent owns the remaining moveset and visual decisions.

The agent can replace entire moves, kits, choreography, poses, stances,
locomotion, attack and reaction animation, motion recipes, rig structure,
IK, proportions, equipment, effects, sounds and generated artwork. Change
button assignments, timing, geometry, damage and mechanics when useful,
except for a protected concept or explicit button assignment. Do not retain
an ineffective design because it has many existing assets or tests. Update
obsolete content-specific expectations with the intended replacement;
retain tests of actual capability, safety, shared semantics and protected
behavior. Do not delete a meaningful test merely to get a pass.

Author runtime art in code through the existing sprite, motion, rig and
publication owners. Improve or replace shared generation tools where they
prevent good results. Keep recognizable character designs and verify the
result at gameplay scale. No permission to copy Melee code or assets.
Do not ask for approval of each provisional art or move decision.

## 3. The fighter authoring loop

Do the following for one fighter, then play it against a different fighter.
Do not assign a whole roster of independently authored moves before a pair
has a good fight. Use the references to help find and correct weaknesses, not
to fill a checklist of borrowed mechanics.

1. **Design the game plan.** Write a short description: preferred distance,
   speed and movement, ways to enter and escape, ways to start and finish
   an exchange, aerial role, recovery limits, weaknesses and answers. Use
   the current moveset as evidence, not as a constraint except for the
   protected concepts in §2.1.
2. **Audit the real repertoire.** Seat the actual fighter under Smash rules.
   Record each intended input family: jab/string, tilts, dash attack,
   smashes, aerials, grab/throws, specials and recovery. Check the accepted
   move, selected clip, contact, cancellation, recovery and useful reach.
   Distinguish intentional omissions and fallback moves from broken input.
   A mobility move need not hit. Check relevant gear and form variants.
3. **Make movement and normals good first.** Tune walk/run/turn, jump and
   short hop, aerial drift, landing, buffering and actionable recovery as
   needed. Use §1.1 for important behavior changes and compare a suitable
   reference action. Give every ordinary attack a reason to be used: fast close
   pressure, a safe poke, an anti-air, an approach, a combo starter, an
   escape, a finisher or an edge threat. Do not make the same attack larger
   and stronger on every direction. Establish usable engagement ranges and
   forgiving, readable threat coverage using §4.1. Evaluate hit, shield and
   whiff separately.
4. **Make exchanges work.** Establish useful follow-ups at low damage,
   displacement and juggling at higher damage, a real finisher, and at
   least one escape or reversal. Check spacing, jump-in, shield/grab,
   dodge, landing pressure, launch, tech and ledge/recovery. A follow-up
   need not be guaranteed. Identify whether it is true, escapable, a read
   or a punish from the observed return of control, not a declared cancel.
   Check what the defender can do during hitlag, hitstun, launch and landing,
   not only what the attacker can chain.
5. **Make specials express the fighter.** Each special needs a purpose in
   the game plan or a justified expression of its identity. Check the
   complete occurrence: charge, launch, steering, hit or miss, end, return
   to control, interruption and cleanup. Keep only the protected concepts. Do not
   add a new mechanic merely to make the four buttons different.
6. **Author the complete action.** Use the existing rig, motion and part
   tools in code. Make anticipation, weight shift, contact, follow-through,
   return to stance and interruption readable. Use actual grip, limbs and
   body shape. Aerial attacks must show direction and momentum. Improve
   reusable motion recipes for the same physical action. Adapt them to
   anatomy, equipment and fighting style. Replace weak art and rigs. Inspect both facings,
   actual scale and the selected runtime row. Review the sound of both a
   miss and a hit. Separate light, heavy, shield, grab and launch cues.
7. **Play, measure, change, repeat.** First use a controlled scenario and
   then a real opponent. Make a small before/after capture. Repair the
   owner that failed. Do not compensate for a rejected action with larger
   art, for a stale forecast with more damage, or for a wrong clock with a
   longer active window. Iterate until the pair has a readable, useful
   exchange and the fighter has a distinct game plan.

A simple per-fighter review note can name the move, intent, observed
failure, change and evidence. Do not make a second authoritative moveset
catalog or add required metadata to every move. Keep authored facts in RON
and generated motion in their existing sources. The notes are for review.

## 4. Attack coverage

### 4.1. Attack coverage and engagement spacing (FQ1 priority)

Jon reports that attacks often feel too narrow or badly spaced. A normal attack must be forgiving in its situation, also
against a small or a moving opponent. Misses, tippers and weak directions stay valuable. Design the threat region as
gameplay, and let the art show it.

- Use one body-relative convention for a range. Count the target's extent one time.
- The longest normal is a rough bound, not the ideal distance for every attack.
- Author near and far reach, height, thickness and active time for the plan of the fighter. Do not make every volume
  larger.
- Use several windows that follow the drawing when a strike needs several poses. One pulse keeps one hit record.
- Attacks of a small body can extend well past the body (Q168). Do not shrink them to a ratio, and set no minimum reach for
  all.
- An area ratio or a hit percentage is a place to look, not a target.
- To see what connects, sample start positions in the space of the attacker with the real input road, and record the
  accepted move, the first contact and the nearest miss. Use the same placements for a take and its picture.

## 5. Grabs

- A miss makes no impact sound and no blast. The grip sounds on the first accepted pose.
- The active grab alone can start a hold. The cast is a preview with the same target selection.
- The captor keeps the direction of the grip, also when the player holds back.
- Only a grounded start makes a command grab. Each grab must have an answer.

## 6. Customers

### 6.1. A second chargen fighter must be cheap

Improve a shared primitive when it has a second customer. Share the physical intent, not the finished frames: targets
relative to the body, reach from its anatomy, stance, timing and equipment. Author a unique action when the recipe is not
good. Do not force a body that is not human into a human rig. See
[how to prepare a chargen fighter](../../tools/generated-visual-tools.md#prepare-a-chargen-fighter).

### 6.2. GNU-ton is the real combat customer

[GNU-ton on his shoulders](../game/bosses.md#gnu-ton--standing-on-shoulders) has the design. The fight uses the ordinary fighter brain and body
actions. The conductor owns the phase, the limits of the platform, the scripted beats and the permitted moves. Do not
build a second fighter brain, and do not ask for stocks or blast zones in a boss fight. The player must be able to bait
him, space him, punish him and see him react. A bot that ignores its commitments or reads hidden inputs is not a better
fight.

## 7. Acceptance and transfer

A reference fighter is ready for expansion when a reviewer can do the
following in a real match, with the intended control scheme and camera:

- Move, jump, turn, attack and defend without unexplained input loss or
  visually wrong transitions. Use the intended attacks in their situations.
- Read a missed attack, a blocked attack and a landed attack. Identify at
  least one meaningful opening, a useful follow-up and a way to answer it.
  Normal attacks have usable, distinct engagement ranges and meaningful
  height coverage; reasonable strikes connect against representative target
  sizes without requiring pixel-perfect positioning. Show misses and
  counterplay as well as hits (§4.1).
- Recover to actual stage support, or understand why the chosen recovery
  failed. See the end of hitstun, landing, tech or getup and resume control.
- Distinguish the two fighters' game plans from their motion and attack
  choices, not their names or damage values. Prefer an engaging match to
  equal damage or identical move counts.
- See the threat and its outcome without the debug overlay. Hear impact,
  defense and misses as distinct events. Review at normal game scale.

A headless trace proves mechanics only. A rendered take proves one view of one scenario. Say "not played yet" where that is
so. A passing test does not show that a fight is fun.

To move a good fighter into Ambition, use its rules there: its own damage, health and movement. Keep the special rules
of Smash in Smash. See [fighters in Ambition](../game/smash-fighters-in-ambition.md).
