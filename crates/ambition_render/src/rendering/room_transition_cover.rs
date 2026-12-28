//! How a room change looks: the cover that comes over the old room and lifts
//! off the new one.
//!
//! The engine owns the picture and the timing; a game owns the choice. A game
//! states its style in its `game_look` ([`TransitionLook`]), and in Rust it can
//! add a [`RoomTransitionStyles`] that picks a style for one room change, by
//! where it is from and where it goes. The game of the room that is entered
//! chooses. The default is a short fade to black. Built in: [`CoverStroke::Cut`], a
//! [`CoverStroke::Fade`] in any colour, and a [`CoverStroke::Wipe`] from any
//! side.
//!
//! The contract with whoever runs the transaction (Ambition's
//! `room_transition_presentation`, a demo's host):
//!
//! 1. [`spawn_room_transition_cover`] when the room change begins. The cover
//!    comes in over [`RoomTransitionStyle::cover`].
//! 2. Commit the room change only once [`RoomTransitionCover::is_opaque`]
//!    has held across a rendered frame: the change happens under a whole
//!    cover, whatever the style.
//! 3. [`RoomTransitionCover::lift`] when the new room is presentable, instead
//!    of despawning it. The cover goes over [`RoomTransitionStyle::reveal`]
//!    and despawns itself; gameplay may resume under it.
//!
//! [`PresentationCover`] (what is drawn under it is not in front of the
//! player) is on the cover only while it is opaque.

use std::sync::Arc;
use std::time::Duration;

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::gameplay_presentation::PresentationCover;
use ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef;
use ambition_platformer2d_world::game_look::{look_of_mode, Look, TransitionLook, WipeFrom};
use ambition_platformer2d_world::rooms::RoomSet;
use ambition_platformer2d_world::scoped_rules::{ActiveRoom, DeclaredRules};

/// The z of the cover: over the game and its HUD, under a loading screen's
/// foreground.
pub const ROOM_TRANSITION_COVER_Z: i32 = 900;

/// How a cover comes in or goes out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CoverStroke {
    /// At once.
    Cut,
    /// Its opacity, over `duration`.
    Fade { duration: Duration, ease: CoverEase },
    /// It slides in from `from` (and out toward the far side), over `duration`.
    Wipe { duration: Duration, from: WipeSide, ease: CoverEase },
}

impl CoverStroke {
    pub const fn fade(millis: u64) -> Self {
        Self::Fade { duration: Duration::from_millis(millis), ease: CoverEase::Smooth }
    }

    pub const fn wipe(millis: u64, from: WipeSide) -> Self {
        Self::Wipe { duration: Duration::from_millis(millis), from, ease: CoverEase::Smooth }
    }

    pub fn duration(&self) -> Duration {
        match *self {
            Self::Cut => Duration::ZERO,
            Self::Fade { duration, .. } | Self::Wipe { duration, .. } => duration,
        }
    }

    fn ease(&self) -> CoverEase {
        match *self {
            Self::Cut => CoverEase::Linear,
            Self::Fade { ease, .. } | Self::Wipe { ease, .. } => ease,
        }
    }
}

/// The side a wipe comes in from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WipeSide {
    Left,
    Right,
    Top,
    Bottom,
}

/// How a stroke's progress goes over its time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CoverEase {
    Linear,
    /// Slow at both ends.
    #[default]
    Smooth,
    /// Slow at the start.
    In,
    /// Slow at the end.
    Out,
}

impl CoverEase {
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::Smooth => t * t * (3.0 - 2.0 * t),
            Self::In => t * t,
            Self::Out => 1.0 - (1.0 - t) * (1.0 - t),
        }
    }
}

/// How one room change looks: the cover's colour, how it comes over the old
/// room, and how it lifts off the new one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomTransitionStyle {
    pub colour: Color,
    pub cover: CoverStroke,
    pub reveal: CoverStroke,
    /// The cover is the last picture of the view (`held_frame`), and `colour`
    /// is what the cover is where the device cannot hold one.
    pub held: bool,
}

impl RoomTransitionStyle {
    /// No cut: the last picture stays until the new room is drawn, and goes
    /// over into it in `reveal_ms`. Where the device cannot hold a picture
    /// this is [`Self::without_hold`].
    pub const fn hold(fallback: Color, reveal_ms: u64) -> Self {
        Self { colour: fallback, cover: CoverStroke::Cut, reveal: CoverStroke::fade(reveal_ms), held: true }
    }

