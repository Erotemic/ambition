//! ⛔ AND IT RE-EXPORTS NOTHING. Three `pub use` lines forwarded
//! `ambition_combat::util` and `_core::hit_response` items from here, which is
//! the same facade shape that hid this module's real coupling for months.
//! Callers name the owner.
//!
//! Victim-side combat damage resolution: shield blocks, knockback, hitstun,
//! safe-respawn, and death-respawn for the controlled body, plus the
//! `apply_player_hit_events` system that drives them off the victim-side
//! `HitEvent` channel.
//!
//! This is runtime (sim) logic — it emits `SfxMessage`/`VfxMessage` *facts* but
//! holds no render dependency (`VfxMessage` is `ambition_vfx`, not
//! `ambition_render`). It lived in `ambition_app` only because it was authored
//! beside the room/attack glue; it belongs here in the combat runtime, where the
//! state it mutates already lives.
//!
//! Player-centrism note: the bodies still name the controlled actor "player"
//! because the component vocabulary (`BodyCombat`, `ae::BodyClustersMut`)
//! does. The relativity-principle fix is the actor-unification rename of those
//! types, tracked separately; this drain only relocates and de-render-couples.
//!
//! ⛔⛔ WHAT THIS CRATE REFUSES.
//!
//! - **The ATTACK side.** This resolves what happens TO a body: what a swing is,
//!   when it is active and who it reaches are the attacker's, and they live in
//!   `ambition_combat`. A `HitEvent` arriving here has already been adjudicated.
//! - **Whether two bodies are ENEMIES.** Hostility, teams and friendly fire are
//!   the disposition layer's answer; this crate applies a hit somebody else
//!   decided was legal.
//! - **Drawing.** Enforced rather than promised: `ambition_vfx` supplies the cue
//!   vocabulary and `ambition_render` is absent from this crate's manifest, so a
//!   thing that must DRAW cannot compile here.
//!
//! ⚠ AND ONE EDGE THAT IS BORDERLINE RATHER THAN REFUSED: `ambition_persistence`,
//! for the assist-mode damage scale. A damage resolver reading a settings store
//! is worth somebody's judgement; it is named here so the next arrival is weighed
//! against a stated boundary rather than against this one precedent.

use ambition_combat::util::shield_blocks_hit;
use bevy::prelude::{Entity, MessageWriter, Query, Res, ResMut};

use ambition_platformer2d_core as ae;
use ambition_vfx::vfx::{DebrisBurstMessage, VfxForRoom, VfxMessage, VfxWriter};

use ambition_characters::actor::BodyAnimFacts;
use ambition_characters::actor::{BodyCombat, BodyHealth, BodyWallet, BodyWalletShield};
use ambition_characters::equipment::WornEquipment;
use ambition_combat::death_rules::ActorDiedMessage;
use ambition_combat::events::{GameplayBannerRequested, HitEvent as FeatureHitEvent, HitTarget};
use ambition_combat::feel::FeelTuning;
use ambition_platformer2d_shared_tangle::safe_position::PlayerSafetyState;
use ambition_platformer2d_shared_tangle::safe_position::{
    remember_safe_player_position, RoomTransitionCooldown, SafePositionContext,
};
use ambition_sfx::{SfxMessage, SfxWriter};
use ambition_time::time_control::{ClockRequester, ClockResetRequest};

// `body_vulnerable` / `shield_blocks_hit` moved to `ambition_combat::util`
// (E2): they are the shared victim-gate predicates every damage EMITTER
// reads — combat vocabulary, not victim-side application code.

// The CM1 knockback-scaling LAW left this crate at E2 for `ambition_combat`,
// and left THAT crate on 2026-09-20 for
// `ambition_entity_catalog::launch::launch_speed` — so the fighter brain,
// which cannot see `ambition_combat`, spends the same law the hit resolver
// does instead of a second simpler copy.

// Re-exported here because this is where its consumers learned to name it.

/// Per-body feel values for [`resolve_body_hit`] — how hard the hit reads on
/// THIS body (blink length, i-frame window), not whether it lands. The player
/// and actors pass different numbers; the rule is one.
#[derive(Clone, Copy, Debug)]
pub struct BodyHitFeel {
    /// Damage-blink armed on a damaging hit.
    pub hit_flash: f32,
    /// Post-hit i-frame window armed on a damaging hit.
    pub damage_invuln_time: f32,
    /// Damage-blink armed on a BLOCKED hit (0.0 leaves the flash untouched).
    pub block_hit_flash: f32,
    /// Guard i-frame on a blocked hit: the timer is raised to at least this.
    pub block_invuln_floor: f32,
    /// Hitstop when a worn ARMOR row absorbs the hit instead of HP taking it.
    ///
    /// absorbing a hit is not a quiet event — losing a form is the most consequential thing short
    /// of dying — and this branch returns before the damaging path's beat, so without a number here
    /// it had none.
    pub armor_hitstop_time: f32,
    /// How long a blocked hit freezes the defender: see [`block_hitlag`].
    pub block_hitlag_s: f32,
}

/// The freeze a guard owes for the hit it blocked, from the one hitlag law.
///
/// Only where hitlag is per body: both bodies of a contact hold for the same
/// time, so the attacker does not pay a freeze that the defender skips. Where a
/// connect stops the world, a block does not stop it.
pub fn block_hitlag(feel: &ambition_combat::feel::FeelTuning, damage: i32, hitlag_scale: f32, heavy: bool) -> f32 {
    if feel.world_freezes_on_hit {
        return 0.0;
    }
    ae::hit_response::hitlag_duration(damage, &ambition_combat::hit_reaction::hit_response_tuning(feel, heavy)) * hitlag_scale
}

/// A raised guard, and everything a block costs the body behind it.
///
/// one argument rather than three, because the three costs are one decision.
/// A caller that could pass the state without the velocity would be a caller
/// that could take the block and forget the shove.
pub struct GuardUnderFire<'a> {
    pub state: &'a mut ae::BodyShieldState,
    pub tuning: ae::ShieldTuning,
    /// The defender's own velocity. A block costs SPACE as well as integrity
    /// and tempo, and this is where that lands.
    pub vel: &'a mut ae::Vec2,
    /// The body's size, so a SPENT guard can stop covering all of it.
    pub body_size: ae::Vec2,
    /// How much more than its damage a block of this hit spends (S0.3).
    pub extra_shield_damage: u16,
}

impl<'a> GuardUnderFire<'a> {
    /// The guard this hit meets — `None` when the hit offers none.
    ///
    /// ⛔⛔ A WINDBOX OFFERS NO GUARD TO SPEND. Its authored contract is *"pushes,
    /// and nothing else"* — explicitly NO SHIELD — and both damage roads handed
    /// the resolver a guard for every contact alike, so a gust spent shield
    /// integrity, charged shieldstun and applied pushback exactly like a strike.
    /// `Option` already meant *"no guard participates in this hit"*; it simply
    /// was never used to say so.
    ///
    /// ⭐ AND THE FACT WAS ALREADY AT THE SITE. The producer sets
    /// `flinchless: hitbox.windbox().is_some()`, so *"this is a push, not a
    /// strike"* rides the knockback to both roads. No new channel — the review
    /// proposed a `DefenseInteraction` enum and it is not needed.
    ///
    /// ⭐⭐ ONE COPY, WHICH IS WHY THIS IS A CONSTRUCTOR AND NOT A COMMENT ON
    /// EACH ROAD. It was written twice, with near-identical prose, in the two
    /// places D203 exists to stop rules being written twice — and there is now
    /// nowhere else a `GuardUnderFire` can be built.
    pub fn offered_to(
        knockback: Option<&ambition_combat::HitKnockback>,
        state: &'a mut ae::BodyShieldState,
        tuning: ae::ShieldTuning,
        vel: &'a mut ae::Vec2,
        body_size: ae::Vec2,
    ) -> Option<Self> {
        // A gust, and an unblockable strike (S0.3), meet no guard.
        if knockback.is_some_and(|knockback| !knockback.meets_guard()) {
            return None;
        }
        Some(Self {
            state,
            tuning,
            vel,
            body_size,
            extra_shield_damage: knockback.map_or(0, |knockback| knockback.extra_shield_damage()),
        })
    }
}

/// What [`resolve_body_hit`] decided about one hit on one body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BodyHitResolution {
    Ignored,
    /// The receiver accepted the strike but its policy prevents health loss.
    Protected,
    /// The body's raised shield consumed the hit: no damage, but the hit DID
    /// register (guard i-frame armed; the caller plays block feedback).
    Blocked,
    /// The hit registered, but it never reaches HP or the death path.
    Armored,
    /// A wallet-backed shield absorbed the hit before HP/death resolution.
    /// `spent` is the entire positive balance consumed by the resolver.
    WalletShielded {
        spent: i32,
    },
    Damaged {
        damage: i32,
        died: bool,
    },
}

impl BodyHitResolution {
    /// The accepted damage amount, after all defenses and damage modifiers.
    pub fn damage_applied(self) -> i32 {
        match self { Self::Damaged { damage, .. } => damage, _ => 0 }
    }
}

/// The native receiver's decision about one admitted hit.
///
/// Identities and scope are captured before the receiver can retire. Entity
/// handles are only for delivery to the same live body. The decision does not
/// imply a knockout: health policy and the lifecycle owner decide that.
#[derive(bevy::prelude::Message, Clone, Debug, PartialEq)]
pub struct BodyHitResolved {
    pub projectile: Option<ambition_combat::HitIdentity>,
    pub body: Entity,
    pub attacker: Option<Entity>,
    pub identity: ambition_combat::HitIdentity,
    pub attacker_identity: Option<ambition_combat::HitIdentity>,
    pub observed_at: u64,
    pub resolution: BodyHitResolution,
    pub source: ambition_combat::HitSource,
    pub raw_damage: i32,
    pub damage_types: ambition_combat::damage_types::DamageTypes,
    pub attacker_move_instance: Option<u32>,
    pub ray_jump: Option<ambition_combat::hit_origin::RayJumpOnDamage>,
}

