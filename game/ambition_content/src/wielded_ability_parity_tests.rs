//! Each migrated wielded ability, run three ways on the same inputs: its old
//! NATIVE system (`wielded_ability_reference_tests`), its procedural module
//! linked into this process, and the same module built for
//! `wasm32-unknown-unknown`.
//!
//! Each road must make the same damage boxes and projectile requests, pay the
//! same mana and play the same sounds, tick for tick, for: a driven body and
//! a body a brain drives; gravity down, sideways and up; an aim stick, a
//! movement stick and no stick; a body with too little mana and one with no
//! mana pool. The WASM road compares floats to 1e-3 (the guest's `atan2`,
//! `sin` and `cos` differ in the last bit).
//!
//! ⚠ Deliberately different, and so not compared: the native boxes carried an
//! inspector name ("Shockwave AOE", "Focus Beam"); a module's box has none.

use std::collections::BTreeMap;

use ambition_characters::control::{ActorControl, DrivingParticipant, PlayerSlot};
use ambition_combat::held_items::HeldItem;
use ambition_extension_host::{ExtensionAppExt, ExtensionHostPlugin};
use ambition_platformer2d_core::{self as ae, BodyKinematics};
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_platformer2d_shared_tangle::markers::ControlledSubject;
use ambition_platformer2d_shared_tangle::sim_id::SimId;

use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Sim;

#[derive(Clone, Copy, PartialEq)]
enum Road {
    NativeSystem,
    Module,
    Wasm,
}

struct Ability {
    item: &'static str,
    native: fn(&mut App),
}

const SHOCKWAVE: Ability = Ability {
    item: "shockwave",
    native: |app| {
        app.add_systems(Sim, super::wielded_ability_reference_tests::shockwave::fire_shockwave_system);
    },
};
const BEAM: Ability = Ability {
    item: "beam",
    native: |app| {
        app.add_systems(Sim, super::wielded_ability_reference_tests::beam::fire_beam_system);
    },
};
const VOLLEY: Ability = Ability {
    item: "volley",
    native: |app| {
        app.add_systems(Sim, super::wielded_ability_reference_tests::volley::fire_volley_system);
    },
};
const METEOR: Ability = Ability {
    item: "meteor",
    native: |app| {
        app.add_systems(Sim, super::wielded_ability_reference_tests::meteor::fire_meteor_system);
    },
};

const ALL: [&Ability; 4] = [&SHOCKWAVE, &BEAM, &VOLLEY, &METEOR];

/// One body: who drives it, its gravity, and its mana (`None`: no pool).
struct BodySpec {
    driven: bool,
    gravity: ae::Vec2,
    mana: Option<f32>,
}

const BODIES: [BodySpec; 5] = [
    BodySpec { driven: true, gravity: ae::Vec2::new(0.0, 1.0), mana: Some(100.0) },
    BodySpec { driven: true, gravity: ae::Vec2::new(1.0, 0.0), mana: Some(100.0) },
    BodySpec { driven: false, gravity: ae::Vec2::new(0.0, -1.0), mana: Some(100.0) },
    // Too little for any use.
    BodySpec { driven: true, gravity: ae::Vec2::new(0.0, 1.0), mana: Some(10.0) },
    BodySpec { driven: true, gravity: ae::Vec2::new(-1.0, 0.0), mana: None },
];

/// What each body presses on one tick: (attack, shield, aim, movement).
type Press = (bool, bool, [f32; 2], [f32; 2]);

fn press_on(tick: usize, body: usize) -> Press {
    let attack = (tick + body) % 3 == 0;
    let shield = tick == 6 && body == 0;
    let aim = match (tick + body) % 4 {
        0 => [0.0, 0.0],
        1 => [0.0, -1.0],
        2 => [-0.8, 0.3],
        _ => [0.9, 0.9],
    };
    let movement = if tick % 5 == 0 { [-1.0, 0.0] } else { [0.0, 0.0] };
    (attack, shield, aim, movement)
}

const TICKS: usize = 12;

