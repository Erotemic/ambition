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
//! - `actor.pose <character> <row> <loop|hold|scene>`: the body is drawn with the
//!   named row of its sheet from now on, looping it or holding its last frame
//!   ([`Posed`], pinned by [`pin_poses`]), until `actor.release` or the end of the hold for `scene`. A sheet
//!   without the row draws the body as if nothing were pinned.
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
//! - The item operations (`actor.give`, `actor.draw`, `actor.stow`,
//!   `actor.hand_over`, `actor.throw`, `actor.throw_at`) and their questions
//!   (`actor.holds`, `actor.holds_item`, `actor.carries`) are in [`items`].
//! - `actor.fetch <character> <item placement> <brain>`: the body walks to a
//!   physical item lying in its room and takes it into its hand (an existing
//!   object, not a new one).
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

use super::interact::WorldInTalk;
use ambition_characters::actor::CharacterForm;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredArg, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId, ConditionOutcome, Deferred,
    DeferredCancel,
    ParamKind, ParamSpec, PublishCommand, PublishCondition, WhyNot,
};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveBodyId, LiveRoomInstance};
use ambition_combat::targeting::MatchTeam;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::ecs::system::SystemState;
use bevy::prelude::{App, Commands, Component, Entity, Query, Res, World};

use super::brain_command::BrainCommand;

pub mod items;
pub use items::{advance_item_gestures, pin_item_gestures, ItemGesture};
use super::errand::Errand;
use super::visit::{Visit, VisitOutcome, VisitOwner};

/// A body sent out through a loading zone: when it reaches the zone it goes
/// through. Rollback state, beside its [`Visit`].
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Leaving {
    pub zone: String,
    /// It leaves the world for good (`actor.exit_through`): no room takes
    /// it, and its placement is not built again. The crossing road leaves
    /// it alone; the session's door passage carries it out
    /// (`ambition_platformer2d_session::rooms::exit`).
    pub for_good: bool,
    pub passage: DeparturePassage,
    /// The crossing was refused; the body stays where it is, whole (XR3).
    pub refused: Option<LeaveRefusal>,
    /// The caller's action ticket, settled at the crossing, or when the walk
    /// to the zone fails or another direction replaces it.
    pub reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>,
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

/// The encounter can end before a participant dies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightRole {
    Ordinary,
    Survivor,
    RetreatingBoss,
    /// Join the side that fights this foe. Keep the current controller.
    Independent,
}

/// Track a directed fight until a participant falls or leaves, or a new
/// direction replaces it. A protected fighter can yield at one health.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Fighting {
    pub role: FightRole,
    pub foe: SimId,
    pub reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>,
}

impl Fighting {
    fn side(&self) -> MatchTeam {
        MatchTeam::new(format!("opposed-to:{}", self.foe.as_str()))
    }

    fn finish(mut entity: bevy::ecs::world::EntityWorldMut<'_>) {
        if let Some(fight) = entity.take::<Fighting>() {
            if fight.role != FightRole::Ordinary && entity.get::<MatchTeam>() == Some(&fight.side()) {
                entity.remove::<MatchTeam>();
            }
        }
    }

    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        ae::navigation::mix(ae::snapshot::checksum_bytes(self.foe.as_str().as_bytes()) ^ self.role as u64)
    }
}

