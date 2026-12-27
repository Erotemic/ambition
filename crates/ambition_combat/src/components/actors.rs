//! Actor combat components: identity/disposition/target,
//! aggression, health, attack/combat state, cooldowns, and boss phase state.

use super::super::*;
use ambition_characters::actor::control::{BlockReason, IntentOutcome};

/// Who an actor is: its stable id and display name.
///
/// The ONE runtime owner of both. It is materialized with the body's cluster
/// (`ActorClusterSeed::into_components`, or a boss's spawn) and nothing writes
/// it afterwards, so there is no second copy for a per-tick pass to reconcile.
/// `FeatureId` remains the canonical entity lookup key.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct ActorIdentity {
    pub id: String,
    pub name: String,
}

impl ActorIdentity {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Marks a body whose death consequences are owned by a ruleset.
///
/// Damage still reaches zero health, but exploration respawn and enemy death
/// economy are suppressed so the owning ruleset can resolve the death.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RulesetOwnsDeath;

/// Marks a body that is actively participating in combat.
///
/// Rulesets attach and remove this at combat-entry/exit boundaries. It is
/// independent of [`ActorDisposition`], which describes AI/social hostility.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActiveCombatant;

/// Per-body lives/stocks remaining in a ruleset-owned death model.
///
/// Stocks are asymmetric per fighter and compose with unbounded damage plus
/// [`RulesetOwnsDeath`]; reaching zero eliminates the fighter.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct FighterStocks {
    /// Stocks left. `0` means ELIMINATED — out of the match, not respawning.
    pub remaining: u32,
    /// What it started with, kept so a HUD can draw "2 of 3" rather than
    /// inferring a maximum it was never told.
    pub started_with: u32,
    /// Seconds a fighter that spent a stock stays out of play before it is
    /// placed again. `0` places it on the knockout tick. The match states it
    /// with its stock count, so the fighter carries it and no global does.
    /// The same seconds [`DeathRules::interlude`](crate::death_rules::DeathRules::interlude)
    /// counts, against `WorldTime`.
    pub respawn_after: f32,
    /// The damage a respawned fighter comes back on: its seat's handicap,
    /// stated by the match with the stock count for the same reason as
    /// [`Self::respawn_after`]. `0` comes back fresh.
    pub respawn_damage: i32,
}

impl FighterStocks {
    pub fn new(stocks: u32) -> Self {
        Self {
            remaining: stocks,
            started_with: stocks,
            respawn_after: 0.0,
            respawn_damage: 0,
        }
    }

    pub fn returning_on(self, damage: i32) -> Self {
        Self {
            respawn_damage: damage,
            ..self
        }
    }

    pub fn returning_after(self, seconds: f32) -> Self {
        Self {
            respawn_after: seconds,
            ..self
        }
    }

    /// Spend one stock and return whether the fighter is now eliminated.
    /// Saturation makes duplicate reports harmless.
    pub fn spend(&mut self) -> bool {
        self.remaining = self.remaining.saturating_sub(1);
        self.is_eliminated()
    }

    pub fn is_eliminated(self) -> bool {
        self.remaining == 0
    }
}

/// High-level actor disposition. Peaceful actors talk/patrol; hostile actors
/// chase/attack. Hostility is data now, not an enum arm callers must discover
/// by inspecting an actor-type tag.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorDisposition {
    Peaceful,
    Hostile,
}

impl ActorDisposition {
    /// Whether this body refuses a conversation: it is fighting, and not on
    /// the talker's side. A body rallied to a fight beside the player keeps its
    /// own `RetaliatesWhenHit` mode (the actor kernel's rally), so it still
    /// talks; a provoked or born-hostile body (`AggressionMode::Hostile`) does
    /// not.
    pub fn refuses_talk(self, aggression: Option<&ActorAggression>) -> bool {
        self.is_hostile()
            && !aggression.is_some_and(|aggression| {
                matches!(aggression.mode, AggressionMode::RetaliatesWhenHit { .. })
            })
    }

    pub fn is_hostile(self) -> bool {
        matches!(self, Self::Hostile)
    }

    pub fn is_peaceful(self) -> bool {
        matches!(self, Self::Peaceful)
    }
}

/// Combat participation independent of AI/social disposition.
///
/// Active combatants remain damageable regardless of hostility; otherwise
/// hostile actors use the full damage path and bystanders use provocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombatStanding {
    /// A ruleset put this body in a fight and owns its death. Damageable
    /// whatever its brain is doing.
    Combatant,
    /// Socially hostile: it chases and attacks, and it takes the full damage
    /// path.
    Hostile,
    /// Peaceful, and struck past its patience with nothing to answer with (a
    /// farm animal, a walking machine). It stays peaceful, and a hit hurts it.
    Harmed,
    /// A bystander. A strike is counted and does not hurt it. Past its
    /// threshold it turns hostile, or is [`Self::Harmed`] when it has no
    /// policy to fight with.
    Bystander,
}

impl CombatStanding {
    /// Derive standing from social disposition, the [`ActiveCombatant`] marker
    /// and the strikes the body has taken.
    pub fn of(disposition: ActorDisposition, active_combatant: bool, aggression: Option<&ActorAggression>) -> Self {
        if active_combatant {
            Self::Combatant
        } else if disposition.is_hostile() {
            Self::Hostile
        } else if aggression.is_some_and(|aggression| {
            matches!(aggression.mode, AggressionMode::RetaliatesWhenHit { .. }) && aggression.provoked()
        }) {
            Self::Harmed
        } else {
            Self::Bystander
        }
    }

    /// Whether this body fights: a harmed one does not.
    pub fn fights(self) -> bool {
        matches!(self, Self::Combatant | Self::Hostile)
    }

    /// Whether this body is in a fight — so it keeps its attack state, holds its
    /// place on the anti-clump board, and does not stand down for want of an AI
    /// target it was never going to have.
    pub fn is_combatant(self) -> bool {
        matches!(self, Self::Combatant)
    }

    pub fn takes_damage(self) -> bool {
        !matches!(self, Self::Bystander)
    }
}

