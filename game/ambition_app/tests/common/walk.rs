//! Walk the player out of its room with its own inputs: the surface graph of
//! the room for the player's own body, the input `follow_leg` gives for each
//! leg, Interact at a door, and the shipped room transition. No step puts the
//! body anywhere.
//!
//! The graph is built over the room as the body collides with it (the
//! authored blocks and each standing gate solid), with the other exits that
//! fire on overlap avoided: a leg through one takes the body to another room.
//!
//! Two drivers step a frame: the sim harness, by an `AgentAction`, and the
//! shipped App, by the keys of the arrows-and-ZXC preset. While a cutscene
//! plays, the walker presses confirm to dismiss its beats.

use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::engine_core::navigation::{follow_leg, LegFacts, LegPhase, LegProgress, NavLeg, NavNext};
use ambition_platformer2d::engine_core::AabbExt as _;
use ambition_platformer2d::world::navigation::NavGraph;
use bevy::prelude::{Entity, World};

/// The most frames one room may take to walk (60 s).
pub const FRAMES_FOR_A_ROOM: usize = 3600;

/// One frame of a player's input.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Press {
    /// The stick along the side axis, -1 to 1.
    pub axis: f32,
    /// Hold up: climb a wall, pull up from a ledge.
    pub up: bool,
    /// Hold down: with a jump press, fall through a one-way surface.
    pub down: bool,
    pub jump_pressed: bool,
    pub jump_held: bool,
    /// Hold Interact.
    pub interact: bool,
    /// Press the flight toggle.
    pub fly_toggle: bool,
    /// Press the dash (the burst).
    pub dash: bool,
    /// Press confirm: dismiss a beat of a cutscene.
    pub confirm: bool,
    /// Press Attack.
    pub attack: bool,
    /// Hold cancel: held long enough, it skips a playing cutscene. Only the
    /// pad walker holds it.
    pub cancel: bool,
}

/// A session that a player's input steps one frame at a time.
pub trait Walker {
    fn world(&self) -> &World;
    fn world_mut(&mut self) -> &mut World;
    fn step(&mut self, press: Press);
}

/// The sim harness, stepped by an `AgentAction` with an analog stick.
pub struct Pad<'a> {
    pub sim: &'a mut ambition_app::Platformer2dSimHarness,
    interact_was_held: bool,
}

impl<'a> Pad<'a> {
    pub fn new(sim: &'a mut ambition_app::Platformer2dSimHarness) -> Self {
        Self { sim, interact_was_held: false }
    }
}

impl Walker for Pad<'_> {
    fn world(&self) -> &World {
        self.sim.world()
    }

    fn world_mut(&mut self) -> &mut World {
        self.sim.world_mut()
    }

    fn step(&mut self, press: Press) {
        let interact = press.interact && !self.interact_was_held;
        self.interact_was_held = press.interact;
        self.sim.step(ambition_app::AgentAction {
            move_x: press.axis,
            // Up is toward -y in the body's local axes.
            move_y: match (press.up, press.down) {
                (true, false) => -1.0,
                (false, true) => 1.0,
                _ => 0.0,
            },
            jump: press.jump_pressed,
            jump_held: press.jump_held,
            interact,
            interact_held: press.interact,
            fly_toggle: press.fly_toggle,
            dash: press.dash,
            confirm: press.confirm,
            attack: press.attack,
            cancel_held: press.cancel,
            ..crate::common::base()
        });
    }
}

/// The shipped App, stepped by the keys of the arrows-and-ZXC preset. A key
/// is a button, so a part of the stick is the arrow held on that part of the
/// frames, as a player taps it to creep.
pub struct Keys<'a> {
    pub app: &'a mut bevy::app::App,
    hands: Hands,
}

/// What [`Keys`] holds from one frame to the next.
#[derive(Default)]
pub struct Hands {
    held: Vec<bevy::input::keyboard::KeyCode>,
    /// The part of a frame of arrow owed, from the stick of the frames before.
    duty: f32,
    /// A jump pressed while Jump is held is pressed on the next frame: a
    /// press is an edge, so the key is up for one frame first.
    jump_owed: bool,
    /// The step before asked for a press too. A leg's launch asks for the
    /// press on two frames running, and that is one press held: letting the
    /// key up between them would cut the jump short, as a released key does.
    pressed_before: bool,
}

impl<'a> Keys<'a> {
    pub fn new(app: &'a mut bevy::app::App) -> Self {
        Self::resume(app, Hands::default())
    }

    /// Go on with the keys that `hands` hold.
    pub fn resume(app: &'a mut bevy::app::App, hands: Hands) -> Self {
        Self { app, hands }
    }

    /// Give back the app with the keys still held.
    pub fn pause(mut self) -> Hands {
        std::mem::take(&mut self.hands)
    }

    fn hold(&mut self, key: bevy::input::keyboard::KeyCode, down: bool) {
        use leafwing_input_manager::prelude::Buttonlike;
        let held = self.hands.held.contains(&key);
        if down && !held {
            Buttonlike::press(&key, self.app.world_mut());
            self.hands.held.push(key);
        } else if !down && held {
            Buttonlike::release(&key, self.app.world_mut());
            self.hands.held.retain(|other| *other != key);
        }
    }
}

impl Drop for Keys<'_> {
    fn drop(&mut self) {
        for key in std::mem::take(&mut self.hands.held) {
            leafwing_input_manager::prelude::Buttonlike::release(&key, self.app.world_mut());
        }
    }
}

