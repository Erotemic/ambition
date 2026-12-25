//! A broken solid breakable whose time is up, with something in its place.
//! The solid is 24 px at (100, 88), on a floor whose top is y = 100.

use super::*;
use ae::crush::SolidReturnRule;
use ambition_characters::actor::{BodyHealth, Health};
use ambition_interaction::{Breakable, BreakableCollision, BreakableState};
use ambition_platformer2d_shared_tangle::{gravity::BaseGravity, lifecycle::RoomInstanceRoot};

const SOLID: ae::Vec2 = ae::Vec2::new(100.0, 88.0);
const ROOM: LiveRoomInstance = LiveRoomInstance::ACTIVATION;

fn wall(name: &str, x: f32, y: f32, w: f32, h: f32) -> ae::Block {
    ae::Block::solid(name, ae::Vec2::new(x, y), ae::Vec2::new(w, h))
}

fn left_wall() -> ae::Block { wall("left", 80.0, 0.0, 6.0, 100.0) }
fn right_wall() -> ae::Block { wall("right", 114.0, 0.0, 6.0, 100.0) }

fn app(walls: Vec<ae::Block>) -> (App, Entity) {
    let mut app = App::new();
    app.insert_resource(GameplayBanner::default());
    app.insert_resource(WorldTime::new(0.1, 0.1));
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_systems(Update, update_ecs_breakables);
    let mut blocks = vec![wall("floor", 0.0, 100.0, 400.0, 20.0)];
    blocks.extend(walls);
    let world = ae::World::new("room", ae::Vec2::new(400.0, 200.0), ae::Vec2::ZERO, blocks);
    app.world_mut().spawn((RoomInstanceRoot, ROOM, ae::RoomGeometry(world)));
    let mut state = Breakable::new("brk", 1);
    state.collision = BreakableCollision::Solid;
    state.state = BreakableState::Broken;
    let solid = app.world_mut().spawn((
        FeatureSimEntity, FeatureId::new("brk"), FeatureName::new("Crate"), InRoomInstance(ROOM),
        CenteredAabb::from_center_size(SOLID, ae::Vec2::splat(24.0)), BreakableFeature::new(state), RespawnTimer(0.0),
    )).id();
    (app, solid)
}

fn item(app: &mut App, name: &str, pos: ae::Vec2) -> Entity {
    app.world_mut().spawn((
        GroundItem::at_rest(Default::default(), pos, ae::Vec2::splat(5.0)),
        SettledItem::default(), SimId::placement(name), InRoomInstance(ROOM),
    )).id()
}

fn body(app: &mut App, health: i32) -> Entity {
    let mut pool = Health::new(3);
    pool.current = health;
    app.world_mut().spawn((
        ae::BodyKinematics { pos: ae::Vec2::new(98.0, 80.0), canonical_size: ae::Vec2::new(20.0, 40.0), ..Default::default() },
        BodyHealth::new(pool), InRoomInstance(ROOM),
    )).id()
}

fn at(app: &App, entity: Entity) -> ae::Vec2 { app.world().get::<ae::BodyKinematics>(entity).unwrap().pos }
fn returned(app: &App, solid: Entity) -> bool { !app.world().get::<BreakableFeature>(solid).unwrap().broken() }

const LEFT: ae::Vec2 = ae::Vec2::new(96.0, 95.0);

#[test]
fn an_item_is_moved_out_and_the_solid_returns() {
    let (mut app, solid) = app(vec![]);
    let item = item(&mut app, "axe", LEFT);
    app.update();
    assert!(returned(&app, solid));
    assert_eq!(at(&app, item), ae::Vec2::new(83.0, 95.0));
    assert!(app.world().get::<SettledItem>(item).is_none(), "awake, so it falls where there is no floor");
    let sweep = app.world().get::<ae::SweepSample>(item).unwrap();
    assert_eq!((sweep.prev, sweep.curr), (at(&app, item), at(&app, item)), "the move is no flight");
}

#[test]
fn a_wall_sends_the_item_to_the_far_side_and_two_make_the_solid_wait() {
    let (mut one, solid) = app(vec![left_wall()]);
    let moved = item(&mut one, "axe", LEFT);
    one.update();
    assert!(returned(&one, solid));
    assert_eq!(at(&one, moved), ae::Vec2::new(117.0, 95.0));

    let (mut two, solid) = app(vec![left_wall(), right_wall()]);
    let kept = item(&mut two, "axe", LEFT);
    two.update();
    assert!(!returned(&two, solid));
    assert_eq!(at(&two, kept), LEFT);
}

