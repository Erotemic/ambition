//! The pure layout resolver.
//!
//! Depends on nothing but geometry and policy: no window, no rendering, no
//! touch input, no content, no provider. Given a display size, safe-area
//! insets, one profile, and whatever occupancy is currently published, it
//! answers where gameplay renders and where the subject should stay.

use ambition_platformer2d_core as ae;

use super::control_regions::resolve_control_regions;
use super::{
    AspectRatio, ControlFootprints, FixedAspectFit, GameplayPresentationProfile,
    GameplayViewportPolicy, NamedScreenRect, ResolvedGameplayPresentation, ScreenInsets,
    ScreenOcclusion, ScreenOcclusionPurpose, ScreenRect, SurroundRegion,
};

/// Pure input bundle for [`resolve_gameplay_presentation`].
pub struct GameplayPresentationInput<'a> {
    /// Physical display size in pixels.
    pub display_px: ae::Vec2,
    /// Platform safe-area insets. Zero when the host cannot supply them.
    pub safe_area_insets: ScreenInsets,
    pub profile: &'a GameplayPresentationProfile,
    /// Occupancy from GENERIC producers — anything that draws over the display
    /// without being placed by this resolver (HUD, dialogue, a contextual
    /// prompt), already resolved to display pixels.
    ///
    /// On-screen CONTROLS are deliberately not passed here: this resolver
    /// places them, so it derives their occupancy itself rather than being told
    /// about it. See [`ResolvedControlRegions::occlusions`].
    ///
    /// Order does not matter — the resolver sorts internally so the same set
    /// always composes the same region.
    ///
    /// [`ResolvedControlRegions::occlusions`]: super::ResolvedControlRegions::occlusions
    pub occlusions: &'a [ScreenOcclusion],
    /// What the on-screen controls need. Default (all `None`) places nothing,
    /// which is correct for a session with no virtual controls.
    pub control_footprints: ControlFootprints,
}

/// Resolve the gameplay presentation layout.
///
/// The subject-safe region is conceptually:
///
/// ```text
/// authored framing region
/// ∩ gameplay viewport
/// ∩ device safe area
/// − active critical occlusions
/// ```
pub fn resolve_gameplay_presentation(
    input: GameplayPresentationInput<'_>,
) -> ResolvedGameplayPresentation {
    let display_px = input.display_px.max(ae::Vec2::ONE);
    let display_rect = ScreenRect::from_min_size(ae::Vec2::ZERO, display_px);

    // Insets that would collapse the display are ignored rather than obeyed:
    // a bad platform report must not black out the game.
    let inset_rect = display_rect.inset(input.safe_area_insets);
    let display_safe_rect = if inset_rect.width() < 1.0 || inset_rect.height() < 1.0 {
        display_rect
    } else {
        inset_rect
    };

    let gameplay_rect = match input.profile.viewport {
        GameplayViewportPolicy::FullBleed => display_safe_rect,
        GameplayViewportPolicy::FixedAspect { aspect, fit } => {
            fit_fixed_aspect(display_safe_rect, aspect, fit)
        }
    };

    // The order is what makes the answer same-frame: footprints in, placement out, occupancy
    // derived from that placement. Nothing here consults where the controls were drawn LAST
    // frame, so there is no cycle to break with a delay.
    let surround = surround_rects(display_safe_rect, gameplay_rect);
    let controls = resolve_control_regions(
        display_safe_rect,
        gameplay_rect,
        &surround,
        input.control_footprints,
        input.profile.controls,
    );

    // Everything this layout was composed against: whatever the host collected
    // from generic UI occluders, plus the controls this resolve just placed.
    let mut occlusions = input.occlusions.to_vec();
    occlusions.extend(controls.occlusions.iter().copied());

    let soft_framing = input.profile.framing.profile();
    let subject_safe_rect = match soft_framing {
        None => gameplay_rect,
        Some(profile) => {
            let authored = profile
                .safe_region
                .resolve(gameplay_rect)
                .intersect(display_safe_rect);
            if input.profile.framing.consumes_occlusions() {
                let floor = (gameplay_rect.size()
                    * profile.min_region_fraction.max(ae::Vec2::ZERO))
                .min(authored.size());
                carve_occlusions(
                    authored,
                    &occlusions,
                    floor,
                    ScreenOcclusionPurpose::reserves_subject_space,
                )
            } else {
                authored
            }
        }
    };

    ResolvedGameplayPresentation {
        viewport: input.profile.viewport,
        display_rect,
        display_safe_rect,
        gameplay_rect,
        subject_safe_rect,
        subject_safe_region: subject_safe_rect.normalized_within(gameplay_rect),
        soft_framing,
        surround: input.profile.surround,
        hud: input.profile.hud,
        surround_rects: surround,
        controls,
        occlusions,
    }
}

