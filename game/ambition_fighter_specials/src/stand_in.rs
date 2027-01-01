//! Bodies that stand in for a fighter: Eve's image and Sybil's others.
//!
//! A move authors `smash.stand_in`, and a body of the catalog appears beside
//! its fighter, on the fighter's side. It has no seat, no stock and no brain.
//! One hit breaks it, its time ends it, and it ends with its fighter: when she
//! is out of play, or is launched into a tumble.
//!
//! What it does is its [`StandIn`], on the body, and rollback state: it stands
//! there, or walks ahead and strikes the first foe, or repeats each ground
//! attack of its fighter a moment later. `smash.trade_places` lets the fighter
//! change places with the nearest one, and `smash.quorum` counts the fighter
//! and all of them.

use ambition_platformer2d as engine;
use bevy::prelude::*;
use engine::characters::actor::{ActorFaction, BodyHealth};
use engine::characters::brain::{ActionRequest, ActorActionMessage, SpecialActionSpec};
use engine::combat::{
    components::ActorIdentity,
    hitbox::Hitbox,
    moveset::MovePlayback,
    strike::{spawn_body_strike, StrikeOrigin},
    targeting::MatchTeam,
    technique::{NestedReferences, TechniqueDelivery, TechniqueOffer, TechniqueParams},
};
use engine::engine_core::{
    self as ae,
    replay_messages::ReplayMessageReader,
    snapshot::{DomainDeclaration, RollbackRegistrar, SessionRegistrar},
};
use engine::entity_catalog::{smash_flight as catalog_flight, smash_stand_in as catalog, MoveSpec, MoveStance, WindowTag};
use engine::platformer::{lifecycle::{ExecutionScopes, InRoomInstance, RoundScopedEntity}, sim_id::SimId};
use engine::vfx::{fx::FxId, vfx::VfxMessage, FxPose};

const OWNER: &str = "ambition_fighter_specials";
/// How long after its fighter a stand-in repeats an attack.
const ECHO_DELAY_S: f32 = 0.25;
/// How near a foe must be for a stand-in that walks to strike it.
const MEETS_PX: f32 = 34.0;
/// A stand-in that breaks stays this long, so that its last strike lands.
const BREAKS_S: f32 = 0.06;
/// The most stand-ins that a vote counts beside the fighter.
const MOST: usize = 3;

/// What a stand-in is doing, and whose it is.
#[derive(Component, Clone, Debug)]
pub struct StandIn {
    pub owner: SimId,
    /// Of the stand-ins of one fighter, the lowest came first.
    pub number: u32,
    pub left_s: f32,
    /// Its walk ahead: speed with its side, and the damage of its strike.
    pub walk: Option<(f32, i32)>,
    pub echo: f32,
    /// The use of the fighter's move that it saw last.
    pub seen: Option<u32>,
    /// The attack that it will repeat, and in how long.
    pub next: Option<(f32, std::sync::Arc<MoveSpec>)>,
    pub break_holds_s: f32,
    pub rest_s: f32,
    pub breaking: bool,
    pub vfx: String,
    pub vfx_scale: f32,
    /// It has its fighter's name over it.
    pub named: bool,
    /// It flies this way, toward this side, and has flown for this long.
    pub flies: Option<(std::sync::Arc<catalog_flight::FlightLeg>, f32, f32)>,
}

/// Its last stand-in ended a moment ago, and it cannot make another one yet.
#[derive(Component, Clone, Copy, Debug)]
pub struct StandInRest {
    left_s: f32,
}

/// It is out of sight and has not struck. Its next move is a strike from hiding.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct InHiding;

/// How much more a strike from hiding does.
const FROM_HIDING: f32 = 1.25;

/// The copies that have the name of their fighter, for its colour.
#[derive(bevy::ecs::system::SystemParam)]
pub struct NamedCopies<'w, 's> {
    copies: Query<'w, 's, (&'static engine::combat::components::FeatureId, &'static StandIn)>,
    fighters: Query<'w, 's, (&'static SimId, &'static engine::combat::components::FeatureId)>,
}

