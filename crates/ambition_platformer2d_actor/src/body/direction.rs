//! Directing actors from authored content (story sequences SS1,
//! `docs/planning/engine/story-sequences.md`).
//!
//! The commands a cutscene, a Yarn `<<command>>` or a room line uses to stage
//! a scene:
//!
//! - `actor.walk_to <character> <place> <brain>`: each body of the character
//!   in the asking room goes to the place and stays there. The place is any
//!   name [`place_named`](super::life::place_named) knows in the body's room
//!   (a sign, a placement, a prop, a zone). `<brain>` is the brain preset the
//!   body walks with (`keeps_to_its_tasks` walks; a roam preset with
//!   `playful: 1.0` runs); it is switched through the one brain authority
//!   ([`BrainCommand`](super::brain_command::BrainCommand)), so a rewind and
//!   a later `actor.release` see the same selection.
//! - `actor.form_up <character> <place> <spacing> <brain>`: walk to separate
//!   points from the named place. Simulation identity sets the body order.
//!   Positive spacing puts each next body to the right; negative goes left.
//! - `actor.leave_through <character> <zone> <brain>`: the same walk to the
//!   loading zone `<zone>`, and the body goes through it when it gets there
//!   ([`leave_through_zones`]).
//! - `actor.release <character>`: the body's own brain again, no visit and
//!   no pose.
//! - `actor.face <character> <left|right|other character>`: the body turns
//!   that way, or toward the nearest live body of the other character in its
//!   room. Once: its own movement can turn it again (a body a cutscene holds
//!   does not move).
//! - `actor.pose <character> <row> <loop|hold>`: the body is drawn with the
//!   named row of its sheet from now on, looping it or holding its last frame
//!   ([`Posed`], pinned by [`pin_poses`]), until `actor.release`. A sheet
//!   without the row draws the body as if nothing were pinned.
//! - `actor.hold <character> <held item>`: the body's empty hand takes a held
//!   item of the registry (the raid's last raider and the Creator's case). It
//!   is the body's own, not a world object: it goes where the body goes, and
//!   out of the world with it. A hand that holds something else is refused.
//! - `actor.shove <character> <radius>`: each body of the character throws
//!   back every other body within `radius` pixels of it in its room, away from
//!   it and off its feet (a launch, as a blow's is; it deals no damage).
//! - `actor.push <character> <vx> <vy>`: apply a push to those bodies. The
//!   room uses world axes and pixels per second for the velocity.
//! - `actor.fight <character> <other character>`: each body of the character
//!   takes the nearest live body of the other character in its room as its
//!   foe, as a provocation does (hostile, a grudge, its character's provoked
//!   mind), without a provocation's record: it is the scene's, not the
//!   player's. A body whose character states no provoked mind stays as it is.
//! - `actor.throw <character> <other character>`: each body of the character
//!   throws what its hand holds at the nearest live body of the other
//!   character in its room: the hand empties and the item flies, thrown, on
//!   an arc that lands at that body (a bomb arms and goes off where it lands).
//!
//! And the questions a sequence waits on:
//!
//! - `actor.arrived <character>`: every live body of the character stands
//!   where it was sent (and at least one lives).
//! - `actor.gone <character>`: no live body of the character.
//! - `actor.departed <character>`: every live body of the character that a
//!   scene sent out through a zone went through it (a bound body that retired,
//!   as a crossing into a room nobody holds retires it, is departed; a fallen
//!   one is not). A body that crossed into a live room lives on there, so
//!   `gone` cannot say it left.
//! - `actor.departure_refused <character>`: such a crossing was refused.
//! - `actor.beaten <character>`: a live body of the character has been
//!   beaten down to the health its character stops at (`beaten_at`).
//! - `actor.count_is <character> <n>`: exactly `n` live bodies of the
//!   character.
//! - `actor.fallen_is <character> <n>`: exactly `n` fallen bodies of the
//!   character, in every live room.
//! - `actor.fallen_in <character> <n> <room>`: exactly `n` fallen bodies of
//!   the character in the live room `room` (a room's id). A scene that starts
//!   on a condition is asked from no room, so a count meant for one room
//!   names it: the workshop raid's runaway counts the workshop's raiders,
//!   not the siding's (`actor.fallen_in npc_lab_raider 2 intro_wake_room`;
//!   its raiders come in one at a time, so "one live" is also true as the
//!   first walks in).
//!
//! A body that has fallen (health out) is not live here: a fight's bodies
//! stay where they fell, and none of them is directed or counted.
//!
//! The walk is the navigation the lives use ([`Visit`]): the advisor finds the
//! surface under the place, and the body walks there with its own movement.
//! A place no route reaches refuses the visit, and the body stays.

use ambition_characters::actor::CharacterForm;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredArg, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId, ConditionOutcome,
    ParamKind, ParamSpec, PublishCommand, PublishCondition, WhyNot,
};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveBodyId, LiveRoomInstance};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::ecs::system::SystemState;
use bevy::prelude::{App, Commands, Component, Entity, Query, World};

use super::brain_command::BrainCommand;
use super::errand::Errand;
use super::visit::{Visit, VisitOutcome, VisitOwner};

/// A body sent out through a loading zone: when it reaches the zone it goes
/// through. Rollback state, beside its [`Visit`].
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Leaving {
    pub zone: String,
    /// The crossing was refused; the body stays where it is, whole (XR3).
    pub refused: Option<LeaveRefusal>,
}

/// A body a scene sent out through `zone` that went through it into a live
/// room: the accepted crossing, which `actor.departed` reads. The body lives
/// on in the room it went to, so its absence cannot say it left. Rollback
/// state; the next direction command replaces it.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Departed {
    pub zone: String,
    pub from: LiveRoomInstance,
}

impl Departed {
    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        ae::navigation::mix(ae::snapshot::checksum_bytes(self.zone.as_bytes()) ^ (u64::from(self.from.ordinal()) << 32))
    }
}

/// The autonomous source a scene took the body over from (TR3): the first
/// direction command records it, and `actor.release` gives it back. Without
/// it a release restored the catalog default, so a body whose placement
/// authors another brain (a scientist placed to roam the lab) came back
/// standing still and never walked its life again. Rollback state.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct DirectedFrom(pub ambition_characters::control::brain_binding::AutonomousSource);

impl DirectedFrom {
    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        use ambition_characters::control::brain_binding::AutonomousSource;
        let named = |text: &str| ae::snapshot::checksum_bytes(text.as_bytes()).rotate_left(4);
        ae::navigation::mix(match &self.0 {
            AutonomousSource::CatalogDefault => 1,
            AutonomousSource::CatalogPreset(preset) => 2 ^ named(preset.as_str()),
            AutonomousSource::ProvokedProfile { profile } => 3 ^ named(&format!("{profile:?}")),
            AutonomousSource::CharacterProfile => 4,
            AutonomousSource::Boss { archetype } => 5 ^ named(&format!("{archetype:?}")),
        })
    }
}

/// Record, once, what a scene takes the body over from.
fn remember_autonomous_source(entity: &mut bevy::ecs::world::EntityWorldMut<'_>) {
    use ambition_characters::control::brain_binding::BrainBinding;
    if entity.contains::<DirectedFrom>() {
        return;
    }
    if let Some(source) = entity.get::<BrainBinding>().map(|binding| binding.source.clone()) {
        entity.insert(DirectedFrom(source));
    }
}

/// Why a body sent out through a zone stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaveRefusal {
    /// The zone leads to a room nobody holds, and something goes with the
    /// body that building that room again would not put back: an item in
    /// its hand, a mount it rides, its limbs. Only the body itself is
    /// rebuilt there.
    CannotLeaveWhole,
    /// The body does not fit where the zone puts it in the room it leads to
    /// (XR2): it stays, whole, rather than arrive inside a wall.
    NoRoomToArrive,
}

impl Leaving {
    pub fn through(zone: impl Into<String>) -> Self {
        Self { zone: zone.into(), refused: None }
    }

    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        let named = ae::snapshot::checksum_bytes(self.zone.as_bytes());
        let refused = match self.refused {
            None => 0,
            Some(LeaveRefusal::CannotLeaveWhole) => 1,
            Some(LeaveRefusal::NoRoomToArrive) => 2,
        };
        ae::navigation::mix(named ^ refused)
    }
}

const CHARACTER: ParamSpec = ParamSpec {
    name: "character",
    kind: ParamKind::Individual,
    summary: "a character id (every body of it in the asking room), or `@role`: the one body the invocation bound",
};
/// A character id only: the counts ask about a population.
const CHARACTER_KIND: ParamSpec = ParamSpec {
    name: "character",
    kind: ParamKind::Name,
    summary: "the character id of the bodies counted",
};
const ROOM_ANCHOR: ParamSpec = ParamSpec {
    name: "anchor",
    kind: ParamKind::Individual,
    summary: "a bound role in the live room to check",
};
const LAUNCH_VX: ParamSpec = ParamSpec {
    name: "vx",
    kind: ParamKind::Number,
    summary: "the speed to the right, in room pixels a second (negative is left)",
};
const LAUNCH_VY: ParamSpec = ParamSpec {
    name: "vy",
    kind: ParamKind::Number,
    summary: "the speed down, in room pixels a second (negative is up)",
};
const FLIGHT: ParamSpec = ParamSpec {
    name: "seconds",
    kind: ParamKind::Number,
    summary: "how long it flies before it leaves the world",
};
const NODE: ParamSpec = ParamSpec {
    name: "node",
    kind: ParamKind::Name,
    summary: "the dialogue node the conversation enters",
};
const PLANE: ParamSpec = ParamSpec {
    name: "plane",
    kind: ParamKind::Name,
    summary: "`playable`, where the fight is, or `behind`, the backdrop plane behind it",
};
const PLACE: ParamSpec = ParamSpec {
    name: "place",
    kind: ParamKind::Name,
    summary: "a name in the body's room: a sign, a placement, a prop or a zone",
};
const ZONE: ParamSpec = ParamSpec {
    name: "zone",
    kind: ParamKind::Name,
    summary: "a loading zone of the body's room (an edge or a door)",
};
const COUNT: ParamSpec = ParamSpec {
    name: "count",
    kind: ParamKind::Number,
    summary: "how many live bodies of the character",
};
const ROOM: ParamSpec = ParamSpec {
    name: "room",
    kind: ParamKind::Name,
    summary: "a room's id (`intro_wake_room`): only bodies in that live room count",
};
const BRAIN: ParamSpec = ParamSpec {
    name: "brain",
    kind: ParamKind::Name,
    summary: "the brain preset the body walks with (`keeps_to_its_tasks` walks)",
};
const SPACING: ParamSpec = ParamSpec {
    name: "spacing",
    kind: ParamKind::Number,
    summary: "horizontal pixels between bodies, in simulation identity order; negative goes left",
};
const PUSH_X: ParamSpec = ParamSpec {
    name: "vx",
    kind: ParamKind::Number,
    summary: "horizontal world velocity in pixels per second",
};
const PUSH_Y: ParamSpec = ParamSpec {
    name: "vy",
    kind: ParamKind::Number,
    summary: "vertical world velocity in pixels per second",
};

