//! Resolve attack geometry in the body's frame. Live strikes use the shape.
//! Tactical queries can use its bounds.

use ambition_characters::actor::character_catalog::CharacterCatalog;
use ambition_entity_catalog::{ClipPhase, HitVolume, MoveContactRegion, MoveCoverage, MoveFrameData, MoveSpec, MoveWindow, VolumeGeometry, VolumeShape, WindowTag};
use ambition_platformer2d_core as ae;
use ae::AabbExt;

use crate::authored_volumes::AuthoredAttackVolumeResolver;

/// Make the physical volume in canonical body axes. Apply the facing once.
pub(crate) fn local_volume(shape: &VolumeShape, facing: f32) -> ae::CombatVolume {
    let volume = match *shape {
        VolumeShape::Rect { offset, half_extents } =>
            ae::CombatVolume::aabb(ae::Aabb::new(offset.into(), half_extents.into())),
        VolumeShape::Circle { offset, radius } => ae::CombatVolume::circle(offset.into(), radius),
    };
    volume.place_body_local(ae::Vec2::ZERO, facing, ae::Vec2::Y)
}

/// Select clip geometry for a body at its draw scale and under its combat rules.
pub struct BodyStrikeGeometry<'a> {
    catalog: &'a CharacterCatalog,
    authored: &'a AuthoredAttackVolumeResolver,
    character: Option<&'a str>,
    canonical_size: ae::Vec2,
    drawn_quad: Option<ae::Vec2>,
    art_floor: f32,
}

impl<'a> BodyStrikeGeometry<'a> {
    pub fn new(
        catalog: &'a CharacterCatalog,
        authored: &'a AuthoredAttackVolumeResolver,
        character: Option<&'a str>,
        canonical_size: ae::Vec2,
        drawn_quad: Option<ae::Vec2>,
        art_floor: f32,
    ) -> Self {
        Self { catalog, authored, character, canonical_size, drawn_quad, art_floor }
    }

    fn sample(&self, clip: &str, phase: ClipPhase) -> ae::SampledVolume {
        self.authored
            .resolve(self.catalog, self.character, clip, self.canonical_size, self.drawn_quad, Some(phase))
            .map(|volume| {
                if self.art_floor > 0.0 {
                    volume.at_least(ae::Vec2::splat(self.art_floor * self.canonical_size.y))
                } else {
                    volume
                }
            })
    }

    pub(crate) fn sprite_strike(
        &self,
        spec: &MoveSpec,
        window: &MoveWindow,
        volume: &HitVolume,
    ) -> ae::SampledVolume {
        sprite_strike(spec, window, volume, &|clip, phase| self.sample(clip, phase))
    }

    pub(crate) fn reach(&self, spec: &MoveSpec) -> f32 {
        authored_coverage_of(spec, &|clip, phase| self.sample(clip, phase))
            .map_or(0.0, |bounds| bounds.max.0.max(0.0))
    }

    pub fn apply_coverage(&self, frames: &mut MoveFrameData, spec: &MoveSpec) {
        let uses_sprite = spec.windows.iter().any(|window| {
            window.tag == WindowTag::Active && window.volumes.iter()
                .any(|volume| volume.geometry_source() == VolumeGeometry::Sprite)
        });
        if uses_sprite {
            apply_authored_coverage(frames, spec, &|clip, phase| self.sample(clip, phase));
        }
    }