/// Fit `aspect` inside `safe`, preserving the ratio exactly.
///
/// A display wider than the requested aspect pillarboxes; a narrower one
/// letterboxes. The result is always fully inside `safe`.
fn fit_fixed_aspect(safe: ScreenRect, aspect: AspectRatio, fit: FixedAspectFit) -> ScreenRect {
    let target = aspect.ratio();
    let safe_size = safe.size();
    if safe_size.x <= 0.0 || safe_size.y <= 0.0 {
        return safe;
    }
    let size = if safe_size.x / safe_size.y > target {
        // Wider than requested: height is the binding constraint.
        ae::Vec2::new(safe_size.y * target, safe_size.y)
    } else {
        ae::Vec2::new(safe_size.x, safe_size.x / target)
    };
    let slack = (safe_size - size).max(ae::Vec2::ZERO);
    let min = match fit {
        FixedAspectFit::Center => safe.min + slack * 0.5,
        FixedAspectFit::Top => ae::Vec2::new(safe.min.x + slack.x * 0.5, safe.min.y),
        FixedAspectFit::Bottom => ae::Vec2::new(safe.min.x + slack.x * 0.5, safe.min.y + slack.y),
    };
    ScreenRect::from_min_size(min, size)
}

/// Reduce `region` so it clears every occlusion that reserves subject space.
///
/// The public contract permits real rectangles, but the *product* stays one
/// rectangle: a region is what a camera deadzone can consume. Each occluder is
/// cleared by insetting whichever single side costs the least area, so a
/// corner thumbstick trims a corner-ward strip rather than an entire half of
/// the display.
///
/// Carving stops rather than shrinking the region below `floor` — dense
/// occupancy must degrade to "the subject may overlap a control", never to
/// "the camera pins the subject to a sliver".
/// `reserves` is the QUESTION being asked of each occluder, because there is
/// more than one: a camera asks whether the subject must stay clear, a text
/// panel asks whether reading must. They differ — see
/// [`ScreenOcclusionPurpose::reserves_reading_space`] — and passing the
/// predicate in keeps one carve rather than two that can drift.
pub(crate) fn carve_occlusions(
    region: ScreenRect,
    occlusions: &[ScreenOcclusion],
    floor: ae::Vec2,
    reserves: fn(ScreenOcclusionPurpose) -> bool,
) -> ScreenRect {
    let mut ordered: Vec<&ScreenOcclusion> = occlusions
        .iter()
        .filter(|occlusion| reserves(occlusion.purpose))
        .collect();
    // Stable composition: the same set of regions must always produce the same
    // result regardless of the order entities happened to be iterated in.
    //
    // The key must be COMPLETE, because carving is sequential and therefore
    // order-sensitive. Sorting on purpose plus `min` alone left two rectangles
    // that share a corner — two bottom-left controls of different sizes, say —
    // comparing equal; a stable sort then preserved ECS iteration order, and
    // the "order-independent" claim was false for exactly the case a corner
    // control cluster produces. `max` completes the rectangle, so two entries
    // can only tie now if they are geometrically identical, in which case
    // carving them in either order gives the same region.
    ordered.sort_by(|a, b| {
        a.purpose
            .cmp(&b.purpose)
            .then_with(|| a.rect.min.x.total_cmp(&b.rect.min.x))
            .then_with(|| a.rect.min.y.total_cmp(&b.rect.min.y))
            .then_with(|| a.rect.max.x.total_cmp(&b.rect.max.x))
            .then_with(|| a.rect.max.y.total_cmp(&b.rect.max.y))
    });

    let mut region = region;
    for occlusion in ordered {
        region = carve_one(region, occlusion.rect, floor);
    }
    region
}

