//! Every character in the shipped host stays inside a plain room.
//!
//! Sanic's surface-momentum policy had no horizontal collision on its riding arm for the whole
//! life of the project, and nothing noticed, because the only level it was ever played in was a
//! hand-authored chain course with nothing to run into. Put him in a room with walls and he ran
//! out of it and fell forever.
//!
//! The instrument is embarrassingly cheap: put the character in a box, hold a
//! direction, check it is still in the box. `ambition_platformer2d_core` owns the
//! probe so a game embedding this engine can run it over its own cast; this
//! test is the half that knows the POPULATION — every character the shipped
//! host registers, which is where a provider's new cast member arrives.
//!
//! ## Why the prepared registry
//!
//! A worn body's policy is its prepared definition's
//! (`motion_model_spec_for_character`), and the barrier prepares every catalog
//! row (AP30). Probing the catalog would test the fold's input rather than the
//! decision.

use ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog;
use ambition_platformer2d::characters::prepared::PreparedCharacterRegistry;
use ambition_platformer2d::engine_core::movement::containment::{
    probe_containment, walled_box, ContainmentProbe,
};
use ambition_platformer2d::engine_core::{Aabb, LocalAxes, Vec2};
use ambition_app::app::{build_visible_app_with, VisibleRenderMode};

const ROOM: Vec2 = Vec2::new(960.0, 540.0);
const WALL_PX: f32 = 16.0;

#[test]
fn no_registered_character_can_leave_a_plain_walled_room() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
    let mut app = build_visible_app_with(VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    // What `App::run` does before the first update, so the barrier closes on
    // the road production takes.
    app.finish();
    app.cleanup();
    app.update();
    let catalog = app.world().resource::<CharacterCatalog>();
    let registry = app.world().resource::<PreparedCharacterRegistry>();
    let world = walled_box(ROOM, WALL_PX);
    let bounds = Aabb {
        min: Vec2::ZERO,
        max: ROOM,
    };

    // Sorted, so a failure names the same character on every run and the
    // population is not at the mercy of map iteration order.
    let mut ids: Vec<&String> = catalog.iter().map(|(id, _)| id).collect();
    ids.sort();
    assert!(
        !ids.is_empty(),
        "the shipped host registered no characters at all, so this is probing \
         an empty population and would pass forever"
    );

    // The probe's inputs are the motion spec and the body size; characters
    // that share both share one probe, and a failure names all of them.
    let mut groups: Vec<(ambition_platformer2d::engine_core::MotionModelSpec, Option<Vec2>, Vec<&String>)> = Vec::new();
    let mut sized = 0usize;
    for id in &ids {
        let spec = ambition_platformer2d::actors::avatar::motion_model_spec_for_character(
            Some(registry),
            id,
        );
        // The character's OWN body, not a generic one.
        //
        // `None` for a character whose sheet publishes no body metrics — the
        // probe falls back to the engine default rather than inventing a size,
        // and the count below keeps that from quietly becoming everybody.
        let body = ambition_platformer2d::assets::character_sprites::sprite_body_collision_for_character_id_in(&sprite_content,
            &Default::default(),
            catalog,
            id,
            Vec2::new(28.0, 44.0),
        )
        .map(|collision| collision.collision);
        if body.is_some() {
            sized += 1;
        }
        match groups.iter_mut().find(|(other, size, _)| *other == spec && *size == body) {
            Some((.., members)) => members.push(id),
            None => groups.push((spec, body, vec![id])),
        }
    }
    let mut escapes = Vec::new();
    let (mut steps_run, mut at_rest) = (0usize, 0usize);
    for (spec, body, members) in &groups {
        // BOTH directions.
        for (label, axes) in [
            ("right", LocalAxes::new(1.0, 0.0)),
            ("left", LocalAxes::new(-1.0, 0.0)),
        ] {
            let probe = match body {
                Some(size) => ContainmentProbe::holding(axes).with_body_size(*size),
                None => ContainmentProbe::holding(axes),
            };
            let outcome = probe_containment(&world, *spec, world.spawn, bounds, probe);
            steps_run += outcome.steps_run;
            at_rest += usize::from(outcome.steps_run < probe.steps);
            if !outcome.contained() {
                escapes.push(format!(
                    "{members:?} holding {label}: left the room by {:.0}px (ended at \
                     {:?})",
                    outcome.max_escape_px, outcome.final_pos
                ));
            }
        }
    }

    eprintln!(
        "[containment] {} characters in {} distinct probes x 2 directions ({sized} with authored body \
         sizes, the rest on the engine default); {at_rest} came to rest early, {steps_run} steps run",
        ids.len(),
        groups.len()
    );
    assert!(
        sized * 2 > ids.len(),
        "only {sized} of {} characters resolved an authored body size, so this \
         is mostly probing the default box and the row's claim about \
         character-level containment would be hollow",
        ids.len()
    );
    assert!(
        escapes.is_empty(),
        "{} of {} characters can walk out of a plain walled room:\n  {}\n\n\
         A character that cannot be contained by four solid blocks cannot be \
         played in any level the LDtk importer produces — the room is not the \
         problem, the movement policy is.",
        escapes.len(),
        ids.len() * 2,
        escapes.join("\n  ")
    );
}
