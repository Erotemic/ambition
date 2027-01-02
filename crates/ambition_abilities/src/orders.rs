//! A walk uses the same control gate as other movement orders.
use ambition_characters::control::CommandedMove;
use ambition_combat::place::WhoReads;
use ambition_combat_port::{
    LaunchPort, Who,
    orders::{WALK_DOMAIN, WalkToPort},
};
use ambition_extension_host::{
    ExtensionAppExt, ExtensionOutbox, InActorThink, InBodyContact, InBossConduct, InModuleEntityTick,
    InTechniqueExecution, LowersIn,
};
use ambition_extension_sdk::phases::*;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::{
    action_results::{
        ActionCancellationPolicy, ActionOutcome, ActionReply, ActionStage, begin_action_request, declare_action_domain,
        publish_outcome,
    },
    schedule::{Platformer2dSimulationPhase, PlayerInputSet, SimScheduleExt},
};
use bevy::prelude::*;

const ARRIVED: ActionOutcome = ActionOutcome::ends("arrived", ActionStage::Applied, "the body reached the mark");
const REPLACED: ActionOutcome = ActionOutcome::ends("replaced", ActionStage::Canceled, "the walk ended before arrival");
const ABSENT: ActionOutcome = ActionOutcome::refusal("no_body", "the caller cannot direct that body");
const INVALID: ActionOutcome = ActionOutcome::refusal("invalid_mark", "the mark or speed is invalid");

pub fn install(app: &mut App) {
    const OUTCOMES: &[ActionOutcome] = &[ARRIVED, REPLACED, ABSENT, INVALID];
    declare_action_domain(app, WALK_DOMAIN, ActionCancellationPolicy::Unsupported, OUTCOMES);
    app.install_extension_submitted_request::<WalkToPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        walk::<InTechniqueExecution>,
    );
    app.install_extension_submitted_request::<WalkToPort, _>(BOSS_CONDUCT, "ambition_abilities", walk::<InBossConduct>);
    app.install_extension_submitted_request::<WalkToPort, _>(ACTOR_THINK, "ambition_abilities", walk::<InActorThink>);
    app.install_extension_submitted_request::<LaunchPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        launch::<InTechniqueExecution>,
    );
    app.install_extension_submitted_request::<LaunchPort, _>(
        BOSS_CONDUCT,
        "ambition_abilities",
        launch::<InBossConduct>,
    );
    app.install_extension_submitted_request::<LaunchPort, _>(ACTOR_THINK, "ambition_abilities", launch::<InActorThink>);
    app.install_extension_submitted_request::<LaunchPort, _>(
        BODY_CONTACT,
        "ambition_abilities",
        launch::<InBodyContact>,
    );
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        finish_walks
            .run_if(any_with_component::<ScriptedWalk>)
            .in_set(Platformer2dSimulationPhase::PlayerInput)
            .before(PlayerInputSet::ControlGate),
    );
}
pub fn install_for_entities(app: &mut App) {
    app.install_extension_submitted_request::<LaunchPort, _>(
        MODULE_ENTITY_TICK,
        "ambition_abilities",
        launch::<InModuleEntityTick>,
    );
}

#[derive(Component, Clone, Debug)]
pub struct ScriptedWalk {
    command: CommandedMove,
    on_mount: bool,
    reply: Option<ActionReply>,
}
impl ScriptedWalk {
    pub fn probe(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = ae::snapshot::PortableHasher::new();
        (
            self.command.target.x.to_bits(),
            self.command.target.y.to_bits(),
            self.command.speed.to_bits(),
            self.on_mount,
        )
            .hash(&mut h);
        if let Some(reply) = &self.reply {
            let r = &reply.recipient;
            let t = &reply.ticket;
            (
                r.session,
                r.occurrence,
                &r.subject,
                &t.entry,
                &t.domain,
                t.request,
                t.occurrence,
                t.room,
                t.generation,
            )
                .hash(&mut h);
        }
        h.finish()
    }
}

