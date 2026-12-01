//! Set pieces: the props of a live room that a scene moves, blinks or hides.
//!
//! A stage panel goes up, a curtain opens, a row of bulbs flashes. The prop
//! stays authored art; what a scene did to it is state on its room's root
//! ([`RoomSetPieces`]), so a rewind of the room puts the panel back where it
//! was. The commands that change it are `set_piece.slide`, `set_piece.blink`
//! and `set_piece.show`. The renderer draws each prop of that name at
//! [`SetPiece::offset`], shown while [`SetPiece::shown`] holds.
//!
//! The clocks are the room's: a held room holds its set pieces.

/// What scenes did to the props of one name in a live room.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetPiece {
    /// The prop name. Every prop of the room with this name moves together.
    pub name: String,
    /// The offset from the authored place, in room pixels (+Y down), where
    /// the current slide began.
    pub from: [f32; 2],
    /// Where the current slide ends.
    pub to: [f32; 2],
    /// The slide's length in seconds. Zero is a cut.
    pub seconds: f32,
    /// Seconds since the slide began.
    pub elapsed: f32,
    /// Seconds between a blink's turns on and off. Zero: no blink.
    pub blink_period: f32,
    /// Seconds of blinking left. Negative: blink until it is stopped.
    pub blink_left: f32,
    /// Seconds since the blink began.
    pub blink_clock: f32,
    /// A scene hid it.
    pub hidden: bool,
}

impl SetPiece {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), ..Default::default() }
    }

    /// The offset from the authored place now, eased in and out.
    pub fn offset(&self) -> [f32; 2] {
        let t = if self.seconds <= 0.0 { 1.0 } else { (self.elapsed / self.seconds).clamp(0.0, 1.0) };
        let eased = t * t * (3.0 - 2.0 * t);
        [
            self.from[0] + (self.to[0] - self.from[0]) * eased,
            self.from[1] + (self.to[1] - self.from[1]) * eased,
        ]
    }

    /// Whether the prop is drawn now: not hidden, and in the on half of a
    /// blink.
    pub fn shown(&self) -> bool {
        !self.hidden && !(self.blinking() && (self.blink_clock / self.blink_period) as u64 % 2 == 1)
    }

    fn blinking(&self) -> bool {
        self.blink_period > 0.0 && self.blink_left != 0.0
    }

    /// Slide from where it is now to `to` over `seconds`.
    pub fn slide(&mut self, to: [f32; 2], seconds: f32) {
        self.from = self.offset();
        self.to = to;
        self.seconds = seconds.max(0.0);
        self.elapsed = 0.0;
    }

    /// Blink every `period` seconds for `seconds` (negative: until stopped;
    /// zero: stop now).
    pub fn blink(&mut self, period: f32, seconds: f32) {
        self.blink_period = period.max(0.0);
        self.blink_left = seconds;
        self.blink_clock = 0.0;
    }

    /// Advance the clocks by `dt`. False when nothing moves or blinks.
    pub fn advance(&mut self, dt: f32) -> bool {
        let mut moving = false;
        if self.elapsed < self.seconds {
            self.elapsed = (self.elapsed + dt).min(self.seconds);
            moving = true;
        }
        if self.blinking() {
            self.blink_clock += dt;
            if self.blink_left > 0.0 {
                self.blink_left = (self.blink_left - dt).max(0.0);
            }
            moving = true;
        }
        moving
    }

    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        let mut bytes = Vec::new();
        ambition_platformer2d_core::snapshot::put_str(&mut bytes, &self.name);
        for value in [self.from[0], self.from[1], self.to[0], self.to[1], self.seconds, self.elapsed,
            self.blink_period, self.blink_left, self.blink_clock]
        {
            bytes.extend_from_slice(&value.to_bits().to_le_bytes());
        }
        bytes.push(u8::from(self.hidden));
        ambition_platformer2d_core::snapshot::checksum_bytes(&bytes)
    }
}

/// The set pieces of one live room, on its root, sorted by name.
#[derive(bevy_ecs::component::Component, Clone, Debug, Default, PartialEq)]
pub struct RoomSetPieces(pub Vec<SetPiece>);