    /// The style for a device that cannot hold a picture: a short fade.
    pub const fn without_hold(self) -> Self {
        if self.held { Self::fade(self.colour, 90, 160) } else { self }
    }

    /// The default: a quick fade to black and a slightly slower fade back.
    pub const fn fade_to_black() -> Self {
        Self::fade(Color::BLACK, 180, 260)
    }

    /// A fade to `colour` over `out_ms`, and back over `in_ms`.
    pub const fn fade(colour: Color, out_ms: u64, in_ms: u64) -> Self {
        Self { colour, cover: CoverStroke::fade(out_ms), reveal: CoverStroke::fade(in_ms), held: false }
    }

    /// No animation: the cover is there at once and gone at once.
    pub const fn cut(colour: Color) -> Self {
        Self { colour, cover: CoverStroke::Cut, reveal: CoverStroke::Cut, held: false }
    }

    /// A wipe of `colour` in from `from` and off toward the far side.
    pub const fn wipe(colour: Color, from: WipeSide, millis: u64) -> Self {
        Self { colour, cover: CoverStroke::wipe(millis, from), reveal: CoverStroke::wipe(millis, from), held: false }
    }
}

impl Default for RoomTransitionStyle {
    fn default() -> Self {
        Self::fade_to_black()
    }
}

/// One room change, as a style resolver sees it.
#[derive(Clone, Copy, Debug)]
pub struct RoomTransitionStyleQuery<'a> {
    pub source_room: &'a str,
    pub target_room: &'a str,
}

impl From<TransitionLook> for RoomTransitionStyle {
    fn from(look: TransitionLook) -> Self {
        let colour = |[r, g, b]: [f32; 3]| Color::srgb(r, g, b);
        let millis = |seconds: f32| (seconds * 1000.0).round() as u64;
        match look {
            TransitionLook::Fade { color, out_s, in_s } => Self::fade(colour(color), millis(out_s), millis(in_s)),
            TransitionLook::Cut { color } => Self::cut(colour(color)),
            TransitionLook::Wipe { color, from, seconds } => {
                let from = match from {
                    WipeFrom::Left => WipeSide::Left,
                    WipeFrom::Right => WipeSide::Right,
                    WipeFrom::Top => WipeSide::Top,
                    WipeFrom::Bottom => WipeSide::Bottom,
                };
                Self::wipe(colour(color), from, millis(seconds))
            }
        }
    }
}

