//! Renewable treasure (story: the salt mine): a chest authored `renews`
//! (`ChestSpec::renews`) is remembered opened like any chest (a `Spent` row)
//! and leaves a save flag naming it; the next rest takes its row back, so its
//! room builds it closed and full again. The salt-cutters' strongbox in the
//! salt run is one.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::combat::components::{CenteredAabb, FeatureName};
use ambition_platformer2d::world_items::containers::{ChestFeature, Opened};

use crate::breakable_respawn_across_rooms::cross_to;
use crate::common::{base, fixed_60hz_room_sim};

const ROOM: &str = "intro_salt_cavern";
const MINE: &str = "intro_salt_run";
const CHEST: &str = "the salt-cutters' strongbox";

/// (opened, its ledger row, whether its renew flag is set), or `None` when
/// its room is not built.
fn the_strongbox(sim: &mut Platformer2dSimHarness) -> Option<(bool, String, bool)> {
    let world = sim.world_mut();
    let mut q = world.query::<(&ChestFeature, &FeatureName, Option<&Opened>, &ambition_platformer2d::platformer::sim_id::SimId)>();
    let (opened, sim_id) = q
        .iter(world)
        .find(|(_, name, ..)| name.0.as_str() == CHEST)
        .map(|(_, _, opened, sim_id)| (opened.is_some(), sim_id.clone()))?;
    let ledger = world.resource::<ambition_platformer2d::platformer::lifecycle::AuthoredOccurrences>();
    let row = format!("{:?}", ledger.whereabouts(&sim_id));
    let flag = ambition_platformer2d::persistence::save_data::chest_renews_on_rest_flag(
        &sim_id.placement_key().expect("an authored chest"));
    let set = world.resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().flag(&flag);
    Some((opened, row, set))
}

fn open_the_strongbox(sim: &mut Platformer2dSimHarness) {
    let at = {
        let world = sim.world_mut();
        let mut q = world.query::<(&ChestFeature, &FeatureName, &CenteredAabb)>();
        q.iter(world)
            .find(|(_, name, _)| name.0.as_str() == CHEST)
            .map(|(_, _, aabb)| (aabb.center.x, aabb.center.y))
            .expect("the cavern holds the strongbox")
    };
    sim.teleport_player(at);
    sim.step(base());
    sim.step(AgentAction { interact: true, ..base() });
    sim.step_n(base(), 4);
}

#[test]
fn the_strongbox_is_full_again_after_a_rest() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    let mut save = sim.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>();
    save.data_mut().set_boss("intro_salt_run_great_slug", ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared);
    save.data_mut().set_flag("door_lock_open.salt_run_boss_door", true);
    sim.step_n(base(), 30);
    assert_eq!(the_strongbox(&mut sim), Some((false, "None".into(), false)), "control: closed, nothing remembered");
    open_the_strongbox(&mut sim);
    assert_eq!(the_strongbox(&mut sim), Some((true, "Some(Spent)".into(), true)),
               "opened, remembered opened, and named for the next rest");
    sim.teleport_player((640.0, 500.0));
    crate::death_restores_the_checkpoint::commit_a_checkpoint(&mut sim);
    let (_, row, flag) = the_strongbox(&mut sim).expect("the room is still built");
    assert_eq!((row.as_str(), flag), ("None", false), "the rest took the row and the flag back");
    assert_eq!(cross_to(&mut sim, MINE), MINE);
    assert_eq!(cross_to(&mut sim, ROOM), ROOM);
    sim.step_n(base(), 2);
    assert_eq!(the_strongbox(&mut sim).map(|(opened, ..)| opened), Some(false), "built closed and full again");
}

/// The control: a chest that does not renew stays opened through a rest.
#[test]
fn a_chest_that_does_not_renew_stays_opened_through_a_rest() {
    let mut sim = fixed_60hz_room_sim("basement_breakables");
    sim.step_n(base(), 30);
    let opened_row = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut q = world.query::<(&ChestFeature, &FeatureName, &ambition_platformer2d::platformer::sim_id::SimId)>();
        let sim_id = q.iter(world).find(|(_, name, _)| name.0.as_str() == "Chest").map(|(.., id)| id.clone()).unwrap();
        format!("{:?}", world.resource::<ambition_platformer2d::platformer::lifecycle::AuthoredOccurrences>().whereabouts(&sim_id))
    };
    let at = {
        let world = sim.world_mut();
        let mut q = world.query::<(&ChestFeature, &FeatureName, &CenteredAabb)>();
        q.iter(world).find(|(_, name, _)| name.0.as_str() == "Chest").map(|(_, _, aabb)| (aabb.center.x, aabb.center.y)).unwrap()
    };
    sim.teleport_player(at);
    sim.step(base());
    sim.step(AgentAction { interact: true, ..base() });
    sim.step_n(base(), 4);
    assert_eq!(opened_row(&mut sim), "Some(Spent)");
    crate::death_restores_the_checkpoint::commit_a_checkpoint(&mut sim);
    assert_eq!(opened_row(&mut sim), "Some(Spent)", "a rest does not renew a chest that does not renew");
}
