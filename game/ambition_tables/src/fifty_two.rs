//! 52 Pickup: somebody throws a deck of cards about the room, and a player picks it up.
//!
//! `fifty_two.throw <who> <thrower>` has the character `thrower` throw a deck
//! for the player's body `who`. The cards flutter down, land on what a body
//! can stand on, and lie there. A player takes a card by touch, any player may
//! help, and nobody is held to it: the game is over when the last card is
//! picked up, or when the room ends and takes its cards with it.
//!
//! The cards of a room are one component of the room's root, as its other
//! games are. They are rollback state: two peers must agree on who took what.

use std::sync::Arc;

use ambition_platformer2d::authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId,
    ConditionOutcome, ParamKind, ParamSpec, PublishCommand as _, PublishCondition as _, WhyNot,
};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::characters::control::DrivingParticipant;
use ambition_platformer2d::combat::death_rules::OutOfPlay;
use ambition_platformer2d::engine_core::movement::sweep_ball;
use ambition_platformer2d::engine_core::snapshot::{checksum_bytes, put_bool, put_f32, put_str, put_u64, put_u8};
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::platformer::gravity::GravityCtx;
use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveRoomInstance, LiveRooms, RoomFreeze, RoomInstanceRoot};
use ambition_platformer2d::time::{SimTick, WorldTime};
use ambition_platformer2d::world::collision::{CollisionWorld, ComposedRooms};
use bevy::prelude::*;
use bevy_poker_core::cards::full_deck;
use bevy_poker_core::dice::{between, shuffle};
use bevy_poker_core::rand_chacha::rand_core::SeedableRng;
use bevy_poker_core::rand_chacha::ChaCha8Rng;
pub use bevy_poker_core::Card;
use serde::{Deserialize, Serialize};

use crate::claim;
use crate::ending::Endings;

/// The cards in the deck.
pub const DECK: usize = 52;

/// A card meets the room as a ball of this radius, and lies this far over the
/// ground.
const RADIUS: f32 = 6.0;
/// A card lies on ground that is at most this far under it.
const GROUND: f32 = 2.0;
/// How near to a body's box a card is taken.
const REACH: f32 = 6.0;
/// A card just thrown is not taken by the player it is thrown past.
const IN_THE_AIR: f32 = 0.7;
/// The pull on a card, the share of its speed that the air takes in a second,
/// and the speed at which it flutters down.
const PULL: f32 = 460.0;
const AIR: f32 = 1.3;
const FLUTTER: f32 = 95.0;
/// How far a second a fluttering card goes to the side and back.
const SWAY: f32 = 46.0;
/// A card that is still in the air after this long lands by the player.
const LONGEST: f32 = 12.0;
/// After this many ticks in which nobody takes a card, the rest come to where
/// the player stood: a card can lie on a ledge or in a pit that no body here
/// can get to, and one such card would keep the game open.
const FORGOTTEN: u64 = 40 * 60;
/// How fast the forgotten cards spread from there.
const SPREAD: f32 = 110.0;

/// One card on its way down, or on the floor.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thrown {
    pub card: Card,
    pub at: [f32; 2],
    vel: [f32; 2],
    /// Seconds since the throw, until it landed.
    pub age: f32,
    pub lies: bool,
}

/// A deck thrown about a room, without the cards picked up since.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scatter {
    /// The character who threw it.
    pub thrower: String,
    pub cards: Vec<Thrown>,
    /// Where the player stood, which a body can reach.
    home: [f32; 2],
    /// The tick of the throw, or of the last card taken. `None` after the
    /// forgotten cards came back.
    since: Option<u64>,
}

impl Scatter {
    /// A deck thrown up from `from`, for a player at `home`. `up` is away from
    /// the ground.
    pub fn new(thrower: &str, from: Vec2, home: Vec2, up: Vec2, seed: u64, tick: u64) -> Self {
        let mut dice = ChaCha8Rng::seed_from_u64(seed);
        let mut deck = full_deck();
        shuffle(&mut dice, &mut deck);
        let across = Vec2::new(-up.y, up.x);
        let cards = deck.into_iter().map(|card| {
            let vel = across * between(&mut dice, -620.0, 620.0) + up * between(&mut dice, 90.0, 430.0);
            Thrown { card, at: from.to_array(), vel: vel.to_array(), age: 0.0, lies: false }
        });
        Self { thrower: thrower.to_owned(), cards: cards.collect(), home: home.to_array(), since: Some(tick) }
    }
}

/// The activity that a deck thrown by `thrower` is, for a story.
pub fn activity(thrower: &str) -> String {
    format!("fifty_two.{thrower}")
}

/// The deck on the floor of a room, if there is one: a component of the room's
/// root.
#[derive(Component, Clone, Default)]
pub struct ScatteredDeck(pub Option<Arc<Scatter>>);

