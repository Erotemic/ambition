use ambition_characters::actor::{
    character_catalog::CharacterCatalog, ActorFaction, CharacterForm,
};
use ambition_characters::control::DrivingParticipant;
use ambition_entity_catalog::{HitVolume, MoveFrameData, MoveSpec, MoveWindow, VolumeShape};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::AabbExt;
use bevy::ecs::system::SystemParam;
use bevy::prelude::{Entity, Query, Res};

use super::MovePlayback;
use crate::authored_coverage::BodyStrikeGeometry;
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
    /// Derive attack bounds from the same geometry that supplies its hits.
    pub fn frame_data(&self, spec: &MoveSpec) -> MoveFrameData {
        let mut frames = spec.frame_data();
        self.geometry.apply_coverage(&mut frames, spec);
        frames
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
            horizon_s,
            target_center * mirror,
            target_velocity * mirror,
            target_half_extent,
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
            None => match &volume.shape {
                VolumeShape::Rect {
                    offset,
                    half_extents,
                } => (
                    ae::Vec2::new(offset.0 * facing, offset.1),
                    ae::Vec2::new(half_extents.0, half_extents.1),
                    None,
                ),
                VolumeShape::Circle { offset, radius } => (
                    ae::Vec2::new(offset.0 * facing, offset.1),
                    ae::Vec2::splat(*radius),
                    Some(ae::VolumeShape::circle(*radius)),
                ),
            },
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
            knockback: HitboxKnockback::LaunchSpeed {
                base: volume.knockback * charge_scale,
                growth: volume.knockback_growth,
            },
            launch_dir: volume
                .launch_dir
                .map(|(x, y)| HitboxLaunch::OwnerLocal(ae::Vec2::new(x, y))),
            reaction: volume.reaction,
            status: volume.status,
            guard: volume.guard,
            properties: volume.properties,
            frame_down: ae::Vec2::Y,
        })
    }
}
