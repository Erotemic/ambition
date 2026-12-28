//! The first game of an author who has drawn nothing: rooms of blocks, one
//! character, and no word about a theme, a sheet, a key or a sound.
//! `StandardGame` gives the rest. `outlander_picture OUT.png --first` shows it.

use ambition_platformer2d::app::{
    prelude::{GameDescription, RoomLink},
    GameModule, ModuleDraft, PlatformerApp,
};
use ambition_platformer2d::engine_core::Aabb;
use ambition_platformer2d::entity_catalog::{
    placements::{ChestSpec, InteractableSpec, InteractionKindSpec, PickupSpec, PlacementSchema},
    PickupKind,
};
use ambition_platformer2d::world::placements::PlacementRecord;
use ambition_platformer2d::world::prelude::*;
use ambition_platformer2d::world::rooms::{LoadingZone, LoadingZoneActivation};

pub const MEADOW: &str = "meadow";
pub const HERO: &str = "hero";

const FLOOR: f32 = 440.0;

/// A row with no `manifest`, so the hero has the standard sheet.
const CAST: &str = r#"(
    brain_presets: { "still": StandStill },
    action_set_presets: { "walks": (move_style: Walk, melee: None, ranged: None, special: None) },
    characters: {
        "hero": (
            display_name: "Hero", tier: MainHall, body_kind: Standard, composition: None,
            default_brain: "still", default_action_set: "walks", tags: ["player"],
        ),
    },
)"#;

pub struct FirstGame;

impl GameModule for FirstGame {
    fn define(&self, module: &mut ModuleDraft) {
        module
            .game(GameDescription::new("first_game", "My First Game").start(MEADOW, HERO))
            .characters(CAST)
            .rooms([meadow(), hut()])
            .links([RoomLink::both_ways((MEADOW, "door"), ("hut", "door"))]);
    }
}

fn standing(room: &mut RoomSpec, id: &str, x: f32, floor: f32, size: Vec2, schema: PlacementSchema) {
    let half = size * 0.5;
    room.placements.push(PlacementRecord::new(id.to_string(), schema, Aabb::new(Vec2::new(x, floor - half.y), half)));
}

fn door(x: f32) -> LoadingZone {
    let half = Vec2::new(22.0, 42.0);
    LoadingZone {
        presentation: Default::default(),
        id: "door".to_string(),
        name: "door".to_string(),
        activation: LoadingZoneActivation::Door,
        aabb: Aabb::new(Vec2::new(x, FLOOR - half.y), half),
    }
}

/// Ground, a hill of two steps, a plank to jump on, and one of each thing.
pub fn meadow() -> RoomSpec {
    let size = Vec2::new(1280.0, 540.0);
    let ground = |name: &str, x: f32, y: f32, w: f32| Block::solid(name, Vec2::new(x, y), Vec2::new(w, size.y - y));
    let world = AuthoredWorld::new(
        "Meadow",
        size,
        Vec2::new(180.0, FLOOR - 40.0),
        vec![
            ground("ground", 0.0, FLOOR, size.x),
            ground("step", 760.0, FLOOR - 64.0, 520.0),
            ground("hill", 960.0, FLOOR - 144.0, 320.0),
            Block::solid("west_edge", Vec2::new(-16.0, 0.0), Vec2::new(16.0, size.y)),
            Block::solid("east_edge", Vec2::new(size.x, 0.0), Vec2::new(16.0, size.y)),
            Block::one_way("plank", Vec2::new(400.0, FLOOR - 104.0), Vec2::new(192.0, 16.0)),
        ],
    );
    let mut room = RoomSpec::new(MEADOW, world);
    room.loading_zones.push(door(90.0));
    let coin = || PlacementSchema::Pickup(PickupSpec::new(PickupKind::Currency { amount: 1 }));
    for (k, x) in [440.0, 496.0, 552.0].into_iter().enumerate() {
        standing(&mut room, &format!("coin_{k}"), x, FLOOR - 118.0, Vec2::splat(18.0), coin());
    }
    let heart = PlacementSchema::Pickup(PickupSpec::new(PickupKind::Health { amount: 1 }));
    standing(&mut room, "heart", 850.0, FLOOR - 72.0, Vec2::splat(18.0), heart);
    let chest = ChestSpec { reward: Some(PickupKind::Currency { amount: 5 }), opened: false, look: None, renews: false };
    standing(&mut room, "chest", 640.0, FLOOR, Vec2::new(40.0, 32.0), PlacementSchema::Chest(chest));
    let switch = InteractableSpec::new("Pull", InteractionKindSpec::Custom("switch:lever:Toggle:".to_string()));
    standing(&mut room, "lever", 300.0, FLOOR, Vec2::new(30.0, 32.0), PlacementSchema::Interactable(switch));
    room.moving_platforms.push(ambition_platformer2d::world::platforms::MovingPlatformState::from_sweep(
        "lift", "lift", Vec2::new(620.0, FLOOR - 150.0), Vec2::new(96.0, 16.0), 90.0, 40.0,
    ));
    room
}

/// A room with the theme `none`: flat shapes.
fn hut() -> RoomSpec {
    let size = Vec2::new(640.0, 540.0);
    let world = AuthoredWorld::new(
        "Hut",
        size,
        Vec2::new(200.0, FLOOR - 40.0),
        vec![Block::solid("floor", Vec2::new(0.0, FLOOR), Vec2::new(size.x, size.y - FLOOR))],
    );
    let mut room = RoomSpec::new("hut", world);
    room.metadata.visual_profile.parallax_theme = Some("none".to_string());
    room.loading_zones.push(door(320.0));
    room
}

/// The game in a window, as its `main` would have it.
pub fn first_game() -> PlatformerApp {
    ambition_standard_game::standard(FirstGame)
}
