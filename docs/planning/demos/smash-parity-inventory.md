# Smash parity — current feature inventory

This is the standing feature truth for the Smash demo: what ships, what is
partial, what is absent, and the clean implementation seam for each gap. It is
also the Smash execution order.
Product intent is in [`super-smash-siblings.md`](super-smash-siblings.md).
Body-generic combat ownership is in
[`../engine/combat-model.md`](../engine/combat-model.md). Do not copy open rows
into another Smash plan. **What is not playtested yet** is in
[`smash-feel-audit-2026-10-29.md`](smash-feel-audit-2026-10-29.md).
That audit's original implementation roadmap was substantially shipped in
October; a wired row here is still not proof of game feel.

Legend: `✔` shipped · `◐`/`~` partial · `▢` absent.
Effort: `S` small slice · `M` medium slice · `C` multi-slice campaign.
Engine: `—` content/demo/UI/presentation only · `E1` one small reusable engine
semantic (do it with the feature) · `E2` coordinated engine work with a clear
owner · `WAIT` do not expand the architecture for this yet.

## How to read and update a row

- `✔` means the mechanism is wired, correct and has an authored customer. It does
  not mean a player meets it. Before you mark a row shipped, make the mechanic
  appear in `match-report` or say in the row why it cannot.
- Pick the instrument for the question:

  | question | command |
  |---|---|
  | Is this mechanism wired enough to appear at all? | `cargo run -p ambition_demo_smash_app --bin smash_tool -- match-report 30 --runs 5` (engine-floor brains by default) |
  | Does a player meet it on the shipped ladder? | `smash_tool capture-probe --character <id> --ladder game/ambition_content/assets/data/fighter_brain_ladder.ron` (or `match-report --ladder <ron>`) |

  `capture-probe` measures one match; past the match length it measures an empty
  stage. One sample shows a move ran, never that it cannot run.
- Re-grep a row's concept, not its wording, before you work it. Row wording is
  the author's vocabulary, not the code's. Rows next to recently shipped work go
  stale first.
- A row with no mark means nobody checked. It does not mean absent.

## Smash-local P0: raw two-fighter combat semantics

