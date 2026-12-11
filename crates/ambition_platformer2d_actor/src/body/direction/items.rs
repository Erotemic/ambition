//! Item operations a scene directs: give a body goods, draw one into its hand,
//! put it away, hand it over, throw it.
//!
//! Each command is a consumer of the item owners' own operations. The
//! accounting event of each is explicit:
//!
//! - `actor.give <who> <item> <count>`: a GRANT. The body's own goods
//!   ([`BodyInventory`]) receive `count` of the item. No participant's bag
//!   pays for it.
//! - `actor.draw <who> <item>`: a CONVERSION. One of the body's own goods
//!   becomes a physical object in its hand. The quantity is spent when the
//!   command is accepted, and the object is made in the body's custody at the
//!   draw's grip beat ([`ItemGestureTiming`]): no place in the room is looked
//!   for, because the object never lies in the room.
//! - `actor.stow <who>`: the reverse conversion. The object in the hand goes
//!   back into the body's own goods, or the command is refused and nothing
//!   changes.
//! - `actor.hand_over <who> <recipient>`: a CUSTODY TRANSFER of the object in
//!   one hand into another empty hand. Nothing is made or spent.
//! - `actor.throw <who> <target>` and `actor.throw_at <who> <place>`: a
//!   RELEASE at the throw's release beat, on an arc that lands at the target.
//!   What the hand holds decides what the release is
//!   ([`HeldSource`](ambition_combat::held_items::HeldSource)): an object is
//!   let go; a bag's quantity is spent and becomes an object; the body's own
//!   equipment becomes an object.
//!
//! And the questions a scene waits on:
//!
//! - `actor.holds <who> <item>`: the body's hand holds an item of that
//!   definition (a catalog id, `bomb`, or a held-item id).
//! - `actor.holds_item <who> <occurrence>`: the body holds that exact object
//!   (`@role` bound to it, or an authored placement id).
//! - `actor.carries <who> <item> <count>`: the body's own goods hold at least
//!   `count` of the item.
//!
//! A draw and a throw take time: the body reaches, then the hand changes. The
//! row the body is drawn with and the custody change share one clock, the
//! gesture's ([`ItemGesture`]). A command on a body that is still in a
//! gesture is refused.
//!
//! ⭐ A CALLER THAT ASKED FOR A RESULT GETS THE BEAT'S, NOT THE COMMAND'S. A
//! draw or throw sent with an action reply (a script's `story_command`) names
//! one body, is `Queued`, and its ticket settles at the beat: `applied`
//! (`item_drawn`, `item_thrown`, naming the object) when the hand changed,
//! `failed` with the reason when the beat made nothing. A cancellation before
//! the beat is settled by the gesture's owner before it answers
//! ([`cancel_item_gesture`]): the gesture ends, a draw's quantity is back in
//! the goods, and a throw's object is still in the hand, so the very next
//! command can use them. After the beat the ticket has its answer. A body
//! that leaves the world mid-gesture takes its gesture with it, and a
//! cancellation of its ticket is refused (`cancel_work_not_held`).

use ambition_combat::held_items::{HeldItem, HeldSource};
use ambition_held_items::{GroundItem, ItemCustody};
use ambition_items::BodyInventory;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId,
    ConditionOutcome, ParamKind, ParamSpec, PublishCommand, PublishCondition, WhyNot,
};
use ambition_extension_sdk::action::ActionStage;
use ambition_platformer2d_shared_tangle::action_results::{action_is_pending, object_action_subject,
    publish_action_result, ActionReply};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::ecs::system::SystemState;
use bevy::prelude::{App, Commands, Component, Entity, Query, World};

use super::{cast_of, place_of, remember_autonomous_source, Who, CHARACTER};

/// The beats of a draw and a throw, in seconds from the gesture's start.
///
/// ⭐ ONE CLOCK. The row the body is drawn with plays from the gesture's start,
/// and the custody change happens at the beat. The renderer's motion recipe
/// for each row puts its grip and its release at the same fraction of the
/// row (the goblins' `_goblin_moves.ITEM_DRAW_GRIP_AT`, and the forward key of
/// `item_throw`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemGestureTiming {
    /// How long the gesture holds the body's picture.
    pub seconds: f32,
    /// When the hand changes.
    pub beat: f32,
}

/// A draw: the hand goes to the pouch, closes on the item, and brings it out.
/// The goblins' `item_draw` row is 8 frames of 60 ms.
pub const DRAW: ItemGestureTiming = ItemGestureTiming { seconds: 0.48, beat: 0.26 };
/// A throw: the windup, the release, the follow-through. The goblins'
/// `item_throw` row is 6 frames of 60 ms, and its arm is forward at half way.
pub const THROW: ItemGestureTiming = ItemGestureTiming { seconds: 0.36, beat: 0.19 };

/// The rows a draw is drawn with, first found first. A sheet with none draws
/// the body as if nothing were pinned.
pub const DRAW_ROWS: &[&str] = &["item_draw", "interact"];
/// The rows a throw is drawn with.
pub const THROW_ROWS: &[&str] = &["item_throw", "throw_forward"];

/// The name the gesture's row pins are written under.
pub const ITEM_GESTURE_ROW_WRITER: &str = "actor.item_gesture";

/// A draw or a throw a scene started on a body, on its own clock. Rollback
/// state: a rewind across the beat takes the custody change back with it.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct ItemGesture {
    pub act: ItemAct,
    /// The tick the gesture began.
    pub since: u64,
    /// The beat has happened.
    pub done: bool,
    /// The caller's action ticket, settled at the beat; `None` for a scene's
    /// command, which waits on the world (`actor.holds`).
    pub reply: Option<ActionReply>,
}

/// What a gesture does at its beat.
#[derive(Clone, Debug, PartialEq)]
pub enum ItemAct {
    /// One of the body's own goods, already spent from them, becomes an
    /// object in its hand.
    Draw { item: ambition_items::Item },
    /// The hand lets go of what it holds toward the aim.
    Throw { aim: Aim },
}

/// Where a throw lands.
#[derive(Clone, Debug, PartialEq)]
pub enum Aim {
    /// A point in the body's room.
    Point(ae::Vec2),
    /// A body, wherever it stands at the release.
    Body(SimId),
}

impl ItemGesture {
    fn timing(&self) -> ItemGestureTiming {
        match self.act {
            ItemAct::Draw { .. } => DRAW,
            ItemAct::Throw { .. } => THROW,
        }
    }

