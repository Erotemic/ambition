# Smash combat quality campaign

**State:** proposed execution plan, 2026-12-07. The maintainer wants better
fighter combat before the large environmental creature attack campaign.
Smash is the controlled test of combat quality for Ambition. The main
result is reusable combat for the flagship, especially fighters in boss
encounters, not a polished demo in isolation. Promote this bounded combat
pass, not all of D72. The flagship remains the primary game.

**Evidence:** static review of Ambition source `fca2d7174774` and selected
Melee source paths at `cf1955f4cc84`. No live match, render, benchmark or
human playtest ran for this plan. The source and content can
change. Reproduce each defect before editing it.

[Inventory §17](smash-parity-inventory.md#17-current-implementation-order)
owns the execution order and feature status. The
[feel audit](smash-feel-audit-2026-10-29.md) owns its earlier findings;
[the observatory](../moveset-inspector.md) owns the tools;
[moveset reviews](moveset-reviews.md) owns maintainer intent. This page
owns the fight-quality workflow, reference cast and acceptance. It does
not reopen S0 or copy the engine work queues.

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

Before a substantial change to movement, input, action transitions, hit
response, defense or recovery, or when a fighter has a weak exchange:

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
   Record the reference path and revision, decision and result in the
   existing packet's review or commit. A few lines are enough.

Use a small first comparison during FQ1, especially ground movement into
an attack and an aerial attack into landing. Do not wait for a complete
Melee audit. Do not repeat a comparison for each art or data adjustment.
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

## 2. Reference customers and redesign authority

The roster in `game/ambition_demo_smash/assets/data/smash_rules.ron` has 25
slots at the reviewed revision. Preparation filters by loaded content and
stand-in policy. Use the hosted composition. Inspect the effective body,
repertoire, facet, form and controller, not only the declared roster.

| Customer | Purpose |
| --- | --- |
| Scout (`player_robot_v3`) and Goblin (`goblin`) | Quick reference matchup for movement, ordinary attacks, exchanges and transfer to an ordinary enemy. |
| Alice (`npc_alice`) | Reference for chargen humanoid poses, locomotion, attacks and portal recovery. |
| GNU-ton (`npc_gnu_ton`) | Playable fighter and actual boss-duel customer. Improve his kit and CPU early. |
| Fia (`npc_fia`) | New fighter from an existing chargen body; prove authoring reuse and distinct combat without a bespoke rig or executor. |
| Mary-O (`mary_o_tall`) | Use Mario as a close mechanical and motion reference. Correct her current combat problems. |
| Oiler (`npc_oiler`, `npc_oiler_buff`) | Two styles with a form change; proof of distinct gameplay and reusable motion on different proportions. |
| Performer, Pirate Admiral, Projectile Polygon, Officer, PCA | Targeted witnesses for the protected concepts in [moveset reviews](moveset-reviews.md#1-current-design-constraints). |

Start a short Scout/Goblin baseline if useful, but do not wait to perfect
that pair before working on Alice and GNU-ton. Select the pair that exposes
the next shared problem. Use actual bouts early. Do not defer GNU-ton's boss
fight or the second chargen character until all the Smash cast is polished.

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
   and stronger on every direction. Evaluate hit, shield and whiff separately.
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

## 4. Diagnose the whole exchange

Use the existing action and observation owners. The following are questions
for the current checkout, not claims that every older defect remains open.

| Question | Existing owner / evidence |
| --- | --- |
| Did the real press select the expected move? Was it buffered, refused, replaced or consumed? | ACT1, prepared repertoire, native action acceptance, `MovePlayback` instance and input trace. |
| Do freeze, charge, active time, recovery and reactions agree? Does a hit interrupt the old action? | ACT2, CR1, native reaction and action time. |
| Do the pose, effective volume and active interval agree after the Smash timing facet? | CLIP1–CLIP3, prepared source-motion binding, actual `CombatGeometryView`, rendered take. |
| Does the weapon, body part or effect show the extent of the threat? | The per-strike depiction and geometry rules in [character combat quality](../game/character-combat-quality.md). No generic fallback art as final quality. |
| Does a hit produce readable impact and a usable next state? | Native accepted reception, hitlag, launch, stun, landing, ACT3 floor episode, reaction and control. |
| Can the fighter return from an offstage state? | REC1–REC3; actual support after a recovery, not its start. |
| Does the CPU use what the human can use, and answer the other fighter? | Existing fighter brain, observation, forecast and ordinary controller input. |

Fix the shared mechanism for a concrete failed scenario. Do not add a
fighter-ID branch, a second damage clock, a second pose system or a separate
NPC attack executor. The existing motion geometry samples at window entry
in some paths. Only change the sampling or sweep semantics if a real moving
strike requires it; do not infer dynamic contact from the art. An authored
attack can have a generous visible reach. Do not enforce a body-width or
pixel-overlap target.

## 5. Use the observatory for an exchange, not only an isolated move

The current tools already provide most of the fast iteration path:

- `moveset_takes --characters ID --verbs V --target ID --spacing PX`:
  record accepted moves, contacts, geometry and consequences. Choose a
  passive target to isolate the move and a real CPU to ask a different
  question. Use `--chain` and `--chain-at` for input timing probes.
- `moveset_render --character ID --verb V --spacing PX --overlay on|off`:
  view the real draw with and without combat volumes. Use `--face-left`,
  `--view-width 0`, `--repress` and `--source-moveset` as applicable. Check
  published art; the headless row estimate is not rendered evidence.
- `moveset_report.py`: compare identical scenarios and preserve provenance.
  Use causal resolution facts when the build permits them. Record true
  overlap, accepted contact and accepted reaction as different facts.
- `smash_cpu_report` (in `ambition_app_tools`, with `game` feature): run
  `match-report` and `capture-probe` in the shipped composition. The
  standalone `smash_tool` has a thinner roster. Use the shipped ladder
  and clock, and the existing three-run median protocol for claims about
  changed CPU behavior. A single run is good evidence for a causal trace,
  not for a comparative rate.

For a representative fighter pair, add a small reusable two-actor scenario
input schedule to the existing harness only if the current tools cannot
express the needed exchange. The second actor must actually shield, jump,
attack, dodge or move through the ordinary control road. Reuse the existing
recorder and renderer; do not create a new match simulation. Example
scenarios: poke/whiff/punish, shield and grab, grounded-to-air follow-up,
landing punish, offstage return, and a directional cross-up. Begin with a
single missing scenario. Treat an output that shows a refused move or a
successful evasion as useful evidence, not as a tool failure.

Measure useful intervals where needed: press to accepted move, first/last
active tick, first accepted contact, first actionable tick for each body,
relative gap, and post-contact displacement. A shield result or invulnerable
contact is not a normal hit. A combo claim needs a real opponent response
attempt in the relevant interval. A move that lacks a damage volume can be
correct. Do not require all moves to connect at one spacing or all moves to
appear in one match. Review a few damage bands, opposing body sizes and
ranges when they change the answer. Do not make their Cartesian product CI.

## 6. Deliver in small playable packets

The packets are a suggested order, not gates that block useful work. Work
on a real fighter, then use another body and the boss to expose missing
shared behavior. Reorder within this scope when evidence warrants it.

| Packet | Work and review result |
| --- | --- |
| FQ1: establish combat | Record a short reference bout and a GNU-ton baseline. Compare ground attack transitions and aerial landing with Melee. Deliver useful ordinary attack, movement and counterplay improvements. Begin Alice's motion work. |
| FQ2: GNU-ton fight and CPU | Improve GNU-ton's fighter kit and use the resulting capabilities in his actual shoulder-platform duel against Scout. Trace, improve and exercise the shared fighter brain alongside content. Verify spacing, attack selection, follow-ups, defense, evasion, vulnerability and recovery under real encounter rules. |
| FQ3: chargen reuse | Improve Alice's shared humanoid pose and motion recipes, then add playable Fia using them where suitable. Prove that Fia has a distinct, usable kit, not just a different skin. Fix the authoring barriers that make the second body expensive. |
| FQ4: coverage and variety | Use Mario as Mary-O's close reference. Improve the protected specials with the relevant reference and actual play. Develop both Oiler forms and other selected play styles. Improve presentation and the CPU as defects appear. |
| FQ5: expand and transfer | Review the reference bouts and actual GNU-ton and ordinary NPC encounters. Transfer proven body, weapon, effect and decision primitives to other chargen bodies and NPC-KIT-1/2 batches. Expand the cast incrementally without a new executor per fighter. |

FQ1 must deliver gameplay changes early. Reference study alone cannot close
it. FQ2 and FQ3 are first-class product deliverables, not optional stretch
goals. Do not wait for a perfect CPU ladder to improve the boss. Do not
finish every fighter to reach the Fia authoring test. Continue to use the
existing engine and art owners. Use cheap local checks and narrow regression
tests for real invariants. No startup validation or artwork-count gates.
A warning is sufficient for valid but incomplete authored content when
safe play can continue.

### 6.1. A second chargen fighter must be cheap

Alice is a first reference for humanlike chargen rigs. Locate the actual
pose, skeleton, equipment, IK, motion and publication owners before adding
another abstraction. Improve shared primitives for locomotion, footwork,
punches, kicks, weapon grips, casting, aerials, grabs, guard, reactions and
recovery where they have a second customer. Share physical intent, not
identical finished frames: use body-relative targets, anatomy-aware reach,
stance, handedness, timing, asymmetry, equipment and style parameters where
needed. Override or author a unique action when a generic recipe is not good.
Do not force non-humanoids into a human rig.

Fia is already in the character catalog as `npc_fia` with a chargen sheet;
she is not in the reviewed Smash roster. Use her existing character row and
art ownership. Give her a real repertoire, seat terms and roster entry;
verify the prepared body has the intended moves, not a generic fallback.
Use her established character identity and abilities to design a distinct
kit (the exact moves are open). Do not change her ordinary NPC disposition
just to make her playable in Smash. Reuse a selected Alice motion
improvement on Fia and show both in the running game. Document what required
new per-character code or asset work, remove avoidable duplication, and
record the short repeatable onboarding path in the existing authoring guide.
Do not introduce a framework solely to count code or require zero unique art.

### 6.2. GNU-ton is the real combat customer

See [GNU-ton as a fighter](../game/gnu-ton-fighter.md) and the existing boss
fight plan. The reviewed boss duel lowers a selected subset of fighter moves
through `game/ambition_content/src/bosses/gnu_ton/duel.rs` and the conductor
chooses actions. Its `duel_choices` already calls the fighter brain's
`coverage_fit`; build on this seam. Sharing a `MoveSpec` or a coverage
score does not by itself prove shared combat decisions. Review the current source and find what still
prevents an engaging fighter duel. Do not equate the giant's pattern attacks
with the scholar's fighter actions.

Use the existing fighter brain and ordinary body action path as the target
for the scholar's reusable combat decisions. Let the encounter conductor
own phase, platform bounds, scripted transitions, giant actions, home
health and permitted moves. Let the combat controller choose and execute
legal movement, spacing, defense, punishes, follow-ups and recovery inside
that envelope. Adapt observations, legal action set and support queries as
needed; do not create a second independent fighter brain or require Smash
seats, stock rules or blast zones in the boss fight. Replace obsolete
scripted combat choices incrementally when the shared path can serve the
actual encounter; retain authored boss beats and restrictions. No blanket
requirement to give the scholar every Smash move in the boss. In particular,
portal recovery must work for his playable fighter; choose an appropriate
portal return for the encounter without breaking its phase design.

In the first boss witness, the player must be able to bait an attack, dodge
or space it, punish the opening, and see GNU-ton react and adapt. He must
have useful attack choices at multiple ranges and heights, recover when
knocked away as allowed by the phase, and present real openings. Test that
he does not defend forever, attack the wrong space, or switch to a scripted
win merely because an opponent is nearby. Use ordinary inputs and a real
encounter capture. Compare the same fighter in Smash and the encounter;
explain intentional differences in health, movement, available actions and
AI constraints. Fix common failures at the common owner. A stronger bot
that simply ignores commitments or reads hidden inputs is not a better fight.

## 7. Acceptance and transfer

A reference fighter is ready for expansion when a reviewer can do the
following in a real match, with the intended control scheme and camera:

- Move, jump, turn, attack and defend without unexplained input loss or
  visually wrong transitions. Use the intended attacks in their situations.
- Read a missed attack, a blocked attack and a landed attack. Identify at
  least one meaningful opening, a useful follow-up and a way to answer it.
- Recover to actual stage support, or understand why the chosen recovery
  failed. See the end of hitstun, landing, tech or getup and resume control.
- Distinguish the two fighters' game plans from their motion and attack
  choices, not their names or damage values. Prefer an engaging match to
  equal damage or identical move counts.
- See the threat and its outcome without the debug overlay. Hear impact,
  defense and misses as distinct events. Review at normal game scale.

A headless trace proves mechanics only. A rendered take proves a selected
view and scenario only. Human play remains the final feel review. Report
unrun checks, reference limitations and open issues. A difference from Melee
needs a reason if it matters to a selected exchange, not a blanket parity
waiver. Do not claim a fighter is polished because an agent produced a green
suite or because it behaves like Melee. Use real matches to choose more changes.

Transfer only what fits the environmental creature's intended role. A goblin
NPC can use a subset of the fighter's actions and a slower tell or different
recovery under home rules. A drake need not learn a grab or air dodge. A
fridge can use the same threat and reaction contract with its own cold-air
art. Keep the same native body capability path, separate control policy and
appropriate game-specific tuning. The environmental campaign still owns
creature anatomy, disposition, encounter design and actual home play.

The campaign succeeds when:

- A small reference cast produces readable, engaging human and CPU fights.
- GNU-ton's actual fighter phase is a better fight against Scout, with
  observable choices and counterplay from shared combat capabilities.
- Alice's improvements benefit Fia, and Fia is playable with a distinct
  kit through the ordinary authoring and runtime path. Report the remaining
  marginal authoring work; do not claim ease of expansion without this test.
- The current protected concepts work in real gameplay, including both
  portal recoveries, Mary-O's Mario-like combat, and the Oiler form change.
- At least one ordinary Ambition encounter benefits from the same combat
  improvements. Show the effect under home rules.

The agent can close implemented packets with reproducible input, rendered
and trace evidence, and explicitly identify remaining human feel review.
Do not make a subjective claim of final polish without that review. More
stages, menus, a full-roster rewrite, complete balance, new mechanics for
their own sake, and a perfect CPU ladder are not prerequisites.
