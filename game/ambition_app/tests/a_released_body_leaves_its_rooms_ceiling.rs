//! A room's withheld verbs bind the bodies the players drive there, a
//! possessed actor included, and only while it is driven
//! (`docs/planning/engine/actor-effects-and-modifier-composition.md`,
//! "Withdraw a situational capability when control leaves its body").
//!
//! In Hobford Lane, which withholds `dash`, two seats each possess an actor
//! whose authored kit dashes. Seat A releases its actor: the room's term
//! leaves that body and `dash` returns, while an independent ceiling on the
//! same body stays, and seat B's actor and seat A's home body stay
//! restricted. Seat A then possesses it again and the term returns. The run
//! is under the sync test, so every tick across both handoffs is also
//! resimulated.

#![cfg(feature = "rl_sim")]

use ambition_app::{AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::actors::control::possession::PossessionState;
use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
use ambition_platformer2d::combat::components::FeatureId;
use ambition_platformer2d::dev_tools::dev_tools::{ActiveEditableAbilityMask, EditableAbilitySet};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::engine_core::{
    AbilityBase, AbilityContribution, AbilityContributions, AbilitySet, BodyAbilities, BodyKinematics,
};
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::{Entity, World};

const ROOM: &str = "intro_hobford_lane";
const ROOM_TERM: &str = "room.withheld_verbs";
/// Another source's ceiling on the released body, which the release must
/// leave alone. Hobford Lane does not withhold `crouch`.
const OTHER_TERM: &str = "test.independent_ceiling";

fn gesture() -> ae::ControlFrame {
    ae::ControlFrame {
        axis_y: 1.0,
        interact_held: true,
        ..Default::default()
    }
}

fn step(sim: &mut Platformer2dSimHarness, a: ae::ControlFrame, b: ae::ControlFrame) {
    sim.drive_seat(1, b);
    sim.step_frame(a);
}

fn feature(world: &mut World, id: &str) -> Entity {
    let mut q = world.query::<(Entity, &FeatureId)>();
    q.iter(world).find(|(_, f)| f.as_str() == id).map(|(e, _)| e).unwrap()
}

fn possessed(sim: &Platformer2dSimHarness, slot: PlayerSlot) -> Option<Entity> {
    sim.world().resource::<PossessionState>().get(slot).possessed
}

fn verbs(sim: &Platformer2dSimHarness, body: Entity) -> AbilitySet {
    sim.world().get::<BodyAbilities>(body).unwrap().abilities
}

fn room_term(sim: &Platformer2dSimHarness, body: Entity) -> Option<AbilityContribution> {
    sim.world().get::<AbilityContributions>(body).unwrap().get(ROOM_TERM)
}

#[test]
fn a_released_body_leaves_its_rooms_ceiling_and_takes_it_again() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
    let options = crate::common::fixed_60hz_room_options(ROOM)
        .with_fixed_tick(true)
        .with_sync_test_rollback_settings(4, 10)
        .with_rollback_players(2);
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("Hobford Lane boots");
    // The developer's access grant lifts a room's access ceiling. The sync
    // test's timeline refuses a mechanical edit, so the admitted mask is set
    // with the editor's before the baseline is taken.
    sim.world_mut().resource_mut::<EditableAbilitySet>().unlock_all_abilities = false;
    sim.world_mut().resource_mut::<ActiveEditableAbilityMask>().unlock_all_abilities = false;
    let home_a = {
        let world = sim.world_mut();
        world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap()
    };
    for _ in 0..5 {
        step(&mut sim, Default::default(), Default::default());
    }
    assert!(
        sim.world().get::<AbilityContributions>(home_a).unwrap().get("dev.all_abilities").is_none(),
        "setup: the developer's grant is withdrawn"
    );
    let home_b = crate::a_home_body_is_built_for_a_seat::build_a_home_body(&sprite_content, &mut sim, PlayerSlot(1), ());
    // Mid-lane: near the spawn, a released home body drifted into the
    // lane's west exit and changed rooms.
    let spawn = sim.world().get::<BodyKinematics>(home_a).unwrap().pos;
    let start = spawn + ae::Vec2::new(480.0, 0.0);
    sim.teleport_player((start.x, start.y));
    sim.world_mut().get_mut::<BodyKinematics>(home_b).unwrap().pos = start + ae::Vec2::new(600.0, 0.0);
    for (id, offset) in [("seat_a_target", 30.0), ("seat_b_target", 630.0)] {
        sim.spawn_enemy_character_at(
            id,
            id,
            (start.x + offset, start.y),
            (14.0, 23.0),
            CharacterBrain::Passive,
            "perfect_cellular_automaton",
        );
    }
    let [target_a, target_b] = ["seat_a_target", "seat_b_target"].map(|id| feature(sim.world_mut(), id));
    // The lane's cast walks up to the player and would be the nearer body to
    // possess; everyone stands where they are.
    let actors: Vec<Entity> = {
        let world = sim.world_mut();
        world
            .query_filtered::<Entity, (bevy::prelude::With<FeatureId>, bevy::prelude::With<ambition_platformer2d::characters::brain::Brain>)>()
            .iter(world)
            .collect()
    };
    for actor in actors {
        sim.world_mut()
            .entity_mut(actor)
            .insert(ambition_platformer2d::characters::brain::Brain::stand_still());
    }
    for target in [target_a, target_b] {
        let base = sim.world().get::<AbilityBase>(target).unwrap().abilities;
        assert!(base.dash && base.crouch, "the target's own kit dashes and crouches: {base:?}");
    }
    // Written before the baseline: the sync test refuses a mutation inside it.
    sim.world_mut().get_mut::<AbilityContributions>(target_a).unwrap().set(
        OTHER_TERM,
        AbilityContribution::Ceiling(AbilitySet::all_but_listed("crouch").unwrap()),
    );
    sim.rebase_rollback_history().expect("setup enters the rollback baseline");
    let loads_before = sim.rollback_execution_stats().map_or(0, |stats| stats.lifetime_load_runs);

    for _ in 0..150 {
        step(&mut sim, gesture(), gesture());
    }
    assert_eq!(possessed(&sim, PlayerSlot::PRIMARY), Some(target_a));
    assert_eq!(possessed(&sim, PlayerSlot(1)), Some(target_b));
    for _ in 0..5 {
        step(&mut sim, Default::default(), Default::default());
    }
    for target in [target_a, target_b] {
        assert!(
            matches!(room_term(&sim, target), Some(AbilityContribution::AccessCeiling(_))),
            "a driven actor takes the room's ceiling"
        );
        assert!(!verbs(&sim, target).dash, "the room withholds the driven actor's dash");
    }
    assert!(!verbs(&sim, target_a).crouch);

    // Seat A releases; seat B keeps its actor.
    step(&mut sim, gesture(), Default::default());
    for _ in 0..5 {
        step(&mut sim, Default::default(), Default::default());
    }
    assert_eq!(possessed(&sim, PlayerSlot::PRIMARY), None);
    assert!(sim.world().get::<DrivingParticipant>(target_a).is_none());
    assert_eq!(sim.world().get::<DrivingParticipant>(home_a).unwrap().0, PlayerSlot::PRIMARY);
    assert_eq!(room_term(&sim, target_a), None, "the released actor's room term is withdrawn");
    let released = verbs(&sim, target_a);
    assert!(released.dash, "the released actor dashes again");
    assert!(!released.crouch, "the release left another source's ceiling in place");
    assert!(
        sim.world().get::<AbilityContributions>(target_a).unwrap().get(OTHER_TERM).is_some()
    );
    assert_eq!(possessed(&sim, PlayerSlot(1)), Some(target_b));
    assert!(room_term(&sim, target_b).is_some() && !verbs(&sim, target_b).dash, "seat B's actor stays restricted");
    assert!(room_term(&sim, home_a).is_some() && !verbs(&sim, home_a).dash, "the returned home body is restricted");

    // Seat A possesses the same actor again.
    for _ in 0..150 {
        step(&mut sim, gesture(), Default::default());
        if possessed(&sim, PlayerSlot::PRIMARY).is_some() {
            break;
        }
    }
    assert_eq!(possessed(&sim, PlayerSlot::PRIMARY), Some(target_a));
    for _ in 0..5 {
        step(&mut sim, Default::default(), Default::default());
    }
    assert!(room_term(&sim, target_a).is_some(), "re-possession brings the room's term back");
    assert!(!verbs(&sim, target_a).dash);
    assert!(room_term(&sim, home_a).is_none(), "the vacated home body is undriven");

    assert!(sim.rollback_execution_stats().unwrap().lifetime_load_runs > loads_before);
    sim.rollback_health().expect("both handoffs hold under resimulation");
}
