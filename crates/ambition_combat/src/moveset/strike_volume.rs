use ambition_characters::actor::{
    character_catalog::CharacterCatalog, ActorFaction, CharacterForm,
};
use ambition_characters::control::DrivingParticipant;
use ambition_entity_catalog::{HitVolume, MoveSpec, MoveWindow};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::AabbExt;
use bevy::ecs::system::SystemParam;
use bevy::prelude::{Entity, Query, Res};

use super::MovePlayback;
use crate::authored_coverage::{local_volume, BodyStrikeGeometry};
use crate::authored_volumes::AuthoredAttackVolumeResolver;
use crate::components::ActorRenderSize;
use crate::rules::CombatTuningOf;
use crate::strike::{HitSide, Hitbox, HitboxAnchor, HitboxKnockback, HitboxLaunch};

/// Read the body and room data necessary to resolve a move's strike.
#[derive(SystemParam)]
pub struct MoveStrikeResolver<'w, 's> {
    catalog: Res<'w, CharacterCatalog>,
    authored: Res<'w, AuthoredAttackVolumeResolver>,
    rules: CombatTuningOf<'w, 's>,
    bodies: Query<
        'w,
        's,
        (
            &'static ActorFaction,
            Option<&'static DrivingParticipant>,
            Option<&'static CharacterForm>,
            Option<&'static ActorRenderSize>,
        ),
    >,
}

impl MoveStrikeResolver<'_, '_> {
    pub fn for_owner(&self, owner: Entity, canonical_size: ae::Vec2) -> Option<MoveStrikeBody<'_>> {
        let (faction, driver, form, quad) = self.bodies.get(owner).ok()?;
        Some(MoveStrikeBody {
            owner,
            source: crate::hit_side_from_actor_faction(crate::targeting::effective_faction(
                *faction, driver,
            )),
            geometry: BodyStrikeGeometry::new(
                &self.catalog,
                &self.authored,
                form.map(CharacterForm::id),
                canonical_size,
                quad.map(|quad| quad.0),
                self.rules.of(owner).map_or(0.0, |rules| rules.art_hit_area_min),
            ),
        })
    }
}

/// Body data shared by all strike volumes in a window.
pub struct MoveStrikeBody<'a> {
    owner: Entity,
    source: HitSide,
    geometry: BodyStrikeGeometry<'a>,
}

impl MoveStrikeBody<'_> {
    /// Forward reach across the active windows at this body's scale.
    pub fn reach(&self, spec: &MoveSpec) -> f32 {
        self.geometry.reach(spec)
    }

    /// Estimate seconds to contact with a target in the owner's motion frame.
    /// Target position and velocity are relative to the owner.
    pub fn contact_time(
        &self,
        playback: &MovePlayback,
        horizon_s: f32,
        target_center: ae::Vec2,
        target_velocity: ae::Vec2,
        target_half_extent: ae::Vec2,
    ) -> Option<f32> {
        let mirror = ae::Vec2::new(playback.facing, 1.0);
        self.geometry.contact_time(
            &playback.spec,
            playback.t,
            0.0..=horizon_s,
            target_center * mirror,
            target_velocity * mirror,
            target_half_extent,
        )
    }

    /// Estimate contact after a new move starts. Use the motion frame of its
    /// owner and the velocity of the target relative to that owner.
    pub fn first_contact(
        &self,
        spec: &MoveSpec,
        search_s: std::ops::RangeInclusive<f32>,
        facing: f32,
        target_center: ae::Vec2,
        target_velocity: ae::Vec2,
        target_half_extent: ae::Vec2,
    ) -> Option<f32> {
        let mirror = ae::Vec2::new(facing, 1.0);
        self.geometry.contact_time(
            spec, 0.0, search_s, target_center * mirror, target_velocity * mirror, target_half_extent,
        )
    }

    /// Resolve a hitbox value, or `None` when the volume's selected sprite
    /// sample is authored empty: no strike, and nothing stands in for it.
    /// Only move playback can spawn the live strike.
    pub fn hitbox(
        &self,
        playback: &MovePlayback,
        window: &MoveWindow,
        volume: &HitVolume,
    ) -> Option<Hitbox> {
        let facing = playback.facing;
        let manifest = match self.geometry.sprite_strike(&playback.spec, window, volume) {
            ae::SampledVolume::Empty => return None,
            ae::SampledVolume::Unauthored => None,
            ae::SampledVolume::Shape(shape) => Some(shape),
        };
        let (local_offset, half_extent, shape) = match manifest {
            Some(ae::CombatVolume::Convex { points, bounds }) => (
                ae::Vec2::ZERO,
                bounds.half_size(),
                Some(ae::VolumeShape::Convex { points }),
            ),
            Some(volume) => {
                let bounds = volume.bounds();
                let center = bounds.center();
                (
                    ae::Vec2::new(center.x * facing, center.y),
                    bounds.half_size(),
                    None,
                )
            }
            None => {
                let native = local_volume(&volume.shape, facing);
                let bounds = native.bounds();
                let shape = match native {
                    ae::CombatVolume::Circle { radius, .. } => Some(ae::VolumeShape::circle(radius)),
                    _ => None,
                };
                (bounds.center(), bounds.half_size(), shape)
            }
        };
        let charge_scale = playback.charge_scale();
        Some(Hitbox {
            strike_sfx: volume.hit_sfx.as_deref().map(ambition_sfx::SfxId::new),
            owner: self.owner,
            source: self.source,
            anchor: HitboxAnchor::FollowOwner { local_offset },
            half_extent,
            shape,
            facing,
            damage: ((volume.damage as f32) * charge_scale).round() as i32,
            knockback: volume_knockback(volume, charge_scale),
            launch_dir: volume_launch(volume),
            reaction: volume.reaction,
            status: volume.status,
            guard: volume.guard,
            properties: volume.properties,
            frame_down: ae::Vec2::Y,
        })
    }
}

/// The knockback that a volume authors, at a charge.
pub(crate) fn volume_knockback(volume: &ambition_entity_catalog::HitVolume, charge_scale: f32) -> HitboxKnockback {
    HitboxKnockback::LaunchSpeed { base: volume.knockback * charge_scale, growth: volume.knockback_growth }
}

/// A strike throws outward on the side where the victim stands. Wind blows
/// one way, whichever side the victim is on.
pub(crate) fn volume_launch(volume: &ambition_entity_catalog::HitVolume) -> Option<HitboxLaunch> {
    volume.launch_dir.map(|(x, y)| {
        let local = ae::Vec2::new(x, y);
        match volume.reaction {
            Some(ambition_entity_catalog::VolumeReaction::Windbox(_)) => HitboxLaunch::OwnerLocal(local),
            _ => HitboxLaunch::OwnerOutward(local),
        }
    })
}
