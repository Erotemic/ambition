//! What a player feels at a ledge, over whole approaches rather than one probe.

use super::*;
use crate::body_clusters::BodyClusterScratch;
use crate::movement::*;
use crate::world::Block;
use crate::{AbilitySet, LocalAxes, MotionFrame};

const DT: f32 = 1.0 / 60.0;
const LIP: Vec2 = Vec2::new(1000.0, 600.0);
const BODY: Vec2 = Vec2::new(30.0, 48.0);

/// Rules that let a body flow over a lip, and catch only one that asks.
fn flowing() -> LedgeRules {
    LedgeRules {
        fall_snap: false,
        wait_for_hands: true,
        vault_reach: 76.0,
        vault_max_fall: 360.0,
        vault_time: 0.24,
        vault_keep: 1.0,
        vault_boost: 0.0,
        vault_speed_cap: 900.0,
        settle_time: 0.06,
        act_delay: 0.0,
        toward_delay: 0.05,
        ..LedgeRules::LEGACY
    }
}

#[derive(Clone, Copy, Default)]
struct Pad {
    x: f32,
    y: f32,
    jump: bool,
    hold: bool,
}

struct Approach {
    world: World,
    body: BodyClusterScratch,
    tuning: MovementTuning,
}

impl Approach {
    /// A solid block with its lip at `LIP`, on a floor `height` below the lip.
    fn new(rules: LedgeRules, height: f32, start: Vec2) -> Self {
        let mut abilities = AbilitySet::sandbox_all();
        abilities.fly = false;
        abilities.fly_toggle = false;
        let world = World::new(
            "approach",
            Vec2::new(3000.0, 2000.0),
            start,
            vec![
                Block::solid("floor", Vec2::new(0.0, LIP.y + height), Vec2::new(3000.0, 60.0)),
                Block::solid("ledge", LIP, Vec2::new(600.0, height)),
            ],
        );
        let mut body = BodyClusterScratch::new_with_abilities(start, abilities);
        body.kinematics.canonical_size = BODY;
        body.base_size.base_size = BODY;
        Self { world, body, tuning: MovementTuning { ledge: rules, ..DEFAULT_TUNING } }
    }

    fn step(&mut self, pad: Pad) -> Vec<MovementOp> {
        let mut input = InputState { axes: LocalAxes::new(pad.x, pad.y), control_dt: DT, ..Default::default() };
        if pad.jump || pad.hold {
            input.set_movement(MovementAction::Jump, Edge { pressed: pad.jump, held: true, released: false });
        }
        let (model, mut clusters) = self.body.parts();
        model.apply_spec(MotionModelSpec::AxisSwept(self.tuning.axis_swept_params()));
        step_motion(
            model,
            &mut clusters,
            MotionStepContext {
                kernels: None,
                admission: None,
                world: &self.world,
                input,
                frame: MotionFrame::from_direction(Vec2::new(0.0, 1.0), self.tuning.gravity),
                facing_intent: pad.x,
                dt: DT,
                contact: body_contact::BodyContactField::NONE,
                pose_owned_externally: false,
                recovery_commitment_outstanding: false,
            },
        )
        .events
        .operations
        .to_vec()
    }

    fn pos(&self) -> Vec2 {
        self.body.kinematics.pos
    }

    fn hangs(&self) -> bool {
        matches!(&self.body.model, MotionModel::AxisSwept(axis)
            if axis.state.ledge_grab.is_some_and(|grab| !grab.climbing))
    }

    /// A fast fall clear of the wall, the stick toward it, until the body hangs.
    fn hanging(rules: LedgeRules) -> Self {
        let mut it = Self::new(rules, 700.0, Vec2::new(LIP.x - 23.0, LIP.y + 8.0));
        it.body.kinematics.vel = Vec2::new(0.0, 500.0);
        for _ in 0..40 {
            it.step(Pad { x: 0.5, ..Default::default() });
            if it.hangs() {
                return it;
            }
        }
        panic!("the body never hung on the ledge");
    }
}

/// The ledge jump took the press but left it in the buffer, so the next tick
/// spent the double jump on the same press.
#[test]
fn one_press_on_a_ledge_is_one_jump() {
    for rules in [LedgeRules::LEGACY, flowing()] {
        let mut it = Approach::hanging(rules);
        for _ in 0..10 {
            it.step(Pad::default());
        }
        assert!(it.hangs());
        let mut jumps = vec![];
        for tick in 0..20 {
            jumps.extend(
                it.step(Pad { jump: tick == 0, hold: true, ..Default::default() })
                    .into_iter()
                    .filter(|op| matches!(op, MovementOp::LedgeJump | MovementOp::Jump | MovementOp::DoubleJump)),
            );
        }
        assert_eq!(jumps, vec![MovementOp::LedgeJump]);
    }
}