/// One item that cannot go keeps the others where they are.
#[test]
fn a_living_body_or_a_hanging_item_keeps_every_item_in_place() {
    for hanging in [false, true] {
        let (mut app, solid) = app(vec![]);
        let loose = item(&mut app, "axe", LEFT);
        if hanging {
            let apple = item(&mut app, "apple", LEFT);
            app.world_mut().entity_mut(apple).insert(HangingItem::for_seconds(5.0));
        } else {
            body(&mut app, 3);
        }
        app.update();
        assert!(!returned(&app, solid));
        assert_eq!(at(&app, loose), LEFT);
    }
}

#[test]
fn a_held_item_a_dead_body_and_another_room_do_not_stop_it() {
    let (mut app, solid) = app(vec![left_wall(), right_wall()]);
    let dead = body(&mut app, 0);
    let held = item(&mut app, "axe", LEFT);
    app.world_mut().entity_mut(held).insert(ItemCustody::Held { holder: dead });
    let next = ROOM.next();
    app.world_mut().spawn((RoomInstanceRoot, next));
    let elsewhere = item(&mut app, "bow", LEFT);
    app.world_mut().entity_mut(elsewhere).insert(InRoomInstance(next));
    app.update();
    assert!(returned(&app, solid));
    assert_eq!([at(&app, held), at(&app, elsewhere)], [LEFT; 2]);
}

#[test]
fn in_sideways_gravity_the_item_moves_along_that_floor() {
    let (mut app, solid) = app(vec![]);
    app.insert_resource(BaseGravity::in_room(Some(ROOM), ae::Vec2::X));
    let item = item(&mut app, "axe", ae::Vec2::new(100.0, 84.0));
    app.update();
    assert!(returned(&app, solid));
    assert_eq!(at(&app, item), ae::Vec2::new(100.0, 71.0));
}

/// The game's rule changes the result, and the solid's own rule wins over it.
#[test]
fn the_solids_own_rule_wins_over_the_games() {
    use SolidReturn::{Push, Wait};
    let run = |game: SolidReturnRule, own: Option<SolidReturn>| {
        let (mut app, solid) = app(vec![]);
        app.insert_resource(CrushPolicy { returning: game, ..Default::default() });
        app.world_mut().get_mut::<BreakableFeature>(solid).unwrap().solid_return = own;
        let item = item(&mut app, "axe", LEFT);
        app.update();
        (returned(&app, solid), at(&app, item) != LEFT)
    };
    let waits = SolidReturnRule { items: Wait, bodies: Wait };
    assert_eq!(run(waits, None), (false, false));
    assert_eq!(run(waits, Some(Push)), (true, true));
    assert_eq!(run(SolidReturnRule::default(), Some(Wait)), (false, false));
}

/// A pushed body keeps its speed. One that something else holds is not pushed.
#[test]
fn a_game_can_push_a_living_body_that_nothing_holds() {
    for held in [false, true] {
        let (mut app, solid) = app(vec![]);
        app.insert_resource(CrushPolicy {
            returning: SolidReturnRule { bodies: SolidReturn::Push, ..Default::default() }, ..Default::default()
        });
        let body = body(&mut app, 3);
        app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap().vel = ae::Vec2::new(7.0, 0.0);
        let kin = *app.world().get::<ae::BodyKinematics>(body).unwrap();
        app.world_mut().entity_mut(body).insert(ae::SweepSample::at_rest(kin, ae::Vec2::Y));
        if held {
            app.world_mut().entity_mut(body).insert(ae::PoseOwnedExternally::only(ae::PoseHold::Capture));
        }
        app.update();
        assert_eq!(returned(&app, solid), !held);
        let x = if held { 98.0 } else { 78.0 };
        assert_eq!(at(&app, body), ae::Vec2::new(x, 80.0));
        assert_eq!(app.world().get::<ae::SweepSample>(body).unwrap().curr, at(&app, body), "its path ends where it is");
        assert_eq!(app.world().get::<ae::BodyKinematics>(body).unwrap().vel.x, 7.0);
    }
}
