//! A secret wall, as in Hollow Knight: the player hits a cracked wall until it
//! breaks, walks through to the room behind it, and the wall stays broken for
//! good in that save (`HazardRespawn::Persistent`, a `Spent` row in the
//! occurrence ledger). Leaving and coming back finds it broken, and so does a
//! fresh session loaded from the save file.
//!
//! The rooms are the sandbox's test bed
//! (`game/ambition_map_assets/ambition_content/generators/breakable_wall_lab/make_specs.py`): a
//! corridor 160 high shut by the wall, and the room behind it.

use ambition_platformer2d::breakables::BreakableFeature;
use ambition_platformer2d::characters::actor::BodyWallet;
use ambition_platformer2d::combat::components::{CenteredAabb, FeatureId};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::interaction::PickupKind;
use ambition_platformer2d::item_runtime::pickups::{Collected, PickupCollectLock, PickupFeature};
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::persistence::save_data::AmbitionGameSaveData;
use ambition_platformer2d::platformer::construction::SpawnOrigin;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::{App, Without};

use crate::common::walk::{Keys, Press, Walker};
use crate::common::world::{a_session_in, go, go_to, stand_primary_at};

const LAB: &str = "breakable_wall_lab";
const SECRET: &str = "breakable_wall_lab_secret";
const WALL: &str = "breakable_wall_lab_wall";
const DEPOSIT: &str = "lab_silver_deposit";
/// West of the wall's face (x 640), on the corridor's floor (y 224).
/// On the mineral shelf, inside the deposit's right half: a swing to the left
/// reaches the silver and stops short of the crystal beside it.
const AT_THE_DEPOSIT: ae::Vec2 = ae::Vec2::new(98.0, 126.0);
const BEFORE_THE_WALL: ae::Vec2 = ae::Vec2::new(600.0, 200.0);

/// Whether the wall is broken, or `None` when no live room builds it.
fn the_wall(app: &mut App) -> Option<bool> {
    let world = app.world_mut();
    let mut walls = world.query::<(&FeatureId, &BreakableFeature)>();
    walls.iter(world).find(|(id, _)| id.as_str() == WALL).map(|(_, wall)| wall.broken())
}

fn health(app: &mut App, feature_id: &str) -> i32 {
    let world = app.world_mut();
    world.query::<(&FeatureId, &BreakableFeature)>().iter(world)
        .find(|(id, _)| id.as_str() == feature_id).unwrap().1.state().health.current
}

fn wallet(app: &mut App) -> i32 {
    let world = app.world_mut();
    world.query_filtered::<&BodyWallet, PrimaryPlayerOnly>().single(world).unwrap().balance
}

fn currency_from(app: &mut App, source: &str) -> Vec<(String, i32, ae::Vec2, bool)> {
    let world = app.world_mut();
    world.query_filtered::<
        (&FeatureId, &PickupFeature, &CenteredAabb, &SpawnOrigin, Option<&PickupCollectLock>),
        Without<Collected>,
    >()
        .iter(world)
        .filter_map(|(id, feature, bounds, origin, lock)| match (&feature.pickup.kind, origin) {
            (PickupKind::Currency { amount }, SpawnOrigin::Dynamic { parent, .. })
                if parent.placement_key().as_deref() == Some(source) =>
                Some((id.as_str().to_owned(), *amount, bounds.center, lock.is_some())),
            _ => None,
        }).collect()
}

#[test]
fn a_lab_deposit_releases_each_share_through_native_pickup_collection() {
    let mut app = a_session_in(SECRET);
    harvest_lab_deposit(&mut app);
}