fn wasm_modules() -> (
    std::sync::Arc<ambition_extension_wasm::WasmModules>,
    Vec<ambition_extension_sdk::ModuleDescriptor>,
) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = ambition_extension_wasm::build_module_crate(&root, "ambition_content_modules")
        .expect("the module crate builds for wasm32-unknown-unknown");
    ambition_extension_wasm::WasmModules::load(&std::fs::read(path).unwrap()).expect("the module file loads")
}

fn world(road: Road, ability: &Ability) -> (App, Vec<Entity>) {
    let mut app = App::new();
    app.insert_resource(ambition_platformer2d::sprite_sheet::test_support::shared_sprites());
    app.init_schedule(Sim);
    app.init_resource::<ambition_combat::projectile_spawn::PendingProjectileEmissions>().add_message::<ambition_combat::projectile_spawn::ProjectileEmission>()
        .add_message::<ambition_combat::damage_box::DamageBoxRequest>()
        .add_message::<ambition_sfx::OwnedSfxMessage>()
        .add_message::<ambition_characters::brain::ActorActionMessage>()
        .init_resource::<ambition_time::SimTick>()
        .init_resource::<ambition_time::WorldTime>();
    match road {
        Road::NativeSystem => (ability.native)(&mut app),
        Road::Module | Road::Wasm => {
            app.add_plugins(ExtensionHostPlugin::new(Sim));
            // Every module is declared, so every port the game offers is.
            ambition_platformer2d_runtime::extension_composition::install_ports(&mut app);
            crate::bosses::install_conduct_observations(&mut app);
            // The content modules bind a group, whose tags are the assembled catalog's.
            app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
            if road == Road::Wasm {
                let (backend, modules) = wasm_modules();
                app.add_loaded_extension_modules("ambition_content_modules.wasm", backend, modules, false);
            } else {
                for module in ambition_content_modules::modules() {
                    app.add_extension_module(module);
                }
            }
            app.finish();
        }
    }
    let mut bodies = Vec::new();
    for (i, spec) in BODIES.iter().enumerate() {
        let held = ambition_characters::held_items::test_held_item(ability.item);
        let mut frame = ResolvedMotionFrame::default();
        frame.publish_resolved_frame(ae::MotionFrame::from_direction(spec.gravity, 900.0));
        let mut entity = app.world_mut().spawn((
            BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(200.0 + 50.0 * i as f32, 300.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(24.0, 40.0),
                facing: if i % 2 == 0 { 1.0 } else { -1.0 },
            },
            ActorControl::default(),
            HeldItem::own(held),
            frame,
            ambition_characters::actor::ActorFaction::Player,
            SimId::placement(&format!("wielder_{i}")),
        ));
        if spec.driven {
            entity.insert(DrivingParticipant(PlayerSlot(i as u8)));
        }
        if let Some(level) = spec.mana {
            let mut bank = ambition_platformer2d::abilities::mana::bank();
            assert!(ambition_platformer2d::abilities::mana::spend(Some(&mut bank), 100.0 - level));
            entity.insert(bank);
        }
        bodies.push(entity.id());
    }
    app.insert_resource(ControlledSubject(None));
    (app, bodies)
}

// Effect poses treat positive and negative zero as the same angle.
fn trace_vfx(mut event: ambition_vfx::vfx::VfxInRoom) -> String {
    if let ambition_vfx::vfx::VfxMessage::Effect { pose, .. } = &mut event.vfx {
        if pose.angle == 0.0 {
            pose.angle = 0.0;
        }
    }
    format!("{:?} {:?}", event.room, event.vfx)
}

/// Each tick's output by body index: requests, effects, sounds, then mana.
type Trace = Vec<BTreeMap<usize, Vec<String>>>;

