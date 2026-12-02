//! A split screen draws each drawing that is placed against a camera (the
//! parallax panels, the motes in the air, a backdrop of live cells) once for
//! each view, and places each against its own view's camera, by the code that
//! draws it in one view (`ambition_render::rendering::per_view`). The room's
//! static signs are copied for each view by the same mirror.

use bevy::prelude::*;

use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::render::rendering::{view_follower_reports, ViewFollowerReport, ViewSights};
use ambition_platformer2d::sim_view::PresentedForView;

/// A room with each kind: a parallax theme, a theme with motes and a backdrop
/// row of `data/cell_fields.ron`. It is 2400 wide, so two players at its ends
/// have cameras far apart.
const ROOM: &str = "automaton_life";

/// The kinds placed against a camera that this room must draw. A kind that is
/// not drawn makes the check of the other kinds a check of nothing.
const KINDS: [&str; 3] = ["ParallaxLayerVisual", "AmbientMote", "CellBackdrop"];

/// Every kind the census counts here: the room's static signs too. A sign is
/// placed at its anchor in the world, not against a camera, so it is not in
/// the check of which camera a drawing is near.
const COUNTED: [&str; 4] = ["ParallaxLayerVisual", "AmbientMote", "CellBackdrop", "WorldLabel"];

fn reports(app: &mut App) -> Vec<ViewFollowerReport> {
    view_follower_reports(app.world_mut())
}

fn report<'a>(reports: &'a [ViewFollowerReport], kind: &str) -> &'a ViewFollowerReport {
    reports
        .iter()
        .find(|report| report.kind.rsplit("::").next() == Some(kind))
        .unwrap_or_else(|| panic!("{kind} is not registered to follow each view: {reports:#?}"))
}

/// The views in id order and the center of each one's camera.
fn sight_centers(app: &App) -> Vec<(Entity, Vec2)> {
    let sights = app.world().resource::<ViewSights>();
    sights.sights().map(|sight| (sight.view, sight.center)).collect()
}

/// Each drawn follower, as (its kind, the view it is drawn for, where it is).
fn drawn(app: &mut App) -> Vec<(&'static str, Entity, Vec2)> {
    use ambition_platformer2d::render::rendering::ambient_motes::AmbientMote;
    use ambition_platformer2d::render::rendering::ParallaxLayerVisual;
    let world = app.world_mut();
    let mut query = world.query::<(
        &PresentedForView,
        &Transform,
        &InheritedVisibility,
        Has<ParallaxLayerVisual>,
        Has<AmbientMote>,
        Has<ambition_content::presentation::cell_fields::CellBackdrop>,
    )>();
    query
        .iter(world)
        .filter(|(.., shown, _, _, _)| shown.get())
        .filter_map(|(key, transform, _, parallax, mote, backdrop)| {
            let kind = if parallax {
                "ParallaxLayerVisual"
            } else if mote {
                "AmbientMote"
            } else if backdrop {
                "CellBackdrop"
            } else {
                return None;
            };
            Some((kind, key.0, transform.translation.truncate()))
        })
        .collect()
}

/// One view, then a split of the same room with its two cameras far apart:
///
/// - One view draws each source itself and makes no copy.
/// - Two views that frame one room draw one copy of each source.
/// - Each drawing is nearer its own view's camera than the other's. Before
///   `per_view`, the motes and the cell backdrop went with the first camera
///   only, and the second view drew them around the first player.
#[test]
fn a_split_draws_each_follower_for_each_view_against_its_own_camera() {
    let host = crate::shell_host_rendered::rendered_app_in_room(ambition_app::app::VisibleRenderMode::NoWindow, Some(ROOM));
    let (mut app, pads) = crate::local_play_modes::two_pad_session(host);
    for _ in 0..30 {
        app.update();
    }

    let one = reports(&mut app);
    for kind in COUNTED {
        let report = report(&one, kind);
        assert!(report.sources > 0, "{ROOM} draws no {kind}, so this test checks nothing of it: {one:#?}");
        assert_eq!(report.copies, 0, "one view copies no {kind}");
        assert!(report.problems.is_empty(), "one view: {:#?}", report.problems);
    }

    crate::local_play_modes::open_split(&mut app, &pads);
    let bodies = [crate::local_play_modes::the_primary(&mut app), crate::local_play_modes::seat_one_bodies(&mut app)[0]];
    let at = app.world().get::<ae::BodyKinematics>(bodies[0]).expect("a body").pos;
    crate::alices_reading_reaches_bob::put_body_at(&mut app, bodies[0], ae::Vec2::new(160.0, at.y));
    crate::alices_reading_reaches_bob::put_body_at(&mut app, bodies[1], ae::Vec2::new(2240.0, at.y));
    for _ in 0..60 {
        app.update();
    }

    let centers = sight_centers(&app);
    assert_eq!(centers.len(), 2, "two views, each with a camera: {centers:?}");
    let apart = centers[0].1.distance(centers[1].1);
    assert!(apart > 900.0, "the two cameras are {apart} apart, too near to tell their drawings apart: {centers:?}");

    let two = reports(&mut app);
    for kind in COUNTED {
        let report = report(&two, kind);
        assert_eq!(report.copies, report.sources, "each {kind} has one copy for the second view: {report:#?}");
        assert!(report.problems.is_empty(), "two views: {:#?}", report.problems);
    }

    let drawn = drawn(&mut app);
    for kind in KINDS {
        for (view, _) in &centers {
            assert!(
                drawn.iter().any(|(drawn_kind, drawn_view, _)| *drawn_kind == kind && drawn_view == view),
                "the view {view:?} shows no {kind}"
            );
        }
    }
    let strays: Vec<_> = drawn
        .iter()
        .filter(|(_, view, at)| {
            let own = centers.iter().find(|(center_view, _)| center_view == view).map(|(_, center)| at.distance(*center));
            let other = centers.iter().find(|(center_view, _)| center_view != view).map(|(_, center)| at.distance(*center));
            own.zip(other).is_none_or(|(own, other)| own >= other)
        })
        .collect();
    assert!(strays.is_empty(), "drawn nearer the other view's camera than their own (cameras {centers:?}): {strays:#?}");
}