/// Settle each answered fight that ended this tick: `foe_beaten` (applied)
/// when the foe is at its beaten floor or down, `fighter_beaten` (failed)
/// when the fighter is, and canceled `foe_gone` or `fighter_gone` when a
/// body is no longer there to fight. (sim)
pub fn settle_fights(
    mut commands: Commands,
    mut fighters: Query<(Entity, &mut Fighting)>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    bodies: Query<(
        Entity, &SimId,
        &ambition_characters::actor::BodyHealth,
        Option<&ambition_combat::components::CombatCapabilities>,
    )>,
) {
    use ambition_extension_sdk::action::ActionStage;
    let down = |health: &ambition_characters::actor::BodyHealth, caps: Option<&ambition_combat::components::CombatCapabilities>| {
        !health.alive() || caps.and_then(|caps| caps.beaten_at()).is_some_and(|floor| health.health.current <= floor)
    };
    for (body, mut fighting) in &mut fighters {
        let foe = bodies.iter().find(|(other, id, ..)| **id == fighting.foe && rooms.of(*other) == rooms.of(body));
        let ended = match (bodies.get(body).ok(), foe) {
            (None, _) => (ActionStage::Canceled, "fighter_gone"),
            (Some((_, _, health, caps)), _) if down(health, caps) => (ActionStage::Failed, "fighter_beaten"),
            (_, None) => (ActionStage::Canceled, "foe_gone"),
            (_, Some((_, _, health, caps))) if down(health, caps) => (ActionStage::Applied, "foe_beaten"),
            _ => continue,
        };
        if let Some(reply) = fighting.reply.take() {
            commands.queue(move |world: &mut World| {
                ambition_platformer2d_shared_tangle::action_results::publish_action_result(
                    world, Some(&reply), ended.0, true, ended.1, "", Vec::new());
            });
        }
        commands.entity(body).queue(Fighting::finish);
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

/// The rule that a room's doors and gates play their passage. A game declares
/// it for its own rooms' scope, so another game's rooms in the same host keep
/// the instant crossing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ZonePassageRules;

/// The session plays the entrance. Only the crossing road can move the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeparturePassage {
    Approach,
    Entering,
    Through,
}

impl Leaving {
    pub fn through(zone: impl Into<String>) -> Self {
        Self { zone: zone.into(), for_good: false, passage: DeparturePassage::Approach, refused: None, reply: None }
    }

    /// This departure, answering `reply` at its crossing.
    pub fn answering(mut self, reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>) -> Self {
        self.reply = reply;
        self
    }

    /// Settle the caller's ticket, once.
    pub fn answer(&mut self, commands: &mut Commands, stage: ambition_extension_sdk::action::ActionStage, code: &'static str) {
        let Some(reply) = self.reply.take() else { return };
        commands.queue(move |world: &mut World| {
            ambition_platformer2d_shared_tangle::action_results::publish_action_result(
                world, Some(&reply), stage, true, code, "", Vec::new());
        });
    }

    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        let named = ae::snapshot::checksum_bytes(self.zone.as_bytes()) ^ u64::from(self.for_good).rotate_left(59);
        let refused = match self.refused {
            None => 0,
            Some(LeaveRefusal::CannotLeaveWhole) => 1,
            Some(LeaveRefusal::NoRoomToArrive) => 2,
        };
        ae::navigation::mix(named ^ refused ^ ((self.passage as u64) << 56))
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
const ATTACKER: ParamSpec = ParamSpec {
    name: "attacker",
    kind: ParamKind::Individual,
    summary: "`@role`: the one body or object the invocation bound (`@brute_bomb`), or a placement",
};
const SHARE: ParamSpec = ParamSpec {
    name: "share",
    kind: ParamKind::Number,
    summary: "a share of the body's most health, from 0 to 1 (`0.3`)",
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
const DESTINATION_PLACE: ParamSpec = ParamSpec {
    name: "place",
    kind: ParamKind::Name,
    summary: "an authored sign, placement, prop, or zone in the destination room",
};
const DESTINATION_ROOM: ParamSpec = ParamSpec {
    name: "room",
    kind: ParamKind::Name,
    summary: "the authored id of the destination room",
};
const ARRIVAL_FACT: ParamSpec = ParamSpec {
    name: "fact",
    kind: ParamKind::Name,
    summary: "the world flag the arrival sets, or `-` for none",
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
    summary: "`loop` the row, `hold` its last frame, or `scene` to loop only during the cutscene hold",
};

/// The name [`pin_poses`] writes its pins under.
pub const POSE_ROW_WRITER: &str = "actor.pose";
pub const ACTIVITY_ROW_WRITER: &str = "life.activity";

/// A body an `actor.pose` put in a pose: the row, the tick the pose began
/// (its clock), and whether the row loops. Rollback state; the drawn
/// [`PinnedRow`](ambition_sprite_sheet::character::PinnedRow) is derived
/// from it each tick.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Posed {
    pub row: String,
    pub since: u64,
    pub looping: bool,
    pub during_hold: bool,
}

impl Posed {
    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        let named = ae::snapshot::checksum_bytes(self.row.as_bytes());
        ae::navigation::mix(named ^ self.since.rotate_left(17) ^ u64::from(self.looping) ^ (u64::from(self.during_hold) << 1))
    }
}

/// What the directed operations answer: the results their native owners
/// publish ([`Visit`], [`Leaving`], [`Errand`], [`Fighting`]). A cancellation
/// adds `caller_canceled`.
pub mod outcomes {
    use ambition_extension_sdk::action::ActionStage::{Applied, Canceled, Failed};
    use ambition_platformer2d_shared_tangle::action_results::ActionOutcome;

    const NO_ROUTE: ActionOutcome =
        ActionOutcome::ends("no_route", Failed, "no surface or route the body can use leads there");
    const EXECUTION_FAILED: ActionOutcome =
        ActionOutcome::ends("execution_failed", Failed, "the body could not complete the route after its retries");
    const NO_ROOM_TO_ARRIVE: ActionOutcome =
        ActionOutcome::ends("no_room_to_arrive", Failed, "the body does not fit where the zone puts it; it stays, whole");
    const CANNOT_LEAVE_WHOLE: ActionOutcome = ActionOutcome::ends("cannot_leave_whole", Failed,
        "the zone leads to a room nobody holds, and something goes with the body that building the room again would not put back");
    pub const WALK: &[ActionOutcome] = &[
        ActionOutcome::ends("arrived", Applied, "the body stands at the place"),
        NO_ROUTE,
        EXECUTION_FAILED,
        ActionOutcome::ends("walk_replaced", Canceled, "another direction of the body replaced the walk"),
    ];
    pub const LEAVE: &[ActionOutcome] = &[
        ActionOutcome::ends("departed", Applied, "the body went through the zone"),
        NO_ROOM_TO_ARRIVE,
        CANNOT_LEAVE_WHOLE,
        NO_ROUTE,
        EXECUTION_FAILED,
        ActionOutcome::ends("leave_replaced", Canceled, "another direction of the body replaced the departure"),
    ];
    pub const EXIT: &[ActionOutcome] = &[
        ActionOutcome::ends("departed", Applied, "the body went out through the zone, for good"),
        NO_ROUTE,
        EXECUTION_FAILED,
        ActionOutcome::ends("leave_replaced", Canceled, "another direction of the body replaced the departure"),
    ];
    pub const FETCH: &[ActionOutcome] = &[
        ActionOutcome::ends("item_fetched", Applied, "the body holds the item"),
        NO_ROUTE,
        EXECUTION_FAILED,
        ActionOutcome::ends("item_gone", Failed, "another body holds the item, or nothing has it"),
        ActionOutcome::ends("hand_full", Failed, "the body holds something already"),
        CANNOT_LEAVE_WHOLE,
        NO_ROOM_TO_ARRIVE,
        ActionOutcome::ends("errand_replaced", Canceled, "another direction of the body replaced the errand"),
    ];
    pub const FIGHT: &[ActionOutcome] = &[
        ActionOutcome::ends("foe_beaten", Applied, "the foe is at its beaten floor or down"),
        ActionOutcome::ends("fighter_beaten", Failed, "the fighter is at its beaten floor or down"),
        ActionOutcome::ends("foe_gone", Canceled, "the foe is no longer there to fight"),
        ActionOutcome::ends("fighter_gone", Canceled, "the fighter is no longer there"),
        ActionOutcome::ends("fight_replaced", Canceled, "another direction of the body replaced the fight"),
    ];
}

/// The native owner of a body's directed work, asked to cancel `reply`'s
/// ([`DeferredCancel::Owner`]). A walk, a departure not yet across, or an
/// errand ends where the body stands, as if it had arrived there; the body
/// stays the scene's (`actor.release` gives it back), and nothing else was
/// taken for it. A fight
/// cannot be taken back: the provocation is the body's own now, and it fights
/// on. `WorkNotHeld` when no body holds work for `reply`.
pub fn cancel_directed_work(
    world: &mut World,
    reply: &ambition_platformer2d_shared_tangle::action_results::ActionReply,
) -> Result<(), ambition_platformer2d_shared_tangle::action_results::ActionCancellationRefusal> {
    use ambition_platformer2d_shared_tangle::action_results::ActionCancellationRefusal as Refusal;
    enum Work {
        Walk,
        Leave,
        Errand,
        Fight,
    }
    let mut bodies = world.query::<(Entity, Option<&Visit>, Option<&Leaving>, Option<&Errand>, Option<&Fighting>)>();
    let (body, work) = bodies.iter(world).find_map(|(body, visit, leaving, errand, fighting)| {
        let holds = |held: Option<&ambition_platformer2d_shared_tangle::action_results::ActionReply>| held == Some(reply);
        if holds(fighting.and_then(|fighting| fighting.reply.as_ref())) {
            Some((body, Work::Fight))
        } else if holds(leaving.and_then(|leaving| leaving.reply.as_ref())) {
            Some((body, Work::Leave))
        } else if holds(errand.and_then(|errand| errand.reply.as_ref())) {
            Some((body, Work::Errand))
        } else {
            holds(visit.and_then(|visit| visit.reply.as_ref())).then_some((body, Work::Walk))
        }
    }).ok_or(Refusal::WorkNotHeld)?;
    if matches!(work, Work::Fight) {
        return Err(Refusal::OwnerRefused);
    }
    let mut entity = world.entity_mut(body);
    match work {
        Work::Leave => {
            entity.remove::<Leaving>();
        }
        Work::Errand => {
            entity.remove::<Errand>();
        }
        Work::Walk | Work::Fight => {}
    }
    // Held where it stands: sent to the place it is at, with no one to
    // answer. A body with no place would go back to its brain's own pursuits
    // (a companion follows its player), and a visit already ended would not
    // turn the brain from the goal it was walking to.
    if let Some(here) = entity.get::<ae::BodyKinematics>().map(|body| body.pos) {
        entity.insert(Visit::owned(here, VisitOwner::Direction));
    } else {
        entity.remove::<Visit>();
    }
    // Its brain is still on the leg it was walking: its preset again starts
    // it fresh, as a new direction does.
    use ambition_characters::control::brain_binding::{AutonomousSource, BrainBinding};
    let fresh: Option<BrainCommand> = match entity.get::<BrainBinding>().map(|binding| &binding.source) {
        Some(AutonomousSource::CatalogPreset(preset)) => entity.get::<SimId>().map(|id| {
            let at = entity.get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>().map(|room| room.0);
            BrainCommand::use_preset(LiveBodyId::new(id.clone(), at), preset.clone())
        }),
        _ => None,
    };
    if let Some(fresh) = fresh {
        world.write_message(fresh);
    }
    Ok(())
}

/// Publish the `actor` commands and conditions.
pub(crate) fn publish_actor_vocabulary(app: &mut App) {
    items::publish(app);
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "form_up"),
            summary: "walk bodies to separate points from a named place, in simulation identity order",
            params: &[CHARACTER, PLACE, SPACING, BRAIN],
        },
        form_up,
    );
    // A group accepts one order. Each body then crosses on its own tick.
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "group_exit"),
            summary: "send the group out through a zone for good and answer when the order is given",
            params: &[CHARACTER, ZONE, BRAIN],
        },
        |world, args, context| send(world, args, context.room, "group_exit", Some(true), 0.0, None),
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("actor", "approach"),
            summary: "walk toward the nearest target's current position and stop short of it",
            params: &[CHARACTER, TARGET, ParamSpec {
                name: "distance", kind: ParamKind::Number, summary: "horizontal separation in room pixels",
            }, BRAIN],
        },
        approach,
        Deferred { outcomes: outcomes::WALK, cancel: DeferredCancel::Owner(cancel_directed_work) },
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("actor", "walk_to"),
            summary: "send each body of a character in the asking room to a named place, to stay there; \
                asked for a result (one body), it answers when the walk ends",
            params: &[CHARACTER, PLACE, BRAIN],
        },
        walk_to,
        Deferred { outcomes: outcomes::WALK, cancel: DeferredCancel::Owner(cancel_directed_work) },
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "walk_players_to"),
            summary: "walk each player's body in the asking room to a named place while the scene holds it; \
                the walk ends with the scene, wherever the body is",
            params: &[PLACE, ParamSpec { name: "speed", kind: ParamKind::Number, summary: "room pixels per second" }],
        },
        walk_players_to,
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("actor", "leave_through"),
            summary: "send each body of a character in the asking room out through a loading zone; \
                asked for a result (one body), it answers at the crossing",
            params: &[CHARACTER, ZONE, BRAIN],
        },
        leave_through,
        Deferred { outcomes: outcomes::LEAVE, cancel: DeferredCancel::Owner(cancel_directed_work) },
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "travel_to"),
            summary: "send each body of a character in the asking room on a journey to a named place in a room, \
                which can be another room: it walks and crosses rooms with its own movement, goes on while its \
                room is not live, and its arrival writes the fact (`-` for none)",
            params: &[CHARACTER, DESTINATION_ROOM, DESTINATION_PLACE, BRAIN, ARRIVAL_FACT],
        },
        travel_to,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "travel_via"),
            summary: "walk to a ring and wait for a link to the destination room before crossing",
            params: &[CHARACTER, DESTINATION_ROOM, DESTINATION_PLACE, BRAIN, ARRIVAL_FACT, ZONE],
        },
        travel_to,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "stage_offscreen"),
            summary: "move one dormant resident to a named place in an unloaded room after an offscreen event",
            params: &[
                ParamSpec { summary: "the character id of the resident", ..CHARACTER_KIND },
                DESTINATION_ROOM,
                DESTINATION_PLACE,
            ],
        },
        stage_offscreen,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "stand_down"),
            summary: "clear the fight and restore the peaceful character's own policy",
            params: &[CHARACTER],
        },
        stand_down,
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
            id: CommandId::new("actor", "heal"),
            summary: "give each living body of a character in the asking room its full health",
            params: &[CHARACTER],
        },
        heal,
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
            id: CommandId::new("actor", "shove"),
            summary: "throw back every other body near each body of a character in the asking room",
            params: &[CHARACTER, RADIUS],
        },
        shove,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "knock_back"),
            summary: "knock one body away from another without damage",
            params: &[
                ATTACKER,
                ParamSpec { name: "target", kind: ParamKind::Individual, summary: "the body that takes the blow" },
                ParamSpec { name: "speed", kind: ParamKind::Number, summary: "horizontal speed in pixels per second, away from the attacker where the room permits" },
                LAUNCH_VY,
            ],
        },
        knock_back,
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
            id: CommandId::new("actor", "defend_against"),
            summary: "fight the target's faction until ordered to stand down or provoked by another side",
            params: &[CHARACTER, TARGET, ParamSpec {
                name: "threshold", kind: ParamKind::Number,
                summary: "number of hits from outside the opposing faction before retaliation (1 to 255)",
            }],
        },
        |world, args, context| {
            let Some(hits) = args[2].as_number().filter(|n| n.fract() == 0.0 && (1.0..=255.0).contains(n)) else {
                return CommandOutcome::refused("defense needs a strike threshold from 1 to 255");
            };
            direct_fight(world, args, context, FightRole::Ordinary, Some(hits as u8))
        },
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("actor", "fight"),
            summary: "set each body of a character on the nearest body of another character, as a provocation does; \
                asked for a result (one body), it answers when the fight ends",
            params: &[CHARACTER, TARGET],
        },
        fight,
        Deferred { outcomes: outcomes::FIGHT, cancel: DeferredCancel::Owner(cancel_directed_work) },
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("actor", "fight_to_yield"),
            summary: "fight a foe and keep at least one health until the fight ends",
            params: &[CHARACTER, TARGET],
        },
        |world, args, context| direct_fight(world, args, context, FightRole::Survivor, None),
        Deferred { outcomes: outcomes::FIGHT, cancel: DeferredCancel::Owner(cancel_directed_work) },
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("actor", "join_fight"),
            summary: "join the fighters against a foe without changing control or defeat rules",
            params: &[CHARACTER, TARGET],
        },
        |world, args, context| direct_fight(world, args, context, FightRole::Independent, None),
        Deferred { outcomes: outcomes::FIGHT, cancel: DeferredCancel::Owner(cancel_directed_work) },
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("actor", "fight_as_boss"),
            summary: "show the fighter's health and keep it alive for a directed retreat",
            params: &[CHARACTER, TARGET],
        },
        |world, args, context| direct_fight(world, args, context, FightRole::RetreatingBoss, None),
        Deferred { outcomes: outcomes::FIGHT, cancel: DeferredCancel::Owner(cancel_directed_work) },
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "launch"),
            summary: "knock a body clean out: it flies and spins through the room's solids, then leaves the scene in a knockout blast",
            params: &[CHARACTER, LAUNCH_VX, LAUNCH_VY, FLIGHT],
        },
        launch,
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("actor", "exit_through"),
            summary: "send each body of a character in the asking room out of the world through a loading zone, for \
                good: a door plays its passage, and its placement is not built again; asked for a result (one body), \
                it answers when it is gone",
            params: &[CHARACTER, ZONE, BRAIN],
        },
        exit_through,
        Deferred { outcomes: outcomes::EXIT, cancel: DeferredCancel::Owner(cancel_directed_work) },
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "landed_at"),
            summary: "the bound body stands on the ground over the named floor mark",
            params: &[ROOM_ANCHOR, PLACE],
        },
        landed_at,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "in_directed_fight"),
            summary: "a body of the character still has a directed fight",
            params: &[CHARACTER],
        },
        in_directed_fight,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "health_at_most"),
            summary: "a live body of the character has at most this share (0 to 1) of its most health",
            params: &[CHARACTER, SHARE],
        },
        health_at_most,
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
        |world, args, context| talk_to(world, args, context, WorldInTalk::Waits),
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "talk_alongside"),
            summary: "as `actor.talk_to`, and the world goes on around the two who talk (somebody can walk in meanwhile)",
            params: &[CHARACTER, NODE],
        },
        |world, args, context| talk_to(world, args, context, WorldInTalk::GoesOn),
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
            id: CommandId::new("actor", "retire"),
            summary: "remove one bound body at once: a resident who is the same person stands in its place",
            params: &[CHARACTER],
        },
        retire,
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("actor", "fetch"),
            summary: "send a body with an empty hand to pick up an item by its placement id; asked for a result, \
                it answers when the errand ends",
            params: &[CHARACTER, ITEM_PLACEMENT, BRAIN],
        },
        fetch,
        Deferred { outcomes: outcomes::FETCH, cancel: DeferredCancel::Owner(cancel_directed_work) },
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "wounded_by"),
            summary: "a hit of the attacker (a body, or an object it threw) took health from a live body of the character",
            params: &[CHARACTER, ATTACKER],
        },
        wounded_by,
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
            id: ConditionId::new("actor", "listener_in"),
            summary: "a participant controls a body in the specified room",
            params: &[ROOM],
        },
        listener_in,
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
            id: ConditionId::new("actor", "within"),
            summary: "two live roles in one room are within the given distance of each other",
            params: &[
                ROOM_ANCHOR,
                ParamSpec { name: "other", ..ROOM_ANCHOR },
                ParamSpec { name: "radius", kind: ParamKind::Number, summary: "maximum center distance in room pixels" },
            ],
        },
        within,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "near"),
            summary: "the bound body is within the given distance of the named place of its room (a part of a long room)",
            params: &[
                ROOM_ANCHOR,
                PLACE,
                ParamSpec { name: "radius", kind: ParamKind::Number, summary: "maximum center distance in room pixels" },
            ],
        },
        near,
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