**Closed on 2026-11-20.** The rows below retain the raw-combat gate's
implementation receipts. They do not prove the later action, clock, animation
or recovery crossings audited at `34b4ab0b7f4f`. Do not reopen S0 to select
those repairs. The current post-gate order is [§17](#17-current-implementation-order),
with the main Ambition work ahead of Smash-only polish.

| Order | packet | status | open work / closure contract |
|---|---|---|---|
| `S0.1` | Clash and projectile priority | ✔ enabled 2026-11-17 | Smash declares a damage window of 9.0. Shared arbitration resolves shots and ground swings before damage, with stable strike and shot identities; aerial swing pairs retain their pass-through rule. A match-path test clashes two authored George jabs without body damage and checks both interruptions. Rebound is the shared body reaction; defeated shots expire through their owner. Source: `30fed7fc7`, with native clash pieces in `c6a65c250`. Guard: `the_shipped_rules_clash_two_authored_ground_jabs_before_damage`. Human feel can refine the authored window. |
| `S0.2` | Grab-contact arbitration | ✔ | Shared combat scheduling resolves hit-before-grab and mutual grab parries: `release_interrupted_captures`, `CapturesAcquired` in `Settle`, `GrabsParried` and recoil. Knocked bodies neither acquire nor receive captures; mutual grabs rebound, while ordinary nonmutual grabs still hold. Production-path and mirror-order witnesses exist. An authored grab-beats-hit exception has no customer and is **not** an open task. Human feel remains unreviewed. |
| `S0.3` | Hit-volume target and interaction semantics | ✔ 2026-11-17 | Missing volume policy now uses shared typed hit values across melee, projectiles, scripts, and body reactions. Defaults keep ordinary hits. Projectile Polygon supplies each customer, including separate same-frame air and floor volumes. Source: `c6a65c250`; SDI refinements: `c7db30815`, `c63641d4c`. Guards: ranked posture tests, body reaction and SDI restore tests, projectile wire tests, and four headless match tests in `smash_hit_properties`. See [hit properties](../../systems/hit-properties.md). |
| `S0.4` | Airborne capture semantics | Closed by product ruling, 2026-11-17 | No airborne grabs. Standing grabs retain grounded capture rules. A tether may select a distinct aerial hit move through the ordinary moveset; that move damages or launches and creates no capture relationship. |
| `S0.5` | Threshold armor | ✔ for selected damage-threshold semantics | Damage threshold shipped: `ArmorPolicy::{None, Super, Damage{breaks_at}}`, authored as `WindowTag::ArmorUnder{damage}`. Plain `WindowTag::Armor` still lowers to `Super`. `>=` breaks; nothing accumulates; overlapping windows take the stronger. **Deferred extension, not an open gate or current maintainer question:** knockback-threshold armor lacks an authored customer and a chosen typed quantity. `HitKnockbackMagnitude` is `FeelScale` or `LaunchSpeed`; a bare `f32` threshold would be incorrect, and launch velocity is computed below the armor gate. Preserve this candidate in [tracks](../tracks.md#deferred-smash-semantics) and revisit only for a concrete move. See the `ArmorPolicy` doc. |
| `S0.6` | Localized hurtbox defense | ✔ | `HurtboxVolume::defense` and `HurtDefense::{Vulnerable,Intangible}` flow through `ResolvedHurtboxes::world_volumes` and all `strike_reaches_victim` callers; a vulnerable region still registers even when another region is intangible. Production resolver and publisher tests exist. No shipped move presently authors an intangible hurt region; that is a **customer/content decision**, not missing defense infrastructure. |
| `S0.7` | Character-specific movement traits | ✔ 2026-11-19 | Smash admits a fighter's authored `WallMobility` wall-jump/cling rather than granting or flattening it globally; adopted and spawned seats agree. **Crawl:** a fighter facet authors `body.crawl_speed_frac`, and `MatchRules::seat_movement` keeps it over the stage's `crouch_speed_frac: 0.0`, which now means "a fighter without a crawl is planted". No fighter-ID branch. Customer: robot v3 crawls at a quarter of its run (a feel value; no Ultimate crawl table was used). The crawl is construction tuning carried in `AuthoredMovementTuning` and the motion codec, so it adds no rollback state. Guard: `a_crawler_crawls_and_a_noncrawler_is_planted_at_spawn_and_after_a_respawn` (real keys; robot v3 travels while `Crouching`, George is planted, at first spawn and after a stock respawn). |
| `S0.8` | Special victim-reaction families | ✔ 2026-11-20 (paralysis, bury, freeze, crumple) | Each owns its timer, escape and posture rules through shared reaction/status authority and composes with damage, launch, capture, invulnerability, rollback and KO. **Paralysis:** `BodyCombat::paralysis_timer` beside the sleep, written by `ambition.combat.paralyze` (lowered in `hit_reaction`, after the strike's own reaction) from the on-hit module `smash.paralyze`. While it runs the body's step is frozen (no travel, no SDI), it is a hard lock, the hit's stun and recoil lock wait for its end as for hitlag, and the staged launch is spent after it. A real hit ends it; Smash's mash buys time back at its own rate (`paralysis_mash_seconds`); `reset()` clears it on KO; it rides the `BodyCombat` snapshot (schema 513). The presented pose shakes while held. Customer: the Patent Clerk's `light_argument` (0.6 s). Guards: `a_paralyzed_body_is_held_and_its_stun_waits` (body step), `a_paralyzing_strike_holds_its_victim_on_both_roads` and `a_press_buys_back_the_rules_rate` (Smash module road, linked and wasm); match-path `the_light_argument_holds_its_victim_and_the_launch_waits_for_the_end` and `a_real_hit_ends_a_paralysis` (`smash_hit_properties`) need the music registry to open a round and were not run on the VM that wrote them. **Bury:** `BodyCombat::bury_timer`, written by `ambition.combat.bury` (lowered in `hit_reaction`) from the on-hit module `smash.bury`, and only for a body standing on the ground: one struck in the air keeps its hit, so a spike stays a spike. The burial REPLACES the hit's reaction (its lowering drops the staged launch, the velocity, the stun and the recoil lock), so it is not hitstun. The body is held (the same frozen step as a paralysis, `is_held_in_place`) and is a hard lock; a real hit strikes it out of the floor; Smash's dig-out mash has its own rate (`bury_mash_seconds`); `reset()` clears it; it rides the `BodyCombat` snapshot (schema 514). The posture is presentation only: the drawn body sinks 45% of its height along its frame's down (`PresentedPose::posture`) while its box stays on the floor, so it is not collision embedding. Customer: Bob's `pile_driver` down-air (1.0 s). Guards: `a_buried_body_is_held` (body step), `a_burying_strike_buries_a_standing_body_and_spares_one_in_the_air` and `a_press_digs_out_at_the_burial_rate` (module road, linked and wasm); match-path `the_pile_driver_buries_a_standing_body_instead_of_spiking_it` needs the music registry, as above. **Freeze:** `BodyCombat::freeze_timer`, written by `ambition.combat.freeze` (lowered in `hit_reaction`) from the on-hit module `smash.freeze`. A hard lock that does NOT hold the body: the hit that froze it launches the block as usual, and it falls and slides, which is what separates a gameplay freeze from hitlag. A real hit shatters it; Smash's thaw mash has its own rate (`freeze_mash_seconds`); `reset()` clears it; schema 515. **Looks:** one fact, `BodyPoseView::hold` (`ReactionHold`: frozen over paralyzed over buried), read by the hit-flash overlay after the hit flashes: a frozen body is pale ice for the whole freeze, a paralyzed one crackles yellow-white, a buried one has no tint (its posture is its look). Customer: the Perfect Cellular Automaton's `cellular_pulse` freezes a body into a still life (1.2 s). Guards: `a_frozen_body_cannot_act_and_still_travels` (body step), `a_freezing_strike_encases_its_victim_and_keeps_its_launch` (module road, linked and wasm, and the thaw), `a_held_body_wears_its_reactions_look_under_a_landed_hit` (overlay); match-path `the_cellular_pulse_freezes_its_victim_and_the_block_still_flies` needs the music registry, as above. **Crumple:** `BodyCombat::crumple_timer` and `crumple_collapse_owed`, written by `ambition.combat.crumple` (lowered in `hit_reaction`) from the on-hit module `smash.crumple`, only for a standing body (one in the air keeps its hit). It replaces the hit's reaction as a burial does; the body sags in place (held, a hard lock, drawn 12% lower: `CRUMPLE_SAG_FRACTION`), and on the first step after the sag the body step spends the collapse through the kernel's `knockdown::collapse_into_knockdown`: prone, face down, in the ordinary floor game (getup options, jab lock), announced as `MovementOp::Knockdown`. A body with no floor game (`tumble_speed` 0) stands back up. A real hit during the sag launches the body instead and clears the owed collapse. No mash: the getups are the escape. Schema 516. Customer: Alice's `side_channel` down smash (0.7 s). Guards: `a_crumple_sags_then_collapses_into_the_floor_game` (body step, with and without a floor game), `a_crumpling_strike_owes_a_standing_body_its_collapse` (module road, linked and wasm); match-path `alices_side_channel_crumples_a_standing_body_into_the_floor_game` needs the music registry, as above. **Gate closed** for S0.8; each family's feel (times, mash rates, the looks) is open to play review. **Since 2026-11-23 (CR1)** the four are hit data, not on-hit modules: a volume carries `status: Some((kind: Paralyze, duration_s: 0.6))` (`ambition_hit_spec::HitStatus`), and the receiver resolves it inside its own reaction (`apply_body_hit_reaction`), so a hit that armor or i-frames refuse installs nothing. The `ambition.combat.paralyze/bury/freeze/crumple` ports and the `smash.*` modules are retired; the module-road guards became `hit_status_tests` (combat) and `an_actor_installs_a_hits_status_only_when_it_accepts_the_hit` (actor monolith); the timers, looks, mash rates and match-path guards are unchanged. |
| `S0.9` | Target/effect interaction primitives | ✔ 2026-11-20 (seeker, lifesteal) | **Seeker** (`smash.seeker`, `ambition_demo_smash_modules::seeker`): a module entity that, on its first tick, locks the nearest of its caster's foes on the faced side within `lock_range` (identity order on a tie) from the new observation `ambition.world.spawner_foes` (the engine's foe relation, each foe named by its durable credit). The lock and the heading live in the shot's own record (`smash.seeker.flight`), so a rewind and every peer follow the same body. It turns toward that body at `turn_rate_deg` without changing speed; a foe who leaves is not replaced (it flies on straight). The rival it reaches takes a blast credited to the caster. Admission: `check_seeker_params`; the AI's hazard table has its arm. Customer: the Director's neutral special, Chekhov's Gun. **Lifesteal** (`smash.lifesteal`, on-hit): from the struck body (`ambition.combat.struck`, fed by `OnHitEffectMessage`) it asks `ambition.combat.mend` for the striker by its credit; the engine heals the pool and repays the damage meter (`BodyHealth::heal`), never a body out of play. Customer: the Shadow Oni Leader's iaijutsu mends 4 of its 11. Guards: the module tests (lock rule, turn rate, lost lock, hit credit; the mend and its refusals), `the_seeker_follows_the_foe_it_locked_and_reaches_it` and `a_lifesteal_strike_mends_its_striker` (module road, linked and wasm); match-path `the_directors_chekhovs_gun_reaches_the_rival_it_locked` and `the_oni_leaders_iaijutsu_mends_him_by_what_it_cuts` need the music registry, as S0.8's. **Gate closed.** |

**Gate acceptance:** a packet closes only when production-path tests exercise the
interaction, Smash rules or content select the behavior where required, rollback
identity and order are deterministic, and no character-ID branch exists. An
`S0.*` label below records that completed scope; it does not reopen the gate.

### Completed gate and follow-up

The gate has no remaining execution packet. Preserve the rows' production
witnesses and authored customers. Damage-threshold armor is complete; the
knockback-threshold variant remains deferred, as recorded in
[tracks](../tracks.md#deferred-smash-semantics).

The next pass checks action continuity and actual recovery before additional
CPU move-use scoring or roster breadth. See [§17](#17-current-implementation-order).
UI lifecycle receipts remain with SMASH-DEFECTS (closed 2026-11-10; its text is in the Git history of `queue.md`).

## Scope and implementation rules

The target is Smash-like platform fighting, not byte-for-byte Ultimate. When
Smash games differ on an authored rule, prefer a tuning or rules knob whose
default preserves the current game. Physics bugs do not need parity.

For every missing feature:

1. Re-grep the current consumer first. A missing animation selection is not
   evidence that the mechanic or art is missing.
2. Human and CPU fighters use the same body and combat mechanic. Do not add a
   player-only simulation path.
3. Put gameplay truth in the owning simulation domain. Presentation consumes
   resolved facts and events; shaders and particles do not infer hit
   eligibility, charge state or shield state.
4. Add a reusable semantic only when a real feature needs it. Do not build a
   generic platform-fighter scripting framework in advance.
5. Do not wait for the actor-monolith carve, simulation-phase migration or
   composition cleanup. `E1`/`E2` rows have usable owners now.
6. Broad fighter-AI architecture is the exception. Add only the smallest option
   or observation support a new mechanic needs.

## Shipped baseline

Preserve these and build new features on their seams.

| Area | Current capability | Where |
|---|---|---|
| Move authoring | Timeline windows, local hit volumes, move events, gates, self-motion, landing lag, autocancel | `ambition_entity_catalog::MoveSpec`, `MoveWindow`, `HitVolume`; `ambition_combat::moveset` |
| Multi-hit moves | Separated Active windows re-hit; contiguous Active windows keep one victim set | `ambition_combat::moveset` |
| Cancels | `Always`, `OnHit`, `OnWhiff`, `OnBlock` | `WindowTag::Cancelable`, `CancelCondition`, `MoveContact` |
| Ground attacks | Directional attacks, smashes, dash attack | `trigger_moveset_moves`, `BodyMotionFacts::running` |
| Aerial attacks | Directional aerials, landing lag, autocancel | `ambition_combat::moveset` |
| Damage | Percent, weight, scaled knockback, hitlag, hitstun, DI; a stage's base-knockback scale, Sakurai angle and floor on art hit areas (`CombatRules::base_knockback_scale`, `sakurai_angle`, `art_hit_area_min`). Measure a ruleset with `ko_envelope feel ATTACKER VICTIM` (launch, tumble, stun, pop, slide, KO, on-hit advantage per move and percent, through the real simulation) and a fighter's moves with `scripts/measure/smash_move_sheet.py` + `scripts/measure/smash_hitbox_census.py` | `ambition_platformer2d_core::hit_response`, `ambition_entity_catalog::launch` |
| Smash rules | SDI, ASDI, crouch cancel, rage, stale-move queue, spike/meteor lock | `CombatRules`, `BodyStaleMoves` |
| Shield | Health, drain, regen, shrink, shieldstun, pushback, break, dizzy, tilt, drop lag, platform drop | `BodyShieldState`, `ShieldTuning` |
| Parry | Press- or release-timed perfect shield | `MovementTuning::parry_timing` |
| Evade | Roll, spot dodge, directional air dodge, dodge staling. Shield+direction is the grounded evade; shield in the air is the air dodge. | movement dodge state |
| Knockdown | Tumble, knockdown, floor/wall/ceiling tech, wall-tech jump, getups, jab lock, untechable threshold | `movement/knockdown.rs` |
| Jumping | Full hop, short hop, double jump, fast fall | `ambition_platformer2d_core::movement` |
| Locomotion | Walk/run continuum, initial dash, dash dance, foxtrot, turnaround, teeter | `LocomotionTuning`, `BodyMotionFacts` |
| Body contact | Jostle and pushback | movement sweep |
| Footstool | Grounded/airborne reactions, phantom footstool | `combat/src/footstool.rs` |
| Ledge | Grab, two-frame vulnerability, diminishing intangibility, regrab limit, getups, one holder per edge, trump pop and lockout, drop. See §5 "Ledge occupancy" | `ledge_grab`, `ledge_trump` |
| Capture | Grab relation, shield bypass, evade and prone refusal, pummel, four throws, mash escape, hit interrupts hold | `ambition_combat::capture`, `entity_catalog/src/smash_capture.rs` |
| Dash grab | Derived from each fighter's standing grab | `SmashCaptureRepertoire`, `grab_dash` |
| Match | Stocks, blast zones, elimination, timer, tiebreak, sudden death, finish zoom on the verdict | `ambition_combat::stocks`, `ambition_combat::finish_zoom` |
| Teams | Friendly-fire policy | `CombatRules::friendly_fire` |
| Respawn | Placement, standable platform, untouchable grace a swing spends | `RespawnGrace`, `Invulnerability::RESPAWN` |
| Items | Identity, custody, pickup, use, throw, drop, physics for every driven body | `DrivenBodies`, `ItemCustody`, `GroundItem`, `HeldItem` |
| Presentation | Pose routing, shield bubble, hit sparks, KO burst, camera shake, launch trail, invulnerability blink | render/VFX/movement FX |
| Match ceremony | 3–2–1–GO and winner presentation. The countdown runs at 10x (`opening_countdown_ticks: 18` in Smash's `match_rules.ron`; the full count is 180). It is a developer/debug affordance that stays (Q91 ruling, 2026-10-04, [`../maintainer-decisions.md`](../maintainer-decisions.md)); it is not product gameplay, and it is not deleted for being outside normal game flow. | Smash match presentation |
| Character select | A board of faces (`face` portrait clips, `portrait_faces.yaml`), per-pad cursor, role cycle, auto-claim, random fighter, stage cycle, stock cycle (1/3/5), any seat may press | `game/ambition_demo_smash/src/select*` |
| Frontend exit | Pause menu Quit to Title from character select | `ambition_game_shell::pause_menu` |
| Input | Remaps, controller profiles, `AttackStrengthHint`, right-stick tilt/smash mode, keyboard `Walk` | `ambition_input` |

## 1. Attack and move semantics

| Feature | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| True hold/release smash charge | ✔ | M | E1 | The moveset compiler supplies a charge payoff for ordinary smash strikes with a windup. The attack button, dedicated strong attack, and right stick in Smash Attack mode can hold the windup. See the [charge regression](smash-combat-quality.md#smash-charge-regression). |
| Charge cues and pose | ✔ | S | — | Presentation reads resolved charge state. |
| Charge storage | ✔ | M | E1 | `MoveChargeSpec::stores`, opt-in; decided in `cancel_move_playback`. Customer: Projectile Polygon's power ball. |
| Jab 1 → 2 → 3 chains | ✔ | — | E1 | Held Attack continues only to a successor the window names. |
| Rapid jab + finisher | ✔ | — | E1 | `MoveSpec::repeat: Option<MoveLoop>`. |
| Combat action buffer | ✔ | M | E1 | Storage and spend through `BodyActionBuffer`; [ACT1](../../systems/body-action-execution.md#permission-and-selection) made the body restrictions reach move admission. |
| Reaction interruption and action admission | ✔ | M | E2 | [ACT1](../../systems/body-action-execution.md#permission-and-selection) landed 2026-12-02. |
| Local hitlag and proper-time execution | ✔ | M | E2 | [ACT2](../../systems/body-action-execution.md#time) landed 2026-12-04. |
| Move invulnerability windows | ✔ | S | E1 | `WindowTag::Invuln` → `Invulnerability::MOVE`; teleports author it via `TeleportParams::intangible_s`. |
| Move super-armor windows | ✔ | M | E1 | `ArmorPolicy::Super`. |
| Damage-threshold armor | ✔ | M | E1 | `S0.5`: `WindowTag::ArmorUnder`. |
| Knockback-threshold armor | ▢ deferred | M | E1 | Candidate only; not required to close `S0.5`. Select an authored customer and typed magnitude before implementation; see [tracks](../tracks.md#deferred-smash-semantics). |
| On-block cancel windows | ✔ | S/M | E1 | `CancelCondition::OnBlock` from `BlockedBodyHit`. Customer: George's jab → grab. |
| Sweetspot/sourspot | ✔ | — | E1 | `StrikeRank` author order; one pulse is one hit. |
| Same-frame hitbox parts | ✔ | M | E1 | `S0.3`: ranked volumes keep separate target policies and share one pulse ledger. |
| Victim-state hitbox eligibility | ✔ | M | E1 | `HitTargets` filters grounded, airborne, and prone bodies before contact and priority. |
| Fixed/set knockback | ✔ | S/M | E1 | `knockback_growth: Some(0.0)`. |
| Autolink/follow-owner knockback | ✔ | M | E1 | `HitKnockback::follow`, resolved at the producer in the attacker's frame. Pulse gaps are load-bearing: a contiguous track lands once. |
| Weight-independent knockback | ✔ | S/M | E1 | `LaunchWeight::Fixed(w)` is kept by the resolver and planner. Projectile Polygon forward-air is the customer. |
| Armor-bypass hit property | ✔ | S/M | E1 | `ArmorInteraction::Bypass` defeats motion armor. Customer: Projectile Polygon forward smash. |
| Windboxes / flinchless push | ✔ | M | E1 | Re-measured 2026-11-20: `WindboxVolume` is authored by the Officer's neutral special (`officer_disperse`, a shove that hurts nobody) and the Goblin's `dirt_kick` (one-shot, not repeating). |
| Vacuum / suction | ✔ | M | E1 | A windbox with its launch aimed inward. |
| Extra shield damage | ✔ | S/M | E1 | `S0.3`: `VolumeGuard::Blockable { extra_shield_damage }`, resolved where the guard is offered. |
| Unblockable strike flag | ✔ | S/M | E1 | `S0.3`: `VolumeGuard::Unblockable` (no block, no parry). Planner metadata (`ignores_guard`) is not gameplay authority. |
| Hitbox clanking | ✔ | C | E2 | `S0.1`: Smash enables a damage window of 9. Native material pieces decide overlap. |
| Projectile clash / priority | ✔ | C | E2 | `S0.1`: same contest as melee. |
| Attack rebound after clang | ✔ | S/M | E1 | `rebound_from_clanks` uses the shared body response. Swing-vs-shot rebounds nobody. |
| Cannot-clank/transcendent hit | ✔ | S | E1 | `ClashPolicy::Transcendent` passes attack contests. Customer: Projectile Polygon forward-air. |
| Per-hit hitlag multiplier | ✔ | S/M | E1 | `HitProperties::hitlag_scale`. Customers: Projectile Polygon up-air and cannon. |
| Per-hit hitstun multiplier | ▢ | S/M | E1 | Add only when a move needs reaction distinct from knockback. |
| Per-hit SDI multiplier | ✔ | S/M | E1 | `HitProperties::sdi_scale` controls SDI and ASDI. Customer: Projectile Polygon up-air. |
| Cannot-tech hit property | ✔ | S/M | E1 | `TechPolicy::Deny` lasts for one launch. Customer: the Projectile Polygon down-air spike. |
| Edge-cancel move recovery | ✔ | M | E1 | `CombatRules::edge_cancel_recovery`; a rule, not a per-move field. |
| Pivot smash | ✔ | S/M | E1 | Falls out of the turnaround in `resolve_attack_gestures`. |

## 2. Defense, shield, evade, and tech

Floor tech and getup are timed episodes with their own action, travel and
vulnerability ([ACT3](../../systems/body-action-execution.md#floor-recovery),
landed 2026-12-14).

| Feature | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| Filled shrinking bubble shield | ✔ | S | — | |
| Shield-hit ripple | ✔ | S | — | |
| Low-shield danger treatment | ✔ | S | — | |
| Shield-drop lag | ✔ | — | E1 | `ShieldTuning::drop_lag`. |
| Out-of-shield action policy | ✔ | — | E1 | `ShieldTuning::out_of_shield`, one gate `OutOfShieldGate`. |
| Shield grab | ✔ | — | E1 | Attack on a raised guard is the grab (Jon). |
| Jump / Up-B / up-smash out of shield | ✔ | — | E1 | Same gate. |
| Shield shift/tilt | ✔ | M | E1 | `ShieldTuning::tilt_range`; the shift costs coverage on the other side. |
| Shield drop through one-way platform | ✔ | S/M | E1 | `ShieldTuning::platform_drop`; explicit declaration, not a fallthrough. |
| Dodge staling | ✔ | M | E1 | Wears the i-frames only. |
| Spot-dodge attack cancel near tail | ✔ | S/M | E1 | `evade_cancel_tail`, measured from the end. |
| Invulnerability blink | ✔ | S | E1 | |
| Tech flash/SFX | ✔ | S | — | `MovementOp::Tech` drives `PLAYER_TECH` and a burst. All three surfaces emit one variant (a design choice, not a defect). |
| Parry flash/chime | ✔ | S | — | |
| Ceiling tech / wall-tech jump | ✔ | — | E1 | |
| Untechable high-launch threshold | ✔ | S/M | E1 | |
| ASDI | ✔ | M | E1 | `TraversalAbilityTuning::asdi_step`, paid once per hit at the end of hitlag. |
| Hitfall | ✔ | M | E1 | Nothing gates fast fall mid-move. |
| Prone damage / jab lock | ✔ | M | E1 | `jab_lock_speed`, `jab_lock_limit`; the limit is the mechanic. |
| Partial-body intangibility | ✔ | C | E2 | `S0.6`: `HurtDefense::Intangible` per hurt region. Do not special-case sprite bones in damage code. |

## 3. Damage, launch, and impact presentation

| Feature | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| Bury / freeze / paralysis / crumple | ✔ | M/C | E1 | `S0.8`: all four shipped 2026-11-20 (see the gate row). Bury must not be faked as hitstun or collision embedding. |
| Hard-launch trail and near-KO tier | ✔ | S | — | |
| Strong-hit impact flash | ✔ | S | — | |
| Finish zoom | ✔ | M | E1 | `FinishZoomRequest` in `camera_ease`, keyed to the match verdict, applied to the presented scale (not `zoom_multiplier`), quarantined on speculative frames. |
| Ground-bounce / wall-splat feedback | ✔ | — | — | |
| Launch beat distinct from tumble | ✔ | — | E1 | `LaunchedBodyFact::launch_beat_secs`. |
| HUD percent punch | ✔ | S | — | `HudStanding::emphasis`. |
| Fighter panels | ✔ 2026-12-24 | S | — | A plate for each fighter: the face, and beside it the percent, stocks and Limit meter, in the colour of its lobby slot or its team (`side_color`). The plate scales with the screen. A fighter that is out keeps its plate, dimmed. |
| Up smashes kill in band | ✔ | S | — | RE-MEASURED 2026-10-18 after the movement calibration (`ko_envelope feel` vs Robot v3, centre stage). A launch now slows at Ultimate's rate and fighters fall slower, so the old medians (fsmash 100, dsmash 120, usmash 160) moved to 120 / 140 / 140 over all 23 fighters at percent scale 1.0. Smash's `victim_percent_knockback_scale` went to 1.25 (the ring-out sweep's smallest converting value), which moved a 9-fighter subset 20% earlier on all three: projected fsmash ≈96, dsmash ≈110, usmash ≈111 (Ultimate Mario 88-104, 124-152, 119). Up smashes are in band; down smashes run a little early. Emmy's and Oiler's are weak by design (80dfbda49). |

## 4. Ground movement and neutral

| Feature | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| Fighter movement in Ultimate's band | ◐ | M | E1 | 2026-10-18. Before, 21 of 23 fighters moved on the wandering-enemy body (fall cap 2.6× Ultimate's, short hop half its smallest, run speed leaking in from NPC wander speeds, as low as 110 px/s). Now every fighter plays on Smash's default fighter (`base_body`, `match_rules.ron`), unless its `smash_fighter` facet states differences or its catalog row brings a whole feel (Mary-O). The jump squat decides the hop (`AxisJumpLaw::SquatDecided`); a launch slows at Ultimate's rate (`launch_decay`); an air dodge is weightless and its push runs down to nothing; the spot dodge owes recovery. Measure with `fighter_motion`, against `docs/related-work/smash-ultimate-fighter-reference.md`. Per-fighter shapes: 14 fighters' facets carry a body derived from an Ultimate archetype at 60% strength (`scripts/measure/smash_fighter_shape.py`; the anchor and command are in each facet's comment). Robot v3, George, Mary-O, Sanic and the easter eggs keep their own or the default. **Open:** the anchors are a first pass for Jon; directional vs neutral air dodge timing (one number serves both); air dodge landing lag. A short-hop button ships (`SHORT_HOP`). |
| Walk distinct from run | ✔ 2026-12-24 | S | E1 | Analog continuum, and a walk cap (`InputAction::ShiftLayer`) held on Shift or on the click of the left stick, which lets the D-pad walk. A pad with no stick needs a remap. |
| Initial dash, foxtrot, dash dance | ✔ | M | E1 | One direction-change edge. A dash may only speed a body up. |
| Turnaround / pivot | ✔ | M | E1 | Arm on the request edge, not the condition. |
| Pivot grab | ✔ | S | — | Aim resolves against the flipped facing. |
| Run cancel into shield / crouch | ✔ | S/M | E1 | A brake may only take back speed the body could have walked up to. |
| Character-specific crawl | ✔ | M | E1 | `S0.7`: `body.crawl_speed_frac` in the fighter facet. |
| Reverse aerial rush | ✔ | S/M | — | Leaving the floor finishes a turnaround. |
| Teeter | ✔ | S/M | E1 | `BodyMotionFacts::teetering`, a fact, not a rule. |
| Walk-stop / crouch transition beats | ▢ | S | E1 | Publish only if animation needs them. |

## 5. Air movement, recovery, and ledges

| Feature | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| Character-specific wall jump / cling | ✔ | M | E1 | `S0.7`: the Smash ceiling admits what a fighter authors. |
| B-reverse / wavebounce | ✔ | M | E1 | Two toggles; reverse the drift, not the whole velocity. |
| Double-jump cancel | ✔ | M | E1 | `BodyMotionFacts::air_jump_rise_owned`. |
| Fast fall after launch | ✔ | S/M | E1 | |
| Once-per-airtime recovery | ✔ | S/M | E1 | `recovery_charges` (integer); refunded on landing, ledge, capture, respawn and a flinching hit (Jon). |
| Post-recovery helpless | ✔ | M | E1 | Derived (`body_is_helpless`). 2026-12-23: the body goes dark and pulses for the whole fall (`ReactionHold::Helpless`); before, it was drawn as a usual fall. No sheet has a row of its own for it. Not playtested yet. |
| Ledge-trump pop | ✔ | S/M | E1 | Re-measured 2026-11-20: the pop (`ledge_trump_pop`) and the commitment window (`ledge_trump_lockout`, `BodyCombat::ledge_trump_lock_timer`, Q43) both ship as declared rules; Smash's `room_rules.ron` declares 260 and 0.5 s. |
| Two-frame ledge vulnerability | ✔ | S/M | E1 | |
| Ledge regrab limit | ✔ | — | E1 | Ultimate's rule (2026-10-08): six grabs per airtime, intangibility ×0.8, ×0.5, then none; landing or a hit resets the count. One grab site scales the airtime-earned window by the count, so the two inputs feed one authority. Superseded the 2026-08-24 "do not add a count" answer, under the Ultimate target in "Ledge occupancy" below. |
| Edgehog vs trump knob | ✔ | M | E1 | `CombatRules::ledge_occupancy`. |
| Ledge occupancy (one holder per ledge) | ✔ | M | E1 | One corner is one edge whatever the bodies' sizes; a body out of play holds no edge; a rewind across a trump gives the same holder; the trumped body's lockout is a declared rule (2026-10-08). See "Ledge occupancy" below. |
| Tether recovery | ✔ | M | E1 | Re-measured 2026-11-20: `smash.tether_pull` (`ambition_demo_smash_modules::tether`), the Projectile Polygon's up-B: her line bites a ledge in reach and reels her to it. |
| Teleport recovery | ✔ | S/M | — | `smash.teleport`, `RecoveryRoute::Teleport`. |
| Stall-then-fall move | ▢ | S/M | — | Existing windows suffice unless a fighter proves otherwise. |

### Ledge occupancy

**Shipped October 8, revalidate against current rules before retuning.**
`ambition_combat::ledge_trump::resolve_ledge_trumps` identifies one corner by
`LedgeContact::edge_key` and wall face, independent of hanging body size.
Occupancy derives each tick from rollback-registered hang state, not a
separate stale occupant registry. A body in getup does not hold the edge;
a simultaneous new grab may latch before the trump resolves.

- **Rollback:** `a_rewind_across_a_ledge_trump_gives_the_same_holder` checks
  the same holder and healthy sync across resimulation. Keep the simulation
  schedule and rollback identity; moving the rule to ordinary `Update` is not
  equivalent.
- **Regrabs:** six ledge grabs per airtime; intangibility multiplier 1.0, 0.8,
  0.5, then 0. Landing or a flinching hit resets the count; a windbox does
  not. The airtime-earned intangibility is scaled by the regrab rule, not
  replaced by it. Owner `AxisManeuverState::ledge_grabs`.
- **Trumps:** `CombatRules::ledge_trump_lockout` declares an optional loser
  input lock; Smash uses 0.5 s. The winner is not locked. Null/zero retains
  free control. Witnesses include `two_fighters_of_different_sizes_on_one_corner_are_one_edge`,
  `each_regrab_before_landing_earns_less_and_the_seventh_is_refused`, and
  `a_declared_lockout_holds_the_trumped_body_and_not_the_one_that_trumped`.
- **Still not built:** a mandatory ~20-frame commitment preventing the
  trumping body from voluntarily letting go; source behavior was unverified.
  Require a concrete authored parity customer before adding this rule.

## 6. Grabs and capture

| Feature | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| Grab-release beat/pose | ▢ | S/M | E1 | Re-measured 2026-11-20: every exit goes through `capture::systems::release_capture`, which publishes nothing. Publish a released/escaped fact when a presentation consumer (a release pose or cue) is authored; until then it is a §12 presentation row, not a strike-seam one. |
| Grounded command grab | ✔ | S/M | E1 | `lunge_grab` (stand-in `special_forward`). Zero starts in one complete shipped-ladder match. |
| Aerial command grab | Not planned | — | — | S0.4 ruling: no airborne captures. |
| Hit-grab | ✔ | M | E1 | 2026-11-20. `smash.hit_grab` (on hit, `ambition_demo_smash_modules::hit_grab`) asks `ambition.combat.seize_struck`: the striker grabs the body its strike struck, through the capture relation, with a capture attempt that NAMES its victim (`CaptureAttemptRequested::target`), so no box search can catch a different body. It is judged by every grab rule but the reach (both standing, neither held, the damage relation, the matching, a mutual grab is a parry); only a granted hold replaces the hit's launch and stun (2026-12-01, AC3), so a refused or losing seize and a body in the air keep their hit. **Shield: blocked, said out loud.** A blocked strike lands no `LandedBodyHit`, so it strikes nothing and seizes nothing; unlike the overlap grab, a hit-grab does not beat a shield. Customer: the Goblin's headlong charge tackles a standing body into his grab kit (pummel, throws, carry). Guards: `a_named_attempt_catches_its_target_and_only_it` (capture), `a_hit_grab_asks_for_the_body_it_struck` (module road, linked and wasm); match-path `the_goblins_headlong_charge_tackles_a_standing_rival_into_his_grab` needs the music registry. |
| Tether grab | ✔ | M | E1 | Projectile Polygon has a standing tether capture and a distinct aerial tether hit. The air move creates no capture relationship. |
| Grab-vs-grab cancellation | ✔ | S/M | E1 | `S0.2`: a mutual grab parries. |
| Hitbox-vs-grab arbitration | ✔ | M | E1 | `S0.2`: an ordinary hit beats a same-tick grab. |
| Cargo carry / moving throws | ✔ | C | E2 | Re-measured 2026-11-20: `smash.capture_carry` (`smash_capture::CAPTURE_CARRY`) keeps `CapturedBy` and changes its terms: the captor may walk and nothing else (`a_carrying_captor_may_walk_and_still_may_do_nothing_else`). Customer: the Goblin. |
| Grab escape / pummel poses | ◐ | S | — | `held`/`holding` facts ship; `CharacterAnim` has no held row (art). |

## 7. Character-mechanic primitives

Implement each through a real fighter, not as an unused framework.

| Mechanic | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| Rising autolink Up-B | ✔ | M | E1 | `polygon_rising_edge`. |
| Counter | ✔ | M | E1 | Re-measured 2026-11-20: `smash.counter` (the counter stance; `ambition_demo_smash_modules::counter`) answers a caught parry with `smash.riposte_strike` or an authored response. Authored on nine fighters (Pointed Polygon, Oni Leader, Director, Officer, Ramen-nujan, Patent Clerk, Emmy Noether, GNU-ton, duelist A). |
| Reflector | ✔ | M | E1 | Re-measured 2026-11-20: a counter stance reflects: the projectile road gates on the same `parrying()` window (`ambition_projectile_combat::intercept::Reflect`), so every counter above is also a reflector. A reflector with no counter is not authored. |
| Projectile absorber | ✔ | M | E1 | Re-measured 2026-11-20: `ParryWindow::absorbs_projectiles` makes a caught shot disappear in projectile authority. Customer: the Officer's riot shield. |
| Armored move | ✔ | S/M | E1 | Three shipped armored moves. |
| Invincible move/startup | ✔ | S | E1 | |
| Wind/vacuum special | ◐ | M | E1 | Re-measured 2026-11-20: the pull ships (`ambition.world.pull_bodies`) and a wielded vortex item uses it (`ambition_content_modules::vortex`); no fighter special authors it. Which fighter pulls is a design call. |
| Chargeable / stored-charge projectile | ✔ | M | E1 | |
| Remote mine | ✔ | M | E1 | Re-measured 2026-11-20: `smash.place_mine` (`ambition_demo_smash_modules::mine`): a stage object that answers to the fighter who placed it, with stable identity. Customer: the Projectile Polygon's down smash sweep. |
| Returning/boomerang projectile | ✔ | M | E1 | `ProjectileGameplay::accel`; `polygon_ponytail_boomerang`. |
| Homing projectile | ✔ | M | E1 | `S0.9`: `smash.seeker` (the Director's Chekhov's Gun). |
| Pogo-on-hit attack | ✔ | — | — | |
| Self-damage/recoil move | ✔ | S | E1 | 2026-11-20. A move may charge its own mover when pressed (`smash.vitality`, negative: the Medic's Adrenaline, Emmy Noether) and now when its strike lands: `smash.recoil` (on hit, `ambition_demo_smash_modules::recoil`) asks `ambition.combat.recoil`, the inverse of `ambition.combat.mend`, and the striker pays through `BodyHealth::spend` (a price, not an injury: the meter rises, the pool stays at least 1, no stun, no credit, no kill). Customer: Bob's Piston Charge pays 3 each time it lands its 12. Guards: `a_recoiling_strike_charges_its_striker_a_price` (module road, linked and wasm); match-path `bobs_piston_charge_costs_him_its_recoil_when_it_lands` needs the music registry. |
| Heal/lifesteal on hit | ✔ | S/M | E1 | `S0.9`: `smash.lifesteal` (the Oni Leader's iaijutsu). |
| Fighter resource meter | ✔ | M/C | E1 | Re-measured 2026-11-20: the Smash Limit meter, filled by the Goblin's `smash.limit`. Built for one fighter; no global meter manager. The Smash Limit meter (`ambition_demo_smash/src/limit.rs`, fill policy `LimitMeterFill::JONS_BASELINE`) awards `on_block: 1.0` for a successful block. Q71 (2026-10-04): 1.0 is the starting balance value; playtesting may tune it without reopening the policy. `guarding_is_the_safe_option` keeps it below `on_damage_taken`. |
| Transformation/stance | ▢ | C | WAIT | George's TRUE/FALSE state is the concrete fighter (see "George Booul TRUE/FALSE vocabulary (Q81)"). Design it from his concept before you build. |

## 8. Items

Smash declares no item spawns (Jon: *"we don't need items in smash right now. We
eventually will, but not right now."*). The machinery is built and tested.

| Feature | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| All-participant pickup/use/throw | ✔ | C | E2 | `DrivenBodies`, ordered by `SimId`. An autonomous holder still draws no held item. |
| Deterministic match item spawning | ✔ | M | E1 | Tick-derived, no countdown resource; identity `SimId::match_spawn`. |
| Weighted spawn table | ✔ | M | — | `MatchItemSpawns`; points are the stage's. |
| Items on/off and rate | ✔ | S/M | E1 | `item_spawns: Option<..>`; `active()` knows all four ways to be off. |
| Directional / smash item throws | ✔ | M | E1 | 2026-10-11: forward (and a centred stick), back, up and down, from the press as the body's gesture interpreter reads it; a flick with the press is a smash throw (×1.7); the item keeps half the thrower's velocity. Back does not turn the body. `ambition_held_items::throw_launch`, witness `a_throw_goes_the_way_the_stick_points_and_a_flick_throws_harder`. |
| Z-drop | ✔ | S | E1 | Same custody transition as a throw. |
| Item catch | ▢ | M | E1 | Deterministic interception; not inventory acquisition. |
| Thrown-item damage/knockback | ◐ | M | E1 | Route free-flight contact through normal hit attribution. Smash has its items off (Jon's call), so only the items that fighters make reach this. |
| Thrower/KO attribution | ◐ 2026-12-24 | M | E1 | A bomb, a mine or a summoned body counts for the fighter that made it (`tally_the_match`, `SimId::descends_from`). Not built: credit for a fighter that catches another's bomb and throws it. |
| Healing food | ▢ | S | — | |
| Melee weapon item | ✔ | S/M | — | Admiral's side-B draws the gun-sword via `MoveSpec::equips`. |
| Projectile weapon / ammo | ◐ | S/M | — | The weapon fires (`AimAssist`); nothing counts ammo. |
| Bomb | ✔ | S/M | — | Projectile Polygon's down-B (`fuse_s`, `impact_speed`). |
| Container that yields items | ▢ | M | E1 | |
| Item lifetime policy | ▢ | S/M | E1 | |
| Item rules UI | ▢ | M | — | |

## 9. Input and character select

| Feature | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| Right-stick tilt/smash mode | ✔ | S | E1 | `ControlSettings::right_stick_mode`. |
| Smash-input sensitivity options | ✔ 2026-12-24 | S | — | The "Flick Smash" control setting. Off, direction with attack is a tilt, or a dash attack from a run; the strong attack button and the right stick still smash (`AttackStrengthHint::NoSmash`). The flick's own thresholds stay the ruleset's, as they are in the match and not in the device. |
| Tap-jump option | ✔ | S/M | E1 | Re-measured 2026-11-20: `controls.tap_jump` (settings menu `TapJump`) makes stick-up emit the ordinary Jump semantic (`ambition_input::control`). |
| Short-hop aerial macro | ✔ 2026-12-23 | S/M | E1 | An attack pressed with the jump, or in its three-frame squat, is an aerial on a short hop (`AxisManeuverState::jump_squat_attack`; the posture in `resolve_attack_gestures`). It used to start the standing jab, which rode a full hop up. An up smash or a grab in the squat cancels the leap and stays on the floor (`MotionModel::cancel_jump_squat`), as in Melee. Measure with `whiff_drill --with-jump LEAD`. Not playtested yet. |
| Alternate costume per seat | ✔ 2026-12-30 for the redrawn cast | M | — | A look with the tag `smash_skin`. The palettes of Alice, Bob, Eve, Fia, Galwah, Oiler and Mallory are `npc_*_palettes.ron`. A seat that chose no look wears its team's colour (`palettes` of `teams` in `smash_rules.ron`), and the second of two equal fighters takes another palette. A palette goes with a change of form. Open: the rest of the roster. |
| Player tags | ▢ | S/M | — | Not simulation identity. |
| Ready/start polish | ✔ | S/M | — | The count, GO and their sounds ship. The count runs at ten times its speed (Q91), so nothing more is planned on it. |

## 10. Stages

Three stages share one blast envelope: `smash_stage()` (flat),
`smash_platform_stage()` (three drop-through tiers at 64px and 120px, recomputed
from engine jump constants by the guard), `smash_narrow_stage()` (two thirds the
ground). Recorded spacing and recovery numbers were taken on `smash_stage`. Add a
stage beside the others rather than editing one, and keep the shared envelope
(`the_stage_choice_decides_which_stage_the_match_prepares`).

| Feature | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| Stage selection | ◐ | C | — | A stage cycle on the character-select screen (`SmashStageChoice`). A separate screen is a design question. |
| Stage metadata and thumbnails | ◐ 2026-12-24 | M | — | The stage button shows a small picture of the stage, drawn to scale from its blocks (`select_screen::stage_picture`), so a new stage needs no art for it. Not built: other metadata (music, size class). Not playtested yet. |
| Random stage | ✔ | S | — | 2026-11-21: the stage button walks the offered stages, then Random (`SmashStageOffer`). START resolves Random into `SmashStageChoice` from the agreed match seed, so every reader of the stage still sees one room and peers that agree on the lobby draw the same stage. Guard `a_random_stage_resolves_from_the_agreed_seed_at_start`. |
| Moving-platform / hazard stage | ✔ 2026-12-24 | S/M | — | The moving platform ships: `smash_drift_stage` ("Drift"), a 416 px stage with one drop-through platform that goes 64 px past each ledge and back. A stage states its moving platforms in `moving` (`smash_stages.ron`), so another is data only. The hazard stage ships too: `smash_saw_stage` ("Sawmill"), where a saw rises through a slot in the floor and hits as an attack does. A stage states its hazards in `hazards`, and a hazard with a `strike` launches by the match's knockback rules. Guard `the_saw_hits_once_and_launches_a_hurt_fighter_harder`. Film it with `capture_scene --route smash_gameplay --character ID --stage Drift`. The backdrop of each stage now covers all that the match camera shows (`camera_reach`): a launch to the side showed a black bar past the edge of the picture. Names and spoken lines keep one size on the screen at each zoom (`WorldLabelFamily::reading_scale`): at the closest view a line was over twice its size and went off the screen. Not playtested yet. |
| Hazards on/off knob | ✔ 2026-12-24 | S | — | The Hazards button on the select screen (`SmashSelect::hazards_off`). START puts it in `SmashStageChoice`, and the stage is prepared without its hazards. A phone has no room for the button, so hazards are on there. Guard `the_hazards_button_decides_whether_the_stage_has_its_hazards`. |
| Standardized stage forms | ▢ | M | — | Authored variants first. |
| Per-stage blast/respawn/camera tuning | ◐ | M | E1 | Stage-owned facts. Q87 done 2026-12-23: the respawn platforms hang 44 px over the top tier of `smash_platform_stage` (the respawn point rose 40 px on every stage). |
| Training-grid stage | ▢ | S/M | — | |

## 11. Match rules, modes, and ceremony

| Feature | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| Respawn platform | ✔ | M | E1 | The ruleset's own grant (`RespawnGrace`), never a borrowed `Empowered`. |
| Sudden death | ✔ | M | E1 | A tie is not settled; `SuddenDeathEntered` latch is load-bearing. |
| Stock count selector | ✔ | S | — | `SelectTarget::Stocks`; guard `the_stocks_button_sets_the_count_the_published_match_is_played_at`. |
| Random character | ✔ | — | — | `SlotPick::Random`. |
| Rematch | ✔ | S/M | — | `coming_back_to_the_select_screen_offers_a_fresh_match`. |
| True Time / stamina / coin modes | ▢ | M | E1 | Match scoring or elimination policy. |
| Timer selector | ✔ | S | — | 2026-11-21: `SelectTarget::Clock`, left of stocks, walks `clock_choices_seconds` in `smash_rules.ron` (3, 5, 8 min; the default is match_rules.ron's eight). The select road writes it onto the published roster's `time_limit_ticks`; every other road keeps the pack's clock. Guard `the_clock_button_sets_the_clock_the_published_match_runs`. |
| Teams selector | ✔ 2026-12-23 | M | — | A card's team button, right of its role (`SelectTarget::CardTeam`), walks Solo and then `teams` in `smash_rules.ron` (Red Team, Blue Team). The seat takes the team's name as its side, and its percent the team's colour (`HudStanding::tint`). START refuses a match with everybody on one team. A card under 240 px (a phone) has no room for the button. Guard `each_card_s_team_button_sets_its_seat_s_side`. Film it with `capture_scene --route smash_gameplay --character A,B --teams 1,2,1,2`. Not playtested yet. |
| Friendly-fire toggle UI | ✔ 2026-12-23 | S | — | A "Team attack" button left of the clock (`SelectTarget::TeamAttack`) sets `MatchRules::friendly_fire`; `project_combat_rules` puts it over the ruleset's own answer in the rooms a combat ruleset governs. Off at the start. A window with no room for it (a phone) plays without. Guard `each_card_s_team_button_sets_its_seat_s_side`. Not playtested yet. |
| Rules presets | ▢ | M | — | |
| Handicap / starting damage | ✔ | S/M | — | 2026-11-21: `MatchParticipant::starting_damage` is prepared onto the seed's meter (`BodyHealth::set_damage_taken`: a stated meter, not a hit; negative is a seat problem), and `FighterStocks::respawn_damage` brings a stock KO back on it, so the handicap lasts every life (rollback schema 523). Smash: a per-card button right of the fighter walks `handicap_choices` in `smash_rules.ron` (+0/+50/+100%), kept across picks and cleared with the slot; START scales it by the ruleset's `health_pool`. Guards `spawned_seats_start_on_their_own_handicaps`, `a_handicapped_fighter_comes_back_on_its_handicap`, `each_card_s_handicap_button_sets_its_seat_s_starting_damage`. |
| CPU difficulty selector | ✔ | S/M | — | 2026-11-21: a CPU card shows a level button left of its fighter, mirroring the handicap button. It walks `cpu_levels` in `smash_rules.ron` (1–9). A card starts on `default_cpu_level` (5) when it first seats a CPU and keeps it while it stays one. START asks for `duelist_l{level}`. Guards `the_cpu_level_button_offers_published_levels_starting_on_the_duelist` (every offered level is a published policy at that level; the default is the `duelist` policy's own level) and `a_cpu_card_s_level_button_sets_the_level_its_seat_plays_at`. |
| Full results screen and stats | ◐ | M | E1 | 2026-12-24: a card at the left shows the winner's face and name, and a row per fighter with its KOs, falls and damage dealt (`HudFigure::Results`, drawn by `ambition_render::hud::results_card`; the counts are `ambition_match::MatchTally`, rollback state; the words are `results.*` in `smash_text.ron`). It is not centred, because the camera ends on the winner. A fall credits the last fighter that damaged the victim in the last 10 s. Pummels and throws count (`CaptureDamaged`). Film it with `capture_scene --route smash_gameplay --character ID --stocks 1`. With more than two sides, each row has the place its side came in, by falls and then by the last fall (`placings`). Not built: a separate screen, poses. Not playtested yet. |
| Victory poses, fanfare, stock cues | ✔ 2026-12-24 | S/M | — | A win stops the stage's song and plays the winner's fanfare: one tune in six bands, by fighter (`winner_music` in `smash_rules.ron`, `play_the_winners_music`; `dev/compose_smash_victory.py` in the music renderer). 2026-12-23: the opening count, GO, sudden death, a win and a draw each sound (`cues` in `smash_rules.ron`; `sound_the_match`). The knockout beat has its own sound. No victory pose: the match freezes on its last frame under the winner's name (Jon's ruling, `state_the_matchs_pace`). Not playtested yet. |
| Meter + authored super | ▢ | C | E1 | No cinematic Final Smash manager first. |

## 12. Presentation and audio

Reaction anchors and limited blends are built.
[CLIP1/CLIP2](smash-expressive-fighter-poses.md#clip1--carry-the-beat-through-the-existing-clip-request)
first fixes the event clock, authored loop rule and selected art. Continue
with [CLIP3's source-time map](smash-expressive-fighter-poses.md#clip3--preserve-source-motion-under-ruleset-retiming)
so a ruleset retime preserves the authored motion beat. Cast/audio
acceptance follows those distinctions.

| Feature | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| Dizzy stars | ✔ | — | — | |
| Shield-break pose sequence | ✔ 2026-12-05 | M | E1 | Four beats on one clock (`GuardBreakBeat`). Measured 2026-12-23 on the published sheets: 15 of 31 fighters draw the launch or the fall of a break, 22 draw `dizzy` or the collapse, and the rest fall back to `hit`. What is left is art. |
| Ledge-grab spark, respawn-platform FX | ✔ 2026-12-23 | S | — | A catch sparks at the lip and plays `player.ledge_grab`, which nothing had played (`movement_fx.rs`). The respawn platform has its own art (`smash_respawn_platform`), comes in a ring of light with `player.respawn` and goes in a puff (`hold_the_respawn_platforms`). The parry, tech and smash charge cues are now in the sound bank: a Smash session had no source for them, so they were silent there. Not playtested yet. |
| Offscreen indicators | ✔ | M | E1 | `ambition_render::rendering::cast_bubble`: a bubble on the edge of the view for a cast member outside it. |
| Screen/star KO variants | ✔ 2026-12-30 | M | — | The star ships: a fighter knocked out over the top, with a stock left, is flung past the camera, tumbles into the background and winks (`ambition_render::rendering::star_fall`). Presentation only. About one in four hits the glass in front of the camera, cracks it, and slides out of the frame. Film them with `capture_scene --route smash_gameplay --character ID --over-the-top TICK`. |
| Directional taunts, voice families, announcer | ▢ | S/M | — | |
| Rumble/haptics | ▢ later | M | E1 | Deferred (Jon, 2026-12-22): he plays on the keyboard, and turns rumble off on a pad. Some players will want it. Through the input backend, from resolved impacts, with an off switch. |

## 13. Training and tuning tools

| Feature | Status | Effort | Engine | Notes |
|---|---:|---:|---:|---|
| Live hitbox/hurtbox overlay | ✔ | M | E1 | The `Combat` debug preset; `dev_tools::force_combat_overlay` with `CombatOverlayLayers`. Owner: [`../moveset-inspector.md`](../moveset-inspector.md). |
| Move/frame-data display | ✔ | S/M | — | 2026-11-21: `ambition_combat::moveset::frame_readout::MoveFrameReadout` turns a `MovePlayback` into frames at the sim tick. It reports the frame the move is on, its total, the frame it hits on, the active spans and the recovery, plus the windows open now and whether it landed. Every number comes from `MoveSpec::frame_data`, the same derivation the brain reads. The hosted app's F3 surface draws a "Frame data" egui window with one line per move in play (`game/ambition_app/src/dev/frame_data.rs`), beside the combat overlay's phase bar and the frame-step panel. Guard `a_move_reads_in_frames_from_its_authored_windows`; the window itself was not seen on this VM (no display). |
| Pause / single-frame advance | ▢ | M | E1 | Through the simulation clock authority. The hosted app's F3 frame-step panel (`game/ambition_app/src/dev/frame_step.rs`) already freezes and steps the live composition as host developer state. It has not been measured inside a Smash match, and it is not the clock authority this row asks for. |
| Reset fighters / set percent | ✔ | S | — | 2026-11-21: `ambition_demo_smash::training::reset_fighters`, a one-shot system run between frames (`run_system_once_with(reset_fighters, TrainingReset::at_percent(80))`). Every seated fighter still in play goes back to its `seat_placement` about the room spawn, at rest, facing in, swing cancelled, reactions cleared. The meter is stated, not dealt: the asked percent against the match's pool, or (`TrainingReset::START`) the fighter's own handicap. A fighter in its KO beat is left to its beat, and an eliminated one stays out. Not a sim system, so no rewind replays it. The F3 "Frame data" window has buttons for 0, 50, 100 and 150% (2026-12-23), off while a peer is connected. Guard `a_training_reset_puts_the_fighters_back_on_the_percent_asked`. |
| Dummy behaviors and DI | ✔ | M | — | 2026-12-23: seven dummies (stand, crouch, jump, shield, jab, DI in, DI out). A CPU card's level button offers them after its last level (`dummies` in `smash_rules.ron`). Each is a `Dummy` brain template that holds no state (`ambition_characters::brain::dummy`). `match-report --dummy POLICY` plays one against a CPU. Not there: a dummy that techs, escapes a grab or mashes out of a combo on request. |
| Input record/replay | ▢ | C | E1 | Semantic control frames keyed to ticks. |
| Combo counter / true-combo diagnostic | ✔ | M | E1 | 2026-12-23: `ambition_combat::exchange::ExchangeLog`. A combo is a run of hits with no tick between them on which the victim could act. A hit up to 20 ticks late says how late it was. The F3 "Frame data" window prints it live, and `match-report` prints the lengths of a whole match. |
| Launch vector / blast-zone prediction | ▢ | S/M | E1 | Debug-only; separate prediction from authority. |
| Shield-health and frame-advantage readouts | ✔ | S/M | E1 | 2026-12-23: the same log and window. Frame advantage is the ticks that the attacker is free before its victim, on hit and on block. |
| Rollback reproduction capture | ◐ | C | E2 | Extend existing trace/replay seams only. |

## 14. CPU adoption

Current source exposes an execution gap before further scoring work:
[REC1–REC3](../engine/fighter-brain.md#rec1--execute-the-recovery-after-the-move-starts).
A CPU can select a recovery whose required motor control it never supplies.
Complete that path before using a move-start count as proof of adoption.

Simulation is controller-agnostic, so new mechanics work for CPU bodies. Add only
the smallest option or observation support that makes a mechanic reachable.
Strategy (charge timing, OOS punishes, parry by skill, tech direction, ledge
options, command grab against shield, reflector/counter decisions, item use,
recovery awareness) comes after the mechanic exists. `WAIT`: broad planner
redesign and multi-opponent strategy, until AI-policy ownership moves. Ladder
calibration is owned by [`../engine/fighter-brain.md`](../engine/fighter-brain.md).

### Shipped but unreached

The status column answers "does the engine have it?". It cannot say "nothing
reaches it in play". Known cases:

- **Smash attacks and their charge.** Reached since 2026-12-22: CPUs charged a
  smash in 38 of 40 noise streams of the charge test. An earlier census of
  George on the shipped ladder recorded zero smash starts.
- **Shield, parry, grab.** The brain offers shield only in disadvantage against
  an attacking foe, and prices a grab as a guard-beater (`GRAB_BEATS_GUARD`) plus
  a small percent term (`THROW_CONVERSION`). The triangle settles at "everybody
  attacks". `THROW_CONVERSION` is low on purpose (its doc says so). Changing it
  overrules a documented tuning decision; that is Jon's call. Do not "fix" shield,
  parry or capture mechanics on this evidence.
- **Back/up/down throws.** Every moveset authors all four throws. The CPU throws
  forward only; `capture_context_frame` declares that policy.
- **Capture perception.** `captured`, `holding_captive` and related fields are on
  `SelfView` only, and `BodyPhase` has no capture variant. At three or more seats
  (`MAX_SMASH_SEATS = 4`) a fighter cannot see a grab between two others.

### CPU shot habits, and two repairs that did not help (2026-12-24)

Oiler's cog toss is 38% of his moves, and his Pressure Burst hit 4 times in
121. Both come from one cause: he does not close the gap, and a shot is often
the only attack the ranking admits. Work on his approach, not on the shots.

- A homing shot limited to the heights its turn rate reaches: fewer shots, the
  same hit share (cog 41% and 40%), and no gain in damage dealt or taken for
  Oiler, Geppetto or the Director (18 matches each). A foe walks into a shot
  that the rule refuses.
- A strike at a set distance refused when a free foe can walk out of it: the
  bursts became cogs (45% of his moves), and he dealt 6% less.

Grabs are healthy. CPUs seldom grab each other because they seldom guard. A
dummy that holds its guard is grabbed 3 to 8 times in 40 seconds, and a pummel
and a throw follow almost every time.

### George Booul TRUE/FALSE vocabulary (Q81)

Ruling Q81 (2026-10-04): unreferenced art is not deleted for that reason, and
George's sign-flip art is evidence of his intended vocabulary.

**What exists (2026-10-04).** George's body sheet
(`tools/ambition_sprite2d_renderer/.../targets/characters/george_booul.py`)
has one state parameter: white = TRUE, charcoal = FALSE. Rows: `idle_false`
(the only FALSE loop), `toggle_state` (TRUE→FALSE flip), `not_fade` (NOT:
state to FALSE while opacity dips), `and_zap` (two-hand AND charge), plus
TRUE-only `idle`, `drift`, `hit`, `death`, `taunt` (FALSE variants are one
parameter away). His FX sheet `george_booul_vfx` has 21 rows: a negation
family (`false_sigil`, `binary_toggle`, `not_inversion`, `xor_split`), other
Boolean/ghost rows (`true_sigil`, `and_converge`, `boo_pop`,
`ghost_afterimage`, `proof_collapse`) and rows made for today's specials
(`bivalence_weak/strong`, `modus_ponens_dash/impact`,
`excluded_middle_{windup,launch,ascent,gate,tail}`,
`reductio_{drop,impact,bounce}`). `scripts/measure/measure_fx_row_reachability.py
--owners` reports 1 of 21 rows named, and that name is in a render test, so
gameplay reach is 0. None is superseded: each special-move row targets a move
id that still exists, and the state rows wait for a mechanic.

**What is not wired.** His Smash specials draw generic effects (`sonic_boom`,
`classic_burst`, `smoke_burst`), and his attacks, specials, grab and throws
draw `idle` because his sheet has no `attack`/`special`/`grab`/`throw_*` rows
and `smash_moveset.ron` names none of his own rows. A move may name a row
directly (`anim_index.rs` resolves by row name), so binding the special-move FX
rows and his state rows is content work. The sound cue derived for a row
(`vfx.<family>.<row>`) is missing for the five `excluded_middle_*` rows and
`ghost_afterimage` (the bank packs them under other names); fix the cue names
when the rows are wired.

**Planned gameplay (not built).** George's concept is a hovering trap-zoner
whose TRUE state favours setup and whose FALSE state favours feints and fades.
He is the concrete customer the "Transformation/stance" row (§7) waits for: a
TRUE/FALSE state that a move toggles (`toggle_state`, `binary_toggle`), NOT as
a fade/feint (`not_fade`, `not_inversion`), AND as a two-input charge
(`and_zap`, `and_converge`). Design the mechanic from his concept first; do
not invent a mechanic per asset. Also: `demos/moveset-reviews.md` does not
list George.

**Pirate Admiral FX (same ruling).** `pirate_admiral_vfx` has 14 rows and
nothing names any of them. Superseded by later moves: `boarding_wake` (the old
side-B `boarding_run`, replaced by `run_out_the_guns`) and the three
`grapple_*` rows (up-B `grapple_line`, replaced by `call_the_shark`); keep them
as art until a tether/grab customer or a decision to delete. Match current
moves and are not wired: `black_powder_flash`, `grapeshot_cloud`,
`powder_smoke` (`grapeshot`), `heave_to_anchor`, `heave_to_brake`
(`heave_to`), `cutlass_wake`, `cutlass_clash`, `deck_splinter_burst`.

### Stand-in kit

The standalone demo seats George plus two stand-ins that share one contract
(`smash_duelist_a.ron`). That contract hand-builds its attack verbs instead of
using `SmashRepertoire`, whose nineteen non-`Option` fields make a partial kit
impossible. The stand-in binds four specials (`read_and_seize`, `riposte`,
`lunge_grab`, `slip_upward`) and leaves two special presses unanswered that
George answers; guard
`the_stand_in_is_george_s_genre_shape_with_the_special_button_removed`. Q89
(2026-10-04, [`../maintainer-decisions.md`](../maintainer-decisions.md)): a
thin test stand-in may keep an incomplete kit on purpose. Do not invent
specials to fill each input slot. The ruling covers stand-ins and proof
characters only; when the real Robot becomes game content, its move vocabulary
is authored deliberately. The composed app's selectable fighters all have
complete kits
(`report_the_smash_kit_every_selectable_fighter_has`).

## 15. Engine primitives

| ID | Primitive | Class | Status |
|---|---|---:|---|
| `P01` | Move charge state | E1 | ✔ `MoveSpec::charge_gesture`; stored charge on one move. Unreached by CPUs (above). |
| `P02` | Hit reaction policy | E1 | ◐ `HitReaction` has `Strike` and `Windbox`; autolink has a road. Contact modifiers ship in `S0.3`. Other reaction kinds belong to `S0.8`. |
| `P03` | Same-move hitbox arbitration | E1 | ✔ `StrikeRank`. |
| `P04` | Move defense windows | E1 | ✔ `project_move_defense_windows`. |
| `P05` | On-block cancel fact | E1 | ✔ `MoveContact`. |
| `P06` | Ground locomotion phase | E1 | ✔ `LocomotionTuning`; dash and pivot moves derive from it. |
| `P07` | Combat action buffer | E1 | ✔ `BodyActionBuffer`, spent only by acceptance. |
| `P08` | Attack-strength hint | E1 | ✔ `AttackStrengthHint`. |
| `P09` | Shield/OOS arbitration | E1 | ✔ `OutOfShield`, one gate. |
| `P10` | Tech surfaces and result | E1 | ✔ surfaces and presentation. The brain must not see `tumble_untechable`: a tech into an untechable launch costs the option, which makes teching a read. |
| `P11` | Capture acquisition policy | E2 | ◐ one writer of `CaptureAttemptRequested` (`translate_authored_capture_effects`). Standing, dash, pivot, command, grounded tether and hit-grabs ship. Airborne capture is excluded (§6). See the [animation and variant campaign](smash-combat-quality.md#grab-animation-and-variants). |
| `P12` | Recovery-use budget | E1 | ✔ `recovery_charges`. Helplessness is a stored episode, not `charges == 0`. |
| `P13` | Participant-generic item path | E2 | ✔ `DrivenBodies`. |
| `P14` | Resolved presentation facts | E1 | ✔ charge, unhittable, launch beat, shield-break phase, `KnockoutBeatRequested::eliminated` and `::launch` (the ring-out blast shoots from the crossed edge, opposite the launch), `KnockedOutOfTheWorld` (a ringed-out fighter is not drawn until it respawns), finish zoom. |

None of these needs the actor-monolith carve or composition cleanup first. `E2`
means coordinated work, not a prerequisite.

## 16. Not worth generalizing yet

- a universal stance/transformation framework;
- a generic status-effect scripting VM;
- an exhaustive clone of every Ultimate hitbox flag;
- cinematic Final Smash infrastructure before a resource + authored super proves
  the need;
- Spirits/equipment parity, assist-trophy-scale summoning, collectible meta
  systems;
- broad fighter-AI planner expansion before AI-policy ownership moves;
- online matchmaking or lobby work;
- Melee bug parity (accidental wavedash, L-cancel). Add a wanted technique as a
  deliberate rule.

## 17. Current implementation order

**2026-12-21.** Start the [combat review](smash-combat-quality.md#combat-review)
with the four-player CPU match. Check older inventory findings against
the current build before you select work.

**Priority update 2026-12-07:** the bounded [combat quality campaign](smash-combat-quality.md)
comes before broad environmental creature attack authoring. It uses a small
playable cast to improve the shared combat loop. It does not promote all of
D72 above the flagship. Other Smash feature breadth and shell polish remain
later work. Shared fixes stay in their engine/presentation lanes.

**Priority update 2026-12-08:** restore smash input and tune Alice and
Mary-O's ground control first. Check foot contact and animation timing
before expanding the cast. Then use the reference bouts and GNU-ton's
full encounter to assess combat. See the
[playtest follow-up](smash-combat-quality.md#playtest-follow-up).

The `S0.*` gate closed on 2026-11-20. Preserve those receipts. The
post-gate hit-grab/recoil and training/rule-selector slices also shipped;
do not repeat them to satisfy an old priority paragraph.

Start the reference bouts and first useful content fixes now, in
parallel with diagnosis of shared failures. GNU-ton's actual boss duel
and Alice-to-Fia chargen reuse are early campaign customers. See the
[current design constraints](moveset-reviews.md#1-current-design-constraints);
other moves and their visuals are open to replacement. Use the campaign's fighter loop,
[Melee source comparison](../../related-work/smash-melee-combat-reference.md)
and acceptance. [Attack coverage and engagement spacing](smash-combat-quality.md#41-attack-coverage-and-engagement-spacing-fq1-priority)
is a priority within FQ1, alongside movement and ordinary attacks, not a
later roster-polish task. Verify the suspected range-convention mismatch and
actual contact opportunities through the shared combat and brain owners.
A reference audit must not delay the first playable fixes. The following is the dependency order for selected mechanics,
not a requirement to finish all five items before an improved playable bout.

1. Establish shared action permission/interruption and coherent action time:
   [ACT1/ACT2](../../systems/body-action-execution.md). These have ordinary
   Ambition customers. Do not tune frame advantage around a move clock
   that advances while its owner is held.
   Include the [CR1 reaction refinement](../../systems/hit-reception.md#status-and-reaction)
   for the selected status-hit customer; a contact is not accepted reaction.
2. Complete one timed tech/getup and the existing clip request:
   [ACT3](../../systems/body-action-execution.md#floor-recovery)
   and [CLIP1/CLIP2](smash-expressive-fighter-poses.md#clip1--carry-the-beat-through-the-existing-clip-request).
   [CLIP3](smash-expressive-fighter-poses.md#clip3--preserve-source-motion-under-ruleset-retiming)
   can proceed independently: selected attack timing must keep its source
   motion beat before a timing/animation polish pass.
   The Ambition landing/recoil and binding slices can precede the Smash-only
   floor work. Keep defense, commitment, motion and visual lifetime distinct.
3. Complete actual CPU recovery:
   [REC1](../engine/fighter-brain.md#rec1--execute-the-recovery-after-the-move-starts)
   plus only the forecast/execution follow-up needed for the chosen return.
   Other REC2/REC3 work remains separately selectable. The reported Admiral
   return is the first customer: use the accepted move, effective carrier routing, checked
   connector and real rider support; subject-passable gates are not support.
   This can proceed beside visual work; it does
   not wait for the whole roster to have new art.
4. Run the [bounded demo acceptance pass](smash-feel-audit-2026-10-29.md#a-bounded-demo-acceptance-pass-after-the-shared-fixes).
   Fill art gaps that remain after the actual request and clock are correct.
   Review transitions, motion character, sound, camera and controls together.
5. Then remeasure the shipped ladder and choose one evidenced strategy or
   move-adoption gap. Start with a trace, not another scorer term. Use
   `match-report --ladder` and `capture-probe`; a real round needs its
   entry assets. Do not activate tactics or rollout just to raise a score.

This is a dependency order for a bounded product pass, not a requirement to
finish every shared architecture plan before testing a fighter.

Items still wait on Jon's stated scope in §8. Product choices such as a
stance, separate stage select or cinematic super retain their existing
decision owners. The reviewed source does not establish that the shark needs
a speed, damage or lease nerf; tune its power after its real execution works.
