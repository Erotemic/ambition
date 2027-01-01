//! Set pieces: the props of a live room that a scene moves, blinks or hides.
//!
//! A stage panel goes up, a curtain opens, a row of bulbs flashes. The prop
//! stays authored art; what a scene did to it is state on its room's root
//! ([`RoomSetPieces`]), so a rewind of the room puts the panel back where it
//! was. The renderer reads the offset, angle, and visibility for each name.
//!
//! The clocks are the room's: a held room holds its set pieces.

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Motion<const N: usize> {
    from: [f32; N],
    pub(super) to: [f32; N],
    seconds: f32,
    elapsed: f32,
}

impl<const N: usize> Default for Motion<N> {
    fn default() -> Self {
        Self { from: [0.0; N], to: [0.0; N], seconds: 0.0, elapsed: 0.0 }
    }
}

impl<const N: usize> Motion<N> {
    pub(super) fn sample(&self) -> [f32; N] {
        if self.elapsed >= self.seconds {
            return self.to;
        }
        let t = self.elapsed / self.seconds;
        let eased = t * t * (3.0 - 2.0 * t);
        std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * eased)
    }

    pub(super) fn start(&mut self, from: [f32; N], to: [f32; N], seconds: f32) {
        *self = Self { from, to, seconds: seconds.max(0.0), elapsed: 0.0 };
    }

    pub(super) fn moving(&self) -> bool {
        self.elapsed < self.seconds
    }

    pub(super) fn advance(&mut self, dt: f32) {
        if self.moving() {
            self.elapsed = (self.elapsed + dt).min(self.seconds);
        }
    }

    pub(super) fn values(&self) -> impl Iterator<Item = f32> {
        self.from.into_iter().chain(self.to).chain([self.seconds, self.elapsed])
    }
}

/// What scenes did to the props of one name in a live room.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetPiece {
    /// The prop name. All props with this name in the room move together.
    pub name: String,
    translation: Motion<2>,
    repeat: [f32; 2],
    rotation: Motion<1>,
    clip: Option<(String, f32, f32)>,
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
        let offset = self.translation.sample();
        std::array::from_fn(|i| {
            let repeat = self.repeat[i];
            if repeat > 0.0 { offset[i].rem_euclid(repeat) } else { offset[i] }
        })
    }

    /// The clockwise angle from the authored pose, in degrees.
    pub fn angle(&self) -> f32 {
        self.rotation.sample()[0]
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
        self.translation.start(self.offset(), to, seconds);
        self.repeat = [0.0, 0.0];
    }

    /// Move a repeating sprite by a distance. Wrap its visible offset at the pitch.
    fn scroll(&mut self, axis: usize, distance: f32, pitch: f32, seconds: f32) {
        let mut repeat = [0.0, 0.0];
        repeat[axis] = pitch;
        let from = if self.repeat == repeat { self.translation.sample() } else { self.offset() };
        let mut to = from;
        to[axis] = distance;
        self.translation.start(from, to, seconds);
        self.repeat = repeat;
    }

    /// Turn from the current angle to an absolute angle.
    fn turn(&mut self, angle: f32, seconds: f32) {
        self.rotation.start([self.angle()], [angle], seconds);
    }

    /// Blink every `period` seconds for `seconds` (negative: until stopped;
    /// zero: stop now).
    pub fn blink(&mut self, period: f32, seconds: f32) {
        self.blink_period = period.max(0.0);
        self.blink_left = seconds;
        self.blink_clock = 0.0;
    }

    /// The current row and the fraction of its time that has passed.
    pub fn clip(&self) -> Option<(&str, f32)> {
        self.clip.as_ref().map(|(name, elapsed, duration)| (name.as_str(), if *duration == 0.0 { 0.0 } else { elapsed / duration }))
    }

    fn changing(&self) -> bool {
        self.translation.moving() || self.rotation.moving() || self.blinking() || self.clip.as_ref().is_some_and(|(_, _, duration)| *duration > 0.0)
    }

    /// Advance the clocks by `dt`. False when nothing moves or blinks.
    pub fn advance(&mut self, dt: f32) -> bool {
        let changing = self.changing();
        self.translation.advance(dt);
        self.rotation.advance(dt);
        if let Some((_, elapsed, duration)) = self.clip.as_mut().filter(|(_, _, duration)| *duration > 0.0) {
            *elapsed += dt;
            if *elapsed >= *duration {
                self.clip = None;
            }
        }
        if self.blinking() {
            self.blink_clock += dt;
            if self.blink_left > 0.0 {
                self.blink_left = (self.blink_left - dt).max(0.0);
            }
        }
        changing
    }

    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        let mut bytes = Vec::new();
        ambition_platformer2d_core::snapshot::put_str(&mut bytes, &self.name);
        for value in self.translation.values().chain(self.rotation.values()).chain(self.repeat)
            .chain([self.blink_period, self.blink_left, self.blink_clock])
        {
            bytes.extend_from_slice(&value.to_bits().to_le_bytes());
        }
        if let Some((name, elapsed, duration)) = &self.clip {
            ambition_platformer2d_core::snapshot::put_str(&mut bytes, name);
            bytes.extend_from_slice(&elapsed.to_bits().to_le_bytes());
            bytes.extend_from_slice(&duration.to_bits().to_le_bytes());
        }
        bytes.push(u8::from(self.hidden));
        ambition_platformer2d_core::snapshot::checksum_bytes(&bytes)
    }
}