    /// Find the first possible contact as a target moves through the active windows.
    /// Position, velocity, and half-extents use the attack's facing frame.
    /// The target moves at constant velocity. Each volume uses its bounds.
    pub(crate) fn contact_time(
        &self,
        spec: &MoveSpec,
        elapsed_s: f32,
        search_s: std::ops::RangeInclusive<f32>,
        target_center: ae::Vec2,
        target_velocity: ae::Vec2,
        target_half_extent: ae::Vec2,
    ) -> Option<f32> {
        let resolve = |window: &MoveWindow, volume: &HitVolume| {
            strike_bounds(spec, window, volume, &|clip, phase| self.sample(clip, phase))
        };
        spec.windows
            .iter()
            .filter(|window| window.start_s - elapsed_s <= *search_s.end()
                && window.end_s - elapsed_s > *search_s.start())
            .flat_map(|window| window.contact_regions(&resolve))
            .filter_map(|region| {
                let centers = ae::Aabb {
                    min: region.bounds.min.into(),
                    max: region.bounds.max.into(),
                }
                .contact_centers(target_half_extent);
                let contact = ae::geometry::aabb_line_interval(target_center, target_velocity, centers)?;
                let time = search_s.start().max(region.start_s - elapsed_s).max(contact.enter);
                (time <= *search_s.end() && time < region.end_s - elapsed_s && time <= contact.exit)
                    .then_some(time)
            })
            .min_by(f32::total_cmp)
    }
}

/// Include the root so the strike covers the gap from the body to the limb or weapon.
fn sprite_strike(
    spec: &MoveSpec,
    window: &MoveWindow,
    volume: &HitVolume,
    resolve: &dyn Fn(&str, ClipPhase) -> ae::SampledVolume,
) -> ae::SampledVolume {
    if volume.geometry_source() == VolumeGeometry::Sprite {
        resolve(&spec.clip.clip, spec.clip_phase_at(window.start_s))
            .map(|shape| shape.reaching_back_to(ae::Vec2::ZERO))
    } else {
        ae::SampledVolume::Unauthored
    }
}

/// The body-local region (facing `+x`, `+y` toward the feet) this move's
/// Active hittable volumes and captures will occupy on this body, by the
/// strike spawn's own rule. `resolve(clip, phase)` answers a sprite-sourced
/// volume ([`HitVolume::geometry_source`]) at the source clip phase of its
/// window's entry, as the live strike samples it: a shape is that shape's
/// strike region, an authored empty sample contributes nothing, and
/// `Unauthored` (the sheet has no row for the clip) leaves the RON shape. A
/// moveset-sourced volume is its RON shape. Captures and windboxes are read as
/// [`MoveSpec::frame_data`] reads them: a capture's region joins, a windbox
/// is push coverage and not here. `None` when nothing hittable remains,
/// which the scorer reads as "no region", never as "cannot miss".
///
/// [`HitVolume::geometry_source`]: ambition_entity_catalog::HitVolume::geometry_source
pub fn authored_coverage_of(
    spec: &MoveSpec,
    resolve: &dyn Fn(&str, ambition_entity_catalog::ClipPhase) -> ae::SampledVolume,
) -> Option<MoveCoverage> {
    authored_coverage_over(spec, resolve, |_| true)
}

/// [`authored_coverage_of`] over the Active windows `keep` admits, by window
/// index. The witness of this module compares the FIRST Active window alone
/// against the volumes the body spawns when that window opens.
pub fn authored_coverage_over(
    spec: &MoveSpec,
    resolve: &dyn Fn(&str, ambition_entity_catalog::ClipPhase) -> ae::SampledVolume,
    keep: impl Fn(usize) -> bool,
) -> Option<MoveCoverage> {
    let bounds = |window: &MoveWindow, volume: &HitVolume| strike_bounds(spec, window, volume, resolve);
    spec.windows
        .iter()
        .enumerate()
        .filter(|(index, w)| matches!(w.tag, WindowTag::Active) && keep(*index))
        .flat_map(|(_, window)| window.contact_regions(&bounds))
        .map(|region| region.bounds)
        .reduce(MoveCoverage::union)
}

fn strike_bounds(
    spec: &MoveSpec,
    window: &MoveWindow,
    volume: &HitVolume,
    resolve: &dyn Fn(&str, ClipPhase) -> ae::SampledVolume,
) -> Option<MoveCoverage> {
    match sprite_strike(spec, window, volume, resolve) {
        ae::SampledVolume::Shape(volume) => {
            let bounds = volume.bounds();
            Some(MoveCoverage { min: bounds.min.into(), max: bounds.max.into() })
        }
        ae::SampledVolume::Empty => None,
        ae::SampledVolume::Unauthored => Some(volume.shape.coverage_box()),
    }
}

