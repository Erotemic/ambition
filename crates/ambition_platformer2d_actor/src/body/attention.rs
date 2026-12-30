//! Who a body attends to, and how it turns to them.
//!
//! Each kind of talk says who attends to whom ([`AttentionClaims`]), and
//! [`turn_to_attention`] is the one system that turns bodies for it. How a body
//! turns is a matter of its posture ([`Stance`]): one that stands turns whole,
//! one on a stool turns on the seat, one in a chair with a back keeps its side.
//!
//! [`Attention`] is derived each tick. [`TurnedAside`] is the memory of where
//! the body looked before, and is rollback state.

use ambition_characters::actor::character_catalog::InTalk;
use ambition_characters::actor::{BodyCombat, BodyHealth, CharacterForm};
use ambition_characters::brain::{face_toward, Brain, StateMachineCfg, STAND_TURN_MAX_HALF_WIDTH};
use ambition_characters::control::{ActorControl, ControlHold, ControlHolds, DrivingParticipant};
use ambition_combat::components::ActorDisposition;
use ambition_platformer2d_core::{AccelerationFrame, BodyKinematics, Vec2, DEFAULT_GRAVITY_DIR};
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_sprite_sheet::character::Posture;
use bevy::prelude::*;

use super::direction::Posed;

/// Who asks a body to attend. The order is the priority: the first wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AttentionSource {
    Conversation,
    Scene,
    Overheard,
    Gathering,
    Life,
}

/// Who this body attends to now.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Attention {
    pub to: Entity,
    pub at: Vec2,
    pub source: AttentionSource,
}

/// What each talk asks of each body on this tick. A source adds its claims before
/// [`BodyStep::Attention`](super::BodyStep::Attention), which takes them all.
#[derive(Resource, Clone, Debug, Default)]
pub struct AttentionClaims(Vec<(Entity, Attention)>);

impl AttentionClaims {
    /// `body` attends to `to`, which is at `at`.
    pub fn claim(&mut self, body: Entity, to: Entity, at: Vec2, source: AttentionSource) {
        if body != to {
            self.0.push((body, Attention { to, at, source }));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The claim of `body` that wins. The first of two from one kind of talk.
    fn of(&self, body: Entity) -> Option<Attention> {
        self.0.iter().filter(|(who, _)| *who == body).map(|(_, claim)| *claim).min_by_key(|claim| claim.source)
    }
}

/// A script turned this body (`actor.face`). It keeps that side until the
/// conversation or the cutscene that holds it lets go. Rollback state.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct FacedByScript(pub(crate) ControlHold);

/// Turn `body` for a script. In a conversation the body turns back after it, as
/// for every talk; a cutscene leaves it as it stands.
pub fn face_by_script(world: &mut World, body: Entity, facing: f32, tick: u64) {
    let held_by = |world: &World, hold| world.get::<ControlHolds>(body).is_some_and(|holds| holds.holds(hold));
    let (talks, staged) = (held_by(world, ControlHold::Conversation), held_by(world, ControlHold::Cutscene));
    let posture = Stance::of(world.get::<Stance>(body), world.get::<Posed>(body)).posture;
    let Some(mut kin) = world.get_mut::<BodyKinematics>(body) else { return };
    let rest = std::mem::replace(&mut kin.facing, facing);
    let mut entity = world.entity_mut(body);
    if talks || staged {
        entity.insert(FacedByScript(if staged { ControlHold::Cutscene } else { ControlHold::Conversation }));
    }
    if talks && !staged && rest != facing && !entity.contains::<TurnedAside>() {
        entity.insert(TurnedAside { rest, posture, since: Some(tick) });
    }
}

/// How a body turns to a partner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turning {
    /// The whole body turns.
    Whole,
    /// What it sits or lies on, or what it does, keeps its side.
    Fixed,
}

/// The posture of a body on furniture or at a task, and how it turns there. The
/// owner of the seat or the task derives it each tick. A body with none stands,
/// or holds the row of its [`Posed`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stance {
    pub posture: Posture,
    pub turning: Turning,
}

impl Stance {
    pub const STANDS: Self = Self { posture: Posture::Standing, turning: Turning::Whole };

    /// The one answer for every kind of talk.
    pub fn of(stated: Option<&Self>, posed: Option<&Posed>) -> Self {
        match posed {
            // A scene that poses a body also says which way it looks.
            Some(posed) => Self { posture: Posture::of_row(&posed.row).unwrap_or(Posture::Standing), turning: Turning::Fixed },
            None => stated.copied().unwrap_or(Self::STANDS),
        }
    }
}