impl ScatteredDeck {
    pub(crate) fn checksum(&self) -> u64 {
        let mut bytes = Vec::new();
        if let Some(scatter) = &self.0 {
            put_str(&mut bytes, &scatter.thrower);
            for value in scatter.home {
                put_f32(&mut bytes, value);
            }
            put_u64(&mut bytes, scatter.since.unwrap_or(u64::MAX));
            for thrown in &scatter.cards {
                put_u8(&mut bytes, thrown.card.index());
                put_bool(&mut bytes, thrown.lies);
                for value in thrown.at.into_iter().chain(thrown.vel).chain([thrown.age]) {
                    put_f32(&mut bytes, value);
                }
            }
        }
        checksum_bytes(&bytes)
    }
}

const WHO: ParamSpec = ParamSpec {
    name: "who",
    kind: ParamKind::Individual,
    summary: "the body that picks the cards up: `@initiator` in a conversation, or the character id of the body a player drives",
};
const THROWER: ParamSpec = ParamSpec { name: "thrower", kind: ParamKind::Name, summary: "the character id of who throws the deck, in the same room" };

pub(crate) fn publish(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("fifty_two", "throw"),
            summary: "a character throws a deck of 52 cards about the room, for a player to pick up; `activity.ended fifty_two.<thrower>` answers won when the last card is picked up",
            params: &[WHO, THROWER],
        },
        throw,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("fifty_two", "open"),
            summary: "true where a character can throw a deck about the room: the character is in a live room, and no deck is on its floor",
            params: &[THROWER],
        },
        open,
    );
}

fn open(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(thrower) = args[0].as_name() else {
        return ConditionOutcome::unanswerable("`fifty_two.open` takes a character id");
    };
    let bodies = world.try_query::<(Entity, &CharacterForm)>();
    let body = bodies.and_then(|mut bodies| bodies.iter(world).find(|(_, form)| form.id() == thrower).map(|(body, _)| body));
    let Some(body) = body else {
        return ConditionOutcome::from_bool(false, || WhyNot::new("fifty_two.open", thrower, "the character is in no live room".to_owned()));
    };
    let clear = claim::games_beside::<ScatteredDeck>(world, body).is_some_and(|deck| deck.0.is_none());
    ConditionOutcome::from_bool(clear, || WhyNot::new("fifty_two.open", thrower, "a deck is on the floor already".to_owned()))
}

fn throw(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(thrower) = args[1].as_name() else {
        return CommandOutcome::refused("`thrower` must be a character id");
    };
    if claim::is_decided_elsewhere(world) {
        return CommandOutcome::Done;
    }
    let player = match claim::driven_body(world, &args[0], context) {
        Ok(body) => body,
        Err(why) => return CommandOutcome::refused(why),
    };
    match throw_a_deck(world, player, thrower) {
        Ok(()) => CommandOutcome::Done,
        Err(why) => CommandOutcome::refused(why),
    }
}

/// Have the character `thrower` throw a deck about the room that `player` is
/// in.
pub fn throw_a_deck(world: &mut World, player: Entity, thrower: &str) -> Result<(), String> {
    let root = claim::root_of(world, player).ok_or("the body is in no live room")?;
    if world.get::<ScatteredDeck>(root).is_some_and(|deck| deck.0.is_some()) {
        return Err("a deck is on the floor already".to_owned());
    }
    let home = world.get::<BodyKinematics>(player).map(|kin| kin.pos).ok_or("the body has no place in the world")?;
    let mut state = bevy::ecs::system::SystemState::<(LiveRooms, GravityCtx, Query<(Entity, &CharacterForm, &BodyKinematics)>)>::new(world);
    let (from, up) = {
        let (rooms, gravity, bodies) = state.get(world).map_err(|_| "no body is in the world".to_owned())?;
        let room = rooms.of(player);
        let from = bodies
            .iter()
            .find(|(body, form, _)| form.id() == thrower && *body != player && rooms.of(*body) == room)
            .map(|(_, _, kin)| kin.pos)
            .ok_or_else(|| format!("`{thrower}` is not in the room"))?;
        (from, -gravity.dir_at(room, from))
    };
    let tick = world.get_resource::<SimTick>().map_or(0, |tick| tick.0);
    let seed = checksum_bytes(format!("fifty_two/{thrower}/{tick}").as_bytes());
    let scatter = Scatter::new(thrower, from, home, up, seed, tick);
    world.entity_mut(root).insert(ScatteredDeck(Some(Arc::new(scatter))));
    Ok(())
}