/// The set pieces of one live room, on its root, sorted by name.
#[derive(bevy_ecs::component::Component, Clone, Debug, Default, PartialEq)]
pub struct RoomSetPieces {
    props: Vec<SetPiece>,
    pub sky: RoomSky,
}

/// Only the changes a scene asks for. The room retains its authored terrain.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomSky {
    pub theme: Option<String>,
    pub scroll: Option<i32>,
    fade: Motion<1>,
}

impl RoomSky {
    pub fn progress(&self) -> f32 {
        if self.fade.moving() { self.fade.sample()[0] } else { 1.0 }
    }

    pub fn select(&mut self, theme: &str, seconds: f32) {
        if self.theme.as_deref() != Some(theme) {
            self.theme = Some(theme.to_owned());
            self.fade.start([0.0], [1.0], seconds);
        }
    }

    pub fn metadata<'a>(&self, source: &'a super::RoomMetadata) -> std::borrow::Cow<'a, super::RoomMetadata> {
        let mut metadata = std::borrow::Cow::Borrowed(source);
        if let Some(theme) = &self.theme {
            let profile = &mut metadata.to_mut().visual_profile;
            profile.backdrop = Some(theme.clone());
            profile.backdrop_variant_index = None;
            profile.backdrop_layers = Default::default();
        }
        if let Some(scroll) = self.scroll {
            metadata.to_mut().visual_profile.sky_scroll_px_s = (scroll != 0).then_some(scroll);
        }
        metadata
    }
}

impl RoomSetPieces {
    /// The set piece of `name`, made at its authored place if it is new.
    pub fn piece_mut(&mut self, name: &str) -> &mut SetPiece {
        let at = match self.props.binary_search_by(|piece| piece.name.as_str().cmp(name)) {
            Ok(at) => at,
            Err(at) => {
                self.props.insert(at, SetPiece::new(name));
                at
            }
        };
        &mut self.props[at]
    }

    pub fn get(&self, name: &str) -> Option<&SetPiece> {
        self.props.binary_search_by(|piece| piece.name.as_str().cmp(name)).ok().map(|at| &self.props[at])
    }

    /// Advance every clock by `dt`. False when nothing moves or blinks.
    pub fn advance(&mut self, dt: f32) -> bool {
        let changing = self.sky.fade.moving();
        self.sky.fade.advance(dt);
        self.props.iter_mut().fold(changing, |moving, piece| piece.advance(dt) | moving)
    }