pub(super) fn individual(world: &mut World, arg: &AuthoredArg, room: Option<LiveRoomInstance>) -> Result<SimId, String> {
    let who = Who::of(arg).ok_or("expected a character or a bound body")?;
    match cast_of(world, who, room)?.as_slice() {
        [(_, id, _)] => Ok(id.clone()),
        _ => Err(format!("expected one body for {who}")),
    }
}

/// The one body a condition's bound argument names, by the same rules as
/// [`cast_of`]: `room` (the invocation's) tells apart two bodies carrying it.
pub(super) fn bound_body(world: &World, id: &SimId, room: Option<LiveRoomInstance>) -> Result<(Entity, bool), ConditionOutcome> {
    match carrying_in(world, id, room).as_slice() {
        [] => Err(ConditionOutcome::Unanswerable(format!("no body is `{id}`: it retired"))),
        [(body, _, alive)] => Ok((*body, *alive)),
        many => Err(ConditionOutcome::Unanswerable(format!("{} bodies are `{id}`", many.len()))),
    }
}

/// A body that has not fallen. A body with no health is never felled.
fn alive(health: Option<&ambition_characters::actor::BodyHealth>) -> bool {
    health.is_none_or(|health| health.alive())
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
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
    let mut bodies =
        world.try_query::<(&CharacterForm, Option<&ambition_characters::actor::BodyHealth>, Option<&InRoomInstance>)>()?;
    Some(
        bodies
            .iter(world)
            .filter(|(worn, health, _)| worn.0.as_str() == character && !alive(*health))
            .filter(|(_, _, in_room)| {
                ambition_platformer2d_world::rooms::live_room_definition_in(world, in_room.map(|in_room| in_room.0))
                    .is_some_and(|definition| definition.id() == room)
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
    // `Some(for_good)` for a departure.
    departure: Option<bool>,
    spacing: f32,
    reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>,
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
    // One ticket settles once: a walk that asks for a result names one body.
    if reply.is_some() && cast.len() != 1 {
        return CommandOutcome::refused(format!(
            "`actor.{verb}` that asks for a result names one body; {character} names {}", cast.len()));
    }
    let leaving = departure.is_some();
    let mut sent = 0;
    for (index, (body, sim_id, at)) in cast.into_iter().enumerate() {
        let Some(mut point) = place_of(world, body, place, leaving) else {
            continue;
        };
        point.x += spacing * index as f32;
        // A takeover: the body's life stops its plan and leaves this walk
        // alone, even where the life was going to the same place.
        take_over(world, body, &sim_id);
        let mut entity = world.entity_mut(body);
        // A departure answers at its crossing, not where its walk ends.
        let walk_reply = if leaving { None } else { reply.clone() };
        entity.insert(Visit::owned(point, VisitOwner::Direction).answering(walk_reply));
        if leaving {
            let mut leave = Leaving::through(place).answering(reply.clone());
            leave.for_good = departure == Some(true);
            entity.insert(leave);
        }
        world.write_message(BrainCommand::use_preset(LiveBodyId::new(sim_id, at), brain.to_owned()));
        sent += 1;
    }
    if sent == 0 {
        let what = if leaving { "loading zone" } else { "place" };
        return CommandOutcome::refused(format!("the room of {character} has no {what} named `{place}`"));
    }
    if reply.is_some() { CommandOutcome::Queued } else { CommandOutcome::Done }
}

/// [`bind_direction`] for `body`, as a queued command.
pub(crate) fn bind_direction_of(body: Entity) -> impl FnOnce(&mut World) + Send + 'static {
    move |world: &mut World| {
        if let Ok(mut entity) = world.get_entity_mut(body) {
            bind_direction(&mut entity);
        }
    }
}

fn bind_direction(entity: &mut bevy::ecs::world::EntityWorldMut<'_>) {
    use ambition_characters::control::brain_binding::{AuthoredBrainContext, BrainBinding};
    if !entity.contains::<BrainBinding>() {
        let x = entity.get::<ae::BodyKinematics>().map_or(0.0, |body| body.pos.x);
        entity.insert((BrainBinding::from_character_profile(), AuthoredBrainContext::from_placement(x, 0.0)));
    }
    remember_autonomous_source(entity);
}

/// Cancel the caller's tickets of `body`'s errand, walk, departure and
/// fight, in that order, which another direction is about to replace.
fn cancel_replaced(world: &mut World, body: Entity) {
    super::errand::cancel_replaced(world, body);
    let leave = world.get_mut::<Leaving>(body).and_then(|mut leaving| leaving.reply.take());
    if let Some(reply) = leave {
        ambition_platformer2d_shared_tangle::action_results::publish_action_result(world, Some(&reply),
            ambition_extension_sdk::action::ActionStage::Canceled, true, "leave_replaced", "", Vec::new());
    }
    cancel_fight(world, body);
}

/// An independent fighter keeps its journey and the answer it owes for it.
fn cancel_fight(world: &mut World, body: Entity) {
    let reply = world.get_mut::<Fighting>(body).and_then(|mut fighting| fighting.reply.take());
    Fighting::finish(world.entity_mut(body));
    if let Some(reply) = reply {
        ambition_platformer2d_shared_tangle::action_results::publish_action_result(world, Some(&reply),
            ambition_extension_sdk::action::ActionStage::Canceled, true, "fight_replaced", "", Vec::new());
    }
}

/// A direction takes `body` over for new work: the one place a scene's or a
/// script's command replaces what the body was doing. The work it held ends
/// (a reply it owed is answered `*_replaced`, [`cancel_replaced`]), its
/// journey ends with its record (no rebuilt body takes it up again), its
/// life yields (`life::yield_to_direction`), it is bound to direction, and
/// where it goes is kept (`KeepsItsWhereabouts`). The caller then gives it
/// the new work.
fn take_over(world: &mut World, body: Entity, sim_id: &SimId) {
    cancel_replaced(world, body);
    super::journey::end_journey_of(world, sim_id);
    let mut entity = world.entity_mut(body);
    bind_direction(&mut entity);
    entity.remove::<(Errand, Departed, super::journey::Journey, Visit, Leaving)>();
    // Where direction takes the body, the world keeps.
    entity.insert(ambition_platformer2d_shared_tangle::lifecycle::KeepsItsWhereabouts);
    if let Some(mut life) = entity.get_mut::<super::life::Life>() {
        super::life::yield_to_direction(&mut life);
    }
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
    // A body holds one thing: a fetch with a full hand is refused here, where
    // the caller hears why, not at the item, where it would wait for nothing.
    if world.get::<ambition_combat::held_items::HeldItem>(*body).is_some() || world.get::<items::ItemGesture>(*body).is_some() {
        return CommandOutcome::refused(format!("`{id}` cannot fetch: its hand is not empty (`actor.stow` it first)"));
    }
    let (body, id) = (*body, id.clone());
    take_over(world, body, &id);
    let mut entity = world.entity_mut(body);
    entity.remove::<Posed>();
    entity.insert(Errand::fetch(SimId::placement(item)).answering(context.reply.clone()));
    world.write_message(BrainCommand::use_preset(LiveBodyId::new(id, *room), preset.to_owned()));
    if context.reply.is_some() { CommandOutcome::Queued } else { CommandOutcome::Done }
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


fn retire(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    use ambition_characters::control::DrivingParticipant;
    let Some(who @ Who::Body(..)) = Who::of(&args[0]) else {
        return CommandOutcome::refused("actor.retire needs a bound body");
    };
    let cast = match cast_of(world, who, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let body = cast[0].0;
    if world.get::<DrivingParticipant>(body).is_some() {
        return CommandOutcome::refused("actor.retire does not take a player's body");
    }
    cancel_replaced(world, body);
    world.despawn(body);
    CommandOutcome::Done
}

/// Send each body of a character in the asking room on a journey to a place
/// in a room, which can be another room (`body/journey.rs`). The journey goes
/// on when the body is not live, and the arrival writes `fact` (`-` for
/// none).
fn travel_to(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let (Some(character), Some(room_id), Some(place), Some(brain), Some(fact)) =
        (Who::of(&args[0]), args[1].as_name(), args[2].as_name(), args[3].as_name(), args[4].as_name())
    else {
        return CommandOutcome::refused("`actor.travel_to` takes a character, a room, a place, a brain preset and a fact");
    };
    {
        let mut state: SystemState<ambition_platformer2d_world::rooms::LiveRoomSpecs> = SystemState::new(world);
        let Ok(specs) = state.get(world) else {
            return CommandOutcome::refused("no rooms are live");
        };
        let Some(destination) = specs.rooms().definition_by_id(room_id) else {
            return CommandOutcome::refused(format!("no room `{room_id}`"));
        };
        if super::life::place_named(destination.spec(), place, ae::Vec2::ZERO).is_none() {
            return CommandOutcome::refused(format!("room `{room_id}` has no place named `{place}`"));
        }
    }
    let mut journey = super::journey::Journey::to(room_id, place, brain);
    journey.arrival_fact = (fact != "-").then(|| fact.to_owned());
    if let Some(zone) = args.get(5).and_then(AuthoredArg::as_name) {
        if world.get_resource::<ambition_platformer2d_world::rooms::GateNetworkCatalog>().and_then(|c| c.ring(zone)).is_none() {
            return CommandOutcome::refused(format!("no ring at {zone}"));
        }
        journey.via = Some(zone.to_owned());
    }
    let cast = match (cast_of(world, character, context.room), character) {
        (Ok(cast), _) if !cast.is_empty() => cast,
        // A character with no body in the asking room: its canonical
        // occurrence, live in another room, or, when no room of it is live,
        // its row (the journey then starts dormant).
        (here, Who::Character(name)) => {
            let id = match super::journey::canonical_occurrence(world, name) {
                Ok(id) => id,
                Err(why) => {
                    let here = here.err().unwrap_or_else(|| format!("no body of `{name}` is here"));
                    return CommandOutcome::refused(format!("{here}; and {why}"));
                }
            };
            match carrying(world, &id).as_slice() {
                [(body, at, true)] => vec![(*body, id, *at)],
                [] => {
                    return match super::journey::send_unseen_on(world, id, journey) {
                        Ok(()) => CommandOutcome::Done,
                        Err(why) => CommandOutcome::refused(why),
                    };
                }
                [(_, _, false)] => return CommandOutcome::refused(format!("`{name}` has fallen")),
                many => return CommandOutcome::refused(format!("{} bodies are `{name}`", many.len())),
            }
        }
        (Ok(_), _) => return CommandOutcome::refused(format!("no body of {character} is here")),
        (Err(why), _) => return CommandOutcome::refused(why),
    };
    for (body, sim_id, at) in cast {
        direct_journey(world, body, LiveBodyId::new(sim_id, at), journey.clone());
    }
    CommandOutcome::Done
}

fn stage_offscreen(world: &mut World, args: &[AuthoredArg], _: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    use ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences;
    use super::journey::{Whereabouts, canonical_occurrence, end_journey_of, place_feet, whereabouts_of};

    let (Some(character), Some(room), Some(place)) = (args[0].as_name(), args[1].as_name(), args[2].as_name()) else {
        return CommandOutcome::refused("`actor.stage_offscreen` needs a character, a room, and a place");
    };
    let id = match canonical_occurrence(world, character) {
        Ok(id) => id,
        Err(why) => return CommandOutcome::refused(why),
    };
    if !carrying(world, &id).is_empty() {
        return CommandOutcome::refused("the resident is live");
    }
    let at = {
        let mut state: SystemState<(ambition_platformer2d_world::rooms::LiveRoomSpecs, Res<AuthoredOccurrences>)> = SystemState::new(world);
        let Ok((specs, occurrences)) = state.get(world) else {
            return CommandOutcome::refused("there is no active world");
        };
        let rooms = specs.rooms();
        let Whereabouts::At { room: from, .. } = whereabouts_of(&occurrences, rooms, &id) else {
            return CommandOutcome::refused("the resident has no place in the world");
        };
        if specs.live_rooms().any(|(_, definition)| definition.id() == from || definition.id() == room) {
            return CommandOutcome::refused("the source or destination is live");
        }
        let Some(at) = rooms.definition_by_id(room).and_then(|definition| place_feet(definition.spec(), place, ae::Vec2::ZERO)) else {
            return CommandOutcome::refused(format!("room `{room}` has no place named `{place}`"));
        };
        at
    };
    if !world.resource_mut::<AuthoredOccurrences>().admit_crossing(id.clone(), room, at) {
        return CommandOutcome::refused("the resident's whereabouts cannot change");
    }
    end_journey_of(world, &id);
    CommandOutcome::Done
}

pub(crate) fn direct_journey(
    world: &mut World, body: Entity, live: LiveBodyId, journey: super::journey::Journey,
) {
    let brain = journey.brain.clone();
    take_over(world, body, &live.sim_id);
    world.entity_mut(body).insert(journey);
    super::journey::note_journey(world, body);
    world.write_message(BrainCommand::use_preset(live, brain));
}

/// Use a snapshot of the destination. A visit does not chase a moving target.
fn approach(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let (Some(who), Some(target), Some(distance), Some(brain)) =
        (Who::of(&args[0]), Who::of(&args[1]), args[2].as_number(), args[3].as_name())
    else {
        return CommandOutcome::refused("actor.approach needs a walker, target, distance and brain");
    };
    let distance = distance as f32;
    if !distance.is_finite() || distance < 0.0 {
        return CommandOutcome::refused("actor.approach needs a finite nonnegative distance");
    }
    let (body, id, room) = match cast_of(world, who, context.room) {
        Ok(mut cast) if cast.len() == 1 => cast.pop().unwrap(),
        Ok(_) => return CommandOutcome::refused("actor.approach needs one walker"),
        Err(why) => return CommandOutcome::refused(why),
    };
    let others = match cast_of(world, target, room) {
        Ok(targets) => targets,
        Err(why) => return CommandOutcome::refused(why),
    };
    let Some(here) = world.get::<ae::BodyKinematics>(body) else {
        return CommandOutcome::refused("the walker has no position");
    };
    let Some(goal) = others.iter()
        .filter(|(other, _, at)| *other != body && *at == room)
        .filter_map(|(other, ..)| world.get::<ae::BodyKinematics>(*other))
        .min_by(|a, b| here.pos.distance_squared(a.pos).total_cmp(&here.pos.distance_squared(b.pos)))
    else {
        return CommandOutcome::refused("no other target is in the walker's room");
    };
    let dx = here.pos.x - goal.pos.x;
    let point = goal.pos + ae::Vec2::new(dx.clamp(-distance, distance), (goal.size().y - here.size().y) * 0.5);
    take_over(world, body, &id);
    world.entity_mut(body).remove::<Posed>()
        .insert(Visit::owned(point, VisitOwner::Direction).answering(context.reply.clone()));
    world.write_message(BrainCommand::use_preset(LiveBodyId::new(id, room), brain.to_owned()));
    if context.reply.is_some() { CommandOutcome::Queued } else { CommandOutcome::Done }
}

fn walk_to(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    send(world, args, room, "walk_to", None, 0.0, context.reply.clone())
}

/// How far apart players stop who walk to one place.
const PLAYERS_APART_PX: f32 = 44.0;

/// A player's body keeps its own control: the scene's hold blanks it, and the
/// script walks it ([`CommandedMove`](ambition_characters::control::CommandedMove)).
/// The scene that lets go of the body ends the walk
/// (`ambition_cutscene_playback`), so a body that no scene holds is refused.
fn walk_players_to(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    use ambition_characters::control::{CommandedMove, ControlHold, ControlHolds, DrivingParticipant};
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
    let (Some(place), Some(speed)) = (args[0].as_name(), args[1].as_number().map(|speed| speed as f32)) else {
        return CommandOutcome::refused("`actor.walk_players_to` takes a place and a speed");
    };
    if !speed.is_finite() || speed <= 0.0 {
        return CommandOutcome::refused("`actor.walk_players_to` needs a finite speed above zero");
    }
    let mut players: Vec<(SimId, Entity, f32)> = world
        .query_filtered::<(Entity, &SimId, &ae::BodyKinematics, &ControlHolds, Option<&InRoomInstance>), bevy::prelude::With<DrivingParticipant>>()
        .iter(world)
        .filter(|(_, _, _, holds, at)| holds.holds(ControlHold::Cutscene) && context.room.is_none_or(|room| at.is_some_and(|at| at.0 == room)))
        .map(|(body, id, kin, ..)| (id.clone(), body, kin.pos.x))
        .collect();
    players.sort_by(|a, b| a.0.cmp(&b.0));
    if players.is_empty() {
        return CommandOutcome::refused("a scene holds no player's body in this room");
    }
    for (index, (_, body, from_x)) in players.into_iter().enumerate() {
        let Some(mut target) = place_of(world, body, place, false) else {
            return CommandOutcome::refused(format!("the room has no place named `{place}`"));
        };
        target.x += (from_x - target.x).signum() * PLAYERS_APART_PX * index as f32;
        world.entity_mut(body).insert(CommandedMove { target, speed, arrive_tolerance: 6.0 });
    }
    CommandOutcome::Done
}

fn leave_through(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    send(world, args, room, "leave_through", Some(false), 0.0, context.reply.clone())
}

fn exit_through(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    send(world, args, room, "exit_through", Some(true), 0.0, context.reply.clone())
}

fn form_up(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    let Some(spacing) = args[2].as_number().map(|value| value as f32).filter(|value| value.is_finite()) else {
        return CommandOutcome::refused("actor.form_up needs finite spacing in pixels");
    };
    send(world, &[args[0].clone(), args[1].clone(), args[3].clone()], room, "form_up", None, spacing, None)
}

/// A scene can end a fight without changing a bystander's disposition.
fn stand_down(
    world: &mut World,
    args: &[AuthoredArg],
    context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext,
) -> CommandOutcome {
    let Some(who) = Who::of(&args[0]) else {
        return CommandOutcome::refused("actor.stand_down needs a fighter");
    };
    let cast = match cast_of(world, who, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    for (body, id, room) in cast {
        let independent = world.get::<Fighting>(body).is_some_and(|fight| fight.role == FightRole::Independent);
        cancel_fight(world, body);
        if !independent {
            world.write_message(super::ReleaseProvocation::new(LiveBodyId::new(id, room)));
        }
    }
    CommandOutcome::Done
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
        cancel_replaced(world, body);
        super::journey::end_journey_of(world, &sim_id);
        let mut entity = world.entity_mut(body);
        let from = entity.take::<DirectedFrom>();
        entity.remove::<(Visit, Leaving, Posed, Errand, Departed, super::journey::Journey)>();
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

fn heal(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let Some(character) = Who::of(&args[0]) else {
        return CommandOutcome::refused("`actor.heal` takes a character");
    };
    let cast = match cast_of(world, character, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    for (body, _, _) in cast {
        if let Some(mut health) = world.get_mut::<ambition_characters::actor::BodyHealth>(body) {
            let missing = health.max() - health.current();
            health.heal(missing);
        }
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

fn talk_to(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext, around: WorldInTalk) -> CommandOutcome {
    let (Some(talker), Some(node)) = (Who::of(&args[0]), args[1].as_name()) else {
        return CommandOutcome::refused("a talk takes a character and a node");
    };
    let cast = match cast_of(world, talker, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let [(body, ..)] = cast.as_slice() else {
        return CommandOutcome::refused(format!("{} bodies are {talker} in the asking room; name one with a role", cast.len()));
    };
    match super::interact::talk_to(world, *body, node, around) {
        Ok(()) => CommandOutcome::Done,
        Err(why) => CommandOutcome::refused(why),
    }
}

fn pose(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    let (Some(character), Some(row), Some(mode)) = (Who::of(&args[0]), args[1].as_name(), args[2].as_name()) else {
        return CommandOutcome::refused("`actor.pose` takes a character, a row and `loop`, `hold` or `scene`");
    };
    let looping = match mode {
        "loop" | "scene" => true,
        "hold" => false,
        other => return CommandOutcome::refused(format!("`actor.pose` needs `loop`, `hold` or `scene`, not `{other}`")),
    };
    let cast = match cast_of(world, character, room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let since = world.get_resource::<ambition_time::SimTick>().map_or(0, |tick| tick.get());
    for (body, _, _) in cast {
        let mut entity = world.entity_mut(body);
        let pose = Posed { row: row.to_owned(), since, looping, during_hold: mode == "scene" };
        if pose.during_hold {
            // The scene owns control. Do not change the actor's controller.
            entity.insert(pose);
            continue;
        }
        remember_autonomous_source(&mut entity);
        // A takeover, as a walk is: the life stops its plan, and its own walk
        // ends so the body stands in the pose (TR3).
        if let Some(mut life) = entity.get_mut::<super::life::Life>() {
            super::life::yield_to_direction(&mut life);
        }
        // A journey's leg stops too; the journey waits for the pose to end
        // and gives the body its leg again (`journey::drive_journeys`).
        if entity.get::<Visit>().is_some_and(|visit| matches!(visit.owner, VisitOwner::Life { .. } | VisitOwner::Journey)) {
            entity.remove::<(Visit, Leaving)>();
        }
        entity.insert(pose);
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
    apply_shove(world, character, room, Shove::Radial(radius))
}

enum Shove {
    Radial(f32),
    Directed { target: Entity, speed: f32, vy: f32 },
}

fn knock_back(world: &mut World, args: &[AuthoredArg], context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext) -> CommandOutcome {
    let (Some(source), Some(target)) = (Who::of(&args[0]), Who::of(&args[1])) else {
        return CommandOutcome::refused("actor.knock_back needs an attacker and a target");
    };
    let velocity = |arg: &AuthoredArg| arg.as_number().map(|n| n as f32).filter(|n| n.is_finite());
    let (Some(speed), Some(vy)) = (velocity(&args[2]).filter(|n| *n >= 0.0), velocity(&args[3])) else {
        return CommandOutcome::refused("actor.knock_back needs a nonnegative speed and a finite vertical velocity");
    };
    let target = match cast_of(world, target, context.room) {
        Ok(cast) if cast.len() == 1 => cast[0].0,
        Ok(_) => return CommandOutcome::refused("actor.knock_back needs one target"),
        Err(why) => return CommandOutcome::refused(why),
    };
    apply_shove(world, source, context.room, Shove::Directed { target, speed, vy })
}

/// Reserve space for the full stun at the initial speed. Drag can shorten the slide.
/// A directed blow must leave the target in the scene, even if the approach timed out.
fn directed_speed(spec: &ambition_platformer2d_world::rooms::RoomSpec, body: &ae::BodyKinematics, vx: f32) -> f32 {
    use ae::AabbExt;
    let bounds = body.aabb();
    let mut left = bounds.min.x;
    let mut right = spec.world.size.x - bounds.max.x;
    for zone in spec.loading_zones.iter().filter(|zone| zone.is_ready(false)) {
        let opening = zone.aabb;
        if opening.min.y >= bounds.max.y || opening.max.y <= bounds.min.y {
            continue;
        }
        if opening.center().x > body.pos.x {
            right = right.min(opening.min.x - bounds.max.x);
        } else {
            left = left.min(bounds.min.x - opening.max.x);
        }
    }
    let (ahead, behind) = if vx > 0.0 { (right, left) } else { (left, right) };
    if ahead > vx.abs() * SHOVE_STUN_S {
        vx
    } else {
        let sign = if behind > ahead { -vx.signum() } else { vx.signum() };
        sign * vx.abs().min((ahead.max(behind) - 1.0).max(0.0) / SHOVE_STUN_S)
    }
}

fn apply_shove(world: &mut World, character: Who<'_>, room: Option<LiveRoomInstance>, shove: Shove) -> CommandOutcome {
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
            ambition_platformer2d_world::rooms::LiveRoomSpecs,
            Query<(
                Entity,
                &ae::BodyKinematics,
                &mut ae::body_clusters::BodyFlightState,
                Option<&ambition_characters::actor::BodyHealth>,
                Option<&mut ambition_characters::actor::BodyCombat>,
            )>,
        )> = SystemState::new(world);
        let Ok((rooms, specs, mut bodies)) = state.get_mut(world) else {
            return CommandOutcome::refused("the room cannot apply a shove");
        };
        let mut struck = false;
        for (body, kinematics, mut flight, health, combat) in &mut bodies {
            if body == shover || rooms.of(body) != at || !alive(health) {
                continue;
            }
            let apart = kinematics.pos - center;
            let (speed, vy) = match shove {
                Shove::Radial(radius) => {
                    let distance = apart.length();
                    if distance > radius {
                        continue;
                    }
                    (SHOVE_SPEED * (1.0 - 0.4 * distance / radius), -SHOVE_LIFT)
                }
                Shove::Directed { target, speed, vy } if body == target => (speed, vy),
                Shove::Directed { .. } => continue,
            };
            let away = if apart.x.abs() > 0.5 { apart.x.signum() } else { facing.signum() };
            let mut vx = away * speed;
            if matches!(shove, Shove::Directed { .. }) {
                if let Some(spec) = specs.spec_of(body) {
                    vx = directed_speed(spec, kinematics, vx);
                }
            }
            struck = true;
            flight.stage_launch(ae::Vec2::new(vx, vy), false, Default::default());
            if let Some(mut combat) = combat {
                combat.hitstun_timer = combat.hitstun_timer.max(SHOVE_STUN_S);
            }
        }
        if !struck && matches!(shove, Shove::Directed { .. }) {
            return CommandOutcome::refused("the target cannot take a blow in this room");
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
    direct_fight(world, args, context, FightRole::Ordinary, None)
}

fn direct_fight(
    world: &mut World,
    args: &[AuthoredArg],
    context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext,
    role: FightRole,
    defend: Option<u8>,
) -> CommandOutcome {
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
    // One ticket settles once: a fight that asks for a result names one body.
    if context.reply.is_some() && cast.len() != 1 {
        return CommandOutcome::refused(format!(
            "`actor.fight` that asks for a result names one body; {character} names {}", cast.len()));
    }
    let mut set_on = Vec::new();
    let mut state: SystemState<(
        Commands,
        ambition_characters::prepared::SessionCast,
        Query<&ambition_characters::actor::ActorFaction>,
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
        let Ok((mut commands, prepared, factions, mut bodies)) = state.get_mut(world) else {
            return CommandOutcome::refused("`actor.fight` found no bodies to set on");
        };
        for (body, _, at) in &cast {
            if role == FightRole::Independent {
                if let Some((foe, ..)) = foes.iter().find(|(foe, room, _)| room == at && foe != body) {
                    set_on.push((*body, *foe));
                    set += 1;
                }
                continue;
            }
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
            if let Some(threshold) = defend {
                let Ok(&side) = factions.get(foe) else { continue };
                if factions.get(*body).ok() == Some(&side) {
                    continue;
                }
                *aggression = ActorAggression::retaliates_when_hit(threshold);
                aggression.grudge = Some(Grudge::Faction(side));
            } else {
                aggression.mode = AggressionMode::Hostile;
                aggression.grudge = Some(Grudge::Body(foe));
            }
            aggression.target = Some(foe);
            set_on.push((*body, foe));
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
    for (body, foe) in set_on {
        if role == FightRole::Independent {
            cancel_fight(world, body);
        } else {
            cancel_replaced(world, body);
        }
        if role != FightRole::Ordinary || context.reply.is_some() {
            let Some(foe) = world.get::<SimId>(foe).cloned() else {
                return CommandOutcome::refused("the foe has no identity to follow the fight by");
            };
            let fight = Fighting { foe, role, reply: context.reply.clone() };
            let mut entity = world.entity_mut(body);
            if role != FightRole::Ordinary && !entity.contains::<MatchTeam>() {
                entity.insert(fight.side());
            }
            entity.insert(fight);
        }
    }
    if context.reply.is_some() { CommandOutcome::Queued } else { CommandOutcome::Done }
}

/// A falling body can cross the horizontal mark before its feet reach the floor.
fn landed_at(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(Who::Body(id, room)), Some(mark)) = (Who::of(&args[0]), args[1].as_name()) else {
        return ConditionOutcome::Unanswerable("actor.landed_at needs a bound body and a floor mark".into());
    };
    let (body, alive) = match bound_body(world, id, room) {
        Ok(body) => body,
        Err(refusal) => return refusal,
    };
    let Some(kin) = world.get::<ae::BodyKinematics>(body) else {
        return ConditionOutcome::Unanswerable(format!("{id} has no position"));
    };
    let Some(at) = ambition_platformer2d_world::rooms::live_room_definition_in(world, room)
        .and_then(|definition| super::life::place_named(definition.spec(), mark, kin.pos))
    else {
        return ConditionOutcome::Unanswerable(format!("no floor mark {mark} in the room of {id}"));
    };
    let bounds = kin.aabb();
    let landed = alive && world.get::<ae::BodyGroundState>(body).is_some_and(|ground| ground.on_ground)
        && (bounds.min.x..=bounds.max.x).contains(&at.x)
        && (bounds.max.y - at.y).abs() <= 2.0;
    ConditionOutcome::from_bool(landed, || WhyNot::new("actor.landed_at", id.to_string(), format!("not standing at {mark}")))
}

fn near(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(Who::Body(id, room)), Some(place), Some(radius)) = (Who::of(&args[0]), args[1].as_name(), args[2].as_number()) else {
        return ConditionOutcome::Unanswerable("actor.near needs a bound body, a place and a radius".into());
    };
    let (body, alive) = match bound_body(world, id, room) {
        Ok(body) => body,
        Err(refusal) => return refusal,
    };
    let Some(kin) = world.get::<ae::BodyKinematics>(body) else {
        return ConditionOutcome::Unanswerable(format!("{id} has no position"));
    };
    let Some(at) = ambition_platformer2d_world::rooms::live_room_definition_in(world, room)
        .and_then(|definition| super::life::place_named(definition.spec(), place, kin.pos))
    else {
        return ConditionOutcome::Unanswerable(format!("no place {place} in the room of {id}"));
    };
    let is_near = alive && f64::from(kin.pos.distance(at)) <= radius;
    ConditionOutcome::from_bool(is_near, || WhyNot::new("actor.near", id.to_string(), format!("not near {place}")))
}

fn in_directed_fight(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let fighting = match Who::of(&args[0]) {
        Some(Who::Body(id, room)) => match bound_body(world, id, room) {
            Ok((body, alive)) => alive && world.get::<Fighting>(body).is_some(),
            Err(refusal) => return refusal,
        },
        Some(Who::Character(character)) => world
            .try_query::<(&CharacterForm, &Fighting)>()
            .is_some_and(|mut bodies| bodies.iter(world).any(|(form, _)| form.id() == character)),
        None => return ConditionOutcome::Unanswerable("actor.in_directed_fight needs a character".into()),
    };
    ConditionOutcome::from_bool(fighting, || {
        WhyNot::new("actor.in_directed_fight", format!("{:?}", args[0]), "no directed fight")
    })
}

fn health_at_most(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(share) = args[1].as_number().filter(|share| share.is_finite() && (0.0..=1.0).contains(share)) else {
        return ConditionOutcome::Unanswerable("`actor.health_at_most` takes a share from 0 to 1".into());
    };
    let low = |health: &ambition_characters::actor::BodyHealth| {
        health.alive() && f64::from(health.health.current) <= f64::from(health.health.max) * share
    };
    let held = match Who::of(&args[0]) {
        Some(Who::Body(id, room)) => match bound_body(world, id, room) {
            Ok((body, _)) => world.get::<ambition_characters::actor::BodyHealth>(body).is_some_and(low),
            Err(refusal) => return refusal,
        },
        Some(Who::Character(character)) => world
            .try_query::<(&CharacterForm, &ambition_characters::actor::BodyHealth)>()
            .is_some_and(|mut bodies| bodies.iter(world).any(|(worn, health)| worn.0.as_str() == character && low(health))),
        None => return ConditionOutcome::Unanswerable("`actor.health_at_most` takes a character".into()),
    };
    ConditionOutcome::from_bool(held, || WhyNot::new("actor.health_at_most", format!("{:?}", args[0]), "no live body is that low"))
}

fn wounded_by(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    use ambition_damage::wounds::WoundedBy;
    let attacker = match Who::of(&args[1]) {
        Some(Who::Body(id, _)) => id,
        _ => return ConditionOutcome::Unanswerable("`actor.wounded_by` takes an attacker by its identity (`@role`)".into()),
    };
    let wounded = match Who::of(&args[0]) {
        Some(Who::Body(id, room)) => match bound_body(world, id, room) {
            Ok((body, _)) => world.get::<WoundedBy>(body).is_some_and(|wounds| wounds.by(attacker)),
            Err(refusal) => return refusal,
        },
        Some(Who::Character(character)) => world
            .try_query::<(&CharacterForm, &WoundedBy)>()
            .is_some_and(|mut bodies| bodies.iter(world).any(|(worn, wounds)| worn.0.as_str() == character && wounds.by(attacker))),
        None => return ConditionOutcome::Unanswerable("`actor.wounded_by` takes a character".into()),
    };
    ConditionOutcome::from_bool(wounded, || WhyNot::new("actor.wounded_by", format!("{:?}", args[0]), format!("no hit of `{attacker}` took its health")))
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
                    health.alive() && caps.beaten_at().is_some_and(|floor| health.health.current <= floor)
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
            && health.alive()
            && caps.beaten_at().is_some_and(|floor| health.health.current <= floor)
    });
    if beaten {
        ConditionOutcome::Satisfied
    } else {
        ConditionOutcome::NotSatisfied(WhyNot::new("actor.beaten", character, "no body of it is beaten".to_owned()))
    }
}

/// Draw scene poses and timed activities on their own clocks. A scene pose
/// has priority over an activity. Both can replace the rest row. Other
/// writers keep their pins.
pub fn pin_poses(
    tick: bevy::prelude::Res<ambition_time::SimTick>,
    book: Option<bevy::prelude::Res<super::life::LifeBook>>,
    ledger: Option<bevy::prelude::Res<super::life::LifeLedger>>,
    clock: Option<bevy::prelude::Res<ambition_time::DayClock>>,
    cycle: Option<bevy::prelude::Res<ambition_time::DayCycle>>,
    landmarks: Option<ambition_combat::body_landmarks::BodyLandmarks>,
    mut bodies: Query<
        (
            Entity,
            Option<&Posed>,
            Option<(&super::seating::FurnitureUse, &CharacterForm, &ae::BodyKinematics)>,
            Option<(
                &super::life::Life, &CharacterForm, &SimId, &ae::BodyGroundState, &ae::BodyKinematics,
                &ambition_characters::actor::BodyHealth,
                Option<&ambition_characters::actor::BodyCombat>,
                Option<&ambition_combat::components::ActorDisposition>,
                Option<&super::journey::Journey>,
                Option<&super::performance::PlayingItem>,
            )>,
            Option<&mut ambition_sprite_sheet::character::PinnedRow>,
        ),
        bevy::prelude::Or<(
            bevy::prelude::With<Posed>,
            bevy::prelude::With<super::life::Life>,
            bevy::prelude::With<super::seating::FurnitureUse>,
            bevy::prelude::With<ambition_sprite_sheet::character::PinnedRow>,
        )>,
    >,
    mut commands: Commands,
) {
    use ambition_sprite_sheet::character::PinnedRow;
    const TICK_S: f32 = 1.0 / 60.0;
    for (body, posed, chair, life, pinned) in &mut bodies {
        let pose = posed.map(|posed| {
            (POSE_ROW_WRITER, posed.row.as_str(), tick.get().saturating_sub(posed.since) as f32 * TICK_S, posed.looping, ae::Vec2::ZERO)
        }).or_else(|| {
            let (chair, character, kin) = chair?;
            let row = chair.posture.idle(book.as_deref()?, character.id())?;
            let landmarks = landmarks.as_ref()?;
            let slide = chair.slide(landmarks, body, kin);
            if let Some((gesture, elapsed)) = chair.gesture() {
                if let Some(contact) = chair.posture.contact(landmarks, body, gesture) {
                    let offset = chair.align(landmarks.place_rig_point(body, contact, kin).ok()?, slide);
                    return Some((ACTIVITY_ROW_WRITER, gesture, elapsed, false, offset));
                }
            }
            let row = chair.performance_row.as_deref().filter(|_| chair.settled_for().is_some()).unwrap_or(row);
            let contact = chair.posture.contact(landmarks, body, row)?;
            let offset = chair.align(landmarks.place_rig_point(body, contact, kin).ok()?, slide);
            let (row, elapsed, looping) = chair.pose(row);
            Some((ACTIVITY_ROW_WRITER, row, elapsed, looping, offset))
        }).or_else(|| {
            let (life, character, id, ground, motion, health, combat, disposition, journey, playing) = life?;
            if !ground.on_ground || motion.vel.length_squared() > 1.0 || !health.alive()
                || combat.is_some_and(|combat| combat.is_knocked())
                || disposition.is_some_and(|disposition| disposition.is_hostile())
            {
                return None;
            }
            let (book, clock, cycle) = (book.as_deref()?, clock.as_deref()?, cycle.as_deref()?);
            if let Some((playing, started)) = playing.filter(|playing| life.uses_slot(super::life::PLAY, &playing.slot))
                .and_then(|playing| Some((playing, playing.started?)))
            {
                let elapsed = (super::life::day_seconds(clock, cycle) - started).max(0.0) as f32;
                return Some((ACTIVITY_ROW_WRITER, playing.row.as_str(), elapsed, true, ae::Vec2::ZERO));
            }
            let traveling = journey.is_some_and(|journey| journey.outcome == super::journey::JourneyOutcome::Pending);
            let party_pose = ledger.as_ref().filter(|_| !traveling).and_then(|ledger| {
                ledger.expeditions.activity_pose(book, id, character.id(), clock, cycle)
                    .map(|(row, elapsed)| (row, elapsed, true))
            });
            let (row, elapsed, looping) = party_pose.or_else(|| book.activity_pose(character.id(), life, clock, cycle))?;
            Some((ACTIVITY_ROW_WRITER, row, elapsed, looping, ae::Vec2::ZERO))
        });
        let owns = |pin: &PinnedRow| pin.written_by(POSE_ROW_WRITER) || pin.written_by(ACTIVITY_ROW_WRITER);
        match (pose, pinned) {
            (Some((writer, row, elapsed, looping, offset)), None) => {
                let mut pin = PinnedRow::default();
                pin.pin_as(writer, &[row], elapsed, looping);
                pin.world_offset = offset;
                commands.entity(body).try_insert(pin);
            }
            (Some((writer, row, elapsed, looping, offset)), Some(mut pinned))
                if owns(&pinned)
                    || pinned.written_by(ambition_sprite_sheet::character::rest_row::REST_ROW_WRITER)
                    || pinned.written_by(ambition_sprite_sheet::character::rest_row::HELD_ROW_WRITER)
                    || !pinned.is_pinned() =>
            {
                pinned.pin_as(writer, &[row], elapsed, looping);
                pinned.world_offset = offset;
            }
            (None, Some(mut pinned)) if owns(&pinned) => pinned.clear(),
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
/// no scene sent: a life's own walk answers no scene, and a journey's leg is
/// the journey's (a failed leg is its setback, not the scene's failure).
fn directed_outcome(visit: Option<&Visit>) -> Option<VisitOutcome> {
    visit.filter(|visit| !matches!(visit.owner, VisitOwner::Life { .. } | VisitOwner::Journey)).map(|visit| visit.outcome)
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
    passages: ambition_platformer2d_world::governing_rules::RulesOf<ZonePassageRules>,
    mut commands: Commands,
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    mut road: super::crossing::CrossingRoad<bevy::prelude::Without<Leaving>>,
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
    // What a player's crossing of the same zone reads (XR2): a shut gate
    // portal lets nobody through, and a dialed ring leads where it is dialed.
    routing: ambition_platformer2d_world::rooms::JourneyRouting,
    journeys: Query<&super::journey::Journey>,
) {
    use super::crossing::{Crossed, Crosser, CrossingDestination, CrossingInto, CrossingRefusal};
    use ae::AabbExt;
    let Some(specs) = specs else {
        return;
    };
    use ambition_extension_sdk::action::ActionStage;
    for (body, mut leaving, visit, sim_id, config, origin, mut cluster, mut model, decided) in &mut bodies {
        if visit.paused || leaving.refused.is_some() {
            continue;
        }
        // The walk to the zone ended short of it: the departure will not come.
        match visit.outcome {
            VisitOutcome::NoRoute => leaving.answer(&mut commands, ActionStage::Failed, "no_route"),
            VisitOutcome::ExecutionFailed => leaving.answer(&mut commands, ActionStage::Failed, "execution_failed"),
            VisitOutcome::Pending | VisitOutcome::Arrived => {}
        }
        // Out of the world for good: the session carries it out.
        if leaving.for_good {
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
            leaving.passage = DeparturePassage::Approach;
            super::crossing::forget_departure(&mut commands, body, decided);
            continue;
        }
        // A shut portal or a locked door: the body waits in its zone until
        // it opens.
        if !routing.admission.lets_through(&leaving.zone) || journeys.get(body).is_ok_and(|journey|
            journey.via.as_ref() == Some(&leaving.zone) && !routing.link_matches(&leaving.zone, &journey.room))
        {
            leaving.passage = DeparturePassage::Approach;
            super::crossing::forget_departure(&mut commands, body, decided);
            continue;
        }
        if zone.activation == ambition_platformer2d_world::rooms::LoadingZoneActivation::Door
            && passages.of(body).is_some()
            && leaving.passage != DeparturePassage::Through
        {
            leaving.passage = DeparturePassage::Entering;
            continue;
        }
        // The selected ring route first, as the player's crossing reads it;
        // only a zone with no route and no edge leaves the scene.
        let routed = routing.crossing(rooms, from, &leaving.zone);
        let live_into: Vec<LiveRoomInstance> = routed.as_ref().map_or_else(Vec::new, |transition| {
            specs
                .live_rooms()
                .filter(|(_, definition)| **definition == transition.target)
                .map(|(live, _)| live)
                .collect()
        });
        let destination = match (&routed, live_into.as_slice()) {
            (None, _) => CrossingDestination::Leaves,
            (Some(_), [into]) => CrossingDestination::Live(*into),
            (Some(transition), []) => CrossingDestination::Dormant(transition.target.id().to_string()),
            (Some(_), [_, _, ..]) => CrossingDestination::Undetermined,
        };
        if !road.due(&mut commands, body, decided, &leaving.zone, &destination) {
            continue;
        }
        let into_id = routed.as_ref().map(|transition| transition.target.id().to_string()).unwrap_or_default();
        let authored = routed.as_ref().map(|transition| &transition.target.spec().world);
        let into = match (&routed, live_into.as_slice()) {
            (None, _) => CrossingInto::Leaves,
            (Some(_), [into]) => CrossingInto::Live { into: *into, id: &into_id, authored },
            (Some(_), []) => CrossingInto::Dormant { id: &into_id, authored },
            // Several live instances of the destination: no one of them is
            // the destination, and this is not a dormant room. The body waits
            // in the zone, whole, until one instance remains.
            (Some(_), [_, _, ..]) => continue,
        };
        let nominal = routed.as_ref().map_or(ae::Vec2::ZERO, |transition| transition.arrival);
        let durable = ambition_platformer2d_construction::whereabouts::keeps_durable_whereabouts(&specs, config, origin);
        let crosser = Crosser { body, from: body_room, sim_id, origin, durable, cluster: &mut cluster, model: &mut model };
        match road.cross(&mut commands, crosser, into, nominal) {
            Ok(Crossed::Moved(moving)) => {
                leaving.answer(&mut commands, ActionStage::Applied, "departed");
                for member in &moving {
                    commands.entity(*member).remove::<(Leaving, Visit)>();
                }
                commands.entity(body).insert(Departed { zone: leaving.zone.clone(), from: body_room });
            }
            // Into a dormant room, or out of the world: it has gone.
            Ok(Crossed::Left) => leaving.answer(&mut commands, ActionStage::Applied, "departed"),
            Err(refusal) => {
                let (refused, code) = match refusal {
                    CrossingRefusal::NoRoomToArrive => (LeaveRefusal::NoRoomToArrive, "no_room_to_arrive"),
                    CrossingRefusal::CannotLeaveWhole => (LeaveRefusal::CannotLeaveWhole, "cannot_leave_whole"),
                };
                leaving.refused = Some(refused);
                leaving.answer(&mut commands, ActionStage::Failed, code);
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

fn listener_in(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    use ambition_characters::control::DrivingParticipant;
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
    let Some(room) = args[0].as_name() else {
        return ConditionOutcome::Unanswerable("`actor.listener_in` needs a room".into());
    };
    let Some(mut listeners) = world.try_query::<(&DrivingParticipant, &InRoomInstance)>() else {
        return ConditionOutcome::Unanswerable("No listener information is available".into());
    };
    if listeners.iter(world).any(|(_, at)| {
        ambition_platformer2d_world::rooms::live_room_definition_in(world, Some(at.0))
            .is_some_and(|definition| definition.id() == room)
    }) {
        ConditionOutcome::Satisfied
    } else {
        ConditionOutcome::NotSatisfied(WhyNot::new("actor.listener_in", room, "No participant is in the room"))
    }
}

fn count_is(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(character), Some(count)) = (args[0].as_name(), args[1].as_number()) else {
        return ConditionOutcome::Unanswerable("`actor.count_is` takes a character and a count".into());
    };
    check_live_count(world, character, count, None)
}

fn within(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let [AuthoredArg::Occupant(a, room), AuthoredArg::Occupant(b, other), AuthoredArg::Number(radius)] = args else {
        return ConditionOutcome::Unanswerable("actor.within needs two bound roles and a radius".into());
    };
    let outside = || ConditionOutcome::NotSatisfied(WhyNot::new("actor.within", a.as_str(), "outside reach"));
    if room != other {
        return outside();
    }
    let position = |id: &SimId| {
        let (body, alive) = bound_body(world, id, Some(*room))?;
        Ok(alive.then(|| world.get::<ae::BodyKinematics>(body).map(|k| k.pos)).flatten())
    };
    match (position(a), position(b)) {
        (Err(why), _) | (_, Err(why)) => why,
        (Ok(Some(x)), Ok(Some(y))) if f64::from(x.distance(y)) <= *radius => ConditionOutcome::Satisfied,
        _ => outside(),
    }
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
