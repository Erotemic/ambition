//! A game that the engine has never heard of adds a sword: one row of data, its
//! art and a placement, through the public builder, with no Rust for the item.

use crate::game::GameDescription;
use bevy::prelude::*;

use super::EmbeddedPack;
use crate::app::{GameModule, ModuleDraft, ModuleManifest, PlatformerApp};
use crate::combat::held_items::HeldItem;
use crate::input::ControlButton;
use crate::world::prelude::*;

static PACK: EmbeddedPack = EmbeddedPack::new(
    r#"(id: "bone_game", version: "1.0.0", namespace: "bone_game", requires: [], sources: [
        (path: "held_items.ron", schema: "held_items", version: 1),
        (path: "held_item_art.ron", schema: "held_item_art", version: 1),
    ])"#,
    &[
        ("held_items.ron", r#"{ "bone_sword": (like: "engine.sword", melee: Some(Swipe((
            windup_s: 0.08, active_s: 0.10, recover_s: 0.16, damage: 2, reach_px: 46.0,
        )))) }"#),
        ("held_item_art.ron", r#"{ "bone_sword": (path: "game://bone_sword.png", size: (46.0, 10.0), grip: Some(0.1)) }"#),
    ],
);

const CAST: &str = r#"(
    brain_presets: { "still": StandStill },
    action_set_presets: { "fists": (melee: Some(Swipe(windup_s: 0.1, active_s: 0.1, recover_s: 0.1, damage: 1, reach_px: 20.0)), ranged: None, move_style: Walk, special: None) },
    characters: { "digger": (
        display_name: "Digger", manifest: "game://digger_spritesheet.ron", tier: MainHall, body_kind: Standard,
        composition: None, default_brain: "still", default_action_set: "fists", tags: ["player"],
    ) },
)"#;

struct SwordData;

impl Plugin for SwordData {
    fn build(&self, app: &mut App) {
        PACK.state_held_items(app, "bone_game");
        PACK.state_held_item_art(app, "bone_game");
    }
}

struct BoneGame;

impl GameModule for BoneGame {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest::new("bone_game")
    }

    fn define(&self, module: &mut ModuleDraft) {
        let world = AuthoredWorld::new(
            "Bone pit",
            Vec2::new(960.0, 540.0),
            Vec2::new(200.0, 436.0),
            vec![Block::solid("floor", Vec2::new(0.0, 500.0), Vec2::new(960.0, 40.0))],
        );
        let mut room = RoomSpec::new("pit", world);
        room.metadata.mode = Some("bone_game".to_owned());
        room.ground_items.push(crate::world::rooms::GroundItemSpec {
            id: "the_sword".into(),
            name: "Bone sword".into(),
            held_item: "bone_sword".into(),
            pos: Vec2::new(200.0, 480.0),
            half_extent: Vec2::splat(24.0),
            regrow_seconds: None,
            regrow_limit: None,
            hang_seconds: None,
            errand_only_where_placed: false,
        });
        module
            .game(
                GameDescription::new("bone_game", "Bone game")
                    .start("pit", "digger"),
            )
            .room(room.metadata.clone())
            .characters(CAST)
            .no_audio()
            .content_pack(&PACK)
            .rooms(vec![room])
            .capability(SwordData);
    }
}

fn hand(app: &mut App) -> Option<(String, Option<i32>)> {
    let mut hands = app.world_mut().query_filtered::<&HeldItem, With<crate::actor::PrimaryPlayer>>();
    let held = hands.iter(app.world()).next()?;
    Some((held.id().to_string(), held.spec.melee.map(|melee| melee.damage())))
}

fn step(app: &mut App, ticks: usize, press: impl Fn(&mut crate::sim::ControlFrame)) {
    for tick in 0..ticks {
        let mut frame = crate::sim::ControlFrame::default();
        if tick == 0 {
            press(&mut frame);
        }
        crate::sim::drive_control_frame(app.world_mut(), frame);
        app.update();
    }
}

/// Pick the sword up, swing it, throw it. A rollback host does each tick again
/// from a restored snapshot and compares checksums, so a pick up that a rewind
/// forgets is a session that is not healthy.
#[test]
fn a_game_adds_a_sword_with_one_row() {
    let mut app = PlatformerApp::headless().rollback(1).mount(BoneGame).build();
    crate::rollback::start(&mut app, crate::rollback::RollbackPlan::new())
        .unwrap_or_else(|refused| panic!("the session does not start: {refused}"));
    step(&mut app, 30, |_| {});
    assert_eq!(hand(&mut app), None);

    step(&mut app, 30, |frame| frame.set_pressed(ControlButton::ATTACK, true));
    assert_eq!(hand(&mut app), Some(("bone_sword".into(), Some(2))), "the press picks the sword up");

    step(&mut app, 4, |frame| frame.set_pressed(ControlButton::ATTACK, true));
    let mut playing = app.world_mut().query_filtered::<&crate::combat::moveset::MovePlayback, With<crate::actor::PrimaryPlayer>>();
    assert_eq!(playing.iter(app.world()).count(), 1, "Attack with the sword is a swing");
    step(&mut app, 60, |_| {});

    step(&mut app, 30, |frame| {
        frame.set_held(ControlButton::SHIELD, true);
        frame.set_pressed(ControlButton::ATTACK, true);
    });
    assert_eq!(hand(&mut app), None, "Shield and Attack throws it");
    let health = crate::rollback::health(&app);
    assert!(health.is_healthy(), "the session desynced: {health:?}");
}
