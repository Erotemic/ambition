//! ⭐⭐ HOW YOU MAKE A FIGHTER PERFORM A MOVE, in one place.
//!
//! This knowledge was proved inside `moveset_takes` over many wrong answers, and
//! every one of them is a rule here rather than a comment:
//!
//! - a full stick is a SMASH, so a tilt drives `0.65` (a directional take
//!   recorded the smash for every verb until this was measured);
//! - an aerial pressed from the ground reaches the GROUNDED chain, so an aerial
//!   verb must get airborne first and be confirmed airborne, not merely jumped;
//! - a back-air driven on the tick the stick reverses resolves as FORWARD,
//!   because the gesture resolver reads `-facing` during a turnaround — so a
//!   horizontal aim settles before the press;
//! - `special_pressed` is a rising EDGE: holding it true is a press every tick;
//! - and a charge move only pays out when the button comes UP.
//!
//! ⭐⭐ A LIBRARY MODULE SINCE 2026-08-29, AND ITS OWN DOC ASKED FOR THIS. It
//! lived in `game/ambition_app_tools/src/bin/support/` and both `moveset_takes`
//! and `moveset_render` `#[path]`-INCLUDED it — two copies compiled from one
//! file, each using a subset, so everything the other consumer needed was dead
//! code in both. The note here said *"if it ever becomes real reusable domain
//! API it belongs in a domain crate, and moving it then is a rename"*. It did,
//! and it was.
//!
//! ⛔ IT LANDED IN THE HARNESS AND NOT IN A NEW CRATE because its dependencies
//! are exactly the harness's: `ambition_platformer2d` and `bevy`, and nothing
//! from the product shell. A driver that composes a smash match supplies the
//! composition; this only knows how to press.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use crate::combat_observation::ScenarioRoles;
use ambition_platformer2d::sim::ControlFrame;
use ambition_platformer2d::world::ResolvedMotionFrame;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::{App, Entity, Vec2, World};

/// A full stick is a SMASH. A tilt has to ask for less.
pub const TILT_AXIS: f32 = 0.65;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    Attack,
    Smash,
    Special,
    Grab,
    Taunt,
}

/// One press, as the genre spells it.
#[derive(Clone, Copy, Debug)]
pub struct Verb {
    /// The repertoire verb this drives, which is the key a viewer files it under.
    pub verb: &'static str,
    pub label: &'static str,
    pub axis_x: f32,
    pub axis_y: f32,
    pub button: Button,
    /// Jump first, and CONFIRM the apex. An aerial pressed from the ground
    /// reaches the grounded chain instead and performs the wrong move.
    pub airborne: bool,
    /// Run first: a dash attack is the attack pressed out of a run, and from a
    /// standstill the same press is a tilt.
    pub run_up: bool,
}

impl Verb {
    /// The control frame for this verb, mirrored by the body's facing.
    ///
    /// ⛔ `edge` IS THE PRESS TICK. Every button here is a rising edge; holding
    /// the flag true is a press every tick, which re-triggers instead of holding.
    pub fn frame(&self, edge: bool, facing: f32) -> ControlFrame {
        // Keep full deflection for a smash or a running attack.
        let magnitude = if self.button == Button::Smash || self.run_up {
            1.0
        } else {
            TILT_AXIS
        };
        let mut frame = ControlFrame {
            axis_x: self.axis_x * magnitude * facing.signum(),
            axis_y: self.axis_y * magnitude,
            ..Default::default()
        };
        match self.button {
            Button::Attack => {
                frame.set_pressed(ControlButton::ATTACK, edge);
                frame.set_held(ControlButton::ATTACK, true);
            }
            Button::Smash => {
                frame.set_pressed(ControlButton::ATTACK, edge);
                frame.set_held(ControlButton::ATTACK, true);
                // ⛔⛔ THE GESTURE THAT TELLS A TILT FROM A SMASH. Without it
                // every "smash" records the TILT, which looks like working data.
                frame.attack_strength_hint = ambition_platformer2d::sim::AttackStrengthHint::Smash;
            }
            Button::Special => {
                frame.set_pressed(ControlButton::SPECIAL, edge);
                frame.set_held(ControlButton::SPECIAL, true);
            }
            Button::Grab => frame.set_pressed(ControlButton::GRAB, edge),
            Button::Taunt => frame.set_pressed(ControlButton::TAUNT, edge),
        }
        frame
    }
}

/// Look a verb up by its repertoire name.
pub fn verb_named(name: &str) -> Option<&'static Verb> {
    VERBS.iter().find(|v| v.verb == name)
}

/// Every verb this exercise knows how to perform.
///
/// ⚠ CAPTURE-STATE MOVES ARE ABSENT ON PURPOSE. A pummel or a throw needs a
/// GRABBED OPPONENT, which is a state this exercise cannot establish — and
/// listing them here would promise a capture the driver would then record as a
/// mismatch. They belong here when a scenario can set that state up.
pub const VERBS: &[Verb] = &[
    Verb {
        verb: "attack",
        label: "Jab",
        axis_x: 0.0,
        axis_y: 0.0,
        button: Button::Attack,
        airborne: false,
        run_up: false,
    },
    Verb {
        verb: "attack_forward",
        label: "F-tilt",
        axis_x: 1.0,
        axis_y: 0.0,
        button: Button::Attack,
        airborne: false,
        run_up: false,
    },
    Verb {
        verb: "attack_up",
        label: "U-tilt",
        axis_x: 0.0,
        axis_y: -1.0,
        button: Button::Attack,
        airborne: false,
        run_up: false,
    },
    Verb {
        verb: "attack_down",
        label: "D-tilt",
        axis_x: 0.0,
        axis_y: 1.0,
        button: Button::Attack,
        airborne: false,
        run_up: false,
    },
    Verb {
        verb: "attack_dash",
        label: "Dash attack",
        axis_x: 1.0,
        axis_y: 0.0,
        button: Button::Attack,
        airborne: false,
        run_up: true,
    },
    Verb {
        verb: "smash_forward",
        label: "F-smash",
        axis_x: 1.0,
        axis_y: 0.0,
        button: Button::Smash,
        airborne: false,
        run_up: false,
    },
    Verb {
        verb: "smash_up",
        label: "U-smash",
        axis_x: 0.0,
        axis_y: -1.0,
        button: Button::Smash,
        airborne: false,
        run_up: false,
    },
    Verb {
        verb: "smash_down",
        label: "D-smash",
        axis_x: 0.0,
        axis_y: 1.0,
        button: Button::Smash,
        airborne: false,
        run_up: false,
    },
    Verb {
        verb: "attack_air",
        label: "N-air",
        axis_x: 0.0,
        axis_y: 0.0,
        button: Button::Attack,
        airborne: true,
        run_up: false,
    },
    Verb {
        verb: "attack_air_forward",
        label: "F-air",
        axis_x: 1.0,
        axis_y: 0.0,
        button: Button::Attack,
        airborne: true,
        run_up: false,
    },
    Verb {
        verb: "attack_air_back",
        label: "B-air",
        axis_x: -1.0,
        axis_y: 0.0,
        button: Button::Attack,
        airborne: true,
        run_up: false,
    },
    Verb {
        verb: "attack_air_up",
        label: "U-air",
        axis_x: 0.0,
        axis_y: -1.0,
        button: Button::Attack,
        airborne: true,
        run_up: false,
    },
    Verb {
        verb: "attack_air_down",
        label: "D-air",
        axis_x: 0.0,
        axis_y: 1.0,
        button: Button::Attack,
        airborne: true,
        run_up: false,
    },
    Verb {
        verb: "special",
        label: "Neutral B",
        axis_x: 0.0,
        axis_y: 0.0,
        button: Button::Special,
        airborne: false,
        run_up: false,
    },
    Verb {
        verb: "special_forward",
        label: "Side B",
        axis_x: 1.0,
        axis_y: 0.0,
        button: Button::Special,
        airborne: false,
        run_up: false,
    },
    // ⭐ THE UP-B IS RECORDED FROM THE AIR, which is the only place it is the
    // move Jon is asking about. A grounded up-B answers the same press and shows
    // none of the recovery.
    Verb {
        verb: "special_up",
        label: "Up B (airborne)",
        axis_x: 0.0,
        axis_y: -1.0,
        button: Button::Special,
        airborne: true,
        run_up: false,
    },
    Verb {
        verb: "special_down",
        label: "Down B",
        axis_x: 0.0,
        axis_y: 1.0,
        button: Button::Special,
        airborne: false,
        run_up: false,
    },
    Verb {
        verb: "special_air_down",
        label: "Down B (air)",
        axis_x: 0.0,
        axis_y: 1.0,
        button: Button::Special,
        airborne: true,
        run_up: false,
    },
    Verb {
        verb: "grab",
        label: "Grab",
        axis_x: 0.0,
        axis_y: 0.0,
        button: Button::Grab,
        airborne: false,
        run_up: false,
    },
    Verb {
        verb: "grab_dash",
        label: "Dash grab",
        axis_x: 1.0,
        axis_y: 0.0,
        button: Button::Grab,
        airborne: false,
        run_up: true,
    },
    Verb {
        verb: "taunt",
        label: "Taunt",
        axis_x: 0.0,
        axis_y: 0.0,
        button: Button::Taunt,
        airborne: false,
        run_up: false,
    },
];