/// A press just after the catch is answered. With `act_delay` on, it waits for
/// the delay to end and is not lost.
#[test]
fn an_early_press_on_a_ledge_is_not_lost() {
    for act_delay in [0.0, 0.06] {
        let mut it = Approach::hanging(LedgeRules { act_delay, ..flowing() });
        let mut ops = it.step(Pad { jump: true, hold: true, ..Default::default() });
        for _ in 0..8 {
            ops.extend(it.step(Pad { hold: true, ..Default::default() }));
        }
        assert!(ops.contains(&MovementOp::LedgeJump), "act_delay {act_delay}: {ops:?}");
    }
}

/// A run and jump at a lip that the jump does not clear goes over it with no
/// stop and no jump in position, and comes out at a run.
#[test]
fn a_running_jump_flows_over_a_lip() {
    for (height, distance) in [(72.0, 120.0), (88.0, 80.0), (104.0, 40.0), (104.0, 120.0), (124.0, 80.0)] {
        let mut it = Approach::new(flowing(), height, Vec2::new(LIP.x - distance - 250.0, LIP.y + height - BODY.y * 0.5));
        let (mut jumped, mut over) = (false, false);
        let mut run = 0.0f32;
        for _ in 0..240 {
            let press = !jumped && it.pos().x + BODY.x * 0.5 >= LIP.x - distance;
            jumped |= press;
            if !jumped {
                run = it.body.kinematics.vel.x;
            }
            let before = it.pos();
            it.step(Pad { x: 1.0, jump: press, hold: jumped, ..Default::default() });
            let moved = (it.pos() - before).length();
            assert!(!it.hangs(), "height {height} from {distance}: stopped to hang");
            if jumped {
                assert!((0.5..=12.0).contains(&moved), "height {height} from {distance}: moved {moved} in one tick");
            }
            if it.pos().x > LIP.x + 60.0 {
                over = true;
                break;
            }
        }
        assert!(over, "height {height} from {distance}: never got over");
        assert!(it.pos().y < LIP.y, "height {height} from {distance}: ended below the lip");
        assert!(it.body.kinematics.vel.x > run * 0.8, "height {height}: out at {} from {run}", it.body.kinematics.vel.x);
    }
}

/// A player who falls past a ledge and asks for nothing keeps falling.
#[test]
fn a_fall_that_asks_for_nothing_is_not_caught() {
    for speed in [30.0, 300.0, 600.0] {
        let mut it = Approach::new(flowing(), 700.0, Vec2::new(LIP.x - 17.0, LIP.y - 60.0));
        it.body.kinematics.vel = Vec2::new(0.0, speed);
        for _ in 0..40 {
            it.step(Pad::default());
            assert!(!it.hangs(), "caught at {speed}");
        }
        assert!(it.pos().y > LIP.y + 60.0);
    }
}

/// A stick that leans up a little on a walk into a wall does not start a
/// climb. One that is held up does.
#[test]
fn a_walk_with_the_stick_a_little_up_stays_on_the_floor() {
    let climbs = |deadzone: f32, y: f32| {
        let mut it = Approach::new(flowing(), 120.0, Vec2::new(LIP.x - 120.0, LIP.y + 120.0 - BODY.y * 0.5));
        it.tuning.wall_climb_deadzone = deadzone;
        let floor = it.pos().y;
        (0..60).any(|_| {
            it.step(Pad { x: 1.0, y, ..Default::default() });
            it.pos().y < floor - 4.0
        })
    };
    assert!(climbs(0.25, -0.4), "control: the lower threshold lifts the body");
    assert!(!climbs(0.5, -0.4));
    assert!(climbs(0.5, -0.9), "up still climbs");
}

#[test]
fn a_vault_carries_the_speed_into_the_lip_only_while_the_stick_is_held() {
    for (speed, fly, boost, held, expected) in [
        (760.0, true, 0.0, true, 760.0),
        (500.0, false, 0.0, true, 500.0),
        (270.0, false, 0.0, true, 270.0),
        (270.0, false, 40.0, true, 310.0),
        (760.0, true, 0.0, false, 0.0),
    ] {
        let mut it = Approach::new(LedgeRules { vault_boost: boost, ..flowing() }, 200.0, LIP + Vec2::new(-16.0, 8.0));
        it.tuning.max_run_speed = 270.0;
        it.tuning.flight_terminal_speed = speed;
        it.body.abilities.abilities.fly = fly;
        it.body.flight.fly_enabled = fly;
        it.body.kinematics.vel = Vec2::new(speed, 0.0);
        let start = it.step(Pad { x: 1.0, ..Default::default() });
        assert!(start.contains(&MovementOp::LedgeClimbStart), "at {speed}: {start:?}");
        let ticks = (1..=30).find(|_| {
            it.step(Pad { x: if held { 1.0 } else { 0.0 }, ..Default::default() }).contains(&MovementOp::LedgeClimbFinish)
        }).expect("the body clears the lip");
        if fly {
            assert!(ticks <= 6, "a flyer spent {ticks} ticks on the lip");
            assert!(it.body.flight.fly_enabled && !it.body.ground.on_ground);
        } else {
            assert!(it.body.ground.on_ground);
        }
        assert!((it.body.kinematics.vel.x - expected).abs() < 0.01, "at {speed}: {:?}", it.body.kinematics.vel);
    }
}