/// Explicit sprite render-quad size for an actor whose collision box was derived
/// from published sprite `body_metrics` (so `kin.size` is the visible-body
/// hitbox, not a scaled placeholder). The renderer draws the sprite at THIS
/// size instead of re-deriving `collision * collision_scale`, which would
/// double-scale once the collision already equals the body.
///
/// A SHARED actor component (not on `NpcConfig`/`ActorConfig`) precisely so it
/// survives a peaceful→hostile flip: when an NPC turns hostile the NPC-only
/// cluster is swapped for the enemy cluster, but this component stays attached,
/// so the actor keeps rendering at its authored size instead of ballooning.
/// Absent  the actor uses the legacy `collision_scale` render path.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ActorRenderSize(pub ae::Vec2);

/// Where to draw an actor's sprite quad RELATIVE to its body centre.
///
/// The companion to [`ActorRenderSize`]: that one says how big the quad is,
/// this one says where it goes. Both exist because a sheet frame is not its
/// character — the art sits somewhere inside the frame, usually off-centre, and
/// a quad centred on the body draws the character wherever the padding happens
/// to put it. Non-zero  shift the quad so the ART lands on the collision box.
///
/// Absent (the overwhelming majority)  the quad is centred on the body, which
/// is right for every sheet whose art is already frame-centred. Written by
/// `character_sprites::posed_body`, whose whole job is deriving this and
/// `ActorRenderSize` from the same authored rectangle so they cannot disagree.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ActorSpriteOffset(pub ae::Vec2);

/// The body's GROSS coarse-hurtbox footprint — the full-size box the published
/// `CenteredAabb` covers, distinct from `kin.size` (the collision box the
/// movement seam sweeps against walls) and from [`ActorRenderSize`] (the sprite
/// draw quad). Present  the shared body integrator publishes `CenteredAabb`
/// from THIS size; absent  it publishes from `kin.size` (the ordinary actor,
/// whose collision box IS its footprint).
///
/// This is the envelope split: a giant boss has
/// a composite render/whole-creature envelope much larger than its collision
/// box, and that envelope — not the collision box — is the coarse hurtbox a
/// duelist's swing must overlap. Making the divergence an explicit component
/// (instead of a bespoke boss integrate arm publishing a render-sized box) is
/// what lets the boss body flow through the SAME `integrate_actor_body` every
/// actor uses. Only bosses carry it today; the fine per-part hurtboxes still
/// come from `damageable_volumes`, not this coarse box.
/// The dimensions use canonical body axes before physical scale and rotation.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct BodyEnvelope(pub ae::Vec2);

/// Optional dialogue/interaction payload for a *talkable* actor.
///
/// Lifted off `NpcConfig` so "can be talked to" is a SHARED actor capability,
/// not an NPC-type trait: a peaceful NPC today, a parley-able enemy or ally
/// tomorrow, all carry the same component. Presence = "this actor can be talked
/// to"; the interact / proximity-highlight / dialogue-bubble systems key off the
/// component instead of an actor-type tag.
///
/// Reach is geometric: an interact press reaches this actor when the acting
/// body's box overlaps the actor's `CenteredAabb`
/// (`interact_ecs_actors_and_switches`). A peaceful patroller stops and faces
/// the player through its patrol brain's own `aggro_radius`
/// (`PatrolCfg::NPC_DEFAULT`); this component carries no range of its own.
#[derive(Component, Clone, Debug)]
pub struct ActorInteraction {
    pub interactable: ambition_interaction::Interactable,
}

impl ActorInteraction {
    /// Whether its author gave this body a conversation by name.
    pub fn has_a_conversation(&self) -> bool {
        matches!(&self.interactable.kind, ambition_interaction::InteractionKind::Npc { dialogue_id: Some(_), .. })
    }
}

/// Per-actor current targeting read-model.
///
/// `select_actor_targets` derives `entity` each tick from the targeting policy. `pos` is
/// retained as rollback state so a no-candidate frame can preserve the previous aim.
/// The `Entity` handle is therefore a transient query handle rather than durable identity;
/// consumers must tolerate it becoming invalid after despawn/restore.
#[derive(Component, Clone, Copy, Debug)]
pub struct ActorTarget {
    pub entity: Option<Entity>,
    pub pos: ae::Vec2,
}

impl Default for ActorTarget {
    fn default() -> Self {
        Self {
            entity: None,
            pos: ae::Vec2::ZERO,
        }
    }
}

/// Relationship/hostility state for actor-like entities.
///
/// This is deliberately separate from `ActorFaction`: faction says what the
/// actor is authored as, while aggression says who the actor is currently
/// willing to fight. The first slice supports the current player-retaliation
/// game; future faction/allied-NPC behavior can add more targets without
/// rewriting the brain/action pipeline.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorAggression {
    pub mode: AggressionMode,
    pub target: Option<Entity>,
    /// Accumulated provocation count. Lives here (next to the
    /// `RetaliatesWhenHit { strike_threshold }` mode it feeds) rather than on a
    /// per-family status component, so the provoke accumulator survives the
    /// NPC→one-actor cluster merge and the in-place hostile flip.
    pub strikes: i32,
    /// Per-actor grudge: whom this actor has decided to oppose beyond its
    /// `FactionRelations` baseline (see [`Grudge`]). Targeting treats whoever it
    /// names as a foe just like a relational faction-foe, so a provoked NPC
    /// chases its attacker without mutating its `ActorFaction` identity. `None` =
    /// no grudge; the actor fights purely along faction lines. Grudges only form
    /// against real attackers — with friendly-fire off, `can_damage` blocks
    /// ally-on-ally hits, so no spurious `DamagedBy` stimulus (and no grudge)
    /// ever forms.
    pub grudge: Option<Grudge>,
}

/// Whom one actor opposes personally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grudge {
    /// One body: the attacker that provoked it, or an authored feud.
    Body(Entity),
    /// Every body standing for a faction. A provocation read back from the save
    /// is this: the body that struck the blow is gone, and the room is built
    /// before any player body exists to name.
    Faction(ActorFaction),
}

impl Grudge {
    /// Does this grudge name `entity`, whose EFFECTIVE faction is `faction`?
    pub fn names(self, entity: Entity, faction: ActorFaction) -> bool {
        match self {
            Self::Body(body) => body == entity,
            Self::Faction(opposed) => opposed == faction,
        }
    }

    /// The one body this grudge names, if it names one.
    pub fn body(self) -> Option<Entity> {
        match self {
            Self::Body(body) => Some(body),
            Self::Faction(_) => None,
        }
    }
}