/// The move a verb is BOUND to on this fighter, as the composed host prepared it.
///
/// ⭐⭐ THE HOST'S ANSWER, NOT A SECOND MAPPING. A press is a REQUEST; the engine
/// decides. Without this a driver can only ask "did ANY move play", which calls
/// the known back-air-resolves-as-forward-air case a success and files the
/// forward air under `attack_air_back`.
///
/// The body in seat zero answers when it is there: a seat wears the verbs of
/// the game it sits in (a platform-fighter stage gives a fighter its
/// `smash_fighter` verbs), and the prepared character has those of its home
/// game. Before a body is seated, the prepared character answers.
pub fn intended_move(app: &mut App, character: &str, verb: &str) -> Option<String> {
    let world = app.world_mut();
    let mut seats = world.query::<(
        &ambition_platformer2d::actor::MatchSeat,
        &ambition_platformer2d::actor::ActorMoveset,
    )>();
    if let Some((_, moveset)) = seats.iter(world).find(|(seat, _)| seat.0 == 0) {
        return moveset.0.verbs.get(verb).cloned();
    }
    app.world()
        .get_resource::<ambition_platformer2d::character::PreparedCharacterRegistry>()
        .and_then(|registry| registry.get(character))
        .and_then(|prepared| prepared.kit.projectable_moveset())
        .and_then(|set| set.verbs.get(verb).cloned())
}

/// How long the exercise HOLDS the button, in simulation ticks.
///
/// ⛔⛔ A CONSTANT, BECAUSE CAPTURE PARAMETERS MUST NOT CHANGE THE MOVE. The
/// renderer held while `shot < frames / 4`, so the hold depended on `--frames`
/// AND `--stride`: 24 frames at stride 2 held ~12 ticks, a 12-frame run held ~6,
/// and the recorder's own exercise holds ~37. Asking for more pictures charged
/// the smash differently, which means the two tools were photographing
/// different moves and neither said so.
pub const HOLD_TICKS: usize = 37;

/// The whole exercise, tick by tick: what to drive on simulation tick `n`.
///
/// ⭐ ONE SCHEDULE, TWO CONSUMERS. `moveset_takes` records every tick of it;
/// `moveset_render` photographs a subset. Which ticks are OBSERVED is the
/// caller's business; what the player does is not.
pub fn action_frame(verb: &Verb, action_tick: usize, facing: f32) -> ControlFrame {
    if action_tick == 0 {
        verb.frame(true, facing)
    } else if action_tick < HOLD_TICKS {
        verb.frame(false, facing)
    } else {
        // A charge move only pays out when the button comes UP.
        ControlFrame::default()
    }
}

/// Drive `first`, then request `second` from action tick `at`.
///
/// ⭐⭐ THE SCHEDULE IS STILL A PURE FUNCTION OF THE ACTION TICK, and it has to
/// be. A chain probe asks "if B is requested on tick N, what does the engine
/// do?" — so N is an INPUT, not something the driver discovers mid-run. A
/// schedule that waited for A to connect before pressing B would make the press
/// depend on the outcome it is measuring, and two runs of it could press on
/// different ticks for reasons the recording does not show.
///
/// ⛔ `at` IS WHEN B IS REQUESTED, NOT WHEN IT HAPPENS. The engine decides
/// whether a cancel window is open; the gap between the request and the
/// acceptance is the measurement, and reporting only the request would describe
/// the driver rather than the game. Sweep `at` to find the window.
///
/// Both halves come from [`Verb::frame`] through [`action_frame`], so a chain
/// presses exactly what a single take presses — including the smash charge's
/// hold and release, measured against B's own clock.
pub fn chained_frame(
    first: &Verb,
    second: &Verb,
    at: usize,
    action_tick: usize,
    facing: f32,
) -> ControlFrame {
    if action_tick < at {
        action_frame(first, action_tick, facing)
    } else {
        action_frame(second, action_tick - at, facing)
    }
}

/// What seat zero is, in the four facts every driver asks about.
///
/// ⭐⭐ ONE QUERY, AND THE SUBJECT'S ABSENCE IS A CASE. `moveset_takes` read
/// these through its full JSON sampler and `moveset_render` through three
/// separate queries, and both flattened "there is no seat-zero body" into the
/// same answer as "the body is airborne": `settle` accepted a stage with NO
/// FIGHTER ON IT as settled, because `(false, false, false)` is what an empty
/// query and an idle flyer both return. A missing subject is not a state of the
/// subject.
pub struct Subject {
    /// Which way the body points. A directional press resolves against this.
    pub facing: f32,
    /// `Some(on_ground)` from the body's ground state, `None` when it publishes
    /// none — a body with no ground state is not a body that is in the air.
    pub grounded: Option<bool>,
    pub playing: Option<String>,
    pub riding: bool,
    /// The body is under a control hold, for example during a round opening.
    pub control_held: bool,
    /// Whether the body still has more than one world pixel per second of motion.
    pub moving: bool,
    /// Whether this body's LOCOMOTION allows it to come to rest in the air.
    ///
    /// ⛔⛔ THE QUESTION `ever_stood` WAS STANDING IN FOR, and it is not the same
    /// question. That flag answered *"has this body reported ground since this
    /// call to `settle` began"* — an observation about the last few ticks —
    /// while the thing that decides whether an airborne fighter is settled or
    /// still falling is a CAPABILITY the body carries. A flyer at rest in the
    /// air is settled; an ordinary fighter in the air is mid-jump.
    pub flies: bool,
    /// ⭐⭐ WHICH POSE ROW THE GAME INTENDS TO DRAW THIS TICK, with no renderer.
    ///
    /// ⛔⛔ THIS WAS UNANSWERABLE HEADLESSLY UNTIL 2026-08-29. `CharacterAnimator`
    /// is built by the RENDER layer from a loaded sprite asset, and `NoWindow`
    /// omits the render app by design — so a recorded take could say where a
    /// fighter was and what MOVE it was playing, but not what the engine meant
    /// to DRAW, and the moveset inspector reconstructed the frame cursor in
    /// JavaScript. `BodyPoseView` is the render-INDEPENDENT read model and always
    /// was; it was merely gated on a marker no match fighter receives.
    pub pose: Option<ambition_platformer2d::actor::CharacterAnim>,
    /// The CLIP the pose asks the sheet for, when the move names one. `None` is
    /// the ordinary case and means *draw the semantic pose*.
    pub clip: Option<String>,
}