    fn rows(&self) -> &'static [&'static str] {
        match self.act {
            ItemAct::Draw { .. } => DRAW_ROWS,
            ItemAct::Throw { .. } => THROW_ROWS,
        }
    }

    /// A draw past its grip: the hand holds the item, and a throw may take
    /// over its follow-through.
    pub fn yields_to_a_throw(&self) -> bool {
        self.done && matches!(self.act, ItemAct::Draw { .. })
    }

    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        let act = match &self.act {
            ItemAct::Draw { item } => 1 ^ (item.index() as u64).rotate_left(8),
            ItemAct::Throw { aim: Aim::Point(at) } => 2 ^ u64::from(at.x.to_bits()).rotate_left(8) ^ u64::from(at.y.to_bits()).rotate_left(40),
            ItemAct::Throw { aim: Aim::Body(id) } => 3 ^ ae::snapshot::checksum_bytes(id.as_str().as_bytes()),
        };
        ae::navigation::mix(act ^ self.since.rotate_left(17) ^ u64::from(self.done))
    }
}

const SIM_TICK_S: f32 = 1.0 / 60.0;

fn now(world: &World) -> u64 {
    world.get_resource::<ambition_time::SimTick>().map_or(0, |tick| tick.get())
}

const ITEM: ParamSpec = ParamSpec {
    name: "item",
    kind: ParamKind::Name,
    summary: "an item id of the game's item catalog (`bomb`, `healthcell`, ...)",
};
const AMOUNT: ParamSpec = ParamSpec {
    name: "count",
    kind: ParamKind::Number,
    summary: "how many, a whole number of at least 1",
};
const RECIPIENT: ParamSpec = ParamSpec {
    name: "recipient",
    kind: ParamKind::Individual,
    summary: "`@role`: the one body that takes it, or a character id with one live body in the room",
};
const OCCURRENCE: ParamSpec = ParamSpec {
    name: "item",
    kind: ParamKind::Individual,
    summary: "`@role` bound to one physical item, or the stable placement id of a physical item",
};
const TARGET: ParamSpec = ParamSpec {
    name: "target",
    kind: ParamKind::Individual,
    summary: "a character id (the nearest live body of it in the room is aimed at), or `@role`: one bound body",
};
const PLACE: ParamSpec = ParamSpec {
    name: "place",
    kind: ParamKind::Name,
    summary: "a name in the body's room: a sign, a placement, a prop or a zone",
};

/// What a draw answers at its grip. A draw canceled before then gives the
/// quantity back to the goods at once ([`cancel_item_gesture`]).
const DRAW_OUTCOMES: &[ambition_platformer2d_shared_tangle::action_results::ActionOutcome] = &[
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("item_drawn", ambition_extension_sdk::action::ActionStage::Applied, "the hand holds the drawn object"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("draw_made_nothing", ambition_extension_sdk::action::ActionStage::Failed, "the draw made nothing; the item went back to the body's goods"),
];
/// What a throw answers at its release. A throw canceled before then keeps
/// the object in the hand ([`cancel_item_gesture`]).
const THROW_OUTCOMES: &[ambition_platformer2d_shared_tangle::action_results::ActionOutcome] = &[
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("item_thrown", ambition_extension_sdk::action::ActionStage::Applied, "the hand let the object go toward the aim"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("throw_let_go_of_nothing", ambition_extension_sdk::action::ActionStage::Failed, "the hand held nothing to let go of"),
];

/// Publish the `actor` item commands and conditions.
pub(super) fn publish(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "give"),
            summary: "give each named body this many of an item, into its own goods (no participant's bag pays); `actor.draw` takes one out",
            params: &[CHARACTER, ITEM, AMOUNT],
        },
        give,
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("actor", "draw"),
            summary: "each named body reaches into its own goods and draws one of an item into its empty hand, as a physical object; wait on `actor.holds`",
            params: &[CHARACTER, ITEM],
        },
        draw,
        ambition_platformer2d_shared_tangle::authored_logic::Deferred { outcomes: DRAW_OUTCOMES, cancel: ambition_platformer2d_shared_tangle::authored_logic::DeferredCancel::Owner(cancel_item_gesture) },
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "stow"),
            summary: "each named body puts the object in its hand away into its own goods",
            params: &[CHARACTER],
        },
        stow,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "hand_over"),
            summary: "a body gives the object in its hand to another body's empty hand",
            params: &[CHARACTER, RECIPIENT],
        },
        hand_over,
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("actor", "throw"),
            summary: "each named body throws what its hand holds at the nearest body of another character (or a bound `@role`); a bomb is armed by the throw",
            params: &[CHARACTER, TARGET],
        },
        throw,
        ambition_platformer2d_shared_tangle::authored_logic::Deferred { outcomes: THROW_OUTCOMES, cancel: ambition_platformer2d_shared_tangle::authored_logic::DeferredCancel::Owner(cancel_item_gesture) },
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("actor", "throw_at"),
            summary: "each named body throws what its hand holds on an arc that lands at a named place in its room",
            params: &[CHARACTER, PLACE],
        },
        throw_at,
        ambition_platformer2d_shared_tangle::authored_logic::Deferred { outcomes: THROW_OUTCOMES, cancel: ambition_platformer2d_shared_tangle::authored_logic::DeferredCancel::Owner(cancel_item_gesture) },
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "holds"),
            summary: "a named body's hand holds an item of this definition (a catalog id such as `bomb`, or a held-item id)",
            params: &[CHARACTER, ITEM],
        },
        holds,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "holds_item"),
            summary: "the named body has custody of this exact physical item",
            params: &[CHARACTER, OCCURRENCE],
        },
        holds_item,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("actor", "carries"),
            summary: "a named body's own goods hold at least this many of an item",
            params: &[CHARACTER, ITEM, AMOUNT],
        },
        carries,
    );
}

/// The catalog item `id` names: a catalog id, or the held-item id of a
/// catalog item.
fn catalog_item(world: &World, id: &str) -> Option<ambition_items::Item> {
    let catalog = ambition_items::item_catalog(world);
    catalog.item(id).or_else(|| catalog.item_by_held_item_id(id))
}

fn whole_count(arg: &AuthoredArg) -> Option<u32> {
    let value = arg.as_number()?;
    (value.is_finite() && value >= 1.0 && value.fract() == 0.0 && value <= f64::from(u32::MAX)).then_some(value as u32)
}

fn give(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(who), Some(id), Some(count)) = (Who::of(&args[0]), args[1].as_name(), whole_count(&args[2])) else {
        return CommandOutcome::refused("`actor.give` takes a body, a catalog item id and a whole count of at least 1");
    };
    let Some(item) = catalog_item(world, id) else {
        return CommandOutcome::refused(format!("the item catalog has no item `{id}`"));
    };
    let cast = match cast_of(world, who, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let catalog = ambition_items::item_catalog(world).clone();
    let stack = catalog.stack(item).unwrap_or(0);
    // All or nothing: a body that cannot take every one refuses the give.
    if let Some((body, ..)) = cast.iter().find(|(body, ..)| {
        world.get::<BodyInventory>(*body).map_or(0, |goods| goods.count(item)).saturating_add(count) > stack
    }) {
        return CommandOutcome::refused(format!("{body:?} cannot carry {count} more `{id}`: it holds {stack} at most"));
    }
    for (body, ..) in cast {
        let mut entity = world.entity_mut(body);
        let mut goods = entity.take::<BodyInventory>().unwrap_or_default();
        goods.grant(&catalog, item, count);
        entity.insert(goods);
    }
    CommandOutcome::Done
}