impl RoomSetPieces {
    /// The set piece of `name`, made at its authored place if it is new.
    pub fn piece_mut(&mut self, name: &str) -> &mut SetPiece {
        let at = match self.0.binary_search_by(|piece| piece.name.as_str().cmp(name)) {
            Ok(at) => at,
            Err(at) => {
                self.0.insert(at, SetPiece::new(name));
                at
            }
        };
        &mut self.0[at]
    }

    pub fn get(&self, name: &str) -> Option<&SetPiece> {
        self.0.binary_search_by(|piece| piece.name.as_str().cmp(name)).ok().map(|at| &self.0[at])
    }

    /// Advance every clock by `dt`. False when nothing moves or blinks.
    pub fn advance(&mut self, dt: f32) -> bool {
        self.0.iter_mut().fold(false, |moving, piece| piece.advance(dt) | moving)
    }

    pub fn probe(&self) -> u64 {
        let mut bytes = Vec::new();
        for piece in &self.0 {
            bytes.extend_from_slice(&piece.probe().to_le_bytes());
        }
        ambition_platformer2d_core::snapshot::checksum_bytes(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_eases_from_where_the_piece_is_and_a_blink_ends() {
        let mut pieces = RoomSetPieces::default();
        pieces.piece_mut("panel").slide([0.0, -200.0], 1.0);
        assert_eq!(pieces.get("panel").unwrap().offset(), [0.0, 0.0]);
        pieces.advance(0.5);
        assert_eq!(pieces.get("panel").unwrap().offset(), [0.0, -100.0]);
        pieces.piece_mut("panel").slide([0.0, 0.0], 0.0);
        assert_eq!(pieces.get("panel").unwrap().offset(), [0.0, 0.0], "a zero-second slide is a cut");

        let bulb = pieces.piece_mut("bulb");
        bulb.blink(0.25, 1.0);
        assert!(bulb.shown());
        bulb.advance(0.3);
        assert!(!bulb.shown(), "the second quarter second is off");
        bulb.advance(1.0);
        assert!(bulb.shown(), "the blink ended");
        assert!(!pieces.advance(0.1), "nothing moves");
    }
}

use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ParamKind, ParamSpec,
};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
use bevy_ecs::prelude::*;

const NAME: ParamSpec = ParamSpec { name: "name", kind: ParamKind::Name, summary: "the name of the room's props that move together" };
const DX: ParamSpec = ParamSpec { name: "dx", kind: ParamKind::Number, summary: "the offset right of the authored place, in room pixels" };
const DY: ParamSpec = ParamSpec { name: "dy", kind: ParamKind::Number, summary: "the offset down from the authored place, in room pixels" };
const SECONDS: ParamSpec = ParamSpec { name: "seconds", kind: ParamKind::Number, summary: "how long it takes, in seconds of the room" };
const PERIOD: ParamSpec = ParamSpec { name: "period", kind: ParamKind::Number, summary: "the seconds between turning on and off" };
const FOR: ParamSpec = ParamSpec { name: "seconds", kind: ParamKind::Number, summary: "how long it blinks: 0 stops it, a negative number blinks until stopped" };
const SHOWN: ParamSpec = ParamSpec { name: "shown", kind: ParamKind::Truth, summary: "whether the props are drawn" };

/// Publish the `set_piece` commands.
pub fn publish_set_piece_commands(app: &mut bevy_app::App) {
    use ambition_platformer2d_shared_tangle::authored_logic::PublishCommand as _;
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("set_piece", "slide"),
            summary: "slide the room's props of a name to an offset from their authored place, eased",
            params: &[NAME, DX, DY, SECONDS],
        },
        slide,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("set_piece", "blink"),
            summary: "turn the room's props of a name on and off, as stage lights flash",
            params: &[NAME, PERIOD, FOR],
        },
        blink,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("set_piece", "show"),
            summary: "draw or hide the room's props of a name",
            params: &[NAME, SHOWN],
        },
        show,
    );
}