fn run(road: Road, ability: &Ability) -> Trace {
    let (mut app, bodies) = world(road, ability);
    let index = |e: Entity| bodies.iter().position(|b| *b == e).expect("a body");
    let mut trace = Vec::new();
    for tick in 0..TICKS {
        for (i, body) in bodies.iter().enumerate() {
            let (attack, shield, aim, movement) = press_on(tick, i);
            let mut control = app.world_mut().get_mut::<ActorControl>(*body).unwrap();
            control.0.set_melee_pressed(attack);
            control.0.set_shield_held(shield);
            control.0.aim = ae::LocalAxes::new(aim[0], aim[1]);
            control.0.locomotion = ae::LocalAxes::new(movement[0], movement[1]);
        }
        app.world_mut().run_schedule(Sim);
        let mut out: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for mut request in app.world_mut().resource_mut::<Messages<ambition_combat::projectile_spawn::ProjectileEmission>>().drain().map(|emission| emission.request) {
            let i = index(request.owner);
            request.owner = Entity::PLACEHOLDER;
            out.entry(i).or_default().push(format!("{request:?}"));
        }
        for effect in app.world_mut().resource_mut::<Messages<ambition_combat::damage_box::DamageBoxRequest>>().drain() {
            let i = index(effect.owner);
            let b = effect.damage_box;
            out.entry(i).or_default().push(format!(
                "DamageBox {{ center: {:?}, faction: {:?}, half_extent: {:?}, damage: {}, knockback: {:?}, lifetime_s: {:?} }}",
                effect.center, effect.source, b.half_extent, b.damage, b.knockback, b.lifetime_s
            ));
        }
        let sounds: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<ambition_sfx::OwnedSfxMessage>>()
            .drain()
            .collect();
        for sound in sounds {
            out.entry(usize::MAX).or_default().push(format!("{:?}", sound.request));
        }
        for (i, body) in bodies.iter().enumerate() {
            let mana = ambition_platformer2d::abilities::mana::level(
                app.world().get::<ambition_platformer2d_core::resources::ActorResources>(*body),
            )
            .map(|l| l.current);
            out.entry(i).or_default().push(format!("mana {mana:?}"));
        }
        trace.push(out);
        app.world_mut().resource_mut::<ambition_time::SimTick>().0 += 1;
    }
    trace
}

fn uses(trace: &Trace) -> usize {
    trace
        .iter()
        .flat_map(|t| t.values())
        .flatten()
        .filter(|line| !line.starts_with("mana"))
        .count()
}

#[test]
fn each_module_uses_its_item_as_its_native_system_did() {
    for ability in ALL {
        let native = run(Road::NativeSystem, ability);
        assert!(uses(&native) > 0, "{}: the premise: the reference fired", ability.item);
        let module = run(Road::Module, ability);
        assert_eq!(module, native, "{}: the linked module", ability.item);
    }
}

#[test]
fn each_wasm_build_uses_its_item_as_its_native_system_did() {
    for ability in ALL {
        let native = run(Road::NativeSystem, ability);
        let wasm = run(Road::Wasm, ability);
        assert_eq!(
            crate::bosses::specials::module_parity_tests::quantize(&wasm),
            crate::bosses::specials::module_parity_tests::quantize(&native),
            "{}",
            ability.item
        );
    }
}

/// Compare the dive and mark/recall transits across the execution paths. Their output is a moved body, so the trace
/// is each body's position, velocity, facing, mana and movement cooldown, the
/// Class-B record, the strikes, the effects and the sounds, tick for tick.
///
/// Two live rooms: #0 open, #1 with a wall whose left side is at x = 380.
/// The bodies: a driven body in #1 that moves into the wall; driven bodies
/// in gravity sideways and up in #0 (the one in gravity up has mana for one
/// dive); a body a brain drives (it does neither); and a driven crawler on a
/// wall, off the swept kernel. The crawler's
/// last step was into its wall, so its box lies along the wall, 20 deep on x
/// where its gravity frame makes it 12: a transit must stop it by the box it
/// has. Blink is pressed on its own schedule; body 1 starts with a mark
/// in the OTHER live room and presses Blink before its first Attack, so its
/// first recall must do nothing.
mod transits {
    use super::*;
    use ambition_extension_host::ExtensionSet;
    use ambition_extension_sdk::phases::WIELDED_USE;
    use ambition_platformer2d_shared_tangle::class_b::ClassBRemapLog;
    use ambition_platformer2d_shared_tangle::lifecycle::{
        insert_live_room_component, spawn_live_room, InRoomInstance, LiveRoomInstance,
    };