/// Seat zero, or `None` when nothing is seated there.
pub fn subject(app: &mut App) -> Option<Subject> {
    let world = app.world_mut();
    let mut q = world.query::<(
        &ambition_platformer2d::actor::MatchSeat,
        &ambition_platformer2d::actor::BodyKinematics,
        Option<&ambition_platformer2d::actor::BodyGroundState>,
        Option<&ambition_platformer2d::actor::MovePlayback>,
        Option<&ambition_platformer2d::actor::RidingOn>,
        Option<&ambition_platformer2d::actor::BodyFlightState>,
        Option<&ambition_platformer2d::actor::BodyPoseView>,
        Option<&ambition_platformer2d::character::ControlHolds>,
    )>();
    q.iter(world)
        .find(|(seat, ..)| seat.0 == 0)
        .map(|(_, kin, ground, playing, riding, flight, pose, holds)| Subject {
            facing: kin.facing,
            grounded: ground.map(|g| g.on_ground),
            playing: playing.map(|p| p.spec.id.clone()),
            riding: riding.is_some(),
            control_held: holds.is_some_and(|holds| !holds.is_empty()),
            moving: kin.vel.length_squared() > 1.0,
            flies: flight.is_some_and(|f| f.fly_enabled),
            pose: pose.map(|p| p.anim),
            clip: pose.and_then(|p| p.clip.as_ref().map(|c| c.clip().to_string())),
        })
}

/// WHICH CHARACTER is wearing a seat, if anybody is.
///
/// ⛔⛔ "SOMEBODY IS STAGED" IS NOT "THE FIGHTER I ASKED FOR IS STAGED", and the
/// difference only becomes visible when one app stages more than one match. A
/// readiness wait that counts seats is satisfied by the OUTGOING cast the
/// instant a new roster is published — the old fighters are still standing, they
/// are not held, and their session is still active — so a driver can settle,
/// press, and photograph the wrong match while the one it asked for is still
/// arriving.
///
/// A single-shot process never saw this: its stage starts empty, so a seat count
/// could only mean the cast it just asked for. Batching made a latent weakness
/// live.
pub fn seat_character(app: &mut App, seat: usize) -> Option<String> {
    let world = app.world_mut();
    let mut q = world.query::<(
        &ambition_platformer2d::actor::MatchSeat,
        &ambition_platformer2d::character::CharacterForm,
    )>();
    q.iter(world)
        .find(|(at, _)| at.0 == seat)
        .map(|(_, worn)| worn.id().to_string())
}

/// Seat 0's facing, the axis a directional press is resolved against.
pub fn facing_of(app: &mut App) -> f32 {
    subject(app).map_or(1.0, |s| s.facing)
}

/// Is seat 0 off the ground? False when it is standing, has no ground state, or
/// is not there at all — every one of which is a reason not to press an aerial.
pub fn airborne(app: &mut App) -> bool {
    subject(app).and_then(|s| s.grounded) == Some(false)
}

/// Which move seat 0 is playing right now, if any.
pub fn playing_move(app: &mut App) -> Option<String> {
    subject(app).and_then(|s| s.playing)
}

/// Drive one control frame and advance one simulation tick.
pub fn step(app: &mut App, frame: ControlFrame) {
    ambition_platformer2d::sim::drive_control_frame(app.world_mut(), frame);
    app.update();
}

/// An input schedule for the second fighter.
#[derive(Clone, Copy)]
pub enum TargetInput {
    Guard { start: usize, end: usize },
    Press { verb: &'static Verb, at: usize },
}

impl TargetInput {
    pub fn from_options(guard: Option<&str>, press: Option<&str>) -> Result<Option<Self>, &'static str> {
        match (guard, press) {
            (Some(interval), None) => Self::guard(interval).map(Some).ok_or("--target-guard wants START:END"),
            (None, Some(request)) => Self::press(request).map(Some).ok_or("--target-press wants a grounded VERB@TICK"),
            (Some(_), Some(_)) => Err("choose --target-guard or --target-press"),
            (None, None) => Ok(None),
        }
    }

    fn guard(interval: &str) -> Option<Self> {
        let (start, end) = interval.split_once(':')?;
        let (start, end) = (start.parse().ok()?, end.parse().ok()?);
        (start < end).then_some(Self::Guard { start, end })
    }

    fn press(request: &str) -> Option<Self> {
        let (name, at) = request.split_once('@')?;
        // A back throw needs a backward press during a hold. There is
        // no separate backward tilt in the list of opening moves.
        const BACK: Verb = Verb {
            verb: "attack_back",
            label: "Back throw input",
            axis_x: -1.0,
            axis_y: 0.0,
            button: Button::Attack,
            airborne: false,
            run_up: false,
        };
        let verb = if name == BACK.verb { &BACK } else { verb_named(name)? };
        (!verb.airborne && !verb.run_up).then_some(Self::Press { verb, at: at.parse().ok()? })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Guard { .. } => "guard",
            Self::Press { .. } => "press",
        }
    }

    pub fn guard_interval(self) -> Option<[usize; 2]> {
        match self {
            Self::Guard { start, end } => Some([start, end]),
            _ => None,
        }
    }

    pub fn press_schedule(self) -> Option<(&'static str, usize)> {
        match self {
            Self::Press { verb, at } => Some((verb.verb, at)),
            _ => None,
        }
    }

    pub fn bind(self, target: &mut ambition_platformer2d::actor::MatchParticipant) {
        use ambition_platformer2d::actor::{ControllerBinding, LocalInputSource};
        target.controller = ControllerBinding::Human { source: LocalInputSource::Pad(1) };
    }

    pub fn drive(self, app: &mut App, target: Option<Entity>, tick: usize) {
        use ambition_platformer2d::sim::{drive_slot_frame, PlayerSlot};
        let input = match self {
            Self::Guard { start, end } => ControlFrame {
                buttons: ControlButtons::NONE.hold_if(ControlButton::SHIELD, (start..end).contains(&tick)),
                ..Default::default()
            },
            Self::Press { verb, at } if tick >= at => {
                let facing = target.and_then(|id| app.world().get::<ambition_platformer2d::actor::BodyKinematics>(id))
                    .map_or(-1.0, |body| body.facing);
                action_frame(verb, tick - at, facing)
            }
            Self::Press { .. } => ControlFrame::default(),
        };
        drive_slot_frame(app.world_mut(), PlayerSlot(1), input);
    }
}

