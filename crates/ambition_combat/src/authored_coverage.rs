//! ONE AUTHORITY FOR WHERE A MOVE HITS: the region the brain admits a swing
//! by is the region the strike will occupy.
//!
//! The strike spawn (`moveset::spawn_strike_volumes`) prefers, for every
//! sprite-sourced volume, the sprite's authored hit polygon for the move's clip
//! (`AuthoredAttackVolumeResolver`, placed by the feet pixel and the drawn
//! scale), and falls back to the RON shape. `MoveSpec::frame_data` knows only
//! the RON shape. Measured 2026-10-30 (pointed vs pugnacious, rung 9, three
//! runs): `polygon_air_forward`'s RON box sat at y 131..165 while its live
//! hitbox sat at y 79..125 — the brain admitted by one map and the body swung
//! by another, and `inside` whiffs were the result.
//!
//! This module derives the kit's coverage by the SAME per-volume rule, from
//! the same resolver, so the two cannot disagree. The caller supplies the
//! resolver as a closure over the body it already holds (character, size,
//! drawn quad, art floor); this module names none of them.
//!
//! [`strike_region`] is the ONE rule that turns a drawn hit polygon into the
//! region that hits. The spawn and the brain both call it.

use ambition_entity_catalog::{MoveCoverage, MoveSpec, WindowTag};
use ambition_platformer2d_core as ae;

/// The region an authored hit polygon strikes: the polygon and the body
/// centre it grows from, hulled (body-local, so the root is the origin).
///
/// The art draws the blade, the staff tip or the fist; it does not draw the
/// arm that joins it to the body. Without the root a foe that stands against
/// the attacker is inside the swing but outside the drawn tip, and is not
/// hit (Jon, playtest 2026-10-31: Alice's jab and up tilt passed over a
/// pointed polygon that nearly overlapped her). Every character's every
/// art-drawn strike takes this rule; no move opts out.
pub fn strike_region(authored: &ae::CombatVolume) -> ae::CombatVolume {
    authored.reaching_back_to(ae::Vec2::ZERO)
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
    use ambition_entity_catalog::{VolumeGeometry, VolumeReaction};
    let clip = spec.clip.clip.as_str();
    let region = |volume: &ae::CombatVolume| {
        let b = strike_region(volume).bounds();
        MoveCoverage { min: (b.min.x, b.min.y), max: (b.max.x, b.max.y) }
    };
    spec.windows
        .iter()
        .enumerate()
        .filter(|(index, w)| matches!(w.tag, WindowTag::Active) && keep(*index))
        .map(|(_, w)| w)
        .flat_map(|w| {
            let strikes = w
                .volumes
                .iter()
                .filter(|v| !matches!(v.reaction, Some(VolumeReaction::Windbox(_))))
                .filter_map(move |v| match v.geometry_source() {
                    VolumeGeometry::Moveset => Some(v.shape.coverage_box()),
                    VolumeGeometry::Sprite => match resolve(clip, spec.clip_phase_at(w.start_s)) {
                        ae::SampledVolume::Shape(volume) => Some(region(&volume)),
                        ae::SampledVolume::Empty => None,
                        ae::SampledVolume::Unauthored => Some(v.shape.coverage_box()),
                    },
                });
            let captures = w
                .sustain_effect
                .iter()
                .filter(|effect| effect.key == ambition_entity_catalog::smash_capture::CAPTURE_ATTEMPT)
                .filter_map(|effect| effect.params.hydrate::<ambition_entity_catalog::smash_capture::CaptureAttemptParams>().ok())
                .map(|params| {
                    let (min, max) = params.coverage();
                    MoveCoverage { min, max }
                });
            strikes.chain(captures)
        })
        .reduce(|a, b| MoveCoverage {
            min: (a.min.0.min(b.min.0), a.min.1.min(b.min.1)),
            max: (a.max.0.max(b.max.0), a.max.1.max(b.max.1)),
        })
}

/// Rewrite a kit candidate's region and reach from [`authored_coverage_of`].
/// Reach is the far side of the region along facing, as `frame_data` defines
/// it, so a hull that ends short of its RON box shortens the admission
/// exactly as far. A move whose every hittable sample is authored empty and
/// which captures nothing is left no region and no reach: it hits nothing on
/// this body.
pub fn apply_authored_coverage(
    frames: &mut ambition_entity_catalog::MoveFrameData,
    spec: &MoveSpec,
    resolve: &dyn Fn(&str, ambition_entity_catalog::ClipPhase) -> ae::SampledVolume,
) {
    let coverage = authored_coverage_of(spec, resolve);
    frames.reach = coverage.map_or(0.0, |coverage| coverage.max.0.max(0.0));
    frames.coverage = coverage;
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