impl ActorAggression {
    pub fn passive() -> Self {
        Self {
            mode: AggressionMode::Passive,
            target: None,
            strikes: 0,
            grudge: None,
        }
    }

    pub fn retaliates_when_hit(strike_threshold: u8) -> Self {
        Self {
            mode: AggressionMode::RetaliatesWhenHit { strike_threshold },
            target: None,
            strikes: 0,
            grudge: None,
        }
    }

    /// Actively hostile: targets the nearest body of any faction it opposes
    /// (`FactionRelations`) PLUS any entity it holds a grudge against. Whom that
    /// turns out to be — the player (a born Enemy whose faction opposes Player),
    /// a faction-foe in a duel (Enemy vs Boss, the observing player spared because
    /// relations don't make it a foe), or a specific attacker (a provoked NPC's
    /// grudge) — is decided by relations + faction + grudge, never named here.
    pub fn hostile() -> Self {
        Self {
            mode: AggressionMode::Hostile,
            target: None,
            strikes: 0,
            grudge: None,
        }
    }

    pub fn is_aggressive(self) -> bool {
        matches!(self.mode, AggressionMode::Hostile)
    }

    /// Has this actor been provoked past its own threshold?
    ///
    /// ⛔⛔ THE ONE AUTHORITY, and it exists because there were two. The
    /// per-body `strike_threshold` in [`AggressionMode::RetaliatesWhenHit`] is
    /// what canonical aggression resolution asks, but the damage road asked a
    /// GLOBAL DEFAULT constant instead — `NPC_HOSTILE_STRIKE_THRESHOLD` — when
    /// deciding to write the persistent hostile flag, play the hostile bark and
    /// raise the banner.
    ///
    /// ⚠ AND THE TWO AGREED BY COINCIDENCE, which is why nothing caught it:
    /// ordinary NPC spawn policy sets `strike_threshold` FROM that same constant,
    /// so both sides computed 3 and matched. Author a body with a threshold of 5
    /// and the third hit turns it hostile in the save file and in the speech
    /// bubble while the mechanics say it is still peaceful; author 1 and the
    /// mechanics turn hostile two hits before anything tells the player.
    ///
    /// ⇒ The constant remains correct as the DEFAULT SPAWN VALUE. It stopped
    /// being the answer the moment it was copied into a per-body field.
    pub fn provoked(self) -> bool {
        match self.mode {
            AggressionMode::RetaliatesWhenHit { strike_threshold } => {
                self.strikes >= i32::from(strike_threshold)
            }
            AggressionMode::Hostile => true,
            AggressionMode::Passive => false,
        }
    }

    /// Target selection can set the disposition to hostile. A resident
    /// must keep its peaceful disposition until provocation installs its
    /// combat policy. A rally keeps the retaliation mode and sets a grudge.
    pub fn target_policy(self) -> AggressionTarget {
        match self.mode {
            AggressionMode::Passive => AggressionTarget::None,
            AggressionMode::RetaliatesWhenHit { .. } if self.grudge.is_none() => AggressionTarget::None,
            AggressionMode::RetaliatesWhenHit { .. } | AggressionMode::Hostile => AggressionTarget::Foe,
        }
    }
}

impl Default for ActorAggression {
    fn default() -> Self {
        Self::passive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AggressionMode {
    /// Never fights — no combat target, ignores being hit.
    Passive,
    /// Peaceful until struck past `strike_threshold`, then provoked into `Hostile`
    /// with a grudge against the attacker (see [`ActorAggression::grudge`]).
    RetaliatesWhenHit { strike_threshold: u8 },
    /// Actively hostile — one relational policy. Targets the nearest body of any
    /// faction it opposes (`FactionRelations`) plus its grudge entity. There is no
    /// player-named mode: a born Enemy hunts the player because its faction opposes
    /// Player; a duel fighter hunts its faction-foe; a provoked NPC hunts its
    /// grudge — all the same mode, the difference is in relations/faction/grudge.
    Hostile,
}

/// Resolved targeting policy for one frame, produced by
/// [`ActorAggression::target_policy`] and consumed by
/// [`select_actor_targets`](crate::targeting::select_actor_targets).
/// Keeps target selection aggression-driven instead of branching on
/// [`ActorFaction`]. New relationship policies (target a specific
/// entity, nearest hostile faction member, ...) extend this enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AggressionTarget {
    /// No combat target this frame — passive actor. The selector points
    /// the actor at itself so downstream facing math reads a zero
    /// direction (keep current facing) instead of snapping toward the
    /// world origin.
    None,
    /// Track the nearest alive FOE: any faction this actor opposes
    /// (`FactionRelations`) OR its grudge entity. The player is a relational
    /// candidate like any other faction — never an unconditional special case.
    Foe,
}

/// The melee swing a body is performing NOW, as a read-only view.
///
/// ⛔ NOT STORED. It is derived on demand from the body's live
/// [`MovePlayback`](crate::moveset::MovePlayback) by
/// [`melee_swing_of`](crate::moveset::melee_swing_of). It used to be
/// `BodyMelee::swing`, a copy the moveset projected every tick and the rollback
/// codec also restored, and two damage sites wrote hit keys into the copy that
/// the next projection threw away. The move owns every one of these facts;
/// this only reshapes them for the anim picker, the HUD, the gizmos and the
/// brain snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct MeleeSwing {
    /// The swing's timing and read-model direction. Every geometry and impulse
    /// field is inert: the real strike is the move's own hitbox.
    pub spec: crate::AttackSpec,
    /// Seconds since the swing began (the move's `t`).
    pub elapsed: f32,
    /// `prefix:id` keys of every target this swing has struck (the move's
    /// `hit_targets`).
    pub hit_targets: Vec<String>,
}

impl MeleeSwing {
    pub fn new(spec: crate::AttackSpec) -> Self {
        Self {
            spec,
            elapsed: 0.0,
            hit_targets: Vec::new(),
        }
    }

    pub fn phase(&self) -> Option<crate::AttackPhase> {
        self.spec.phase_at(self.elapsed)
    }

    pub fn done(&self) -> bool {
        self.phase().is_none()
    }

    pub fn progress(&self) -> f32 {
        (self.elapsed / self.spec.total_seconds().max(0.001)).clamp(0.0, 1.0)
    }

