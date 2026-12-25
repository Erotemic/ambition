//! A creature that cannot swim walks on the bed of the water it is in.

use super::*;
use ambition_body_seed::clusters::SeedActorMut;
use ambition_body_seed::{ActorBody, ActorClusterSeed};
use ambition_characters::actor::control::ActorControlFrame;
use ambition_entity_catalog::placements::CharacterBrain;

/// A pool 48 deep on a floor at 600, and a body that starts at its surface
/// and walks to the right for one second.
fn walk_in(water: bool) -> (ae::Vec2, bool, Option<ae::ResetCause>) {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let floor = ae::world::Block::solid("floor", ae::Vec2::new(0.0, 600.0), ae::Vec2::new(4000.0, 100.0));
    let mut world = ae::World::new("paddy", ae::Vec2::new(4000.0, 1000.0), ae::Vec2::ZERO, vec![floor]);
    if water {
        world.water_regions.push(ae::WaterRegion::new(
            ae::Aabb::new(ae::Vec2::new(2000.0, 576.0), ae::Vec2::new(600.0, 24.0)),
            ae::WaterKind::Clear,
            ae::WaterVolumeSpec::default(),
        ));
    }
    let mut seed = ActorClusterSeed::new(&sprite_content,
        "crab".to_string(),
        "Crab".to_string(),
        ae::Aabb::new(ae::Vec2::new(2000.0, 560.0), ae::Vec2::new(24.0, 15.0)),
        CharacterBrain::Passive,
        &[],
    );
    seed.kin.vel = ae::Vec2::ZERO;
    seed.surface.gravity_scale = 1.0;
    seed.body = ActorBody::from_abilities(ae::AbilitySet::classic_actor(), false, seed.kin.size());
    let mut model = ambition_platformer2d_core::movement::MotionModel::default();
    let mut combat = ambition_characters::actor::BodyCombat::default();
    let mut control = ActorControlFrame::neutral();
    control.locomotion.x = 1.0;
    let mut reset = None;
    let mut em = seed.as_actor_mut();
    for _ in 0..60 {
        let (_, events) = em.update(
            &world,
            1.0 / 60.0,
            false,
            control,
            &mut model,
            ae::MotionFrame::from_direction(ae::Vec2::Y, ae::GRAVITY),
            None,
            ambition_combat::feel::FeelTuning::default().hitstun_control_scale,
            None,
            &mut combat,
            false,
            false,
            ae::BodyContactField::NONE,
            None,
        );
        reset = reset.or(events.reset);
    }
    (em.kin.pos, em.ground.on_ground, reset)
}

#[test]
fn a_creature_that_cannot_swim_wades() {
    let (dry, on_ground, _) = walk_in(false);
    assert!(on_ground && dry.x > 2040.0, "the control walks on the floor: {dry}");
    let (wet, on_ground, reset) = walk_in(true);
    assert!(on_ground, "it hangs at {wet}");
    assert!((wet - dry).length() < 1.0, "in water it is at {wet}, on dry ground at {dry}");
    assert_eq!(reset, None);
}