pub mod ray_jump;
pub mod wounds;
pub mod reception;
pub mod extension;

/// The launch, announced. Carries [`BodyReaction`]'s three inputs beside the
/// velocity they produced, because the velocity alone cannot say whether a short
/// launch was a weak hit or a well-DI'd one.
///
/// Feature-gated and `Option`-written: read by
/// an instrument and nothing else, so a composition that never registers it must
/// publish nothing rather than panic.
#[cfg(feature = "causal")]
#[derive(bevy::prelude::Message, Clone, Copy, Debug, PartialEq)]
pub struct BodyReactionApplied {
    pub body: bevy::prelude::Entity,
    pub reaction: BodyReaction,
}

/// Deterministic victim-side fact emitted when a [`BodyWalletShield`] spends a
/// wallet balance. The generic resolver owns survival; game content owns how
/// the spent currency is presented (for example, as scattered rings).
#[derive(bevy::prelude::Message, Clone, Copy, Debug, PartialEq)]
pub struct WalletShieldSpent {
    pub victim: Entity,
    pub amount: i32,
    pub pos: ae::Vec2,
}

/// A wallet the resolver is permitted to spend as armor.
///
/// The capability is [`BodyWalletShield`] — owning currency is NOT the same fact
/// as currency that absorbs damage, and the difference must survive into the
/// resolver's signature. Passing a bare `&mut BodyWallet` would let a caller
/// forget the marker query and silently turn every wallet into a shield; the
/// constructor takes the marker by reference so the capability check cannot be
/// skipped, and the resolver never has to carry a field it does not read.
pub struct WalletArmor<'a>(&'a mut BodyWallet);

impl<'a> WalletArmor<'a> {
    /// Pair a wallet with the marker that makes it defensive. The marker is
    /// carried only to make the capability a precondition of construction.
    pub fn new(wallet: &'a mut BodyWallet, _shield: &BodyWalletShield) -> Self {
        Self(wallet)
    }

    /// Spend the whole positive balance, or `None` when there is nothing to
    /// spend and the hit must fall through to HP.
    fn spend_all(self) -> Option<i32> {
        (self.0.balance > 0).then(|| std::mem::replace(&mut self.0.balance, 0))
    }
}

/// What a hit may do to a body's life, decided before the hit is resolved:
/// the answer of the body's `mortality` tree
/// (`ambition_characters::actor::mortality`) to this hit, or the player's
/// policy. A floor on health is applied to the damage by the caller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HitMortality {
    /// The hit kills when it takes the body's health to zero.
    #[default]
    Dies,
    /// The hit takes no health: the body is protected.
    Survive,
    /// The hit kills the body whatever its health, once it lands.
    Kill,
}

impl HitMortality {
    fn apply(self, health: &mut BodyHealth, damage: i32) -> bool {
        match self {
            Self::Kill => health.take_lethal(damage),
            _ => health.damage(damage),
        }
    }
}

/// The captor already won the defense check. Apply the authored amount
/// once, without a second launch, hit pause, or protection timer.
pub fn resolve_capture_damage(
    health: Option<&mut BodyHealth>,
    damage: i32,
    mortality: HitMortality,
) -> BodyHitResolution {
    let Some(health) = health.filter(|h| h.alive() && !h.health.invulnerable.any()) else {
        return BodyHitResolution::Ignored;
    };
    if mortality == HitMortality::Survive {
        return BodyHitResolution::Protected;
    }
    BodyHitResolution::Damaged { damage, died: mortality.apply(health, damage) }
}

/// MECHANICS contract:
/// - i-frames are consumed HERE, at consume time, for every body — no emitter
///   decides them (an emitter may still read `body_vulnerable` to early-out or
///   mute feedback, but the event must flow).
/// - `damage_multiplier` is a policy hook (player: difficulty × assist;
///   actors: 1.0). A landed hit always deals at least 1 damage.
/// - a hit whose `mortality` is `Survive` takes no health at all; one whose
///   mortality is `Kill` empties the pool once it lands.
/// - `health: None` (headless test bodies) resolves as damaged-but-undying.
#[allow(clippy::too_many_arguments)]
pub fn resolve_body_hit(
    reaction: ae::hit_response::HitReaction,
    combat: &mut BodyCombat,
    mut health: Option<&mut BodyHealth>,
    armor: Option<&mut WornEquipment>,
    wallet_shield: Option<WalletArmor<'_>>,
    // the GUARD ITSELF, not just whether it is up. A block spends integrity,
    // charges shieldstun and shoves the defender, and every one of those costs
    // belongs inside the decision that grants the block rather than in a
    // follow-up the next caller can forget.
    shield: Option<GuardUnderFire<'_>>,
    facing: f32,
    body_pos: ae::Vec2,
    impact_pos: ae::Vec2,
    gravity_dir: ae::Vec2,
    raw_damage: i32,
    damage_multiplier: f32,
    // What this hit may do to the body's life (`HitMortality`).
    mortality: HitMortality,
    feel: BodyHitFeel,
    // Whether this hit is UNSTOPPABLE: no i-frame gate, no shield, no armor,
    // no wallet, and not even a `Survive` mortality.
    //
    // Exactly one source is — the blast zone. Every defence above is a defence
    // against BEING HIT, and nothing hit this body: the world stopped. You
    // cannot be invulnerable to the edge of the world, you cannot block it,
    // and a training dummy that has left the stage is not training.
    //
    // It matters by the frame. The launch that throws a body off the stage is
    // the same event that arms its knockback i-frames — 0.2s on an actor, 0.75s
    // on the player — so gating the blast zone on vulnerability makes the case
    // it is FOR the case it handles worst: the victim crosses the line and
    // falls for up to 45 frames with nothing happening.
    //
    // The one gate it does NOT bypass is `!alive()`. The blast gate is a
    // position test that re-fires every tick, so a corpse outside the world
    // must stop being killed.
    // Is this body EVADING? — the published maneuver fact
    // (`BodyMotionFacts::evading`), which is the one term of
    // [`body_vulnerable`] this resolver cannot read off the values it already
    // holds. `false` for a caller with no motion projection.
    evading: bool,
    unstoppable: bool,
) -> BodyHitResolution {
    // Read before the armor below is spent: what the worn rows make of a hit
    // the body takes (SM12).
    let taken_scale = ambition_characters::equipment::damage_scale(
        armor.as_deref(),
        ambition_characters::equipment::body_param::DAMAGE_TAKEN,
    );
    // THE ONE ELIGIBILITY GATE, asked HERE — in the resolver both damage roads
    // share — rather than by each road for itself.
    //
    // It used to ask only about post-hit i-frames, and the rest of the rule
    // lived upstream on the primary player's road alone. The actor road, which
    // is the road every match fighter takes, never asked at all: an evading
    // fighter, a fighter inside a respawn's untouchable grant, or a fighter
    // inside a move's authored `Invuln` window was struck normally, and the
    // `unhittable` fact presentation blinks on said the opposite. Two answers to
    // one question is the shape that keeps producing this bug.
    let invulnerable = health
        .as_deref()
        .map(|health| health.health.invulnerable)
        .unwrap_or_default();
    let guard = shield.as_ref().map(|g| *g.state).unwrap_or_default();
    if !unstoppable
        && !ambition_combat::util::body_vulnerable(invulnerable, evading, &guard, combat)
    {
        return BodyHitResolution::Ignored;
    }
    if let Some(health) = health.as_deref() {
        if !health.alive() {
            return BodyHitResolution::Ignored;
        }
    }
    // A gust can move the body without arming the repeat-damage window.
    if reaction == ae::hit_response::HitReaction::Windbox && !unstoppable {
        return BodyHitResolution::Damaged { damage: 0, died: false };
    }
    // Every road below is a registered strike: blocked, armored, shielded or
    // damaged.
    combat.note_struck();
    // a spent guard covers less of the body, so "is the guard up" and
    // "does the guard reach this hit" are two questions and a poke answers the
    // second one no. A body whose shield is not a resource covers everything,
    // which is every body outside a match.
    let shield_active = shield.as_ref().is_some_and(|g| {
        g.state.active
            && ambition_combat::util::guard_covers_hit(
                g.tuning.coverage_at(g.state.integrity_fraction(g.tuning)),
                g.state.shield_tilt,
                body_pos,
                g.body_size,
                impact_pos,
                gravity_dir,
            )
    });
    if !unstoppable && shield_blocks_hit(shield_active, facing, body_pos, impact_pos, gravity_dir) {
        if feel.block_hit_flash > 0.0 {
            combat.hit_flash = feel.block_hit_flash;
        }
        combat.damage_invuln_timer = combat.damage_invuln_timer.max(feel.block_invuln_floor);
        combat.hitstop_timer = combat.hitstop_timer.max(feel.block_hitlag_s);
        if let Some(guard) = shield {
            // Before the spend: a blow that breaks the guard is a blocked blow too.
            guard.state.note_blocked_blow(impact_pos - body_pos);
            // The extra spends the guard only; the pushback below stays the
            // hit's own.
            ae::body_clusters::spend_shield_on_block(
                guard.state,
                guard.tuning,
                raw_damage + i32::from(guard.extra_shield_damage),
            );
            // the third cost, and the one that is about SPACE. Integrity
            // is the resource, shieldstun is the tempo, and this is the ground:
            // hold a guard near a ledge and the hits themselves walk you toward
            // it. Lateral only — a block pushes you back, never up or into the
            // floor — so it is taken perpendicular to the body's own gravity and
            // works under any of it.
            let push = guard.tuning.pushback_per_damage * raw_damage.max(0) as f32;
            if push > 0.0 {
                let away = body_pos - impact_pos;
                let lateral = away - gravity_dir * away.dot(gravity_dir);
                if let Some(dir) = lateral.try_normalize() {
                    *guard.vel += dir * push;
                }
            }
        }
        return BodyHitResolution::Blocked;
    }
    // Generic — any body carrying a `WornEquipment` with a `ConsumeAsArmor` row gets this; the
    // player is the only wirer today. A `Survive` hit still spends armor (a downgrade is a
    // state change worth honoring), then reaches the no-death path below anyway.
    if let Some(armor) = armor.filter(|_| !unstoppable) {
        if armor.consume_armor().is_some() {
            combat.hit_flash = feel.hit_flash;
            combat.damage_invuln_timer = feel.damage_invuln_time;
            // She shrank mid-stride with no beat, which reads as the hit not landing at all.
            //
            // the hitstop only; NOT the recoil lock or the carried launch. Those
            // belong to being THROWN, and armor absorbs the throw — that is what
            // absorbing means. What is owed is the pause that says it happened.
            combat.hitstop_timer = combat.hitstop_timer.max(feel.armor_hitstop_time);
            return BodyHitResolution::Armored;
        }
    }
    // Wallet-backed armor is resolved before HP and death. A lethal hit against
    // a one-health body carrying currency therefore spends the balance rather
    // than entering the respawn path.
    if let Some(spent) = wallet_shield
        .filter(|_| !unstoppable)
        .and_then(WalletArmor::spend_all)
    {
        combat.hit_flash = feel.hit_flash;
        combat.damage_invuln_timer = feel.damage_invuln_time;
        // The rings burst out of a body that never flinched.
        //
        // the hitstop ONLY, exactly as for armor. The recoil lock and the
        // carried launch belong to being THROWN, and the caller already keeps
        // the physical reaction — a `HitMode::Knockback` still knocks the body
        // off its ledge. What is owed here is the pause that says it happened.
        combat.hitstop_timer = combat.hitstop_timer.max(feel.armor_hitstop_time);
        return BodyHitResolution::WalletShielded { spent };
    }
    combat.hit_flash = feel.hit_flash;
    combat.damage_invuln_timer = feel.damage_invuln_time;
    combat.struck_height = -(impact_pos - body_pos).dot(gravity_dir);
    // The victim's worn damage factor (an aura form's defense, SM12) joins
    // the difficulty's.
    let damage_multiplier = damage_multiplier * taken_scale;
    let damage = ((raw_damage as f32) * damage_multiplier).round() as i32;
    // Preserve zero damage. Apply the floor only when the original value was positive.
    let damage = if raw_damage <= 0 { 0 } else { damage.max(1) };
    if mortality == HitMortality::Survive && !unstoppable {
        return BodyHitResolution::Protected;
    }
    let died = health
        .as_deref_mut()
        .map(|health| mortality.apply(health, damage))
        .unwrap_or(false);
    // ⭐ A KILLING BLOW SAYS HOW BIG IT WAS. "Its health pool reached zero" is
    // true of a chip and of a detonation alike, and the two want opposite fixes:
    // one is a survivability number, the other is a rule that should not apply.
    // The amount is the only thing that tells them apart from a log.
    if died {
        bevy::log::info!(
            target: "ambition::mount",
            "lethal blow: damage={damage} (raw={raw_damage}) unstoppable={unstoppable} \
             — `unstoppable` means the BLAST ZONE, which spends the whole pool \
             and no survivability number can answer",
        );
    }
    BodyHitResolution::Damaged { damage, died }
}