    pub fn is_winding_up(&self) -> bool {
        matches!(self.phase(), Some(crate::AttackPhase::Startup))
    }

    pub fn is_active(&self) -> bool {
        matches!(self.phase(), Some(crate::AttackPhase::Active))
    }

    /// Seconds of windup (startup) remaining, for the AI telegraph snapshot.
    pub fn windup_remaining(&self) -> f32 {
        if self.is_winding_up() {
            (self.spec.startup_seconds - self.elapsed).max(0.0)
        } else {
            0.0
        }
    }

    /// Seconds of active (hitbox) window remaining, for the AI snapshot.
    pub fn active_remaining(&self) -> f32 {
        if self.is_active() {
            (self.spec.startup_seconds + self.spec.active_seconds - self.elapsed).max(0.0)
        } else {
            0.0
        }
    }

    /// Seconds of recovery remaining: how long a swing that missed leaves its
    /// owner open. Frame data a player who knows the move knows.
    pub fn recovery_remaining(&self) -> f32 {
        if matches!(self.phase(), Some(crate::AttackPhase::Recovery)) {
            (self.spec.total_seconds() - self.elapsed).max(0.0)
        } else {
            0.0
        }
    }
}

/// The body's melee pacing floor — the one melee fact the body itself holds.
///
/// `cooldown` is the floor a brain reads to time its next swing. A melee swing
/// a brain starts arms it from that brain's authored
/// `BrainProfile::attack_cooldown_s`; a participant-driven swing never does.
/// The swing in flight is not stored here: see [`MeleeSwing`]. The ranged
/// fire-rate floor is not melee state: it is [`RangedRefire`].
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct BodyMelee {
    /// Recovery/AI pacing floor before another swing may begin (s).
    pub cooldown: f32,
}

impl BodyMelee {
    pub fn on_cooldown(&self) -> bool {
        self.cooldown > 0.0
    }

    /// Advance the cooldown floor by `dt`.
    pub fn tick(&mut self, dt: f32) {
        self.cooldown = (self.cooldown - dt.max(0.0)).max(0.0);
    }
}

/// The body's ranged fire-rate floor (invariant I3).
///
/// Not the brain's cadence: a controller may attempt `fire` every tick; the
/// body accepts a shot only when the floor is spent and re-arms it on each
/// accepted shot, so a spam controller and a human produce the same weapon
/// rate. Rollback state (`actor.ranged_refire`).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
#[require(BodyWeaponReadiness)]
pub struct RangedRefire {
    /// Seconds until the next shot may leave the weapon.
    pub remaining: f32,
    /// The length of the floor when it was last armed (s).
    ///
    /// ⭐ THE FLOOR KEEPS ITS OWN LENGTH because more than one spec can arm
    /// it: a held item fires with the item's spec, not the body's authored
    /// action. A progress read from the body's action used the wrong
    /// duration for that shot.
    pub armed: f32,
}

impl RangedRefire {
    /// May a shot leave the weapon now?
    pub fn ready(&self) -> bool {
        self.remaining <= 0.0
    }

    /// A committed shot spends the weapon for `refire_seconds`.
    pub fn arm(&mut self, refire_seconds: f32) {
        let refire_seconds = refire_seconds.max(0.0);
        if refire_seconds > self.remaining {
            self.remaining = refire_seconds;
            self.armed = refire_seconds;
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.remaining = (self.remaining - dt.max(0.0)).max(0.0);
    }

    /// An ATTEMPTED shot: accepted only when the weapon is ready, which
    /// re-arms it. Identical for an AI spam controller, a tactical brain and
    /// a human.
    pub fn try_fire(&mut self, refire_seconds: f32) -> IntentOutcome {
        if !self.ready() {
            return IntentOutcome::Blocked(BlockReason::Cooldown);
        }
        self.remaining = refire_seconds.max(0.0);
        self.armed = self.remaining;
        IntentOutcome::Accepted
    }
}

/// Can this body's weapon fire now, and if not, why (`Q33`)?
///
/// A read model, not an authority: the fire-rate floor ([`RangedRefire`]) and
/// the live-shot limit (`RangedActionSpec::max_live`) decide, and this says
/// what they decide. It is derived again each tick, so it is not rollback
/// state. Presentation chooses how to show it (a dim button, a recharge bar,
/// a cue); the engine does not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WeaponReadiness {
    /// A press fires a shot.
    Ready,
    /// The fire-rate floor is not spent. `progress` goes from 0 (the shot
    /// left) to 1 (ready). It is `None` when the floor has no armed length
    /// (`RangedRefire::armed`), because then no duration says how far the
    /// floor has come.
    Recharging { progress: Option<f32> },
    /// The weapon has as many shots in flight as it may have.
    NoRoom,
    /// The weapon's resource meter cannot pay for a shot.
    NoAmmunition,
}

impl WeaponReadiness {
    /// The readiness of the weapon whose floor is `refire` and whose
    /// authored action is `spec`, with `live` of its shots in flight.
    ///
    /// The floor is asked first, because it is the one with a progress. The
    /// progress is measured against the length the floor was armed with,
    /// not against `spec`: the shot that armed it can have had another spec.
    pub fn of(
        refire: &RangedRefire,
        spec: Option<&ambition_characters::brain::RangedActionSpec>,
        live: usize,
    ) -> Self {
        if !refire.ready() {
            let progress = (refire.armed > 0.0)
                .then(|| (1.0 - refire.remaining / refire.armed).clamp(0.0, 1.0));
            return Self::Recharging { progress };
        }
        if spec.is_some_and(|spec| !spec.has_room_for_a_shot(live)) {
            return Self::NoRoom;
        }
        Self::Ready
    }

    /// The readiness of a meter-and-cooldown weapon (the player's fireball,
    /// [`ambition_projectiles::ProjectileSpawner`]) for a shot of `kind`.
    ///
    /// The questions are asked in the order `ProjectileSpawner::try_spawn`
    /// asks them, so the answer is the reason a press is refused.
    pub fn of_spawner(
        spawner: &ambition_projectiles::ProjectileSpawner,
        kind: ambition_projectiles::ProjectileKind,
    ) -> Self {
        if spawner.cooldown_remaining > 0.0 {
            let progress = (spawner.cooldown_armed > 0.0).then(|| {
                (1.0 - spawner.cooldown_remaining / spawner.cooldown_armed).clamp(0.0, 1.0)
            });
            return Self::Recharging { progress };
        }
        if !spawner.meter.can_pay(kind.cost()) {
            return Self::NoAmmunition;
        }
        Self::Ready
    }

