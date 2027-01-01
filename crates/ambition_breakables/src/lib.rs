//! Destructible state, accepted damage, respawn, and collision publication.

use ambition_characters::control::DrivingParticipant;
use ambition_combat::components::{CenteredAabb, FeatureId, FeatureName};
use ambition_combat::events::GameplayBanner;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{
    FeatureSimEntity, SessionWorldMut, SessionWorldRef,
};
use ambition_time::{GameplayElapsed, WorldTime};
use ambition_vfx::vfx::{VfxMessage, VfxWriter};
use ambition_world_returns::{RespawnTimer, WorldTimeSchedule, owners_beside};
use bevy::prelude::*;

const BREAK_ON_STAND_SECONDS: f32 = 0.85;

/// The look of a buried find (story mechanics SM19): a breakable that is not
/// drawn. A metal detector finds it, and a hit where it sings digs it up.
pub const BURIED_LOOK: &str = "buried";

/// ECS-native breakable payload. Its volumes are published by this domain
/// (`refresh_breakable_damageable_volumes`), not by the bodies' pass.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(ambition_combat::components::VolumesPublishedByOwner, ambition_combat::components::StruckByShots)]
pub struct BreakableFeature {
    breakable: ambition_interaction::Breakable,
    look: Option<String>,
    appearance: Option<ambition_entity_catalog::prop_appearance::PropAppearance>,
    material: Option<ambition_entity_catalog::placements::FractureProfileId>,
    fracture_style: Option<ambition_entity_catalog::placements::FractureStyle>,
    fracture_progress: ambition_entity_catalog::placements::FractureProgress,
    reward: ambition_entity_catalog::placements::BreakableReward,
    break_banner: bool,
    /// The key the caller gave this object in its creation batch.
    pub creation_key: Option<String>,
    accepted_impacts: u64,
    struck_for: f32,
    impulse: Vec2,
    spin: Option<Spin>,
    unbreakable: bool,
    loose: Option<ambition_held_items::LooseProp>,
    crack_origin: Option<Vec2>,
    /// The cuts a severable source has taken and still stands after
    /// (`ambition_vfx::sever`). Empty for every other breakable.
    sever: ambition_vfx::sever::SeverCuts,
    /// Only a blast breaks it (`BreakableSpec::blast_only`).
    blast_only: bool,
    counter_damage: i32,
    counter_age: Option<f32>,
    /// What it does when it returns to an occupied place. `None`: the game's
    /// rule (`BreakableSpec::solid_return`).
    solid_return: Option<ae::crush::SolidReturn>,
}

/// The picture turns. Its collision box stays upright.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spin {
    angle: f32,
    speed: f32,
    remaining: f32,
}

impl Spin {
    fn advance(&mut self, dt: f32, settled: bool) {
        if !settled {
            self.angle += self.speed * dt;
            self.remaining = 0.1;
        } else if self.remaining > 0.0 {
            let step = std::f32::consts::FRAC_PI_2;
            let flat = (self.angle / step).round() * step;
            self.angle += (flat - self.angle) * (dt / self.remaining).min(1.0);
            self.remaining = (self.remaining - dt).max(0.0);
        }
    }
}

impl BreakableFeature {
    /// Whether only a blast (a bomb's: `HitSource::Hazard`) breaks it.
    pub fn blast_only(&self) -> bool {
        self.blast_only
    }

    pub fn with_blast_only(mut self, blast_only: bool) -> Self {
        self.blast_only = blast_only;
        self
    }

    pub fn new(breakable: ambition_interaction::Breakable) -> Self {
        Self {
            breakable,
            look: None,
            appearance: None,
            material: None,
            fracture_style: None,
            fracture_progress: Default::default(),
            reward: Default::default(),
            break_banner: false,
            creation_key: None,
            accepted_impacts: 0,
            struck_for: 0.0,
            impulse: Vec2::ZERO,
            spin: None,
            unbreakable: false,
            loose: None,
            crack_origin: None,
            sever: Default::default(),
            blast_only: false,
            counter_damage: 0,
            counter_age: None,
            solid_return: None,
        }
    }