/// The player's mortality: its god mode's, not its character's tree. The
/// player road has never read a character's mortality, and a player that
/// cannot be killed is a debug power, not content.
fn player_mortality(undying: bool) -> HitMortality {
    if undying { HitMortality::Survive } else { HitMortality::Dies }
}

// Every ruleset that wanted a death to MEAN something had to claw the body back from that,
// which is what Mary-O's death beat was: six counter-measures, none of them about dying.
//
// The respawn is a CONSEQUENCE now. It happens through the one shared road
// (`reset_sandbox`, reached by `RoomReplayRequested`) when the game's authored
// `DeathRules` say so, or inside a ruleset that owns its own — never as a reflex
// in the frame the body died.

/// The two things a death ANNOUNCES, bundled because Bevy caps a system at
/// 16 parameters and the player-damage system was at the cap.
///
/// Grouping by meaning rather than to make a number fit: both are written at the
/// same moment for the same reason, and a future consumer of "this body died"
/// belongs in here beside them rather than as a 17th parameter.
#[derive(bevy::ecs::system::SystemParam)]
pub struct BodyDeathWriters<'w, 's> {
    /// The world's own death record — position and attribution.
    pub died: MessageWriter<'w, ActorDiedMessage>,
    /// S4: a KO of a body whose death a RULESET owns, for the stocks loop. A
    /// separate message rather than a flag on `ActorDiedMessage` because the two
    /// do not fire together: an `Unbounded` fighter is knocked out without dying
    /// in the world's sense at all.
    pub knockouts: MessageWriter<'w, ambition_combat::stocks::BodyKnockedOut>,
    /// The reception decision and the move's outcome (connect or block), for
    /// the simulation: the match freeze and a move's `Connected` read them.
    pub receptions: reception::BodyHitReporter<'w, 's>,
    /// The LAUNCH the reaction produced. `Option`: a beat a headless fixture
    /// need not register (see `BodyHitReporter`'s connect writer).
    #[cfg(feature = "causal")]
    pub reactions: Option<MessageWriter<'w, BodyReactionApplied>>,
}

