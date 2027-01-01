//! Outlander's theme, HUD, shop, look and rules are the files of `content/`.
//! The module names the pack once, and this plays the game and sees each act.
#![cfg(feature = "visible")]

use ambition_platformer2d::actor::{BodyKinematics, BodyWallet, PrimaryPlayer};
use ambition_platformer2d::sim::{FeelTuning, Feels};
use ambition_platformer2d::world::looks::{look_of_cast, Looks};
use ambition_platformer2d::world::panels::PanelViews;
use ambition_platformer2d::world::scoped_rules::DeclaredRules;
use ambition_platformer2d::world::ui_theme::{UiTheme, UiThemes};
use bevy::ecs::system::SystemState;
use bevy::prelude::*;

fn steps(app: &mut App, count: usize) {
    for _ in 0..count {
        app.update();
    }
}

fn tap(app: &mut App, key: KeyCode) {
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
    steps(app, 4);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
    steps(app, 4);
}

fn words(app: &mut App) -> Vec<String> {
    app.world_mut().query::<&Text>().iter(app.world()).map(|text| text.0.clone()).collect()
}

#[test]
fn the_files_of_the_pack_act_in_the_game() {
    let mut app = outlander::stepped_windowed_app();
    outlander::activate_outlander(&mut app).expect("the session starts");
    steps(&mut app, 60);

    let world = app.world_mut();
    let theme = SystemState::<UiThemes>::new(world).get(world).unwrap().here();
    assert_ne!(theme.colors.title, UiTheme::engine("engine.paper").unwrap().colors.title, "ui_theme.ron");
    let feel = SystemState::<Feels>::new(world).get(world).unwrap().of_the_one_room();
    assert_eq!(feel.hazard_respawn_invulnerability_time, 2.0, "room_rules.ron");
    assert_ne!(FeelTuning::default().hazard_respawn_invulnerability_time, 2.0, "control");
    assert!(look_of_cast(world.resource::<DeclaredRules<Looks>>(), "outlander_sentry").is_some(), "looks.ron: the sentry has no look");

    let body = world.query_filtered::<Entity, (With<PrimaryPlayer>, With<BodyKinematics>)>().single(world).expect("one player");
    world.get_mut::<BodyWallet>(body).expect("a purse").balance = 3;
    steps(&mut app, 4);
    let hud = words(&mut app);
    assert!(!hud.iter().any(|text| text.contains("West to the hollow")));
    for word in ["STRENGTH", "3 shells"] {
        assert!(hud.iter().any(|text| text.contains(word)), "hud.ron: no {word:?} in {hud:?}");
    }

    ambition_platformer2d::runtime::panels::open_panel(app.world_mut(), body, outlander::OUTLANDER_SHOP).expect("panels.ron");
    steps(&mut app, 30);
    tap(&mut app, KeyCode::ArrowDown);
    tap(&mut app, KeyCode::Enter);
    let coins = app.world().get::<BodyWallet>(body).unwrap().balance;
    assert_eq!(coins, 1, "the map costs 2 shells; the panel is {:?}", app.world().resource::<PanelViews>());
    assert!(words(&mut app).iter().any(|text| text.contains("West to the hollow")));

    // rules.rhai: a touch of the sentry is a blow, and the ridge counts it.
    assert!(!words(&mut app).iter().any(|text| text.contains("BLOWS")), "premise: no blow yet");
    // Goodbye closes the shop.
    tap(&mut app, KeyCode::ArrowDown);
    tap(&mut app, KeyCode::Enter);
    assert!(app.world().resource::<PanelViews>().0.is_empty(), "premise: the shop is shut");
    let world = app.world_mut();
    let sentry = world.query_filtered::<&BodyKinematics, Without<PrimaryPlayer>>().iter(world).next().expect("the sentry").pos;
    world.get_mut::<BodyKinematics>(body).unwrap().pos = sentry;
    steps(&mut app, 30);
    let hud = words(&mut app);
    assert!(hud.iter().any(|text| text == "BLOWS 1"), "rules.rhai: {hud:?}");

    // The rest of ten seconds of play.
    steps(&mut app, 450);
}

/// A game draws its panels itself. Its drawer reads `PanelViews` and nothing
/// else, and the panel is the same one.
#[test]
fn a_game_draws_the_shop_itself() {
    use ambition_platformer2d::app::prelude::{GameModule, ModuleDraft, Part};

    #[derive(Component)]
    struct OwnPanel;
    fn draw(mut commands: Commands, views: Res<PanelViews>, drawn: Query<Entity, With<OwnPanel>>) {
        if !views.is_changed() {
            return;
        }
        drawn.iter().for_each(|entity| commands.entity(entity).despawn());
        for (_, view) in &views.0 {
            let rows: Vec<String> = view.rows.iter().map(|row| format!("{} ({})", row.text, row.price)).collect();
            commands.spawn((OwnPanel, Text::new(format!("{}: {}", view.title, rows.join(", ")))));
        }
    }
    struct OwnDrawer;
    impl GameModule for OwnDrawer {
        fn define(&self, module: &mut ModuleDraft) {
            module.replace(Part::Panels, |app: &mut App| {
                app.add_systems(Update, draw);
            });
        }
    }
    let engine_boxes = |app: &mut App| app.world_mut().query::<&Name>().iter(app.world()).filter(|name| name.as_str() == "panel box").count();

    let plain = outlander::stepped_windowed_app();
    let mut own = ambition_standard_game::standard(outlander::OutlanderModule).mount(OwnDrawer).without_gpu().build();
    ambition_platformer2d::app::finish_stepped_app(&mut own);
    ambition_platformer2d::app::enable_manual_stepping(&mut own);
    for (mut app, boxes) in [(plain, 1), (own, 0)] {
        outlander::activate_outlander(&mut app).expect("the session starts");
        let world = app.world_mut();
        let body = world.query_filtered::<Entity, With<PrimaryPlayer>>().single(world).expect("one player");
        ambition_platformer2d::runtime::panels::open_panel(world, body, outlander::OUTLANDER_SHOP).unwrap();
        steps(&mut app, 30);
        assert_eq!(engine_boxes(&mut app), boxes, "the boxes that the engine draws");
        let own = words(&mut app).contains(&"Ridge supplies: What's new? (0), Map of the ridge (2), Goodbye (0)".to_string());
        assert_eq!(own, boxes == 0, "{:?}", words(&mut app));
    }
}