    pub fn breaking_velocity(&self) -> Vec2 {
        self.impulse
    }

    pub fn spin_in_flight(&mut self, speed: f32) {
        self.spin = Some(Spin { speed, angle: self.appearance().map_or(0.0, |art| art.turn), remaining: 0.1 });
    }

    pub fn struck_recently(&self) -> bool {
        self.struck_for > 0.0
    }

    /// The current destructible state.
    pub fn state(&self) -> &ambition_interaction::Breakable {
        &self.breakable
    }

    pub fn with_look(mut self, look: Option<String>) -> Self {
        self.look = look;
        self
    }

    pub fn appearance(&self) -> Option<&ambition_entity_catalog::prop_appearance::PropAppearance> {
        self.appearance.as_ref()
    }

    pub fn look(&self) -> Option<&str> {
        self.appearance().map(|appearance| appearance.look.as_str()).or(self.look.as_deref())
    }

    pub fn fracture_progress(&self) -> ambition_entity_catalog::placements::FractureProgress {
        self.fracture_progress
    }

    /// The first accepted damage point for a prop with progressive cracks.
    pub fn crack_origin(&self) -> Option<Vec2> {
        self.crack_origin
    }

    pub fn remember_crack_origin(&mut self, point: Vec2) {
        if self.fracture_progress == ambition_entity_catalog::placements::FractureProgress::Cracks
            && self.crack_origin.is_none() && point.is_finite()
        {
            self.crack_origin = Some(point);
        }
    }

    /// The cuts this source stands after.
    pub fn sever_cuts(&self) -> ambition_vfx::sever::SeverCuts {
        self.sever
    }

    /// What a blow can meet of this source, whose whole box is `whole`: all
    /// of it, or what stands of it after its cuts.
    pub fn struck_bounds(&self, whole: ae::Aabb) -> ae::Aabb {
        self.sever.standing_bounds(whole).unwrap_or(whole)
    }

    pub fn fracture_style(&self) -> Option<ambition_entity_catalog::placements::FractureStyle> {
        self.fracture_style
    }

    pub fn break_banner(&self) -> bool {
        self.break_banner
    }

    /// Whether it is a buried find ([`BURIED_LOOK`]), dug up or not.
    pub fn is_buried_find(&self) -> bool {
        self.look() == Some(BURIED_LOOK)
    }

    /// Whether it is a buried find that is still in the ground with its
    /// reward. A metal detector finds these, and no other breakable: a crate
    /// or a cracked wall that holds a reward is in plain sight.
    pub fn holds_buried_reward(&self) -> bool {
        self.is_buried_find()
            && !self.broken()
            && !self.reward.is_none()
    }

    pub fn with_reward(mut self, reward: ambition_entity_catalog::placements::BreakableReward) -> Self {
        self.reward = reward;
        self
    }

    pub fn broken(&self) -> bool {
        self.breakable.state == ambition_interaction::BreakableState::Broken
    }
}

/// Stand-to-crumble timer for breakables with an `OnStand` trigger.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct StandTimer(pub f32);

mod reward;
pub use reward::validate_reward;
mod simulation;
pub use simulation::{
    AcceptedImpact, BreakEffect, BreakResponses, BreakStrike, SeverBlow, StrikeCause, StrikeOrigin, sever_or_strike, strike,
    update_ecs_breakables,
};
mod returning;
mod returns;
pub use returns::{mirror_breakable_respawns, record_spent_breakables};

#[cfg(test)]
mod buried_tests {
    use super::*;

    /// A crate with a reward must not set off the metal detector.
    #[test]
    fn only_a_buried_find_holds_a_buried_reward() {
        let holding = |look: Option<&str>| {
            BreakableFeature::new(ambition_interaction::Breakable::new("find", 1))
                .with_look(look.map(str::to_owned))
                .with_reward(ambition_entity_catalog::placements::BreakableReward::ByDamage { currency: 5 })
        };
        assert!(holding(Some(BURIED_LOOK)).holds_buried_reward());
        assert!(!holding(Some("breakable_wood_crate")).holds_buried_reward());
        assert!(!holding(None).holds_buried_reward());
    }
}