fn harvest_lab_deposit(app: &mut App) -> Vec<(i32, ae::Vec2, ae::Vec2, i32)> {
    let before = wallet(app);
    assert_eq!(health(app, DEPOSIT), 3);
    stand_on_the_shelf(app);

    let mut total = 0;
    let mut grants = std::collections::BTreeSet::new();
    let mut samples = Vec::new();
    while health(app, DEPOSIT) > 0 {
        let old_hp = health(app, DEPOSIT);
        let mut keys = Keys::new(app);
        keys.step(Press { axis: -1.0, ..Press::default() });
        keys.step(Press { attack: true, ..Press::default() });
        drop(keys);
        for _ in 0..18 {
            if health(app, DEPOSIT) != old_hp {
                break;
            }
            app.update();
        }
        let hp = health(app, DEPOSIT);
        assert!(hp < old_hp, "the swing reached the deposit");
        assert!(hp > 0 || total > 0, "the first swing leaves ore");
        let expected = 5 * (3 - hp) / 3 - 5 * (3 - old_hp) / 3;
        let drops = currency_from(app, DEPOSIT);
        assert_eq!(drops.len(), 1, "one new drop");
        let (id, amount, initial, locked) = &drops[0];
        assert_eq!(*amount, expected);
        assert!(grants.insert(id.clone()), "each damage interval has its own drop");
        assert!(*locked);
        assert_eq!(wallet(app), before + total);
        for _ in 0..4 {
            app.update();
        }
        let in_flight = currency_from(app, DEPOSIT);
        assert!(in_flight[0].2.y < initial.y, "the coin travels up while locked");
        for _ in 0..28 {
            app.update();
        }
        for _ in 0..4 {
            let Some(coin) = currency_from(app, DEPOSIT).first().map(|coin| coin.2) else { break };
            stand_primary_at(app, coin);
            for _ in 0..10 {
                app.update();
            }
        }
        total += expected;
        assert_eq!(wallet(app), before + total);
        assert!(currency_from(app, DEPOSIT).is_empty());
        samples.push((hp, *initial, in_flight[0].2, total));
        if hp > 0 {
            stand_on_the_shelf(app);
        }
    }
    assert_eq!(total, 5);
    go(app, LAB, Some("secret_west"));
    go(app, SECRET, Some("lab_east"));
    assert_eq!(health(app, DEPOSIT), 3);
    assert_eq!(wallet(app), before + total);
    assert!(currency_from(app, DEPOSIT).is_empty());
    samples
}

fn stand_on_the_shelf(app: &mut App) {
    stand_primary_at(app, AT_THE_DEPOSIT);
    for _ in 0..10 {
        app.update();
    }
}

#[cfg(feature = "rl_sim")]
fn collect_first_share(sim: &mut ambition_app::Platformer2dSimHarness) -> i32 {
    use ambition_app::AgentAction;

    let old_hp = health(sim.app_mut(), DEPOSIT);
    let before = wallet(sim.app_mut());
    sim.teleport_player((AT_THE_DEPOSIT.x, AT_THE_DEPOSIT.y));
    sim.step_n(AgentAction::default(), 10);
    sim.step(AgentAction { move_x: -1.0, ..AgentAction::default() });
    sim.step(AgentAction { attack: true, ..AgentAction::default() });
    for _ in 0..18 {
        if health(sim.app_mut(), DEPOSIT) < old_hp {
            break;
        }
        sim.step(AgentAction::default());
    }
    let hp = health(sim.app_mut(), DEPOSIT);
    assert!(hp > 0 && hp < old_hp, "the hit leaves a partially harvested deposit");
    let share = 5 * (3 - hp) / 3;
    sim.step_n(AgentAction::default(), 30);
    for _ in 0..4 {
        let Some(coin) = currency_from(sim.app_mut(), DEPOSIT).first().map(|coin| coin.2) else { break };
        sim.teleport_player((coin.x, coin.y));
        sim.step_n(AgentAction::default(), 10);
    }
    assert_eq!(wallet(sim.app_mut()), before + share);
    hp
}

