//! Projectile emission captures source facts before deferred construction.
//!
//! Producers submit physical requests through `ProjectileWriter`. It captures
//! source identity, scope, allegiance, and presentation before construction.
//! Both first-step boundaries use the same captured request channel.

use bevy::prelude::Entity;

use ambition_projectiles::{InFlightProjectile, ProjectileKind, build_in_flight_projectile};

/// When a newly materialized projectile begins advancing.
///
/// This is an explicit gameplay-timing fact, not a proxy for who fired the shot.
/// Actor/item/boss projectiles historically materialize before the projectile
/// step and therefore advance on the firing tick. The charged named-body-fire
/// path historically fires after that step and therefore begins on the next tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileStart {
    /// Materialize before this tick's projectile step.
    StepThisTick,
    /// Materialize after this tick's projectile step; first advance next tick.
    StepNextTick,
}

/// How the presentation layer identifies a projectile.
///
/// These variants intentionally say nothing about faction. A sentry or wielded
/// weapon can emit an open-visual projectile on a player's side, and allegiance
/// is captured from the source body at emission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectilePresentation {
    /// A named projectile vocabulary entry (Fireball / Hadouken / …).
    /// The kind component and its registered visual id are both stamped.
    NamedKind(ProjectileKind),
    /// A named kind fired at a charge tier: the kind, and the visual its tier
    /// is drawn with ([`ProjectileKind::visual_id_at`]).
    NamedCharged(ProjectileKind, u8),
    /// An open visual id authored by an actor/item/boss technique. The empty
    /// string means the generic open-projectile look.
    OpenVisual(String),
}

/// Physical intent passed to the native projectile writer.
///
/// `owner == Entity::PLACEHOLDER` means there is deliberately no firing body
/// (for example, an environmental volley). A real owner is stamped as
/// [`ambition_projectiles::ProjectileOwner`] and is the source of faction/team allegiance and
/// presentation-source inheritance at emission.
#[derive(Clone, Debug)]
pub struct ProjectileSpawnRequest {
    pub reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>,
    pub owner: Entity,
    pub projectile: InFlightProjectile,
    pub presentation: ProjectilePresentation,
    pub start: ProjectileStart,
    /// The use of the owner's move that made this shot, if a move made it.
    ///
    /// `None` is a correct answer, not a placeholder: a gun, a thrown bomb and an
    /// environmental volley have no move. Only the moveset road sets it.
    ///
    /// A shot can land after its move stops. This field lets the damage result
    /// name the move that fired it, not the move playing at impact. Do not
    /// compute it again from the owner's playback at spawn time.
    pub move_instance: Option<u32>,
    /// The owner's ranged weapon fired this shot. See [`ambition_projectiles::WeaponShot`].
    pub weapon_shot: bool,
    /// The growing launch this shot deals, if its weapon authors one. See
    /// [`ambition_projectiles::ProjectileLaunch`].
    pub launch: Option<ambition_projectiles::ProjectileLaunch>,
}

impl ProjectileSpawnRequest {
    /// Build an open-visual projectile from authored spawn data.
    pub fn open(
        owner: Entity,
        spawn: ambition_projectile_spec::ProjectileSpawn,
        start: ProjectileStart,
    ) -> Self {
        let visual_id = spawn.visual_id.clone();
        Self {
            reply: None,
            owner,
            projectile: build_in_flight_projectile(spawn),
            presentation: ProjectilePresentation::OpenVisual(visual_id),
            start,
            move_instance: None,
            weapon_shot: false,
            launch: None,
        }
    }

    /// Materialize a named projectile whose gameplay body is already prepared.
    pub fn named(
        owner: Entity,
        projectile: InFlightProjectile,
        kind: ProjectileKind,
        start: ProjectileStart,
    ) -> Self {
        Self {
            reply: None,
            owner,
            projectile,
            presentation: ProjectilePresentation::NamedKind(kind),
            start,
            move_instance: None,
            weapon_shot: false,
            launch: None,
        }
    }

    /// The named shot was charged to `tier`: it is drawn as that tier.
    pub fn charged(mut self, tier: u8) -> Self {
        if let ProjectilePresentation::NamedKind(kind) = self.presentation {
            self.presentation = ProjectilePresentation::NamedCharged(kind, tier);
        }
        self
    }

    /// Set the use of the move that made this shot.
    ///
    /// ⚠ Only the moveset road calls this function. Give it the instance from
    /// the firing event. Do not read the owner's playback for this value.
    #[must_use]
    pub fn fired_by_move(mut self, instance: u32) -> Self {
        self.move_instance = Some(instance);
        self
    }