impl Walker for Keys<'_> {
    fn world(&self) -> &World {
        self.app.world()
    }

    fn world_mut(&mut self) -> &mut World {
        self.app.world_mut()
    }

    fn step(&mut self, press: Press) {
        use bevy::input::keyboard::KeyCode;
        self.hands.duty += press.axis.abs().min(1.0);
        let arrow = self.hands.duty >= 1.0;
        if arrow {
            self.hands.duty -= 1.0;
        }
        if press.axis == 0.0 {
            self.hands.duty = 0.0;
        }
        self.hold(KeyCode::ArrowLeft, arrow && press.axis < 0.0);
        self.hold(KeyCode::ArrowRight, arrow && press.axis > 0.0);
        self.hold(KeyCode::ArrowUp, press.up);
        self.hold(KeyCode::ArrowDown, press.down);
        self.hold(KeyCode::KeyF, press.interact);
        // Utility toggles flight; a toggle is a press, so the key is up again
        // on the next frame.
        self.hold(KeyCode::KeyD, press.fly_toggle);
        // Burst dashes; a press, so the key is up again on the next frame.
        self.hold(KeyCode::KeyC, press.dash);
        if press.confirm { super::opening_review::read(self.app); }
        self.hold(KeyCode::Space, press.confirm);
        // Attack is a press, so the key is up again on the next frame.
        self.hold(KeyCode::KeyX, press.attack);
        let jump_is_held = self.hands.held.contains(&KeyCode::KeyZ);
        if self.hands.jump_owed {
            self.hands.jump_owed = false;
            self.hold(KeyCode::KeyZ, true);
        } else if press.jump_pressed && jump_is_held && !self.hands.pressed_before {
            self.hands.jump_owed = true;
            self.hold(KeyCode::KeyZ, false);
        } else {
            self.hold(KeyCode::KeyZ, press.jump_pressed || press.jump_held);
        }
        self.hands.pressed_before = press.jump_pressed;
        self.app.update();
    }
}

/// The player's body entity.
/// Turn off the developer's "unlock all abilities" (the dev menu's toggle,
/// on by default in playtests and in the sim harness), so each room's
/// withheld verbs apply and the player has the kit the room was made for.
/// A walk that claims a level's kit starts with this.
pub fn the_designed_kit(walker: &mut impl Walker) {
    walker
        .world_mut()
        .resource_mut::<ambition_platformer2d::dev_tools::dev_tools::EditableAbilitySet>()
        .unlock_all_abilities = false;
    for _ in 0..10 {
        walker.step(Press::default());
    }
}

/// Run, one jump, a drop through, the strike and its pogo, in a room that
/// withholds no verb: what a player can do before the game gives more.
pub fn the_base_kit(walker: &mut impl Walker) {
    *walker.world_mut().resource_mut::<ambition_platformer2d::dev_tools::dev_tools::EditableAbilitySet>() =
        ambition_platformer2d::dev_tools::dev_tools::EditableAbilitySet {
            unlock_all_abilities: false,
            double_jump: false,
            wall_jump: false,
            wall_cling: false,
            wall_climb: false,
            ledge_grab: false,
            dash: false,
            double_dash: false,
            burst_dash: false,
            surge_dash: false,
            phase_dash: false,
            dodge: false,
            fly: false,
            fly_toggle: false,
            glide: false,
            blink: false,
            precision_blink: false,
            blink_through_soft_walls: false,
            blink_through_hard_walls: false,
            directional_special: false,
            shield: false,
            grab: false,
            morph: false,
            ranged: false,
            ..Default::default()
        };
    for _ in 0..10 {
        walker.step(Press::default());
    }
}

pub fn the_player(world: &mut World) -> Entity {
    world
        .query_filtered::<Entity, bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
        .single(world)
        .expect("one player")
}

/// The live room the player's body is in, by its room stamp: with a second
/// participant, two rooms can be live.
fn the_players_room(world: &World, player: Entity) -> Option<ambition_platformer2d::world::rooms::LiveRoomInstance> {
    world.get::<ambition_platformer2d::platformer::lifecycle::InRoomInstance>(player).map(|stamp| stamp.0)
}

/// The id of the live room the player's body is in.
pub fn the_players_room_id(world: &World, player: Entity) -> String {
    let live = ambition_platformer2d::world::rooms::live_room_definition_in(world, the_players_room(world, player))
        .expect("the player's room is live");
    live.id().to_string()
}

/// The collision overlay (the gate solids) of the live room the player is in.
fn the_players_overlay(world: &mut World, player: Entity) -> ambition_platformer2d::world::FeatureEcsWorldOverlay {
    let Some(room) = the_players_room(world, player) else {
        return ambition_platformer2d::platformer::lifecycle::sole_live_room_component::<
            ambition_platformer2d::world::FeatureEcsWorldOverlay,
        >(world)
        .expect("the live room has a collision overlay")
        .clone();
    };
    world
        .query::<(&ambition_platformer2d::world::rooms::LiveRoomInstance, &ambition_platformer2d::world::FeatureEcsWorldOverlay)>()
        .iter(world)
        .find(|(instance, _)| **instance == room)
        .map(|(_, overlay)| overlay.clone())
        .expect("the player's room has a collision overlay")
}

/// The player's body as a probe: its movement law, abilities and box.
fn the_players_body(world: &World, player: Entity) -> ae::BodyClusterScratch {
    let model = world.get::<ae::MotionModel>(player).expect("a movement law").clone();
    let abilities = world.get::<ae::BodyAbilities>(player).expect("abilities").abilities;
    let size = world.get::<ae::BodyKinematics>(player).expect("a body").size();
    let mut body = ae::BodyClusterScratch::new_with_abilities(ae::Vec2::ZERO, abilities);
    body.model = model;
    body.kinematics.canonical_size = size;
    body.base_size.base_size = size;
    body
}

/// The feet point on a surface where the body comes nearest to `zone`, an
/// overlap before a touch: a body that stands there is in an edge exit
/// beside the end of a floor.
/// The place to stand nearest the exit `zone` that a route from `feet`
/// reaches. The nearest surface can be one only the far side climbs to: the
/// steps up a floor shaft are under the drop beside them.
fn nearest_the_zone(graph: &NavGraph, zone: ae::Aabb, feet: ae::Vec2) -> Option<ae::Vec2> {
    let gap = |feet: ae::Vec2| {
        let body = ae::Aabb::new(feet - graph.ground.frame.down * graph.ground.half.y, graph.ground.half);
        let dx = (zone.min.x - body.max.x).max(body.min.x - zone.max.x);
        let dy = (zone.min.y - body.max.y).max(body.min.y - zone.max.y);
        if dx > 0.0 || dy > 0.0 {
            dx.max(0.0).hypot(dy.max(0.0))
        } else {
            -(dx * dy)
        }
    };
    let mut places: Vec<_> = (0..graph.ground.surfaces.len())
        .map(|index| graph.point_on(index, graph.ground.frame.along(zone.center())))
        .collect();
    places.sort_by(|a, b| gap(*a).total_cmp(&gap(*b)));
    places.iter().copied().find(|&goal| !matches!(graph.next(feet, goal), NavNext::NoRoute)).or(places.first().copied())
}

