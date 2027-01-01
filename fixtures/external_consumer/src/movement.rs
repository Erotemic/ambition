//! Two controllers that share the collision and rollback rules of the game.

use ambition_platformer2d::movement::*;
use serde::{Deserialize, Serialize};

pub struct WallRunner;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(crate = "ambition_platformer2d::movement::serde", deny_unknown_fields)]
pub struct WallRunParams {
    pub speed: f32,
    pub seconds: f32,
}

impl MotionKernel for WallRunner {
    const ID: &'static str = "outlander.wall_runner";
    const CLIPS: &'static [&'static str] = &["wall_run"];
    type Params = WallRunParams;
    type State = f32;

    fn problems(params: &Self::Params) -> Vec<String> {
        if [params.speed, params.seconds]
            .iter()
            .all(|n| n.is_finite() && *n > 0.0)
        {
            vec![]
        } else {
            vec!["speed and seconds must be finite and positive".into()]
        }
    }

    fn step(params: &Self::Params, left: &mut f32, body: &mut KernelBody<'_, '_>) -> KernelTurn {
        if body.launched() {
            *left = 0.0;
            return KernelTurn::Walk;
        }
        if body.on_ground() {
            *left = params.seconds;
        }
        if *left <= 0.0 || !body.held(MovementAction::Jump) {
            return KernelTurn::Walk;
        }
        let Some(wall) = body.wall_within(2.0 * body.speed_scale()) else {
            return KernelTurn::Walk;
        };
        let up = -body.down();
        let tangent = (up - wall.normal * up.dot(wall.normal)).normalize_or_zero();
        if tangent == Vec2::ZERO {
            return KernelTurn::Walk;
        }
        *left = (*left - body.dt()).max(0.0);
        body.set_velocity(tangent * params.speed * body.speed_scale());
        body.slide();
        body.pose(0);
        KernelTurn::Done
    }
}

pub struct TopDown;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(crate = "ambition_platformer2d::movement::serde", deny_unknown_fields)]
pub struct TopDownParams {
    pub speed: f32,
}

impl MotionKernel for TopDown {
    const ID: &'static str = "outlander.top_down";
    type Params = TopDownParams;
    type State = ();