/// One tick of the cards of each room: they fall, and players take them.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn play(
    mut decks: Query<(Entity, &LiveRoomInstance, &mut ScatteredDeck), With<RoomInstanceRoot>>,
    players: Query<(Entity, &BodyKinematics), (With<DrivingParticipant>, Without<OutOfPlay>)>,
    rooms: LiveRooms,
    (clock, tick): (Res<WorldTime>, Res<SimTick>),
    freeze: RoomFreeze,
    gravity: GravityCtx,
    collision: CollisionWorld,
    mut endings: Endings,
) {
    let mut composed = ComposedRooms::default();
    for (root, &room, mut deck) in decks.iter_mut().sort::<&LiveRoomInstance>() {
        // A room that is held holds its cards.
        let dt = clock.sim_dt() * freeze.scale_of(root);
        let Some(scatter) = deck.0.as_ref().filter(|_| dt > 0.0) else { continue };
        let here: Vec<(Entity, &BodyKinematics)> = players.iter().filter(|(body, _)| rooms.of(*body) == Some(room)).collect();
        let taker = |thrown: &Thrown| {
            let near = |kin: &BodyKinematics| (Vec2::from(thrown.at) - kin.pos).abs().cmple(kin.half_extent() + Vec2::splat(REACH)).all();
            (thrown.lies || thrown.age > IN_THE_AIR).then(|| here.iter().find(|(_, kin)| near(kin)).map(|(body, _)| *body)).flatten()
        };
        let walls = composed.solids(&collision, Some(&InRoomInstance(room)));
        // What a card lies on can go: a platform moves on, a crate breaks.
        let hangs = |thrown: &Thrown| {
            let (at, down) = (Vec2::from(thrown.at), gravity.dir_at(Some(room), thrown.at.into()));
            thrown.lies && walls.is_some_and(|walls| sweep_ball(walls, at, RADIUS, down * GROUND, down).is_none())
        };
        let forgotten = scatter.since.is_some_and(|since| tick.0.saturating_sub(since) > FORGOTTEN);
        // A deck that only lies there does not change.
        if !forgotten && scatter.cards.iter().all(|thrown| thrown.lies && taker(thrown).is_none() && !hangs(thrown)) {
            continue;
        }
        let mut scatter = scatter.clone();
        let now = Arc::make_mut(&mut scatter);
        let mut last = None;
        now.cards.retain(|thrown| {
            let taken = taker(thrown);
            last = taken.or(last);
            taken.is_none()
        });
        if now.cards.is_empty() {
            endings.record(last, &activity(&now.thrower), "won");
            deck.0 = None;
            continue;
        }
        if last.is_some() && now.since.is_some() {
            now.since = Some(tick.0);
        } else if forgotten {
            now.since = None;
            let down = gravity.dir_at(Some(room), now.home.into());
            for thrown in &mut now.cards {
                let turn = (f32::from(thrown.card.index()) * 0.37).fract() * 2.0 - 1.0;
                let vel = Vec2::new(-down.y, down.x) * (SPREAD * turn);
                *thrown = Thrown { card: thrown.card, at: now.home, vel: vel.to_array(), age: IN_THE_AIR, lies: false };
            }
        }
        for thrown in now.cards.iter_mut().filter(|thrown| hangs(thrown)) {
            (thrown.vel, thrown.age, thrown.lies) = ([0.0; 2], IN_THE_AIR, false);
        }
        let home = now.home;
        for thrown in now.cards.iter_mut().filter(|thrown| !thrown.lies) {
            let down = gravity.dir_at(Some(room), thrown.at.into());
            thrown.fall(dt, down, |at, delta| {
                walls.and_then(|walls| sweep_ball(walls, at, RADIUS, delta, down)).map(|hit| (hit.toi, hit.normal))
            });
            let at = Vec2::from(thrown.at);
            let outside = walls.is_some_and(|walls| at.cmplt(Vec2::ZERO).any() || at.cmpgt(walls.size).any());
            // Each card can be picked up, wherever it was blown.
            if outside || thrown.age > LONGEST {
                (thrown.at, thrown.lies) = (home, true);
            }
        }
        deck.0 = Some(scatter);
    }
}