    struct TransitBody {
        driven: bool,
        gravity: ae::Vec2,
        room: usize,
        swept: bool,
        mana: f32,
    }

    const BODIES: [TransitBody; 5] = [
        TransitBody { driven: true, gravity: ae::Vec2::new(0.0, 1.0), room: 1, swept: true, mana: 100.0 },
        TransitBody { driven: true, gravity: ae::Vec2::new(1.0, 0.0), room: 0, swept: true, mana: 100.0 },
        TransitBody { driven: false, gravity: ae::Vec2::new(0.0, 1.0), room: 1, swept: true, mana: 100.0 },
        TransitBody { driven: true, gravity: ae::Vec2::new(0.0, -1.0), room: 0, swept: true, mana: 30.0 },
        TransitBody { driven: true, gravity: ae::Vec2::new(0.0, 1.0), room: 1, swept: false, mana: 100.0 },
    ];

    /// The crawler's wall is on its left: its last step was toward -x.
    const INTO_THE_WALL: ae::Vec2 = ae::Vec2::new(-1.0, 0.0);

    struct TransitItem {
        item: &'static str,
        /// How many times each body is moved, read from a trace.
        count: fn(&Trace) -> Vec<usize>,
        /// Which bodies the module can move.
        moves: fn(&[usize]) -> bool,
        /// The item moves a body along a line, so the walls stop it.
        along: bool,
    }

    /// The mark body 1 starts with: a place in #1, while body 1 is in #0.
    const MARK_IN_THE_OTHER_ROOM: ae::Vec2 = ae::Vec2::new(500.0, 300.0);

    /// Blink is pressed on its own schedule.
    fn blink_on(tick: usize, body: usize) -> bool {
        (tick + body) % 7 == 3
    }

    const DIVE: TransitItem = TransitItem {
        item: "dive",
        count: blinks,
        // Each press that the mana pays for: the body with mana for one dive
        // dives once, the body off the swept kernel dives, the brain's does
        // not.
        moves: |m| m[0] >= 3 && m[1] >= 3 && m[3] == 1 && m[4] >= 3 && m[2] == 0,
        along: true,
    };
    const MARK_RECALL: TransitItem = TransitItem {
        item: "mark_recall",
        count: blinks,
        // Each driven body recalls to a mark it set; the brain's body does
        // not.
        moves: |m| m[0] >= 2 && m[1] >= 1 && m[3] >= 1 && m[4] >= 1 && m[2] == 0,
        along: false,
    };

    const GRAPPLE: TransitItem = TransitItem {
        item: "grapple",
        count: pulls,
        // The bodies in #1 have the wall within the range: the driven ones
        // are pulled, the crawler (which aims at the wall on each of its eight
        // presses) twice, as the cooldown permits. The brain's body is not.
        // #0 has no wall: each press there is a miss.
        moves: |m| m[0] >= 1 && m[4] == 2 && m[2] == 0 && m[1] == 0 && m[3] == 0,
        along: false,
    };

    /// More than the cooldown (0.45 s, 27 ticks), so a press is refused and a
    /// later one is not.
    const TICKS: usize = 70;

    fn press_on(tick: usize, body: usize) -> Press {
        let attack = (tick + 2 * body) % 9 == 0;
        let aim = match (tick / 9 + body) % 4 {
            0 => [0.0, 0.0],
            1 => [0.9, 0.0],
            2 => [-0.8, 0.3],
            _ => [0.9, 0.9],
        };
        let movement = if tick % 5 == 1 { [-1.0, 0.0] } else { [0.0, 0.0] };
        // The crawler aims at the wall of #1 on each press: its box decides
        // where it stops.
        if body == 4 {
            return (attack, false, [0.9, 0.0], [0.0, 0.0]);
        }
        (attack, false, aim, movement)
    }