impl NamedCopies<'_, '_> {
    /// Give each of them the entry of its fighter.
    pub fn colour(&self, tints: &mut std::collections::BTreeMap<String, [f32; 3]>) {
        for (copy, stand_in) in self.copies.iter().filter(|(_, stand_in)| stand_in.named) {
            let fighter = self.fighters.iter().find(|(id, _)| **id == stand_in.owner);
            if let Some(tint) = fighter.and_then(|(_, fighter)| tints.get(fighter.as_str()).copied()) {
                tints.insert(copy.as_str().to_owned(), tint);
            }
        }
    }
}

impl StandIn {
    fn checksum(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut eat = |bytes: &[u8]| {
            for byte in bytes {
                hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        eat(self.owner.as_str().as_bytes());
        eat(&self.number.to_le_bytes());
        eat(&self.left_s.to_bits().to_le_bytes());
        eat(&self.walk.map_or(0, |(speed, _)| speed.to_bits()).to_le_bytes());
        eat(&self.seen.unwrap_or(u32::MAX).to_le_bytes());
        if let Some((wait, spec)) = &self.next {
            eat(&wait.to_bits().to_le_bytes());
            eat(spec.id.as_bytes());
        }
        eat(&[u8::from(self.breaking)]);
        eat(&self.flies.as_ref().map_or(0, |(_, _, t)| t.to_bits()).to_le_bytes());
        hash
    }
}

pub struct StandInDomain;

impl DomainDeclaration for StandInDomain {
    fn rollback_rows<R: RollbackRegistrar>(registrar: &mut R) {
        registrar.rollback_component_clone_checksum::<StandIn>(
            OWNER,
            "specials.stand_in",
            "a body that stands in for a fighter: whose it is, its time, its walk and the attack it will repeat",
            StandIn::checksum,
        );
        registrar.rollback_component_clone_checksum::<StandInRest>(
            OWNER,
            "specials.stand_in_rest",
            "the time before a fighter can make its next stand-in",
            |rest| u64::from(rest.left_s.to_bits()),
        );
        registrar.rollback_component_clone_checksum::<InHiding>(
            OWNER,
            "specials.in_hiding",
            "a body that is out of sight between two moves",
            |_| 1,
        );
    }

    // A stand-in goes with its room and its round.
    fn session<S: SessionRegistrar>(_: &mut S) {}
}

fn offer(params: fn(&engine::entity_catalog::ParamValue) -> Result<(), String>, references: NestedReferences) -> TechniqueOffer {
    TechniqueOffer {
        owner: "ambition_fighter_specials::stand_in",
        params: TechniqueParams::Checked(params),
        references,
        delivery: TechniqueDelivery::Action,
    }
}

pub(crate) fn install(app: &mut App) {
    use engine::platformer::schedule::{CombatSet, GameplayGated, SimScheduleExt};
    engine::engine::declare_domain_rows::<StandInDomain>(app);
    engine::platformer::lifecycle::declare_session::<StandInDomain>(app);
    engine::runtime::install_techniques(
        app,
        &[
            (catalog::STAND_IN, offer(catalog::check_stand_in_params, NestedReferences::Characters(catalog::stand_in_character_refs))),
            (catalog::TRADE_PLACES, offer(catalog::check_trade_places_params, NestedReferences::Characters(catalog::trade_places_character_refs))),
            (catalog::QUORUM, offer(catalog::check_quorum_params, NestedReferences::None)),
        ],
        answer.in_set(CombatSet::Materialize).in_set(GameplayGated),
    );
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        (rest.run_if(any_with_component::<StandInRest>), strike_from_hiding.run_if(any_with_component::<engine::combat::extension::status::BodyStatuses>))
            .before(answer)
            .in_set(CombatSet::Materialize)
            .in_set(GameplayGated),
    );
    app.add_systems(
        sim,
        act.run_if(any_with_component::<StandIn>)
            .after(answer)
            .in_set(CombatSet::Materialize)
            .in_set(GameplayGated),
    );
}

fn rest(mut commands: Commands, time: Res<engine::time::WorldTime>, mut fighters: Query<(Entity, &mut StandInRest)>) {
    for (entity, mut rest) in &mut fighters {
        rest.left_s -= time.sim_dt();
        if rest.left_s <= 0.0 {
            commands.entity(entity).try_remove::<StandInRest>();
        }
    }
}

/// The first move of a body that was out of sight does more.
fn strike_from_hiding(
    mut commands: Commands,
    mut bodies: Query<(Entity, &engine::combat::extension::status::BodyStatuses, Option<&mut MovePlayback>, Has<InHiding>)>,
) {
    for (entity, held, playback, waits) in &mut bodies {
        match playback {
            // A new move shows the body, on this tick or on the next one.
            Some(mut playback) if waits => {
                let mut spec = (*playback.spec).clone();
                for volume in spec.windows.iter_mut().flat_map(|window| &mut window.volumes).filter(|volume| volume.damage > 0) {
                    volume.damage = (volume.damage as f32 * FROM_HIDING).round() as i32;
                }
                playback.spec = std::sync::Arc::new(spec);
                commands.entity(entity).try_remove::<InHiding>();
            }
            Some(_) => {}
            None => {
                let hidden = held.holds(engine::combat::extension::status::CONCEALED);
                if hidden && !waits {
                    commands.entity(entity).insert(InHiding);
                } else if !hidden && waits {
                    commands.entity(entity).try_remove::<InHiding>();
                }
            }
        }
    }
}

/// The new body beside `owner`, on the side that she faces.
struct Birth {
    owner: Entity,
    params: catalog::StandInParams,
    pos: ae::Vec2,
    half: ae::Vec2,
    facing: f32,
    walks: bool,
    flies: Option<catalog_flight::FlightLeg>,
    /// The blow that it strikes from its first tick.
    blow: Option<std::sync::Arc<MoveSpec>>,
}

/// Make the body and give it its fighter's side. A refusal is a warning: the
/// move then plays with no stand-in.
fn bear(world: &mut World, birth: Birth) {
    use engine::extension::{create_actors, RuntimeActor};
    let Birth { owner, params, pos, half, facing, walks, flies, blow } = birth;
    let Some(owner_id) = world.get::<SimId>(owner).cloned() else { return };
    let room = world.get::<InRoomInstance>(owner).copied();
    let mut out: Vec<(u32, Entity)> = world
        .query::<(Entity, &StandIn, Option<&InRoomInstance>)>()
        .iter(world)
        .filter(|(_, stand_in, place)| stand_in.owner == owner_id && *place == room.as_ref())
        .map(|(entity, stand_in, _)| (stand_in.number, entity))
        .collect();
    out.sort_unstable_by_key(|(number, _)| *number);
    let number = out.last().map_or(0, |(number, _)| number + 1);
    while out.len() >= params.most as usize {
        let (_, oldest) = out.remove(0);
        if let Some(mut oldest) = world.get_mut::<StandIn>(oldest) {
            oldest.left_s = 0.0;
        }
    }
    let faction = world.get::<ActorFaction>(owner).copied().unwrap_or_default();
    let team = world.get::<MatchTeam>(owner).cloned();
    let round = world.get::<RoundScopedEntity>(owner).copied();
    // The move that makes it is not one to repeat.
    let making = world.get::<MovePlayback>(owner).map(|playback| playback.instance);
    let actor = RuntimeActor {
        key: "stand_in".to_owned(),
        character: params.character.clone(),
        aabb: ae::Aabb::new(pos, half),
        faction,
        face_left: facing < 0.0,
        starting_wallet: None,
        holds: Vec::new(),
        initialization: (),
    };
    let made = match create_actors(world, owner, &[actor], &[], Default::default()) {
        Ok(made) => made,
        Err(reason) => {
            warn!("no stand-in `{}`: {reason}", params.character);
            return;
        }
    };
    let Some(made) = made.into_iter().next() else { return };
    let name = world.get::<ActorIdentity>(owner).map(|identity| identity.name.clone()).filter(|_| params.takes_name);
    let mut body = world.entity_mut(made.entity);
    if let Some((mut identity, name)) = body.get_mut::<ActorIdentity>().zip(name) {
        identity.name = name;
    }
    body.insert(StandIn {
        owner: owner_id,
        number,
        left_s: params.seconds,
        walk: (walks && params.walk_speed > 0.0).then_some((params.walk_speed * facing, params.walk_damage)),
        echo: params.echo,
        seen: making,
        next: None,
        break_holds_s: params.break_holds_s,
        rest_s: params.rest_s,
        breaking: false,
        vfx: params.vfx,
        vfx_scale: params.vfx_scale,
        named: params.takes_name,
        flies: flies.map(|leg| (std::sync::Arc::new(leg), facing, 0.0)),
    });
    if let Some(blow) = blow {
        body.insert(MovePlayback::new(blow, facing));
    }
    if let Some(team) = team {
        body.insert(team);
    }
    if let Some(round) = round {
        body.insert(round);
    }
}

type Bodies<'w, 's> = Query<
    'w,
    's,
    (ae::BodyClusterQueryData, &'static mut ae::movement::MotionModel, Option<&'static InRoomInstance>, Option<&'static mut MovePlayback>),
>;

/// Answer the moves that make a stand-in, change places with one, or count
/// them.
#[allow(clippy::type_complexity)]
fn answer(
    scopes: ExecutionScopes,
    mut commands: Commands,
    mut actions: ReplayMessageReader<ActorActionMessage>,
    stand_ins: Query<(Entity, &StandIn)>,
    ids: Query<&SimId>,
    resting: Query<(), With<StandInRest>>,
    mut bodies: Bodies,
    foes: Query<(Entity, &BodyHealth, Option<&MatchTeam>, Has<StandIn>)>,
    mut statuses: Query<&mut engine::combat::extension::status::BodyStatuses>,
    mut vfx: engine::vfx::vfx::VfxWriter,
) {
    for message in actions.read() {
        let ActionRequest::Special { spec, params } = &message.request else { continue };
        let SpecialActionSpec::Special(key) = spec;
        let owner = message.actor;
        let mine = || -> Vec<(u32, Entity)> {
            let Ok(id) = ids.get(owner) else { return Vec::new() };
            let mut mine: Vec<_> = stand_ins
                .iter()
                .filter(|(entity, stand_in)| stand_in.owner == *id && stand_in.left_s > 0.0 && !stand_in.breaking && scopes.share(owner, *entity))
                .map(|(entity, stand_in)| (stand_in.number, entity))
                .collect();
            mine.sort_unstable_by_key(|(number, _)| *number);
            mine
        };
        match key.as_str() {
            catalog::STAND_IN => {
                let Ok(params) = params.hydrate::<catalog::StandInParams>() else { continue };
                if resting.contains(owner) {
                    continue;
                }
                leave(&mut commands, &bodies, &mut vfx, owner, params);
            }
            catalog::TRADE_PLACES => {
                let Ok(params) = params.hydrate::<catalog::TradePlacesParams>() else { continue };
                let Ok((me, _, room, _)) = bodies.get(owner) else { continue };
                let (from, room) = (me.kinematics.pos, room.map(|room| room.0));
                // The nearest one, and of two as near the older.
                let nearest = mine()
                    .into_iter()
                    .filter_map(|(number, entity)| {
                        let (body, ..) = bodies.get(entity).ok()?;
                        Some((body.kinematics.pos.distance_squared(from), number, entity, body.kinematics.pos))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                let Some((_, _, other, to)) = nearest else {
                    let rests = resting.contains(owner);
                    if let Some(leaves) = params.or_leave.filter(|_| !rests) {
                        leave(&mut commands, &bodies, &mut vfx, owner, leaves);
                    } else if rests {
                        // Too soon: a glint, and she is still in view.
                        show(&mut vfx, room, from, &params.vfx, 1.0);
                        if let Ok(mut held) = statuses.get_mut(owner) {
                            held.0.retain(|kind| kind != engine::combat::extension::status::CONCEALED);
                        }
                    }
                    continue;
                };
                for (body, place) in [(owner, to), (other, from)] {
                    if let Ok((mut cluster, mut model, ..)) = bodies.get_mut(body) {
                        let mut clusters = cluster.as_clusters_mut();
                        ae::movement::transit_body(&mut model, &mut clusters, place, ae::movement::TransitVelocity::Zero);
                    }
                    show(&mut vfx, room, place, &params.vfx, 1.0);
                }
                if params.ends_it {
                    // She steps out of her image: she is in view again.
                    if let Ok(mut held) = statuses.get_mut(owner) {
                        held.0.retain(|kind| kind != engine::combat::extension::status::CONCEALED);
                    }
                    commands.entity(other).entry::<StandIn>().and_modify(|mut stand_in| stand_in.left_s = 0.0);
                }
            }
            catalog::QUORUM => {
                let Ok(params) = params.hydrate::<catalog::QuorumParams>() else { continue };
                let Ok((me, _, room, _)) = bodies.get(owner) else { continue };
                let (from, facing, room) = (me.kinematics.pos, me.kinematics.facing, room.map(|room| room.0));
                let mut voters = vec![from];
                voters.extend(mine().into_iter().take(MOST).filter_map(|(_, entity)| Some(bodies.get(entity).ok()?.0.kinematics.pos)));
                for at in &voters {
                    show(&mut vfx, room, *at, &params.vfx, 1.0);
                }
                // A call shows its rings, and the count follows.
                if params.damage.is_empty() {
                    continue;
                }
                let team = foes.get(owner).ok().and_then(|(_, _, team, _)| team);
                let mut struck: Vec<_> = foes
                    .iter()
                    .filter(|(entity, health, their_team, stand_in)| {
                        *entity != owner && health.alive() && !*stand_in && (team.is_none() || *their_team != team) && scopes.share(owner, *entity)
                    })
                    .filter_map(|(entity, ..)| {
                        let body = bodies.get(entity).ok()?.0.kinematics;
                        let votes = voters.iter().filter(|at| at.distance(body.pos) <= params.radius).count();
                        (votes > 0).then(|| (ids.get(entity).ok().cloned(), votes, body.pos, body.half_extent()))
                    })
                    .collect();
                struck.sort_by(|a, b| a.0.cmp(&b.0));
                for (_, votes, at, half) in struck {
                    let which = votes.min(params.damage.len()) - 1;
                    let offset = at - from;
                    spawn_body_strike(
                        &mut commands, owner, StrikeOrigin::of_occurrence(message.move_instance), offset, facing, half * 0.5,
                        params.damage[which], params.knockback[which], 0.05, None,
                    );
                }
            }
            _ => {}
        }
    }
}

fn show(vfx: &mut engine::vfx::vfx::VfxWriter, room: Option<engine::platformer::lifecycle::LiveRoomInstance>, pos: ae::Vec2, name: &str, scale: f32) {
    if !name.is_empty() {
        vfx.for_room(room).write(VfxMessage::Effect { pos, fx: FxId::new(name), scale, pose: FxPose::UPRIGHT });
    }
}

fn leave(commands: &mut Commands, bodies: &Bodies, vfx: &mut engine::vfx::vfx::VfxWriter, owner: Entity, params: catalog::StandInParams) {
    let Ok((body, _, room, playback)) = bodies.get(owner) else { return };
    let kin = body.kinematics;
    // A held move leaves one that waits. A tapped one sends it ahead.
    let waits = playback.and_then(|playback| playback.charge_fraction()).is_some_and(|held| held > 0.5);
    let facing = if kin.facing < 0.0 { -1.0 } else { 1.0 };
    let pos = kin.pos + ae::Vec2::new(params.forward * facing, 0.0);
    show(vfx, room.map(|room| room.0), pos, &params.vfx, params.vfx_scale);
    let birth = Birth { owner, pos, half: kin.half_extent(), facing, walks: !waits, flies: None, blow: None, params };
    commands.queue(move |world: &mut World| bear(world, birth));
}

/// Send the other of the two that a fighter becomes along `leg`.
pub(crate) fn send_twin(
    commands: &mut Commands, owner: Entity, kin: &ae::BodyKinematics, side: f32,
    twin: &catalog_flight::FlightTwin, leg: catalog_flight::FlightLeg, spec: &MoveSpec,
) {
    let params = catalog::StandInParams {
        character: twin.character.clone(),
        seconds: leg.seconds + twin.lingers_s,
        most: 1,
        forward: 0.0,
        walk_speed: 0.0,
        walk_damage: 0,
        echo: twin.echo,
        break_holds_s: 0.0,
        rest_s: 0.0,
        vfx: twin.vfx.clone(),
        vfx_scale: twin.vfx_scale,
        takes_name: true,
    };
    // It is in the pose that she is in: her blow, without its wind-up.
    let mut blow = echoed(spec, twin.part);
    let starts = blow.windows.iter().filter(|window| matches!(window.tag, WindowTag::Active)).map(|window| window.start_s).fold(f32::MAX, f32::min);
    if starts < f32::MAX {
        for window in &mut blow.windows {
            window.start_s = (window.start_s - starts).max(0.0);
            window.end_s = (window.end_s - starts).max(0.0);
        }
        blow.windows.retain(|window| window.end_s > window.start_s);
        blow.events.clear();
        blow.duration_s = (blow.duration_s - starts).max(0.1);
    }
    let birth = Birth {
        owner, params, pos: kin.pos, half: kin.half_extent(), facing: side, walks: false,
        flies: Some(leg), blow: Some(std::sync::Arc::new(blow)),
    };
    commands.queue(move |world: &mut World| bear(world, birth));
}

/// `spec` at `part` of its damage and half of its push.
fn echoed(spec: &MoveSpec, part: f32) -> MoveSpec {
    let mut spec = spec.clone();
    for volume in spec.windows.iter_mut().flat_map(|window| &mut window.volumes) {
        volume.damage = ((volume.damage as f32 * part).ceil() as i32).max(1);
        volume.knockback *= 0.5;
        volume.knockback_growth = volume.knockback_growth.map(|growth| growth * 0.5);
    }
    // Its own strikes only: nothing that the move makes, moves or takes.
    spec.events.retain(|event| matches!(event.kind, engine::entity_catalog::MoveEventKind::Vfx { .. }));
    (spec.start_impulse, spec.move_charge) = (None, None);
    spec
}

/// Is this an attack that a stand-in can repeat: a blow of the ground?
fn repeats(spec: &MoveSpec) -> bool {
    spec.gates.stance == MoveStance::Grounded
        && spec.windows.iter().any(|window| matches!(window.tag, WindowTag::Active) && !window.volumes.is_empty())
}

/// One tick of each stand-in.
#[allow(clippy::type_complexity)]
fn act(
    scopes: ExecutionScopes,
    mut commands: Commands,
    time: Res<engine::time::WorldTime>,
    owners: Query<
        (Entity, &SimId, Option<&MovePlayback>, &ae::BodyMotionFacts, Has<engine::combat::death_rules::OutOfPlay>, &BodyHealth),
        Without<StandIn>,
    >,
    mut stand_ins: Query<(
        Entity,
        &mut StandIn,
        &mut ae::BodyKinematics,
        &ae::MotionModel,
        &BodyHealth,
        &ae::BodyGroundState,
        Option<&MatchTeam>,
        Option<&InRoomInstance>,
        Has<MovePlayback>,
    )>,
    foes: Query<(Entity, &ae::BodyKinematics, &BodyHealth, Option<&MatchTeam>), (Without<StandIn>, With<ActorFaction>)>,
    mut vfx: engine::vfx::vfx::VfxWriter,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    for (entity, mut me, mut kin, motion, health, ground, team, room, busy) in &mut stand_ins {
        let owner = owners.iter().find(|(owner, id, ..)| **id == me.owner && scopes.share(entity, *owner));
        let owner_gone = owner.is_none_or(|(_, _, _, facts, out, health)| facts.tumbling || out || !health.alive());
        me.left_s = if owner_gone { 0.0 } else { me.left_s - dt };
        if !me.breaking && me.left_s > 0.0 && health.damage_taken() > 0 {
            me.breaking = true;
            me.left_s = BREAKS_S;
            if me.break_holds_s > 0.0 {
                let seconds = me.break_holds_s;
                let strike = spawn_body_strike(
                    &mut commands, entity, StrikeOrigin::Independent, ae::Vec2::ZERO, kin.facing,
                    kin.half_extent() + ae::Vec2::new(26.0, 8.0), 1, 1.1, BREAKS_S, None,
                );
                commands.entity(strike).entry::<Hitbox>().and_modify(move |mut hitbox| {
                    use engine::entity_catalog::{HitStatus, HitStatusKind};
                    hitbox.status = Some(HitStatus { kind: HitStatusKind::Paralyze, duration_s: seconds });
                });
            }
        }
        if me.left_s <= 0.0 {
            show(&mut vfx, room.map(|room| room.0), kin.pos, &me.vfx, me.vfx_scale);
            commands.entity(entity).try_despawn();
            if let Some((owner, ..)) = owner.filter(|_| me.rest_s > 0.0) {
                commands.entity(owner).insert(StandInRest { left_s: me.rest_s });
            }
            continue;
        }
        if me.breaking {
            continue;
        }
        let foe = foes
            .iter()
            .filter(|(foe, _, health, their_team)| health.alive() && (team.is_none() || *their_team != team) && scopes.share(entity, *foe))
            .map(|(_, body, ..)| body.pos)
            .min_by(|a, b| a.distance_squared(kin.pos).total_cmp(&b.distance_squared(kin.pos)).then(a.x.total_cmp(&b.x)));
        // One that repeats its fighter comes down at the end of its way. Another one waits in the air.
        if me.echo > 0.0 && me.flies.as_ref().is_some_and(|(leg, _, t)| *t >= leg.seconds) {
            me.flies = None;
        }
        if let Some((leg, side, t)) = me.flies.clone() {
            let way = if t < leg.seconds { crate::flight::step_on(&leg, 0.0, t, dt) } else { ae::Vec2::ZERO };
            motion.steer(&mut kin, |_| ae::Vec2::new(way.x * side, way.y) / dt);
            me.flies = Some((leg, side, t + dt));
            continue;
        }
        if let Some((speed, damage)) = me.walk {
            if ground.on_ground { motion.steer(&mut kin, |v| ae::Vec2::new(speed, v.y)); }
            let meets = foe.is_some_and(|foe| (foe.x - kin.pos.x).abs() < MEETS_PX + kin.half_extent().x && (foe.y - kin.pos.y).abs() < kin.half_extent().y * 2.0);
            if meets {
                motion.steer(&mut kin, |v| ae::Vec2::new(0.0, v.y));
                me.walk = None;
                me.left_s = me.left_s.min(0.3);
                let at = ae::Vec2::new(kin.facing * (kin.half_extent().x + 14.0), 0.0);
                spawn_body_strike(&mut commands, entity, StrikeOrigin::Independent, at, kin.facing, ae::Vec2::new(22.0, 22.0), damage, 1.2, 0.08, None);
            }
            continue;
        }
        if let (false, Some(foe)) = (busy, foe) {
            kin.facing = if foe.x < kin.pos.x { -1.0 } else { 1.0 };
        }
        if me.echo <= 0.0 {
            continue;
        }
        if let Some((wait, spec)) = me.next.take() {
            if wait - dt > 0.0 {
                me.next = Some((wait - dt, spec));
            } else if !busy && ground.on_ground {
                commands.entity(entity).insert(MovePlayback::new(spec, kin.facing));
            }
        }
        let playing = owner.and_then(|(_, _, playback, ..)| playback);
        if let Some(playback) = playing.filter(|playback| me.seen != Some(playback.instance)) {
            me.seen = Some(playback.instance);
            // The one that made it is not an attack to repeat.
            if repeats(&playback.spec) {
                me.next = Some((ECHO_DELAY_S, std::sync::Arc::new(echoed(&playback.spec, me.echo))));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::entity_catalog::authoring;

    #[test]
    fn the_systems_take_their_parameters() {
        bevy::ecs::system::assert_is_system(answer);
        bevy::ecs::system::assert_is_system(act);
        bevy::ecs::system::assert_is_system(rest);
        bevy::ecs::system::assert_is_system(strike_from_hiding);
    }

    #[test]
    fn an_echo_is_weaker_and_makes_nothing() {
        let mut strike = authoring::dash_attack("dash", authoring::DashAttackShape::GENRE, 10, 100.0);
        strike.gates.stance = MoveStance::Grounded;
        assert!(repeats(&strike));
        let echo = echoed(&strike, 0.4);
        let volume = echo.windows.iter().flat_map(|window| &window.volumes).next().expect("it strikes");
        assert_eq!((volume.damage, volume.knockback), (4, 50.0));
        strike.gates.stance = MoveStance::Airborne;
        assert!(!repeats(&strike), "a stand-in stands on the ground");
    }
}