/// The surface graph of the player's room for the player's own body. It is
/// built over the authored geometry and its stationary collision overlay,
/// as the engine autopilot does. Each exit that fires
/// on overlap is avoided but `keep`: a leg through one takes the body to
/// another room.
fn the_players_graph(walker: &mut impl Walker, player: Entity, keep: Option<ae::Aabb>) -> Result<NavGraph, String> {
    let room = the_players_room_id(walker.world(), player);
    let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world::rooms::RoomSet,
    >(walker.world())
    .expect("the session keeps its room set")
    .clone();
    let definition = rooms.definition_by_id(&room).expect("the live room is authored");
    let exits: Vec<ae::Aabb> = rooms
        .spec(&definition)
        .loading_zones
        .iter()
        .filter(|zone| zone.is_ready(false) && Some(zone.aabb) != keep)
        .map(|zone| zone.aabb)
        .collect();
    let in_room = *walker.world().get::<ambition_platformer2d::platformer::lifecycle::InRoomInstance>(player)
        .expect("the player is in a room");
    let mut state = bevy::ecs::system::SystemState::<ambition_platformer2d::world::collision::CollisionWorld>::new(walker.world_mut());
    let collision = state.get(walker.world()).expect("collision inputs");
    let world = collision.room(Some(&in_room)).ok_or("the player's room is not live")?.still_solids();
    let frame = ae::MotionFrame::from_acceleration(ae::Vec2::new(0.0, ae::movement::GRAVITY)).expect("gravity");
    let body = the_players_body(walker.world(), player);
    NavGraph::build_avoiding(&world, &exits, &body, frame).ok_or_else(|| format!("`{room}` has no graph for the player"))
}

pub(crate) fn actor_navigation_graph(sim: &mut ambition_app::Platformer2dSimHarness, entity: Entity) -> (NavGraph, ae::Vec2) {
    use ambition_platformer2d::platformer::frame_env::ResolvedMotionFrame;
    use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
    use ambition_platformer2d::world::collision::CollisionWorld;
    use ambition_platformer2d::world::navigation::NavGraphKey;
    use bevy::ecs::system::SystemState;

    let mut state = SystemState::<CollisionWorld>::new(sim.world_mut());
    let world = sim.world();
    let kin = world.get::<ae::BodyKinematics>(entity).expect("actor body");
    let spec = world.get::<ae::MotionModel>(entity).expect("actor movement").spec();
    let abilities = world.get::<ae::BodyAbilities>(entity).expect("actor abilities").abilities;
    let base_size = *world.get::<ae::BodyBaseSize>(entity).expect("actor size");
    let frame = world.get::<ResolvedMotionFrame>(entity).expect("actor motion frame").get();
    let collision = state.get(world).expect("collision inputs");
    let room = collision.room(world.get::<InRoomInstance>(entity)).expect("actor's room");
    let key = NavGraphKey::new(room.base(), &[], spec, abilities, kin.canonical_size, kin.material, base_size, frame);
    let graph = NavGraph::build(room.base(), &key.probe_body(), frame).expect("actor navigation graph");
    let feet = kin.pos + graph.ground.frame.down * graph.ground.half.y;
    (graph, feet)
}

/// An exit a walk leaves its room by.
struct Exit<'a> {
    zone: ae::Aabb,
    door: bool,
    target: &'a str,
}

/// Walk from the live room through its exit to `target`, with the player's
/// own inputs. Returns the frames it took.
pub fn walk_through(walker: &mut impl Walker, target: &str) -> Result<usize, String> {
    walk_through_the_first_exit(walker, target, None, false)
}

/// Whether a long play walks every room it passes through
/// (`AMBITION_WALK_EVERY_ROOM=1`), or is put beside each plain exit
/// ([`pass_through`]). Each room's own walked check is where its ground is
/// tested; a story play tests the story.
pub fn walks_every_room() -> bool {
    std::env::var_os("AMBITION_WALK_EVERY_ROOM").is_some_and(|value| value != "0")
}

/// Leave the live room for `target`: walked ([`walk_through`]) when
/// [`walks_every_room`], else the player is put on the ground beside the
/// exit and takes the last steps (and a door's Interact) by keys, so the
/// crossing is still the shipped one. A test-only short cut: nothing in the
/// room between is seen.
pub fn pass_through(walker: &mut impl Walker, target: &str) -> Result<usize, String> {
    if walks_every_room() {
        return walk_through(walker, target);
    }
    // A short cut that does not take the exit (a door it stands wrong for)
    // is no finding: the player walks there from where it is put.
    let player = the_player(walker.world_mut());
    let from = the_players_room_id(walker.world(), player);
    match walk_through_the_first_exit(walker, target, None, true) {
        Ok(frames) => Ok(frames),
        Err(why) => {
            // The body a death puts back can be another entity.
            let player = the_player(walker.world_mut());
            if the_players_room_id(walker.world(), player) != from {
                return Err(why);
            }
            eprintln!("[walk] the short cut out of `{from}` to `{target}` did not cross ({why}); walking");
            walk_through(walker, target)
        }
    }
}

/// [`walk_through`] by the exit whose zone id is `zone`: two exits of one
/// room can lead to the same room (a low road and a high road).
pub fn walk_through_zone(walker: &mut impl Walker, target: &str, zone: &str) -> Result<usize, String> {
    walk_through_the_first_exit(walker, target, Some(zone), false)
}

