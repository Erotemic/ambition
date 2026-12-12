# Combat reception and injury ownership

**State:** PARTLY IMPLEMENTED. Source rechecked at `c903d99e8c2e`,
2026-11-29.
CR1's first publication slice, strike origin, typed reaction data and ACT1's
move-interruption result are done; finalization landed 2026-12-12. CR2
remains open. The
current review added two bounded CR1 cases: preserve authored zero during
outgoing melee scaling, and publish the reaction earned by this hit rather
than a retained body timer. Both landed 2026-12-01. This was a source and fixture read, with a
separate branch model; no native simulation or performance test ran.
**Selection:** [ARCHITECTURE-COMPOSITION](../queue.md#architecture-composition--link-owned-facts-and-preserve-causal-boundaries).
**Contracts:** [combat model](combat-model.md),
[projectile contact](projectile-contact-protocol.md), and
[authored technique admission](authored-technique-admission.md).

## Decision

A strike has several results. Preserve each result at its owner, then publish
the related facts together. Do not infer one result from another.

| Fact | Question it answers | Why another fact is insufficient |
| --- | --- | --- |
| Contact | Which physical surface did the strike reach? | Overlap does not establish accepted damage or a move confirm |
| Surface reception | Did that surface ignore, block or accept the strike? | A shield block and a protected impact can both change no HP |
| Health reception | Which body accepted which injury or defense cost? | The struck body can be a fist whose injury belongs to its rider |
| Physical reaction | What launch, hitlag or other reaction was actually applied? | A boss can lose HP with no launch; a windbox can move a body with no HP loss |
| Move and damage credit | Which move occurrence connected, and what change may be credited? | Surface impact and recipient injury must not produce two confirms for one routed strike |

The first packet unifies result publication for existing receivers. The
second uses that result for GNU's existing fist-to-scholar injury relation.
Neither packet changes contact geometry or requires a general damage graph.

## Current evidence

| Source | Established fact |
| --- | --- |
| [`BodyHitReporter`, `BodyHitResolved`](../../../crates/ambition_damage/src/reception.rs) | Native reception retains source and victim identities before retirement |
| [`BodyHitResolution`](../../../crates/ambition_damage/src/lib.rs), [`BodyHitReporter::connect`](../../../crates/ambition_damage/src/reception.rs) | Health/defense decisions and native connect publication remain separate operations within the reporter contract |
| [`apply_actor_hit`](../../../crates/ambition_platformer2d_actor/src/body/damage/actor_hit.rs) | Actor reception is reported before reaction; a second call later publishes connect or block |
| [`state_boss_reception_facts`](../../../crates/ambition_boss_encounter/src/ecs/reception.rs) | A boss is received by `apply_actor_hit` like any body; its encounter states its reception (`Invulnerability::ENCOUNTER`, `HealthFloor`, `TurnsBlows`, `CombatTuning::blows`) before each hit |
| [`mark_move_playback_resolved_hits`](../../../crates/ambition_combat/src/moveset/mod.rs) | `connected_hit` reads `ResolvedBodyHit`; `landed_hit` is a different overlap fact |
| [`mount_view`, `pass_limb_blows`](../../../crates/ambition_boss_encounter/src/conduct.rs) | GNU's limb damage is reconstructed from missing HP, healed, and directly subtracted from the scholar |
| [GNU conductor](../../../game/ambition_content_modules/src/gnu_ton/conductor.rs) | `lost_health` drives a one-blow opening rule and separate clash behavior |

The completed BOSS-CHARACTER work unified definition, identity, construction
and observations. It did not establish a single final hit publication. Keep
that receipt; this is a different boundary.

## CR1 — Finalize one native hit outcome

### Failure and customer

The missing boss and lethal home-body connect publications were repaired
by the first slice below. Do not reopen them. The remaining boundary is
that receivers still decide separately when to publish reception, connect
and reaction. Typed statuses and ACT1's exact move-interruption result now
cross that boundary. Keep those receipts. The remaining publication can
still report an earlier hit's retained timer as this hit's reaction, and
the outgoing melee adapter can change an authored zero before reception.
`OnHit`/`Connected` consumers and impact feedback remain customers of one
honest final result.

### Shared operation

Extend the existing damage reporter with one finalization operation. Capture
source, target, room, contact and move occurrence while they are valid. Retain
that context while the receiver resolves health and reaction. Finalization
takes the actual decisions and produces the existing typed projections:
native reception, move connect/block, and the reaction facts those consumers
need. It must not require each receiver to remember independent publication
calls with repeated identity and damage fields.

Keep reception and reaction separate fields. `BodyHitResolution` alone is
not enough to determine the complete result. A training body, a peaceful
protected body, a guarded hull, armor, a wallet shield and a windbox have
different rules. Do not use `damage > 0` or `resolution != Ignored` as the
whole connect rule. State the resolved surface decision and actual reaction
explicitly, then let the common finalizer derive its projections.

Preserve these cases:

- A damaging boss hit confirms once with the applied amount, even with no
  victim launch or hitlag. Zero reaction is an explicit valid result.
- An accepted lethal strike reports its actual injury and move credit once,
  before lifecycle handling loses the context. Keep its existing death
  behavior and explicit absence of an ordinary victim reaction. This corrects
  the missing home-body lethal connect; it does not invent extra hitlag.
- A guard block publishes block, not connect. A not-yet-resolved hit is
  neither a block nor a miss.
- Phase-invulnerable rejection does not become a connect because geometry
  overlapped. Protected local feedback does not by itself prove connect.
- A zero-damage hit that actually has a permitted body reaction keeps its
  existing connect policy. Armor and wallet rules retain their own decisions.
- Match freeze reads the hitlag the reaction actually earned. Do not move
  publication earlier and accidentally report zero for ordinary actors.
- Move credit retains `attacker_move_instance`; a late result cannot confirm
  the attacker's replacement move. Source identity remains available after
  source retirement.

For a direct hit, surface and health recipient are the same occurrence.
Represent that as the ordinary case. The result can later carry a distinct
health recipient for CR2. Do not route every ordinary hit through an object
graph or duplicate its complete context in two persistent journals.

Capture identity before lifecycle effects. Finalize after the required
reaction decision, then let existing owners run their consequences. The
current actor and home-body roads have different resolution cuts; retain
those cuts in this packet. Keep early overlap/stale accounting, immediate
projectile interception, later damage reception and body retirement distinct.
This is not a new event ordering service or a universal death handler.

### Ownership and removal

`ambition_damage` owns finalization and its result vocabulary. Its reporter
already captures identities and it already depends on `ambition_combat`,
which owns move-confirm and hitlag consumers. The actor integration supplies
native receiver policy and calls the shared operation. Pure portable
reception values remain in their current port owner.

Remove caller-managed duplicate publication of `BodyHitResolved`,
`ResolvedBodyHit` and `BlockedBodyHit`. The typed streams can remain as
projections if their consumers need different read cuts. Remove repeated
construction of attacker, victim, source, amount and move fields. Preserve
feature hit deduplication and early overlap markers: they answer different
questions and are not redundant events.

### Proof

Preserve the completed move-attributed boss witness in the
[native damage tests](../../../crates/ambition_platformer2d_actor/src/body/damage/tests.rs).
The remaining finalization work must keep one reception and one connect
with the same attacker, move occurrence and resolved amount. Complete the
phase-immunity and lethal home-body controls where still absent. Use the
existing guard/wallet and zero-damage cases when changing their finalization;
do not rerun the closed missing-connect investigation.

No broad new matrix is required. The risk is inconsistent outcome publication,
not all combat tuning. Report publication and lookup counts if cost is
measured; this packet makes no frame-time or binary-size promise.

### CR1 first slice done (2026-11-22)

Commit `25d2c5ae` made `BodyHitReporter` own the move outcome beside the
reception record. Its `connect` and `block` operations build
`ResolvedBodyHit` and `BlockedBodyHit` from the hit the road resolved, and the
`resolved`/`blocked` writer fields and the free `publish_resolved_hit` /
`publish_blocked_hit` helpers are gone from both roads. A damaging boss hit
now connects once with the applied amount and zero hitlag; an accepted lethal
home-body strike connects once with zero hitlag before the death arm, with no
launch invented. A guarded boss, an invulnerable phase and a wallet keep their
own decisions (no connect). Witness: `a_damaging_boss_hit_confirms_the_move_that_landed_it`
(attacker, move occurrence 7, amount equal to the HP lost; a guarded boss as
control).

**Finalization landed 2026-12-12.** `BodyHitReporter::record` returns a
`HitReception` captured at the reception cut, and both roads complete it with
`finalize(reception, HitReaction)`. A road states only what the body did:
`None` (a guard, a body that stands, a lethal hit), `Earned { hitlag,
interrupted_move }`, or `Reset` (a safe respawn). The reporter derives the
move outcome from the resolution: a block for `Blocked`; a connect for
`Damaged` and `WalletShielded` unless the body was reset; nothing for
`Ignored`, `Protected` or `Armored`. `connect` and `block` are private, so a
road can no longer pick its own projection. The mapping preserves both roads'
earlier publications, including the home road's safe-respawn and armor
absences, which are now stated in one place rather than by omission.

**Open in CR1:** the lethal home-body unit witness; the phase-immunity
control on a constructed boss.

### Immediate consumer: action interruption

[ACT1](body-action-execution.md#act1--accept-and-interrupt-actions-at-the-owning-cut)
is implemented by `423abd51` (2026-11-23). Both receivers use the unconditional
`reaction_interrupts` decision and capture the victim's current move
occurrence. `ResolvedBodyHit.interrupted_move` carries it in every build.
`mark_move_playback_resolved_hits` ends only the matching victim playback;
a late result cannot end its replacement. Armor, gusts and damage-only hits
retain their distinct policies. Lethal and boss handling keep their own
teardown.

Guards: `a_reaction_interrupts_only_when_it_launches_or_holds`,
`an_interrupting_reaction_ends_the_victims_move_and_only_that_use`, and
`a_launching_hit_ends_its_victims_move_and_armor_keeps_it` in the native
actor receiver. These existing tests were read, not rerun, for this review.
The remaining finalizer must preserve this result and occurrence check;
the absence of a general finalizer does not make ACT1 absent again.

### Carry attack origin through strike creation and contact

**State:** DONE by `9af463c7`, 2026-11-23; source rechecked 2026-11-29.
The module body-strike adapter lost its submitted move occurrence, and early
contact credited whichever move the attacker was playing at reception.

- **Construction:** `spawn_body_strike` requires `StrikeOrigin::Move(occurrence)`
  or `Independent` and installs `AttackerMoveInstance` for a move-owned strike.
- **Lowerer:** `lower_body_strikes` passes the submitted request's host-set
  occurrence through `StrikeOrigin::of_occurrence`.
- **Early contact:** `LandedBodyHit` carries `attacker_move_instance`.
  `mark_move_playback_landed_hits` marks and stales only the named use, through
  the same `verdict_belongs_to` rule that accepted connect already used.

The recorded temporary probes checked matching, old and independent
occurrences at construction and contact; they were then removed. The
recorded ground-slam trace through the Smash module did not run because
that environment had no music registry. This review does not turn that
limit into a native integration receipt.

**Standing contract:** preserve early overlap, first-contact staleness and
per-volume on-hit effects as separate facts from accepted reception. Never
recover origin from current playback. A lingering strike retains its origin
without becoming owned by that move's remaining lifetime; keep its authored
lifetime and anchoring. This needs the carried occurrence and an equality
check, not a history search or lifetime registry.

### Bind a hit's reaction to its accepted reception

**State:** DONE for the four duration statuses; receipt below. The former
contact callbacks could install a status on a refused hit or replace a later
hit's launch. Prepared hit data and native reception now own that choice.

Keep status intent beside optional launch. A valid status with no launch can
still act; armor and stance decide its permitted reaction. Burial and crumple
replace a grounded body's launch. In the air they keep the ordinary launch.
Paralysis holds motion and delays launch/stun; freeze blocks control while
motion continues. An accepted hit can replace an earlier hold without
clearing its own new status.

The ordinary hit remains a direct native operation. Content selects typed
reaction data without a character-name branch or an inline module call.
Do not restore the four duration-forwarding modules. This does not move every
on-hit effect from contact to accepted damage: pogo, capture and other
procedural aftermath retain their own native admission and completion rules.
A callback that names only a body must not claim to replace a particular
hit's reaction. The remaining finalizer must preserve the current
actor and home-body resolution cuts.

### Reaction-data refinement done (2026-11-23)

Commit `82150858` added prepared `status: Option<HitStatus>` in
`ambition_hit_spec`. The catalog validates kind and duration and refuses a
status on a windbox. Construction carries it through `Hitbox.status` and
`HitEvent.status`; both accepted-hit receivers pass it to
`apply_body_hit_reaction`. The shared reaction applies armor, stance and
replacement policy there. Ignored, blocked and protected hits install none;
armor that absorbs the launch also absorbs the status.

The four `ambition.combat.paralyze/bury/freeze/crumple` ports, their lowerings
and the `smash.*` forwarding modules were deleted. Bob, the Patent Clerk, the
Cellular Automaton and Alice select `status:` in their movesets. Guards:
`hit_status_tests` (stance, replacement, armor, gust and status without launch),
`an_actor_installs_a_hits_status_only_when_it_accepts_the_hit`, and the app
fixture `the_home_receiver_installs_a_status_only_for_a_hit_it_accepts`.
These existing tests were read, not rerun. Pogo and other contact effects
retain their current meaning.

**Separate native-capture follow-up:**
[AC3](native-action-completion.md#ac3--replace-a-hit-reaction-only-with-an-admitted-capture)
now traces `lower_struck_seizes` through complete native admission. One
Goblin strike can request several captures, clear every reaction, then win
only one. The contact stream also does not identify an accepted receiver
reaction. Retain that context and replace only the winning capture's
permitted reaction after its first pose is admitted; refusal preserves prior
and pending reactions. Keep actor/home reception cuts distinct, ordinary
hit-beats-grab and native participant policy. This is fallible relation
work, not a fifth duration status or a prerequisite for the completed
migration. REL5/REL6 separately own terminal consumption and held-step motion.

### Publish the reaction earned by this hit

**Landed 2026-12-01.** `apply_body_hit_reaction` now returns
`HitReactionResult { hitlag, outcome }`: `hitlag` is the duration this hit
earned (zero for a gust), separate from the retained
`BodyCombat::hitstop_timer`. The actor and home receivers pass
`reaction.hitlag` to `BodyHitReporter::connect` and no longer read the timer
back; ACT1's interrupted occurrence and the hold consumer are unchanged. A
temporary probe (not kept) drove one body's `BodyCombat` through a strike, a
gust and a weaker strike. They earned 0.101, 0 and 0.036 s while the
retained timer stayed 0.101 s, which the old readback would have published
for all three. The native producer-to-consumer witness described below
(real move-owned hits through the hold consumer, a disabled-freeze room, the
staged home receiver) was not built. Combat 908, damage 58, actor 595 and
28 hit-reception app tests pass.

The audit that opened the case follows.

**Open CR1 case, source rechecked 2026-11-29.**
[`apply_body_hit_reaction`](../../../crates/ambition_combat/src/hit_reaction.rs)
earns zero hitlag for a gust and preserves the body's existing hitstop.
For a strike it writes `max(existing, earned)`. Both
[`apply_actor_hit`](../../../crates/ambition_platformer2d_actor/src/body/damage/actor_hit.rs)
and the [home receiver](../../../crates/ambition_damage/src/lib.rs) then pass
`combat.hitstop_timer` to `BodyHitReporter::connect`. Thus
`ResolvedBodyHit.hitlag_seconds`, whose contract is the duration this connect
earned, can instead contain an earlier hit's remaining duration.

The actor case can pass native eligibility. A move-owned strike arms no
blanket damage-invulnerability window. Hitstop itself is not an invulnerability
gate in `BodyCombat::vulnerable` or `body_vulnerable`. A distinct, eligible
move's gust can therefore be received while that timer remains. Keep the
attacker unmarked by `PlayerEntity` in this witness so the independent zero
clamp below cannot mask the case. Use separate move owners or pulses so the
normal hit ledger and sweetspot rule do not reject the second hit.

The [impact hold consumer](../../../crates/ambition_combat/src/impact_hitstop/mod.rs)
accepts `Melee`, `Projectile` and `Pogo`; it intentionally has no windbox
classifier. A published positive duration can start a hold in a free,
freeze-enabled room, capped by that room's feel policy. This is not a claim
that every such gust starts a new freeze: active holds are not extended,
per-body hitlag rules request no world freeze, and `Contact`, `Hazard` and
`LeftTheWorld` retain their existing exclusion. A valid hitlag scale can leave
local hitstop after a capped world hold expires; the native witness must
establish that state if it claims a newly armed hold.

**Replacement:** let the native reaction return its hit-local earned duration
as unconditional gameplay data, separately from the retained body timer.
Pass that value to the existing reporter and CR1 finalizer. Preserve ACT1's
exact interrupted occurrence. Remove timer readback at the two receivers;
do not clear the earlier hit's timer, infer the duration from its delta, or
teach the hold consumer a second windbox rule. A scalar result needs no
registry, persistent event history or extra body scan.

**Bounded proof:** join the actor receiver to the existing hold consumer.
After a real move-owned hit, receive a zero-damage gust and assert zero
published hitlag while earlier local hitstop remains. Also check a fresh
ordinary hit, a weaker hit under a longer retained timer, an already active
hold, and a room with world freeze disabled. Repeat the publication check
through the staged home receiver without changing its first-hit arbitration.
The existing `a_gust_refunds_no_dodge_clears_no_helplessness_and_earns_no_hitlag`
starts with a default timer. The existing
`a_connect_that_earned_no_hitlag_arms_no_match_freeze` supplies a zero-duration
resolved message directly. Both remain useful guards; neither tests this
producer-to-consumer boundary. Source inspection and a branch model establish
the publication mismatch; no native witness ran in this audit.

### Preserve authored zero through outgoing melee scaling

**Landed 2026-12-01.** The outgoing melee scale uses
`ambition_combat::hitbox::scale_authored_damage`, the rule hitbox staling
already used: a real hit keeps at least one, and an authored zero stays
zero. A temporary probe (not kept) copied
`player_melee_damage_scales_with_the_outgoing_slider` with the authored
amount as a parameter. Before the fix, a controlled attacker's zero dealt 1
at scales 0.25, 1 and 4. After it, zero dealt 0 at each scale, two dealt
1, 2 and 5 (capped by the victim's health), and an unmarked attacker's zero
dealt 0 in both runs. Combat 908, actor 595 and 36 damage app tests pass.
The real-hitbox gust run that the bounded proof below describes was not
made. The attacker query is now `controlled_attackers`, not the
`PlayerEntity` marker described below.

**Was an open CR1 case, source rechecked 2026-11-29.**
[`apply_feature_hit_events`](../../../crates/ambition_platformer2d_actor/src/body/damage/mod.rs)
scales `Melee` from an attacker carrying `PlayerEntity` with
`round(damage * outgoing_scale).max(1)`. At even the neutral scale, this turns
an authored zero into one before the actor receives it. This query is the
home-body marker; it is not a query for every body with `DrivingParticipant`.
Do not claim broader controller coverage from its variable name.

The [hitbox staling rule](../../../crates/ambition_combat/src/hitbox/mod.rs)
preserves authored zero, and `resolve_body_hit` also preserves a raw zero.
Neither can recover zero after this intervening adapter changes it. The
[goblin's `dirt_kick`](../../../game/ambition_content/assets/data/movesets/goblin.ron)
has a separate zero-damage windbox beyond its damaging kick. It is a concrete
authored input for this composition; this review does not claim that the
shipped default home body currently selects that move.

**Replacement:** preserve zero at the outgoing scaling boundary and keep the
existing minimum for positive authored damage. Remove the unconditional
floor there. Use the existing amount rule where ownership permits reuse;
this is not a new damage-policy framework or a reason to change independent
breakable, armor or wallet policies.

**Bounded proof:** extend
`player_melee_damage_scales_with_the_outgoing_slider` with zero at neutral,
low and high scales while retaining its positive-damage minimum. Send the
same authored gust through the real hitbox and actor receiver with and
without `PlayerEntity` on its owner. Assert zero health cost and normal push
in both cases. Place the target beyond the damaging kick so that sibling
volume cannot hide the gust. Keep non-melee and unmarked-attacker controls.
The existing fixture always supplies damage two; it does not test authored
zero. The branch result is source-derived, not a native gameplay measurement.

## CR2 — Route limb injury without an HP mailbox

**Held 2026-12-12: no customer.** GNU-ton's duel stopped passing fist
injury to the scholar in `890fa883c` (2026-12-03, "Make the giants a
battlefield"): the conductor submits no `ambition.boss.limb_blow`, and no
tracked module, script or game source does. The port and its lowering
(`pass_limb_blows`) remain, with the defect described below (it bypasses
the floor and the wallet shield), and only their own unit test as a
caller. Build the relation when an authored creature next routes limb
injury to another body; do not rebuild it for the retired GNU rule.

### Failure and customer

`MountLimb.lost_health` is `max - current`. The conductor sees only that
scalar and sends `LimbBlow { slot, pass }`. The native adapter recomputes
the deficit, heals the limb, checks phase immunity, and calls the scholar's
`health.damage` and phase `kill` itself.

The original strike is no longer available. One hit, several hits, a health
cost or damage followed by a partial heal can produce the same deficit.
The scholar's injury has no retained striker, move or contact. It bypasses
the ordinary boss health floor and wallet shield. For example, at 3 HP with
a floor of 2, four missing fist HP can kill the scholar through the forwarding
adapter; the ordinary boss receiver would admit only one HP of damage.
Floor and wallet are supported composition cases, not defenses found on the
shipped GNU encounter.

The authored rule is established: [one blow through an open fist](../game/bosses.md).
The giant remains a mount; encounter membership must not add damageability
to it. Independent limb health remains valid for other authored creatures.

### One optional relation

Use a held native relation for a currently open limb. It binds:

- the exact struck limb occurrence;
- the exact scholar occurrence that receives injury;
- the authored opening occurrence and its remaining one-blow allowance;
- an explicit cap on injury from one accepted blow.

The conductor declares the relation before Combat Resolve. Native reception
reads it only when a hit reaches that limb. Ordinary bodies retain their
direct path with no relation traversal or extra population pass.

Keep the current request authority: the portable declaration names a limb
slot, opening and cap under the invoking scholar. Native binding follows
`submitted.scope` through `RidingOn` and `LimbRig` to its exact limb. A pair
of object references in the same authority does not grant permission to
redirect arbitrary bodies' injury. Retract the active route when that riding
or rig relation changes.

The opening is not the limb's permanent identity and not its offensive
hitbox rearm generation. In phase 1, use the relevant new punch/kick or
hammer opening. In phase 2, use each fist's new stuck interval. Holding the
same opening across ticks must not refill an allowance that native reception
already spent. Retraction removes the relation; a new occurrence can grant
a new allowance. The allowance and held relation follow existing rollback
ownership and room retirement. Both endpoints must belong to the same
supported simulation authority; this packet adds no cross-island injury.

Keep this first relation in the existing boss/limb domain. The portable
declaration belongs in `ambition_boss_special_port`; the held relation and
opening state belong in `ambition_boss_encounter`. These owners already
describe the conducted limbs. The damage integration consumes the relation.
Do not add a generic redirect callback, recursive graph or new crate.

### Ordered resolution

1. The normal geometry and contact owners select the real fist. Projectile
   interception still spends contact once; it does not retarget flight at
   the scholar.
2. Apply the fist's surface eligibility and response rules. Keep its real
   impact and contact point. A later health refusal cannot erase this fact.
3. Check the held opening and resolve the exact injury recipient. Apply the
   per-blow cap, then the recipient's phase/floor and supported health/defense
   policy. Do not test the scholar's hull geometry or hull guard again.
4. An ignored health decision leaves the injury allowance unspent. An
   accepted injury or accepted armor/wallet defense spends it once. Commit
   this with the native result, not with a script's prediction from HP.
5. Finalize one CR1 outcome with the real surface, recipient, surface
   reaction and recipient change. Emit one move confirm for the surface
   operation and one damage credit from the accepted recipient amount.
   Deliver the consumption fact to the conductor at its next read cut.

The scholar's `guarded` flag protects their own hull (`TurnsBlows`). GNU
deliberately allows fist punishment while that hull is guarded, so routed
injury applies the body's health policy below that gate: the phase
(`Invulnerability::ENCOUNTER`) and the floor (`HealthFloor`), not the
turning. The conductor no longer runs its own kill path (the encounter's
`update_boss_encounters` owns the death edge since 2026-12-06); it still
mutates HP directly, which this design replaces. It does not gain a
dependency on the actor monolith or damage adapter.

Do not run the ordinary mutating limb damage path and then undo it. Split
surface eligibility/reaction from recipient health mutation where this
customer needs that split. Preserve limb hit-repeat policy and guard effects
without spending or healing fictitious limb HP. Do not apply the same
incoming damage modifiers twice at two receivers.

One routed outcome needs both recipient identities in its read model.
For example, attacker recoil uses the contacted fist's location; damage
credit uses the scholar's accepted injury. Merely changing the old event's
`victim` to the scholar breaks the first consumer. Emitting a second ordinary
hit for the scholar duplicates confirm and credit. Adapt the small set of
consumers to the named facts instead.

| Consumer | Projection from the one routed outcome |
| --- | --- |
| Move playback | One connect/block decision with the original attacker and move occurrence |
| Attacker recoil and impact freeze | Struck surface, captured contact and actual surface reaction; recoil keeps its damaging-impact eligibility even if the recipient refuses injury; retain the surface's room/rule selection |
| Damage-taken reward, such as Limit | Health recipient and the amount that recipient accepted |
| Damage-dealt reward | Original credited attacker and that same accepted amount, once; retain the self-damage rule against the health recipient |
| Portable `hit_receptions` | Named surface and health-recipient decisions, with observer roles; a matching observer gets one row even if it has several roles |
| Conductor | Opening consumption and separate clash acceptance, with the contact/opening time |

The current portable value has one `victim` and `incoming` flag. Extend and
version that contract when CR2 lands. A limb observer must be able to see its
surface reception and a scholar observer their injury decision. An outgoing
attacker or room observer sees one operation, not a duplicate row for each
role. A direct hit has equal surface and health recipient and still produces
one row. Preserve existing per-handler budgets, order and truncation. This
is a bounded projection of the native result, not another event dispatcher.

The conductor's next-cut state must not depend on that truncatable stream.
Retain the accepted clash and injury-consumption facts in the native opening
state and expose them through `MountView`. Include opening identity, impact
time/contact and recipient decision. Transient `BodyHitResolved` messages
clear on rewind; they cannot own a pending next-cut obligation. Keep one
bounded opening state per declaring source occurrence and limb slot, with
its last opening serial and spent markers. Route withdrawal stops new use
but does not erase those markers or refill the same opening. A new opening
replaces the old state; source/limb retirement removes it. No general event
history is needed for this consumer.

### Explicit gameplay policy

**Cap:** preserve the full-health fist's present upper bound as an authored
per-blow injury cap. The current hands and hoof use a 42-HP character
definition in the
[character catalog](../../../game/ambition_content/assets/data/character_catalog.ron).
Migrate that value into the injury policy; do not read a mutable limb HP pool
to obtain it at impact. The cap can then change independently of whether a
limb has its own health. This deliberately stops aggregating unrelated HP
changes and removes the effect of pre-damaging the fist as a transfer queue.
It does not silently allow an uncapped high-damage strike.

**Timing:** select same-cut recipient resolution for this first packet. The
current conductor reads the last Combat step's deficit in WorldPrep, so this
moves scholar damage one tick earlier. Its phase progression and next
conductor's `last_health`/reflex decision can change at that boundary. Check
that edge in the real encounter. If an authored delay is required, retain
the accepted blow with its provenance as bounded rollback state; missing HP
must not return as the delayed-work representation.

**Clash versus injury:** phase-1 clash currently sets `clashed_at`, recoil,
freeze and feedback even if the scholar is invulnerable. Keep a distinct
surface-clash acceptance fact. A refused scholar injury can leave the injury
allowance unspent while the clash episode still ends. Do not derive clash
from `injury_spent`. Record the contact/opening time needed by limb recovery;
do not substitute the next module invocation time for the impact time.

Clash and forwarding require a positive injury proposal admitted by the
fist's surface gates. A zero-damage windbox can keep its ordinary connect
without starting a clash or forwarding injury. Keep this damaging-impact
eligibility separate from the scholar's accepted amount: otherwise phase
refusal would also erase the fist's existing attacker recoil. The first
accepted clash sets a native per-opening latch immediately, even if scholar
injury is refused. Later hits in the same Resolve cut cannot clash again
while they wait for the conductor to set `clashed_at`. The retained clash
fact drives that later authored episode state.

These are proposed implementation choices, not new maintainer rulings. They
preserve the known one-blow and guarded-hull design and name the changes to
provisional HP-mailbox behavior. Agents can implement them without waiting
for a general damage-policy redesign.

### Removal and proof

Delete `lost_health` as a routed-hit notification, `LimbBlow`'s heal/pass
protocol, and `pass_limb_blows`' duplicate phase/flash/kill implementation.
The conductor reads native surface and opening outcomes for its state and
feedback. Delete its duplicate prediction of injury success and repeated
health-deficit checks. Keep its distinct authored clash episode state.

Replace the [test that manually subtracts fist HP](../../../game/ambition_content/src/bosses/conduct_limb_tests.rs)
with a real move or projectile against an open fist. Require one contacted
surface, the correct scholar recipient, retained source/move credit,
unchanged fist HP, and one confirm. A second strike in that opening cannot
forward another injury; a new opening can. Repeated holds of one opening do
not re-arm it. Check the cap, a phase refusal, and a floor or wallet defense
through the common recipient operation. Preserve clash on phase refusal and
check one phase-edge hit under the proposed timing. Rewind across a spent
opening and replay it through the existing populated fixture.

This removes health debit/heal repair, repeated deficit reconstruction and
module-side injury inference. Measure the extra relation/outcome work as well
as those removals. No speedup is established by source review alone.

## CR3 — A defeat that no hit caused

*Owner established 2026-12-11 (Jon, for O5; supersedes Q194).* A lethal hit
is not the only way an ordinary actor dies. A scene's `Fall` and a world that
takes a body (Mary-O's lava) each zeroed health with their own
consequences: the scene recorded the death, the lava did not. This packet owns that one operation in
the actor damage domain, next to the lethal hit and `enemy_death_flag`.

**Policy.** A defeat that no hit caused sets health to zero (the liveness
authority) and records the death under the body's placement respawn policy,
dated in the body's live room (ISL-2d), as a lethal hit does. An
`encounter:` id is left to its encounter. It has no economy: no bounty coin,
no heart, no drops and no death cue or accent, because nobody struck the
body. Its presentation belongs to its cause (the lava's splash, the scene's
staging). Every other consequence follows from zero health, as for any
death.

**Audit of the direct zero-health writes** (non-test source, parsed
2026-12-11 with `grep -rn "\.current = 0"` over `crates/` and `game/`; two
test-only writes, `ambition_interaction/src/lib.rs` and
`ambition_platformer2d_actor/src/body/actors/update.rs`, are not listed):

| Site | What it means | Owner after CR3 |
| --- | --- | --- |
| `ambition_cutscene_playback/src/lib.rs` (`Fall` beat) | A scripted death of an ordinary actor | CR3 |
| `ambition_demo_mary_o/src/castle_end.rs` (`the_lava_takes_the_boss`) | The world takes an ordinary actor | CR3 |
| `ambition_combat/src/extension/contact.rs` (`lower_body_defeats`) | A module's contact rule defeats a body and removes it at once (Sanic's badnik: its bounce, burst and sound are the module's) | Module (unchanged: recording a placement death here would make `ambition_combat` name `ambition_persistence`, and its one customer respawns on re-entry) |
| `ambition_boss_encounter/src/encounter_script.rs` (`ForceKill`) | An encounter kills its member and advances its phase | Encounter |
| `ambition_boss_encounter/src/life_switch.rs` | An encounter's life switch kills its boss and records the clear | Encounter |
| `ambition_boss_encounter/src/systems.rs` (death settles) | Liveness agrees with an encounter death reached with HP left | Encounter |
| `ambition_boss_encounter/src/systems.rs` (cleared placement) | A cleared boss is re-seeded as the corpse it was left as | Restoration, not a defeat |
| `ambition_boss_encounter/src/assembly.rs` | A cleared boss is built as a corpse | Restoration, not a defeat |
| `ambition_platformer2d_actor_spawn/src/actor_spawn/mod.rs` (2 sites) | A placement the save records dead is built dead | Restoration, not a defeat |
| `ambition_platformer2d_construction/src/lib.rs`, `ambition_breakables/src/construction.rs` | A breakable is restored broken | Breakables, not an actor |

The encounter writes stay with the encounter: a member's death advances its
phase and records its clear, which CR3 does not. The restorations replay a
recorded fate and must not record it again.

**Landed 2026-12-11.** `UnstruckDefeats`
([`unstruck.rs`](../../../crates/ambition_platformer2d_actor/src/body/damage/unstruck.rs))
is the operation: `defeat(body)` zeroes a living body once and writes its
death record through `SetFlagsRequested`, dated in its room. Its two
customers hold no health query of their own: the cutscene `Fall` beat
(`tick_active_cutscene`) and Mary-O's lava (`the_lava_takes_the_boss`). The
lava death now records a death as a lethal hit would; Mary-O's placements
respawn on re-entry, so the visible sequence is unchanged.

## Delivery and scope

CR1 ships first and is useful without CR2. CR2 is one shipped encounter
customer of the split between a hit surface and its health recipient. Add no
arbitrary fan-out, recursive redirects, shared-health graph or global damage
registry. A later customer must establish any further law it needs.

Death remains with the existing lifecycle owners. In particular, current
`DefeatCommitted` publication is not uniform across boss and home-body paths;
CR1 does not claim to complete all defeat subscriptions. That limit is not a
reason to replace the whole lifecycle system in this packet.