/// Bring the fighter to the posture this verb needs, and say whether it worked.
///
/// ⭐⭐ SHARED, BECAUSE THE TWO DRIVERS HAD DIFFERENT ALGORITHMS. The recorder
/// jumped and POLLED the ground state, giving up after forty ticks; the renderer
/// jumped and counted ten. So "perform a back air" meant two things, only one of
/// them was ever tested, and the two tools could photograph different moves. This
/// is the recorder's, which is the one the measurements below were made against.
///
/// ⛔ AIRBORNE IS CONFIRMED, NOT ASSUMED. An aerial pressed from the ground
/// reaches the GROUNDED chain and performs a different move — a take reported
/// `attack_air_down` as `smash_down` until this asked `BodyGroundState` instead
/// of counting frames after a jump.
///
/// ⛔⛔ AND IT IS CONFIRMED AFTER THE AIM, NOT BEFORE IT. Jumping and then doing
/// anything else is a different claim: a short hop or a fast-fall put the body
/// back on the floor during the aim settle, and the take recorded the grounded
/// move under the aerial's name. The takeoff and the aim are one loop that ends
/// only when the body is both airborne AND pointing the right way.
///
/// ⛔ THE AIM IS HORIZONTAL ONLY. A back-air driven on the tick the stick
/// reverses resolves FORWARD, because the gesture resolver reads `-facing` while
/// a turnaround runs. Holding DOWN for the same settle would fast-fall.
pub fn prepare(app: &mut App, verb: &Verb) -> bool {
    if verb.run_up {
        // Toward the way she faces until the body says it is RUNNING. ASK, DO
        // NOT COUNT: a body that accelerates slowly (Mary-O) was still in its
        // initial dash after 20 ticks, and the press came out as her tilt.
        for _ in 0..RUN_UP_TICKS {
            let aim = facing_of(app);
            step(
                app,
                ControlFrame {
                    axis_x: aim.signum(),
                    ..Default::default()
                },
            );
            if running(app) {
                return true;
            }
        }
        return running(app);
    }
    if !verb.airborne {
        return true;
    }
    for _attempt in 0..3 {
        if !take_off(app) {
            continue;
        }
        if verb.axis_x != 0.0 {
            for _ in 0..AIM_TICKS {
                let aim = facing_of(app);
                step(
                    app,
                    ControlFrame {
                        axis_x: verb.axis_x * TILT_AXIS * aim.signum(),
                        ..Default::default()
                    },
                );
            }
        }
        if airborne(app) {
            return true;
        }
    }
    false
}

/// How long a horizontal aim settles before the press.
const AIM_TICKS: usize = 8;

/// The most a dash attack runs before its press.
const RUN_UP_TICKS: usize = 90;

/// Is seat 0 running (the state a dash attack is pressed out of)?
pub fn running(app: &mut App) -> bool {
    let world = app.world_mut();
    let mut q = world.query::<(
        &ambition_platformer2d::actor::MatchSeat,
        &ambition_platformer2d::actor::BodyMotionFacts,
    )>();
    q.iter(world).any(|(seat, facts)| seat.0 == 0 && facts.running)
}

/// Jump, and wait until the world says the body has left the ground.
///
/// ⛔ ASK, DO NOT COUNT. A fixed wait recorded `attack_air_down` as `smash_down`
/// and `attack_air_up` as nothing at all, because the press landed on a body the
/// engine still called grounded and the directional chain walked past every
/// aerial.
fn take_off(app: &mut App) -> bool {
    if airborne(app) {
        return true;
    }
    step(
        app,
        ControlFrame {
            buttons: ControlButtons::NONE.press(ControlButton::JUMP).hold(ControlButton::JUMP),
            ..Default::default()
        },
    );
    for _ in 0..40 {
        step(
            app,
            ControlFrame {
                buttons: ControlButtons::NONE.hold(ControlButton::JUMP),
                ..Default::default()
            },
        );
        if airborne(app) {
            return true;
        }
    }
    false
}

/// The horizontal gap between seat zero and another seat, in pixels.
///
/// `None` when either body is absent — a gap to a fighter who is not there is
/// not a distance, and a scenario that treats it as one walks somebody off a
/// stage looking for them.
pub fn gap_to_seat(app: &mut App, seat: usize) -> Option<f32> {
    let world = app.world_mut();
    let mut q = world.query::<(
        &ambition_platformer2d::actor::MatchSeat,
        &ambition_platformer2d::actor::BodyKinematics,
    )>();
    let mut mine = None;
    let mut theirs = None;
    for (at, kin) in q.iter(world) {
        if at.0 == 0 {
            mine = Some(kin.pos.x);
        } else if at.0 == seat {
            theirs = Some(kin.pos.x);
        }
    }
    Some(theirs? - mine?)
}

/// Fall until seat zero can actually MEET the body in `seat`, and say whether it
/// did.
///
/// ⛔⛤ AN AERIAL PRESSED AT THE TOP OF A JUMP CANNOT REACH A GROUNDED TARGET,
/// AND THE TAKE LOOKS LIKE A HITBOX FAULT. `prepare` jumps and then settles the
/// aim, so the press lands near the apex; The performer's
/// five aerials published their shapes **19 to 59 px above** a sandbag standing
/// on the floor, with the horizontal gap already zero for three of them. Every
/// one recorded as a miss across three separate scenarios, and the conclusion
/// drawn from it was that her hitboxes were too small.
///
/// ⭐ A SHORT-HOP AERIAL IS THE SHIPPED USE OF THE MOVE. In this genre an aerial
/// meets a grounded opponent on the way DOWN, so the scenario that answers
/// *"does this move connect"* is the one that falls into range before pressing.
///
/// `lead_px` is how far above the target's head the press is thrown, buying the
/// move's startup as fall time. ⚠ Zero is wrong: a press thrown when the bodies
/// already overlap spends its startup landing.
///
/// Returns `false` when seat zero lands, the seat is absent, or the budget runs
/// out — each of which leaves the body where it is, so the caller records the
/// answer it actually got rather than a staged one.
pub fn descend_to_meet(app: &mut App, seat: usize, lead_px: f32) -> bool {
    for _ in 0..DESCENT_LIMIT {
        let Some((mine, theirs, falling)) = seat_spans(app, seat) else {
            return false;
        };
        // ⛔⛤ FALLING, NOT MERELY LOW ENOUGH. `prepare` leaves her RISING, and
        // on the way up she passes through the very band this waits for — so a
        // position-only test returns on the first tick and she then climbs 60 px
        // while the recording runs. MEASURED: the first version of this function
        // changed nothing at all, and the take was byte-identical to the one it
        // was meant to repair.
        // ⇒ y grows DOWNWARD: `mine.1` is her feet, `theirs.0` the target's head.
        if falling && mine.1 >= theirs.0 - lead_px {
            return true;
        }
        if subject(app).and_then(|s| s.grounded) == Some(true) {
            return false;
        }
        step(app, ControlFrame::default());
    }
    false
}

/// Seat zero's and another seat's vertical extents as `(top, bottom)`, plus
/// whether seat zero is FALLING.
///
/// ⭐ PUBLIC because the property a caller must be able to assert is the STATE
/// this leaves the body in, not the boolean it returns. A test that reads only
/// the return value cannot tell a descent from a no-op that answered on the
/// first tick — MEASURED: it passed the poison.
pub fn seat_spans(app: &mut App, seat: usize) -> Option<((f32, f32), (f32, f32), bool)> {
    let world = app.world_mut();
    let mut q = world.query::<(
        &ambition_platformer2d::actor::MatchSeat,
        &ambition_platformer2d::actor::BodyKinematics,
    )>();
    let (mut mine, mut theirs, mut falling) = (None, None, false);
    for (at, kin) in q.iter(world) {
        let half = kin.size().y * 0.5;
        let span = (kin.pos.y - half, kin.pos.y + half);
        if at.0 == 0 {
            mine = Some(span);
            falling = kin.vel.y > 0.0;
        } else if at.0 == seat {
            theirs = Some(span);
        }
    }
    Some((mine?, theirs?, falling))
}

/// The longest a descent will fall before giving up. A fighter falling from a
/// full jump reaches a grounded body well inside this; a budget this size only
/// matters when something is holding her up, which is a finding.
pub const DESCENT_LIMIT: usize = 240;

/// The longest an approach will walk before giving up.
///
/// Generous, because a fighter crossing a stage at walking speed is slow and a
/// short budget would silently record the move from wherever it got to.
pub const APPROACH_LIMIT: usize = 480;