fn walk_through_the_first_exit(walker: &mut impl Walker, target: &str, zone_id: Option<&str>, warp: bool) -> Result<usize, String> {
    let player = the_player(walker.world_mut());
    let from = the_players_room_id(walker.world(), player);
    let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world::rooms::RoomSet,
    >(walker.world())
    .expect("the session keeps its room set")
    .clone();
    let definition = rooms.definition_by_id(&from).expect("the live room is authored");
    // A zone a mechanism routes now (a lift's doors) leads where its live
    // route says, not where its authored exit does.
    let live = walker.world().get_resource::<ambition_platformer2d::world::rooms::ZoneRoutes>().cloned().unwrap_or_default();
    let (zone, door) = rooms
        .spec(&definition)
        .loading_zones
        .iter()
        .find(|zone| {
            zone_id.is_none_or(|id| zone.id == id)
                && match live.route(definition.id(), &zone.id) {
                    Some(ambition_platformer2d::world::rooms::ZoneRoute::To { room, .. }) => room == target,
                    Some(
                        ambition_platformer2d::world::rooms::ZoneRoute::Closed
                        | ambition_platformer2d::world::rooms::ZoneRoute::Calls,
                    ) => false,
                    // The authored exit, not a body put in the zone: a side
                    // that the scene goes on through takes only a body that
                    // is past the room's edge.
                    None => definition
                        .exit_through(&zone.id)
                        .and_then(|exit| rooms.resolve(&exit.to_room).ok())
                        .is_some_and(|room| room.spec().id == target),
                }
        })
        .map(|zone| (zone.aabb, zone.activation == ambition_platformer2d::world::rooms::LoadingZoneActivation::Door))
        .ok_or_else(|| format!("`{from}` has no exit to `{target}` (zone {zone_id:?})"))?;
    let graph = the_players_graph(walker, player, Some(zone))?;
    let feet = {
        let kinematics = walker.world().get::<ae::BodyKinematics>(player).expect("the player has a body");
        kinematics.pos + graph.ground.frame.down * graph.ground.half.y
    };
    let goal = nearest_the_zone(&graph, zone, feet).ok_or("no surface near the exit")?;
    if warp {
        put_feet_at(walker.world_mut(), player, goal - graph.ground.frame.down * graph.ground.half.y);
        for _ in 0..4 {
            walker.step(Press::default());
        }
    }
    walk(walker, player, &graph, goal, Some(Exit { zone, door, target }))
}

/// Put the player's body with its centre at `at`, at rest (a test-only
/// warp: the body's own transit, as a teleport moves it).
fn put_feet_at(world: &mut World, player: Entity, at: ae::Vec2) {
    let mut state = bevy::ecs::system::SystemState::<
        bevy::prelude::Query<(ae::BodyClusterQueryData, &mut ambition_platformer2d::actor::MotionModel)>,
    >::new(world);
    let mut bodies = state.get_mut(world).expect("the body query is valid");
    let (mut clusters, mut model) = bodies.get_mut(player).expect("the player has a body");
    let mut clusters = clusters.as_clusters_mut();
    ae::movement::transit_body(&mut model, &mut clusters, at, ae::movement::TransitVelocity::Zero);
    state.apply(world);
}

/// Put the player where a visit to the live room by the zone `arrival` stands:
/// a part of a long room that a check begins in (a test-only warp).
pub fn stand_at_the_arrival(world: &mut World, arrival: &str) {
    let player = the_player(world);
    let room = the_players_room_id(world, player);
    let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world::rooms::RoomSet,
    >(world)
    .expect("the session keeps its room set");
    let zone = rooms
        .definition_by_id(&room)
        .and_then(|room| rooms.spec(&room).loading_zones.iter().find(|zone| zone.id == arrival).map(|zone| zone.aabb))
        .unwrap_or_else(|| panic!("`{room}` has no arrival `{arrival}`"));
    put_feet_on(world, ae::Vec2::new(zone.center().x, zone.max.y));
}

/// Put the player with its feet at `feet`, at rest (a test-only warp).
pub fn put_feet_on(world: &mut World, feet: ae::Vec2) {
    let player = the_player(world);
    let half = world.get::<ae::BodyKinematics>(player).expect("the player has a body").size().y * 0.5;
    put_feet_at(world, player, ae::Vec2::new(feet.x, feet.y - half - 1.0));
}

/// Walk in the live room to stand on the surface under `at`, with the
/// player's own inputs. Returns the frames it took.
pub fn walk_to(walker: &mut impl Walker, at: ae::Vec2) -> Result<usize, String> {
    let player = the_player(walker.world_mut());
    let graph = the_players_graph(walker, player, None)?;
    let goal = (0..graph.ground.surfaces.len())
        .map(|index| graph.point_on(index, graph.ground.frame.along(at)))
        .filter(|feet| graph.ground.frame.below(*feet) >= graph.ground.frame.below(at) - 1.0)
        .min_by(|a, b| (*a - at).length().total_cmp(&(*b - at).length()))
        .ok_or("no surface under the place")?;
    walk(walker, player, &graph, goal, None)
}