    fn room(blocks: Vec<ae::Block>) -> ambition_platformer2d_core::RoomGeometry {
        ambition_platformer2d_core::RoomGeometry(ae::World::new(
            "blink_parity",
            ae::Vec2::new(1000.0, 600.0),
            ae::Vec2::new(100.0, 300.0),
            blocks,
        ))
    }

    enum Source { Linked, Wasm, Hook }

    fn world(source: Source, item: &TransitItem) -> (App, Vec<Entity>) {
        let mut app = App::new();
        app.insert_resource(ambition_platformer2d::sprite_sheet::test_support::shared_sprites());
        app.init_schedule(Sim);
        app.init_resource::<ambition_combat::projectile_spawn::PendingProjectileEmissions>().add_message::<ambition_combat::projectile_spawn::ProjectileEmission>()
            .add_message::<ambition_combat::damage_box::DamageBoxRequest>()
            .add_message::<ambition_vfx::vfx::VfxInRoom>()
            .add_message::<ambition_combat::events::HitEvent>()
            .add_message::<ambition_sfx::OwnedSfxMessage>()
            .add_message::<ambition_characters::brain::ActorActionMessage>()
            .init_resource::<ambition_time::SimTick>()
            .init_resource::<ambition_time::WorldTime>()
            .init_resource::<ClassBRemapLog>();
        // The cooldown runs on simulation time: 60 ticks a second.
        app.world_mut().resource_mut::<ambition_time::WorldTime>().set_sim_dt(1.0 / 60.0);
        let tick_cooldowns = ambition_platformer2d::abilities::ability_cooldown::tick_ability_cooldown;
        app.add_plugins(ExtensionHostPlugin::new(Sim));
        ambition_platformer2d_runtime::extension_composition::install_ports(&mut app);
        crate::bosses::install_conduct_observations(&mut app);
        // The content modules bind a group, whose tags are the assembled catalog's.
        app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
        app.add_systems(Sim, tick_cooldowns.after(ExtensionSet::Lower(WIELDED_USE)));
        if matches!(source, Source::Hook) {
            ambition_platformer2d_runtime::extension_composition::add_shipped_script(
                &mut app, "hook.rhai", include_str!("wielded_ability_parity_tests/hook.rhai"), &[],
            );
        } else if matches!(source, Source::Wasm) {
            let (backend, modules) = wasm_modules();
            app.add_loaded_extension_modules("ambition_content_modules.wasm", backend, modules, false);
        } else {
            for module in ambition_content_modules::modules() {
                app.add_extension_module(module);
            }
        }
        app.finish();
        insert_live_room_component(app.world_mut(), room(Vec::new()));
        let walled = LiveRoomInstance::ACTIVATION.next();
        spawn_live_room(
            app.world_mut(),
            walled,
            room(vec![
                ae::Block::solid("wall", ae::Vec2::new(380.0, 0.0), ae::Vec2::new(20.0, 600.0)),
                ae::Block::solid("beam", ae::Vec2::new(50.0, 100.0), ae::Vec2::new(200.0, 20.0)),
            ]),
        );
        let rooms = [LiveRoomInstance::ACTIVATION, walled];
        let held = ambition_characters::held_items::test_held_item(item.item);
        let mut bodies = Vec::new();
        for (i, spec) in BODIES.iter().enumerate() {
            let pos = ae::Vec2::new(150.0 + 20.0 * i as f32, 300.0);
            let mut frame = ResolvedMotionFrame::default();
            frame.publish_resolved_frame(ae::MotionFrame::from_direction(spec.gravity, 900.0));
            let mut model = ambition_platformer2d_core::movement::MotionModel::default();
            if !spec.swept {
                ae::movement::switch_motion_model(
                    &mut model,
                    ae::MotionModelSpec::AdhesiveCrawler(ae::CrawlerParams::default()),
                );
                if let ae::movement::MotionModel::AdhesiveCrawler(crawler) = &mut model {
                    crawler.state = ae::movement::CrawlerState::attached(-INTO_THE_WALL);
                }
            }
            let mut entity = app.world_mut().spawn((
                BodyKinematics { material: Default::default(),
                    pos,
                    vel: ae::Vec2::new(30.0, -10.0),
                    canonical_size: ae::Vec2::new(24.0, 40.0),
                    facing: if i % 2 == 0 { 1.0 } else { -1.0 },
                },
                ActorControl::default(),
                HeldItem::own(held.clone()),
                model,
                ambition_platformer2d_shared_tangle::body::AncillaryMovementBundle::from_scratch(
                    ae::BodyClusterScratch::new_with_abilities(pos, ae::AbilitySet::default()),
                ),
                ambition_characters::actor::ActorFaction::Player,
                SimId::placement(&format!("blinker_{i}")),
                InRoomInstance(rooms[spec.room]),
            ));
            // The bundle's own frame is replaced by the one with this gravity.
            entity.insert(frame);
            if !spec.swept {
                let kin = *entity.get::<BodyKinematics>().unwrap();
                entity.insert(ae::SweepSample::at_rest(kin, INTO_THE_WALL));
            }
            if i == 1 {
                entity.insert(ambition_platformer2d::abilities::traversal::mark_recall::PlayerMark {
                    pos: Some(MARK_IN_THE_OTHER_ROOM),
                    room: Some(walled),
                });
            }
            if spec.driven {
                entity.insert(DrivingParticipant(PlayerSlot(i as u8)));
            }
            let mut bank = ambition_platformer2d::abilities::mana::bank();
            assert!(ambition_platformer2d::abilities::mana::spend(Some(&mut bank), 100.0 - spec.mana));
            entity.insert(bank);
            bodies.push(entity.id());
        }
        app.insert_resource(ControlledSubject(None));
        (app, bodies)
    }