fn draw(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(who), Some(id)) = (Who::of(&args[0]), args[1].as_name()) else {
        return CommandOutcome::refused("`actor.draw` takes a body and a catalog item id");
    };
    let Some(item) = catalog_item(world, id) else {
        return CommandOutcome::refused(format!("the item catalog has no item `{id}`"));
    };
    if ambition_held_items::held_spec_for_item(ambition_items::item_catalog(world), item).is_none() {
        return CommandOutcome::refused(format!("`{id}` is not an item a hand holds"));
    }
    let cast = match cast_of(world, who, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    if let Some(why) = one_body_for_a_reply(&cast, context) {
        return CommandOutcome::refused(why);
    }
    // Every named body must be able to draw, or none does.
    for (body, sim, _) in &cast {
        if let Some(why) = hand_busy(world, *body) {
            return CommandOutcome::refused(format!("`{sim}` cannot draw: {why}"));
        }
        if !world.get::<BodyInventory>(*body).is_some_and(|goods| goods.has(item)) {
            return CommandOutcome::refused(format!("`{sim}` carries no `{id}` in its own goods"));
        }
    }
    let since = now(world);
    for (body, ..) in cast {
        let mut entity = world.entity_mut(body);
        remember_autonomous_source(&mut entity);
        // The quantity leaves the goods now; the gesture holds it until the
        // grip, when it becomes the object.
        if let Some(mut goods) = entity.get_mut::<BodyInventory>() {
            goods.spend_one(item);
        }
        entity.insert(ItemGesture { act: ItemAct::Draw { item }, since, done: false, reply: context.reply.clone() });
    }
    queued_if_answered(context)
}

/// A result names one body's beat: a command that names several bodies and
/// asks for a result is refused, rather than settled by whichever beat came
/// first.
fn one_body_for_a_reply<T>(cast: &[T], context: &CommandContext) -> Option<String> {
    (context.reply.is_some() && cast.len() != 1)
        .then(|| format!("a draw or throw that asks for a result names one body; this names {}", cast.len()))
}

/// `Queued` when the caller waits for the beat's result, else `Done`.
fn queued_if_answered(context: &CommandContext) -> CommandOutcome {
    if context.reply.is_some() { CommandOutcome::Queued } else { CommandOutcome::Done }
}

/// Why `body`'s hand cannot take something now.
fn hand_busy(world: &World, body: Entity) -> Option<&'static str> {
    if world.get::<ItemGesture>(body).is_some() {
        return Some("it is still drawing or throwing");
    }
    if world.get::<HeldItem>(body).is_some() {
        return Some("its hand is not empty");
    }
    None
}

fn stow(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(who) = Who::of(&args[0]) else {
        return CommandOutcome::refused("`actor.stow` takes a body");
    };
    let cast = match cast_of(world, who, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let catalog = ambition_items::item_catalog(world).clone();
    let mut stowing = Vec::new();
    for (body, sim, _) in &cast {
        if world.get::<ItemGesture>(*body).is_some() {
            return CommandOutcome::refused(format!("`{sim}` is still drawing or throwing"));
        }
        let Some(held) = world.get::<HeldItem>(*body) else {
            return CommandOutcome::refused(format!("`{sim}` holds nothing"));
        };
        if held.source != HeldSource::Occurrence {
            return CommandOutcome::refused(format!("`{sim}` holds no object of its own to put away"));
        }
        let Some(item) = catalog.item_by_held_item_id(held.id()) else {
            return CommandOutcome::refused(format!("`{}` is not an item of the catalog, so it has no place in goods", held.id()));
        };
        let Some(object) = held_object(world, *body) else {
            return CommandOutcome::refused(format!("`{sim}`'s hand has no object in its custody"));
        };
        if !world.get::<BodyInventory>(*body).map_or(catalog.stack(item).is_some_and(|stack| stack > 0), |goods| goods.has_room_for(&catalog, item)) {
            return CommandOutcome::refused(format!("`{sim}` has no room for another `{}`", catalog.id(item).unwrap_or("item")));
        }
        stowing.push((*body, object, item));
    }
    for (body, object, item) in stowing {
        // The goods receive the quantity and the object ends, in one change.
        let mut entity = world.entity_mut(body);
        let mut goods = entity.take::<BodyInventory>().unwrap_or_default();
        goods.grant(&catalog, item, 1);
        entity.insert(goods);
        ambition_combat::hand::refold_in_world_with_held(world, body, None);
        world.entity_mut(body).remove::<HeldItem>();
        end_carried_object(world, object);
    }
    CommandOutcome::Done
}

/// The object in `body`'s custody, if one is.
fn held_object(world: &World, body: Entity) -> Option<Entity> {
    let mut items = world.try_query::<(Entity, &ItemCustody)>()?;
    items.iter(world).find(|(_, custody)| custody.held_by(body)).map(|(entity, _)| entity)
}

/// End a carried object that went into a store: its ledger row ends, and it
/// leaves the world.
fn end_carried_object(world: &mut World, object: Entity) {
    if let Some(id) = world.get::<SimId>(object).cloned() {
        if let Some(mut ledger) = world.get_resource_mut::<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>() {
            let _ = ledger.end_carried(&id);
        }
    }
    if let Some(mut custody) = world.get_mut::<ItemCustody>(object) {
        *custody = ItemCustody::InWorld;
    }
    world.despawn(object);
}

fn hand_over(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(giver), Some(taker)) = (Who::of(&args[0]), Who::of(&args[1])) else {
        return CommandOutcome::refused("`actor.hand_over` takes a body and a recipient");
    };
    let one = |world: &mut World, who| match cast_of(world, who, context.room) {
        Ok(cast) if cast.len() == 1 => Ok((cast[0].0, cast[0].2)),
        Ok(cast) => Err(format!("{who} names {} bodies; a hand-over names one", cast.len())),
        Err(why) => Err(why),
    };
    let ((giver, giver_room), (taker, taker_room)) = match (one(world, giver), one(world, taker)) {
        (Ok(giver), Ok(taker)) => (giver, taker),
        (Err(why), _) | (_, Err(why)) => return CommandOutcome::refused(why),
    };
    if giver == taker {
        return CommandOutcome::refused("a body cannot hand an object to itself");
    }
    if world.get::<ItemGesture>(giver).is_some() {
        return CommandOutcome::refused("the giver is still drawing or throwing");
    }
    if let Some(why) = hand_busy(world, taker) {
        return CommandOutcome::refused(format!("the recipient cannot take it: {why}"));
    }
    let Some(held) = world.get::<HeldItem>(giver).cloned() else {
        return CommandOutcome::refused("the giver holds nothing");
    };
    if held.source != HeldSource::Occurrence {
        return CommandOutcome::refused("the giver holds no object to hand over");
    }
    let Some(object) = held_object(world, giver) else {
        return CommandOutcome::refused("the giver's hand has no object in its custody");
    };
    if giver_room != taker_room {
        return CommandOutcome::refused("the recipient is in another room");
    }
    // ONE CUSTODY TRANSFER: the object stays in no room's world, and its new
    // holder's material becomes its basis.
    let material = world.get::<ae::BodyKinematics>(taker).map_or(ae::frame::BodyMaterial::IDENTITY, |body| body.material);
    if let Some(mut custody) = world.get_mut::<ItemCustody>(object) {
        *custody = ItemCustody::Held { holder: taker };
    }
    world.entity_mut(object).insert(ambition_held_items::HeldMaterialBasis(material));
    ambition_combat::hand::refold_in_world_with_held(world, giver, None);
    world.entity_mut(giver).remove::<HeldItem>();
    let taken = HeldItem::occurrence(held.spec);
    ambition_combat::hand::refold_in_world_with_held(world, taker, Some(&taken));
    let mut entity = world.entity_mut(taker);
    remember_autonomous_source(&mut entity);
    entity.insert(taken);
    CommandOutcome::Done
}