    pub fn probe(&self) -> u64 {
        let mut bytes = Vec::new();
        if let Some(theme) = &self.sky.theme {
            bytes.push(1);
            ambition_platformer2d_core::snapshot::put_str(&mut bytes, theme);
            for value in self.sky.fade.values() {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        if let Some(speed) = self.sky.scroll {
            bytes.push(2);
            bytes.extend_from_slice(&speed.to_le_bytes());
        }
        for piece in &self.props {
            bytes.extend_from_slice(&piece.probe().to_le_bytes());
        }
        ambition_platformer2d_core::snapshot::checksum_bytes(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restored_room_continues_its_own_sky_change() {
        let mut room = RoomSetPieces::default();
        room.sky.select("high", 2.);
        room.sky.scroll = Some(-90);
        room.advance(1.);
        let saved = room.clone();
        room.advance(1.);
        assert_ne!(saved.probe(), room.probe());
        assert_eq!(saved.sky.progress(), 0.5);
        let mut restored = saved;
        restored.advance(1.);
        assert_eq!(restored, room);
        let source = super::super::RoomMetadata::default();
        let view = restored.sky.metadata(&source);
        assert_eq!(view.visual_profile.backdrop.as_deref(), Some("high"));
        assert_eq!(view.visual_profile.sky_scroll_px_s, Some(-90));
        assert!(source.visual_profile.backdrop.is_none());
    }

    #[test]
    fn a_reversing_belt_starts_at_its_current_phase() {
        let mut piece = SetPiece::new("belt");
        piece.scroll(1, 48.0, 6.0, 1.0);
        piece.turn(160.0, 1.0);
        piece.advance(0.25);
        assert_eq!(piece.offset(), [0.0, 1.5]);
        assert_eq!(piece.angle(), 25.0);
        piece.scroll(1, 0.0, 6.0, 1.0);
        assert_eq!(piece.offset(), [0.0, 1.5]);
        piece.advance(0.5);
        assert_eq!(piece.offset(), [0.0, 3.75]);
        piece.advance(0.5);
        assert_eq!(piece.offset(), [0.0, 0.0]);
        assert_eq!(piece.angle(), 160.0);
        assert!(!piece.advance(0.1));
    }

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

use ambition_authored_logic::{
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
const ANGLE: ParamSpec = ParamSpec { name: "angle", kind: ParamKind::Number, summary: "the clockwise angle from the authored pose, in degrees" };
const AXIS: ParamSpec = ParamSpec { name: "axis", kind: ParamKind::Name, summary: "x for right or y for down" };
const DISTANCE: ParamSpec = ParamSpec { name: "distance", kind: ParamKind::Number, summary: "the offset along the axis, in room pixels" };
const PITCH: ParamSpec = ParamSpec { name: "pitch", kind: ParamKind::Number, summary: "the positive distance between repeats, in room pixels" };
const SHOWN: ParamSpec = ParamSpec { name: "shown", kind: ParamKind::Truth, summary: "whether the props are drawn" };

/// Publish the `set_piece` commands.
pub fn publish_set_piece_commands(app: &mut bevy_app::App) {
    use ambition_authored_logic::{
        ConditionDescriptor, ConditionId, ConditionOutcome, PublishCommand as _, PublishCondition as _, WhyNot,
    };
    app.publish_room_condition(
        ConditionDescriptor {
            id: ConditionId::new("room", "backdrop_is"),
            summary: "the current room has the specified backdrop",
            params: &[ParamSpec { name: "theme", kind: ParamKind::Name, summary: "backdrop recipe" }],
        },
        |_, _| ConditionOutcome::unanswerable("room.backdrop_is needs a live room"),
        |world, local, args| {
            let Some(theme) = args[0].as_name() else {
                return ConditionOutcome::unanswerable("room.backdrop_is needs a theme");
            };
            let selected = world.try_query_filtered::<(&LiveRoomInstance, &super::LiveRoomDefinition, Option<&RoomSetPieces>), With<RoomInstanceRoot>>()
                .is_some_and(|mut rooms| rooms.iter(world).any(|(room, definition, pieces)| {
                    let profile = &definition.spec().metadata.visual_profile;
                    *room == local && pieces.and_then(|pieces| pieces.sky.theme.as_deref())
                        .or(profile.backdrop.as_deref()).or(profile.parallax_theme.as_deref()) == Some(theme)
                }));
            ConditionOutcome::from_bool(selected, || WhyNot::new("room.backdrop_is", theme, "the room has a different backdrop"))
        },
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("room", "backdrop"),
            summary: "change the sky of this room over the given time",
            params: &[ParamSpec { name: "theme", kind: ParamKind::Name, summary: "backdrop recipe" }, SECONDS],
        },
        |world, args, context| {
            let (Some(theme), Some(seconds)) = (args[0].as_name(), number(&args[1])) else {
                return CommandOutcome::refused("room.backdrop needs a theme and a duration");
            };
            with_sky(world, context, |sky| sky.select(theme, seconds))
        },
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("room", "sky_scroll"),
            summary: "set the horizontal speed of the sky in this room",
            params: &[ParamSpec { name: "speed", kind: ParamKind::Number, summary: "pixels per second, positive to the right" }],
        },
        |world, args, context| {
            let Some(speed) = number(&args[0]) else {
                return CommandOutcome::refused("room.sky_scroll needs a finite speed");
            };
            with_sky(world, context, |sky| sky.scroll = Some(speed.round() as i32))
        },
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("set_piece", "play"),
            summary: "Play a row on the prop. A duration of zero holds the first frame.",
            params: &[NAME, ParamSpec { name: "row", kind: ParamKind::Name, summary: "the animation row" }, SECONDS],
        },
        play,
    );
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
            id: CommandId::new("set_piece", "turn"),
            summary: "rotate a room prop about its center",
            params: &[NAME, ANGLE, SECONDS],
        },
        turn,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("set_piece", "scroll"),
            summary: "move a repeating prop along one axis with a wrapped offset",
            params: &[NAME, AXIS, DISTANCE, PITCH, SECONDS],
        },
        scroll,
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

fn with_sky(world: &mut World, context: &CommandContext, change: impl FnOnce(&mut RoomSky)) -> CommandOutcome {
    let Some(root) = world.query_filtered::<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>()
        .iter(world).find_map(|(entity, room)| (Some(*room) == context.room).then_some(entity))
    else {
        return CommandOutcome::refused("the scene needs a live room");
    };
    let mut entity = world.entity_mut(root);
    let mut pieces = entity.entry::<RoomSetPieces>().or_default().into_mut();
    change(&mut pieces.sky);
    CommandOutcome::Done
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

fn turn(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(name), Some(angle), Some(seconds)) = (args[0].as_name(), number(&args[1]), number(&args[2])) else {
        return CommandOutcome::refused("`set_piece.turn` takes a name, a finite angle and finite seconds");
    };
    with_piece(world, context, name, |piece| piece.turn(angle, seconds))
}

fn scroll(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(name), Some(axis), Some(distance), Some(pitch), Some(seconds)) =
        (args[0].as_name(), args[1].as_name(), number(&args[2]), number(&args[3]), number(&args[4]))
    else {
        return CommandOutcome::refused("`set_piece.scroll` takes a name, an axis, a finite distance, pitch and seconds");
    };
    let axis = match axis {
        "x" => 0,
        "y" => 1,
        _ => return CommandOutcome::refused("a scroll axis is `x` or `y`"),
    };
    if pitch <= 0.0 {
        return CommandOutcome::refused("a scroll needs a pitch above zero");
    }
    with_piece(world, context, name, |piece| piece.scroll(axis, distance, pitch, seconds))
}

fn play(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(name), Some(row), Some(seconds)) = (args[0].as_name(), args[1].as_name(), number(&args[2])) else {
        return CommandOutcome::refused("Supply a name, an animation row and its duration.");
    };
    if seconds < 0.0 || row.is_empty() {
        return CommandOutcome::refused("The row needs a name and a duration of zero or more.");
    }
    with_piece(world, context, name, |piece| piece.clip = Some((row.to_owned(), 0.0, seconds)))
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
        if dt > 0.0 && (pieces.sky.fade.moving() || pieces.props.iter().any(SetPiece::changing)) {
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