    pub fn ready(self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// The body's weapon readiness this tick (`Q33`). Derived each tick from
/// [`RangedRefire`], the body's `ActionSet` (for the live-shot limit) and its
/// shots in flight; not
/// rollback state.
///
/// A body with a fire-rate floor always carries one (`RangedRefire` requires
/// it), so a reader never needs a second answer for a body not yet derived.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct BodyWeaponReadiness(pub WeaponReadiness);

impl Default for BodyWeaponReadiness {
    fn default() -> Self {
        Self(WeaponReadiness::Ready)
    }
}

/// A controller's attempt to fire that the body refused (`Q33`), on the
/// action road or the fireball road.
///
/// The body made no shot, so it also started no shot pose, sound or effect.
/// Presentation may show the refusal (a click, a flash on the meter) or
/// ignore it. A committed move is never refused here: it was asked where the
/// move was accepted.
#[derive(bevy::prelude::Message, Clone, Copy, Debug, PartialEq)]
pub struct RangedFireRefused {
    pub actor: bevy::prelude::Entity,
    /// Why: the readiness of the weapon at the refusal.
    pub readiness: WeaponReadiness,
}

/// ECS-visible boss combat phase.
///
/// Synced from `BossFeature::boss.alive` each frame by `update_ecs_bosses`:
/// - `Active`   — the boss entity exists and is still alive.
/// - `Defeated` — the boss entity exists but health reached zero.
///
/// A boss entity is only ever spawned when an authored `BossSpawn` exists
/// in the active room, so there is no separate "dormant" reading: the
/// absence of a `BossPhase` component is itself the dormant signal.
/// (Engine-side cinematic phasing — Intro / Phase 2 etc. — lives in the
/// seldom_state `ae::state_machines::BossPhase` machine on the boss
/// runtime; this read-model intentionally does not duplicate it.)
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossPhase {
    Active,
    Defeated,
}

impl BossPhase {
    pub fn from_alive(alive: bool) -> Self {
        if alive {
            Self::Active
        } else {
            Self::Defeated
        }
    }

    pub fn is_active(self) -> bool {
        matches!(self, Self::Active)
    }

    pub fn is_defeated(self) -> bool {
        matches!(self, Self::Defeated)
    }
}

/// The death of a body as the player sees it.
///
/// `BodyHealth` reaches zero on the tick of the kill, so combat, rewards and
/// progression see the death at once. The body is still drawn while its death
/// row plays, and after that for as long as its [`Corpse`] says. Every body
/// that can die carries one; a boss is not a special case.
///
/// [`Corpse`]: ambition_characters::actor::Corpse
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct DeathBeat {
    /// Seconds the body's death row plays: the chosen death style's row, or
    /// the plain `death` row of its sheet (read at spawn).
    pub row_s: f32,
    /// Seconds the plain `death` row plays, read at spawn.
    pub plain_row_s: f32,
    /// The death style this death plays, as an index into the body's
    /// [`CombatCapabilities::death_styles`](crate::CombatCapabilities). `None`:
    /// the plain death.
    pub style: Option<u8>,
    /// The death has been chosen: by the kill that knew the hit, or on the
    /// tick the beat starts when no kill chose it. Cleared when the body lives.
    pub chosen: bool,
    /// Seconds since the body died. `None` while it lives, and for a body that
    /// was never alive since it was built (a cleared boss built dead is not
    /// seen to die again).
    pub since_s: Option<f32>,
    /// The body was alive at some tick since it was built.
    pub lived: bool,
    /// What the body leaves after the row. Resolved on the tick it dies.
    pub corpse: ambition_characters::actor::Corpse,
    /// The row leads into what the body becomes (its blast, its two halves),
    /// due at the row's end. Set by the death that runs the world's death
    /// consequences, and cleared when the finale runs or the body lives again.
    pub finale_due: bool,
    /// What the ground does with the body, decided when it has lain long
    /// enough. Read only for a body that digs out
    /// ([`CombatCapabilities::digs_out`](crate::CombatCapabilities)).
    pub grave: Grave,
    /// The body has dug itself out since it was built. A death after that
    /// leaves no spoils.
    pub risen: bool,
}

/// What the ground does with a dead body that can dig itself out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grave {
    #[default]
    Undecided,
    /// It lies where it fell for good: it left the ground, or an encounter
    /// counts it dead.
    Refused,
    Takes,
}

/// Where a body that digs itself out is in its death. The fraction is how much
/// of the row has played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GravePhase {
    Lying,
    Sinking(f32),
    Under,
    Climbing(f32),
    /// It stands: it is alive from this tick.
    Up,
}

impl DeathBeat {
    /// The beat of a body whose sheet draws no death row: long enough to see
    /// that it fell.
    pub const NO_ROW_S: f32 = 0.6;
    /// A body that vanishes holds its last frame this long after its row ...
    pub const HOLD_S: f32 = 0.4;
    /// ... and then blinks out over this long.
    pub const BLINK_S: f32 = 0.45;
    /// One on-off cycle of the blink is twice this.
    const BLINK_STEP_S: f32 = 0.075;

    /// The beat of a body whose death row plays for `row_s` (`None`: it has
    /// none).
    pub fn with_row(row_s: Option<f32>) -> Self {
        let row_s = row_s.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(Self::NO_ROW_S);
        Self {
            row_s,
            plain_row_s: row_s,
            style: None,
            chosen: false,
            since_s: None,
            lived: false,
            corpse: ambition_characters::actor::Corpse::default(),
            finale_due: false,
            grave: Grave::Undecided,
            risen: false,
        }
    }

    /// Where a dead body that `digs` out is. A body the ground does not take
    /// lies on.
    pub fn grave_phase(&self, digs: &crate::components::BodyDigsOut) -> GravePhase {
        let Some(since) = self.since_s.filter(|_| self.grave == Grave::Takes) else {
            return GravePhase::Lying;
        };
        let mut into = since - self.row_s - digs.lies_s;
        if into < 0.0 {
            return GravePhase::Lying;
        }
        if into < digs.bury_s {
            return GravePhase::Sinking(into / digs.bury_s);
        }
        into -= digs.bury_s;
        if into < digs.under_s {
            return GravePhase::Under;
        }
        into -= digs.under_s;
        if into < digs.climb_s {
            return GravePhase::Climbing(into / digs.climb_s);
        }
        GravePhase::Up
    }