/// Follow `graph` to `goal`, and through `exit` when there is one.
fn walk(walker: &mut impl Walker, player: Entity, graph: &NavGraph, mut goal: ae::Vec2, exit: Option<Exit<'_>>) -> Result<usize, String> {
    let from = the_players_room_id(walker.world(), player);
    let mut leg: Option<(NavLeg, LegPhase)> = None;
    // Arrived at an edge exit: the body walks on into it and does not turn
    // back to the goal. Past the end of a floor into a hole below, the body
    // that overhangs the edge is on no surface of the graph, and asking the
    // graph again sent it back to the goal: it rocked at the edge for good.
    let mut into_the_exit = false;
    // Where the scene goes on through a side of the room, the body leaves
    // when its center passes that side: walk on past the exit's middle.
    let outward = {
        let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
            ambition_platformer2d::world::rooms::RoomSet,
        >(walker.world())
        .expect("the session keeps its room set");
        let room = rooms.definition_by_id(&from).expect("the live room is authored");
        let spec = rooms.spec(&room);
        exit.as_ref()
            .and_then(|exit| spec.loading_zones.iter().find(|zone| zone.aabb == exit.zone))
            .and_then(|zone| zone.continuing_side(spec.world.size.x))
            .map(|side| match side {
                ambition_platformer2d::world::rooms::RoomSide::Left => -1.0,
                ambition_platformer2d::world::rooms::RoomSide::Right => 1.0,
            })
    };
    for step in 0..FRAMES_FOR_A_ROOM {
        if walker.world().get::<ae::BodyKinematics>(player).is_none() {
            return Err(format!("the player lost its body while walking in `{from}`"));
        }
        let here = the_players_room_id(walker.world(), player);
        if here != from && exit.as_ref().is_none_or(|exit| exit.target != here) {
            return Err(format!("left `{from}` for `{here}` while walking to {goal:?}"));
        }
        if exit.as_ref().is_some_and(|exit| here == exit.target) {
            // The walk ends when the crossing has settled. Until then the
            // arriving room has not published its feature solids (breakables,
            // gates), and a graph built over it would walk through them.
            let mut settle = 0;
            while settle < FRAMES_FOR_A_ROOM
                && *walker.world().resource::<bevy::prelude::State<ambition_platformer2d::platformer::schedule::GameMode>>().get()
                    == ambition_platformer2d::platformer::schedule::GameMode::RoomTransition
            {
                walker.step(Press::default());
                settle += 1;
            }
            return Ok(step + settle);
        }
        let world = walker.world();
        // A cutscene holds the seat's input, and a dialogue beat waits for a
        // dismiss: press confirm, as a player does, and start the leg again
        // after it.
        // Only a scene that holds this player: one in another room does not.
        if world
            .get::<ambition_platformer2d::characters::control::ControlHolds>(player)
            .is_some_and(|holds| holds.holds(ambition_platformer2d::characters::control::ControlHold::Cutscene))
        {
            leg = None;
            walker.step(Press { confirm: step % 10 == 0, ..Press::default() });
            continue;
        }
        let kinematics = *world.get::<ae::BodyKinematics>(player).expect("the player has a body");
        let on_ground = world.get::<ae::BodyGroundState>(player).is_some_and(|ground| ground.on_ground);
        let wall = world
            .get::<ae::BodyWallState>(player)
            .and_then(|wall| wall.on_wall.then_some(wall.wall_normal_x.signum()));
        let feet = kinematics.pos + graph.ground.frame.down * graph.ground.half.y;
        let mut press = Press::default();
        // A body with a kit that catches ledges can hang from one it passes:
        // hold up to pull up on it, and choose the way again from there.
        if world.get::<ae::movement::BodyMotionFacts>(player).is_some_and(|facts| facts.ledge.is_some()) {
            leg = None;
            press.up = true;
            walker.step(press);
            continue;
        }
        // A flight that no leg steers (a fight can end in the air of a Fly
        // leg): turn it off, and land. A leg starts from the ground.
        if leg.is_none() && world.get::<ae::BodyFlightState>(player).is_some_and(|flight| flight.fly_enabled) {
            press.fly_toggle = true;
            walker.step(press);
            continue;
        }
        if into_the_exit {
            if let Some(exit) = &exit {
                // An exit over the body's head (a shaft up, a ladder's top):
                // hold up and climb, kept under it; where nothing is climbed
                // (a shaft's top step), jump into it. One beside the body:
                // walk on into it.
                let head = graph.ground.frame.below(feet) - 2.0 * graph.ground.half.y;
                let overhead = graph.ground.frame.below(exit.zone.max) <= head;
                let along = (exit.zone.center() - feet).dot(graph.ground.frame.side);
                if overhead {
                    press.up = true;
                    press.jump_pressed = on_ground && step % 20 == 0;
                    press.jump_held = true;
                    press.axis = if along.abs() > 6.0 { along.signum() * 0.5 } else { 0.0 };
                    walker.step(press);
                    continue;
                }
                // One under the body's feet (a hole under a hatch): hold down
                // and jump, to drop through the one-way floor over it; a body
                // that took the ladder down the hole instead climbs on down.
                let underfoot = graph.ground.frame.below(exit.zone.min) >= graph.ground.frame.below(feet) - 1.0;
                if underfoot && along.abs() <= exit.zone.half_size().x {
                    press.down = true;
                    press.jump_pressed = on_ground && step % 20 == 0;
                    // Kept over the middle of the hole: a body that takes
                    // the ladder with an edge still over the floor beside
                    // the hole climbs down onto that floor and stops.
                    press.axis = if along.abs() > 6.0 { along.signum() * 0.5 } else { 0.0 };
                    walker.step(press);
                    continue;
                }
                if on_ground {
                    press.axis = outward.unwrap_or(along.signum());
                    walker.step(press);
                    continue;
                }
            }
        }
        if leg.is_none() && on_ground {
            match graph.next(feet, goal) {
                // At the exit. A door takes a fresh press of Interact. An edge
                // exit takes the body that is in it: the goal is the last
                // place to stand, so the body walks on into the zone, as a
                // player does (the zone can begin past the end of the floor).
                NavNext::Arrived => match &exit {
                    // A door that does not open for a while (the player was
                    // put back inside its zone, and a door takes a body that
                    // comes to it): step out of it, and come back.
                    Some(exit) if exit.door && step % 300 >= 240 => {
                        press.axis = -(exit.zone.center() - feet).dot(graph.ground.frame.side).signum();
                    }
                    Some(exit) => {
                        press.interact = exit.door && step % 10 < 2;
                        if !exit.door {
                            press.axis = (exit.zone.center() - feet).dot(graph.ground.frame.side).signum();
                            into_the_exit = true;
                        }
                    }
                    None => return Ok(step),
                },
                NavNext::Leg(next) => leg = Some((next, LegPhase::Approach)),
                // The exit's place was chosen while the body was in the air,
                // where no route answers: choose again from where it stands.
                NavNext::NoRoute => match exit.as_ref().and_then(|exit| nearest_the_zone(graph, exit.zone, feet)) {
                    Some(nearer) if nearer != goal && !matches!(graph.next(feet, nearer), NavNext::NoRoute) => goal = nearer,
                    _ => return Err(format!("no route from {feet:?} to {goal:?} in `{from}`")),
                },
                // On no surface of the graph: a platform that moves. Walk
                // toward the goal, off it, to a surface the graph has.
                NavNext::NoRequest | NavNext::Waiting(_) => press.axis = (goal - feet).dot(graph.ground.frame.side).signum(),
            }
        }
        if let Some((current, phase)) = leg {
            let facts = LegFacts {
                feet,
                vel: kinematics.vel,
                on_ground,
                side: graph.ground.frame.side,
                down: graph.ground.frame.down,
                dt: 1.0 / 60.0,
                wall,
                approach: None,
            };
            let (input, progress) = follow_leg(&current, phase, &facts);
            // A player walks at the top speed; the leg slows the stick
            // itself near a point it stops at.
            press.axis = input.axis;
            press.up = input.up;
            press.down = input.down;
            press.jump_pressed = input.jump_pressed;
            press.jump_held = input.jump_held;
            press.fly_toggle = input.fly_toggle;
            press.dash = input.dash_pressed;
            leg = match progress {
                LegProgress::Going(next) => Some((current, next)),
                LegProgress::Arrived | LegProgress::Failed => None,
            };
        }
        walker.step(press);
    }
    let world = walker.world();
    let body = world.get::<ae::BodyKinematics>(player);
    let ground = world.get::<ae::BodyGroundState>(player);
    let wall = world.get::<ae::BodyWallState>(player);
    let flight = world.get::<ae::BodyFlightState>(player);
    let next = body.map(|body| graph.next(body.pos + graph.ground.frame.down * graph.ground.half.y, goal));
    let holds = world.get::<ambition_platformer2d::characters::control::ControlHolds>(player);
    let passage = world.get::<ambition_platformer2d::session::rooms::passage::ZonePassage>(player);
    let scenes: Vec<String> = world
        .get_resource::<ambition_platformer2d::cutscene::ActiveCutscene>()
        .map(|active| active.iter().map(|scene| scene.script_id().to_owned()).collect())
        .unwrap_or_default();
    let talking = world.get_resource::<ambition_platformer2d::conversation::ActiveConversation>().map(|talks| talks.conversations().count());
    let mode = world.get_resource::<bevy::prelude::State<ambition_platformer2d::platformer::schedule::GameMode>>().map(|mode| format!("{:?}", mode.get()));
    Err(format!(
        "still in `{from}` after {FRAMES_FOR_A_ROOM} frames, aiming at {goal:?}; \
         body={body:?}, ground={ground:?}, wall={wall:?}, flight={flight:?}, \
         graph_half={:?}, leg={leg:?}, next={next:?}, into_exit={into_the_exit}, \
         holds={holds:?}, passage={passage:?}, scenes={scenes:?}, talks={talking:?}, mode={mode:?}",
        graph.ground.half,
    ))
}