/// A body that attention turned: where it looked before, and since when nobody
/// has asked for its attention.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct TurnedAside {
    rest: f32,
    posture: Posture,
    since: Option<u64>,
}

impl TurnedAside {
    pub fn probe(&self) -> u64 {
        ambition_platformer2d_core::snapshot::checksum_bytes(format!("{self:?}").as_bytes())
    }
}

/// How long a body looks on after a talk, in ticks: two who stop talking do not
/// both look away in the same frame.
const LOOKS_ON_TICKS: u64 = 90;

/// Turn each body to the one it attends to, and back when the talk is over.
///
/// A body that moves, fights, is hurt or is dead keeps its own facing, and one
/// that a player drives turns only in a conversation and in a scene that holds it.
#[allow(clippy::type_complexity)]
pub fn turn_to_attention(
    mut commands: Commands,
    tick: Res<ambition_time::SimTick>,
    mut claims: ResMut<AttentionClaims>,
    mut bodies: Query<(
        Entity,
        &mut BodyKinematics,
        (Option<&BodyHealth>, Option<&BodyCombat>, Option<&ActorDisposition>),
        Option<&ResolvedMotionFrame>,
        (Option<&Stance>, Option<&Posed>, Option<&FacedByScript>, Option<&CharacterForm>),
        (Has<DrivingParticipant>, Option<&ControlHolds>),
        Option<&mut Attention>,
        Option<&mut TurnedAside>,
    )>,
    attending: Query<Entity, Or<(With<Attention>, With<TurnedAside>, With<FacedByScript>)>>,
    cast: ambition_characters::session_cast::SessionCast,
) {
    let mut asked: Vec<Entity> = claims.0.iter().map(|(body, _)| *body).chain(&attending).collect();
    asked.sort_unstable();
    asked.dedup();
    for body in asked {
        let Ok((_, mut kin, (health, combat, disposition), frame, (stance, posed, scripted, form), (driven, holds), attention, turned)) = bodies.get_mut(body) else {
            continue;
        };
        let at_peace = health.is_none_or(|health| health.alive())
            && !combat.is_some_and(|combat| combat.is_knocked() || combat.recently_struck())
            && !disposition.is_some_and(|disposition| disposition.is_hostile());
        let (talks, staged) = holds.map_or((false, false), |holds| (holds.holds(ControlHold::Conversation), holds.holds(ControlHold::Cutscene)));
        let fixed = scripted.is_some_and(|face| holds.is_some_and(|holds| holds.holds(face.0)));
        if scripted.is_some() && !fixed {
            commands.entity(body).remove::<FacedByScript>();
        }
        let mut stance = Stance::of(stance, posed);
        let keeps_side = || form.and_then(|form| Some(cast.get()?.get(form.id())?.in_talk == InTalk::KeepsSide)).unwrap_or(false);
        if fixed || !driven && stance == Stance::STANDS && keeps_side() {
            stance.turning = Turning::Fixed;
        }
        let still = kin.vel.length_squared() <= 1.0;
        let claim = claims.of(body)
            .filter(|claim| at_peace && stance.posture != Posture::Asleep && (!driven || claim.source == AttentionSource::Conversation || staged && claim.source == AttentionSource::Scene));
        match (claim, attention) {
            (Some(claim), Some(mut attention)) => {
                attention.set_if_neq(claim);
            }
            (Some(claim), None) => {
                commands.entity(body).insert(claim);
            }
            (None, Some(_)) => {
                commands.entity(body).remove::<Attention>();
            }
            (None, None) => {}
        }
        // A body that went away, sat down or was taken over has a side of its own, and
        // so has one that a cutscene holds.
        let left = !still || !at_peace || driven || staged || turned.as_deref().is_some_and(|turned| turned.posture != stance.posture);
        let Some(claim) = claim else {
            // A body that a conversation still holds waits as it is.
            if talks && !left {
                continue;
            }
            if let Some(mut turned) = turned {
                let since = *turned.since.get_or_insert(tick.0);
                if !left && tick.0.saturating_sub(since) < LOOKS_ON_TICKS {
                    continue;
                }
                if !left && stance.turning == Turning::Whole {
                    kin.facing = turned.rest;
                }
                commands.entity(body).remove::<TurnedAside>();
            }
            continue;
        };
        let mut turned = turned;
        if let Some(turned) = turned.as_mut().filter(|turned| !left && turned.since.is_some()) {
            turned.since = None;
        }
        let half_width = kin.half_extent().x;
        if !still || stance.turning == Turning::Fixed || half_width > STAND_TURN_MAX_HALF_WIDTH {
            continue;
        }
        let side = frame.map_or_else(|| AccelerationFrame::new(DEFAULT_GRAVITY_DIR), ResolvedMotionFrame::basis).side;
        let facing = face_toward(kin.facing, (claim.at - kin.pos).dot(side), MIN_SIDE.min(half_width));
        match turned {
            Some(_) if !left => {}
            _ if facing != kin.facing => {
                commands.entity(body).insert(TurnedAside { rest: kin.facing, posture: stance.posture, since: None });
            }
            _ => {}
        }
        if kin.facing != facing {
            kin.facing = facing;
        }
    }
    claims.0.clear();
}