/// The asking room's root, and whether its spec has props named `name`.
fn stage(world: &mut World, context: &CommandContext, name: &str) -> Result<Entity, CommandOutcome> {
    let Some(room) = context.room else {
        return Err(CommandOutcome::refused("a set piece is moved in a room; this was asked in none"));
    };
    let mut state: bevy_ecs::system::SystemState<(
        super::LiveRoomSpecs,
        Query<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>,
    )> = bevy_ecs::system::SystemState::new(world);
    let Ok((specs, roots)) = state.get(world) else {
        return Err(CommandOutcome::refused("the rooms cannot be read"));
    };
    let Some(root) = roots.iter().find(|(_, live)| **live == room).map(|(root, _)| root) else {
        return Err(CommandOutcome::refused("the asking room is no longer live"));
    };
    let named = specs
        .definition_in(room)
        .is_some_and(|definition| specs.rooms().spec(definition).props.iter().any(|prop| prop.name == name));
    if !named {
        return Err(CommandOutcome::refused(format!("the room has no prop named `{name}`")));
    }
    Ok(root)
}

fn with_piece(world: &mut World, context: &CommandContext, name: &str, change: impl FnOnce(&mut SetPiece)) -> CommandOutcome {
    let root = match stage(world, context, name) {
        Ok(root) => root,
        Err(refused) => return refused,
    };
    let mut entity = world.entity_mut(root);
    let mut pieces = entity.entry::<RoomSetPieces>().or_default().into_mut();
    change(pieces.piece_mut(name));
    CommandOutcome::Done
}

fn number(arg: &AuthoredArg) -> Option<f32> {
    arg.as_number().map(|n| n as f32).filter(|n| n.is_finite())
}

fn slide(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(name), Some(dx), Some(dy), Some(seconds)) = (args[0].as_name(), number(&args[1]), number(&args[2]), number(&args[3])) else {
        return CommandOutcome::refused("`set_piece.slide` takes a name, two finite offsets and finite seconds");
    };
    with_piece(world, context, name, |piece| piece.slide([dx, dy], seconds))
}

fn blink(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(name), Some(period), Some(seconds)) = (args[0].as_name(), number(&args[1]), number(&args[2])) else {
        return CommandOutcome::refused("`set_piece.blink` takes a name, a finite period and finite seconds");
    };
    if period <= 0.0 && seconds != 0.0 {
        return CommandOutcome::refused("a blink needs a period above zero");
    }
    with_piece(world, context, name, |piece| piece.blink(period, seconds))
}

fn show(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(name), AuthoredArg::Truth(shown)) = (args[0].as_name(), &args[1]) else {
        return CommandOutcome::refused("`set_piece.show` takes a name and a truth");
    };
    let shown = *shown;
    with_piece(world, context, name, |piece| piece.hidden = !shown)
}

/// Advance each live room's set pieces by its own pace.
pub fn advance_set_pieces(
    time: bevy_ecs::system::Res<ambition_time::WorldTime>,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    mut rooms: Query<(&LiveRoomInstance, &mut RoomSetPieces), With<RoomInstanceRoot>>,
) {
    for (room, mut pieces) in &mut rooms {
        let dt = time.sim_dt() * freeze.scale_in(Some(*room));
        // Written only while something moves, so a still stage is not a
        // change each tick.
        if pieces.0.iter().any(|piece| piece.clone().advance(dt)) {
            pieces.advance(dt);
        }
    }
}

/// The set-piece commands and clocks.
pub struct SetPiecePlugin;

impl bevy_app::Plugin for SetPiecePlugin {
    fn build(&self, app: &mut bevy_app::App) {
        use ambition_platformer2d_shared_tangle::schedule::{GameplaySimulationRoot, Platformer2dSimulationPhase, SimScheduleExt as _};
        publish_set_piece_commands(app);
        let sim = app.sim_schedule();
        app.add_systems(
            sim,
            advance_set_pieces
                .in_set(GameplaySimulationRoot)
                .after(Platformer2dSimulationPhase::CoreSimulation),
        );
    }
}