/// How near a foe is for the fight to swing at it: its edge within this
/// along the side axis of the player's edge, and its box within
/// `REACH_TALL` along DOWN. The robot's blade reaches about this far. It is
/// from the edge, so the body swings from beside a big foe and not from
/// inside it, where its touch does harm.
const BLADE_REACH: f32 = 24.0;
const REACH_TALL: f32 = 20.0;
/// Frames between two Attack presses: a press is an edge, and a swing must
/// play out before the next one starts.
const SWING_FRAMES: usize = 18;
/// Frames between two choices of the foe to go to: a foe moves, so the goal
/// is chosen again.
const RETARGET_FRAMES: usize = 30;

/// Fight in the live room with the player's own inputs until `done` says
/// the fight is over: go to the nearest live foe that `foe` names, by the
/// room's graph, and press Attack facing it when it is in reach. While no
/// foe stands, go back to `rally` and wait there (a wave comes to a player
/// in its arena). Returns the frames it took.
///
/// The graph is built again when the gate solids change: a fight shuts the
/// room with its lock walls.
pub fn fight(
    walker: &mut impl Walker,
    foe: impl Fn(&World, Entity) -> bool,
    done: impl Fn(&World) -> bool,
    rally: ae::Vec2,
    frames: usize,
) -> Result<usize, String> {
    let mut player = the_player(walker.world_mut());
    let room = the_players_room_id(walker.world(), player);
    let mut solids = gate_solid_names(walker, player);
    let mut graph = the_players_graph(walker, player, None)?;
    let mut leg: Option<(NavLeg, LegPhase)> = None;
    let mut goal: Option<ae::Vec2> = None;
    let mut last_swing = 0usize;
    let mut aimed_at: Option<Entity> = None;
    // Deaths in the fight: a death starts the attempt again, and its fight
    // with it. Counted by the death the game announces, because a hazard
    // kills a body at full health.
    let mut deaths = 0usize;
    for step in 0..frames {
        if done(walker.world()) {
            return Ok(step);
        }
        if walker.world().get::<ae::BodyKinematics>(player).is_none() {
            let world = walker.world_mut();
            let replacement = world
                .query_filtered::<Entity, (
                    bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>,
                    bevy::prelude::With<ae::BodyKinematics>,
                )>()
                .single(world);
            let Ok(replacement) = replacement else {
                walker.step(Press::default());
                continue;
            };
            player = replacement;
            graph = the_players_graph(walker, player, None)?;
            solids = gate_solid_names(walker, player);
            leg = None;
            goal = None;
            aimed_at = None;
        }
        deaths += walker
            .world()
            .get_resource::<bevy::prelude::Messages<ambition_platformer2d::combat::death_rules::ActorDiedMessage>>()
            .map_or(0, |died| died.iter_current_update_messages().filter(|death| death.victim == player).count());
        // A room whose way out is a passage a body walks into (the Noodly
        // sanctum's) lets a chase carry the player out of the fight: walk back
        // in, as a player would.
        if the_players_room_id(walker.world(), player) != room {
            walk_through(walker, &room).map_err(|why| format!("back into the fight in `{room}`: {why}"))?;
            solids = gate_solid_names(walker, player);
            graph = the_players_graph(walker, player, None)?;
            leg = None;
            goal = None;
            continue;
        }
        let now = gate_solid_names(walker, player);
        if now != solids {
            solids = now;
            graph = the_players_graph(walker, player, None)?;
            leg = None;
            goal = None;
        }
        let world = walker.world_mut();
        let kinematics = *world.get::<ae::BodyKinematics>(player).expect("the player has a body");
        let on_ground = world.get::<ae::BodyGroundState>(player).is_some_and(|ground| ground.on_ground);
        let wall = world
            .get::<ae::BodyWallState>(player)
            .and_then(|wall| wall.on_wall.then_some(wall.wall_normal_x.signum()));
        let flying = world.get::<ae::BodyFlightState>(player).is_some_and(|flight| flight.fly_enabled);
        let player_room = the_players_room(world, player);
        let mut bodies = world.query::<(Entity, &ae::BodyKinematics, &ambition_platformer2d::characters::actor::BodyHealth)>();
        let candidates: Vec<(Entity, ae::Vec2, ae::Vec2)> = bodies
            .iter(world)
            .filter(|(entity, _, health)| *entity != player && health.alive())
            .map(|(entity, kin, _)| (entity, kin.pos, kin.size() * 0.5))
            .collect();
        let nearest = candidates
            .into_iter()
            .filter(|(entity, ..)| foe(world, *entity))
            .filter(|(entity, ..)| {
                world.get::<ambition_platformer2d::platformer::lifecycle::InRoomInstance>(*entity).map(|room| room.0)
                    == player_room
            })
            .min_by(|a, b| (a.1 - kinematics.pos).length().total_cmp(&(b.1 - kinematics.pos).length()));
        let feet = kinematics.pos + graph.ground.frame.down * graph.ground.half.y;
        // A goal is for one target: a foe, or the rally place while none
        // stands. A new target (a wave comes in while the body walks back to
        // rally) plans again.
        let target = nearest.map(|(entity, ..)| entity);
        if target != aimed_at {
            aimed_at = target;
            leg = None;
            goal = None;
        }
        let mut press = Press::default();
        let at = match nearest {
            Some((_, at, _)) => at,
            // No foe stands: to the rally place, unless the body is there.
            // At the rally place: in a fight's strip, which is narrow.
            None if (rally - kinematics.pos).dot(graph.ground.frame.side).abs() <= ae::navigation::ARRIVE_TOLERANCE * 2.0 => {
                leg = None;
                goal = None;
                walker.step(press);
                continue;
            }
            None => rally,
        };
        let offset = at - kinematics.pos;
        let (along, tall) = (offset.dot(graph.ground.frame.side), offset.dot(graph.ground.frame.down));
        // Reach and the jump under a foe are for a foe; the rally place is
        // walked to.
        let foe_stands = nearest.is_some();
        // The foe's half box on the two axes, and the reach to its edge.
        let foe_half = nearest.map_or(ae::Vec2::ZERO, |(_, _, half)| half);
        let foe_half_along = (foe_half * graph.ground.frame.side.abs()).length();
        let reach_along = foe_half_along + graph.ground.half.x + BLADE_REACH;
        let reach_tall = (foe_half * graph.ground.frame.down.abs()).length() + REACH_TALL;
        if foe_stands && along.abs() <= reach_along && tall.abs() <= reach_tall {
            // In reach: face it, and swing on an edge once the last swing is
            // over. In the air, keep the jump held.
            leg = None;
            goal = None;
            let facing = kinematics.facing;
            press.jump_held = !on_ground;
            if facing * along < 0.0 {
                press.axis = along.signum();
            } else if step >= last_swing + SWING_FRAMES {
                press.attack = true;
                last_swing = step;
            }
            walker.step(press);
            continue;
        }
        // A jump brings the blade as high as the feet rise, and a little
        // more: a foe higher than that is on a ledge, which a leg gets to.
        let jump_tall = graph.apex_rise + reach_tall;
        if foe_stands
            && leg.is_none()
            && along.abs() <= reach_along
            && tall < -reach_tall
            && tall >= -jump_tall
        {
            // Above the blade: jump under it, as a player does, and swing
            // when the jump brings the blade level with it (the branch
            // above). A leg that is under way goes on: it is how the body
            // gets to a ledge, and a jump in its air drops it.
            goal = None;
            press.jump_pressed = on_ground;
            press.jump_held = true;
            walker.step(press);
            continue;
        }
        if leg.is_none() && flying {
            // A flight that no leg steers: turn it off, and land. A leg
            // starts from the ground.
            press.fly_toggle = true;
            walker.step(press);
            continue;
        }
        if on_ground && (goal.is_none() || step % RETARGET_FRAMES == 0) && leg.is_none() {
            goal = (0..graph.ground.surfaces.len())
                .map(|index| graph.point_on(index, graph.ground.frame.along(at)))
                .filter(|place| graph.ground.frame.below(*place) >= graph.ground.frame.below(at) - 1.0)
                .min_by(|a, b| (*a - at).length().total_cmp(&(*b - at).length()));
        }
        if leg.is_none() && on_ground {
            if let Some(goal) = goal {
                match graph.next(feet, goal) {
                    NavNext::Leg(next) => leg = Some((next, LegPhase::Approach)),
                    NavNext::Arrived | NavNext::NoRequest | NavNext::Waiting(_) => press.axis = along.signum(),
                    NavNext::NoRoute => return Err(format!("no route to a foe at {at:?} in `{room}` from {feet:?}")),
                }
            }
        }
        if let Some((current, phase)) = leg {
            let facts = LegFacts { feet, vel: kinematics.vel, on_ground, side: graph.ground.frame.side, down: graph.ground.frame.down, dt: 1.0 / 60.0, wall, approach: None };
            let (input, progress) = follow_leg(&current, phase, &facts);
            press.axis = input.axis;
            press.up = input.up;
            press.down = input.down;
            press.jump_pressed = input.jump_pressed;
            press.jump_held = input.jump_held;
            press.fly_toggle = input.fly_toggle;
            press.dash = input.dash_pressed;
            leg = match progress {
                LegProgress::Going(next) => Some((current, next)),
                LegProgress::Arrived | LegProgress::Failed => None,
            };
        }
        walker.step(press);
    }
    // What was left, so a fight that did not end says why.
    let world = walker.world_mut();
    let player_room = the_players_room(world, player);
    let mut bodies = world.query::<(Entity, &ae::BodyKinematics, &ambition_platformer2d::characters::actor::BodyHealth)>();
    let rows: Vec<(Entity, ae::Vec2, i32, bool)> =
        bodies.iter(world).map(|(entity, kin, health)| (entity, kin.pos, health.current(), health.alive())).collect();
    let left: Vec<String> = rows
        .iter()
        .filter(|(entity, _, _, alive)| *alive && *entity != player && foe(world, *entity))
        .filter(|(entity, ..)| {
            world.get::<ambition_platformer2d::platformer::lifecycle::InRoomInstance>(*entity).map(|room| room.0) == player_room
        })
        .map(|(entity, pos, health, _)| format!("{entity:?} at {pos:?} health {health}"))
        .collect();
    let me = rows.iter().find(|(entity, ..)| *entity == player).map(|(_, pos, health, _)| (*pos, *health));
    // Each body the fight names, in any room, alive or not.
    let named: Vec<String> = rows
        .iter()
        .filter(|(entity, ..)| *entity != player && foe(world, *entity))
        .map(|(entity, pos, health, alive)| {
            let room = world.get::<ambition_platformer2d::platformer::lifecycle::InRoomInstance>(*entity).map(|room| room.0);
            format!("{entity:?} at {pos:?} health {health} alive {alive} room {room:?}")
        })
        .collect();
    Err(format!(
        "the fight in `{room}` was not over after {frames} frames; the player (place, health) {me:?} in {player_room:?}, \
         {deaths} death(s); foes left: {left:?}; every body named: {named:?}"
    ))
}