#[cfg(feature = "rl_sim")]
#[test]
fn partial_harvest_refills_on_reconstruction_and_stays_in_a_held_room() {
    use ambition_app::AgentAction;
    use ambition_platformer2d::characters::control::PlayerSlot;
    use crate::breakable_respawn_across_rooms::cross_to;
    use crate::two_players_two_live_rooms::{bob_beside_alice, live_rooms};

    for held in [false, true] {
        let mut sim = crate::common::fixed_60hz_room_sim(SECRET);
        sim.step_n(AgentAction::default(), 30);
        let original = live_rooms(&mut sim).into_iter().find(|(_, id)| id == SECRET).unwrap().0;
        let hp = collect_first_share(&mut sim);
        let after = wallet(sim.app_mut());
        if held {
            bob_beside_alice(&mut sim, SECRET, Some(PlayerSlot(1)));
        }
        assert_eq!(cross_to(&mut sim, LAB), LAB);
        assert_eq!(live_rooms(&mut sim).iter().any(|(room, _)| *room == original), held);
        assert_eq!(cross_to(&mut sim, SECRET), SECRET);
        assert_eq!(health(sim.app_mut(), DEPOSIT), if held { hp } else { 3 });
        assert_eq!(wallet(sim.app_mut()), after);
        assert!(currency_from(sim.app_mut(), DEPOSIT).is_empty());
    }
}

#[cfg(feature = "rl_sim")]
#[test]
fn checkpoint_restore_retracts_the_partial_harvest_and_its_grant() {
    use ambition_app::AgentAction;
    use crate::death_restores_the_checkpoint::{commit_a_checkpoint, die, waive_the_death_fee};

    let mut sim = crate::common::fixed_60hz_room_sim(SECRET);
    sim.step_n(AgentAction::default(), 30);
    waive_the_death_fee(&mut sim);
    commit_a_checkpoint(&mut sim);
    let before = wallet(sim.app_mut());
    let hp = collect_first_share(&mut sim);
    die(&mut sim);
    let outcomes = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::session::checkpoint::SessionCheckpointOutcomes,
    >(sim.world()).unwrap();
    assert!(matches!(outcomes.latest(), Some(
        ambition_platformer2d::session::checkpoint::CheckpointRestoreOutcome::Committed { .. }
    )));
    assert_eq!(health(sim.app_mut(), DEPOSIT), 3);
    assert_eq!(wallet(sim.app_mut()), before);
    assert!(currency_from(sim.app_mut(), DEPOSIT).is_empty());
    assert_eq!(collect_first_share(&mut sim), hp);
}

#[cfg(feature = "physics_debris")]
#[test]
fn the_deposit_keeps_its_native_toss_with_rigid_debris_enabled() {
    use ambition_platformer2d::persistence::settings::{UserSettings, VisualQualityProfile};
    use ambition_platformer2d::world::physics::{AmbitionPhysicsPlugin, motion::enable_rigid_debris};

    let mut swept = a_session_in(SECRET);
    swept.world_mut().resource_mut::<UserSettings>().video.quality.profile = VisualQualityProfile::Low;
    let expected = harvest_lab_deposit(&mut swept);

    let mut rigid = a_session_in(SECRET);
    assert!(rigid.is_plugin_added::<AmbitionPhysicsPlugin>());
    rigid.world_mut().resource_mut::<UserSettings>().video.quality.profile = VisualQualityProfile::High;
    enable_rigid_debris(&mut rigid);
    assert_eq!(harvest_lab_deposit(&mut rigid), expected);
}