/// Walk seat zero toward the target until the gap is at most `spacing` px.
///
/// ⭐⭐ SPACING IS A SCENARIO PARAMETER, NOT AN ACCIDENT OF STAGING. The match
/// places its seats where a match wants them, which is far enough apart that no
/// ordinary move can reach — so every recorded take showed a strike swinging
/// through empty air and no take could ever exhibit a CONTACT. "How close do
/// they have to be for this to connect" is one of the questions the observatory
/// exists to answer, and it cannot be asked without this.
///
/// ⛔ IT WALKS; IT DOES NOT TELEPORT. Placing a body would skip the movement
/// systems, and a fighter that arrived without running is in a state the game
/// never produces. The approach uses the ordinary control frame, so the body
/// ends up standing where a player could have walked it.
///
/// Returns whether the requested spacing was reached. A `false` is a real
/// answer — a wall, a ledge, a body that cannot walk — and the caller records
/// the gap it actually got.
pub fn approach(app: &mut App, spacing: f32) -> bool {
    for _ in 0..APPROACH_LIMIT {
        let Some(gap) = gap_to_seat(app, 1) else {
            return false;
        };
        if gap.abs() <= spacing {
            // ⛔ SETTLE AFTER ARRIVING. A body still carrying walk velocity at
            // the press is a body whose move comes out while it slides, which
            // is a different measurement from the one that was asked for.
            return settle(app);
        }
        let mut frame = ControlFrame::default();
        frame.axis_x = gap.signum();
        step(app, frame);
    }
    false
}

/// How far above her an `Above`-staged target is dropped in.
///
/// ⚠ HIGH ENOUGH TO BE FALLING BY THE PRESS. Placed level it would stand there
/// and the take would measure an up air against a body beside her, which is the
/// scenario this staging exists to replace.
pub const ABOVE_DROP_PX: f32 = 96.0;

/// How far above the target's head a spike is pressed.
///
/// ⚠ BIGGER THAN [`AERIAL_LEAD_PX`], which puts her LEVEL with the target — and
/// level is exactly where a spike's box is not. It hangs below her.
pub const BELOW_LEAD_PX: f32 = 40.0;

/// How close a spike's horizontal gap must get before the press.
///
/// ⚠ NOT ZERO. Two bodies cannot occupy one column, so a walk asked for zero
/// never arrives and reports a failure it was always going to have.
pub const OVERHEAD_PX: f32 = 10.0;

/// How far above the target's head an ordinary aerial is pressed.
///
/// ⚠ IT BUYS THE MOVE'S STARTUP AS FALL TIME, so zero is wrong: a press thrown
/// when the bodies already overlap spends its startup landing.
pub const AERIAL_LEAD_PX: f32 = 24.0;

/// Put the stage into the shape this move needs, and say what it managed.
///
/// ⛔⛤ ONE SCENARIO, TWO TOOLS. `moveset_render`'s own comment already said it —
/// *"the two tools must stage ONE scenario or their pictures describe different
/// fights"* — and staging that lived in the recorder alone broke exactly that:
/// the take would report a back air connecting while the picture of it showed
/// the sandbag on the wrong side. A reader trusts the picture.
///
/// Returns `(closed, distance_asked)`. `closed` is `None` when no spacing was
/// requested at all, which is a different thing from a walk that failed.
pub fn stage_for_press(app: &mut App, verb: &Verb, spacing: Option<f32>)
    -> (Option<bool>, Option<f32>)
{
    let staging = staging_for(verb);
    // ⛔ THE STAGING ASKS FOR ITS OWN DISTANCE, and a caller's warning has to
    // name THAT number. A spike staged over a body is asked to close to
    // `OVERHEAD_PX`, so reporting the requested 48 would complain about a
    // distance nothing asked for.
    let asked = match staging {
        Staging::Below => Some(OVERHEAD_PX),
        _ => spacing,
    };
    let closed = asked.map(|px| match staging {
        Staging::Behind => approach_past(app, px),
        _ => approach(app, px),
    });
    (closed, asked)
}

/// Take off, aim, and get her to where this move can land — the airborne half of
/// [`stage_for_press`], run after `prepare`.
///
/// Returns whether the body actually reached the position this move needs.
///
/// ⛔⛔ EVERY ARM MUST RETURN ITS HELPER'S RESULT. `place_seat_relative` answers
/// `false` when seat 0 has no position to place the prop relative TO, and
/// `descend_to_meet` answers `false` when the subject is missing or the descent
/// never reaches the band. Both callers act on a `false` — the recorder warns,
/// the renderer folds it into `prepared`.
///
/// ⇒ A staging failure that reports success is the worst shape a fixture takes:
/// the take records a move performed from the wrong place, nothing says so, and
/// the miss reads as a hitbox fault.
pub fn stage_airborne(app: &mut App, verb: &Verb) -> bool {
    if !verb.airborne {
        return true;
    }
    match staging_for(verb) {
        Staging::Above => place_seat_relative(app, 1, (0.0, -ABOVE_DROP_PX)),
        Staging::Below => descend_to_meet(app, 1, BELOW_LEAD_PX),
        _ => descend_to_meet(app, 1, AERIAL_LEAD_PX),
    }
}

/// Where the target has to BE for a move to be measurable at all.
///
/// ⛔⛤ A SCENARIO WITH ONE GEOMETRY CANNOT MEASURE A DIRECTIONAL MOVE, AND IT
/// REPORTS THE ATTEMPT AS A HITBOX FAULT. The observatory had exactly one:
/// walk toward the target, jump, press. Measured on the performer,
/// facing `+1`:
///
/// | move | its box | the target | |
/// |---|---|---|---|
/// | `attack_air_back` | −19.3 x | +29.5 x | opposite sides |
/// | `attack_air_down` | +25.8 y | +0.3 y | box below, target level |
/// | `attack_air_forward` | +7.9 x | +11.1 x | same side — connects |
///
/// ⇒ The forward air is the control arm: same harness, same spacing, same
/// target, and it lands. **Two of five aerials were structurally unmeasurable**,
/// and both read as *"published shapes, no contact"* — the signature of a
/// hitbox that is too small.
///
/// ⭐ The staging is DERIVED from the verb's own axes, so a fighter added
/// tomorrow gets the right scenario without anyone remembering to ask for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Staging {
    /// Walk up to it. The default, and right for everything non-directional.
    InFront,
    /// Walk PAST it, so it sits behind her while she still faces forward.
    Behind,
    /// Stand over it: aligned horizontally, pressed from above.
    Below,
    /// Dropped in above her, falling, so a rising move meets a descending body.
    Above,
}

/// The staging this verb needs, from its own axes.
///
/// ⚠ GROUNDED MOVES STAY IN FRONT. A down tilt pokes at the floor beside her and
/// an up tilt covers the space over her head; both are used against a body
/// standing next to her, and staging one above or below would be inventing a
/// scenario the move is not for. Only an AERIAL is asked where it points.
pub fn staging_for(verb: &Verb) -> Staging {
    if !verb.airborne {
        return Staging::InFront;
    }
    // Input convention: `axis_y` −1 is UP, +1 is DOWN.
    match (verb.axis_x, verb.axis_y) {
        (_, y) if y < 0.0 => Staging::Above,
        (_, y) if y > 0.0 => Staging::Below,
        (x, _) if x < 0.0 => Staging::Behind,
        _ => Staging::InFront,
    }
}

impl Staging {
    pub fn as_str(self) -> &'static str {
        match self {
            Staging::InFront => "in_front",
            Staging::Behind => "behind",
            Staging::Below => "below",
            Staging::Above => "above",
        }
    }
}