/// A partner nearer to the middle of the body than this (px) is on neither side.
const MIN_SIDE: f32 = 8.0;

/// A body that attends to somebody does not turn to a visitor who comes near
/// ([`StateMachineCfg::TurnToVisitors`]).
pub fn attention_holds_the_eye(mut bodies: Query<(&Brain, &mut ActorControl), With<Attention>>) {
    for (brain, mut control) in &mut bodies {
        if matches!(brain, Brain::StateMachine(StateMachineCfg::TurnToVisitors)) && control.0.facing != 0.0 {
            control.0.facing = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.init_resource::<AttentionClaims>().init_resource::<ambition_time::SimTick>().add_systems(Update, turn_to_attention);
        app
    }

    fn person(app: &mut App, x: f32) -> Entity {
        app.world_mut().spawn(BodyKinematics {
            pos: Vec2::new(x, 0.0), canonical_size: Vec2::new(30.0, 60.0), facing: 1.0, ..Default::default()
        }).id()
    }

    fn step(app: &mut App, claims: &[(Entity, Entity)]) {
        for (body, to) in claims {
            let at = app.world().get::<BodyKinematics>(*to).unwrap().pos;
            app.world_mut().resource_mut::<AttentionClaims>().claim(*body, *to, at, AttentionSource::Overheard);
        }
        app.update();
        app.world_mut().resource_mut::<ambition_time::SimTick>().0 += 1;
    }

    fn facing(app: &App, body: Entity) -> f32 {
        app.world().get::<BodyKinematics>(body).unwrap().facing
    }

    /// Two who talk look at each other, look on for a moment after it, and then
    /// each turns back to where it looked before.
    #[test]
    fn a_scene_direction_ends_when_a_conversation_takes_over() {
        let mut app = app();
        let left = person(&mut app, 0.0);
        let right = person(&mut app, 80.0);
        app.world_mut().entity_mut(right).insert(ControlHolds::only(ControlHold::Cutscene));
        face_by_script(app.world_mut(), right, 1.0, 0);
        app.world_mut().entity_mut(right).insert(ControlHolds::only(ControlHold::Conversation));
        step(&mut app, &[(right, left)]);
        assert_eq!(facing(&app, right), -1.0);
    }

    #[cfg(feature = "dialogue")]
    #[test]
    fn when_the_guest_speaks_the_host_and_the_visitor_turn_to_her() {
        use ambition_conversation::{ActiveConversation, LiveConversation};
        use ambition_platformer2d_shared_tangle::sim_id::SimId;
        let mut app = app();
        let visitor = person(&mut app, 0.0);
        let host = person(&mut app, 60.0);
        let guest = person(&mut app, 120.0);
        let voice = SimId::placement("guest");
        app.world_mut().entity_mut(guest).insert(voice.clone());
        let mut talk = LiveConversation::for_test(
            Some(visitor), Some(host), "visit", ambition_input::InputOwner::Primary,
        );
        talk.voice = Some(voice);
        talk.joined.push(guest);
        let mut live = ActiveConversation::default();
        live.open(talk);
        app.insert_resource(live).add_systems(Update,
            crate::body::talk_spacing::claim_the_talkers.before(turn_to_attention));
        app.update();
        for (body, to) in [(guest, visitor), (host, guest), (visitor, guest)] {
            assert_eq!(app.world().get::<Attention>(body).unwrap().to, to);
        }
        assert_eq!(facing(&app, guest), -1.0);
        assert_eq!(facing(&app, host), 1.0);
    }

    #[test]
    fn a_pair_turns_and_turns_back() {
        let mut app = app();
        let (left, right) = (person(&mut app, 0.0), person(&mut app, 80.0));
        step(&mut app, &[(left, right), (right, left)]);
        assert_eq!((facing(&app, left), facing(&app, right)), (1.0, -1.0));
        assert_eq!(app.world().get::<Attention>(right).map(|attention| attention.to), Some(left));
        step(&mut app, &[]);
        assert!(app.world().get::<Attention>(right).is_none());
        assert_eq!(facing(&app, right), -1.0, "it looks on");
        for _ in 0..LOOKS_ON_TICKS {
            step(&mut app, &[]);
        }
        assert_eq!(facing(&app, right), 1.0);
        assert!(app.world().get::<TurnedAside>(right).is_none());
    }

    /// A stool turns with its sitter, and the sitter turns back to its table. A
    /// chair with a back, a bed and a pose of a scene keep their side.
    #[test]
    fn a_seat_says_how_its_sitter_turns() {
        let mut app = app();
        let (partner, stool, chair, posed) =
            (person(&mut app, 0.0), person(&mut app, 80.0), person(&mut app, 90.0), person(&mut app, 100.0));
        let seated = |turning| Stance { posture: Posture::Seated, turning };
        app.world_mut().entity_mut(stool).insert(seated(Turning::Whole));
        app.world_mut().entity_mut(chair).insert(seated(Turning::Fixed));
        app.world_mut().entity_mut(posed).insert(Posed { row: "chair_sit_idle".into(), since: 0, looping: true, during_hold: false });
        step(&mut app, &[(stool, partner), (chair, partner), (posed, partner)]);
        assert_eq!((facing(&app, stool), facing(&app, chair), facing(&app, posed)), (-1.0, 1.0, 1.0));
        assert!(app.world().get::<Attention>(chair).is_some(), "it attends with its head");
        for _ in 0..=LOOKS_ON_TICKS {
            step(&mut app, &[]);
        }
        assert_eq!(facing(&app, stool), 1.0, "back to the table");
    }

    /// A cutscene that takes a body says itself where it looks: the body does not
    /// turn back to its old side in the middle of it.
    #[test]
    fn a_cutscene_takes_the_body_as_it_stands() {
        let mut app = app();
        let (left, right) = (person(&mut app, 0.0), person(&mut app, 80.0));
        step(&mut app, &[(right, left)]);
        app.world_mut().entity_mut(right).insert(ControlHolds::only(ControlHold::Cutscene));
        for _ in 0..=LOOKS_ON_TICKS {
            step(&mut app, &[]);
        }
        assert_eq!(facing(&app, right), -1.0);
        assert!(app.world().get::<TurnedAside>(right).is_none());
    }

    /// `actor.face` wins over the talk while the conversation holds the body. After
    /// the conversation the body turns back to its own side.
    #[test]
    fn a_script_wins_until_the_conversation_ends() {
        let mut app = app();
        let (left, right) = (person(&mut app, 0.0), person(&mut app, 80.0));
        app.world_mut().get_mut::<BodyKinematics>(right).unwrap().facing = -1.0;
        app.world_mut().entity_mut(right).insert(ControlHolds::only(ControlHold::Conversation));
        face_by_script(app.world_mut(), right, 1.0, 0);
        for _ in 0..=LOOKS_ON_TICKS {
            step(&mut app, &[(right, left)]);
        }
        assert_eq!(facing(&app, right), 1.0);
        app.world_mut().entity_mut(right).remove::<ControlHolds>();
        for _ in 0..=LOOKS_ON_TICKS + 1 {
            step(&mut app, &[]);
        }
        assert_eq!(facing(&app, right), -1.0);
        assert!(app.world().get::<FacedByScript>(right).is_none());
    }

    /// The best claim wins, a body on its way keeps its facing, and a sleeper
    /// attends to nobody.
    #[test]
    fn the_best_claim_wins_and_a_walker_keeps_its_way() {
        let mut app = app();
        let (left, middle, right) = (person(&mut app, 0.0), person(&mut app, 80.0), person(&mut app, 160.0));
        let mut claims = app.world_mut().resource_mut::<AttentionClaims>();
        claims.claim(middle, right, Vec2::new(160.0, 0.0), AttentionSource::Overheard);
        claims.claim(middle, left, Vec2::ZERO, AttentionSource::Conversation);
        app.update();
        assert_eq!(app.world().get::<Attention>(middle).map(|attention| attention.to), Some(left));
        app.world_mut().get_mut::<BodyKinematics>(right).unwrap().vel.x = 60.0;
        step(&mut app, &[(right, middle)]);
        assert_eq!(facing(&app, right), 1.0);
        app.world_mut().entity_mut(left).insert(Stance { posture: Posture::Asleep, turning: Turning::Fixed });
        step(&mut app, &[(left, middle)]);
        assert!(app.world().get::<Attention>(left).is_none());
    }
}