#[test]
fn a_timed_barrel_pays_again_after_it_returns() {
    const BARREL: &str = "lab_timed_barrel";
    use ambition_platformer2d::characters::control::PlayerSlot;
    use crate::common::world::live_room;
    use crate::neighbor_prefetch_prepares_rooms::{alice, cross};

    let mut app = a_session_in(SECRET);
    go(&mut app, LAB, Some("secret_west"));
    let before = wallet(&mut app);
    let strike = |app: &mut App| {
        crate::common::world::break_the_wall(app, BARREL, ae::Vec2::new(916.0, 200.0), -1.0);
        go_to(app, ae::Vec2::new(871.0, 200.0), "the barrel's coins");
        crate::common::world::settle(app);
    };
    let change_room = |app: &mut App, room| {
        let player = alice(app);
        cross(app, player, PlayerSlot(0), room);
        assert_eq!(live_room(app), room);
    };
    strike(&mut app);
    assert_eq!(wallet(&mut app), before + 2);
    change_room(&mut app, SECRET);
    change_room(&mut app, LAB);
    assert_eq!(health(&mut app, BARREL), 0);
    assert!(currency_from(&mut app, BARREL).is_empty());
    change_room(&mut app, SECRET);
    for _ in 0..270 {
        app.update();
    }
    go(&mut app, LAB, Some("secret_west"));
    assert_eq!(health(&mut app, BARREL), 1);
    strike(&mut app);
    assert_eq!(wallet(&mut app), before + 4);
}

#[cfg(feature = "rl_sim")]
#[test]
fn the_lab_has_a_pogo_target_and_a_timed_collapse() {
    use ambition_app::AgentAction;
    use ambition_platformer2d::combat::components::FeatureName;

    let mut sim = crate::common::fixed_60hz_room_sim(LAB);
    sim.step_n(AgentAction::default(), 30);
    let pogo_health = |sim: &mut ambition_app::Platformer2dSimHarness| {
        let world = sim.world_mut();
        world.query::<(&FeatureName, &BreakableFeature)>().iter(world)
            .find(|(name, _)| name.0.as_str() == "lab_breakable_pogo")
            .map(|(_, orb)| {
                assert!(orb.look().is_some());
                orb.state().health.current
            }).unwrap()
    };
    assert_eq!(pogo_health(&mut sim), 2);
    sim.teleport_player((73.0, 165.0));
    let mut rebounded = false;
    for _ in 0..40 {
        let state = sim.step(AgentAction { pogo: true, ..AgentAction::default() });
        if state.player_vel.1 < -400.0 {
            rebounded = true;
            break;
        }
    }
    assert!(rebounded);
    assert_eq!(pogo_health(&mut sim), 1);

    const STAND: &str = "lab_stand_platform";
    assert_eq!(health(sim.app_mut(), STAND), 1);
    sim.teleport_player((589.0, 127.0));
    sim.step_n(AgentAction::default(), 65);
    assert_eq!(health(sim.app_mut(), STAND), 0);
    sim.step_n(AgentAction::default(), 190);
    assert_eq!(health(sim.app_mut(), STAND), 1);
}

/// Walk by keys to the wall and hit it, facing it, until it breaks.
fn break_the_wall(app: &mut App) {
    go_to(app, BEFORE_THE_WALL, "the cracked wall");
    let mut swings = 0;
    while the_wall(app) == Some(false) {
        assert!(swings < 12, "the wall did not break after {swings} swings");
        let mut keys = Keys::new(app);
        // Face the wall: a push into it does not move the body.
        keys.step(Press { axis: 1.0, ..Press::default() });
        keys.step(Press { attack: true, ..Press::default() });
        for _ in 0..24 {
            keys.step(Press::default());
        }
        drop(keys);
        swings += 1;
    }
    assert!(swings >= 2, "control: the wall takes more than one hit ({swings})");
}

/// The wall broken by hits stays broken: the player walks through where it
/// stood to the room behind it, and back, and it is still broken.
#[test]
fn a_wall_broken_by_hits_lets_the_player_through_and_stays_broken() {
    let mut app = a_session_in(LAB);
    assert_eq!(the_wall(&mut app), Some(false), "control: the wall stands");
    break_the_wall(&mut app);
    go(&mut app, SECRET, Some("lab_east"));
    go(&mut app, LAB, Some("secret_west"));
    assert_eq!(the_wall(&mut app), Some(true), "the wall was whole again when the player came back");
}