    /// Whether the body has lain long enough for the ground to take it.
    pub fn has_lain(&self, digs: &crate::components::BodyDigsOut) -> bool {
        self.since_s.is_some_and(|since| since >= self.row_s + digs.lies_s)
    }

    /// Fix which death this one is: `style` of the body's death styles, which
    /// plays `row_s`; `None` plays the plain row.
    pub fn choose(&mut self, style: Option<u8>, row_s: Option<f32>) {
        self.chosen = true;
        self.style = style;
        self.row_s = row_s.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(self.plain_row_s);
    }

    pub(crate) fn needs_update(&self, alive: bool) -> bool {
        if alive {
            !self.lived || self.since_s.is_some() || self.finale_due
        } else {
            self.lived || self.since_s.is_some()
        }
    }

    /// Advance one sim tick. A running death row reads `dt`. A new death reads `corpse`.
    pub(crate) fn advance(&mut self, alive: bool, dt: impl FnOnce() -> f32, corpse: impl FnOnce() -> ambition_characters::actor::Corpse) {
        if alive {
            self.lived = true;
            self.since_s = None;
            self.finale_due = false;
            self.grave = Grave::Undecided;
            self.chosen = false;
            self.style = None;
            self.row_s = self.plain_row_s;
            return;
        }
        match self.since_s {
            Some(since) => self.since_s = Some(since + dt().max(0.0)),
            None if self.lived => {
                self.since_s = Some(0.0);
                self.corpse = corpse();
            }
            None => {}
        }
    }

    /// Whether the body is drawn this tick.
    pub fn visible(&self, alive: bool) -> bool {
        if alive {
            return true;
        }
        let Some(since) = self.since_s else {
            return false;
        };
        match self.corpse {
            ambition_characters::actor::Corpse::Stay => true,
            ambition_characters::actor::Corpse::Vanish => {
                let blink_from = self.row_s + Self::HOLD_S;
                if since < blink_from {
                    return true;
                }
                let into = since - blink_from;
                into < Self::BLINK_S && ((into / Self::BLINK_STEP_S) as u32) % 2 == 0
            }
            ambition_characters::actor::Corpse::Gone => since < self.row_s,
            ambition_characters::actor::Corpse::Fade => self.opacity() > 0.0,
        }
    }

    /// Opacity of a body that has a fade rule. Visibility controls other rules.
    pub fn opacity(&self) -> f32 {
        if self.corpse != ambition_characters::actor::Corpse::Fade {
            return 1.0;
        }
        if let Some(since) = self.since_s {
            return (1.0 - (since - self.row_s - 0.12) / 0.34).clamp(0.0, 1.0);
        }
        1.0
    }

    /// Whether the body's death row has played to its end.
    pub fn row_ended(&self) -> bool {
        self.since_s.is_some_and(|since| since >= self.row_s)
    }
}

impl Default for DeathBeat {
    fn default() -> Self {
        Self::with_row(None)
    }
}

#[cfg(test)]
mod death_beat_tests {
    use super::DeathBeat;
    use ambition_characters::actor::Corpse;

    fn died(corpse: Corpse) -> DeathBeat {
        let mut beat = DeathBeat::with_row(Some(1.0));
        beat.advance(true, || unreachable!(), || unreachable!("a live body leaves no corpse"));
        beat.advance(false, || unreachable!(), || corpse);
        beat
    }

    /// A kill shows its death row whatever the body leaves after it.
    #[test]
    fn every_body_plays_its_death_row() {
        for corpse in [Corpse::Stay, Corpse::Vanish] {
            let mut beat = died(corpse);
            for _ in 0..55 {
                assert!(beat.visible(false), "{corpse:?} body hidden during its death row");
                beat.advance(false, || 1.0 / 60.0, || unreachable!());
            }
        }
    }

    /// A corpse that stays is drawn long after; one that vanishes is not.
    #[test]
    fn a_corpse_stays_or_vanishes_as_it_is_told() {
        let mut stays = died(Corpse::Stay);
        let mut vanishes = died(Corpse::Vanish);
        for _ in 0..600 {
            stays.advance(false, || 1.0 / 60.0, || unreachable!());
            vanishes.advance(false, || 1.0 / 60.0, || unreachable!());
        }
        assert!(stays.visible(false));
        assert!(!vanishes.visible(false));
    }

    /// The phases follow each other from the time since the death alone, and
    /// only for a body the ground takes.
    #[test]
    fn a_body_that_digs_out_lies_sinks_waits_and_climbs() {
        use super::{Grave, GravePhase};
        let digs = crate::components::BodyDigsOut { lies_s: 4.0, bury_s: 1.0, under_s: 2.0, climb_s: 2.0 };
        let mut beat = died(Corpse::Stay);
        let at = |beat: &mut DeathBeat, since: f32| {
            beat.since_s = Some(since);
            beat.grave_phase(&digs)
        };
        assert_eq!(at(&mut beat, 60.0), GravePhase::Lying);
        beat.grave = Grave::Takes;
        assert_eq!(at(&mut beat, 4.9), GravePhase::Lying);
        assert_eq!(at(&mut beat, 5.5), GravePhase::Sinking(0.5));
        assert_eq!(at(&mut beat, 7.0), GravePhase::Under);
        assert_eq!(at(&mut beat, 9.0), GravePhase::Climbing(0.5));
        assert_eq!(at(&mut beat, 10.0), GravePhase::Up);
    }

    #[test]
    fn a_fading_corpse_draws_the_death_row_then_clears() {
        let mut beat = died(Corpse::Fade);
        let before_row_end = beat.row_s - 0.1;
        beat.advance(false, || before_row_end, || unreachable!());
        assert_eq!(beat.opacity(), 1.0);
        beat.advance(false, || 0.34, || unreachable!());
        assert!(beat.visible(false));
        assert!((0.0..1.0).contains(&beat.opacity()));
        beat.advance(false, || 0.4, || unreachable!());
        assert!(!beat.visible(false));
    }