const ITEM_PLACEMENT: ParamSpec = ParamSpec {
    name: "item",
    kind: ParamKind::Name,
    summary: "the stable placement id of a physical item",
};

const WAY: ParamSpec = ParamSpec {
    name: "way",
    kind: ParamKind::Individual,
    summary: "`left`, `right`, a character id to face toward, or `@role`: one bound body",
};
const ROW: ParamSpec = ParamSpec {
    name: "row",
    kind: ParamKind::Name,
    summary: "a named row of the body's sheet",
};
const HELD_ITEM: ParamSpec = ParamSpec {
    name: "held_item",
    kind: ParamKind::Name,
    summary: "a held item id of the registry (`creator_case`, `coconut`, ...)",
};
const RADIUS: ParamSpec = ParamSpec {
    name: "radius",
    kind: ParamKind::Number,
    summary: "pixels from the body: every other body this near is thrown back",
};
const TARGET: ParamSpec = ParamSpec {
    name: "target",
    kind: ParamKind::Individual,
    summary: "a character id (the nearest live body of it in the room is aimed at), or `@role`: one bound body",
};
const MODE: ParamSpec = ParamSpec {
    name: "mode",
    kind: ParamKind::Name,
    summary: "`loop` the row, or `hold` its last frame",
};

/// The name [`pin_poses`] writes its pins under.
pub const POSE_ROW_WRITER: &str = "actor.pose";

/// A body an `actor.pose` put in a pose: the row, the tick the pose began
/// (its clock), and whether the row loops. Rollback state; the drawn
/// [`PinnedRow`](ambition_sprite_sheet::character::PinnedRow) is derived
/// from it each tick.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Posed {
    pub row: String,
    pub since: u64,
    pub looping: bool,
}

impl Posed {
    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        let named = ae::snapshot::checksum_bytes(self.row.as_bytes());
        ae::navigation::mix(named ^ self.since.rotate_left(17) ^ u64::from(self.looping))
    }
}

/// Publish the `actor` commands and conditions.
pub(crate) fn publish_actor_vocabulary(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "form_up"),
            summary: "walk bodies to separate points from a named place, in simulation identity order",
            params: &[CHARACTER, PLACE, SPACING, BRAIN],
        },
        form_up,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "walk_to"),
            summary: "send each body of a character in the asking room to a named place, to stay there",
            params: &[CHARACTER, PLACE, BRAIN],
        },
        walk_to,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "leave_through"),
            summary: "send each body of a character in the asking room out through a loading zone",
            params: &[CHARACTER, ZONE, BRAIN],
        },
        leave_through,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "release"),
            summary: "give each body of a character in the asking room its own brain again, and no errand of place",
            params: &[CHARACTER],
        },
        release,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "face"),
            summary: "turn each body of a character in the asking room left, right, or toward another character",
            params: &[CHARACTER, WAY],
        },
        face,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "pose"),
            summary: "draw each body of a character in the asking room with a named row of its sheet, until released",
            params: &[CHARACTER, ROW, MODE],
        },
        pose,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "hold"),
            summary: "put a held item in the empty hand of each body of a character in the asking room",
            params: &[CHARACTER, HELD_ITEM],
        },
        hold,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "shove"),
            summary: "throw back every other body near each body of a character in the asking room",
            params: &[CHARACTER, RADIUS],
        },
        shove,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "push"),
            summary: "push the named bodies at a specified velocity without damage or hitstun",
            params: &[CHARACTER, PUSH_X, PUSH_Y],
        },
        push,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "fight"),
            summary: "set each body of a character on the nearest body of another character, as a provocation does",
            params: &[CHARACTER, TARGET],
        },
        fight,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "throw"),
            summary: "throw what each body of a character holds at the nearest body of another character",
            params: &[CHARACTER, TARGET],
        },
        throw,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "throw_at"),
            summary: "throw the carried object at a mark in the room",
            params: &[CHARACTER, PLACE],
        },
        throw_at,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "launch"),
            summary: "knock a body clean out: it flies and spins through the room's solids, then leaves the scene in a knockout blast",
            params: &[CHARACTER, LAUNCH_VX, LAUNCH_VY, FLIGHT],
        },
        launch,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "plane"),
            summary: "move a body into the playable plane or the backdrop plane behind it (a prize steps out of its alcove)",
            params: &[CHARACTER, PLANE],
        },
        plane,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "talk_to"),
            summary: "the nearest player in the room talks to this body, entering a dialogue node",
            params: &[CHARACTER, NODE],
        },
        talk_to,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "depart"),
            summary: "retire a body that reached its last mark",
            params: &[CHARACTER],
        },
        depart,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "fetch"),
            summary: "send a body to pick up an item by its placement id",
            params: &[CHARACTER, ITEM_PLACEMENT, BRAIN],
        },
        fetch,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "holds_item"),
            summary: "the named body has custody of the item",
            params: &[CHARACTER, ITEM_PLACEMENT],
        },
        holds_item,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "beaten"),
            summary: "a live body of the character is down to the health its character stops at",
            params: &[CHARACTER],
        },
        beaten,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "arrived"),
            summary: "every live body of the character stands where it was sent, and one lives",
            params: &[CHARACTER],
        },
        arrived,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "walk_ended"),
            summary: "every live body of the character has an answer for the walk a scene sent it on: it arrived, no route gets there, or its tries ran out; and one lives",
            params: &[CHARACTER],
        },
        walk_ended,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "walk_failed"),
            summary: "a live body of the character did not get where a scene sent it: no route gets there, or its tries ran out",
            params: &[CHARACTER],
        },
        walk_failed,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "departed"),
            summary: "the body a scene sent out through a zone went through it: into a live room, where it lives on, or out of the live rooms",
            params: &[CHARACTER],
        },
        departed,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "departure_refused"),
            summary: "the body a scene sent out through a zone stays: it cannot leave whole, or does not fit where the zone puts it",
            params: &[CHARACTER],
        },
        departure_refused,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "count_is"),
            summary: "exactly this many bodies of the character are live",
            params: &[CHARACTER_KIND, COUNT],
        },
        count_is,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "group_count"),
            summary: "exactly this many bodies of the character are live in the role's room",
            params: &[CHARACTER_KIND, COUNT, ROOM_ANCHOR],
        },
        group_count,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "group_arrived"),
            summary: "each live body of the character in the role's room reached its mark",
            params: &[CHARACTER_KIND, ROOM_ANCHOR],
        },
        group_arrived,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "fallen_is"),
            summary: "exactly this many bodies of the character have fallen and lie where they fell",
            params: &[CHARACTER_KIND, COUNT],
        },
        fallen_is,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "fallen_in"),
            summary: "exactly this many bodies of the character have fallen in the named room",
            params: &[CHARACTER_KIND, COUNT, ROOM],
        },
        fallen_in,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "gone"),
            summary: "no body of the character is live",
            params: &[CHARACTER],
        },
        gone,
    );

}

/// The bodies of `character` in `room` (every live room when `None`), with
/// their identity and live room, in identity order.
fn cast_in(world: &mut World, character: &str, room: Option<LiveRoomInstance>) -> Vec<(Entity, SimId, Option<LiveRoomInstance>)> {
    let mut state: SystemState<(
        ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
        Query<(Entity, &CharacterForm, &SimId, Option<&ambition_characters::actor::BodyHealth>)>,
    )> = SystemState::new(world);
    let Ok((rooms, bodies)) = state.get(world) else {
        return Vec::new();
    };
    let mut cast: Vec<(Entity, SimId, Option<LiveRoomInstance>)> = bodies
        .iter()
        .filter(|(_, worn, _, health)| worn.0.as_str() == character && alive(*health))
        .map(|(body, _, id, _)| (body, id.clone(), rooms.of(body)))
        .filter(|(_, _, at)| room.is_none() || *at == room)
        .collect();
    cast.sort_by(|a, b| a.1.cmp(&b.1));
    cast
}

