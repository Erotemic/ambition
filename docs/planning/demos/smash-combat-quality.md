# Smash combat quality campaign

**State:** proposed execution plan, 2026-12-07. The maintainer wants better
fighter combat before the large environmental creature attack campaign.
Smash is the controlled test of combat quality for Ambition. Promote this
bounded combat pass, not all of D72. The flagship remains the primary game.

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

A player must want to fight another round with the same fighter. The player
must be able to move with purpose, choose an attack for the situation, see
what happened, respond to the opponent and learn from a loss. A character
must have a reason to choose more than one attack. The opponent must have
an answer to its strongest options. A powerful move is useful if its cost
and counterplay are clear. Exact competitive balance can wait.

A good fighter is the combination of movement, normals, aerials, specials,
defense, recovery, reactions, sound and art. The combination must work in a
fight. A long list of executable specials, a good contact sheet or a CPU
win rate is not that proof. Keep Ambition's authored mechanics and its
distinct movement rules.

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

## 2. Start with a reference cast, not the entire select grid

The authored list in `game/ambition_demo_smash/assets/data/smash_rules.ron`
has 25 slots. Preparation filters it by installed content and stand-in
policy. Use the hosted full composition for the reference cast. Inspect the
prepared body, selected form, effective repertoire and facet; the declared
list alone does not prove that a fighter is available or has a usable kit.

| Proposed witness | Why it is useful | Initial intent to test |
| --- | --- | --- |
| Scout (`player_robot_v3`) | Shared flagship body and Smash-specific verb facet | Responsive blade fighter; pressure, air control, spacing, landing, follow-ups and safe recovery. Preserve approved blade and reach behavior. |
| Goblin (`goblin`) | Ordinary environmental enemy and playable fighter share anatomy and attack authoring | Short sword and close-range pressure, useful low/air coverage, movement and capture. Give the opponent a way to escape and punish. |
| Oiler (`npc_oiler` and `npc_oiler_buff`) | Two distinct kits and a live form transition already exist | Range and set-up versus close-range commitment; neither form is an upgrade in power. Exercise real form changes, entry/exit and both recoveries. |
| Pirate Admiral (`npc_pirate_admiral`) | Distinct art, projectile and ride recovery | A focused witness for the shark return and mounted control; not a requirement to polish the entire kit before the first bout. |
| Pointed Polygon (`pointed_polygon`) | Rigged sword body with explicit reaction and recovery motion | A focused witness for directional coverage, multihit, counter and pose transitions. |

The first playable pair is Scout and Goblin. Polish the complete ordinary
combat loop of those two before a broad pass. Then add Oiler's two forms.
The Admiral and Polygon can expose common failures earlier when a specific
scenario needs them. Add a ranged or non-humanoid witness, such as
Projectile Polygon, when a real need is not covered by these witnesses.
These choices are proposals. Do not remove other fighters from select.

The Oiler lane records the maintainer's warning that no existing fighter
is yet a good template. Treat all current kits as candidates, not a gold
standard. Preserve the reviewed move ideas; improve their execution.

## 3. The fighter authoring loop

Do the following for one fighter, then play it against a different fighter.
Do not assign a whole roster of independently authored moves before a pair
has a good fight. Use the references to help find and correct weaknesses, not
to fill a checklist of borrowed mechanics.

1. **Design the game plan.** Write a short description: preferred distance,
   speed and movement, ways to enter and escape, ways to start and finish
   an exchange, aerial role, recovery limits, weaknesses and answers. Use
   the current moveset as evidence, not as a constraint on unreviewed moves.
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
   to control, interruption and cleanup. Keep approved concepts. Do not
   add a new mechanic merely to make the four buttons different.
6. **Author the complete action.** Use the existing rig, motion and part
   tools in code. Make anticipation, weight shift, contact, follow-through,
   return to stance and interruption readable. Use actual grip, limbs and
   body shape. Aerial attacks must show direction and momentum. Shared
   motion recipes are useful when the physical action is the same; they
   must not erase a fighter's silhouette or style. Inspect both facings,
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

| Packet | Work and review result |
| --- | --- |
| FQ1: baseline pair | Record a short real Scout/Goblin bout; inspect their effective kits and a few failed or weak exchanges. Compare ground attack transitions and aerial landing against Melee and the available modern reference. Use the comparison to improve one useful ordinary attack and one counterplay sequence per fighter. Fix selected shared action, geometry or presentation failures. Deliver before/after play evidence, not just a report. |
| FQ2: complete the pair | Review normals, aerials, grabs, specials, movement and reactions on both. Tune their game plans against one another. Make a short controller match enjoyable and readable. Resolve selected recovery and floor cases through their existing owners. |
| FQ3: different play styles | Add both Oiler forms to the same loop. Retain the geyser and transform rulings. Run the Admiral return witness and Polygon reaction witness as needed. Show that the method works beyond ordinary sword attacks and that both Oiler forms have a reason to exist. |
| FQ4: CPU fight quality | Verify selection, approach, spacing, attacks, defense, escape and actual recovery in the same reference matches. Use an evidenced admission or execution fix before tuning scores. Check passive-opponent and mirror controls and use the shipped ladder. No arbitrary win-rate goal. |
| FQ5: transfer and expand | Reuse a proven blade/weapon, body strike and effect or projectile in ordinary Ambition rooms. Check effective repertoire, real provocation/AI, telegraph, miss and punish with Scout. Then review the remaining Smash cast in small play-style batches and continue NPC-KIT-1/2 family batches. Fix isolated broken NPC attacks when needed even before this packet. |

FQ1 must deliver gameplay changes early. Reference study alone cannot
close a packet. Do not stop after a design report. FQ2 is the first reference-pair
milestone. FQ3/FQ4 prove broader transfer rather than require a full roster
rewrite. Engine tasks remain with their existing owners. Use the cheapest
local proof for each invariant and narrow regression tests for new durable
mechanics. No new startup validation or artwork-count gates. A warning is
sufficient for valid but incomplete authored content; preserve safe play.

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

The campaign succeeds when a small cast produces a good fight and at least
one ordinary Ambition encounter benefits from the same improvements. More
stages, menus, roster size, new mechanics, complete balance, and a perfect
CPU ladder are not prerequisites.