/// The names of the gate solids that stand in the player's room now.
fn gate_solid_names(walker: &mut impl Walker, player: Entity) -> Vec<String> {
    the_players_overlay(walker.world_mut(), player).gate_solids.iter().map(|solid| solid.name.clone()).collect()
}

/// The workshop's raid.
const RAID: &str = "intro_workshop_raid";

/// Has the story called the workshop's raid (after the night falls)?
fn raiders_called(world: &World) -> bool {
    world
        .get_resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .is_some_and(|save| save.data().flag("intro_raiders_coming"))
}

/// Has the save recorded the workshop's raid as won?
fn raid_won(world: &World) -> bool {
    world.get_resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().is_some_and(|save| {
        save.data().encounter(RAID) == ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared
    })
}

/// Is a conversation or a cutscene holding the seat?
/// The raiders of the workshop's raid alive in the room.
fn raiders_in(world: &mut World) -> usize {
    let mut forms = world.query::<&ambition_platformer2d::characters::actor::CharacterForm>();
    forms.iter(world).filter(|form| form.id() == "npc_lab_raider").count()
}

fn held_by_talk(world: &World) -> bool {
    world.get_resource::<ambition_platformer2d::dialog::DialogState>().is_some_and(|dialog| dialog.active())
        || world
            .get_resource::<ambition_platformer2d::cutscene::ActiveCutscene>()
            .is_some_and(|cutscene| cutscene.is_playing())
}