    /// A body built dead (a cleared boss) is not seen to die again.
    #[test]
    fn a_body_that_never_lived_is_not_drawn_dead() {
        let mut beat = DeathBeat::with_row(Some(1.0));
        beat.advance(false, || unreachable!(), || unreachable!());
        assert!(!beat.visible(false));
    }

    /// A body that comes back to life is drawn alive, and dies again in full.
    #[test]
    fn a_revived_body_dies_again_in_full() {
        let mut beat = died(Corpse::Vanish);
        for _ in 0..600 {
            beat.advance(false, || 1.0 / 60.0, || unreachable!());
        }
        beat.advance(true, || unreachable!(), || unreachable!());
        beat.advance(false, || unreachable!(), || Corpse::Vanish);
        assert_eq!(beat.since_s, Some(0.0));
        assert!(beat.visible(false));
    }
}

/// This body knows where every body in its fight is. Its senses are not the
/// perception window's: it reads the global [`ActorTarget`] and never loses
/// a foe to distance (`perception::perception_of`).
///
/// Whoever puts a body into a fight it must not lose track of grants this.
/// A match grants it with the seat: both fighters are on screen for the whole
/// match, and a stage is wider than a perception window. A summon into a
/// fight carries it: a minion called from the far corner of a boss's hall
/// comes for the body it was called against, and does not have to stumble on
/// it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KnowsTheFight;

/// This body strikes heavy: what it hits is launched harder and stunned longer
/// (`FeelTuning`'s boss knockback and hitstun). A fact about the striker, read
/// off the attacker a hit names, not off the word its hit is filed under.
///
/// The boss assembly grants it. Any game may grant it to a body whose blows
/// should land that way.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HitsHeavy;

/// A press starts this body's moves at their strike: its moves are
/// telegraphed beats of an encounter, and the one who drives it skips the
/// tell (`MoveSpec::strike_start_s`). A brain or a script that starts the
/// same move by name plays the telegraph.
///
/// The boss assembly grants it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PressesEnterAtStrike;

/// A body summoned as a COMPANION (`ambition_characters::summon::SummonCalling::Companion`): it
/// wanders at its summoner's side rather than hunting. A summoner caps its
/// companions by counting these, and a sandbox reset retires them.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SummonedCompanion;

/// Marker for hostile actors spawned dynamically by an encounter wave.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct EncounterMob {
    pub encounter_id: String,
}

impl EncounterMob {
    pub fn new(encounter_id: impl Into<String>) -> Self {
        Self {
            encounter_id: encounter_id.into(),
        }
    }
}

/// Marker for hostile actors spawned imperatively at room load OUTSIDE the
/// authored `RoomSpec` lists (today: the spectator-duel fighters staged by
/// the content duel stager). The authored render pass only spawns visuals for
/// `spec.enemy_spawns`, and the dynamic pass only for [`EncounterMob`] / reward
/// chests, so a directly-staged actor would render invisibly. This marker lets
/// the renderer's runtime-visual discovery give it the same sprite pipeline every
/// other hostile actor gets — so "spawning a character" always shows the
/// character. Carries no lifecycle of its own (unlike `EncounterMob`); room-scope
/// despawn cleans it up.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RuntimeStagedActor;

/// Marker for encounter reward chests spawned after a mob encounter clears.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct EncounterRewardChest {
    pub encounter_id: String,
}

impl EncounterRewardChest {
    pub fn new(encounter_id: impl Into<String>) -> Self {
        Self {
            encounter_id: encounter_id.into(),
        }
    }
}

/// Marker for boss reward chests spawned after a boss encounter clears.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct BossRewardChest {
    pub encounter_id: String,
}

impl BossRewardChest {
    pub fn new(encounter_id: impl Into<String>) -> Self {
        Self {
            encounter_id: encounter_id.into(),
        }
    }
}

/// Neutral marker for a runtime-spawned post-boss NPC.
///
/// Core room-reset cleanup and the presentation render-fallback both need to
/// treat these runtime NPCs generically (despawn them on a same-room reset,
/// give them an NPC sprite-fallback) without naming any specific boss. The
/// bespoke per-boss content (e.g. the Smirking Behemoth victory NPC in
/// `crate::ambition_content::bosses::cut_rope`) tags the entity with this
/// marker so the dependency points content -> core, never the reverse.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PostBossNpc;

// ── Bundles ───────────────────────────────────────────────────────────────
//
// Each bundle groups the components that always appear together when a feature
// entity is spawned. Spawn calls in features/ecs.rs use these bundles so the
// required components are expressed in one place and tests/editors can match
// the exact shape without rediscovering the tuple.

impl bevy::ecs::entity::MapEntities for ActorTarget {
    fn map_entities<M: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut M) {
        if let Some(entity) = self.entity.as_mut() {
            *entity = mapper.get_mapped(*entity);
        }
    }
}

impl bevy::ecs::entity::MapEntities for ActorAggression {
    fn map_entities<M: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut M) {
        if let Some(entity) = self.target.as_mut() {
            *entity = mapper.get_mapped(*entity);
        }
        if let Some(Grudge::Body(entity)) = self.grudge.as_mut() {
            *entity = mapper.get_mapped(*entity);
        }
    }
}

#[cfg(test)]
mod actor_disposition_tests {
    use super::*;

    /// The state a platform fighter is in for most of a round.
    ///
    /// it was inexpressible while one field answered two questions: a fighter
    /// somebody entered into a match had to be socially `Hostile` merely to be
    /// damageable, and AI targeting hunts live foes for a BRAIN — so two
    /// human-driven fighters held no target, both stood down to `Peaceful`, and
    /// neither could hurt the other.
    #[test]
    fn a_combatant_is_damageable_however_its_brain_feels() {
        let standing = CombatStanding::of(ActorDisposition::Peaceful, true, None);
        assert_eq!(standing, CombatStanding::Combatant);
        assert!(
            standing.takes_damage(),
            "a human-driven fighter is socially hostile toward nobody and is \
             still in the fight"
        );
        assert!(
            standing.is_combatant(),
            "and it keeps its attack state — a body that can be hit and cannot \
             swing is half a fighter"
        );
    }

    /// A town NPC is unchanged, which is the half that must not regress:
    /// striking one PROVOKES it rather than hurting it.
    #[test]
    fn a_bystander_is_provoked_rather_than_hurt() {
        let standing = CombatStanding::of(ActorDisposition::Peaceful, false, None);
        assert_eq!(standing, CombatStanding::Bystander);
        assert!(!standing.takes_damage());
    }

