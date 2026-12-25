#![cfg(feature = "rl_sim")]
//! The residents of Mara Town say how competent they are for as long as Scout
//! stays: each scene of the room is heard, then they go round again
//! (`repeat_after` in `overheard.ron`).

use crate::common::{base, fixed_60hz_room_options};
use ambition_app::Platformer2dSimHarness;
use ambition_app::rl_sim::AmbitionSim as _;
use ambition_content::overheard::OverheardView;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core::BodyKinematics;

#[test]
fn the_copper_cog_talks_through_its_scenes_and_begins_again() {
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("mara_tavern")).expect("the room boots");
    sim.step_n(base(), 10);
    let world = sim.world_mut();
    let mut cast = world.query::<(&CharacterForm, &BodyKinematics)>();
    let elara = cast.iter(world).find(|(form, _)| form.id() == "npc_mara_elara")
        .map(|(_, kin)| (kin.pos.x, kin.pos.y)).expect("Elara keeps the bar");
    // The scenes in the order they begin, and the tick of each.
    let mut begun: Vec<(String, usize)> = Vec::new();
    let mut playing = String::new();
    for tick in 0..12_000 {
        if tick % 600 == 0 {
            sim.teleport_player(elara);
        }
        sim.step(base());
        let view = &sim.world().resource::<OverheardView>().0;
        if view.dialogue_id == playing {
            continue;
        }
        playing = view.dialogue_id.clone();
        if !view.active {
            continue;
        }
        let again = begun.iter().any(|(id, _)| *id == playing);
        begun.push((playing.clone(), tick));
        if again {
            break;
        }
    }
    println!("{begun:?}");
    let (last, first_round) = begun.split_last().expect("somebody talks");
    assert_eq!(first_round.len(), 4, "each scene of the tavern is heard before one repeats: {begun:?}");
    assert_eq!(last.0, first_round[0].0, "the first scene heard is the first to repeat: {begun:?}");
}