/// Garrett and the charger set this fact after Scout chooses to rest.
pub const REST_REQUESTED: &str = "intro_rest_requested";

/// Start at the night decision for isolated raid checks. The opening
/// playthrough uses the charger after Scout speaks with Alice.
pub fn rest_for_the_night(sim: &mut ambition_app::Platformer2dSimHarness) {
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut()
        .set_flag(REST_REQUESTED, true);
    sim.rebase_rollback_history().expect("the rest is a fact the rewind keeps");
}

/// Live through the raid of the workshop with the player's own inputs. The
/// caller has already asked to rest ([`REST_REQUESTED`]): this presses
/// through the nightfall scene and the raiders' arrival, then fights the
/// raiders until the raid is won. Returns the frames it took. The way out
/// to the lane is open after it.
pub fn through_the_raid(walker: &mut impl Walker) -> Result<usize, String> {
    let player = the_player(walker.world_mut());
    let room = the_players_room_id(walker.world(), player);
    if room != "intro_wake_room" {
        return Err(format!("the raid is in `intro_wake_room`, and the player is in `{room}`"));
    }
    let asked = walker.world().get_resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .is_some_and(|save| save.data().flag(REST_REQUESTED));
    if !asked {
        return Err(format!("the raid comes after Scout rests: `{REST_REQUESTED}` is not in the save"));
    }
    // The workshop floor is shared by the practice area and the bench.
    let floor = 352.0_f32;
    let mut frames = 0;
    // The night falls (a fade and a banner), then the raiders arrive.
    while !raiders_called(walker.world()) && frames < FRAMES_FOR_A_ROOM {
        walker.step(Press { confirm: held_by_talk(walker.world()) && frames % 10 == 0, ..Press::default() });
        frames += 1;
    }
    if !raiders_called(walker.world()) {
        // The night waits for Alice to walk out: where is she?
        let world = walker.world_mut();
        let alice: Vec<String> = world
            .query::<(&ambition_platformer2d::characters::actor::CharacterForm, &ambition_platformer2d::engine_core::BodyKinematics,
                Option<&ambition_platformer2d::actors::body::journey::Journey>, Option<&ambition_platformer2d::actors::body::visit::Visit>)>()
            .iter(world)
            .filter(|(form, ..)| form.id() == "npc_alice")
            .map(|(_, kin, journey, visit)| format!("at {:?} vel {:?}; {journey:?}; {:?}", kin.pos, kin.vel, visit.map(|v| (v.place, v.outcome))))
            .collect();
        return Err(format!("the raid was not called: the night fell and the raiders did not come; Alice: {alice:?}"));
    }
    // The hammer pair joins the sword raiders during the fight.
    let raider = |world: &World, entity: Entity| {
        world
            .get::<ambition_platformer2d::characters::actor::CharacterForm>(entity)
            .is_some_and(|form| matches!(form.id(), "npc_lab_raider" | "npc_raid_brute"))
    };
    while frames < 2 * FRAMES_FOR_A_ROOM {
        if raid_won(walker.world()) {
            return Ok(frames);
        }
        if held_by_talk(walker.world()) {
            walker.step(Press { confirm: frames % 10 == 0, ..Press::default() });
            frames += 1;
            continue;
        }

        // A raider up on the bench is out of the walker's routes for a
        // moment: wait on the floor, blade out, for it to come down.
        frames += match fight(walker, raider, |world| raid_won(world) || held_by_talk(world), ae::Vec2::new(1180.0, floor - 24.0), 600) {
            Ok(fought) => fought,
            Err(why) if why.contains("not over") => 600,
            Err(why) if why.contains("no route to a foe") => {
                for step in 0..30 {
                    walker.step(Press { attack: step % 15 == 0, ..Press::default() });
                }
                30
            }
            Err(why) => return Err(why),
        };
    }
    Err(format!("the raid is not won after {frames} frames"))
}

/// Does a body that goes east along the tops of a Western train jump now? `at`
/// is its place from the train's west end and `middle` the height of its middle
/// (`rail_line.SURFACES`): from the flat car's floor to its crates, from them to
/// the roof of the box car, and up from that roof's edge.
pub(crate) fn jumps_along_the_train(at: f32, middle: f32) -> bool {
    (570.0..590.0).contains(&middle) && (1480.0..1600.0).contains(&at)
        || (510.0..525.0).contains(&middle) && (1625.0..1744.0).contains(&at)
        || (495.0..505.0).contains(&middle) && (1700.0..1744.0).contains(&at)
}