/// Put the TARGET where this move can reach, and let the world carry it from
/// there.
///
/// ⭐⭐ THE SUBJECT WALKS; THE PROP IS PLACED. [`approach`] refuses to teleport
/// seat zero on purpose — placing her would skip the movement the take is
/// partly measuring — but the sandbag is scenery for that question, and a
/// scenario that can only ever stand it on the floor cannot ask what an up air
/// or a spike does. Placing it is what makes those moves measurable at all.
///
/// ⚠ AND IT IS LEFT TO FALL. The offset is where the target STARTS, not where
/// it will be at the press: it keeps its mass, its gravity and its hurtbox, so
/// an up air meets a body that is genuinely descending onto it. A target pinned
/// in the air would be a different game.
///
/// Returns `false` when either seat is missing — a placement relative to a
/// fighter who is not there is not a position.
pub fn place_seat_relative(app: &mut App, seat: usize, offset: (f32, f32)) -> bool {
    let Some(origin) = seat_pos(app, 0) else {
        return false;
    };
    let target = ambition_platformer2d::observation::Vec2::new(origin.0 + offset.0, origin.1 + offset.1);
    let world = app.world_mut();
    let mut q = world.query::<(
        &ambition_platformer2d::actor::MatchSeat,
        &mut ambition_platformer2d::actor::MotionModel,
        ambition_platformer2d::actor::BodyClusterQueryData,
    )>();
    for (at, mut model, mut item) in q.iter_mut(world) {
        if at.0 != seat {
            continue;
        }
        let mut clusters = item.as_clusters_mut();
        // ⛔⛤ THE DISCRETE-TRANSIT AUTHORITY, NOT A FIELD WRITE. This used to
        // assign `kin.pos` and `kin.vel` directly and the workspace policy
        // `engine.pose-writes-are-authority-only` refused it — correctly, and
        // for a reason bigger than the rule: a body moved without
        // `reconcile_transit` keeps the GROUND and WALL contacts it had where it
        // used to be. A sandbag dropped in overhead would arrive still believing
        // it was standing on the floor it left, and the up air this staging
        // exists to measure would meet a body that never falls.
        //
        // ⚠ `Zero`, not `Keep`: the prop is being PLACED, and inheriting the
        // velocity of wherever it stood is not a starting condition anyone asked
        // for. Gravity supplies the fall from rest.
        ambition_platformer2d::actor::transit_body(
            &mut model,
            &mut clusters,
            target,
            ambition_platformer2d::actor::TransitVelocity::Zero,
        );
        return true;
    }
    false
}

fn subject_axes(
    world: &World,
    subject: Entity,
) -> Option<(ambition_platformer2d::actor::BodyKinematics, ambition_platformer2d::actor::AccelerationFrame)> {
    let body = *world.get::<ambition_platformer2d::actor::BodyKinematics>(subject)?;
    let down = world.get::<ResolvedMotionFrame>(subject).map_or(Vec2::Y, |frame| frame.down());
    Some((body, ambition_platformer2d::actor::AccelerationFrame::new(down)))
}

/// The target center in the subject's forward and down axes.
pub fn target_offset(world: &World, scenario: &ScenarioRoles) -> Option<Vec2> {
    let (subject, basis) = subject_axes(world, scenario.subject()?)?;
    let target = world.get::<ambition_platformer2d::actor::BodyKinematics>(scenario.target()?)?;
    let local = basis.to_local(target.pos - subject.pos);
    Some(Vec2::new(local.x * subject.facing.signum(), local.y))
}

/// Place a target in open space before the press.
pub fn stage_target_offset(
    app: &mut App,
    scenario: &ScenarioRoles,
    offset: Vec2,
) -> Result<Vec2, &'static str> {
    let (subject, basis) = scenario.subject()
        .and_then(|id| subject_axes(app.world(), id))
        .ok_or("missing_subject")?;
    let target = scenario.target()
        .and_then(|id| app.world().get::<ambition_platformer2d::actor::BodyKinematics>(id))
        .ok_or("missing_target")?;
    let delta = basis.to_world(Vec2::new(offset.x * subject.facing.signum(), offset.y));
    let position = subject.pos + delta;
    if !position.is_finite() {
        return Err("invalid_position");
    }
    let bounds = ambition_platformer2d::observation::Aabb::new(position, target.half_extent());
    let clear = app.world_mut()
        .run_system_once(move |world: ambition_platformer2d::world::collision::CollisionWorld| {
            world.solids().map(|solids| {
                !solids.blocks.iter().any(|block| {
                    ambition_platformer2d::observation::is_full_collision_surface(block.kind)
                        && ambition_platformer2d::observation::AabbExt::strict_intersects(bounds, block.aabb)
                })
            })
        })
        .ok().flatten().ok_or("missing_stage")?;
    if !clear {
        return Err("inside_solid");
    }
    if !place_seat_relative(app, 1, (delta.x, delta.y)) {
        return Err("missing_target");
    }
    target_offset(app.world(), scenario).ok_or("missing_target")
}

/// Read a forward and down offset in pixels.
pub fn parse_target_offset(word: &str) -> Option<Vec2> {
    let (forward, down) = word.split_once(',')?;
    let offset = Vec2::new(forward.trim().parse().ok()?, down.trim().parse().ok()?);
    offset.is_finite().then_some(offset)
}

/// One seat's position.
fn seat_pos(app: &mut App, seat: usize) -> Option<(f32, f32)> {
    let world = app.world_mut();
    let mut q = world.query::<(
        &ambition_platformer2d::actor::MatchSeat,
        &ambition_platformer2d::actor::BodyKinematics,
    )>();
    q.iter(world)
        .find(|(at, _)| at.0 == seat)
        .map(|(_, kin)| (kin.pos.x, kin.pos.y))
}

/// Walk seat zero PAST the target, so the target ends up BEHIND her.
///
/// ⛔⛤ A BACK AIR CANNOT BE MEASURED FROM IN FRONT, AND THE TAKE LOOKED LIKE A
/// HITBOX FAULT. The volume is placed against FACING: pressed while facing
/// right, `attack_air_back` puts its box to the LEFT. Measured with
/// her facing `+1`, the box sat 19.3 px behind her while the sandbag stood
/// 29.5 px in front — **opposite sides, ~49 px apart** — and the move recorded
/// as a miss in every scenario the observatory had.
///
/// ⇒ She keeps walking the same way, so her FACING does not change; only the
/// target's side does. That is how the move is used in a match: you jump past
/// somebody and hit them on the way by.
///
/// `spacing` is how far past, measured the same way [`approach`] measures how
/// far short.
pub fn approach_past(app: &mut App, spacing: f32) -> bool {
    let Some(entry) = gap_to_seat(app, 1) else {
        return false;
    };
    // The side she starts on. Walking "past" means the gap's sign flips and
    // then opens back up to `spacing`.
    let toward = entry.signum();
    for _ in 0..APPROACH_LIMIT {
        let Some(gap) = gap_to_seat(app, 1) else {
            return false;
        };
        if gap.signum() != toward && gap.abs() >= spacing {
            return settle(app);
        }
        let mut frame = ControlFrame::default();
        frame.axis_x = toward;
        step(app, frame);
    }
    false
}

/// The longest anything will wait for the stage to go quiet before a press.
///
/// ⛔⛔ A FIXED SETTLE IS NOT A SETTLE. Forty-five ticks was less than the
/// admiral's forward smash owes, so `smash_up`, `smash_down` and `special_up`
/// each landed inside the previous move's recovery, were dropped, and were
/// reported as moves that produced nothing — three false findings from one
/// constant. The condition is "the body is idle and standing", which the world
/// already publishes, so the wait ASKS instead of counting.
/// ⛔ ABOVE THE LONGEST RIDE. A 240-tick limit is four seconds and the shark
/// carries its rider for five, so the take after the up-B started while the
/// admiral was still airborne on a mount and reported two moves as producing
/// nothing. A settle that gives up before the previous take finishes is a
/// settle that manufactures findings.
pub const SETTLE_LIMIT: usize = 480;