    #[test]
    fn the_script_hook_hangs_pulls_strikes_reels_or_misses() {
        use ambition_platformer2d::held_items::{GroundItem, ItemCustody};
        use ambition_characters::actor::{BodyHealth, Health};
        let (mut app, bodies) = world(Source::Hook, &GRAPPLE);
        let world = app.world_mut();
        let body = bodies[0];
        let room = *world.get::<InRoomInstance>(body).unwrap();
        let initial = *world.get::<BodyKinematics>(body).unwrap();
        let model = world.get::<ae::movement::MotionModel>(body).unwrap().clone();
        let shoot = |world: &mut World, x, y| {
            world.entity_mut(body).remove::<ambition_platformer2d::abilities::ability_cooldown::AbilityCooldown>()
                .insert((initial, model.clone()));
            let mut control = world.get_mut::<ActorControl>(body).unwrap();
            control.0.set_melee_pressed(true);
            control.0.aim = ae::LocalAxes::new(x,y);
            world.run_schedule(Sim);
        };
        shoot(world, 0.0, -1.0);
        assert!(matches!(world.get::<ae::movement::MotionModel>(body),
            Some(ae::movement::MotionModel::AxisSwept(axis)) if axis.state.wire.is_some()));
        shoot(world, 1.0, 0.0);
        assert!(world.get::<BodyKinematics>(body).unwrap().vel.x > initial.vel.x);

        let pos = initial.pos + ae::Vec2::new(80.0,0.0);
        let spec = ambition_characters::held_items::test_held_item("gun_sword");
        let item = world.spawn((GroundItem::at_rest(spec, pos, ae::Vec2::splat(10.0)), ItemCustody::InWorld, room)).id();
        let kin = *world.get::<BodyKinematics>(item).unwrap();
        let foe = world.spawn((kin, BodyHealth::new(Health::new(10)), room)).id();
        shoot(world, 1.0, 0.0);
        assert_eq!(world.query::<&ambition_combat::strike::Hitbox>().iter(world).count(), 1);
        assert_eq!(world.get::<BodyKinematics>(item).unwrap().vel, kin.vel);
        world.despawn(foe);
        shoot(world, 1.0, 0.0);
        assert!(world.get::<BodyKinematics>(item).unwrap().vel.x < 0.0);

        world.entity_mut(body).insert(InRoomInstance(LiveRoomInstance::ACTIVATION));
        shoot(world, 1.0, 0.0);
        assert_eq!(world.get::<BodyKinematics>(body).unwrap().vel, initial.vel);
        assert!(world.get::<ambition_platformer2d::abilities::ability_cooldown::AbilityCooldown>(body).is_none());
    }