fn carve_one(region: ScreenRect, occluder: ScreenRect, floor: ae::Vec2) -> ScreenRect {
    if occluder.is_empty() || !region.overlaps(occluder) {
        return region;
    }

    // How far each side must move inward to clear the occluder, and the area
    // that move costs.
    let size = region.size();
    let candidates = [
        (occluder.max.x - region.min.x, size.y, Side::Left),
        (region.max.x - occluder.min.x, size.y, Side::Right),
        (occluder.max.y - region.min.y, size.x, Side::Top),
        (region.max.y - occluder.min.y, size.x, Side::Bottom),
    ];
    // A side that would cut the region below the floor is no candidate: a
    // dearer side can still clear the occluder.
    candidates
        .into_iter()
        .filter(|(depth, ..)| *depth > 0.0)
        .map(|(depth, across, side)| (depth * across, move_side(region, side, depth)))
        .filter(|(_, carved)| carved.width() >= floor.x && carved.height() >= floor.y)
        .min_by(|(a, _), (b, _)| a.total_cmp(b))
        .map_or(region, |(_, carved)| carved)
}

/// The best rectangle for text in `region` that touches none of `taken`: at least
/// `least` in size, and then the largest, where width past a comfortable line and
/// height past a full box count for nothing. The first of two is the higher one.
pub(crate) fn widest_free_rect(region: ScreenRect, taken: &[ScreenRect], least: ae::Vec2) -> Option<ScreenRect> {
    const COMFORT: ae::Vec2 = ae::Vec2::new(620.0, 260.0);
    let edges = |low: f32, high: f32, of: fn(&ScreenRect) -> [f32; 2]| {
        let mut edges: Vec<f32> = taken.iter().flat_map(of).filter(|edge| *edge > low && *edge < high).chain([low, high]).collect();
        edges.sort_by(f32::total_cmp);
        edges
    };
    let xs = edges(region.min.x, region.max.x, |rect| [rect.min.x, rect.max.x]);
    let ys = edges(region.min.y, region.max.y, |rect| [rect.min.y, rect.max.y]);
    let mut best: Option<(f32, ScreenRect)> = None;
    for (top, min_y) in ys.iter().enumerate() {
        for (left, min_x) in xs.iter().enumerate() {
            for max_y in &ys[top + 1..] {
                for max_x in &xs[left + 1..] {
                    let rect = ScreenRect { min: ae::Vec2::new(*min_x, *min_y), max: ae::Vec2::new(*max_x, *max_y) };
                    if rect.size().cmplt(least).any() || taken.iter().any(|taken| taken.overlaps(rect)) {
                        continue;
                    }
                    let worth = rect.size().min(COMFORT).element_product();
                    if best.is_none_or(|(most, _)| worth > most) {
                        best = Some((worth, rect));
                    }
                }
            }
        }
    }
    best.map(|(_, rect)| rect)
}

/// `region` with one side moved inward by `depth`.
fn move_side(region: ScreenRect, side: Side, depth: f32) -> ScreenRect {
    let (mut min, mut max) = (region.min, region.max);
    match side {
        Side::Left => min.x += depth,
        Side::Right => max.x -= depth,
        Side::Top => min.y += depth,
        Side::Bottom => max.y -= depth,
    }
    ScreenRect { min, max }
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// The display regions left over outside the gameplay rectangle.
///
/// Left/right span the full safe height; top/bottom span only the gameplay
/// rectangle's width, so the four regions never overlap.
fn surround_rects(safe: ScreenRect, gameplay: ScreenRect) -> Vec<NamedScreenRect> {
    let mut out = Vec::new();
    let mut push = |region: SurroundRegion, rect: ScreenRect| {
        if rect.width() > 0.5 && rect.height() > 0.5 {
            out.push(NamedScreenRect { region, rect });
        }
    };

    push(
        SurroundRegion::Left,
        ScreenRect::from_corners(safe.min, ae::Vec2::new(gameplay.min.x, safe.max.y)),
    );
    push(
        SurroundRegion::Right,
        ScreenRect::from_corners(ae::Vec2::new(gameplay.max.x, safe.min.y), safe.max),
    );
    push(
        SurroundRegion::Top,
        ScreenRect::from_corners(
            ae::Vec2::new(gameplay.min.x, safe.min.y),
            ae::Vec2::new(gameplay.max.x, gameplay.min.y),
        ),
    );
    push(
        SurroundRegion::Bottom,
        ScreenRect::from_corners(
            ae::Vec2::new(gameplay.min.x, gameplay.max.y),
            ae::Vec2::new(gameplay.max.x, safe.max.y),
        ),
    );
    out
}