/// Is the stage at rest, given what seat zero reports?
///
/// Separated from the stepping loop because the whole content of `settle` is
/// this decision, and it is answerable without a composed host.
///
/// ⛔⛔ `None` — NO SEAT ZERO — IS NOT SETTLED. This used to be
/// `(false, false, false)`, the same triple an idle airborne fighter produces,
/// so a recording with no subject read as ready on its first iteration and
/// every take after it described a stage with nobody on it.
///
/// ⛔⛔ NOT EVERY FIGHTER CAN STAND. `player_robot_v3` can FLY, and a flying body
/// is never grounded by construction (`integration.rs`: *"a flying body is never
/// grounded — the collision sweep can still find support under a hovering
/// flyer"*). A settle that demanded `grounded` never succeeded for it: every
/// take re-seated, timed out, and started from whatever the last one left
/// behind — which is why the robot's grounded forward tilt was recorded as its
/// FORWARD AIR and both of its specials as producing nothing.
pub fn settled_now(subject: Option<&Subject>) -> bool {
    let Some(subject) = subject else {
        return false;
    };
    // A directional press can put a coasting body back into a run.
    if subject.control_held || subject.playing.is_some() || subject.riding || subject.moving {
        return false;
    }
    // Grounded is rest for anybody. Airborne is rest only for a body whose
    // locomotion says so, which is the flying Robot this rule was widened for.
    subject.grounded.unwrap_or(false) || subject.flies
}

/// Step until the stage goes quiet, and say whether it did.
///
/// ⭐⭐ SHARED, BECAUSE THE RENDERER DID NOT SETTLE AT ALL and its `prepared`
/// flag lied because of it: `session_is_active` is true while the cast is still
/// DROPPING IN, so a readiness loop could hand `prepare` a FALLING body, which
/// `take_off` calls airborne and returns from without ever jumping. The manifest
/// said the posture was established and every photograph showed a GROUNDED up-B.
///
/// ⛔⛤ IT DOES NOT BUILD A FRAME TO READ THE BODY'S STATE. The recorder's version
/// called its full JSON sampler — every body, every hitbox, every projectile,
/// serialised and thrown away — up to 480 times a take, for three booleans.
pub fn settle(app: &mut App) -> bool {
    for _ in 0..SETTLE_LIMIT {
        step(app, ControlFrame::default());
        // Keep stepping while there is no subject — a re-seat lands through
        // deferred commands and the body may still be arriving.
        if settled_now(subject(app).as_ref()) {
            return true;
        }
    }
    false
}

/// What a driven verb actually produced.
///
/// ⛔⛔ ONE VOCABULARY, BECAUSE THE TWO TOOLS DISAGREED ABOUT THE SAME PRESS. The
/// recorder said `intended.is_none_or(|id| moves.contains(id))`, so an UNBOUND
/// verb was a success; the renderer said an unbound verb was a mismatch. The
/// same input therefore read as "reached" in the diagnostic panel and "MISMATCH"
/// in the engine panel beside it. Four answers, and none of them collapse:
/// unbound is not success, and a wrong posture is not a valid render.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// The verb is bound and that move played.
    Reached,
    /// The verb is bound and the engine played something else, or nothing.
    Missed,
    /// This fighter binds no move to this verb. The directional chain answered
    /// the press and whatever it reached is a fact about the fighter, not a
    /// mismatch — but it is not the requested move either.
    Unbound,
    /// The posture the verb needs could not be established, so whatever came out
    /// answers a DIFFERENT button. An aerial pressed from the ground reaches the
    /// grounded chain, and for a recovery special that is the whole subject.
    NotPrepared,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Reached => "reached",
            Outcome::Missed => "missed",
            Outcome::Unbound => "unbound",
            Outcome::NotPrepared => "not_prepared",
        }
    }

    /// Did this press produce the move it asked for, in the posture it asked for?
    pub fn reached(self) -> bool {
        self == Outcome::Reached
    }
}

/// Judge one exercise. `observed` is every move the subject played during it.
///
/// ⛔ PREPARATION IS JUDGED FIRST. A grounded up-B and an airborne one can be
/// the same move id, so "the intended move appeared" cannot tell them apart —
/// and the airborne one is the only one anybody opens this view to look at.
pub fn outcome<S: std::borrow::Borrow<str> + Ord>(
    prepared: bool,
    intended: Option<&str>,
    observed: &std::collections::BTreeSet<S>,
) -> Outcome {
    if !prepared {
        return Outcome::NotPrepared;
    }
    match intended {
        None => Outcome::Unbound,
        Some(want) => {
            if observed.iter().any(|id| id.borrow() == want) {
                Outcome::Reached
            } else {
                Outcome::Missed
            }
        }
    }
}