/// Who an actor argument names: every live body of a character, or the one
/// body an invocation bound to a role.
#[derive(Clone, Copy)]
enum Who<'a> {
    Character(&'a str),
    /// A bound body, with the live room its invocation runs in, when it
    /// names one (`AuthoredArg::Occupant`).
    Body(&'a SimId, Option<LiveRoomInstance>),
}

impl<'a> Who<'a> {
    fn of(arg: &'a AuthoredArg) -> Option<Self> {
        match arg {
            AuthoredArg::Name(character) => Some(Self::Character(character)),
            AuthoredArg::Reference(id) => Some(Self::Body(id, None)),
            AuthoredArg::Occupant(id, room) => Some(Self::Body(id, Some(*room))),
            _ => None,
        }
    }
}

impl std::fmt::Display for Who<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Character(character) => write!(f, "`{character}`"),
            Self::Body(id, _) => write!(f, "`{id}`"),
        }
    }
}

/// The bodies carrying `id`, fallen or not, with their room and whether
/// they live.
fn carrying(world: &World, id: &SimId) -> Vec<(Entity, Option<LiveRoomInstance>, bool)> {
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
    let Some(mut bodies) = world.try_query_filtered::<(
        Entity,
        &SimId,
        Option<&ambition_characters::actor::BodyHealth>,
        Option<&InRoomInstance>,
    ), bevy::prelude::With<CharacterForm>>() else {
        return Vec::new();
    };
    bodies
        .iter(world)
        .filter(|(_, carried, ..)| *carried == id)
        .map(|(body, _, health, at)| (body, at.map(|at| at.0), alive(health)))
        .collect()
}

/// [`carrying`], narrowed to `room` when more than one body carries `id`
/// (one room live twice): a bound body is found wherever it lives, and the
/// room only tells two apart.
fn carrying_in(world: &World, id: &SimId, room: Option<LiveRoomInstance>) -> Vec<(Entity, Option<LiveRoomInstance>, bool)> {
    let mut found = carrying(world, id);
    if found.len() > 1 && room.is_some() {
        found.retain(|(_, at, _)| *at == room);
    }
    found
}

/// The live bodies `who` names. A character's are those in `room` (every
/// live room when `None`). A bound body is found wherever it lives, since a
/// directed actor can leave into another live room; `room` only tells
/// apart two bodies carrying its identity (one room live twice). A bound
/// body that has fallen or retired is refused, never replaced by another
/// body of its character.
fn cast_of(world: &mut World, who: Who, room: Option<LiveRoomInstance>) -> Result<Vec<(Entity, SimId, Option<LiveRoomInstance>)>, String> {
    match who {
        Who::Character(character) => {
            let cast = cast_in(world, character, room);
            if cast.is_empty() {
                return Err(format!("no body of `{character}` is live in the asking room"));
            }
            Ok(cast)
        }
        Who::Body(id, own) => {
            let room = own.or(room);
            let mut found = carrying(world, id);
            if found.len() > 1 && room.is_some() {
                found.retain(|(_, at, _)| *at == room);
            }
            match found.as_slice() {
                [] => Err(format!("no body is `{id}`: it retired, and a role is not handed to another body")),
                [(_, _, false)] => Err(format!("`{id}` has fallen")),
                [(body, at, true)] => Ok(vec![(*body, id.clone(), *at)]),
                many => Err(format!("{} bodies are `{id}` and the asking room does not tell them apart", many.len())),
            }
        }
    }
}

/// The one body a condition's bound argument names, by the same rules as
/// [`cast_of`]: `room` (the invocation's) tells apart two bodies carrying it.
fn bound_body(world: &World, id: &SimId, room: Option<LiveRoomInstance>) -> Result<(Entity, bool), ConditionOutcome> {
    match carrying_in(world, id, room).as_slice() {
        [] => Err(ConditionOutcome::Unanswerable(format!("no body is `{id}`: it retired"))),
        [(body, _, alive)] => Ok((*body, *alive)),
        many => Err(ConditionOutcome::Unanswerable(format!("{} bodies are `{id}`", many.len()))),
    }
}

/// A body that has not fallen. A body with no health is never felled.
fn alive(health: Option<&ambition_characters::actor::BodyHealth>) -> bool {
    health.is_none_or(|health| health.health.current > 0)
}

/// How many live bodies wear `character`.
fn live_count(world: &World, character: &str, room: Option<LiveRoomInstance>) -> Option<usize> {
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
    let mut bodies = world.try_query::<(&CharacterForm, Option<&ambition_characters::actor::BodyHealth>, Option<&InRoomInstance>)>()?;
    Some(bodies.iter(world).filter(|(worn, health, at)| {
        worn.0.as_str() == character && alive(*health) && room.is_none_or(|room| at.is_some_and(|at| at.0 == room))
    }).count())
}

/// How many fallen bodies wear `character`.
fn fallen_count(world: &World, character: &str) -> Option<usize> {
    let mut bodies = world.try_query::<(&CharacterForm, Option<&ambition_characters::actor::BodyHealth>)>()?;
    Some(bodies.iter(world).filter(|(worn, health)| worn.0.as_str() == character && !alive(*health)).count())
}

/// How many fallen bodies wear `character` in the live room whose id is
/// `room`.
fn fallen_count_in(world: &World, character: &str, room: &str) -> Option<usize> {
    use ambition_platformer2d_shared_tangle::lifecycle::{session_world_component, InRoomInstance};
    let rooms = session_world_component::<ambition_platformer2d_world::rooms::RoomSet>(world)?;
    let mut bodies =
        world.try_query::<(&CharacterForm, Option<&ambition_characters::actor::BodyHealth>, Option<&InRoomInstance>)>()?;
    Some(
        bodies
            .iter(world)
            .filter(|(worn, health, _)| worn.0.as_str() == character && !alive(*health))
            .filter(|(_, _, in_room)| {
                ambition_platformer2d_world::rooms::live_room_definition_in(world, in_room.map(|in_room| in_room.0))
                    .is_some_and(|definition| rooms.rooms[definition.index()].id == room)
            })
            .count(),
    )
}

/// Where `name` is in the room of `body`.
fn place_of(world: &mut World, body: Entity, name: &str, zone_only: bool) -> Option<ae::Vec2> {
    let mut state: SystemState<(
        ambition_platformer2d_world::rooms::LiveRoomSpecs,
        Query<&ae::BodyKinematics>,
    )> = SystemState::new(world);
    let Ok((specs, kinematics)) = state.get(world) else {
        return None;
    };
    let room = specs.spec_of(body)?;
    let here = kinematics.get(body).map(|k| k.pos).unwrap_or_default();
    if zone_only {
        // The point of the zone nearest the body: an edge zone's middle is in
        // the room's last strip, where no body stands, and a body going
        // through needs only to touch the zone.
        let zone = room.loading_zones.iter().find(|zone| zone.id == name)?;
        return Some(here.clamp(zone.aabb.min, zone.aabb.max));
    }
    super::life::place_named(room, name, here)
}