/// The save file of a session in the lab, read back as a fresh process reads
/// it; the wall broken first when `broken`.
fn the_save_file_written_after(broken: bool) -> AmbitionGameSaveData {
    use ambition_platformer2d::persistence::save::{load_save, write_save};
    let mut app = a_session_in(LAB);
    if broken {
        break_the_wall(&mut app);
    }
    // The durable horizon is mirrored into the save by the simulation.
    for _ in 0..4 {
        app.update();
    }
    let data = app.world().resource::<AmbitionGameSave>().0.clone();
    let path = std::env::temp_dir().join(format!(
        "ambition_wall_save_{}_{}_{broken}.ron",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_nanos())
    ));
    write_save(&path, &data).expect("the save file is written");
    let loaded = load_save(&path);
    let _ = std::fs::remove_file(&path);
    assert!(loaded.present && loaded.writable, "precondition: the file reads back as a present, writable save");
    loaded.data
}

/// The wall after a load of `file` in a fresh session in the lab.
fn the_wall_after_a_load(file: &AmbitionGameSaveData) -> Option<bool> {
    the_wall(&mut app_after_load(file))
}

fn app_after_load(file: &AmbitionGameSaveData) -> App {
    let mut app = a_session_in(LAB);
    app.world_mut().resource_mut::<AmbitionGameSave>().0 = file.clone();
    app.world_mut().resource_mut::<ambition_platformer2d::platformer::lifecycle::SaveRestored>().0 = false;
    for _ in 0..90 {
        app.update();
    }
    assert!(
        app.world().resource::<ambition_platformer2d::platformer::lifecycle::SaveRestored>().0,
        "precondition: the load landed"
    );
    app
}

/// Save, quit, load: a fresh session loaded from a file written after the
/// wall broke builds it broken. The control is a file written with the wall
/// whole, which builds it whole.
#[test]
fn a_wall_broken_in_play_is_broken_after_its_save_file_is_loaded() {
    assert_eq!(
        (
            the_wall_after_a_load(&the_save_file_written_after(false)),
            the_wall_after_a_load(&the_save_file_written_after(true)),
        ),
        (Some(false), Some(true)),
        "(a file written with the wall whole, one written after it broke): the wall after the load"
    );
}

#[test]
fn a_persistent_wall_keeps_its_collected_item_across_a_save_and_load() {
    use ambition_platformer2d::entity_catalog::placements::{BreakableReward, BreakRewardTrigger};
    use ambition_platformer2d::items::{ItemCatalog, OwnedItems};

    let mut app = a_session_in(LAB);
    let item = app.world().resource::<ItemCatalog>().item_by_dialog_id("healthcell").unwrap();
    let before = app.world().resource::<OwnedItems>().count(item);
    {
        let world = app.world_mut();
        let mut features = world.query::<(&FeatureId, &mut BreakableFeature)>();
        let (_, mut wall) = features.iter_mut(world).find(|(id, _)| id.as_str() == WALL).unwrap();
        *wall = wall.clone().with_reward(BreakableReward::OnBreak {
            pickup: PickupKind::Item { item_id: "healthcell".into() },
            trigger: BreakRewardTrigger::Hit,
        });
    }
    break_the_wall(&mut app);
    go_to(&mut app, ae::Vec2::new(672.0, 200.0), "the item from the cracked wall");
    crate::common::world::settle(&mut app);
    assert_eq!(app.world().resource::<OwnedItems>().count(item), before + 1);

    let save = app.world().resource::<AmbitionGameSave>().0.clone();
    let mut loaded = app_after_load(&save);
    assert_eq!(the_wall(&mut loaded), Some(true));
    let mut pickups = loaded.world_mut().query_filtered::<(&PickupFeature, &SpawnOrigin), Without<Collected>>();
    assert!(pickups.iter(loaded.world()).all(|(_, origin)| {
        !matches!(origin, SpawnOrigin::Dynamic { parent, .. } if parent.placement_key().as_deref() == Some(WALL))
    }));
    assert_eq!(loaded.world().resource::<OwnedItems>().count(item), before + 1);
}