fn throw(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(who), Some(target)) = (Who::of(&args[0]), Who::of(&args[1])) else {
        return CommandOutcome::refused("`actor.throw` takes a body and a target");
    };
    let cast = match cast_of(world, who, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    let targets = match cast_of(world, target, context.room) {
        Ok(targets) => targets,
        Err(why) => return CommandOutcome::refused(why),
    };
    if let Some(why) = one_body_for_a_reply(&cast, context) {
        return CommandOutcome::refused(why);
    }
    let aims: Vec<(Entity, Aim)> = cast
        .iter()
        .filter_map(|(body, _, room)| {
            let here = world.get::<ae::BodyKinematics>(*body)?.pos;
            targets
                .iter()
                .filter(|(_, _, at)| at == room)
                .filter_map(|(target, id, _)| Some((world.get::<ae::BodyKinematics>(*target)?.pos, id)))
                .min_by(|a, b| (a.0 - here).length().total_cmp(&(b.0 - here).length()))
                .map(|(_, id)| (*body, Aim::Body(id.clone())))
        })
        .collect();
    start_throws(world, cast, aims, context)
}

fn throw_at(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(who), Some(mark)) = (Who::of(&args[0]), args[1].as_name()) else {
        return CommandOutcome::refused("`actor.throw_at` takes a body and a place");
    };
    let cast = match cast_of(world, who, context.room) {
        Ok(cast) => cast,
        Err(why) => return CommandOutcome::refused(why),
    };
    if let Some(why) = one_body_for_a_reply(&cast, context) {
        return CommandOutcome::refused(why);
    }
    let aims: Vec<(Entity, Aim)> =
        cast.iter().filter_map(|(body, ..)| place_of(world, *body, mark, false).map(|at| (*body, Aim::Point(at)))).collect();
    if aims.is_empty() {
        return CommandOutcome::refused(format!("the room has no place named `{mark}`"));
    }
    start_throws(world, cast, aims, context)
}

fn start_throws(world: &mut World, cast: Vec<(Entity, SimId, Option<LiveRoomInstance>)>, aims: Vec<(Entity, Aim)>,
    context: &CommandContext) -> CommandOutcome {
    // Every named body that has an aim must have something to let go of.
    let mut throwers = Vec::new();
    for (body, sim, _) in &cast {
        let Some(aim) = aims.iter().find(|(thrower, _)| thrower == body).map(|(_, aim)| aim.clone()) else { continue };
        // A draw whose grip has happened gives way to the throw: the hand
        // holds the item, and the windup takes over the draw's last frames.
        if world.get::<ItemGesture>(*body).is_some_and(|gesture| !gesture.yields_to_a_throw()) {
            return CommandOutcome::refused(format!("`{sim}` is still drawing or throwing"));
        }
        match world.get::<HeldItem>(*body).map(|held| held.source) {
            None => return CommandOutcome::refused(format!("`{sim}` holds nothing to throw")),
            Some(HeldSource::Prop) => return CommandOutcome::refused(format!("`{sim}` holds a move's prop, which is not thrown")),
            Some(_) => {}
        }
        throwers.push((*body, aim));
    }
    if throwers.is_empty() {
        return CommandOutcome::refused("no named body has a target in its room");
    }
    let since = now(world);
    for (body, aim) in throwers {
        let mut entity = world.entity_mut(body);
        remember_autonomous_source(&mut entity);
        entity.insert(ItemGesture { act: ItemAct::Throw { aim }, since, done: false, reply: context.reply.clone() });
    }
    queued_if_answered(context)
}

fn holds(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(who), Some(id)) = (Who::of(&args[0]), args[1].as_name()) else {
        return ConditionOutcome::unanswerable("actor.holds needs a body and an item id");
    };
    let catalog = ambition_items::item_catalog(world);
    let held_id = catalog.item(id).and_then(|item| catalog.held_item_id(item)).unwrap_or(id);
    let held = bodies_named(world, who).into_iter().any(|body| world.get::<HeldItem>(body).is_some_and(|held| held.id() == held_id));
    ConditionOutcome::from_bool(held, || WhyNot::new("actor.holds", id, "the body does not hold it"))
}

fn holds_item(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(who) = Who::of(&args[0]) else {
        return ConditionOutcome::unanswerable("actor.holds_item needs a body and an item");
    };
    let item_id = match &args[1] {
        AuthoredArg::Name(placement) => SimId::placement(placement),
        AuthoredArg::Reference(id) | AuthoredArg::Occupant(id, _) => id.clone(),
        _ => return ConditionOutcome::unanswerable("actor.holds_item names an item by `@role` or placement id"),
    };
    let holders = bodies_named(world, who);
    let held = world.try_query::<(&SimId, &ItemCustody)>().is_some_and(|mut items| {
        items.iter(world).any(|(id, custody)| {
            *id == item_id && matches!(*custody, ItemCustody::Held { holder } if holders.contains(&holder))
        })
    });
    ConditionOutcome::from_bool(held, || WhyNot::new("actor.holds_item", item_id.as_str(), "the body does not hold the item"))
}

