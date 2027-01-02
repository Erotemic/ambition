use ambition_demo_mary_o_app::build_demo_app;
use bevy::prelude::*;

fn settle(app: &mut App) {
    for _ in 0..8 {
        app.update();
    }
}

#[test]
fn a_spawned_snake_is_tagged_by_the_demo_that_owns_its_shell() {
    use ambition_demo_mary_o::snake::{SNAKE_BRAIN_KEY, SNAKE_SHEET_TARGET};
    let served = |app: &mut App| {
        let snakes = ambition_demo_mary_o::snake::snakes(app.world_mut());
        snakes.into_iter().filter(|(snake, _)| ambition_demo_mary_o::snake::is_served(app.world(), *snake)).count()
    };

    let mut app = build_demo_app();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f32(1.0 / 60.0),
    ));
    settle(&mut app);

    let before = served(&mut app);

    // Ask the engine for a snake exactly as the level's staging does.
    app.world_mut()
        .write_message(ambition_platformer2d::actor::SpawnActorRequest {
            id: "scripted_snake".to_string(),
            name: ambition_demo_mary_o::pack::PACK.display_name("solid_snake"),
            pos: Vec2::new(600.0, 300.0),
            half_size: Vec2::new(14.0, 16.0),
            faction: ambition_platformer2d::actor::ActorFaction::Enemy,
            grudge_against: None,
            kind: ambition_platformer2d::actor::SpawnActorKind::Enemy {
                brain: ambition_platformer2d::character::CharacterBrain::Custom(
                    SNAKE_BRAIN_KEY.to_string(),
                ),
                // the character, exactly as 1-1's placements author it. The shell is
                // the character's, so the character is the subject under test.
                character: SNAKE_SHEET_TARGET.into(),
            },
        });
    settle(&mut app);

    // The shell module serves each body whose brain is the snake's: it keeps
    // the shell's record on it.
    let tagged = served(&mut app);
    assert_eq!(
        tagged,
        before + 1,
        "the engine built the snake without its shell — a snake without one \
         never shells, which is exactly how this shipped broken"
    );
}