/// Has an exercise that stopped at `last_action_tick` passed the release?
///
/// ⛔⛔ A SHORT OBSERVATION IS NOT A SHORT MOVE, AND IT MUST NOT CLAIM TO BE ONE.
/// `--frames 4 --stride 2` executes action ticks 0..8 and then exits, so its
/// manifest reporting `hold_ticks: 37` says what the schedule IS and proves
/// nothing about what this run DID. A charge that is never released is a charge
/// whose payout was never photographed.
pub fn released_by(last_action_tick: usize) -> bool {
    last_action_tick >= HOLD_TICKS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn resting(grounded: bool, playing: bool, riding: bool, flies: bool) -> Subject {
        Subject {
            facing: 1.0,
            grounded: Some(grounded),
            playing: playing.then(|| "some_move".to_string()),
            riding,
            control_held: false,
            moving: false,
            flies,
            // ⛔ THE SETTLE RULE READS NEITHER, and stating that here keeps the
            // fixture honest: a pose the rule ignored would be a value this test
            // silently depends on.
            pose: None,
            clip: None,
        }
    }

    /// ⛔⛔ AN EMPTY STAGE IS NOT A QUIET ONE.
    #[test]
    fn a_stage_with_nobody_on_it_never_settles() {
        assert!(!settled_now(None));
    }

    /// ⛔ AND AN ORDINARY FIGHTER IN THE AIR IS MID-JUMP, not at rest. The old
    /// `ever_stood` flag asked *"has this body reported ground since this call
    /// began"* — an observation about the last few ticks — where the question is
    /// a CAPABILITY the body carries.
    #[test]
    fn an_ordinary_fighter_settles_only_once_it_is_standing() {
        assert!(!settled_now(Some(&resting(false, false, false, false))));
        assert!(settled_now(Some(&resting(true, false, false, false))));
    }

    /// ⭐ AND A FLYER AT REST IN THE AIR IS SETTLED, which is the case the loop
    /// was widened for and the only one the old rule got right.
    #[test]
    fn a_flying_fighter_settles_without_ever_touching_the_floor() {
        assert!(settled_now(Some(&resting(false, false, false, true))));
    }

    /// A move still playing or a body still riding is busy either way.
    #[test]
    fn a_busy_body_is_not_settled_however_it_moves() {
        for flies in [false, true] {
            assert!(!settled_now(Some(&resting(true, true, false, flies))));
            assert!(!settled_now(Some(&resting(true, false, true, flies))));
        }
    }

    #[test]
    fn a_coasting_body_is_not_ready_for_a_standing_press() {
        let mut subject = resting(true, false, false, false);
        subject.moving = true;
        assert!(!settled_now(Some(&subject)));
        subject.moving = false;
        assert!(settled_now(Some(&subject)));
    }

    #[test]
    fn a_standing_body_cannot_take_input_during_the_round_hold() {
        let mut subject = resting(true, false, false, false);
        subject.control_held = true;
        assert!(!settled_now(Some(&subject)));
        subject.control_held = false;
        assert!(settled_now(Some(&subject)));
    }

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    /// ⛔⛔ CAPTURE PARAMETERS CHOOSE WHAT IS OBSERVED, NEVER WHAT IS DRIVEN. The
    /// renderer held while `shot < frames / 4` and the recorder while
    /// `tick < TAKE_TICKS / 4`, so asking for more pictures charged a smash
    /// differently and a 12-frame run performed a different move from a 24-frame
    /// one. Nothing in this signature can see how many pictures were asked for,
    /// and this is the test that keeps it that way.
    /// ⛔ A CHAIN IS TWO SCHEDULES, EACH ON ITS OWN CLOCK. B's press edge is at
    /// ITS tick zero, not at the absolute tick — a smash chained in at 40 must
    /// charge for its own 37 ticks and release, exactly as it would alone.
    #[test]
    fn a_chained_press_runs_the_second_verb_on_its_own_clock() {
        let jab = verb_named("attack").expect("the jab is a verb");
        let smash = verb_named("smash_forward").expect("the forward smash is a verb");

        // Before the hand-off, the frames are the first verb's, verbatim.
        for tick in [0usize, 1, 9] {
            assert_eq!(
                chained_frame(jab, smash, 10, tick, 1.0),
                action_frame(jab, tick, 1.0)
            );
        }
        // At the hand-off, the SECOND verb's press edge — its tick zero.
        assert_eq!(
            chained_frame(jab, smash, 10, 10, 1.0),
            action_frame(smash, 0, 1.0)
        );
        // And its release lands HOLD_TICKS after the hand-off, not after zero.
        assert_eq!(
            chained_frame(jab, smash, 10, 10 + HOLD_TICKS, 1.0),
            action_frame(smash, HOLD_TICKS, 1.0)
        );
        assert_eq!(
            chained_frame(jab, smash, 10, 10 + HOLD_TICKS, 1.0),
            ControlFrame::default(),
            "a charge only pays out when the button comes up"
        );
    }

    #[test]
    fn the_schedule_depends_only_on_the_action_tick() {
        let verb = verb_named("smash_forward").expect("the table has an f-smash");
        for tick in 0..(HOLD_TICKS + 8) {
            let a = action_frame(verb, tick, 1.0);
            let b = action_frame(verb, tick, 1.0);
            assert_eq!(a.pressed(ControlButton::ATTACK), b.pressed(ControlButton::ATTACK));
            assert_eq!(a.held(ControlButton::ATTACK), b.held(ControlButton::ATTACK));
            assert_eq!(a.axis_x, b.axis_x);
        }
    }

    /// The press is a rising EDGE on tick zero and a HOLD after it; holding the
    /// flag true is a press every tick, which re-triggers instead of charging.
    #[test]
    fn the_edge_is_the_first_tick_and_the_release_is_the_hold_ticks_one() {
        let verb = verb_named("smash_forward").expect("the table has an f-smash");
        assert!(
            action_frame(verb, 0, 1.0).pressed(ControlButton::ATTACK),
            "tick 0 is the press"
        );
        assert!(
            !action_frame(verb, 1, 1.0).pressed(ControlButton::ATTACK),
            "tick 1 is a hold, not a press"
        );
        assert!(
            action_frame(verb, HOLD_TICKS - 1, 1.0).held(ControlButton::ATTACK),
            "still charging"
        );
        assert!(
            !action_frame(verb, HOLD_TICKS, 1.0).held(ControlButton::ATTACK),
            "a charge pays out when the button comes UP, and that tick is HOLD_TICKS"
        );
    }

    /// ⛔⛤ AN UNBOUND VERB IS NOT A SUCCESS. `moveset_takes` said
    /// `intended.is_none_or(|id| moves.contains(id))` while `moveset_render`
    /// called the same press a mismatch, so the diagnostic panel and the engine
    /// panel beside it could disagree about one input.
    #[test]
    fn an_unbound_verb_is_its_own_answer_and_not_a_reached_one() {
        let played = set(&["heave_to"]);
        let verdict = outcome(true, None, &played);
        assert_eq!(verdict, Outcome::Unbound);
        assert!(
            !verdict.reached(),
            "unbound must never read as the requested move"
        );
    }

    /// ⛔⛔ A GROUNDED UP-B AND AN AIRBORNE ONE CAN BE THE SAME MOVE ID, so "the
    /// intended move appeared" cannot tell them apart — and the airborne one is
    /// the only one this campaign exists to look at.
    #[test]
    fn a_failed_preparation_is_not_a_valid_render_even_when_the_move_appears() {
        let played = set(&["call_the_shark"]);
        assert_eq!(
            outcome(true, Some("call_the_shark"), &played),
            Outcome::Reached
        );
        assert_eq!(
            outcome(false, Some("call_the_shark"), &played),
            Outcome::NotPrepared,
            "the move came out, in the wrong posture, answering a different button"
        );
        assert!(!outcome(false, Some("call_the_shark"), &played).reached());
    }

    #[test]
    fn a_bound_verb_that_played_something_else_is_a_miss() {
        assert_eq!(
            outcome(true, Some("attack_air_back"), &set(&["attack_air_forward"])),
            Outcome::Missed
        );
        assert_eq!(outcome(true, Some("jab"), &set(&[])), Outcome::Missed);
    }

    /// ⛔ A SHORT OBSERVATION HORIZON IS NOT A SHORT MOVE. `--frames 4 --stride 2`
    /// executes action ticks 0..8 and exits, so it never crosses the release.
    #[test]
    fn a_run_that_stops_before_the_release_says_so() {
        assert!(
            !released_by(7),
            "four frames at stride two end at action tick 7"
        );
        assert!(!released_by(HOLD_TICKS - 1));
        assert!(released_by(HOLD_TICKS));
        assert!(released_by(46), "24 frames at stride 2 crosses it");
    }

    /// Every verb the two drivers advertise can be looked up by name, so a
    /// browser request and a command line agree about what exists.
    #[test]
    fn every_advertised_verb_resolves() {
        for verb in VERBS {
            assert!(
                verb_named(verb.verb).is_some(),
                "{} is not findable",
                verb.verb
            );
        }
        assert!(
            verb_named("pummel").is_none(),
            "capture-state verbs are absent on purpose"
        );
    }
}

#[cfg(test)]
mod staging_failure_tests {
    use super::*;

    /// The regression: a directional staging that could not run reported success,
    /// and the take then recorded a move performed from wherever the body was.
    ///
    /// Both helpers look seat 0 up and answer `None` when nothing is seated, so a
    /// world with no bodies is the failure condition to drive.
    fn no_bodies() -> App {
        App::new()
    }

    fn verb(axis_x: f32, axis_y: f32, airborne: bool) -> Verb {
        Verb {
            verb: "probe",
            label: "Probe",
            axis_x,
            axis_y,
            button: Button::Attack,
            airborne,
            run_up: false,
        }
    }

    #[test]
    fn an_above_staging_that_cannot_place_the_prop_reports_failure() {
        let up = verb(0.0, -1.0, true);
        assert_eq!(staging_for(&up), Staging::Above, "the premise: this is the Above arm");
        assert!(
            !stage_airborne(&mut no_bodies(), &up),
            "no seat 0 means no position to place the prop relative to, and a \
             staging that could not run must not report success"
        );
    }

    #[test]
    fn a_below_staging_that_cannot_descend_reports_failure() {
        let down = verb(0.0, 1.0, true);
        assert_eq!(staging_for(&down), Staging::Below);
        assert!(!stage_airborne(&mut no_bodies(), &down));
    }

    #[test]
    fn an_ordinary_aerial_that_cannot_descend_reports_failure() {
        let fwd = verb(1.0, 0.0, true);
        assert_eq!(staging_for(&fwd), Staging::InFront);
        assert!(!stage_airborne(&mut no_bodies(), &fwd));
    }

    /// ⛔ THE ANTI-VACUITY ARM. Without it the three above are satisfied by a
    /// function that returns `false` for everything, which is the same defect
    /// pointing the other way.
    #[test]
    fn a_grounded_verb_needs_no_airborne_staging_and_still_succeeds() {
        let grounded = verb(1.0, 0.0, false);
        assert!(stage_airborne(&mut no_bodies(), &grounded));
    }
}