/// Rewrite a kit candidate's region and reach from [`authored_coverage_of`].
/// Reach is the far side of the region along facing, as `frame_data` defines
/// it, so a hull that ends short of its RON box shortens the admission
/// exactly as far. A move whose every hittable sample is authored empty and
/// which captures nothing is left no region and no reach: it hits nothing on
/// this body.
fn apply_authored_coverage(
    frames: &mut ambition_entity_catalog::MoveFrameData,
    spec: &MoveSpec,
    resolve: &dyn Fn(&str, ambition_entity_catalog::ClipPhase) -> ae::SampledVolume,
) {
    let bounds = |window: &MoveWindow, volume: &HitVolume| strike_bounds(spec, window, volume, resolve);
    let regions: std::sync::Arc<[MoveContactRegion]> = spec.windows.iter()
        .flat_map(|window| window.contact_regions(&bounds)).collect();
    let coverage = regions.iter().map(|region| region.bounds).reduce(MoveCoverage::union);
    frames.reach = coverage.map_or(0.0, |coverage| coverage.max.0.max(0.0));
    frames.coverage = coverage;
    frames.contact_regions = regions;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec_with_one_blade() -> MoveSpec {
        let mut spec = ambition_characters::moveset_prefabs::simple_melee(&Default::default());
        spec.id = "blade".to_string();
        spec.clip.clip = "attack_side".to_string();
        for window in &mut spec.windows {
            for volume in &mut window.volumes {
                volume.vfx = Some("slash_arc".to_string());
                volume.geometry = ambition_entity_catalog::VolumeGeometry::Sprite;
            }
        }
        spec
    }

    /// The authored hull, when the sheet has one, REPLACES the RON box for a
    /// sprite-sourced volume and reaches back to the body centre; without a row
    /// the RON box stands.
    #[test]
    fn the_authored_hull_replaces_the_ron_box_only_where_the_sheet_has_a_row() {
        let spec = spec_with_one_blade();
        let ron = spec.frame_data().coverage.expect("the prefab authors a strike");
        let hull = ae::CombatVolume::aabb(ae::Aabb::new(ae::Vec2::new(40.0, -30.0), ae::Vec2::new(10.0, 5.0)));
        let with_row = authored_coverage_of(&spec, &|clip, _| (clip == "attack_side").then(|| hull.clone()).into())
            .expect("a region");
        assert_eq!((with_row.min, with_row.max), ((0.0, -35.0), (50.0, 0.0)));
        assert_ne!((with_row.min, with_row.max), (ron.min, ron.max));
        let without = authored_coverage_of(&spec, &|_, _| ae::SampledVolume::Unauthored).expect("a region");
        assert_eq!((without.min, without.max), (ron.min, ron.max));
    }


    /// Reach follows the region's far side, as `frame_data` defines reach; an
    /// all-empty move has neither.
    #[test]
    fn reach_follows_the_authored_region() {
        let spec = spec_with_one_blade();
        let mut frames = spec.frame_data();
        let hull = ae::CombatVolume::aabb(ae::Aabb::new(ae::Vec2::new(40.0, -30.0), ae::Vec2::new(10.0, 5.0)));
        apply_authored_coverage(&mut frames, &spec, &|_, _| ae::SampledVolume::Shape(hull.clone()));
        assert_eq!(frames.reach, 50.0);
        assert_eq!(frames.coverage.map(|c| c.max.0), Some(50.0));

        apply_authored_coverage(&mut frames, &spec, &|_, _| ae::SampledVolume::Empty);
        assert_eq!(frames.reach, 0.0, "an authored empty sample strikes nothing");
        assert!(frames.coverage.is_none(), "and leaves no region, never a fallback box");
    }
}
