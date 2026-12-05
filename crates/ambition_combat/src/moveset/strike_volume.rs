use ambition_characters::actor::{
    character_catalog::CharacterCatalog, ActorFaction, CharacterForm,
};
use ambition_characters::control::DrivingParticipant;
use ambition_entity_catalog::{HitVolume, MoveWindow, VolumeShape};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::AabbExt;
use bevy::ecs::system::SystemParam;
use bevy::prelude::{Entity, Query, Res};

use super::MovePlayback;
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
            catalog: &self.catalog,
            authored: &self.authored,
            owner,
            source: crate::hit_side_from_actor_faction(crate::targeting::effective_faction(
                *faction, driver,
            )),
            character: form.map(CharacterForm::id),
            drawn_quad: quad.map(|quad| quad.0),
            canonical_size,
            art_floor: self
                .rules
                .of(owner)
                .map_or(0.0, |rules| rules.art_hit_area_min),
        })
    }
}

/// Body data shared by all strike volumes in a window.
pub struct MoveStrikeBody<'a> {
    catalog: &'a CharacterCatalog,
    authored: &'a AuthoredAttackVolumeResolver,
    owner: Entity,
    source: HitSide,
    character: Option<&'a str>,
    drawn_quad: Option<ae::Vec2>,
    canonical_size: ae::Vec2,
    art_floor: f32,
}

impl MoveStrikeBody<'_> {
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
        let sampled = if volume.geometry_source() == ambition_entity_catalog::VolumeGeometry::Sprite {
            // Sample the source clip at the start of this window. Each keyframe
            // of a hitbox track can have a different shape.
            self.authored.resolve(
                self.catalog,
                self.character,
                &playback.spec.clip.clip,
                self.canonical_size,
                self.drawn_quad,
                Some(playback.spec.clip_phase_at(window.start_s)),
            )
        } else {
            ae::SampledVolume::Unauthored
        };
        // The minimum hit area and the root join apply only to a shape; an
        // authored empty sample is no strike (Unauthored falls back below).
        let manifest = match sampled {
            ae::SampledVolume::Empty => return None,
            ae::SampledVolume::Unauthored => None,
            ae::SampledVolume::Shape(shape) => Some(shape),
        }
            .map(|shape| {
                let shape = if self.art_floor > 0.0 {
                    shape.at_least(ae::Vec2::splat(self.art_floor * self.canonical_size.y))
                } else {
                    shape
                };
                crate::authored_coverage::strike_region(&shape)
            });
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