/// A game's own choice for one room change (a pipe that irises, a dream that
/// fades to white), or `None` for the style of its `game_look`. A game states
/// it for its rooms as [`DeclaredRules`].
#[derive(Clone)]
pub struct RoomTransitionStyles(Arc<dyn Fn(RoomTransitionStyleQuery<'_>) -> Option<RoomTransitionStyle> + Send + Sync>);

impl RoomTransitionStyles {
    pub fn new(resolver: impl Fn(RoomTransitionStyleQuery<'_>) -> Option<RoomTransitionStyle> + Send + Sync + 'static) -> Self {
        Self(Arc::new(resolver))
    }

    pub fn resolve(&self, source_room: &str, target_room: &str) -> Option<RoomTransitionStyle> {
        (self.0)(RoomTransitionStyleQuery { source_room, target_room })
    }
}

impl std::fmt::Debug for RoomTransitionStyles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RoomTransitionStyles(..)")
    }
}

/// How each game covers the entry to one of its rooms.
#[derive(bevy::ecs::system::SystemParam)]
pub struct RoomTransitionLooks<'w, 's> {
    chosen: Option<Res<'w, DeclaredRules<RoomTransitionStyles>>>,
    look: Look<'w, 's, TransitionLook>,
    stated: Option<Res<'w, DeclaredRules<TransitionLook>>>,
    rooms: Option<SessionWorldRef<'w, 's, RoomSet>>,
}

impl RoomTransitionLooks<'_, '_> {
    /// The style of the room change from `source_room` to `target_room`: what
    /// the game of the target room chooses, else its look, else the default.
    pub fn of_change(&self, source_room: &str, target_room: &str) -> RoomTransitionStyle {
        let target = self.rooms.as_ref().and_then(|rooms| rooms.definition_by_id(target_room).map(|room| (rooms, room)));
        let mode = target.as_ref().and_then(|(rooms, room)| rooms.spec(room).metadata.mode.as_deref());
        self.chosen
            .as_deref()
            .and_then(|chosen| chosen.governing(ActiveRoom::live(mode)))
            .and_then(|chosen| chosen.resolve(source_room, target_room))
            .unwrap_or_else(|| look_of_mode(self.stated.as_deref(), mode).into())
    }

    /// The style in which the first room of a session comes in.
    pub fn of_first_room(&self) -> RoomTransitionStyle {
        self.look.of_room(None).into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum CoverPhase {
    /// Coming in: how far (0..1).
    Covering(f32),
    Covered,
    /// Going out: how far (0..1).
    Revealing(f32),
}

/// A room change's cover. Its owner tags it with the transaction's
/// `sequence`.
#[derive(Component, Clone, Copy, Debug)]
pub struct RoomTransitionCover {
    pub sequence: u64,
    style: RoomTransitionStyle,
    phase: CoverPhase,
}

impl RoomTransitionCover {
    /// Whether the cover hides the whole frame: the room may change under it.
    pub fn is_opaque(&self) -> bool {
        self.phase == CoverPhase::Covered
    }

    /// Whether it is going out (its transaction is over).
    pub fn is_lifting(&self) -> bool {
        matches!(self.phase, CoverPhase::Revealing(_))
    }

    /// Whether its picture is the view's last one, held.
    pub fn holds(&self) -> bool {
        self.style.held
    }

    /// Start going out; it despawns itself when it is gone.
    pub fn lift(&mut self) {
        if !self.is_lifting() {
            self.phase = if self.style.reveal == CoverStroke::Cut { CoverPhase::Revealing(1.0) } else { CoverPhase::Revealing(0.0) };
        }
    }

    /// How much of the frame it hides, 0..1 (a fade's opacity, a wipe's reach).
    pub fn coverage(&self) -> f32 {
        match self.phase {
            CoverPhase::Covering(t) => self.style.cover.ease().apply(t),
            CoverPhase::Covered => 1.0,
            CoverPhase::Revealing(t) => 1.0 - self.style.reveal.ease().apply(t),
        }
    }
}

/// Spawn the cover of room change `sequence` in `style`. `from_coverage` is
/// how much of the frame is already hidden (a cover that was still going out
/// when the next room change began), so it does not pop.
pub fn spawn_room_transition_cover(commands: &mut Commands, sequence: u64, style: RoomTransitionStyle, from_coverage: f32) -> Entity {
    let phase = match style.cover {
        CoverStroke::Cut => CoverPhase::Covered,
        _ if from_coverage >= 1.0 => CoverPhase::Covered,
        _ => CoverPhase::Covering(inverse_ease(style.cover.ease(), from_coverage.clamp(0.0, 1.0))),
    };
    spawn_cover(commands, RoomTransitionCover { sequence, style, phase })
}

/// A whole cover that is going out now, in `style`'s reveal: for a frame
/// hidden some other way (a first room's cover) to lift in the game's look.
/// It belongs to no room change.
pub fn spawn_lifting_cover(commands: &mut Commands, style: RoomTransitionStyle) -> Entity {
    let mut cover = RoomTransitionCover { sequence: u64::MAX, style, phase: CoverPhase::Covered };
    cover.lift();
    spawn_cover(commands, cover)
}

/// The animated fill inside a cover container.
#[derive(Component)]
pub struct RoomTransitionStroke;

fn spawn_cover(commands: &mut Commands, cover: RoomTransitionCover) -> Entity {
    let sequence = cover.sequence;
    let mut entity = commands.spawn((
        cover,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            overflow: Overflow::clip(),
            ..default()
        },
        GlobalZIndex(ROOM_TRANSITION_COVER_Z),
        Name::new(format!("room transition cover {sequence}")),
    ));
    if cover.is_opaque() {
        entity.insert(PresentationCover);
    }
    entity.with_children(|children| {
        children.spawn((RoomTransitionStroke, cover_node(&cover), BackgroundColor(cover_colour(&cover))));
    });
    entity.id()
}

/// The coverage left, put back as a stroke's time: the `t` whose eased value
/// is `coverage` (bisection; the eases are monotonic).
fn inverse_ease(ease: CoverEase, coverage: f32) -> f32 {
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..20 {
        let mid = 0.5 * (lo + hi);
        if ease.apply(mid) < coverage {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

fn cover_colour(cover: &RoomTransitionCover) -> Color {
    if cover.style.held {
        return Color::NONE;
    }
    let stroke = match cover.phase {
        CoverPhase::Revealing(_) => cover.style.reveal,
        _ => cover.style.cover,
    };
    match stroke {
        CoverStroke::Fade { .. } => cover.style.colour.with_alpha(cover.style.colour.alpha() * cover.coverage()),
        _ => cover.style.colour,
    }
}

fn cover_node(cover: &RoomTransitionCover) -> Node {
    let full = Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
    let (stroke, going_out) = match cover.phase {
        CoverPhase::Revealing(_) => (cover.style.reveal, true),
        _ => (cover.style.cover, false),
    };
    let CoverStroke::Wipe { from, .. } = stroke else {
        return full;
    };
    // Coming in, the cover grows from `from`; going out, it leaves toward
    // the far side, so it is anchored there.
    let reach = Val::Percent(100.0 * cover.coverage());
    let anchored_far = going_out;
    match (from, anchored_far) {
        (WipeSide::Left, false) | (WipeSide::Right, true) => Node { left: Val::Px(0.0), width: reach, ..full },
        (WipeSide::Right, false) | (WipeSide::Left, true) => Node { right: Val::Px(0.0), width: reach, ..full },
        (WipeSide::Top, false) | (WipeSide::Bottom, true) => Node { top: Val::Px(0.0), height: reach, ..full },
        (WipeSide::Bottom, false) | (WipeSide::Top, true) => Node { bottom: Val::Px(0.0), height: reach, ..full },
    }
}

/// Advance every cover by real time: coming in, held, going out and gone.
pub fn animate_room_transition_covers(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut covers: Query<(Entity, &mut RoomTransitionCover, &Children, Has<PresentationCover>)>,
    mut strokes: Query<(&mut Node, &mut BackgroundColor), With<RoomTransitionStroke>>,
) {
    let dt = time.delta_secs();
    for (entity, mut cover, children, marked) in &mut covers {
        let step = |stroke: CoverStroke, t: f32| {
            let secs = stroke.duration().as_secs_f32();
            if secs <= 0.0 { 1.0 } else { (t + dt / secs).min(1.0) }
        };
        cover.phase = match cover.phase {
            CoverPhase::Covering(t) => match step(cover.style.cover, t) {
                t if t >= 1.0 => CoverPhase::Covered,
                t => CoverPhase::Covering(t),
            },
            CoverPhase::Covered => CoverPhase::Covered,
            CoverPhase::Revealing(t) if t >= 1.0 => {
                commands.entity(entity).despawn();
                continue;
            }
            CoverPhase::Revealing(t) => CoverPhase::Revealing(step(cover.style.reveal, t)),
        };
        if cover.is_opaque() != marked {
            if cover.is_opaque() {
                commands.entity(entity).insert(PresentationCover);
            } else {
                commands.entity(entity).remove::<PresentationCover>();
            }
        }
        for child in children {
            if let Ok((mut node, mut colour)) = strokes.get_mut(*child) {
                *node = cover_node(&cover);
                colour.0 = cover_colour(&cover);
            }
        }
    }
}

/// Where the covers are advanced. A cover's owner reads them after it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RoomTransitionCoverAnimationSet;

/// The cover's animation.
pub struct RoomTransitionCoverPlugin;

impl Plugin for RoomTransitionCoverPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, animate_room_transition_covers.in_set(RoomTransitionCoverAnimationSet));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover(style: RoomTransitionStyle) -> RoomTransitionCover {
        RoomTransitionCover { sequence: 1, style, phase: CoverPhase::Covering(0.0) }
    }

    #[test]
    fn a_wipe_keeps_its_view_container_through_cover_and_reveal() {
        let mut app = App::new();
        let mut time = Time::<Real>::default();
        time.advance_by(Duration::from_millis(50));
        app.insert_resource(time);
        app.add_systems(Update, animate_room_transition_covers);
        let root = {
            let mut commands = app.world_mut().commands();
            spawn_room_transition_cover(&mut commands, 1,
                RoomTransitionStyle::wipe(Color::BLACK, WipeSide::Left, 100), 0.0)
        };
        app.world_mut().flush();
        let region = Node { left: Val::Px(400.0), top: Val::Px(20.0),
            width: Val::Px(400.0), height: Val::Px(700.0), overflow: Overflow::clip(),
            ..default() };
        app.world_mut().entity_mut(root).insert(region.clone());
        app.update();
        assert_eq!(app.world().get::<Node>(root).unwrap(), &region);
        let stroke = app.world().get::<Children>(root).unwrap()[0];
        assert!(matches!(app.world().get::<Node>(stroke).unwrap().width,
            Val::Percent(width) if width > 0.0 && width < 100.0));
        app.update();
        assert!(app.world().get::<RoomTransitionCover>(root).unwrap().is_opaque());
        app.world_mut().get_mut::<RoomTransitionCover>(root).unwrap().lift();
        app.update();
        assert_eq!(app.world().get::<Node>(root).unwrap(), &region);
        assert!(matches!(app.world().get::<Node>(stroke).unwrap().width,
            Val::Percent(width) if width > 0.0 && width < 100.0));
        app.update();
        app.update();
        assert!(app.world().get_entity(root).is_err());
        assert!(app.world().get_entity(stroke).is_err());
    }

    #[test]
    fn a_fade_hides_the_frame_only_at_its_end() {
        let mut c = cover(RoomTransitionStyle::fade_to_black());
        assert!(!c.is_opaque() && c.coverage() == 0.0);
        c.phase = CoverPhase::Covering(0.5);
        assert!(!c.is_opaque() && c.coverage() > 0.0 && c.coverage() < 1.0);
        c.phase = CoverPhase::Covered;
        assert!(c.is_opaque());
        c.lift();
        assert!(c.is_lifting() && !c.is_opaque() && c.coverage() == 1.0);
    }

    #[test]
    fn a_cut_lifts_at_once() {
        let mut c = cover(RoomTransitionStyle::cut(Color::BLACK));
        c.phase = CoverPhase::Covered;
        c.lift();
        assert_eq!(c.coverage(), 0.0);
    }

    /// A game that states no look has the quick fade to black.
    #[test]
    fn the_default_look_is_the_default_style() {
        let (look, style) = (RoomTransitionStyle::from(TransitionLook::default()), RoomTransitionStyle::default());
        assert_eq!((look.cover, look.reveal, look.held), (style.cover, style.reveal, style.held));
        assert_eq!(look.colour.to_srgba(), style.colour.to_srgba());
    }

    /// The game of the room that is entered chooses how it is covered, and
    /// the rooms of another game keep their own look.
    #[test]
    fn the_game_of_the_target_room_chooses_the_cover() {
        use ambition_platformer2d_core as ae;
        use ambition_platformer2d_world::rooms::{insert_room_set, RoomSpec};
        use ambition_platformer2d_world::scoped_rules::{DeclareRulesExt, RulesScope};
        let mut app = App::new();
        let room = |id: &str, mode: Option<&str>| {
            let mut spec = RoomSpec::new(id, ae::World::new(id, ae::Vec2::splat(640.0), ae::Vec2::ZERO, Vec::new()));
            spec.metadata.mode = mode.map(str::to_owned);
            spec
        };
        let rooms = vec![room("hub", None), room("dream", None), room("level", Some("guest")), room("other", Some("plain"))];
        insert_room_set(app.world_mut(), RoomSet::from_parts_or_panic("hub", rooms, Vec::new()));
        let white = RoomTransitionStyle::fade(Color::WHITE, 400, 600);
        app.declare_rules(RulesScope::UntaggedRooms, RoomTransitionStyles::new(move |q| (q.target_room == "dream").then_some(white)));
        app.declare_rules(RulesScope::Mode("guest"), TransitionLook::Cut { color: [1.0, 0.0, 0.0] });
        app.add_systems(Update, move |looks: RoomTransitionLooks| {
            let fade = RoomTransitionStyle::from(TransitionLook::default());
            assert_eq!(looks.of_change("hub", "dream"), white);
            assert_eq!(looks.of_change("dream", "hub"), fade);
            assert_eq!(looks.of_change("hub", "level"), RoomTransitionStyle::cut(Color::srgb(1.0, 0.0, 0.0)));
            assert_eq!(looks.of_change("level", "other"), fade);
        });
        app.update();
    }

    #[test]
    fn a_cover_that_starts_part_way_does_not_pop() {
        for ease in [CoverEase::Linear, CoverEase::Smooth, CoverEase::In, CoverEase::Out] {
            let t = inverse_ease(ease, 0.4);
            assert!((ease.apply(t) - 0.4).abs() < 1e-3, "{ease:?}");
        }
    }
}