    fn step(params: &Self::Params, _: &mut (), body: &mut KernelBody<'_, '_>) -> KernelTurn {
        let stick = body.input_stick();
        let heading = body.side() * stick.x + body.down() * stick.y;
        if !body.launched() {
            body.set_facing(stick.x);
            body.set_velocity(heading.clamp_length_max(1.0) * params.speed * body.speed_scale());
            body.ride_support();
        }
        body.slide();
        KernelTurn::Done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body<K: MotionKernel>(pos: Vec2, params: K::Params) -> BodyClusterScratch {
        let mut body = BodyClusterScratch::new_with_abilities(pos, AbilitySet::sandbox_all());
        body.kinematics.canonical_size = Vec2::splat(16.0);
        body.base_size.base_size = body.kinematics.canonical_size;
        body.model =
            MotionModel::of_spec(KernelEntry::spec::<K>(&params, Default::default()).unwrap());
        body
    }

    fn controllers() -> MotionKernels {
        MotionKernels::new(vec![
            KernelEntry::of::<WallRunner>().unwrap(),
            KernelEntry::of::<TopDown>().unwrap(),
        ])
        .unwrap()
    }

    fn advance(
        body: &mut BodyClusterScratch,
        world: &World,
        table: &MotionKernels,
        input: InputState,
        links: &[PortalLink],
    ) -> usize {
        let (model, mut clusters) = body.parts();
        let result = step_motion(
            model,
            &mut clusters,
            MotionStepContext {
                kernels: Some(table),
                world,
                input,
                admission: (!links.is_empty()).then_some(MotionAdmission {
                    links,
                    first: None,
                    budget: PieceBudget::COMPOSED,
                    span: StepSpan {
                        reroot: Some(Reroot {
                            closed: &[],
                            min_exit_speed: 0.0,
                        }),
                        ..StepSpan::WHOLE
                    },
                }),
                frame: MotionFrame::from_direction(Vec2::Y, 900.0),
                facing_intent: 0.0,
                dt: 1.0 / 60.0,
                contact: BodyContactField::NONE,
                pose_owned_externally: false,
                recovery_commitment_outstanding: false,
            },
        );
        assert!(
            result.events.motion_refusal.is_none(),
            "{:?}",
            result.events.motion_refusal
        );
        result.events.chart_changes.len()
    }

    #[test]
    fn a_wall_run_resumes_at_the_same_tick_after_rewind() {
        let table = controllers();
        let mut runner = body::<WallRunner>(
            Vec2::new(191.5, 492.0),
            WallRunParams {
                speed: 150.0,
                seconds: 0.8,
            },
        );
        let world = World::new(
            "cliffs",
            Vec2::splat(2000.0),
            Vec2::ZERO,
            vec![
                Block::solid("floor", Vec2::new(0.0, 500.0), Vec2::new(1000.0, 40.0)),
                Block::solid("cliff", Vec2::new(200.0, 100.0), Vec2::new(40.0, 400.0)),
            ],
        );
        runner.ground.on_ground = true;
        runner.kinematics.facing = 1.0;
        let mut jump = InputState::default();
        jump.movement.set(
            MovementAction::Jump,
            Edge {
                held: true,
                ..Edge::NONE
            },
        );
        advance(&mut runner, &world, &table, jump.clone(), &[]);
        assert!(runner.kinematics.pos.y < 492.0);
        let facts =
            BodyMotionFacts::from_model_with(&runner.model, &Default::default(), Some(&table));
        assert_eq!(facts.kernel_clip, Some("wall_run"));
        let saved = encode_state(&runner.model);
        let mut replay = runner.clone();
        let simulate = |body: &mut BodyClusterScratch| {
            let mut trace = Vec::new();
            for tick in 0..300 {
                if tick == 17 {
                    body.flight
                        .stage_launch(Vec2::new(-150.0, -300.0), false, Default::default());
                }
                advance(body, &world, &table, jump.clone(), &[]);
                if tick == 17 {
                    assert!(body.kinematics.vel.x < 0.0);
                }
                trace.extend(encode_state(&body.model));
                trace.extend(encode_state(&body.kinematics));
            }
            checksum_bytes(&trace)
        };
        let expected = simulate(&mut runner);
        replay.model = decode_state(&saved).unwrap();
        assert_eq!(simulate(&mut replay), expected);
        assert_eq!(runner, replay);
    }

    #[test]
    fn both_controllers_cross_a_portal_and_ride_a_lift() {
        let table = controllers();
        let open = World::new("air", Vec2::splat(2000.0), Vec2::ZERO, vec![]);
        let aperture = |pos, normal| PortalAperture {
            frame: PortalFrame::fixed(pos, normal),
            half_length: 40.0,
        };
        let links = PortalLink::both_ways(
            0,
            (
                aperture(Vec2::new(100.0, 300.0), -Vec2::Y),
                aperture(Vec2::new(600.0, 100.0), Vec2::Y),
            ),
            MapConvention::Reflection,
        );
        let mut lift = Block::solid("lift", Vec2::new(0.0, 500.0), Vec2::new(500.0, 64.0));
        lift.velocity = Vec2::new(1.0, 0.0);
        let room = World::new("lift", Vec2::splat(2000.0), Vec2::ZERO, vec![lift]);
        let start = Vec2::new(100.0, 298.5);
        for mut traveller in [
            body::<WallRunner>(
                start,
                WallRunParams {
                    speed: 200.0,
                    seconds: 1.0,
                },
            ),
            body::<TopDown>(start, TopDownParams { speed: 300.0 }),
        ] {
            traveller.kinematics.vel = Vec2::new(0.0, 300.0);
            let mut rider = traveller.clone();
            assert_eq!(
                advance(
                    &mut traveller,
                    &open,
                    &table,
                    InputState::with_axes(0.0, 1.0),
                    &links
                ),
                1
            );
            assert!(traveller.kinematics.pos.x > 500.0);
            let before_hit = encode_state(&traveller.model);
            let mut replay = traveller.clone();
            replay.model = decode_state(&before_hit).unwrap();
            for target in [&mut traveller, &mut replay] {
                target
                    .flight
                    .stage_launch(Vec2::new(-240.0, -200.0), false, Default::default());
                advance(target, &open, &table, InputState::default(), &[]);
                assert!(target.kinematics.vel.x < 0.0);
            }
            assert_eq!(traveller, replay);
            rider.kinematics.pos = Vec2::new(100.0, 492.0);
            rider.kinematics.vel = Vec2::ZERO;
            rider.ground.on_ground = true;
            advance(&mut rider, &room, &table, InputState::default(), &[]);
            assert!(rider.kinematics.pos.x > 100.0, "{:?}", rider.kinematics);
        }
    }
}