    fn run(wasm: bool, item: &TransitItem) -> Trace {
        let (mut app, bodies) = world(if wasm { Source::Wasm } else { Source::Linked }, item);
        let index = |e: Entity| bodies.iter().position(|b| *b == e).map_or(usize::MAX, |i| i);
        let mut trace = Vec::new();
        for tick in 0..TICKS {
            app.world_mut().resource_mut::<ClassBRemapLog>().clear();
            for (i, body) in bodies.iter().enumerate() {
                let (attack, shield, aim, movement) = press_on(tick, i);
                let mut control = app.world_mut().get_mut::<ActorControl>(*body).unwrap();
                control.0.set_melee_pressed(attack);
                control.0.set_shield_held(shield);
                control.0.aim = ae::LocalAxes::new(aim[0], aim[1]);
                control.0.locomotion = ae::LocalAxes::new(movement[0], movement[1]);
                control.0.set_blink_pressed(blink_on(tick, i));
            }
            app.world_mut().run_schedule(Sim);
            let mut out: BTreeMap<usize, Vec<String>> = BTreeMap::new();
            for request in app.world_mut().resource_mut::<Messages<ambition_combat::damage_box::DamageBoxRequest>>().drain() {
                let damage_box = request.damage_box;
                out.entry(index(request.owner)).or_default().push(format!(
                    "Strike {{ center: {:?}, half_extent: {:?}, shape: {:?}, damage: {}, knockback: {:?}, lifetime_s: {} }}",
                    request.center, damage_box.half_extent, damage_box.shape, damage_box.damage,
                    damage_box.knockback, damage_box.lifetime_s,
                ));
            }
            for vfx in app.world_mut().resource_mut::<Messages<ambition_vfx::vfx::VfxInRoom>>().drain() {
                out.entry(usize::MAX).or_default().push(trace_vfx(vfx));
            }
            let sounds: Vec<_> = app
                .world_mut()
                .resource_mut::<Messages<ambition_sfx::OwnedSfxMessage>>()
                .drain()
                .collect();
            for sound in sounds {
                out.entry(usize::MAX).or_default().push(format!("{:?}", sound.request));
            }
            let remaps: Vec<_> = app
                .world()
                .resource::<ClassBRemapLog>()
                .entries()
                .iter()
                .map(|entry| (index(entry.body), format!("remap {:?}", entry.kind)))
                .collect();
            for (i, remap) in remaps {
                out.entry(i).or_default().push(remap);
            }
            // Compare presentation as a set. Strike requests keep their order.
            if let Some(presented) = out.get_mut(&usize::MAX) {
                presented.sort();
            }
            for (i, body) in bodies.iter().enumerate() {
                let kin = app.world().get::<BodyKinematics>(*body).unwrap();
                let cooldown = app
                    .world()
                    .get::<ambition_platformer2d::abilities::ability_cooldown::AbilityCooldown>(*body)
                    .map(|c| c.remaining);
                let mana = ambition_platformer2d::abilities::mana::level(
                    app.world().get::<ambition_platformer2d_core::resources::ActorResources>(*body),
                )
                .map(|l| l.current);
                let mark = app
                    .world()
                    .get::<ambition_platformer2d::abilities::traversal::mark_recall::PlayerMark>(*body)
                    .map(|m| (m.pos, m.room));
                out.entry(i).or_default().push(format!(
                    "at {:?} moving {:?} facing {} mana {mana:?} cooldown {cooldown:?} mark {mark:?}",
                    kin.pos, kin.vel, kin.facing
                ));
            }
            trace.push(out);
            app.world_mut().resource_mut::<ambition_time::SimTick>().0 += 1;
        }
        trace
    }

