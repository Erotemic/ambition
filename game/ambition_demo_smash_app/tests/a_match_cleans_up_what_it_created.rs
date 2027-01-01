//! Nothing a match put in the world outlives the match.
//!
//! Ending a match must clean up everything the match created, for example a
//! mine laid during it. The ruleset stamps `MatchScoped` where an object is
//! created, and the engine's `sweep_objects_from_ended_matches` in
//! `CombatSet::Trigger` removes it.
//! The smash ruleset's world objects are its portals (`portal.rs`) and the
//! module entities of its modules (bomb, bolt, mine, spring), stamped by
//! kind; without the sweep each ends only by its own rule (fuse, trigger,
//! lifetime, next cast).
//!
//! The test names the move, not the marker: it dispatches the authored
//! `smash.place_mine` technique and asks only whether that object survived
//! the boundary. Any mechanism that ends a match's objects satisfies it.

use ambition_demo_smash_app::build_demo_app;
use ambition_platformer2d::actor::MatchSeat;
use bevy::prelude::*;

/// Seat a one-stock match on the gameplay route.
fn start_a_match(app: &mut App) {
    let mut roster = ambition_demo_smash::smash_roster_at_levels(&ambition_demo_smash::smash_pack::PACK.prepared(), 
        [
            ambition_demo_smash::SMASH_CHARACTER_ID,
            ambition_demo_smash::SMASH_OPPONENT_ID,
        ],
        &[5, 5],
    );
    // One stock, so the match decides inside an affordable budget. The pace
    // is tuning; the boundary is under test.
    roster.rules.stocks = Some(1);
    app.world_mut().insert_resource(roster);
    app.world_mut()
        .write_message(ambition_platformer2d::game_shell::ShellCommand::GoTo(
            ambition_platformer2d::game_shell::ShellRouteId::new(
                ambition_demo_smash::SMASH_GAMEPLAY_ROUTE,
            ),
        ));
}

fn seats(app: &mut App) -> usize {
    let world = app.world_mut();
    let mut query = world.query::<&MatchSeat>();
    query.iter(world).count()
}

#[test]
fn nothing_a_match_created_survives_into_the_next_one() {
    let mut app = build_demo_app();
    // The mine belongs to the Polygon move in the main game. Its item
    // must be available when this test gives that move to a demo fighter.
    app.insert_resource(ambition_platformer2d::characters::held_items::test_held_items().clone());
    for _ in 0..30 {
        app.update();
    }
    start_a_match(&mut app);
    for _ in 0..120 {
        app.update();
    }
    assert!(
        seats(&mut app) >= 2,
        "the first match never seated its fighters, so this test never reached \
         the boundary it is about"
    );

    // Place the mine through the game; do not spawn it by hand. An entity
    // the ruleset never created carries none of what the ruleset stamps on
    // its own objects. So dispatch the authored technique for a seated
    // fighter and let the real spawn path run.
    let placer = {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &MatchSeat)>();
        let mut seats: Vec<(Entity, usize)> =
            q.iter(world).map(|(e, s)| (e, s.0)).collect();
        seats.sort_by_key(|(_, seat)| *seat);
        seats.first().map(|(e, _)| *e).expect("a seated fighter")
    };
    app.world_mut().write_message(
        ambition_platformer2d::characters::brain::ActorActionMessage { action_interval: None,
            actor: placer,
            request:
                ambition_platformer2d::characters::brain::action_set::ActionRequest::Special {
                    spec:
                        ambition_platformer2d::characters::brain::action_set::SpecialActionSpec::Special(
                            ambition_platformer2d::entity_catalog::smash_mine::PLACE_MINE.to_string(),
                        ),
                    params: ambition_platformer2d::entity_catalog::ParamValue::from_typed(
                        &ambition_platformer2d::entity_catalog::smash_mine::PlaceMineParams {
                            arm_s: 0.05,
                            damage: 1,
                            blast_radius: 8.0,
                            item_id: "polygon_mine".to_string(),
                            offset: (0.0, 0.0),
                            half_extents: (6.0, 6.0),
                            knockback: 1.7,
                            blast_s: 0.08,
                        },
                    )
                    .expect("mine params serialize"),
                },
            move_instance: None,
        },
    );
    app.update();

    let planted = {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &ambition_platformer2d::abilities::module_entity::ModuleEntity)>();
        let found: Vec<Entity> = q
            .iter(world)
            .filter(|(_, entity)| entity.kind == ambition_demo_smash::mine::MINE)
            .map(|(mine, _)| mine)
            .collect();
        assert_eq!(
            found.len(),
            1,
            "the authored mine technique placed {} mines; this test needs exactly \
             one so it can ask whether THAT object survived the boundary",
            found.len()
        );
        found[0]
    };

    // Run the match out. A one-stock match decides well inside this.
    for _ in 0..5_400 {
        app.update();
        if seats(&mut app) < 2 {
            break;
        }
    }

    start_a_match(&mut app);
    for _ in 0..240 {
        app.update();
    }

    // The second match must exist, or "survived into the next match" is
    // about a world with no next match.
    assert!(
        seats(&mut app) >= 2,
        "the second match never seated its fighters, so the assertion below \
         would be measuring a boundary that was never crossed"
    );

    assert!(
        app.world().get_entity(planted).is_err(),
        "a mine placed during the first match is still in the world during the \
         second. Ending a match has to end what the match created: the ruleset \
         spawns at five sites (bomb, bolt, mine, portal, spring) and none of \
         them is despawned at a boundary, so every one of them outlives its \
         match. ⇒ The fix wants ONE owner for that lifetime, not five systems \
         each remembering."
    );
}