impl Thrown {
    /// Move for `dt` in the air. `meets` gives the share of a step before the
    /// card meets the room, and which way that surface faces.
    fn fall(&mut self, dt: f32, down: Vec2, meets: impl Fn(Vec2, Vec2) -> Option<(f32, Vec2)>) {
        self.age += dt;
        let mut vel = Vec2::from(self.vel);
        vel += down * (PULL * dt);
        vel *= (1.0 - AIR * dt).max(0.0);
        let sinking = vel.dot(down);
        vel -= down * (sinking - FLUTTER).max(0.0);
        // To the side and back while it sinks, each card in its own time. A
        // straight-lined wave, because every machine has the same one.
        let turn = (self.age * 0.9 + f32::from(self.card.index()) * 0.37).fract();
        let sway = Vec2::new(-down.y, down.x) * (SWAY * (4.0 * (turn - 0.5).abs() - 1.0) * (sinking / FLUTTER).clamp(0.0, 1.0));
        let (at, delta) = (Vec2::from(self.at), (vel + sway) * dt);
        match meets(at, delta) {
            None => self.at = (at + delta).to_array(),
            Some((share, normal)) => {
                self.at = (at + delta * share + normal * 0.05).to_array();
                if normal.dot(down) < -0.6 {
                    self.lies = true;
                    vel = Vec2::ZERO;
                } else {
                    // Off a wall or the ceiling, with half its speed.
                    vel -= normal * (1.5 * vel.dot(normal).min(0.0));
                }
            }
        }
        self.vel = vel.to_array();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thrown deck is a whole deck. In a room with a floor at 0 and walls, each
    /// card comes to lie on the floor, and they do not all lie in one place.
    #[test]
    fn a_thrown_deck_comes_to_lie_about_the_floor() {
        const WALL: f32 = 300.0;
        let from = Vec2::new(0.0, -40.0);
        let mut scatter = Scatter::new("duckworth", from, from, Vec2::NEG_Y, 7, 0);
        let mut deck: Vec<u8> = scatter.cards.iter().map(|thrown| thrown.card.index()).collect();
        deck.sort_unstable();
        assert_eq!(deck, (0..DECK as u8).collect::<Vec<_>>());
        let meets = |at: Vec2, delta: Vec2| {
            let to = at + delta;
            if to.y > -RADIUS {
                Some((((-RADIUS - at.y) / delta.y).clamp(0.0, 1.0), Vec2::NEG_Y))
            } else if to.x.abs() > WALL {
                Some((0.0, Vec2::new(-to.x.signum(), 0.0)))
            } else {
                None
            }
        };
        for _ in 0..(LONGEST as usize * 60) {
            for thrown in scatter.cards.iter_mut().filter(|thrown| !thrown.lies) {
                thrown.fall(1.0 / 60.0, Vec2::Y, meets);
            }
        }
        assert!(scatter.cards.iter().all(|thrown| thrown.lies && thrown.at[1] > -RADIUS - 1.0));
        let across = |at: f32| scatter.cards.iter().filter(|thrown| thrown.at[0] * at > 60.0).count();
        assert!(across(1.0) > 5 && across(-1.0) > 5, "the cards lie on both sides");
    }

    /// The crate that a card lies on goes: the card falls to the floor. One that
    /// lies on the floor stays where it is.
    #[test]
    fn a_card_falls_when_what_it_lies_on_goes() {
        use ambition_platformer2d::engine_core::{Block, RoomGeometry, World as RoomWorld};
        let room = |crate_is_there: bool| {
            let mut blocks = vec![Block::solid("floor", Vec2::new(0.0, 300.0), Vec2::new(400.0, 40.0))];
            if crate_is_there {
                blocks.push(Block::solid("crate", Vec2::new(80.0, 200.0), Vec2::new(40.0, 40.0)));
            }
            RoomGeometry(RoomWorld::new("room", Vec2::new(400.0, 340.0), Vec2::ZERO, blocks))
        };
        let mut app = App::new();
        app.insert_resource(WorldTime::new(1.0 / 60.0, 1.0 / 60.0))
            .insert_resource(SimTick(0))
            .add_message::<ambition_platformer2d::combat::events::SetFlagsRequested>()
            .add_systems(Update, play);
        let mut scatter = Scatter::new("duckworth", Vec2::ZERO, Vec2::new(300.0, 290.0), Vec2::NEG_Y, 7, 0);
        scatter.cards.truncate(2);
        for (thrown, at) in scatter.cards.iter_mut().zip([[100.0, 194.0], [200.0, 294.0]]) {
            (thrown.at, thrown.vel, thrown.lies) = (at, [0.0; 2], true);
        }
        let deck = ScatteredDeck(Some(Arc::new(scatter.clone())));
        let root = app.world_mut().spawn((RoomInstanceRoot, LiveRoomInstance::ACTIVATION, room(true), deck)).id();
        let cards = |app: &App| app.world().get::<ScatteredDeck>(root).unwrap().0.clone().unwrap().cards.clone();
        app.update();
        assert_eq!(cards(&app), scatter.cards, "control: both lie");
        app.world_mut().entity_mut(root).insert(room(false));
        for _ in 0..240 {
            app.update();
        }
        let [fallen, still] = cards(&app).try_into().unwrap();
        assert!(fallen.lies && (fallen.at[1] - 294.0).abs() < 1.0, "it is at {:?}", fallen.at);
        assert_eq!(still, scatter.cards[1]);
    }
}