fn send(
    world: &mut World,
    args: &[AuthoredArg],
    room: Option<LiveRoomInstance>,
    verb: &str,
    leaving: bool,
    spacing: f32,
) -> CommandOutcome {
    let (Some(character), Some(place), Some(brain)) = (Who::of(&args[0]), args[1].as_name(), args[2].as_name()) else {
        return CommandOutcome::refused(format!("`actor.{verb}` takes a character, a place and a brain preset"));
    };
    let cast = match cast_of(world, character, room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    if !(spacing * (cast.len() - 1) as f32).is_finite() {
        return CommandOutcome::refused("the formation span must be finite");
    }
    let mut sent = 0;
    for (index, (body, sim_id, at)) in cast.into_iter().enumerate() {
        let Some(mut point) = place_of(world, body, place, leaving) else {
            continue;
        };
        point.x += spacing * index as f32;
        let mut entity = world.entity_mut(body);
        bind_direction(&mut entity);
        entity.remove::<(Errand, Departed)>();
        // A takeover: the body's life stops its plan and leaves this walk
        // alone (`life::yield_to_direction`), even where the life was going
        // to the same place.
        if let Some(mut life) = entity.get_mut::<super::life::Life>() {
            super::life::yield_to_direction(&mut life);
        }
        entity.insert(Visit::owned(point, VisitOwner::Direction));
        if leaving {
            entity.insert(Leaving::through(place));
        } else {
            entity.remove::<Leaving>();
        }
        world.write_message(BrainCommand::use_preset(LiveBodyId::new(sim_id, at), brain.to_owned()));
        sent += 1;
    }
    if sent == 0 {
        let what = if leaving { "loading zone" } else { "place" };
        return CommandOutcome::refused(format!("the room of {character} has no {what} named `{place}`"));
    }
    CommandOutcome::Done
}

fn bind_direction(entity: &mut bevy::ecs::world::EntityWorldMut<'_>) {
    use ambition_characters::control::brain_binding::{AuthoredBrainContext, BrainBinding};
    if !entity.contains::<BrainBinding>() {
        let x = entity.get::<ae::BodyKinematics>().map_or(0.0, |body| body.pos.x);
        entity.insert((BrainBinding::from_character_profile(), AuthoredBrainContext::from_placement(x, 0.0)));
    }
    remember_autonomous_source(entity);
}

fn fetch(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let (Some(who), Some(item), Some(preset)) = (Who::of(&args[0]), args[1].as_name(), args[2].as_name()) else {
        return CommandOutcome::refused("actor.fetch needs a body, an item placement and a brain");
    };
    let cast = match cast_of(world, who, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let Some((body, id, room)) = cast.first() else {
        return CommandOutcome::refused("actor.fetch needs a live body");
    };
    let mut entity = world.entity_mut(*body);
    bind_direction(&mut entity);
    if let Some(mut life) = entity.get_mut::<super::life::Life>() {
        super::life::yield_to_direction(&mut life);
    }
    entity.remove::<(Visit, Leaving, Posed)>();
    entity.insert(Errand::fetch(SimId::placement(item)));
    world.write_message(BrainCommand::use_preset(LiveBodyId::new(id.clone(), *room), preset.to_owned()));
    CommandOutcome::Done
}

fn depart(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let Some(who @ Who::Body(..)) = Who::of(&args[0]) else {
        return CommandOutcome::refused("actor.depart needs a bound body");
    };
    let cast = match cast_of(world, who, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let body = cast[0].0;
    if world.get::<Visit>(body).is_none_or(|visit| !visit.arrived_for_direction())
        || world.get::<ambition_combat::held_items::HeldItem>(body).is_some()
    {
        return CommandOutcome::refused("the body must reach its last mark and release its hand");
    }
    world.despawn(body);
    CommandOutcome::Done
}

fn holds_item(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    use ambition_held_items::ItemCustody;
    let (Some(who), Some(item)) = (Who::of(&args[0]), args[1].as_name()) else {
        return ConditionOutcome::unanswerable("actor.holds_item needs a body and an item placement");
    };
    let item_id = SimId::placement(item);
    let held = world.try_query::<(&SimId, &ItemCustody)>().is_some_and(|mut items| {
        items.iter(world).any(|(id, custody)| {
            if *id != item_id { return false; }
            let ItemCustody::Held { holder } = *custody else { return false };
            match who {
                Who::Body(id, room) => bound_body(world, id, room) == Ok((holder, true)),
                Who::Character(character) => world.get::<CharacterForm>(holder).is_some_and(|form| form.id() == character),
            }
        })
    });
    ConditionOutcome::from_bool(held, || WhyNot::new("actor.holds_item", item, "the body does not hold the item"))
}

fn walk_to(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    send(world, args, room, "walk_to", false, 0.0)
}

fn leave_through(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    send(world, args, room, "leave_through", true, 0.0)
}

fn form_up(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    let Some(spacing) = args[2].as_number().map(|value| value as f32).filter(|value| value.is_finite()) else {
        return CommandOutcome::refused("actor.form_up needs finite spacing in pixels");
    };
    send(world, &[args[0].clone(), args[1].clone(), args[3].clone()], room, "form_up", false, spacing)
}

fn release(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    let Some(character) = Who::of(&args[0]) else {
        return CommandOutcome::refused("`actor.release` takes a character");
    };
    let cast = match cast_of(world, character, room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    for (body, sim_id, at) in cast {
        let mut entity = world.entity_mut(body);
        let from = entity.take::<DirectedFrom>();
        entity.remove::<(Visit, Leaving, Posed, Errand, Departed)>();
        let target = LiveBodyId::new(sim_id, at);
        // What the scene took it from, when that was a preset of its own (a
        // placement's override); otherwise its default, as before.
        match from.map(|from| from.0) {
            Some(ambition_characters::control::brain_binding::AutonomousSource::CatalogPreset(preset)) => {
                world.write_message(BrainCommand::use_preset(target, preset))
            },
            _ => world.write_message(BrainCommand::restore_default(target)),
        };
    }
    CommandOutcome::Done
}

fn face(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    let (Some(character), Some(way)) = (Who::of(&args[0]), Who::of(&args[1])) else {
        return CommandOutcome::refused("`actor.face` takes a character and a way");
    };
    let cast = match cast_of(world, character, room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let toward: Vec<(Option<LiveRoomInstance>, ae::Vec2)> = match way {
        Who::Character("left" | "right") => Vec::new(),
        other => {
            let others = match cast_of(world, other, room) {
                Ok(others) => others,
                Err(why) => return CommandOutcome::refused(format!("`actor.face` faces `left`, `right` or a body, and {why}")),
            };
            others
                .iter()
                .filter_map(|(body, _, at)| world.get::<ae::BodyKinematics>(*body).map(|k| (*at, k.pos)))
                .collect()
        }
    };
    for (body, _, at) in cast {
        let Some(mut kinematics) = world.get_mut::<ae::BodyKinematics>(body) else {
            continue;
        };
        let here = kinematics.pos;
        let facing = match way {
            Who::Character("left") => -1.0,
            Who::Character("right") => 1.0,
            _ => {
                let nearest = toward
                    .iter()
                    .filter(|(room, _)| *room == at)
                    .map(|(_, pos)| *pos)
                    .min_by(|a, b| (*a - here).length().total_cmp(&(*b - here).length()));
                match nearest {
                    Some(pos) if pos.x != here.x => (pos.x - here.x).signum(),
                    _ => continue,
                }
            }
        };
        kinematics.facing = facing;
    }
    CommandOutcome::Done
}

/// How many turns a second a launched body spins, at 1000 px/s.
const LAUNCH_SPIN_PER_KPX: f32 = 2.2;

fn launch(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let number = |arg: &AuthoredArg| arg.as_number().map(|n| n as f32).filter(|n| n.is_finite());
    let (Some(who), Some(vx), Some(vy), Some(seconds)) = (Who::of(&args[0]), number(&args[1]), number(&args[2]), number(&args[3])) else {
        return CommandOutcome::refused("`actor.launch` takes a character, two finite speeds and finite seconds");
    };
    if seconds <= 0.0 {
        return CommandOutcome::refused("`actor.launch` needs a flight above zero seconds");
    }
    let cast = match cast_of(world, who, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    for (body, ..) in cast {
        let speed = ae::Vec2::new(vx, vy);
        if let Some(mut flight) = world.get_mut::<ae::body_clusters::BodyFlightState>(body) {
            flight.stage_launch(speed, false, Default::default());
        }
        // The flight a fighter flies after a hard hit: the hitstun keeps it
        // in the launched-bodies view (the plume of smoke behind it), and the
        // control lock is the beat of the launch blast at its start.
        if let Some(mut combat) = world.get_mut::<ambition_characters::actor::BodyCombat>(body) {
            combat.hitstun_timer = combat.hitstun_timer.max(seconds);
            combat.recoil_lock_timer = combat.recoil_lock_timer.max(LAUNCH_BLAST_SECONDS.min(seconds));
        }
        let spin = vx.signum() * LAUNCH_SPIN_PER_KPX * speed.length() / 1000.0;
        world.entity_mut(body).insert((
            ambition_platformer2d_shared_tangle::body::PassesSolids,
            ambition_platformer2d_shared_tangle::body::Launched { left: seconds, flown: 0.0, spin },
        ));
        let room = world
            .get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(body)
            .map(|stamp| stamp.0)
            .or(context.room);
        world.write_message(ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest {
            amplitude_px: LAUNCH_SHAKE_PX,
            room,
        });
    }
    CommandOutcome::Done
}

/// The seconds of the launch blast at the start of a flight (the spark flare
/// of a hard hit in a platform fighter).
const LAUNCH_BLAST_SECONDS: f32 = 0.3;

/// How hard the screen shakes when a body is knocked out of the scene.
const LAUNCH_SHAKE_PX: f32 = 12.0;

/// A launched body's flight: when its time is up or it is out of its room,
/// it leaves the world in a knockout blast, as a fighter does when it crosses
/// the blast line (`KnockoutBeatRequested`, drawn from the edge of the screen
/// it went out of).
pub fn fly_launched_bodies(
    mut commands: Commands,
    time: bevy::prelude::Res<ambition_time::WorldTime>,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    mut bodies: Query<(Entity, &mut ambition_platformer2d_shared_tangle::body::Launched, &ae::BodyKinematics)>,
    mut knockouts: bevy::prelude::MessageWriter<ambition_vfx::vfx::KnockoutBeatRequested>,
) {
    for (body, mut launched, kinematics) in &mut bodies {
        let dt = time.sim_dt() * freeze.scale_of(body);
        launched.flown += dt;
        launched.left -= dt;
        let room = rooms.of(body);
        let out_of_room = specs.as_ref().and_then(|specs| {
            let definition = specs.definition_in(specs.live().of(body)?)?;
            let size = specs.rooms().spec(definition).world.size;
            let aabb = kinematics.aabb();
            Some(aabb.max.x < 0.0 || aabb.max.y < 0.0 || aabb.min.x > size.x || aabb.min.y > size.y)
        });
        if launched.left > 0.0 && out_of_room != Some(true) {
            continue;
        }
        knockouts.write(ambition_vfx::vfx::KnockoutBeatRequested {
            pos: kinematics.pos,
            // Out of the scene for good: the bigger blast.
            eliminated: true,
            launch: kinematics.vel,
            room,
        });
        commands.entity(body).despawn();
    }
}

fn plane(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let (Some(who), Some(plane)) = (Who::of(&args[0]), args[1].as_name()) else {
        return CommandOutcome::refused("`actor.plane` takes a character and a plane");
    };
    let plane = match plane {
        "playable" => ae::DepthPlane::PLAYABLE,
        "behind" => ae::DepthPlane::BEHIND,
        other => return CommandOutcome::refused(format!("`actor.plane` takes `playable` or `behind`, not `{other}`")),
    };
    let cast = match cast_of(world, who, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    for (body, ..) in cast {
        // The playable plane is the absence of the component.
        if plane.is_playable() {
            world.entity_mut(body).remove::<ae::DepthPlane>();
        } else {
            world.entity_mut(body).insert(plane);
        }
    }
    CommandOutcome::Done
}

fn talk_to(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let (Some(talker), Some(node)) = (Who::of(&args[0]), args[1].as_name()) else {
        return CommandOutcome::refused("`actor.talk_to` takes a character and a node");
    };
    let cast = match cast_of(world, talker, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let [(body, ..)] = cast.as_slice() else {
        return CommandOutcome::refused(format!("{} bodies are {talker} in the asking room; name one with a role", cast.len()));
    };
    match super::interact::talk_to(world, *body, node) {
        Ok(()) => CommandOutcome::Done,
        Err(why) => CommandOutcome::refused(why),
    }
}

fn pose(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    let (Some(character), Some(row), Some(mode)) = (Who::of(&args[0]), args[1].as_name(), args[2].as_name()) else {
        return CommandOutcome::refused("`actor.pose` takes a character, a row and `loop` or `hold`");
    };
    let looping = match mode {
        "loop" => true,
        "hold" => false,
        other => return CommandOutcome::refused(format!("`actor.pose` loops (`loop`) or holds (`hold`) its row, not `{other}`")),
    };
    let cast = match cast_of(world, character, room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let since = world.get_resource::<ambition_time::SimTick>().map_or(0, |tick| tick.get());
    for (body, _, _) in cast {
        let mut entity = world.entity_mut(body);
        remember_autonomous_source(&mut entity);
        // A takeover, as a walk is: the life stops its plan, and its own walk
        // ends so the body stands in the pose (TR3).
        if let Some(mut life) = entity.get_mut::<super::life::Life>() {
            super::life::yield_to_direction(&mut life);
        }
        if entity.get::<Visit>().is_some_and(|visit| matches!(visit.owner, VisitOwner::Life { .. })) {
            entity.remove::<Visit>();
        }
        entity.insert(Posed { row: row.to_owned(), since, looping });
    }
    CommandOutcome::Done
}

fn hold(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    use ambition_combat::held_items::HeldItem;
    let (Some(character), Some(item)) = (Who::of(&args[0]), args[1].as_name()) else {
        return CommandOutcome::refused("`actor.hold` takes a character and a held item");
    };
    let Some(spec) = ambition_characters::brain::held_item_by_id(item) else {
        return CommandOutcome::refused(format!("`{item}` is not a held item of the registry"));
    };
    let cast = match cast_of(world, character, room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    if let Some(busy) = cast
        .iter()
        .filter_map(|(body, ..)| world.get::<HeldItem>(*body))
        .find(|held| held.id() != item)
    {
        return CommandOutcome::refused(format!("a body of {character} already holds `{}`", busy.id()));
    }
    for (body, _, _) in cast {
        let held = HeldItem::new(spec.clone());
        // The hand changes the body's repertoire: fold it for the new hand.
        ambition_combat::hand::refold_in_world_with_held(world, body, Some(&held));
        world.entity_mut(body).insert(held);
    }
    CommandOutcome::Done
}

fn push(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let (Some(character), Some(vx), Some(vy)) = (Who::of(&args[0]), args[1].as_number(), args[2].as_number()) else {
        return CommandOutcome::refused("`actor.push` takes a character and a velocity");
    };
    let velocity = ae::Vec2::new(vx as f32, vy as f32);
    if !velocity.is_finite() {
        return CommandOutcome::refused("`actor.push` needs a finite velocity");
    }
    let cast = match cast_of(world, character, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let mut applied = false;
    for (body, _, _) in cast {
        if let Some(mut flight) = world.get_mut::<ae::BodyFlightState>(body) {
            flight.stage_launch(velocity, true, Default::default());
            applied = true;
        }
    }
    if applied { CommandOutcome::Done } else { CommandOutcome::refused("no body of the character can take the push") }
}

/// How fast a shove throws a body at its middle; at its edge, slower.
const SHOVE_SPEED: f32 = 520.0;
/// How high a shove lifts a body off its feet (px/s, up).
const SHOVE_LIFT: f32 = 280.0;
/// How long a shoved actor reels before it acts again.
const SHOVE_STUN_S: f32 = 0.45;

fn shove(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    let (Some(character), Some(radius)) = (Who::of(&args[0]), args[1].as_number()) else {
        return CommandOutcome::refused("`actor.shove` takes a character and a radius");
    };
    let radius = radius as f32;
    if !(radius.is_finite() && radius > 0.0) {
        return CommandOutcome::refused("`actor.shove` needs a finite radius above zero");
    }
    let cast = match cast_of(world, character, room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    for (shover, _, at) in cast {
        let Some((center, facing)) = world.get::<ae::BodyKinematics>(shover).map(|k| (k.pos, k.facing)) else {
            continue;
        };
        let mut state: SystemState<(
            ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
            Query<(
                Entity,
                &ae::BodyKinematics,
                &mut ae::body_clusters::BodyFlightState,
                Option<&ambition_characters::actor::BodyHealth>,
                Option<&mut ambition_characters::actor::BodyCombat>,
            )>,
        )> = SystemState::new(world);
        let Ok((rooms, mut bodies)) = state.get_mut(world) else {
            continue;
        };
        for (body, kinematics, mut flight, health, combat) in &mut bodies {
            if body == shover || rooms.of(body) != at || !alive(health) {
                continue;
            }
            let apart = kinematics.pos - center;
            let distance = apart.length();
            if distance > radius {
                continue;
            }
            let away = if apart.x.abs() > 0.5 { apart.x.signum() } else { facing.signum() };
            let speed = SHOVE_SPEED * (1.0 - 0.4 * distance / radius);
            flight.stage_launch(ae::Vec2::new(away * speed, -SHOVE_LIFT), false, Default::default());
            if let Some(mut combat) = combat {
                combat.hitstun_timer = combat.hitstun_timer.max(SHOVE_STUN_S);
            }
        }
        state.apply(world);
        world.write_message(ambition_vfx::vfx::VfxInRoom {
            room: at,
            vfx: ambition_vfx::vfx::VfxMessage::Burst {
                pos: center,
                count: 22,
                speed: 260.0,
                color: [0.86, 0.78, 0.62, 0.9],
                kind: ambition_vfx::vfx::ParticleKind::Dust,
            },
        });
    }
    CommandOutcome::Done
}

fn fight(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    use ambition_combat::components::{ActorAggression, ActorDisposition, AggressionMode, Grudge};
    let (Some(character), Some(target)) = (Who::of(&args[0]), Who::of(&args[1])) else {
        return CommandOutcome::refused("`actor.fight` takes a character and a target character");
    };
    let cast = match cast_of(world, character, room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let foes: Vec<(Entity, Option<LiveRoomInstance>, ae::Vec2)> = match cast_of(world, target, room) {
        Ok(foes) => foes,
        Err(why) => return CommandOutcome::refused(why),
    }
    .iter()
        .filter_map(|(body, _, at)| world.get::<ae::BodyKinematics>(*body).map(|k| (*body, *at, k.pos)))
        .collect();
    let mut state: SystemState<(
        Commands,
        ambition_characters::prepared::SessionCast,
        Query<(
            &ae::BodyKinematics,
            &CharacterForm,
            &mut ActorAggression,
            &mut ActorDisposition,
            Option<&ambition_characters::brain::ActionSet>,
            &ambition_combat::actor_tuning::ActorConfig,
            &ambition_combat::components::ActorIdentity,
            &ae::BodyAbilities,
        )>,
    )> = SystemState::new(world);
    let mut set = 0;
    {
        let Ok((mut commands, prepared, mut bodies)) = state.get_mut(world) else {
            return CommandOutcome::refused("`actor.fight` found no bodies to set on");
        };
        for (body, _, at) in &cast {
            let Ok((kinematics, worn, mut aggression, mut disposition, repertoire, config, identity, abilities)) =
                bodies.get_mut(*body)
            else {
                continue;
            };
            let here = kinematics.pos;
            let Some(foe) = foes
                .iter()
                .filter(|(_, room, _)| room == at)
                .min_by(|a, b| (a.2 - here).length().total_cmp(&(b.2 - here).length()))
                .map(|(foe, ..)| *foe)
            else {
                continue;
            };
            let Some(policy) = prepared.get().and_then(|registry| {
                ambition_platformer2d_actor_spawn::brain_builders::authored_provoked_policy(registry, worn.id())
            }) else {
                continue;
            };
            aggression.mode = AggressionMode::Hostile;
            aggression.target = Some(foe);
            aggression.grudge = Some(Grudge::Body(foe));
            crate::body::actors::provoke_actor_in_place(
                &mut commands,
                *body,
                (config, identity, abilities.abilities),
                &mut disposition,
                repertoire,
                Some(policy),
            );
            set += 1;
        }
    }
    state.apply(world);
    if set == 0 {
        return CommandOutcome::refused(format!("no body of {character} has a provoked mind to fight with"));
    }
    CommandOutcome::Done
}

/// How long a scene's throw is in the air, at most and at least.
const THROW_FLIGHT_S: (f32, f32) = (0.45, 0.85);
/// How far a scene's throw travels in each second of its flight, before the
/// clamp above.
const THROW_PACE: f32 = 380.0;

fn throw(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    let (Some(character), Some(target)) = (Who::of(&args[0]), Who::of(&args[1])) else {
        return CommandOutcome::refused("`actor.throw` takes a character and a target character");
    };
    let cast = match cast_of(world, character, room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let targets: Vec<(Option<LiveRoomInstance>, ae::Vec2)> = match cast_of(world, target, room) {
        Ok(targets) => targets,
        Err(why) => return CommandOutcome::refused(why),
    }
    .iter()
        .filter_map(|(body, _, at)| world.get::<ae::BodyKinematics>(*body).map(|k| (*at, k.pos)))
        .collect();
    throw_towards(world, cast, |_, at, here| {
        targets.iter().filter(|(room, _)| *room == at).map(|(_, pos)| *pos)
            .min_by(|a, b| (*a - here).length().total_cmp(&(*b - here).length()))
    })
}

fn throw_at(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let (Some(who), Some(mark)) = (Who::of(&args[0]), args[1].as_name()) else {
        return CommandOutcome::refused("actor.throw_at needs a body and a mark");
    };
    let cast = match cast_of(world, who, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let aims: Vec<_> = cast.iter().filter_map(|(body, ..)| place_of(world, *body, mark, false).map(|pos| (*body, pos))).collect();
    throw_towards(world, cast, |body, _, _| {
        aims.iter().find_map(|(thrower, pos)| (*thrower == body).then_some(*pos))
    })
}

fn throw_towards(
    world: &mut World,
    cast: Vec<(Entity, SimId, Option<LiveRoomInstance>)>,
    aim_of: impl Fn(Entity, Option<LiveRoomInstance>, ae::Vec2) -> Option<ae::Vec2>,
) -> CommandOutcome {
    use ambition_combat::hand::RepertoireQuery;
    use ambition_held_items::{GroundItem, ItemBody, ItemCustody, Release};
    use ambition_held_items::{HeldMaterialBasis, ItemReleaseWorld, release_carried_item};

    let mut state: SystemState<(
        Commands,
        ItemReleaseWorld,
        Query<(&mut ae::BodyKinematics, RepertoireQuery), bevy::prelude::Without<GroundItem>>,
        Query<(Entity, &GroundItem, &ae::BodyKinematics, &mut ItemCustody, &HeldMaterialBasis)>,
        Query<&ItemBody>,
    )> = SystemState::new(world);
    let Ok((mut commands, release_world, mut bodies, mut items, item_physics)) = state.get_mut(world) else {
        return CommandOutcome::refused("the item release system is absent");
    };
    let mut thrown = 0;
    for (body, _, room) in cast {
        let Ok((mut kin, mut repertoire)) = bodies.get_mut(body) else { continue };
        let Some(aim) = aim_of(body, room, kin.pos) else { continue };
        let Some((item, _, stored, _, basis)) = items.iter_mut().find(|(_, _, _, custody, _)| custody.held_by(body)) else {
            continue;
        };
        let Ok(material) = basis.present(stored.material, kin.material) else { continue };
        let side = if aim.x >= kin.pos.x { 1.0 } else { -1.0 };
        let size = kin.size();
        let item_size = stored.canonical_size * material.scale();
        let from = kin.pos + ae::Vec2::new(side * ((size.x + item_size.x) * 0.5 + 6.0), -size.y * 0.3);
        let gap = aim - from;
        let flight = (gap.x.abs() / THROW_PACE).clamp(THROW_FLIGHT_S.0, THROW_FLIGHT_S.1);
        let scale = item_physics.get(item).map_or(1.0, |physics| physics.gravity_scale);
        let gravity = ambition_held_items::GROUND_ITEM_GRAVITY * scale;
        let vel = ae::Vec2::new(gap.x / flight, (gap.y - 0.5 * gravity * flight * flight) / flight);
        if matches!(release_carried_item(&mut commands, body, &mut repertoire, &mut items, &kin, &release_world, from, vel, Release::Throw), Ok(true)) {
            kin.facing = side;
            thrown += 1;
        }
    }
    state.apply(world);
    if thrown == 0 {
        return CommandOutcome::refused("no body could release a physical item at the target");
    }
    CommandOutcome::Done
}

fn beaten(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let character = match Who::of(&args[0]) {
        Some(Who::Character(character)) => character,
        Some(Who::Body(id, room)) => {
            let body = match bound_body(world, id, room) {
                Ok((body, _)) => body,
                Err(refusal) => return refusal,
            };
            let beaten = world
                .get::<ambition_characters::actor::BodyHealth>(body)
                .zip(world.get::<ambition_combat::components::CombatCapabilities>(body))
                .is_some_and(|(health, caps)| {
                    health.health.current > 0 && caps.beaten_at.is_some_and(|floor| health.health.current <= floor)
                });
            return if beaten {
                ConditionOutcome::Satisfied
            } else {
                ConditionOutcome::NotSatisfied(WhyNot::new("actor.beaten", id.to_string(), "it is not beaten".to_owned()))
            };
        }
        None => return ConditionOutcome::Unanswerable("`actor.beaten` takes a character".into()),
    };
    let Some(mut bodies) = world.try_query::<(
        &CharacterForm,
        &ambition_characters::actor::BodyHealth,
        &ambition_combat::components::CombatCapabilities,
    )>() else {
        return ConditionOutcome::Unanswerable("no body has a character in this composition".into());
    };
    let beaten = bodies.iter(world).any(|(worn, health, caps)| {
        worn.0.as_str() == character
            && health.health.current > 0
            && caps.beaten_at.is_some_and(|floor| health.health.current <= floor)
    });
    if beaten {
        ConditionOutcome::Satisfied
    } else {
        ConditionOutcome::NotSatisfied(WhyNot::new("actor.beaten", character, "no body of it is beaten".to_owned()))
    }
}

/// Draw each posed body with its pose's row, on the pose's own clock; and
/// take the pin away when the pose ends. A pin another writer holds (a
/// conductor's) is left alone; a body's rest row gives way to a pose.
/// (sim, after the rest rows)
pub fn pin_poses(
    tick: bevy::prelude::Res<ambition_time::SimTick>,
    mut bodies: Query<
        (Entity, Option<&Posed>, Option<&mut ambition_sprite_sheet::character::PinnedRow>),
        bevy::prelude::Or<(bevy::prelude::With<Posed>, bevy::prelude::With<ambition_sprite_sheet::character::PinnedRow>)>,
    >,
    mut commands: Commands,
) {
    use ambition_sprite_sheet::character::PinnedRow;
    const TICK_S: f32 = 1.0 / 60.0;
    for (body, posed, pinned) in &mut bodies {
        match (posed, pinned) {
            (Some(posed), None) => {
                let mut pin = PinnedRow::default();
                pin.pin_as(POSE_ROW_WRITER, &[posed.row.as_str()], tick.get().saturating_sub(posed.since) as f32 * TICK_S, posed.looping);
                commands.entity(body).try_insert(pin);
            }
            (Some(posed), Some(mut pinned))
                if pinned.written_by(POSE_ROW_WRITER)
                    || pinned.written_by(ambition_sprite_sheet::character::rest_row::REST_ROW_WRITER)
                    || !pinned.is_pinned() =>
            {
                let elapsed = tick.get().saturating_sub(posed.since) as f32 * TICK_S;
                pinned.pin_as(POSE_ROW_WRITER, &[posed.row.as_str()], elapsed, posed.looping);
            }
            (None, Some(mut pinned)) if pinned.written_by(POSE_ROW_WRITER) => pinned.clear(),
            _ => {}
        }
    }
}

fn arrived(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let character = match Who::of(&args[0]) {
        Some(Who::Character(character)) => character,
        Some(Who::Body(id, room)) => {
            let observed = match bound_body(world, id, room) {
                Ok((_, false)) => "it has fallen",
                Ok((body, true)) if world.get::<Visit>(body).is_some_and(Visit::arrived_for_direction) => {
                    return ConditionOutcome::Satisfied;
                }
                // A walk that ended without arriving is not still on its way.
                Ok((body, true)) => match directed_outcome(world.get::<Visit>(body)) {
                    Some(VisitOutcome::NoRoute) => "its walk ended: no route gets there",
                    Some(VisitOutcome::ExecutionFailed) => "its walk ended: its tries ran out",
                    _ => "it is not there yet",
                },
                Err(refusal) => return refusal,
            };
            return ConditionOutcome::NotSatisfied(WhyNot::new("actor.arrived", id.to_string(), observed.to_owned()));
        }
        None => return ConditionOutcome::Unanswerable("`actor.arrived` takes a character".into()),
    };
    arrived_in(world, character, None)
}

fn arrived_in(world: &World, character: &str, room: Option<LiveRoomInstance>) -> ConditionOutcome {
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
    let Some(mut bodies) = world.try_query::<(&CharacterForm, Option<&Visit>, Option<&ambition_characters::actor::BodyHealth>, Option<&InRoomInstance>)>()
    else {
        return ConditionOutcome::Unanswerable("no body has a character in this composition".into());
    };
    let visits: Vec<(bool, bool)> = bodies
        .iter(world)
        .filter(|(worn, _, health, at)| {
            worn.0.as_str() == character && alive(*health) && room.is_none_or(|room| at.is_some_and(|at| at.0 == room))
        })
        .map(|(_, visit, _, _)| {
            (visit.is_some_and(Visit::arrived_for_direction), directed_outcome(visit).is_some_and(failed))
        })
        .collect();
    let waiting = visits.iter().filter(|(arrived, _)| !*arrived).count();
    // A walk that ended without arriving is not still on its way.
    let ended = visits.iter().filter(|(_, failed)| *failed).count();
    if !visits.is_empty() && waiting == 0 {
        ConditionOutcome::Satisfied
    } else {
        ConditionOutcome::NotSatisfied(WhyNot::new(
            "actor.arrived",
            character,
            if visits.is_empty() {
                "no body of it lives".to_owned()
            } else if ended > 0 {
                format!("{waiting} of {} not there yet, {ended} of them by a walk that failed", visits.len())
            } else {
                format!("{waiting} of {} not there yet", visits.len())
            },
        ))
    }
}

/// What became of the walk a scene sent `visit`'s body on. `None` for a body
/// no scene sent: a life's own walk answers no scene.
fn directed_outcome(visit: Option<&Visit>) -> Option<VisitOutcome> {
    visit.filter(|visit| !matches!(visit.owner, VisitOwner::Life { .. })).map(|visit| visit.outcome)
}

fn failed(outcome: VisitOutcome) -> bool {
    matches!(outcome, VisitOutcome::NoRoute | VisitOutcome::ExecutionFailed)
}

/// The directed walk of each live body `who` names (see [`directed_outcome`]).
/// A bound body that fell has no live body; one that retired is refused.
fn directed_walks(world: &World, who: &Who) -> Result<Vec<Option<VisitOutcome>>, ConditionOutcome> {
    match who {
        Who::Body(id, room) => match bound_body(world, id, *room)? {
            (_, false) => Ok(Vec::new()),
            (body, true) => Ok(vec![directed_outcome(world.get::<Visit>(body))]),
        },
        Who::Character(character) => {
            let Some(mut bodies) = world.try_query::<(&CharacterForm, Option<&Visit>, Option<&ambition_characters::actor::BodyHealth>)>()
            else {
                return Err(ConditionOutcome::Unanswerable("no body has a character in this composition".into()));
            };
            Ok(bodies
                .iter(world)
                .filter(|(worn, _, health)| worn.0.as_str() == *character && alive(*health))
                .map(|(_, visit, _)| directed_outcome(visit))
                .collect())
        }
    }
}

fn walk_ended(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(who) = Who::of(&args[0]) else {
        return ConditionOutcome::Unanswerable("`actor.walk_ended` takes a character".into());
    };
    let walks = match directed_walks(world, &who) {
        Ok(walks) => walks,
        Err(refusal) => return refusal,
    };
    let walking = walks.iter().filter(|walk| !walk.is_some_and(|outcome| outcome != VisitOutcome::Pending)).count();
    if !walks.is_empty() && walking == 0 {
        ConditionOutcome::Satisfied
    } else {
        ConditionOutcome::NotSatisfied(WhyNot::new(
            "actor.walk_ended",
            who.to_string(),
            if walks.is_empty() { "no body of it lives".to_owned() } else { format!("{walking} of {} still on the way or never sent", walks.len()) },
        ))
    }
}

fn walk_failed(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(who) = Who::of(&args[0]) else {
        return ConditionOutcome::Unanswerable("`actor.walk_failed` takes a character".into());
    };
    match directed_walks(world, &who) {
        Err(refusal) => refusal,
        Ok(walks) if walks.iter().flatten().any(|outcome| failed(*outcome)) => ConditionOutcome::Satisfied,
        Ok(_) => ConditionOutcome::NotSatisfied(WhyNot::new("actor.walk_failed", who.to_string(), "no walk a scene sent it on has failed".to_owned())),
    }
}

fn group_arrived(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(character), AuthoredArg::Occupant(_, room)) = (args[0].as_name(), &args[1]) else {
        return ConditionOutcome::Unanswerable("`actor.group_arrived` needs a character and a bound room role".into());
    };
    arrived_in(world, character, Some(*room))
}

/// The leave of each live body `who` names: departed (`Some(true)`), still
/// leaving or refused (`Some(false)`, with the refusal), never sent (`None`).
/// A bound body that retired is departed: a crossing into a room nobody holds
/// despawns it (a durable one is rebuilt there from its row), while a fall
/// leaves a fallen body, which is not departed.
fn departures(world: &World, who: &Who) -> Result<Vec<(Option<bool>, Option<LeaveRefusal>)>, ConditionOutcome> {
    let leave = |body: Entity| -> (Option<bool>, Option<LeaveRefusal>) {
        if world.get::<Departed>(body).is_some() {
            return (Some(true), None);
        }
        match world.get::<Leaving>(body) {
            Some(leaving) => (Some(false), leaving.refused),
            None => (None, None),
        }
    };
    match who {
        Who::Body(id, room) => match carrying_in(world, id, *room).as_slice() {
            [] => Ok(vec![(Some(true), None)]),
            [(_, _, false)] => Ok(Vec::new()),
            [(body, _, true)] => Ok(vec![leave(*body)]),
            many => Err(ConditionOutcome::Unanswerable(format!("{} bodies are `{id}`", many.len()))),
        },
        Who::Character(character) => {
            let Some(mut bodies) = world.try_query::<(Entity, &CharacterForm, Option<&ambition_characters::actor::BodyHealth>)>() else {
                return Err(ConditionOutcome::Unanswerable("no body has a character in this composition".into()));
            };
            Ok(bodies
                .iter(world)
                .filter(|(_, worn, health)| worn.0.as_str() == *character && alive(*health))
                .map(|(body, ..)| leave(body))
                .collect())
        }
    }
}

fn departed(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(who) = Who::of(&args[0]) else {
        return ConditionOutcome::Unanswerable("`actor.departed` takes a character".into());
    };
    let leaves = match departures(world, &who) {
        Ok(leaves) => leaves,
        Err(refusal) => return refusal,
    };
    let staying = leaves.iter().filter(|(departed, _)| *departed != Some(true)).count();
    if !leaves.is_empty() && staying == 0 {
        return ConditionOutcome::Satisfied;
    }
    let refused = leaves.iter().filter(|(_, refusal)| refusal.is_some()).count();
    ConditionOutcome::NotSatisfied(WhyNot::new(
        "actor.departed",
        who.to_string(),
        if leaves.is_empty() {
            "no body of it lives".to_owned()
        } else if refused > 0 {
            format!("{staying} of {} still here, {refused} of them refused the crossing", leaves.len())
        } else {
            format!("{staying} of {} still here or never sent", leaves.len())
        },
    ))
}

fn departure_refused(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(who) = Who::of(&args[0]) else {
        return ConditionOutcome::Unanswerable("`actor.departure_refused` takes a character".into());
    };
    match departures(world, &who) {
        Err(refusal) => refusal,
        Ok(leaves) if leaves.iter().any(|(_, refusal)| refusal.is_some()) => ConditionOutcome::Satisfied,
        Ok(_) => ConditionOutcome::NotSatisfied(WhyNot::new(
            "actor.departure_refused",
            who.to_string(),
            "no crossing a scene sent it on was refused".to_owned(),
        )),
    }
}

fn gone(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let character = match Who::of(&args[0]) {
        Some(Who::Character(character)) => character,
        Some(Who::Body(id, room)) => {
            let live = carrying_in(world, id, room).iter().filter(|(.., alive)| *alive).count();
            return if live == 0 {
                ConditionOutcome::Satisfied
            } else {
                ConditionOutcome::NotSatisfied(WhyNot::new("actor.gone", id.to_string(), format!("{live} live")))
            };
        }
        None => return ConditionOutcome::Unanswerable("`actor.gone` takes a character".into()),
    };
    let live = live_count(world, character, None).unwrap_or(0);
    if live == 0 {
        ConditionOutcome::Satisfied
    } else {
        ConditionOutcome::NotSatisfied(WhyNot::new("actor.gone", character, format!("{live} live")))
    }
}

/// A leaving body that reaches its zone goes through it. Into a live room it
/// comes out at the zone's arrival there (what it carries goes with it, its
/// room stamp names the room, and a body with durable whereabouts gets its
/// `Placed` row there). Into a room that is not live, a body with durable
/// whereabouts leaves through the ledger (its `Placed` row names that room)
/// and is despawned, with what it carries; any other body is despawned. A
/// zone the room does not lead through (no transition) despawns the body:
/// it went out of the world the scene shows.
#[allow(clippy::type_complexity)]
pub fn leave_through_zones(
    mut commands: Commands,
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    cohort: super::crossing::CrossingCohort,
    mut bodies: Query<(
        Entity,
        &mut Leaving,
        &Visit,
        &SimId,
        &ambition_combat::actor_tuning::ActorConfig,
        Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
        ae::BodyClusterQueryData,
        &mut ae::movement::MotionModel,
        Option<&super::crossing::DepartureDecided>,
    )>,
    mut occurrences: Option<bevy::prelude::ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
    // When a crossing under a room-rewinding host may be made (XR4). A
    // replay hides the other rooms, so a destination would read as dormant:
    // a replay only decides (again) and the crossing waits for a live tick.
    replay: Option<bevy::prelude::Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
    (tick, boundary): (bevy::prelude::Res<ambition_time::SimTick>, Option<bevy::prelude::Res<ae::ConfirmedFrameBoundary>>),
    // What a player's crossing of the same zone reads (XR2): a shut gate
    // portal lets nobody through, and a dialed ring leads where it is dialed.
    admission: ambition_platformer2d_world::rooms::CrossingAdmission,
    network: Option<bevy::prelude::Res<ambition_platformer2d_world::rooms::GateNetworkState>>,
    // The rooms each crossing touched, for a host that rewinds rooms alone.
    mut cuts: Option<bevy::prelude::ResMut<ambition_platformer2d_shared_tangle::lifecycle::DirectCrossingCuts>>,
    // The destination's walls as this body meets them, for its arrival.
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    seats: super::crossing::SeatReads<bevy::prelude::Without<Leaving>>,
) {
    use ae::AabbExt;
    let Some(specs) = specs else {
        return;
    };
    let mut edges: Option<Vec<(Entity, Entity)>> = None;
    for (body, mut leaving, visit, sim_id, config, origin, mut cluster, mut model, decided) in &mut bodies {
        if leaving.refused.is_some() {
            continue;
        }
        let Some(body_room) = specs.live().of(body) else {
            continue;
        };
        let Some(from) = specs.definition_in(body_room) else {
            continue;
        };
        let rooms = specs.rooms();
        let Some(zone) = rooms.spec(from).loading_zones.iter().find(|zone| zone.id == leaving.zone) else {
            continue;
        };
        // Touching the zone is reaching it: an edge zone is a wall for every
        // body but a driven one (`contribute_loading_zone_walls`), so a sent
        // body comes up against it and never inside.
        let reach = ae::Vec2::splat(ae::navigation::ARRIVE_TOLERANCE);
        let near = ae::Aabb { min: zone.aabb.min - reach, max: zone.aabb.max + reach };
        if visit.outcome != VisitOutcome::Arrived && !cluster.kinematics.aabb().strict_intersects(near) {
            super::crossing::forget_departure(&mut commands, body, decided);
            continue;
        }
        // A shut portal or a locked door: the body waits in its zone until
        // it opens.
        if !admission.lets_through(&leaving.zone) {
            super::crossing::forget_departure(&mut commands, body, decided);
            continue;
        }
        // The selected ring route first, as the player's crossing reads it;
        // only a zone with no route and no edge leaves the scene.
        let routed = match network.as_deref().and_then(|network| network.route_from(&leaving.zone)) {
            Some(link) => rooms.transition_into(from, &leaving.zone, &link.far_room, &link.far),
            None => rooms.transition_through(from, &leaving.zone),
        };
        let live_into: Vec<LiveRoomInstance> = routed.as_ref().map_or_else(Vec::new, |transition| {
            specs
                .live_rooms()
                .filter(|(_, definition)| definition.index() == transition.target_room)
                .map(|(live, _)| live)
                .collect()
        });
        let destination = match (&routed, live_into.as_slice()) {
            (None, _) => super::crossing::CrossingDestination::Leaves,
            (Some(_), [into]) => super::crossing::CrossingDestination::Live(*into),
            (Some(transition), []) => {
                super::crossing::CrossingDestination::Dormant(rooms.rooms[transition.target_room].id.clone())
            },
            (Some(_), [_, _, ..]) => super::crossing::CrossingDestination::Undetermined,
        };
        // Under a host that rewinds rooms alone, made only once the tick that
        // decided it, for this destination, is confirmed (XR4).
        if !super::crossing::departure_due(
            &mut commands,
            body,
            decided,
            &leaving.zone,
            &destination,
            tick.0,
            boundary.as_deref(),
            cuts.is_some(),
        ) || replay.is_some()
        {
            continue;
        }
        super::crossing::forget_departure(&mut commands, body, decided);
        let edges = edges.get_or_insert_with(|| cohort.edges());
        let moving = ambition_platformer2d_shared_tangle::lifecycle::custody_closure([body], edges);
        let durable = ambition_platformer2d_construction::whereabouts::keeps_durable_whereabouts(&specs, config, origin);
        let Some(transition) = routed else {
            super::crossing::settle_crossing(&mut commands, body, None, &moving);
            for gone in moving {
                commands.entity(gone).despawn();
            }
            continue;
        };
        let into_id = rooms.rooms[transition.target_room].id.clone();
        let size = cluster.kinematics.size();
        match live_into.as_slice() {
            [into] => {
                // The crossing arrives only where it fits whole (XR2).
                let admitted = super::crossing::admit_crossing_arrival(
                    &cohort,
                    &seats,
                    &collision,
                    *into,
                    Some(&rooms.rooms[transition.target_room].world),
                    body,
                    &cluster.kinematics,
                    transition.arrival,
                    &moving,
                );
                let Some(arrival) = admitted else {
                    leaving.refused = Some(LeaveRefusal::NoRoomToArrive);
                    continue;
                };
                let feet = ae::Vec2::new(arrival.x, arrival.y + size.y * 0.5);
                for moving in &moving {
                    commands
                        .entity(*moving)
                        .insert(ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(*into))
                        .remove::<(Leaving, Visit)>();
                }
                commands.entity(body).insert(Departed { zone: leaving.zone.clone(), from: body_room });
                let held = cohort.held_by(&moving);
                super::crossing::carry_held_items(&mut commands, &held, *into, &into_id, arrival, occurrences.as_deref_mut());
                if let Some(cuts) = cuts.as_deref_mut() {
                    cuts.0.extend([body_room, *into]);
                }
                let moved_by = arrival - cluster.kinematics.pos;
                let mut clusters = cluster.as_clusters_mut();
                ae::movement::transit_body(&mut model, &mut clusters, arrival, ae::movement::TransitVelocity::Zero);
                super::crossing::settle_crossing(&mut commands, body, Some(moved_by), &moving);
                if durable {
                    if let Some(occurrences) = occurrences.as_deref_mut() {
                        let _ = occurrences.admit_crossing(sim_id.clone(), &into_id, feet);
                    }
                }
            }
            // Several live instances of the destination: no one of them is
            // the destination, and this is not a dormant room. The body waits
            // in the zone, whole, until one instance remains.
            [_, _, ..] => {}
            // A durable body is rebuilt in the room it went to from its row.
            // Its row says nothing of what goes with it, so it goes alone;
            // what it holds is put down at its arrival there, when every
            // item can be remembered there. Otherwise it stays, whole, and
            // says why.
            [] if durable
                && (moving.len() != 1
                    || !super::crossing::held_items_can_be_placed(&cohort.held_by(&moving), occurrences.as_deref())) =>
            {
                leaving.refused = Some(LeaveRefusal::CannotLeaveWhole);
            }
            [] => {
                if durable {
                    let authored = Some(&rooms.rooms[transition.target_room].world);
                    let Some(feet) =
                        super::crossing::admit_dormant_arrival(&collision, authored, body, size, transition.arrival)
                    else {
                        leaving.refused = Some(LeaveRefusal::NoRoomToArrive);
                        continue;
                    };
                    if let Some(occurrences) = occurrences.as_deref_mut() {
                        let _ = occurrences.admit_crossing(sim_id.clone(), &into_id, feet);
                        let held = cohort.held_by(&moving);
                        let centre = ae::Vec2::new(feet.x, feet.y - size.y * 0.5);
                        super::crossing::place_held_items_in_dormant(&mut commands, &held, &into_id, centre, occurrences);
                    }
                }
                if let Some(cuts) = cuts.as_deref_mut() {
                    cuts.0.insert(body_room);
                }
                super::crossing::settle_crossing(&mut commands, body, None, &moving);
                for gone in moving {
                    commands.entity(gone).despawn();
                }
            }
        }
    }
}

// An exact count, so a scene meant for "the others have fallen" does not
// play when they fell together and nobody is left to see it.
fn fallen_is(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(character), Some(count)) = (args[0].as_name(), args[1].as_number()) else {
        return ConditionOutcome::Unanswerable("`actor.fallen_is` takes a character and a count".into());
    };
    let fallen = fallen_count(world, character).unwrap_or(0);
    if fallen as f64 == count {
        ConditionOutcome::Satisfied
    } else {
        ConditionOutcome::NotSatisfied(WhyNot::new("actor.fallen_is", character, format!("{fallen} fallen, not {count}")))
    }
}

fn fallen_in(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(character), Some(count), Some(room)) = (args[0].as_name(), args[1].as_number(), args[2].as_name()) else {
        return ConditionOutcome::Unanswerable("`actor.fallen_in` takes a character, a count and a room".into());
    };
    let fallen = fallen_count_in(world, character, room).unwrap_or(0);
    if fallen as f64 == count {
        ConditionOutcome::Satisfied
    } else {
        ConditionOutcome::NotSatisfied(WhyNot::new("actor.fallen_in", character, format!("{fallen} fallen in `{room}`, not {count}")))
    }
}

fn count_is(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(character), Some(count)) = (args[0].as_name(), args[1].as_number()) else {
        return ConditionOutcome::Unanswerable("`actor.count_is` takes a character and a count".into());
    };
    check_live_count(world, character, count, None)
}

fn group_count(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(character), Some(count), AuthoredArg::Occupant(_, room)) = (args[0].as_name(), args[1].as_number(), &args[2]) else {
        return ConditionOutcome::Unanswerable("`actor.group_count` needs a character, a count and a bound room role".into());
    };
    check_live_count(world, character, count, Some(*room))
}

fn check_live_count(world: &World, character: &str, count: f64, room: Option<LiveRoomInstance>) -> ConditionOutcome {
    let live = live_count(world, character, room).unwrap_or(0);
    if live as f64 == count {
        ConditionOutcome::Satisfied
    } else {
        ConditionOutcome::NotSatisfied(WhyNot::new("actor.count_is", character, format!("{live} live, not {count}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;

    /// SS7: one room live twice holds the same authored placement twice. A
    /// role bound with no room cannot tell the two bodies apart and is
    /// unanswerable; bound in its run's live room it names that room's body.
    #[test]
    fn a_bound_condition_answers_in_its_own_live_room() {
        let mut world = World::new();
        // The composition registers it; a query over an unregistered component has no answer.
        world.register_component::<ambition_characters::actor::BodyHealth>();
        let id = SimId::placement("brute");
        let rooms = [1, 2].map(LiveRoomInstance::from_ordinal);
        for room in rooms {
            world.spawn((CharacterForm("npc_brute".into()), id.clone(), InRoomInstance(room)));
        }
        let ConditionOutcome::Unanswerable(why) = beaten(&world, &[AuthoredArg::Reference(id.clone())]) else {
            panic!("the control: no room cannot choose between two bodies");
        };
        assert!(why.contains("2 bodies"), "{why}");
        for room in rooms {
            let outcome = beaten(&world, &[AuthoredArg::Occupant(id.clone(), room)]);
            assert!(matches!(outcome, ConditionOutcome::NotSatisfied(_)), "room {}: {outcome:?}", room.ordinal());
        }
        assert!(matches!(gone(&world, &[AuthoredArg::Occupant(id.clone(), rooms[0])]), ConditionOutcome::NotSatisfied(why) if why.to_string().contains("1 live")));
    }

    #[test]
    fn a_formation_waits_for_the_bodies_in_its_own_room() {
        let mut world = World::new();
        world.register_component::<ambition_characters::actor::BodyHealth>();
        let [here, away] = [1, 2].map(LiveRoomInstance::from_ordinal);
        let role = AuthoredArg::Occupant(SimId::placement("director"), here);
        let cast = AuthoredArg::Name("raider".into());
        let mut visit = Visit::to(ae::Vec2::ZERO);
        visit.outcome = VisitOutcome::Arrived;
        world.spawn((CharacterForm("raider".into()), InRoomInstance(here), visit));
        world.spawn((CharacterForm("raider".into()), InRoomInstance(away)));
        assert_eq!(group_count(&world, &[cast.clone(), AuthoredArg::Number(1.0), role.clone()]), ConditionOutcome::Satisfied);
        assert_eq!(group_arrived(&world, &[cast, role]), ConditionOutcome::Satisfied);
    }
}