fn resolve(In((scope, who)): In<(Entity, Who)>, reads: WhoReads) -> Option<Entity> {
    reads.body(scope, &who).ok()
}

fn walk<L: LowersIn>(world: &mut World) {
    for request in world.resource_mut::<ExtensionOutbox>().drain::<WalkToPort>(&L::PHASE) {
        let action = begin_action_request::<WalkToPort>(world, request.state_scope, &request.entry, &request.value);
        if !action.execute {
            continue;
        }
        let value = request.value;
        let on_mount = matches!(value.who, Who::Mount);
        let body = world
            .run_system_cached_with(resolve, (request.scope, value.who))
            .ok()
            .flatten();
        let outcome = if !value.x.is_finite() || !(value.speed >= 0.0 && value.speed.is_finite()) {
            INVALID
        } else if let Some(body) = body {
            let pos = world.get::<ae::BodyKinematics>(body).unwrap().pos;
            let command = CommandedMove {
                target: ae::Vec2::new(value.x, pos.y),
                speed: value.speed,
                arrive_tolerance: 6.0,
            };
            let current = world.get::<CommandedMove>(body).copied();
            if let Some(old) = world.get::<ScriptedWalk>(body) {
                if old.reply.is_none()
                    && action.reply.is_none()
                    && old.on_mount == on_mount
                    && current == Some(old.command)
                    && old.command.target.x == value.x
                    && old.command.speed == value.speed
                {
                    continue;
                }
                let old = world.entity_mut(body).take::<ScriptedWalk>().unwrap();
                if current == Some(old.command) {
                    world.entity_mut(body).remove::<CommandedMove>();
                }
                if let Some(reply) = old.reply {
                    publish_outcome(world, Some(&reply), &REPLACED, Vec::new());
                }
            }
            if value.speed > 0.0 {
                world.entity_mut(body).insert((
                    command,
                    ScriptedWalk {
                        command,
                        on_mount,
                        reply: action.reply,
                    },
                ));
                continue;
            }
            ARRIVED
        } else {
            ABSENT
        };
        if action.reply.is_some() {
            publish_outcome(world, action.reply.as_ref(), &outcome, Vec::new());
        } else if outcome.stage == ActionStage::Rejected {
            warn!("{}: walk_to refused: {}", request.entry, outcome.meaning);
        }
    }
}

fn finish_walks(
    mut commands: Commands,
    riders: Query<&ambition_mount::RidingOn>,
    mut walked: Query<(Entity, &mut ScriptedWalk, Option<&CommandedMove>, &ae::BodyKinematics)>,
) {
    for (body, mut walk, current, kin) in &mut walked {
        let owns = current == Some(&walk.command);
        let ended = !owns || (walk.on_mount && !riders.iter().any(|r| r.mount == body));
        if ended {
            commands.entity(body).remove::<ScriptedWalk>();
            if owns {
                commands.entity(body).remove::<CommandedMove>();
            }
        }
        // A boss can hold a mark after arrival. Only the answer is spent.
        if walk.reply.is_some() && (ended || walk.command.arrived(kin.pos)) {
            let outcome = if ended { REPLACED } else { ARRIVED };
            let reply = walk.reply.take();
            commands.queue(move |world: &mut World| {
                publish_outcome(world, reply.as_ref(), &outcome, Vec::new());
            });
        }
    }
}

fn launch<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    who: WhoReads,
    mut bodies: Query<&mut ae::BodyFlightState>,
) {
    for request in outbox.drain::<LaunchPort>(&L::PHASE) {
        let launch = request.value;
        let Some(mut flight) = who
            .body(request.scope, &launch.who)
            .ok()
            .and_then(|body| bodies.get_mut(body).ok())
        else {
            warn!("{}: launch needs a body in the same room", request.entry);
            continue;
        };
        flight.stage_launch(launch.velocity.into(), launch.flinchless, Default::default());
    }
}