    /// A body with nothing to fight with stays peaceful when it is struck past
    /// its patience, and can be hurt from then on. One that ignores hits is not.
    #[test]
    fn a_harmless_body_past_its_patience_is_hurt_and_does_not_fight() {
        let struck = |mut aggression: ActorAggression, strikes| {
            aggression.strikes = strikes;
            CombatStanding::of(ActorDisposition::Peaceful, false, Some(&aggression))
        };
        assert_eq!(struck(ActorAggression::retaliates_when_hit(3), 2), CombatStanding::Bystander);
        let harmed = struck(ActorAggression::retaliates_when_hit(3), 3);
        assert_eq!(harmed, CombatStanding::Harmed);
        assert!(harmed.takes_damage() && !harmed.fights() && !harmed.is_combatant());
        assert_eq!(struck(ActorAggression::passive(), 9), CombatStanding::Bystander);
    }

    /// Being in a fight is not the same fact as whose business your death
    /// is, and the eliminated fighter is where the two come apart.
    ///
    /// An eliminated fighter still carries that marker — the match still owns its KO — and its body
    /// stays standing until a ruleset removes it, so it went on being a damageable combatant with
    /// no stocks left, holding attack state and a place on the anti-clump board.
    #[test]
    fn an_eliminated_fighter_is_no_longer_a_combatant() {
        // Elimination removes the participation marker and leaves death
        // ownership alone; this is the standing that results.
        let standing = CombatStanding::of(ActorDisposition::Peaceful, false, None);
        assert_ne!(
            standing,
            CombatStanding::Combatant,
            "a fighter that is OUT is not in the fight, however the match feels \
             about its corpse"
        );
    }

    /// Social hostility still stands on its own, for every AI body that
    /// joins a fight without a ruleset putting it in one.
    #[test]
    fn a_hostile_body_needs_no_ruleset() {
        let standing = CombatStanding::of(ActorDisposition::Hostile, false, None);
        assert_eq!(standing, CombatStanding::Hostile);
        assert!(standing.takes_damage());
    }
}

#[cfg(test)]
mod weapon_readiness_tests {
    use super::{RangedRefire, WeaponReadiness};
    use ambition_characters::brain::RangedActionSpec;

    /// Each state of the read model from the authorities it reads: the
    /// floor (with and without an armed length) and the live-shot limit. A
    /// spent floor under the limit is the control.
    #[test]
    fn readiness_says_what_the_floor_and_the_limit_decide() {
        let spec = RangedActionSpec::rock(300.0, 1)
            .with_refire(2.0)
            .with_max_live(1);
        let spent = RangedRefire::default();
        let mut hot = RangedRefire::default();
        assert!(hot.try_fire(2.0).accepted());
        hot.tick(1.5);
        assert_eq!(WeaponReadiness::of(&spent, Some(&spec), 0), WeaponReadiness::Ready);
        assert_eq!(
            WeaponReadiness::of(&hot, Some(&spec), 0),
            WeaponReadiness::Recharging { progress: Some(0.75) }
        );
        assert_eq!(
            WeaponReadiness::of(&RangedRefire { remaining: 0.5, armed: 0.0 }, Some(&spec), 0),
            WeaponReadiness::Recharging { progress: None },
            "a floor with no armed length has no progress"
        );
        assert_eq!(WeaponReadiness::of(&spent, Some(&spec), 1), WeaponReadiness::NoRoom);
    }

    /// The fireball's spawner: its cooldown (with the length of the kind that
    /// set it), then its meter, in the order a press is refused.
    #[test]
    fn a_spawner_says_its_cooldown_then_its_meter() {
        use ambition_projectiles::{ProjectileKind, ProjectileSpawner};
        let mut spawner = ProjectileSpawner::new(3.0, 0.0);
        assert_eq!(
            WeaponReadiness::of_spawner(&spawner, ProjectileKind::Fireball),
            WeaponReadiness::Ready
        );
        spawner
            .try_spawn(ProjectileKind::Hadouken, Default::default(), Default::default(), 1.0)
            .unwrap();
        spawner.tick(ProjectileKind::Hadouken.cooldown() / 2.0);
        let WeaponReadiness::Recharging { progress: Some(progress) } =
            WeaponReadiness::of_spawner(&spawner, ProjectileKind::Fireball)
        else {
            panic!("a spawner in its cooldown is recharging with a progress");
        };
        assert!(
            (progress - 0.5).abs() < 1e-4,
            "half of the Hadouken's cooldown, not of the Fireball's: {progress}"
        );
        spawner.tick(ProjectileKind::Hadouken.cooldown());
        assert_eq!(
            WeaponReadiness::of_spawner(&spawner, ProjectileKind::Fireball),
            WeaponReadiness::NoAmmunition,
            "the Hadouken spent the meter"
        );
    }

    /// ⭐ THE PROGRESS IS THE SHOT'S, NOT THE BODY'S. A held item arms the
    /// floor with its own spec (two seconds here) while the body's authored
    /// action says one second. With 0.5 s left the weapon is three quarters
    /// ready; read against the body's action it was half. The control is a
    /// shot of the body's own action, read the same way.
    #[test]
    fn a_floor_armed_by_another_spec_reports_that_specs_progress() {
        let body_action = RangedActionSpec::rock(300.0, 1).with_refire(1.0);
        let mut held_shot = RangedRefire::default();
        assert!(held_shot.try_fire(2.0).accepted());
        held_shot.tick(1.5);
        assert_eq!(
            WeaponReadiness::of(&held_shot, Some(&body_action), 0),
            WeaponReadiness::Recharging { progress: Some(0.75) },
            "the held item's two-second floor, not the body's one second"
        );

        let mut own_shot = RangedRefire::default();
        own_shot.arm(1.0);
        own_shot.tick(0.5);
        assert_eq!(
            WeaponReadiness::of(&own_shot, Some(&body_action), 0),
            WeaponReadiness::Recharging { progress: Some(0.5) },
            "control: the body's own one-second floor"
        );

        // `arm` never shortens a floor, so it keeps the longer floor's length.
        own_shot.arm(0.1);
        assert_eq!(own_shot.armed, 1.0);
    }
}