    /// How many times each body was moved: each transit is a Class-B remap.
    fn blinks(trace: &Trace) -> Vec<usize> {
        (0..BODIES.len())
            .map(|i| trace.iter().flat_map(|t| t[&i].iter()).filter(|line| line.starts_with("remap")).count())
            .collect()
    }

    /// How many times each body was pulled: each pull arms the cooldown, so
    /// it is a tick on which the cooldown went up.
    fn pulls(trace: &Trace) -> Vec<usize> {
        let cooldown = |line: &str| -> f32 {
            line.split("cooldown Some(").nth(1).and_then(|rest| rest.split(')').next()?.parse().ok()).unwrap_or(0.0)
        };
        (0..BODIES.len())
            .map(|i| {
                let left: Vec<f32> = trace.iter().map(|t| cooldown(t[&i].last().unwrap())).collect();
                std::iter::once(0.0).chain(left.iter().copied()).zip(&left).filter(|(was, now)| **now > *was).count()
            })
            .collect()
    }

    #[test]
    fn transit_modules_respect_body_capabilities_walls_and_rooms() {
        for item in [&DIVE, &MARK_RECALL, &GRAPPLE] {
            let linked = run(false, item);
            let moved = (item.count)(&linked);
            // ⭐ The premise: the module moved the bodies it should.
            assert!((item.moves)(&moved), "{}: the module moved {moved:?}", item.item);
            // The premise of the wall: a move of the body in #1 stopped short
            // of the wall at x = 380 (its right side at the wall, less a
            // margin), not the full distance on.
            let x = |line: &str| -> Option<f32> { line.strip_prefix("at Vec2(")?.split(',').next()?.parse().ok() };
            let xs: Vec<f32> = linked.iter().filter_map(|t| t[&0].last().and_then(|s| x(s))).collect();
            assert!(
                !item.along
                    || xs.windows(2).any(|w| w[1] > w[0] && w[1] - w[0] < 139.0 && w[1] + 12.0 <= 380.0 && w[1] + 12.0 > 360.0),
                "{}: no move of the body in #1 stopped at the wall: {xs:?}",
                item.item
            );
            // The premise of the room rule: body 1 pressed Blink while its only
            // mark was in the other room.
            let first_mark_of_its_own = linked.iter().position(|t| t[&1].iter().any(|l| l.contains("mark Some((Some(Vec2(") && !l.contains("500.0, 300.0")));
            let early_blink = (0..TICKS).find(|&t| blink_on(t, 1)).expect("body 1 presses Blink");
            assert!(
                first_mark_of_its_own.is_none_or(|t| t > early_blink),
                "{}: body 1 marked before its first Blink",
                item.item
            );
            // The premise of the miss: a grapple line that met no wall plays
            // its sound and pulls nothing.
            // A sound line names its id by hash.
            let dash = format!("{:?}", ambition_sfx::ids::PLAYER_DASH);
            let dashes = linked.iter().flat_map(|t| t.get(&usize::MAX).into_iter().flatten()).filter(|l| l.contains(&dash)).count();
            assert!(
                item.item != "grapple" || dashes > moved.iter().sum::<usize>(),
                "grapple: {dashes} sounds and {moved:?} pulls: no miss"
            );
        }
    }

    #[test]
    fn transit_wasm_matches_linked_modules() {
        for item in [&DIVE, &MARK_RECALL, &GRAPPLE] {
            let linked = run(false, item);
            let wasm = run(true, item);
            assert_eq!(
                crate::bosses::specials::module_parity_tests::quantize(&wasm),
                crate::bosses::specials::module_parity_tests::quantize(&linked),
                "{}",
                item.item
            );
        }
    }
}