pub mod conditions;
pub mod hits;
mod observation;
mod view_rows;
pub mod construction;
pub mod creation;
pub mod consumption;
pub mod extension;

mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// The breakables domain's own registrations: the interpreter that lowers an
/// authored breakable placement, the `breakable.broken` room condition, the
/// domain's systems in the core's phases and its script ports. A composition
/// without it refuses a room that places a breakable (`PlacementLoweringError`),
/// as it refuses any unknown kind, and admits no module that asks for its ports.
///
/// The ports need the extension host, so add this plugin after the core group.
/// Its rollback rows are its [`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration),
/// which the composition installs with it.
pub struct BreakablesPlugin;

impl bevy::prelude::Plugin for BreakablesPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use ambition_authored_logic::PublishCondition as _;
        use ambition_platformer2d_world::placements::PlacementLoweringAppExt as _;
        app.register_placement_interpreter(
            ambition_entity_catalog::placements::PlacementKind::Breakable,
            "ambition_breakables",
            "BreakablesPlugin",
            "placement.breakable.v1",
            construction::lower_breakable_placement,
        );
        app.publish_room_condition(conditions::broken_descriptor(), conditions::broken, conditions::broken_in);

        use ambition_platformer2d_shared_tangle::schedule::{
            FeatureInteractionSet, FeatureWorldOverlaySet, Platformer2dSimulationPhase, SimScheduleExt as _,
        };
        use bevy::prelude::{any_with_component, IntoScheduleConfigs as _};
        let sim = app.sim_schedule();
        // Between the chests a press opened and the pickups that return
        // (`BreakSlot` says why).
        app.add_systems(
            sim,
            (
                update_ecs_breakables.run_if(any_with_component::<BreakableFeature>),
                // OW5: the respawn's due time, after the timer has ticked.
                mirror_breakable_respawns,
                // A breakable broken for good is remembered broken.
                record_spent_breakables,
            )
                .chain()
                .in_set(FeatureInteractionSet::WorldObjects)
                .in_set(ambition_platformer2d_shared_tangle::schedule::BreakSlot),
        );
        // This tick's hits on breakables, after the bodies have taken theirs
        // (`ObjectHitSlot` says why).
        hits::install(app);
        // Whether a shot strikes each one, before the projectile step reads it
        // (`ShotTargetSlot`).
        app.add_systems(
            sim,
            hits::offer_breakables_to_shots
                .run_if(any_with_component::<BreakableFeature>)
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                .in_set(ambition_platformer2d_shared_tangle::schedule::ShotTargetSlot),
        );
        // Their impact bounds, for the geometry observation (F1).
        observation::install(app);
        // Their rows in the core's feature read models.
        view_rows::install(app);
        // A breakable's block in its room's collision overlay, where the
        // host's own pass made it (`OverlaySlot`).
        app.add_systems(sim, contribute_breakable_blocks.in_set(ambition_platformer2d_shared_tangle::schedule::OverlaySlot));
        // Where a breakable is hurt, after the bodies' first publication and
        // before the collision overlay that reads the same boxes.
        app.add_systems(
            sim,
            refresh_breakable_damageable_volumes
                .in_set(Platformer2dSimulationPhase::WorldPrep)
                .after(ambition_combat::components::WorldPrepVolumesPublished)
                .before(FeatureWorldOverlaySet),
        );
        // A module consumes its own breakable, or one it touches, and reads
        // how hurt its breakable is.
        extension::install_consumption(app);
    }
}

impl ambition_platformer2d_core::snapshot::DomainDeclaration for BreakablesPlugin {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
}

mod overlay;
pub use overlay::contribute_breakable_blocks;
mod volumes;
pub use volumes::refresh_breakable_damageable_volumes;

/// ECS breakable-state lookup for sprite swapping.
pub fn ecs_breakable_state(
    id: &str,
    breakables: &Query<(&FeatureId, &BreakableFeature)>,
) -> Option<ambition_interaction::BreakableState> {
    breakables
        .iter()
        .find(|(feature_id, _)| feature_id.as_str() == id)
        .map(|(_, breakable)| breakable.state().state)
}