    /// Give this shot the growing launch its weapon authors.
    #[must_use]
    pub fn with_launch(mut self, launch: Option<ambition_projectiles::ProjectileLaunch>) -> Self {
        self.launch = launch;
        self
    }

    /// Mark this shot as one the owner's ranged weapon fired.
    #[must_use]
    pub fn from_weapon(mut self) -> Self {
        self.weapon_shot = true;
        self
    }

    /// Set the use of the move that made this shot, when the caller has one.
    ///
    /// `None` stays `None`: a technique a brain pressed directly has no move.
    /// Only the caller that read the request can tell the two cases apart.
    ///
    /// Pass the value the `ActorActionMessage` carried. Do not read the owner's
    /// playback; see [`Self::fired_by_move`].
    #[must_use]
    pub fn fired_by_move_if_any(mut self, instance: Option<u32>) -> Self {
        self.move_instance = instance;
        self
    }
}

mod emission;
pub mod extension;
mod materialize;
pub use emission::{ProjectileEmission, ProjectileWriter};

/// Each shot in flight, whose it is, and where.
pub type ShotsInFlight<'w, 's> = bevy::prelude::Query<
    'w,
    's,
    (
        bevy::prelude::Entity,
        &'static ambition_projectiles::entity::ProjectileOwner,
        &'static ambition_platformer2d_core::BodyKinematics,
    ),
    bevy::prelude::With<ambition_projectiles::entity::LiveProjectile>,
>;
pub use materialize::{
    materialize_projectiles_for_next_tick, materialize_projectiles_for_this_tick,
};

mod pending;
pub use pending::{
    carry_pending_projectile_emissions, retract_room_projectile_emissions, CarriedProjectileEmissions,
    PendingProjectileEmissions,
};

pub const SPAWN_DOMAIN: &str = "projectiles.spawn";

/// Install native emission state and cancellation before any producer runs.
/// Each producer calls this; the first one installs, because the room log's
/// reset is a system and a second copy would run twice per frame.
pub fn install_emission(app: &mut bevy::prelude::App) {
    if app.world().contains_resource::<CarriedProjectileEmissions>() {
        return;
    }
    app.add_message::<crate::projectile_outcomes::ProjectileOutcome>();
    app.init_resource::<PendingProjectileEmissions>()
        .init_resource::<CarriedProjectileEmissions>()
        .add_message::<ProjectileEmission>();
    ambition_platformer2d_shared_tangle::lifecycle::declare_session::<crate::CombatDomain>(app);
    ambition_platformer2d_shared_tangle::lifecycle::register_room_write_log::<CarriedProjectileEmissions>(app);
    // A rewound room's rows of the queue go back to what it carried into the
    // saved tick (`carry_pending_projectile_emissions`, at each tick's head).
    ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
        app,
        "resource.pending_projectile_emissions",
        retract_room_projectile_emissions,
    );
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(
        app,
        SPAWN_DOMAIN,
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Handler(cancel_queued_spawn),
        SPAWN_OUTCOMES,
    );
}

/// What `projectiles.spawn` answers: queued, then the shot made (its one
/// subject); a cancel while queued ends it `caller_canceled`.
const SPAWN_OUTCOMES: &[ambition_platformer2d_shared_tangle::action_results::ActionOutcome] = &[
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome { code: "projectile_queued", stage: ambition_extension_sdk::action::ActionStage::Admitted, terminal: false,
        subjects: &[], meaning: "the shot waits in the emission queue" },
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("projectile_created", ambition_extension_sdk::action::ActionStage::Applied, "the shot exists; the subject names it"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("unidentified_emitter", "a caller that wants a reply has no identity to mint the shot's from"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("invalid_projectile_shape", "a non-finite or empty shape, speed or lifetime"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("emission_refused", "the emission queue refused the shot"),
];

fn cancel_queued_spawn(
    world: &mut bevy::prelude::World,
    reply: &ambition_platformer2d_shared_tangle::action_results::ActionReply,
) -> Result<(), ambition_platformer2d_shared_tangle::action_results::ActionCancellationRefusal> {
    // A spawned projectile answers its ticket at once, so a pending ticket
    // the queue does not hold is lost work, not a committed one.
    let removed = world
        .get_resource_mut::<PendingProjectileEmissions>()
        .is_some_and(|mut pending| pending.cancel(reply));
    if removed { Ok(()) } else { Err(ambition_platformer2d_shared_tangle::action_results::ActionCancellationRefusal::WorkNotHeld) }
}