/// Resolve this frame's hits against one body. Returns true when the body was
/// Class-B remapped (`docs/concepts/movement-collision.md`) — a death respawn or a
/// hazard safe-respawn both teleport it. Knockback does not: it writes velocity,
/// which is Class-A's business. The caller owns the entity id, so the caller
/// records into `ClassBRemapLog`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_player_damage_events(
    player_entity: Entity,
    // True when this body carries `RulesetOwnsDeath` — a match, not the world,
    // decides what a zero-health fighter means.
    ruleset_owns_death: bool,
    // A13: the attacker's bank and this body's own, resolved by the caller which
    // holds the queries.
    attacker_source: Option<&ambition_sfx::PresentationSourceId>,
    victim_source: Option<&ambition_sfx::PresentationSourceId>,
    // Whether the striker hits heavy, resolved by the caller which holds the
    // queries — the same shape `attacker_source` above already uses.
    heavy_attacker: bool,
    // The room's line between light and heavy hits (its game's rule).
    strike_weight: Option<ambition_combat::strike_weight::StrikeWeightRules>,
    _world: &ae::World,
    sfx: &mut SfxWriter,
    // Bound to the live room of the struck body.
    vfx: &mut VfxForRoom<'_, '_>,
    debris: &mut MessageWriter<DebrisBurstMessage>,
    death_writers: &mut BodyDeathWriters<'_, '_>,
    clusters: &mut ae::BodyClustersMut<'_>,
    // `None` while another live room stays: the sim clock is one clock for
    // the whole world, and one body's respawn does not snap another room's
    // bullet time (OW1; the decision is in the open-world plan).
    clock_resets: Option<&mut MessageWriter<ClockResetRequest>>,
    safety: &mut PlayerSafetyState,
    banner_requests: &mut MessageWriter<GameplayBannerRequested>,
    mut player_health: Option<&mut BodyHealth>,
    // A3: the player's worn equipment, so an armor row can absorb this hit before
    // it reaches HP. `None` for a player wearing nothing.
    armor: Option<&mut WornEquipment>,
    wallet_shield: Option<WalletArmor<'_>>,
    wallet_shield_spent: &mut MessageWriter<WalletShieldSpent>,
    damage_events: &[FeatureHitEvent],
    tuning: ae::MovementTuning,
    // The body's frame down direction, resolved by the environment.
    gravity_dir: ae::Vec2,
    feel: FeelTuning,
    difficulty_multiplier: f32,
    // God mode's undying power: the hit is accepted and does nothing
    // (`BodyHitResolution::Protected`). The blast zone still takes the body.
    undying: bool,
    // The controlled body's held locomotion (local frame) for DI (CM2).
    di_input_local: ae::Vec2,
    _anim: &mut BodyAnimFacts,
    combat: &mut BodyCombat,
    motion_model: &mut ae::MotionModel,
    // The published maneuver facts (ADR 0024): dodge-roll i-frames gate at
    // consume time from the semantic projection, not the policy's timer.
    facts: &ae::BodyMotionFacts,
    // Does another authority own where this body is (`PoseOwnedExternally`)?
    // Then a knockback stages its launch and writes no velocity.
    pose_held: bool,
    // The use of the move this body is playing, for the reaction to interrupt.
    playing_move: Option<u32>,
) -> bool {
    let Some(damage) = damage_events.first().cloned() else {
        return false;
    };
    let impact_pos = damage
        .knockback
        .as_ref()
        .map(|k| k.impact_pos)
        .unwrap_or_else(|| damage.volume.center());
    // THE shared mechanics: shield block (the body's RESOLVED guard —
    // `resolve_shield` is ability-gated and dash-blocked, invariant I3),
    // difficulty-scaled damage, death flag, hit-flash + i-frame arming.
    // Difficulty is player POLICY: easy halves incoming damage, hard doubles
    // it, plus the fine-grained gameplay multiplier and assist factor.
    // read BEFORE the guard borrows the velocity mutably: both live on
    // `BodyKinematics`, and `pos`/`facing` are `Copy`.
    let facing_now = clusters.kinematics.facing;
    let pos_now = clusters.kinematics.pos;
    let size_now = clusters.kinematics.size();
    // The mercy window is against the NEXT attack. A drill or a flurry is one
    // attack with several pulses its author wrote, so its own window does not
    // hold off the rest of it (the actor road's rule, `actor_hit.rs`).
    let strike_use = damage.strike_use();
    if strike_use == Some(combat.damage_invuln_use) {
        combat.damage_invuln_timer = 0.0;
    }
    let resolution = if damage.mode == ambition_combat::HitMode::Capture {
        resolve_capture_damage(player_health.as_deref_mut(), damage.damage, player_mortality(undying))
    } else {
        resolve_body_hit(
            damage.knockback.as_ref().map_or(Default::default(), |hit| hit.reaction),
            combat,
            player_health.as_deref_mut(),
            armor,
            wallet_shield,
            GuardUnderFire::offered_to(
                damage.knockback.as_ref(),
                clusters.shield,
                tuning.shield,
                &mut clusters.kinematics.vel,
                size_now,
            ),
            facing_now,
            pos_now,
            damage.guard_position(impact_pos, gravity_dir),
            gravity_dir,
            damage.damage,
            difficulty_multiplier,
            player_mortality(undying),
            BodyHitFeel {
                hit_flash: 0.20,
                // SCALED BY THE MATCH'S RULE. This road's own window is Mario-style
                // mercy invincibility, which is right for the game that authored it
                // and wrong for a fighter — a platform fighter declares `0.0` and
                // leaves repeat protection to the strike's own per-target dedup.
                damage_invuln_time: feel.knockback_invulnerability_time * feel.hit_repeat_window_scale,
                block_hit_flash: 0.0,
                block_invuln_floor: 0.12,
                armor_hitstop_time: 0.070,
                block_hitlag_s: block_hitlag(&feel, damage.damage, damage.properties.hitlag_scale, heavy_attacker),
            },
            // The player's knockback i-frames are 0.75s — the longest window in the
            // game, armed by the very launch that throws them off the stage.
            facts.evading(),
            matches!(damage.source, ambition_combat::HitSource::LeftTheWorld),
        )
    };
    // Worn armor and the wallet absorb a whole attack, so the window they open
    // stands against the rest of its pulses too.
    match resolution {
        BodyHitResolution::Damaged { damage, .. } if damage > 0 => {
            combat.damage_invuln_use = strike_use.unwrap_or(0);
        }
        BodyHitResolution::Armored | BodyHitResolution::WalletShielded { .. } => {
            combat.damage_invuln_use = 0;
        }
        _ => {}
    }
    let reception = death_writers.receptions.record(player_entity, &damage, resolution);
    for ignored in damage_events.iter().skip(1) {
        death_writers.receptions.record(player_entity, ignored, BodyHitResolution::Ignored);
    }
    // THE KO, announced. (S4) Two things count as one for a body whose death
    // a ruleset owns: the meter emptying its pool, and the world throwing it out.
    // An `Unbounded` fighter only ever reaches the second — its pool is full at
    // the moment it is knocked off the stage — so a signal derived from health
    // alone would never fire for exactly the bodies stocks exist for.
    if ruleset_owns_death {
        let knocked_out = match resolution {
            BodyHitResolution::Damaged { died, .. } => {
                died || matches!(damage.source, ambition_combat::HitSource::LeftTheWorld)
            }
            // An i-framed or already-refused hit is not a KO. `LeftTheWorld` is
            // passed as unstoppable above, so a ring-out cannot land here.
            _ => false,
        };
        if knocked_out {
            death_writers
                .knockouts
                .write(ambition_combat::stocks::BodyKnockedOut {
                    body: player_entity,
                    cause: damage.source.clone(),
                });
        }
    }
    // Read before the reaction runs, from the facts it will read (ACT1).
    let interrupted_move = playing_move.filter(|_| {
        ambition_combat::hit_reaction::reaction_interrupts(
            damage.knockback.as_ref(),
            damage.properties,
            damage.status,
            combat,
            damage.damage,
            clusters.ground.on_ground,
        )
    });
    let mut reaction_taken = reception::HitReaction::None;
    let relocated = match resolution {
        BodyHitResolution::Ignored | BodyHitResolution::Protected => false,
        BodyHitResolution::Blocked => {
            // The guard is this body's (G1).
            sfx.in_space(vfx.sfx_space()).write_for_body(
                victim_source,
                SfxMessage::Play {
                    id: ambition_sfx::ids::WORLD_ROCK_HIT,
                    emitter: (clusters.kinematics.pos).into(),
                },
            );
            banner_requests.write(GameplayBannerRequested::in_room(vfx.room(), "blocked", 1.0));
            // ⭐ AND THE SIMULATION IS TOLD, not just the player. A move's own
            // `OnHit` cancel used to confirm on a blocked strike because the only
            // channel it could read meant OVERLAP; the block is decided HERE.
            // `finalize` below publishes the block.
            false
        }
        // A3: a worn armor row (mushroom-analog) absorbed the hit. No HP change,
        // no respawn/teleport (so no Class-B remap), just the spent powerup and
        // the brief i-frames the resolver already armed.
        BodyHitResolution::Armored => {
            // The armor was WORN by this body, so losing it is its cue (G1).
            sfx.in_space(vfx.sfx_space()).write_for_body(
                victim_source,
                SfxMessage::Play {
                    id: ambition_sfx::ids::PLAYER_DAMAGE,
                    emitter: (impact_pos).into(),
                },
            );
            banner_requests.write(GameplayBannerRequested::in_room(vfx.room(), "POWERUP LOST", 1.4));
            false
        }
        BodyHitResolution::WalletShielded { spent } => {
            wallet_shield_spent.write(WalletShieldSpent {
                victim: player_entity,
                amount: spent,
                pos: clusters.kinematics.pos,
            });
            // The shield prevents HP loss and death, not the ordinary physical
            // reaction. This preserves hazard reset and knockback feel without
            // making positive currency a no-recoil invincibility exploit.
            match damage.mode {
                ambition_combat::HitMode::Capture => false,
                ambition_combat::HitMode::SafeRespawn => {
                    reaction_taken = reception::HitReaction::Reset;
                    safe_respawn_player(
                        sfx,
                        victim_source,
                        vfx,
                        clusters,
                        clock_resets,
                        safety,
                        combat,
                        tuning,
                        feel,
                        impact_pos,
                        motion_model,
                    );
                    true
                }
                ambition_combat::HitMode::Knockback => {
                    let reaction = apply_player_knockback(
                        sfx,
                        motion_model,
                        vfx,
                        debris,
                        clusters,
                        combat,
                        gravity_dir,
                        feel,
                        &damage,
                        di_input_local,
                        attacker_source,
                        victim_source,
                        heavy_attacker,
                        strike_weight,
                        pose_held,
                    );
                    reaction_taken = reception::HitReaction::Earned { hitlag_seconds: reaction.hitlag, interrupted_move };
                    publish_reaction(death_writers, player_entity, reaction.outcome);
                    false
                }
            }
        }
        BodyHitResolution::Damaged { died: true, .. } => {
            // ONE DEATH ARM (ADR 0033). The second was an undo racing everything that wanted to
            // react — and it was unreachable for a match, which is how seat 0 came to be unable to
            // lose.
            //
            // Both arms want the same thing, and the ruleset arm was already
            // it: the body DIES OUT LOUD and stays where it is. Health stays at
            // zero for whoever owns the consequence to see. Where the body goes
            // next, what it costs, and who scores it are all authored — a level
            // reset, a stock, a bubble — and none of that is the sound of
            // losing.
            //
            // `ruleset_owns_death` no longer selects an arm. It is still read to
            // decide whether the world's OTHER consequences apply (the enemy
            // death economy), which is the question it actually answers.
            sfx.in_space(vfx.sfx_space()).write_for_body(
                victim_source,
                SfxMessage::Death {
                    pos: clusters.kinematics.pos,
                },
            );
            // Attribution for the death fact: the killing hit's source category
            // plus its attacker entity when the source carries one.
            death_writers.died.write(ActorDiedMessage {
                victim: player_entity,
                pos: impact_pos,
                cause: ambition_combat::death_rules::DeathCause {
                    source: damage.source.clone(),
                    attacker: damage.attacker,
                },
            });
            // ⭐ CR1: AN ACCEPTED LETHAL STRIKE IS STILL A HIT. The move that
            // landed it connected; the body dies instead of reacting, so the
            // reaction it earned is none: zero hitlag, and no launch invented.
            // The reaction stays `None`, so `finalize` connects with zero hitlag.
            // The caller's `bool` is "did this reaction relocate the body". It
            // never does now — nothing here moves anything.
            false
        }
        BodyHitResolution::Damaged { died: false, .. } => match damage.mode {
            ambition_combat::HitMode::Capture => false,
            ambition_combat::HitMode::SafeRespawn => {
                reaction_taken = reception::HitReaction::Reset;
                // CM8: a safe-respawn is a "reset" reaction, not a hurt, so it
                // keeps its own Reset cue — but the striking attack's sound
                // (e.g. the spike) still plays, since the body did touch it.
                if let Some(id) = damage.strike_sfx {
                    // The ATTACK's sound, so the attacker's source — the same
                    // split `emit_hit_feedback` makes (A13).
                    sfx.in_space(vfx.sfx_space()).write_for_body(
                        attacker_source,
                        SfxMessage::Play {
                            id,
                            emitter: (impact_pos).into(),
                        },
                    );
                }
                safe_respawn_player(
                    sfx,
                    victim_source,
                    vfx,
                    clusters,
                    clock_resets,
                    safety,
                    combat,
                    tuning,
                    feel,
                    impact_pos,
                    motion_model,
                );
                true
            }
            ambition_combat::HitMode::Knockback => {
                let reaction = apply_player_knockback(
                    sfx,
                    motion_model,
                    vfx,
                    debris,
                    clusters,
                    combat,
                    gravity_dir,
                    feel,
                    &damage,
                    di_input_local,
                    attacker_source,
                    victim_source,
                    heavy_attacker,
                    strike_weight,
                    pose_held,
                );
                reaction_taken = reception::HitReaction::Earned { hitlag_seconds: reaction.hitlag, interrupted_move };
                publish_reaction(death_writers, player_entity, reaction.outcome);
                false
            }
        },
    };
    death_writers.receptions.finalize(reception, reaction_taken);
    relocated
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn safe_respawn_player(
    sfx: &mut SfxWriter,
    // G1: the reset chime is this body's, for the same reason its death is.
    victim_source: Option<&ambition_sfx::PresentationSourceId>,
    // Bound to the live room of the body that respawns.
    vfx: &mut VfxForRoom<'_, '_>,
    clusters: &mut ae::BodyClustersMut<'_>,
    clock_resets: Option<&mut MessageWriter<ClockResetRequest>>,
    safety: &PlayerSafetyState,
    combat: &mut BodyCombat,
    tuning: ae::MovementTuning,
    feel: FeelTuning,
    from: ae::Vec2,
    motion_model: &mut ae::MotionModel,
) {
    let to = safety.last_safe_pos;
    ambition_characters::actor::restart_body(
        motion_model,
        clusters,
        combat,
        to,
        // ⛔⛤ **`Keep`, BECAUSE THIS FUNCTION HAS NO SOURCE FOR A DIRECTION —
        // REVIEW 2026-09-21.** A hazard respawn returns the body to
        // `last_safe_pos`, somewhere it already stood; falling in a pit is not
        // an event that turns anybody around. This said `Toward(1.0)` for one
        // commit, which moved `reset_body_clusters`' old hardcoded `facing =
        // 1.0` up a level rather than removing it: the constant was still
        // invented, just by a different function. `PlayerSafetyState` records
        // a position and no orientation, so `Keep` is the only answer here
        // that is not made up — and widening that state (and its rollback
        // schema) to carry one is not worth doing until a checkpoint is shown
        // to need an authored facing.
        ae::ResetFacing::Keep,
        tuning.air_jumps,
    );
    combat.grant_protection(feel.hazard_respawn_invulnerability_time);
    combat.hit_flash = feel.reset_flash_time;
    if let Some(clock_resets) = clock_resets {
        clock_resets.write(ClockResetRequest::sim_clock(
            ClockRequester::Engine,
            "safe_respawn",
        ));
    }
    sfx.in_space(vfx.sfx_space()).write_for_body(victim_source, SfxMessage::Reset { pos: to });
    vfx.write(VfxMessage::ResetEffects { from, to });
}

/// THE frame-agnostic knockback velocity for ANY struck body (§A2 step 6):
/// side away from the hit's source (falling back to the stored event dir, then
/// away from facing), launched with a rise against the body's gravity.
///
/// `FeelScale` magnitudes preserve the standard per-source feel vector used by contact damage,
/// hazards, and projectiles. `LaunchSpeed` magnitudes preserve the absolute engine-unit speed
/// authored by melee move volumes. THE frame-agnostic knockback velocity for ANY struck body (§A2
/// step 6). The math is the floor's (`ae::hit_response::knockback_velocity` — FB6b, so the shadow
/// rollout predicts with the same formula); this wrapper owns only the boss/enemy feel selection,
/// which is a fact about THIS game's tuning rows and not about knockback. TEST-ONLY, and that is
/// the finding. The 07-30 handoff flagged this and `knockback_reaction_scale` as two `dead_code`
/// warnings that might be orphans of the saturating-meter problem (S4). Scoped to `test` rather
/// than deleted, because a test asserting the wrapper's feel selection is asserting something the
/// kernel's own tests do not.
#[cfg(test)]
// ⛔ TEST-ONLY, AND THE CARVE IS WHAT MADE THAT VISIBLE. Inside the monolith
// `pub(crate)` spanned 95k lines, so a helper with no production caller looked
// like one with a caller somewhere. Here the crate is small enough that the
// compiler can say it: nothing but this crate's own arms calls it.
#[cfg(test)]
pub(crate) fn resolved_body_knockback_velocity(
    victim_pos: ae::Vec2,
    victim_facing: f32,
    gravity_dir: ae::Vec2,
    boss_hit: bool,
    knockback: Option<&ambition_combat::HitKnockback>,
    di_input_local: ae::Vec2,
    feel: FeelTuning,
) -> ae::Vec2 {
    ae::hit_response::knockback_velocity(
        victim_pos,
        victim_facing,
        gravity_dir,
        knockback,
        di_input_local,
        false,
        &hit_response_tuning(&feel, boss_hit),
    )
}

/// See [`ae::hit_response::reaction_scale`] — kept under its historical local
/// name for this module's tests. Test-only for the same reason as
/// [`resolved_body_knockback_velocity`] above.
#[cfg(test)]
fn knockback_reaction_scale(knockback: Option<&ambition_combat::HitKnockback>) -> f32 {
    ae::hit_response::reaction_scale(
        knockback,
        &hit_response_tuning(
            &ambition_combat::feel::FeelTuning::default(),
            false,
        ),
    )
}

// The function was body-generic -- its only non-primitive path was `combat::HitKnockback` -- and
// being `pub(crate)` was the sole reason the capture systems could not leave this crate. What stays
// here is the PLAYER half: `apply_player_hit_events`, `publish_kernel_reset_death` and
// `void_pending_player_hits_at_lifecycle_ boundaries` all take
// `PlayerSafetyState`/`PlayerBodyFrameOutput`, which are the avatar's, not combat's.
// ⛔ `pub`, NOT `pub(crate)`, AND THE PUBLIC API ALREADY SAID SO.
// `BodyReactionApplied` is a `pub` message with a `pub reaction: BodyReaction`
// field, so a downstream crate could always READ the value and could not NAME
// its type -- the monolith's own `causal` tests died on
// `error[E0603]: struct BodyReaction is private` trying to. It is `pub` in
// `ambition_combat::hit_reaction`; this re-export was the only thing narrowing
// it, and narrowing a type that a public field hands out is a leak rather than
// an encapsulation. Found by the exhaustive plan 2026-09-03.
#[cfg(test)]
pub(crate) use ambition_combat::hit_reaction::hit_response_tuning;
#[cfg(feature = "causal")]
pub use ambition_combat::hit_reaction::BodyReaction;
pub(crate) use ambition_combat::hit_reaction::VictimStance;
pub(crate) use ambition_combat::hit_reaction::{apply_body_hit_reaction, HitReactionResult};

/// Announce a player-side launch, if anybody is listening.
///
/// A free function rather than repeated at both call sites, because the two
/// knockback arms are already near-identical and a third near-identical block
/// is how they drift.
///
/// it exists in BOTH feature configurations — a no-op without `causal` —
/// so the call sites carry no `cfg` and the returned reaction is never an
/// unused binding. Gating the function instead meant two conditional blocks at
/// the call sites and a warning in the build that has no inspector, which is
/// exactly the kind of noise that gets a warning ignored.
#[cfg(feature = "causal")]
fn publish_reaction(
    writers: &mut BodyDeathWriters<'_, '_>,
    body: bevy::prelude::Entity,
    reaction: BodyReaction,
) {
    if let Some(reactions) = writers.reactions.as_mut() {
        reactions.write(BodyReactionApplied { body, reaction });
    }
}

#[cfg(not(feature = "causal"))]
fn publish_reaction(
    _writers: &mut BodyDeathWriters<'_, '_>,
    _body: bevy::prelude::Entity,
    _reaction: ambition_combat::hit_reaction::BodyReactionOutcome,
) {
}

pub(crate) fn apply_player_knockback(
    sfx: &mut SfxWriter,
    // The body's movement policy, for the hang a hit takes. Threaded rather
    // than resolved here: the two `HitMode::Knockback` arms above used to call
    // `knock_off_ledge` themselves, which is the duplication D203 names.
    motion_model: &mut ambition_platformer2d_core::movement::MotionModel,
    // Bound to the live room of the struck body.
    vfx: &mut VfxForRoom<'_, '_>,
    debris: &mut MessageWriter<DebrisBurstMessage>,
    clusters: &mut ae::BodyClustersMut<'_>,
    combat: &mut BodyCombat,
    // The body's frame down direction, resolved by the environment.
    gravity_dir: ae::Vec2,
    feel: FeelTuning,
    damage: &FeatureHitEvent,
    // The controlled body's held locomotion (local frame) for DI (CM2).
    di_input_local: ae::Vec2,
    // A13: the two banks this hit's sound could belong to. The attacker's if the
    // strike authored a cue, the struck body's otherwise.
    attacker_source: Option<&ambition_sfx::PresentationSourceId>,
    victim_source: Option<&ambition_sfx::PresentationSourceId>,
    // Does this hit come off a HEAVY attacker? Asked of the attacker entity
    // by the system that holds the queries, not pattern-matched out of the cause
    // vocabulary here — see the twin on `apply_actor_hit`.
    heavy_attacker: bool,
    // The room's line between light and heavy hits (its game's rule).
    strike_weight: Option<ambition_combat::strike_weight::StrikeWeightRules>,
    // See `handle_player_damage_events`.
    pose_held: bool,
) -> HitReactionResult {
    let boss_hit = heavy_attacker;
    let knockback = damage.knockback.as_ref();
    let impact_pos = knockback
        .map(|k| k.impact_pos)
        .unwrap_or_else(|| damage.volume.center());
    let pos = clusters.kinematics.pos;
    let facing = clusters.kinematics.facing;
    let reaction = apply_body_hit_reaction(
        &mut clusters.kinematics.vel,
        &mut clusters.flight,
        combat,
        pos,
        facing,
        gravity_dir,
        boss_hit,
        knockback,
        damage.damage, damage.properties, damage.status,
        di_input_local,
        VictimStance {
            grounded: clusters.ground.on_ground,
            crouching: clusters.body_mode.body_mode == ae::BodyMode::Crouching,
            pose_held,
            material: clusters.kinematics.material,
        },
        // The refresh used to be a separate call right here, and being the
        // CALLER's is exactly how the actor and throw roads came to be without
        // it (D203). ⛔ it was also a refresh of ALL THREE air resources, which
        // was this road's own overreach: the double jump and the traversal dash
        // do NOT come back from an ordinary hit.
        Some(&mut clusters.dodge),
        // …and the helpless EPISODE the hit ends. Not a resource: the spent
        // recovery charge comes back with it (a flinch lifts freefall and
        // returns what freefall was punishing); the double jump does not.
        Some(&mut clusters.jump),
        // The hang, taken by the same rule. It used to be two calls in the two
        // `HitMode::Knockback` arms above this one.
        Some((motion_model, &mut clusters.ledge)),
        feel,
    );
    if !knockback.is_some_and(|hit| hit.is_windbox()) {
        ambition_combat::util::emit_hit_feedback(
            sfx,
            vfx,
            debris,
            ambition_vfx::HurtFeedback::PLAYER,
            damage.strike_sfx,
            damage.damage,
            strike_weight,
            impact_pos,
            knockback.and_then(|knockback| knockback.launch_dir.map(|dir| dir.world())),
            attacker_source,
            victim_source,
        );
    }
    reaction
}

/// Resolve this tick's victim-side `HitEvent`s and remember the last safe-spawn
/// position.
///
/// Reads victim-side hit events and filters to victim-side sources (hazard /
/// enemy / boss); attacker-side hits (player slash, player projectile, pogo) are
/// consumed by `apply_feature_hit_events` separately. Routes the first event
/// through `handle_player_damage_events` — which can knock back, hitstun,
/// hazard-respawn, or fully kill the player — and writes resulting sfx / vfx /
/// died messages directly to their `MessageWriter`s. Then runs
/// `remember_safe_player_position` to update `safety.last_safe_pos` when the
/// player wasn't damaged this frame, isn't blinking, isn't in hitstun, and isn't
/// mid-room-transition.
#[allow(clippy::too_many_arguments)]
/// The controlled body's INCOMING damage policy: exactly what
/// [`resolve_body_hit`]'s contract states — difficulty × assist.
///
/// Deliberately NOT `player_damage_multiplier`: that setting is the OUTGOING
/// scale ("the firer's outgoing-damage scaling",
/// `ambition_projectiles::kind::ProjectileKind::spec`), and folding it in here
/// turned the power slider into a self-punishment knob — raising your damage
/// also raised the damage you took.
/// The damage scaling deterministic simulation is allowed to read.
///
/// ⛔⛤ **IT EXISTS BECAUSE THREE SIMULATION SYSTEMS READ `UserSettings` DIRECTLY**
/// — `apply_player_hit_events` here, `charge_projectile_input`, and
/// `apply_feature_hit_events`. `UserSettings` is PERSISTED, APP-LOCAL and
/// MENU-MUTABLE: under the rollback host a resimulation of a confirmed frame
/// re-read whatever the difficulty slider says NOW, so the damage a historical
/// frame dealt was not a function of that frame. The architecture review of
/// 2026-09-13 names this its priority 1.
///
/// ⚠ **THE SCALARS ARE MATCH-WIDE, AND THAT IS TODAY'S BEHAVIOUR RATHER THAN A
/// RULING.** All three readers applied one machine-wide value to "the player",
/// so a single pair of scalars reproduces the shipped game exactly. Whether
/// difficulty / assist / damage are a MATCH rule or PARTICIPANT-SPECIFIC
/// accessibility policy is Jon's product call, which the review says
/// architecture cannot answer from the type — **this resource is the seam that
/// ruling lands on**, and it changes the shape here rather than three call
/// sites in three crates.
#[derive(bevy::ecs::resource::Resource, Clone, Copy, Debug, PartialEq)]
pub struct PlayerDamagePolicy {
    /// Scales damage the player TAKES: difficulty × assist.
    pub incoming: f32,
    /// Scales damage the player DEALS: the outgoing power slider.
    pub outgoing: f32,
}

impl PlayerDamagePolicy {
    /// What `event` deals once its attacker's own scales apply: a driven
    /// body's melee is scaled by the outgoing power, and any driven body's
    /// hit by the developer powers. Projectiles are scaled when they are
    /// fired, so only melee takes the power here. Every road that applies a
    /// hit (bodies, breakables) reads this one rule.
    pub fn dealt_by(
        self,
        event: &ambition_combat::events::HitEvent,
        driven: bool,
        powers: ambition_platformer2d_core::DeveloperPowers,
    ) -> i32 {
        if !driven {
            return event.damage;
        }
        let damage = if matches!(event.source, ambition_combat::events::HitSource::Melee) {
            // A real hit keeps at least one; an authored zero (a windbox)
            // stays a push, as the hitbox's staling keeps it (CR1).
            ambition_combat::hitbox::scale_authored_damage(event.damage, self.outgoing)
        } else {
            event.damage
        };
        powers.outgoing_damage(damage)
    }
}

impl Default for PlayerDamagePolicy {
    /// ⭐ UNSCALED, which is the same answer every one of the three readers gave
    /// when `UserSettings` was absent — so a composition that installs no
    /// projection behaves exactly as it did before.
    fn default() -> Self {
        Self {
            incoming: 1.0,
            outgoing: 1.0,
        }
    }
}

/// The policy the settings ask for. The simulation does not read it.
///
/// A settings change is a mechanical edit (`Q120`): the System overlay can
/// change difficulty, assist and power during a live timeline, and a
/// resimulated frame must read the policy its timeline had. So the settings
/// write this mirror and propose; [`publish_player_damage_policy`] copies it
/// into [`PlayerDamagePolicy`] only when the timeline's owner admits the edit.
/// A local timeline is stopped and rebased on the new policy; a foreign one
/// refuses, and the proposal waits.
#[derive(bevy::ecs::resource::Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct ProposedPlayerDamagePolicy(pub PlayerDamagePolicy);

/// The marker type that owns the damage-policy domain. Identity is the type.
pub struct PlayerDamagePolicyDomain;

/// This domain's key in `PendingMechanicalEdits`, declared beside the value.
pub fn player_damage_policy_domain() -> ae::MechanicalDomain {
    ae::MechanicalDomain::of::<PlayerDamagePolicyDomain>("player_damage_policy")
}

/// The policy that `settings` state. No settings is the unscaled policy.
pub fn player_damage_policy_from(
    settings: Option<&ambition_persistence::settings::UserSettings>,
) -> PlayerDamagePolicy {
    settings.map_or_else(PlayerDamagePolicy::default, |settings| PlayerDamagePolicy {
        incoming: incoming_player_damage_multiplier(&settings.gameplay),
        outgoing: settings.gameplay.player_damage_multiplier,
    })
}

/// Propose the policy the settings state, when it differs from the last
/// proposal. Runs in `MechanicalEditSet::Propose`, outside the simulation.
pub fn propose_player_damage_policy(
    settings: Option<Res<ambition_persistence::settings::UserSettings>>,
    mut proposed: ResMut<ProposedPlayerDamagePolicy>,
    mut pending: ResMut<ae::PendingMechanicalEdits>,
) {
    let next = player_damage_policy_from(settings.as_deref());
    if proposed.0 != next {
        proposed.0 = next;
        pending.propose(player_damage_policy_domain());
    }
}

/// Copy an admitted proposal into the policy the simulation reads. This is the
/// only writer of [`PlayerDamagePolicy`].
///
/// No change guard here: the guard is on the proposal, so a refused edit that
/// waits for several frames is published when the timeline admits it.
pub fn publish_player_damage_policy(
    proposed: Res<ProposedPlayerDamagePolicy>,
    admission: Option<Res<ae::MechanicalEditAdmission>>,
    mut pending: ResMut<ae::PendingMechanicalEdits>,
    mut policy: ResMut<PlayerDamagePolicy>,
) {
    if !pending.is_pending(player_damage_policy_domain()) {
        return;
    }
    // Absent means publish, as the resource's default says: a composition with
    // no rollback host has no history that an edit could contradict.
    if matches!(admission.as_deref(), Some(ae::MechanicalEditAdmission::Refuse)) {
        return;
    }
    bevy::prelude::DetectChangesMut::set_if_neq(&mut policy, proposed.0);
    pending.take(player_damage_policy_domain());
}

pub fn incoming_player_damage_multiplier(
    gameplay: &ambition_persistence::settings::GameplaySettings,
) -> f32 {
    let assist_factor = match gameplay.assist {
        ambition_persistence::settings::AssistMode::Off => 1.0,
        ambition_persistence::settings::AssistMode::On => 0.5,
    };
    gameplay.difficulty.damage_taken_multiplier() * assist_factor
}

// ⛔ `publish_kernel_reset_death` MOVED TO `avatar::body_integration`, 2026-08-26.
// It read `PlayerBodyFrameOutput` — the avatar's own per-frame output — and
// reported "the local player's attempt ended", which is that module's concern.
// It was the last monolith-owned type this module named.

/// Stage resolved hits for controlled bodies in the rollback FIFO.
/// Recipient identity determines routing, independently of the hit cause.
/// This runs at the end of Combat; the FIFO crosses the frame boundary.
pub fn stage_player_victim_hit_events(
    mut hit_events: ae::replay_messages::ReplayMessageReader<FeatureHitEvent>,
    mut pending: ResMut<ambition_combat::events::PendingPlayerHitEvents>,
    controlled_bodies: Query<
        (),
        bevy::prelude::With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
    >,
    // ⭐ THE STABLE IDENTITIES, RESOLVED HERE BECAUSE HERE IS WHERE THE WORLD IS.
    // The queue's registered checksum is a bare `fn(&T) -> u64` and cannot look
    // an `Entity` up; carrying the ids on the staged row is the only way the
    // desync oracle can see WHO a cross-frame hit connects. See
    // `StagedPlayerHit`.
    identities: Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
) {
    for event in hit_events.read() {
        let mine = match event.target {
            HitTarget::Body(victim) => controlled_bodies.contains(victim),
            HitTarget::OrbMatch | HitTarget::UnresolvedFeatures | HitTarget::Feature(_) => false,
        };
        if mine {
            pending.0.push(ambition_combat::events::StagedPlayerHit {
                attacker_id: event
                    .attacker
                    .and_then(|attacker| identities.get(attacker).ok())
                    .cloned(),
                victim_id: match event.target {
                    HitTarget::Body(victim) => identities.get(victim).ok().cloned(),
                    _ => None,
                },
                event: event.clone(),
                reaction_replaced: false,
            });
        }
    }
}

/// Void the staged victim-hit FIFO when this frame crossed a room-lifecycle
/// boundary, so a hit staged by the OLD population can never land on the
/// player in the NEW one.
///
/// Two messages cover every boundary: [`RoomReplayAdmitted`] is the
/// same-room reset (player reset input, room replay), and
/// [`ambition_platformer2d_world::rooms::RoomLoaded`] is the staging fact fired whenever a room's
/// contents finish (re)spawning — transitions, session resets, and snapshot
/// restores. Runs after `ResetProcessing` (the last boundary processor in the
/// frame), before the next frame's drain.
///
/// Only the hits of the rooms that begin again: a strike's ledger already
/// holds its victim, so a hit dropped in another live room never comes again.
/// A victim whose room is not known counts as in each of them.
pub fn void_pending_player_hits_at_lifecycle_boundaries(
    mut attempt: ambition_combat::events::FreshAttempt,
    mut pending: ResMut<ambition_combat::events::PendingPlayerHitEvents>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
) {
    let fresh = attempt.fresh_rooms();
    if fresh.is_empty() || pending.0.is_empty() {
        return;
    }
    pending.0.retain(|staged| {
        let HitTarget::Body(victim) = staged.event.target else { return false };
        let definition = specs.as_ref().and_then(|specs| specs.definition_of(victim)).map(|definition| definition.id());
        !fresh.include(rooms.of(victim), definition)
    });
}

/// A gust gives way to a strike of the same tick. The player road resolves one
/// event a tick, and a windbox arms no window: a gust that came first made
/// every strike behind it do nothing, for as long as the body stood in it.
fn strikes_before_gusts(events: &mut [FeatureHitEvent]) {
    events.sort_by_key(|event| event.knockback.as_ref().is_some_and(|hit| hit.is_windbox()));
}

/// The room retractor: the hits staged for `room`'s victims leave the queue.
/// The queue holds one tick's hits, staged after the tick the room was saved
/// at, so every one of that room's is from the timeline the rewind discards.
/// A victim with no room stamp is in the room only when it is the sole live
/// room.
pub fn retract_room_pending_player_hits(
    world: &mut bevy::prelude::World,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    _saved_at: u64,
) {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
    let sole = {
        let mut roots = world.query_filtered::<&LiveRoomInstance, bevy::prelude::With<RoomInstanceRoot>>();
        let live: Vec<LiveRoomInstance> = roots.iter(world).copied().collect();
        live == [room]
    };
    let Some(pending) = world.get_resource::<ambition_combat::events::PendingPlayerHitEvents>() else {
        return;
    };
    let in_room: Vec<bool> = pending
        .0
        .iter()
        .map(|staged| match staged.event.target {
            HitTarget::Body(victim) => match world.get::<InRoomInstance>(victim) {
                Some(stamp) => stamp.0 == room,
                None => sole,
            },
            _ => false,
        })
        .collect();
    if !in_room.contains(&true) {
        return;
    }
    let mut pending = world.resource_mut::<ambition_combat::events::PendingPlayerHitEvents>();
    let mut flags = in_room.into_iter();
    pending.0.retain(|_| !flags.next().unwrap_or(false));
}

/// The set `apply_player_hit_events` runs in.
///
/// four GAME call sites order against this function by name — one in
/// `ambition_demo_mary_o`, three in `ambition_demo_sanic`, all reaching through
/// the facade for an engine leaf (`actors::body::damage_apply::…`).
/// That path is itself the tell: a consumer that has to spell four module levels
/// to place its own system is depending on engine internals, which is what the
/// facade exists to prevent.
///
/// ONE member, for the same reason as
/// `ambition_platformer2d_shared_tangle::schedule::FeatureWorldOverlaySet` (which
/// lived in the actor crate when this was written, and moved down on
/// 2026-09-03): the system beside it in the
/// tuple (`publish_kernel_reset_death`) is deliberately NOT gated on
/// `gameplay_allowed` while this one is, so a set spanning both would hand
/// consumers an ordering against a system with different run conditions. One
/// member keeps the swap exactly equivalent.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlayerHitResolutionSet;

pub fn apply_player_hit_events(
    (mut class_b, mut debris_writer, mut wallet_shield_spent, body_sources, heavy_attackers, rooms, replay, powers, attacker_gear): (
        Option<ResMut<ambition_platformer2d_shared_tangle::class_b::ClassBRemapLog>>,
        MessageWriter<DebrisBurstMessage>,
        MessageWriter<WalletShieldSpent>,
        // A13: whose cues each body emits. Bundled here for the same reason the
        // writers are — this system is at Bevy's param ceiling.
        Query<&ambition_sfx::BodyPresentationSource>,
        // Which bodies hit HEAVY. Filter-only, so it reads no components and
        // conflicts with nothing; bundled for the same ceiling reason.
        Query<(), bevy::prelude::With<ambition_combat::components::HitsHeavy>>,
        // The live room of each damaged body.
        ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
        // A room replay resolves only its own room's victims.
        Option<Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
        // God mode's powers (undying).
        Option<Res<ae::DeveloperPowers>>,
        // What an attacker's worn rows make of the hits it deals (SM12). Not
        // a player: the player query holds the players' worn rows mutably.
        Query<&WornEquipment, bevy::prelude::Without<ambition_platformer2d_shared_tangle::markers::PlayerEntity>>,
    ),
    active_tuning: Res<ae::ActiveMovementTuning>,
    feel_tuning: Res<FeelTuning>,
    // ⛔ THE PROJECTED POLICY, not `Res<UserSettings>` — see `PlayerDamagePolicy`.
    // This system runs in the simulation schedule.
    damage_policy: Res<PlayerDamagePolicy>,
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    // ⛔⛤ `Res`, NOT `ResMut`, SINCE 2026-09-18, AND THE MUTABLE BORROW WAS
    // FEEDING A PARAMETER NOBODY READ. This damage system's only use of the
    // room cooldown is the `remaining > 0.0` test below; the `ResMut` existed
    // to hand `&mut` to `handle_player_damage_events`, whose signature spelled
    // it `_sim_state`. ⇒ Two costs for nothing: an exclusive borrow that
    // serialises this system against every real writer of the cooldown, and a
    // writer census that read damage as one of SEVEN authorities over a single
    // `f32` countdown it never touches.
    //
    // ⚠ AND IT CANNOT CHANGE SIMULATED ORDER, which is the question a relaxed
    // resource conflict has to answer in a rollback game. A conflict is not an
    // EDGE: Bevy's topological order comes from explicit dependencies, and
    // removing a conflict only permits concurrency. This system is registered
    // into `sim`, which under the rollback host is `GgrsSchedule` — and that
    // schedule is built with a `SingleThreadedExecutor`
    // (`rollback_ggrs/src/lib.rs`), so there is no concurrency to permit. Two
    // systems here with no edge between them were already unordered; this makes
    // that visible rather than true.
    sim_state: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<RoomTransitionCooldown>,
    mut clock_resets: MessageWriter<ClockResetRequest>,
    mut banner_requests: MessageWriter<GameplayBannerRequested>,
    // The rollback-registered FIFO `stage_player_victim_hit_events` filled at
    // the END of the previous frame's Combat phase — NOT a `MessageReader`:
    // this system runs before Combat, so the victim stream is consumed one
    // frame after it is produced, and cross-frame combat truth must be
    // snapshot state (see `PendingPlayerHitEvents`).
    mut pending_hits: ResMut<ambition_combat::events::PendingPlayerHitEvents>,
    mut death_writers: BodyDeathWriters,
    mut sfx_writer: SfxWriter,
    mut vfx_writer: VfxWriter,
    // The struck body's rules supply reaction and feel.
    room_rules: ambition_combat::rules::CombatTuningOf,
    drivers: Query<&ambition_characters::control::DrivingParticipant>,
    mut player_q: Query<
        (
            Entity,
            ae::BodyClusterQueryData,
            Option<&mut BodyHealth>,
            // A3: the player's worn equipment (mushroom/flower). `Option` so a
            // player wearing nothing still resolves — the common case.
            Option<&mut WornEquipment>,
            // Optional generic wallet-backed armor. The marker determines
            // whether a positive wallet balance is defensive currency.
            Option<&mut BodyWallet>,
            Option<&BodyWalletShield>,
            &mut BodyAnimFacts,
            &mut BodyCombat,
            &mut PlayerSafetyState,
            // Does a RULESET own this body's death? A match fighter's zero
            // health is the match's business; the exploration respawn would
            // teleport and full-heal it before any rules layer could look.
            bevy::prelude::Has<ambition_combat::components::RulesetOwnsDeath>,
            // The controlled body's held input, for directional influence (CM2).
            // `Option` so a headless player with no brain still resolves (→ ZERO,
            // no DI). Inert unless `feel.di_max_angle` is authored nonzero.
            Option<&ambition_characters::control::ActorControl>,
            // The victim's per-tick resolved frame (shield side + knockback
            // launch are frame-relative facts of the VICTIM's body).
            &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame,
            // The body's movement policy: a death/safe respawn is a discrete
            // TRANSIT and must reconcile model-private attachment.
            &mut ambition_platformer2d_core::movement::MotionModel,
            // The published maneuver projection (dodge i-frames, blink grace),
            // and whether another authority owns where the body is (a saddle):
            // nested, so the tuple stays inside Bevy's width.
            // …and the move it is playing, whose use a reaction can interrupt (ACT1).
            (
                &ae::BodyMotionFacts,
                bevy::prelude::Has<ae::PoseOwnedExternally>,
                Option<&ambition_combat::moveset::MovePlayback>,
                // A scene's floor (`AllowDamage` with a minimum): a fight the
                // story means the player to lose ends in its scene (SM13).
                Option<&ambition_combat::components::SceneDamageFloor>,
            ),
        ),
        (
            bevy::prelude::With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
            bevy::prelude::Without<ambition_combat::death_rules::OutOfPlay>,
        ),
    >,
) {
    let difficulty_multiplier = damage_policy.incoming;
    let undying = powers.is_some_and(|powers| powers.undying);
    let tuning = active_tuning.0;
    let base_feel = *feel_tuning;
    // Lookup does not set processing order; the body query does.
    let mut resolved = std::collections::HashMap::<Entity, Vec<FeatureHitEvent>>::new();
    // The bodies whose resolved hit (the first) a hit-grab's hold replaced.
    let mut held_instead = std::collections::HashSet::<Entity>::new();
    // During a room replay the other rooms' victims are disabled, so this
    // tick cannot resolve their hits: they wait for the live tick after the
    // replay, the one they were staged for.
    let staged: Vec<_> = pending_hits.0.drain(..).collect();
    for staged in staged {
        if let HitTarget::Body(target) = staged.event.target {
            if replay.is_some() && !player_q.contains(target) {
                pending_hits.0.push(staged);
                continue;
            }
            let hits = resolved.entry(target).or_default();
            if hits.is_empty() && staged.reaction_replaced {
                held_instead.insert(target);
            }
            hits.push(staged.event);
        }
    }

    for (
        player_entity,
        mut cluster_item,
        player_health,
        worn,
        wallet,
        wallet_shield,
        mut anim,
        mut combat,
        mut safety,
        ruleset_owns_death,
        control,
        resolved_frame,
        mut motion_model,
        (facts, pose_held, playing, scene_floor),
    ) in &mut player_q
    {
        // The walls of this player's own live room (OW1 cut 7p). This read the
        // sole live room, so while two rooms were live no player took damage
        // and no safe point was remembered. `room` is the bare authored room,
        // for the death path that must NOT see moving platforms or overlay
        // solids; `safe_world` is the composed one.
        let player_room = rooms
            .of(player_entity)
            .map(ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance);
        let Some(room_collision) = collision.room(player_room.as_ref()) else {
            continue;
        };
        let room = room_collision.base();
        let Some(safe_world) = room_collision.solids() else {
            continue;
        };
        // The rules of this player's own live room.
        let combat_rules = room_rules.of(player_entity).unwrap_or_default();
        let mut feel = base_feel;
        combat_rules.fold_into_feel(&mut feel);
        let mut target_events = resolved.remove(&player_entity).unwrap_or_default();
        strikes_before_gusts(&mut target_events);
        // An attacker's worn damage factor (an aura form's strength, SM12).
        for event in &mut target_events {
            let worn = event.attacker.and_then(|attacker| attacker_gear.get(attacker).ok());
            event.damage = ambition_characters::equipment::scaled_damage(
                event.damage,
                ambition_characters::equipment::damage_scale(worn, ambition_characters::equipment::body_param::DAMAGE_DEALT),
            );
        }
        // A scene's floor: no hit takes the player below it (SM13),
        // after every factor that can raise the hit.
        // The difficulty multiplies the hit later (`resolve_body_hit`), so the
        // cap is the most raw damage that the multiplier keeps within it.
        if let (Some(floor), Some(health)) = (scene_floor, player_health.as_deref()) {
            let room_left = (health.current() - floor.0).max(0);
            let raw_cap = ((room_left as f32) / difficulty_multiplier.max(0.01)).floor() as i32;
            for event in &mut target_events {
                event.damage = event.damage.min(raw_cap);
            }
        }
        let damaged_this_frame = !target_events.is_empty();
        // The victim's held locomotion (local frame) drives DI (CM2).
        let di_input_local = control
            .map(|c| c.0.locomotion.vec())
            .unwrap_or(ae::Vec2::ZERO);

        let mut clusters = cluster_item.as_clusters_mut();
        // The victim's per-tick resolved frame direction (shield side +
        // knockback launch are frame-relative) — the same value its own
        // movement integrated under this tick.
        let victim_gravity_dir = resolved_frame.down();
        // A13: resolved BEFORE the writers are borrowed. The attacker is whoever
        // the first pending event names; the victim is this body.
        let attacker_source = target_events
            .first()
            .and_then(|event| event.attacker)
            .and_then(|attacker| body_sources.get(attacker).ok())
            .map(|source| source.id().clone());
        let victim_source = body_sources
            .get(player_entity)
            .ok()
            .map(|source| source.id().clone());
        // Resolved here for the same reason `attacker_source` is: the attacker is
        // an ENTITY the event names, and this is where the queries are.
        let heavy_attacker = target_events
            .first()
            .and_then(|event| event.attacker)
            .is_some_and(|attacker| heavy_attackers.contains(attacker));
        let remapped = handle_player_damage_events(
            player_entity,
            ruleset_owns_death,
            attacker_source.as_ref(),
            victim_source.as_ref(),
            heavy_attacker,
            combat_rules.strike_weight,
            room,
            &mut sfx_writer,
            &mut vfx_writer.for_room(player_room.map(|stamp| stamp.0)),
            &mut debris_writer,
            &mut death_writers,
            &mut clusters,
            // Only while this is the one live room.
            rooms.sole().is_some().then_some(&mut clock_resets),
            &mut safety,
            &mut banner_requests,
            player_health.map(|h| h.into_inner()),
            worn.map(|w| w.into_inner()),
            wallet
                .map(|wallet| wallet.into_inner())
                .zip(wallet_shield)
                .map(|(wallet, shield)| WalletArmor::new(wallet, shield)),
            &mut wallet_shield_spent,
            &target_events,
            tuning,
            victim_gravity_dir,
            feel,
            difficulty_multiplier,
            undying,
            di_input_local,
            &mut anim,
            &mut combat,
            &mut motion_model,
            facts,
            pose_held,
            playing.map(|playback| playback.instance),
        );
        // The hit-grab that struck this body took hold of it the tick the hit
        // was staged, so the hold, not the hit, decides where it goes (AC3).
        if held_instead.contains(&player_entity) {
            ambition_combat::capture::systems::hold_replaces_reaction(&mut *clusters.flight, &mut combat);
        }
        // Class-B transit authority (`docs/concepts/movement-collision.md`). Death and the
        // hazard safe-respawn both teleport the victim; recorded here because
        // this is where the entity id lives.
        if remapped {
            if let Some(log) = class_b.as_mut() {
                log.record(
                    player_entity,
                    ambition_platformer2d_shared_tangle::class_b::ClassBRemap::DeathOrReset,
                );
            }
        }

        let ctx = SafePositionContext {
            damaged_this_frame,
            in_hitstun: combat.is_in_hitstun(),
            feature_requested_reset: false,
            blink_grace_active: facts.blink_grace,
            room_transitioning: drivers.get(player_entity).ok()
                .is_some_and(|driver| sim_state.holds(driver.0.0 as usize)),
        };
        remember_safe_player_position(&mut safety, &clusters, &safe_world, ctx);
    }
}

#[cfg(test)]
mod tests;

/// Install the staged-hit FIFO's LIFECYCLE GUARD.
///
/// ⭐ ONE SYSTEM, and its gating rule is the reason it belongs here rather than in a
/// composition: a room boundary voids staged hits from the OUTGOING population, and this
/// is deliberately NOT gated on `gameplay_allowed` — boundaries happen precisely WHILE
/// gameplay is suspended, so a gate that looks like every other gate would disable the
/// guard exactly when it is needed.
///
/// ⚠ SEPARATE FROM THE STAGING SYSTEM ITSELF, which the composition still installs and
/// must: `stage_player_victim_hit_events` orders `.before(ambition_mount::MountRiderLinkEnforced)`
/// and this crate does not depend on `ambition_mount`, so only a composition that
/// depends on both can write that edge. ⇒ Half of this domain's registration is
/// carveable and half is genuinely the composition's; splitting on that line is the
/// point rather than an accident of what was easy.
pub fn install_staged_hit_lifecycle_guard(
    app: &mut bevy::prelude::App,
    schedule: impl bevy::ecs::schedule::ScheduleLabel,
) {
    // A rewound room drops the hits staged for its victims: they are the
    // speculative timeline's, and the replay stages its own.
    ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
        app,
        "resource.pending_player_hit_events",
        retract_room_pending_player_hits,
    );
    use ambition_platformer2d_shared_tangle::schedule::{
        GameplaySimulationRoot, Platformer2dSimulationPhase,
    };
    use bevy::prelude::IntoScheduleConfigs as _;

    app.add_systems(
        schedule,
        void_pending_player_hits_at_lifecycle_boundaries
            .in_set(GameplaySimulationRoot)
            .after(Platformer2dSimulationPhase::ResetProcessing)
            .before(Platformer2dSimulationPhase::FeatureViewSync),
    );
    // A checkpoint restore's replay, at its publication.
    app.add_systems(
        ambition_combat::events::RestoreConsequences,
        void_pending_player_hits_at_lifecycle_boundaries
            .in_set(ambition_combat::events::RestoreConsequenceSet::Gameplay),
    );
}

pub mod healing;
pub mod wallet_shield;
mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct DamageDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for DamageDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
}