fn carries(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(who), Some(id), Some(count)) = (Who::of(&args[0]), args[1].as_name(), whole_count(&args[2])) else {
        return ConditionOutcome::unanswerable("actor.carries needs a body, an item id and a whole count");
    };
    let Some(item) = catalog_item(world, id) else {
        return ConditionOutcome::unanswerable(format!("the item catalog has no item `{id}`"));
    };
    let carried = bodies_named(world, who)
        .into_iter()
        .any(|body| world.get::<BodyInventory>(body).is_some_and(|goods| goods.count(item) >= count));
    ConditionOutcome::from_bool(carried, || WhyNot::new("actor.carries", id, format!("no named body carries {count}")))
}

/// The live bodies `who` names, for a question: a bound body wherever it is,
/// or each live body of a character.
fn bodies_named(world: &World, who: Who) -> Vec<Entity> {
    match who {
        Who::Body(id, room) => super::bound_body(world, id, room).ok().filter(|(_, alive)| *alive).map(|(body, _)| body).into_iter().collect(),
        Who::Character(character) => world
            .try_query::<(Entity, &ambition_characters::actor::CharacterForm, Option<&ambition_characters::actor::BodyHealth>)>()
            .map(|mut bodies| {
                bodies
                    .iter(world)
                    .filter(|(_, form, health)| form.id() == character && super::alive(*health))
                    .map(|(body, ..)| body)
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// The owner of a body's draw or throw, asked to cancel `reply`'s
/// ([`DeferredCancel::Owner`](ambition_platformer2d_shared_tangle::authored_logic::DeferredCancel::Owner)).
///
/// Before the beat it settles everything before it answers: the gesture
/// ends (the hand is free, and its row's pin is taken away at the next
/// gesture pass), and a draw's spent quantity is back in the body's goods. A
/// throw had taken nothing, and its object stays in the hand. At or after the
/// beat the custody change has happened (`ApplicationStarted`; its ticket is
/// normally answered already). `WorkNotHeld` when no body's gesture answers
/// `reply`.
pub fn cancel_item_gesture(
    world: &mut World,
    reply: &ActionReply,
) -> Result<(), ambition_platformer2d_shared_tangle::action_results::ActionCancellationRefusal> {
    use ambition_platformer2d_shared_tangle::action_results::ActionCancellationRefusal as Refusal;
    let mut gestures = world.query::<(Entity, &ItemGesture)>();
    let (body, gesture) = gestures
        .iter(world)
        .find(|(_, gesture)| gesture.reply.as_ref() == Some(reply))
        .map(|(body, gesture)| (body, gesture.clone()))
        .ok_or(Refusal::WorkNotHeld)?;
    if gesture.done {
        return Err(Refusal::ApplicationStarted);
    }
    if let ItemAct::Draw { item } = gesture.act {
        give_back(world, body, item);
    }
    world.entity_mut(body).remove::<ItemGesture>();
    Ok(())
}

/// Carry each gesture to its beat and its end. (sim)
///
/// At a draw's grip the spent quantity becomes an object in the hand; a hand
/// that filled in the meantime gives the quantity back to the goods. At a
/// throw's release the hand lets go toward the aim. Bodies are taken in
/// identity order.
pub fn advance_item_gestures(world: &mut World) {
    let tick = now(world);
    let mut due: Vec<(SimId, Entity, ItemGesture)> = match world.try_query::<(Entity, &SimId, &ItemGesture)>() {
        Some(mut gestures) => gestures.iter(world).map(|(body, id, gesture)| (id.clone(), body, gesture.clone())).collect(),
        None => return,
    };
    due.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, body, gesture) in due {
        let elapsed = tick.saturating_sub(gesture.since) as f32 * SIM_TICK_S;
        let timing = gesture.timing();
        if !gesture.done && elapsed >= timing.beat {
            let reply = gesture.reply.as_ref();
            if !action_is_pending(world, reply) {
                // The ticket ended without the gesture's owner (the mailbox
                // retired it): nothing changes hands, and a draw's quantity
                // goes back to the goods. A cancellation never reaches here;
                // it ended the gesture when it was asked.
                if let ItemAct::Draw { item } = &gesture.act {
                    give_back(world, body, *item);
                }
                world.entity_mut(body).remove::<ItemGesture>();
                continue;
            }
            match &gesture.act {
                ItemAct::Draw { item } => match ambition_held_items::draw_into_hand(world, body, *item).map_err(|refusal| refusal.reason()) {
                    Ok(object) => {
                        let subjects = object_action_subject(world, object).into_iter().collect();
                        publish_action_result(world, reply, ActionStage::Applied, true, "item_drawn", "", subjects);
                    }
                    Err(why) => {
                        bevy::log::warn!("a draw made nothing ({why}); the item goes back to the body's goods");
                        give_back(world, body, *item);
                        publish_action_result(world, reply, ActionStage::Failed, true, "draw_made_nothing", why, Vec::new());
                    }
                },
                ItemAct::Throw { aim } => {
                    let object = held_object(world, body);
                    match let_go_toward(world, body, aim) {
                        Ok(()) => {
                            let subjects = object.and_then(|object| object_action_subject(world, object)).into_iter().collect();
                            publish_action_result(world, reply, ActionStage::Applied, true, "item_thrown", "", subjects);
                        }
                        Err(why) => {
                            bevy::log::warn!("a scene's throw let go of nothing: {why}");
                            publish_action_result(world, reply, ActionStage::Failed, true, "throw_let_go_of_nothing", why,
                                Vec::new());
                        }
                    }
                }
            }
            if let Some(mut live) = world.get_mut::<ItemGesture>(body) {
                live.done = true;
            }
        }
        if elapsed >= timing.seconds {
            world.entity_mut(body).remove::<ItemGesture>();
        }
    }
}

/// A draw's spent quantity goes back to `body`'s goods.
fn give_back(world: &mut World, body: Entity, item: ambition_items::Item) {
    let catalog = ambition_items::item_catalog(world).clone();
    if let Some(mut goods) = world.get_mut::<BodyInventory>(body) {
        goods.grant(&catalog, item, 1);
    } else {
        let mut goods = BodyInventory::default();
        goods.grant(&catalog, item, 1);
        world.entity_mut(body).insert(goods);
    }
}

/// How long a scene's throw flies, from its shortest to its longest: a near
/// mark is lobbed, a far one is not slower than its longest flight.
const THROW_FLIGHT_S: (f32, f32) = (0.45, 0.85);
/// How far a scene's throw travels in each second of its flight, before the
/// clamp above.
const THROW_PACE: f32 = 380.0;

/// Let go of what `body` holds on an arc that lands at `aim`.
fn let_go_toward(world: &mut World, body: Entity, aim: &Aim) -> Result<(), &'static str> {
    use ambition_combat::hand::RepertoireQuery;
    use ambition_held_items::{HandLetGo, ItemBody, Release};

    let target = match aim {
        Aim::Point(at) => *at,
        Aim::Body(id) => {
            let mut bodies = world.try_query::<(&SimId, &ae::BodyKinematics)>().ok_or("no bodies")?;
            bodies.iter(world).find(|(sim, _)| *sim == id).map(|(_, kin)| kin.pos).ok_or("the target is gone")?
        }
    };
    let room = world.get::<InRoomInstance>(body).copied();
    let mut state: SystemState<(
        ambition_platformer2d_shared_tangle::lifecycle::SessionCommands,
        HandLetGo,
        Query<(&mut ae::BodyKinematics, RepertoireQuery), bevy::prelude::Without<GroundItem>>,
        Query<&ItemBody>,
    )> = SystemState::new(world);
    let Ok((mut commands, mut hands, mut bodies, item_physics)) = state.get_mut(world) else {
        return Err("the item release system is absent");
    };
    let (mut kin, mut repertoire) = bodies.get_mut(body).map_err(|_| "the body has no hand")?;
    // The arc is sized for what is let go: the carried object at the hand's
    // material, or a minted one.
    let object = hands.carried.iter().find(|(_, _, _, custody, _)| custody.held_by(body)).map(|(entity, _, body, _, basis)| (entity, *body, *basis));
    let (item_size, gravity_scale) = match object {
        Some((entity, stored, basis)) => (
            stored.canonical_size * basis.present(stored.material, kin.material).map(|m| m.scale()).unwrap_or(1.0),
            item_physics.get(entity).map_or(1.0, |physics| physics.gravity_scale),
        ),
        None => (ambition_held_items::MINTED_ITEM_HALF_EXTENT * 2.0, 1.0),
    };
    let side = if target.x >= kin.pos.x { 1.0 } else { -1.0 };
    let size = kin.size();
    let from = kin.pos + ae::Vec2::new(side * ((size.x + item_size.x) * 0.5 + 6.0), -size.y * 0.3);
    let gap = target - from;
    let flight = (gap.x.abs() / THROW_PACE).clamp(THROW_FLIGHT_S.0, THROW_FLIGHT_S.1);
    let gravity = ambition_held_items::GROUND_ITEM_GRAVITY * gravity_scale;
    let vel = ae::Vec2::new(gap.x / flight, (gap.y - 0.5 * gravity * flight * flight) / flight);
    let holder = *kin;
    let result = hands
        .let_go(&mut commands, body, &mut repertoire, &holder, room.as_ref(), from, vel, Release::Throw)
        .map_err(|failure| failure.code());
    if result.is_ok() {
        kin.facing = side;
    }
    state.apply(world);
    result
}

/// Draw each body in a gesture with the gesture's row, on the gesture's own
/// clock, and take the pin away when the gesture ends. (sim, after the
/// scene's poses, so a gesture wins over a pose.)
pub fn pin_item_gestures(
    tick: bevy::prelude::Res<ambition_time::SimTick>,
    mut bodies: Query<
        (Entity, Option<&ItemGesture>, Option<&mut ambition_sprite_sheet::character::PinnedRow>),
        bevy::prelude::Or<(bevy::prelude::With<ItemGesture>, bevy::prelude::With<ambition_sprite_sheet::character::PinnedRow>)>,
    >,
    mut commands: Commands,
) {
    use ambition_sprite_sheet::character::PinnedRow;
    for (body, gesture, pinned) in &mut bodies {
        match (gesture, pinned) {
            (Some(gesture), None) => {
                let mut pin = PinnedRow::default();
                pin.pin_as(ITEM_GESTURE_ROW_WRITER, gesture.rows(), tick.get().saturating_sub(gesture.since) as f32 * SIM_TICK_S, false);
                commands.entity(body).try_insert(pin);
            }
            (Some(gesture), Some(mut pinned)) => {
                let elapsed = tick.get().saturating_sub(gesture.since) as f32 * SIM_TICK_S;
                pinned.pin_as(ITEM_GESTURE_ROW_WRITER, gesture.rows(), elapsed, false);
            }
            (None, Some(mut pinned)) if pinned.written_by(ITEM_GESTURE_ROW_WRITER) => pinned.clear(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::authored_logic::CommandContext;

    fn world_with_a_goblin() -> (World, Entity) {
        let mut world = World::new();
        let catalog = ambition_items::test_item_catalog().clone();
        let mut party = ambition_items::OwnedItems::default();
        party.grant(&catalog, ambition_items::test_item("bomb"), 3);
        world.insert_resource(catalog);
        world.insert_resource(party);
        world.insert_resource(ambition_time::SimTick::default());
        let goblin = world
            .spawn((
                ambition_characters::actor::CharacterForm::new("goblin"),
                SimId::placement("goblin_1"),
                ae::BodyKinematics { canonical_size: ae::Vec2::new(24.0, 40.0), ..Default::default() },
            ))
            .id();
        (world, goblin)
    }

    fn line(args: &[&str]) -> Vec<AuthoredArg> {
        args.iter()
            .map(|arg| arg.parse::<f64>().map_or_else(|_| AuthoredArg::Name((*arg).to_owned()), AuthoredArg::Number))
            .collect()
    }

    fn party_bombs(world: &World) -> u32 {
        world.resource::<ambition_items::OwnedItems>().count(ambition_items::test_item("bomb"))
    }

    /// A GIVE IS THE BODY'S, AND A DRAW MAKES ONE OBJECT FROM IT. The goblin
    /// receives two bombs into its own goods; the party's bag is not touched.
    /// A draw spends one at once and makes the object in the hand at the grip
    /// beat, in custody, under the goblin's identity.
    #[test]
    fn a_given_bomb_is_drawn_into_the_hand_as_one_object_and_the_party_pays_nothing() {
        let (mut world, goblin) = world_with_a_goblin();
        let context = CommandContext { room: None, reply: None };
        assert_eq!(give(&mut world, &line(&["goblin", "bomb", "2"]), &context), CommandOutcome::Done);
        let bomb = ambition_items::test_item("bomb");
        assert_eq!(world.get::<BodyInventory>(goblin).map(|goods| goods.count(bomb)), Some(2));
        assert_eq!(party_bombs(&world), 3, "the party's bag pays nothing for the goblin's goods");

        assert_eq!(draw(&mut world, &line(&["goblin", "bomb"]), &context), CommandOutcome::Done);
        assert_eq!(world.get::<BodyInventory>(goblin).map(|goods| goods.count(bomb)), Some(1), "the draw spends one at once");
        assert!(world.get::<HeldItem>(goblin).is_none(), "the hand is empty until the grip");
        assert!(matches!(draw(&mut world, &line(&["goblin", "bomb"]), &context), CommandOutcome::Refused(_)), "a body still drawing cannot draw again");

        world.resource_mut::<ambition_time::SimTick>().0 = 60;
        advance_item_gestures(&mut world);
        let held = world.get::<HeldItem>(goblin).expect("the grip put the bomb in the hand");
        assert_eq!(held.source, HeldSource::Occurrence);
        let objects: Vec<(SimId, ItemCustody)> = world
            .query::<(&SimId, &ItemCustody, &GroundItem)>()
            .iter(&world)
            .map(|(id, custody, _)| (id.clone(), *custody))
            .collect();
        assert_eq!(objects, vec![(SimId::spawned(&SimId::placement("goblin_1"), 0), ItemCustody::Held { holder: goblin })]);
        assert!(world.get::<ItemGesture>(goblin).is_none(), "the gesture ended");
        assert_eq!(party_bombs(&world), 3);
    }

    /// A throw asked as soon as the draw's grip has put the item in the hand
    /// takes over the draw (a skipped scene asks at once), and lets go at its
    /// own release beat.
    #[test]
    fn a_throw_right_after_the_grip_takes_over_the_draw() {
        let (mut world, goblin) = world_with_a_goblin();
        let context = CommandContext { room: None, reply: None };
        give(&mut world, &line(&["goblin", "bomb", "1"]), &context);
        draw(&mut world, &line(&["goblin", "bomb"]), &context);
        let grip = (DRAW.beat / SIM_TICK_S).ceil() as u64;
        world.resource_mut::<ambition_time::SimTick>().0 = grip;
        advance_item_gestures(&mut world);
        assert!(world.get::<HeldItem>(goblin).is_some(), "the grip put the bomb in the hand");
        assert!(world.get::<ItemGesture>(goblin).is_some(), "premise: the draw's follow-through still plays");
        let at = |world: &mut World| world.spawn((ambition_characters::actor::CharacterForm::new("target"), SimId::placement("target"),
            ae::BodyKinematics { pos: ae::Vec2::new(-200.0, 0.0), canonical_size: ae::Vec2::new(24.0, 40.0), ..Default::default() })).id();
        at(&mut world);
        assert_eq!(throw(&mut world, &line(&["goblin", "target"]), &context), CommandOutcome::Done);
        assert!(matches!(world.get::<ItemGesture>(goblin).map(|gesture| &gesture.act), Some(ItemAct::Throw { .. })));
    }

    /// A DRAW ASKED FOR A RESULT ANSWERS AT ITS GRIP. The command is queued,
    /// nothing is said while the hand is empty, and the ticket settles once,
    /// `applied`, when the object is in the hand. A draw that names two
    /// bodies cannot ask for one result.
    #[test]
    fn a_draw_that_asks_for_a_result_is_answered_at_the_grip() {
        use ambition_extension_sdk::action::{ActionStage, ReplyTo};
        use ambition_platformer2d_shared_tangle::action_results::{begin_action, ActionMailbox, ActionOutcomeWork};
        use ambition_platformer2d_shared_tangle::lifecycle::{RoomInstanceRoot, SessionScopeId, SessionScopedEntity};
        let (mut world, goblin) = world_with_a_goblin();
        world.init_resource::<ActionOutcomeWork>();
        let session = SessionScopedEntity(SessionScopeId(1));
        let room = LiveRoomInstance::ACTIVATION;
        world.spawn((RoomInstanceRoot, room, session));
        let caller = world.spawn((session, InRoomInstance(room), SimId::placement("script"), ActionMailbox::default())).id();
        let asked = ReplyTo { request: 0, selector: "test::story/result".into() };
        let reply = begin_action(&mut world, caller, "test::story/tick", "authored.command", Some(&asked), 0).reply;
        let answered = CommandContext { room: None, reply };
        let results = |world: &World| world.get::<ActionMailbox>(caller).unwrap().history().entries
            .into_iter().map(|entry| (entry.result.stage, entry.result.code)).collect::<Vec<_>>();

        give(&mut world, &line(&["goblin", "bomb", "1"]), &CommandContext::default());
        assert_eq!(draw(&mut world, &line(&["goblin", "bomb"]), &answered), CommandOutcome::Queued);
        advance_item_gestures(&mut world);
        let submitted = (ActionStage::Submitted, String::new());
        assert_eq!(results(&world), vec![submitted.clone()], "nothing is settled before the grip");

        world.resource_mut::<ambition_time::SimTick>().0 = (DRAW.beat / SIM_TICK_S).ceil() as u64;
        advance_item_gestures(&mut world);
        assert!(world.get::<HeldItem>(goblin).is_some());
        assert_eq!(results(&world), vec![submitted, (ActionStage::Applied, "item_drawn".to_owned())]);

        world.spawn((ambition_characters::actor::CharacterForm::new("goblin"), SimId::placement("goblin_2"),
            ae::BodyKinematics::default()));
        assert!(matches!(throw(&mut world, &line(&["goblin", "goblin"]), &answered), CommandOutcome::Refused(_)),
            "two goblins cannot share one result");
    }

    /// A BODY'S DIRECTED WORK IS CANCELLED BY ITS OWNER, AS FAR AS IT CAN BE
    /// TAKEN BACK. A walk stops (the ticket is out of the body's work); a fight
    /// is refused, its provocation already the body's own; a reply no body
    /// holds is not the owner's to answer.
    #[test]
    fn a_directed_walk_is_cancelled_by_its_owner_and_a_fight_is_not() {
        use ambition_extension_sdk::action::ReplyTo;
        use ambition_platformer2d_shared_tangle::action_results::{begin_action, ActionMailbox, ActionOutcomeWork};
        use ambition_platformer2d_shared_tangle::lifecycle::{RoomInstanceRoot, SessionScopeId, SessionScopedEntity};
        use crate::body::direction::{cancel_directed_work, Fighting};
        use ambition_platformer2d_shared_tangle::action_results::ActionCancellationRefusal as Refusal;
        use crate::body::visit::{Visit, VisitOwner};
        let (mut world, _) = world_with_a_goblin();
        world.init_resource::<ActionOutcomeWork>();
        let session = SessionScopedEntity(SessionScopeId(1));
        let room = LiveRoomInstance::ACTIVATION;
        world.spawn((RoomInstanceRoot, room, session));
        let caller = world.spawn((session, InRoomInstance(room), SimId::placement("script"), ActionMailbox::default())).id();
        let reply = |world: &mut World, request: u32| {
            let asked = ReplyTo { request, selector: "test::story/result".into() };
            begin_action(world, caller, "test::story/tick", "authored.command", Some(&asked), 0).reply.unwrap()
        };
        let (walk, fight, nobody) = (reply(&mut world, 0), reply(&mut world, 1), reply(&mut world, 2));
        let walker = world.spawn((ae::BodyKinematics::default(), Visit::owned(ae::Vec2::new(300.0, 0.0), VisitOwner::Direction).answering(Some(walk.clone())))).id();
        let fighter = world.spawn(Fighting { foe: SimId::placement("foe"), reply: Some(fight.clone()) }).id();
        assert_eq!(cancel_directed_work(&mut world, &walk), Ok(()));
        let held = world.get::<Visit>(walker).expect("the body is held");
        assert!(held.reply.is_none() && held.place == ae::Vec2::ZERO, "it is held where it stands: {held:?}");
        assert_eq!(cancel_directed_work(&mut world, &fight), Err(Refusal::OwnerRefused));
        assert!(world.get::<Fighting>(fighter).is_some(), "the fight goes on");
        assert_eq!(cancel_directed_work(&mut world, &nobody), Err(Refusal::WorkNotHeld));
    }

    /// A CANCELLED GESTURE IS SETTLED BEFORE ITS OWNER ANSWERS. A draw
    /// cancelled before its grip has its bomb back in the goods and its hand
    /// free the moment the owner says `Ok`, so the next draw is accepted at
    /// once; a throw cancelled before its release still holds its object. A
    /// gesture past its beat cannot be taken back, and a gesture that is gone
    /// (its body left mid-gesture) is not the owner's to vouch for.
    #[test]
    fn a_cancelled_gesture_gives_back_what_it_held_before_it_answers() {
        use ambition_extension_sdk::action::ReplyTo;
        use ambition_platformer2d_shared_tangle::action_results::{begin_action, ActionCancellationRefusal as Refusal,
            ActionMailbox, ActionOutcomeWork};
        use ambition_platformer2d_shared_tangle::lifecycle::{RoomInstanceRoot, SessionScopeId, SessionScopedEntity};
        let (mut world, goblin) = world_with_a_goblin();
        world.init_resource::<ActionOutcomeWork>();
        let session = SessionScopedEntity(SessionScopeId(1));
        let room = LiveRoomInstance::ACTIVATION;
        world.spawn((RoomInstanceRoot, room, session));
        let caller = world.spawn((session, InRoomInstance(room), SimId::placement("script"), ActionMailbox::default())).id();
        let answered = |world: &mut World, request: u32| {
            let asked = ReplyTo { request, selector: "test::story/result".into() };
            CommandContext { room: None, reply: begin_action(world, caller, "test::story/tick", "authored.command", Some(&asked), 0).reply }
        };
        let bomb = ambition_items::test_item("bomb");
        let carried = |world: &World| world.get::<BodyInventory>(goblin).map_or(0, |goods| goods.count(bomb));
        give(&mut world, &line(&["goblin", "bomb", "1"]), &CommandContext::default());

        let first = answered(&mut world, 0);
        assert_eq!(draw(&mut world, &line(&["goblin", "bomb"]), &first), CommandOutcome::Queued);
        assert_eq!(carried(&world), 0, "premise: the draw spent the bomb");
        assert_eq!(cancel_item_gesture(&mut world, first.reply.as_ref().unwrap()), Ok(()));
        assert_eq!(carried(&world), 1, "the bomb is back before the cancellation answers");
        assert!(world.get::<ItemGesture>(goblin).is_none(), "the hand is free");
        assert_eq!(cancel_item_gesture(&mut world, first.reply.as_ref().unwrap()), Err(Refusal::WorkNotHeld),
            "the settled gesture is not held twice");

        let second = answered(&mut world, 1);
        assert_eq!(draw(&mut world, &line(&["goblin", "bomb"]), &second), CommandOutcome::Queued, "the bomb is drawn again at once");
        world.resource_mut::<ambition_time::SimTick>().0 = (DRAW.beat / SIM_TICK_S).ceil() as u64;
        advance_item_gestures(&mut world);
        assert!(world.get::<HeldItem>(goblin).is_some(), "premise: the grip happened");
        assert!(world.get::<ItemGesture>(goblin).is_some_and(|gesture| gesture.done), "premise: the follow-through plays");
        assert_eq!(cancel_item_gesture(&mut world, second.reply.as_ref().unwrap()), Err(Refusal::ApplicationStarted),
            "a draw past its grip cannot be taken back");

        world.spawn((ambition_characters::actor::CharacterForm::new("target"), SimId::placement("target"),
            ae::BodyKinematics { pos: ae::Vec2::new(-200.0, 0.0), canonical_size: ae::Vec2::new(24.0, 40.0), ..Default::default() }));
        let third = answered(&mut world, 2);
        assert_eq!(throw(&mut world, &line(&["goblin", "target"]), &third), CommandOutcome::Queued);
        assert_eq!(cancel_item_gesture(&mut world, third.reply.as_ref().unwrap()), Ok(()));
        world.resource_mut::<ambition_time::SimTick>().0 += 60;
        advance_item_gestures(&mut world);
        assert!(world.get::<HeldItem>(goblin).is_some(), "the cancelled throw let go of nothing");
    }

    /// A body with none of an item cannot draw it, and the refusal changes
    /// nothing.
    #[test]
    fn a_draw_from_empty_goods_is_refused_and_changes_nothing() {
        let (mut world, goblin) = world_with_a_goblin();
        let context = CommandContext { room: None, reply: None };
        assert!(matches!(draw(&mut world, &line(&["goblin", "bomb"]), &context), CommandOutcome::Refused(_)));
        assert!(world.get::<ItemGesture>(goblin).is_none());
        assert_eq!(party_bombs(&world), 3, "a refused draw does not take the party's bomb either");
    }

    /// A stow puts the object back into the goods it came from.
    #[test]
    fn a_stowed_object_goes_back_into_the_goods() {
        let (mut world, goblin) = world_with_a_goblin();
        let context = CommandContext { room: None, reply: None };
        give(&mut world, &line(&["goblin", "bomb", "1"]), &context);
        draw(&mut world, &line(&["goblin", "bomb"]), &context);
        world.resource_mut::<ambition_time::SimTick>().0 = 60;
        advance_item_gestures(&mut world);
        assert_eq!(stow(&mut world, &line(&["goblin"]), &context), CommandOutcome::Done);
        let bomb = ambition_items::test_item("bomb");
        assert_eq!(world.get::<BodyInventory>(goblin).map(|goods| goods.count(bomb)), Some(1));
        assert!(world.get::<HeldItem>(goblin).is_none());
        assert_eq!(world.query::<&GroundItem>().iter(&world).count(), 0, "the object ended");
    }
}
