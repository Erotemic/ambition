//! Native hit decisions with identity captured at the reception cut.

use crate::{BodyHitResolution, BodyHitResolved};
use ambition_platformer2d_shared_tangle::{
    lifecycle::{LiveRooms, SessionScopedEntity},
    sim_id::SimId,
};
use bevy::{ecs::system::SystemParam, prelude::*};

/// The shared publication seam for every native damage receiver. A road
/// records its reception decision ([`Self::record`]) at the cut, then states
/// what the body did with the hit ([`Self::finalize`]). The reporter derives
/// the move's outcome (connect, block or neither) and builds the fields.
#[derive(SystemParam)]
pub struct BodyHitReporter<'w, 's> {
    messages: MessageWriter<'w, BodyHitResolved>,
    /// The hit's RESULT, for the simulation: the match freeze and a move's
    /// `Connected`/`OnHit` read it. `Option` because what it drives is a beat:
    /// a headless fixture with no feel tuning has no freeze to charge, and
    /// every real composition registers it in `SimCoreResourcesPlugin`.
    resolved: Option<MessageWriter<'w, ambition_combat::hitbox::ResolvedBodyHit>>,
    /// The strikes a GUARD ate. A move asking whether it connected reads this
    /// beside `resolved` and never infers a block from a missing connect.
    blocked: Option<MessageWriter<'w, ambition_combat::hitbox::BlockedBodyHit>>,
    identities: Query<'w, 's, (Option<&'static SimId>, Option<&'static SessionScopedEntity>)>,
    rooms: LiveRooms<'w, 's>,
    tick: Option<Res<'w, ambition_time::SimTick>>,
}

impl BodyHitReporter<'_, '_> {
    fn identity(&self, entity: Entity) -> ambition_combat::HitIdentity {
        let Ok((id, session)) = self.identities.get(entity) else {
            return ambition_combat::HitIdentity {
                id: None,
                session: None,
                room: None,
            };
        };
        ambition_combat::HitIdentity {
            id: id.cloned(),
            session: session.map(|session| session.0),
            room: self.rooms.of(entity),
        }
    }

    /// Publish the decision before death or travel changes the recipient.
    /// The returned reception is what [`Self::finalize`] completes once the
    /// road knows the body's reaction.
    pub fn record<'h>(
        &mut self,
        body: Entity,
        hit: &'h ambition_combat::HitEvent,
        resolution: BodyHitResolution,
    ) -> HitReception<'h> {
        let identity = self.identity(body);
        let attacker_identity = match &hit.origin {
            Some(origin) => origin.attacker.clone(),
            None => hit.attacker.map(|attacker| self.identity(attacker)),
        };
        self.messages.write(BodyHitResolved {
            projectile: hit
                .origin
                .as_ref()
                .and_then(|origin| origin.projectile.clone()),
            body,
            attacker: hit.attacker,
            identity,
            attacker_identity,
            observed_at: self.tick.as_deref().map_or(0, |tick| tick.0),
            resolution,
            source: hit.source.clone(),
            raw_damage: hit.damage,
            damage_types: hit.origin.as_ref().map_or_else(Default::default, |origin| origin.damage_types.clone()),
            attacker_move_instance: hit.attacker_move_instance,
            ray_jump: hit.origin.as_ref().and_then(|origin| origin.ray_jump.clone()),
        });
        HitReception { body, hit, resolution }
    }

    /// The move's outcome, from the reception and the body's reaction.
    ///
    /// A guard publishes a block. A damaging or wallet-shielded hit connects
    /// with the hitlag its reaction earned, unless the reaction returned the
    /// body to safe ground. An ignored, protected or armored hit is neither:
    /// armor absorbs the blow without confirming the move.
    pub fn finalize(&mut self, reception: HitReception<'_>, reaction: HitReaction) {
        let HitReception { body, hit, resolution } = reception;
        match resolution {
            BodyHitResolution::Blocked => self.block(body, hit),
            BodyHitResolution::Damaged { .. } | BodyHitResolution::WalletShielded { .. } => match reaction {
                HitReaction::Reset => {}
                HitReaction::None => self.connect(body, hit, resolution, 0.0, None),
                HitReaction::Earned { hitlag_seconds, interrupted_move } => {
                    self.connect(body, hit, resolution, hitlag_seconds, interrupted_move)
                }
            },
            BodyHitResolution::Ignored | BodyHitResolution::Protected | BodyHitResolution::Armored => {}
        }
    }

    /// ⭐⭐ THE HIT LANDED: the move that made it connected. Called where the
    /// reaction has been decided, because that is where the hitlag exists;
    /// `hitlag_seconds` is what the reaction actually earned, and zero is a
    /// valid reaction (a boss that takes the blow without a launch, a lethal
    /// strike whose body dies instead of reacting). The damage is the
    /// resolution's, after every defence.
    ///
    /// ⛔ UNCONDITIONAL in every build: an instrument may vanish, a beat may not.
    fn connect(
        &mut self,
        body: Entity,
        hit: &ambition_combat::HitEvent,
        resolution: BodyHitResolution,
        hitlag_seconds: f32,
        // The victim's move use this reaction interrupted, decided by the
        // caller from `reaction_interrupts` and its own playback read.
        interrupted_move: Option<u32>,
    ) {
        if let Some(resolved) = self.resolved.as_mut() {
            resolved.write(ambition_combat::hitbox::ResolvedBodyHit {
                victim: body,
                attacker: hit.attacker,
                hitlag_seconds,
                source: hit.source.clone(),
                damage: resolution.damage_applied(),
                attacker_move_instance: hit.attacker_move_instance,
                interrupted_move,
            });
        }
    }

    /// A guard consumed this strike. The counterpart of [`Self::connect`]: a
    /// consumer asking "did my move connect" cannot tell a block from a
    /// not-yet-resolved overlap by absence, because the actor road resolves
    /// on the overlap frame and the player road on the next one.
    fn block(&mut self, body: Entity, hit: &ambition_combat::HitEvent) {
        if let Some(blocked) = self.blocked.as_mut() {
            blocked.write(ambition_combat::hitbox::BlockedBodyHit {
                victim: body,
                attacker: hit.attacker,
                attacker_move_instance: hit.attacker_move_instance,
            });
        }
    }
}

/// A hit as its receiver decided it at the reception cut, waiting for the
/// body's reaction.
pub struct HitReception<'h> {
    body: Entity,
    hit: &'h ambition_combat::HitEvent,
    resolution: BodyHitResolution,
}

/// What the body did with an accepted hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitReaction {
    /// No reaction: a guard, a body that takes the blow standing, or one the
    /// hit killed. A damaging hit still connects, with zero hitlag.
    None,
    /// The reaction the hit earned
    /// (`ambition_combat::hit_reaction::apply_body_hit_reaction`), and the
    /// victim's move use it interrupted.
    Earned { hitlag_seconds: f32, interrupted_move: Option<u32> },
    /// The hit returned the body to safe ground: a reset, not a hurt.
    Reset,
}
