//! A game's movement policy runs inside the candidate step. The engine
//! commits the state and the body together, including on a portal retry.

use std::sync::Arc;
use crate::collision_semantics::{Contact, ContactKind};
use serde::{Serialize, de::DeserializeOwned};
use crate::frame::thread::{MotionAdmission, Refusal, RefusalReason};
use crate::{BodyClustersMut, Vec2};
use super::{FrameEvents, MotionStepContext, MotionStepResult};
use super::super::{custom::KernelAnswer, AxisSweptParams, CustomMotion, KernelBytes,
    KernelTraits, MotionKernelId, MotionModelSpec, MovementAction, MovementOp, ResetCause, KERNEL_BYTES};

/// Return Walk to give this tick to the normal walker before any sweep.
/// Return Done when the kernel has moved the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernelTurn { Walk, Done }

/// A deterministic step for one body. Route search and replay can call it
/// again with the same inputs. Keep all mutable state in State. A clock
/// that changes every tick prevents reuse of a settled body.
pub trait MotionKernel: Send + Sync + 'static {
    const ID: &'static str;
    const CLIPS: &'static [&'static str] = &[];
    type Params: Copy + Serialize + DeserializeOwned + Send + Sync;
    type State: Copy + Default + Serialize + DeserializeOwned;
    fn problems(_: &Self::Params) -> Vec<String> { Vec::new() }
    fn step(params: &Self::Params, state: &mut Self::State, body: &mut KernelBody<'_, '_>) -> KernelTurn;
    fn traits(_: &Self::Params, _: &Self::State, walker: KernelTraits) -> KernelTraits { walker }
}

fn store<T: Serialize>(value: &T) -> Option<KernelBytes> {
    let mut bytes = [0; KERNEL_BYTES];
    let mut dst = &mut bytes[..];
    bincode::serialize_into(&mut dst, value).ok()?;
    let used = KERNEL_BYTES - dst.len();
    KernelBytes::new(&bytes[..used])
}

fn read<T: DeserializeOwned>(bytes: &KernelBytes) -> Option<T> {
    use bincode::Options;
    bincode::DefaultOptions::new().with_fixint_encoding().reject_trailing_bytes()
        .deserialize(bytes.as_slice()).ok()
}

/// The function for one registered type. A body carries only its ID and data.
#[derive(Clone, Debug)]
pub struct KernelEntry {
    numeric_warning: Arc<std::sync::Once>,
    id: MotionKernelId,
    name: &'static str,
    clips: &'static [&'static str],
    run: fn(&mut CustomMotion, &mut KernelBody<'_, '_>) -> Result<MotionStepResult, RefusalReason>,
}

impl KernelEntry {
    pub fn of<K: MotionKernel>() -> Result<Self, String> {
        if K::ID.is_empty() { return Err("A motion kernel needs a name".into()); }
        for size in [std::mem::size_of::<K::State>(), std::mem::size_of::<K::Params>()] {
            if size > KERNEL_BYTES {
                return Err(format!("{} needs {size} bytes. The limit is {KERNEL_BYTES}", K::ID));
            }
        }
        if store(&K::State::default()).is_none() {
            return Err(format!("Cannot encode the initial state of {} in {KERNEL_BYTES} bytes", K::ID));
        }
        Ok(Self { numeric_warning: Arc::new(std::sync::Once::new()), id: MotionKernelId::of(K::ID), name: K::ID, clips: K::CLIPS, run: run::<K> })
    }

    pub fn name(&self) -> &'static str { self.name }
    pub fn clips(&self) -> &'static [&'static str] { self.clips }

    pub fn spec<K: MotionKernel>(params: &K::Params, walker: AxisSweptParams) -> Result<MotionModelSpec, String> {
        let problems = K::problems(params);
        if !problems.is_empty() { return Err(problems.join(", ")); }
        let params = store(params).ok_or_else(|| format!("Cannot encode the parameters of {} in {KERNEL_BYTES} bytes", K::ID))?;
        Ok(MotionModelSpec::Custom { kernel: MotionKernelId::of(K::ID), params, walker })
    }
}

#[derive(bevy_ecs::resource::Resource, Clone, Debug, Default)]
pub struct MotionKernels(Arc<[KernelEntry]>);

impl MotionKernels {
    pub fn new(mut entries: Vec<KernelEntry>) -> Result<Self, String> {
        entries.sort_by_key(|entry| entry.id);
        for pair in entries.windows(2) {
            if pair[0].id == pair[1].id {
                return Err(format!("Motion kernels {} and {} have the same ID", pair[0].name, pair[1].name));
            }
        }
        Ok(Self(entries.into()))
    }

    pub fn get(&self, id: MotionKernelId) -> Option<&KernelEntry> {
        self.0.binary_search_by_key(&id, |e| e.id).ok().map(|i| &self.0[i])
    }
}

fn refused(reason: RefusalReason) -> Refusal {
    Refusal { path: Vec::new(), link: None, reason }
}

pub(super) fn step(
    motion: &mut CustomMotion, clusters: &mut BodyClustersMut<'_>,
    ctx: &MotionStepContext<'_>, facing: f32, launched: bool,
) -> MotionStepResult {
    let entry = ctx.kernels.and_then(|table| table.get(motion.kernel));
    let mut body = KernelBody {
        clusters, ctx, launched, admission: ctx.admission, facing, baseline: None,
        events: FrameEvents::default(), pose: None,
    };
    let reject = |reason| MotionStepResult::from_events(FrameEvents {
        motion_refusal: Some(refused(reason)), ..Default::default()
    }, ctx.frame);
    let Some(entry) = entry else { return reject(RefusalReason::UnknownKernel(motion.kernel)) };
    if ctx.pose_owned_externally { return super::walk(&mut motion.walker, body.clusters, ctx, facing); }
    let result = (entry.run)(motion, &mut body).unwrap_or_else(reject);
    if let Some(Refusal { reason: RefusalReason::Numeric(fault), .. }) = &result.events.motion_refusal {
        entry.numeric_warning.call_once(|| eprintln!("Motion kernel {} refused a step: {fault:?}", entry.name));
    }
    result
}

fn run<K: MotionKernel>(motion: &mut CustomMotion, body: &mut KernelBody<'_, '_>)
    -> Result<MotionStepResult, RefusalReason>
{
    let invalid = RefusalReason::InvalidKernelState(motion.kernel);
    let params = read::<K::Params>(&motion.params).ok_or(invalid)?;
    let mut state = if motion.state.as_slice().is_empty() {
        K::State::default()
    } else {
        read::<K::State>(&motion.state).ok_or(invalid)?
    };
    let kin = &body.clusters.kinematics;
    let entry = (kin.pos, kin.vel, kin.material);
    let turn = K::step(&params, &mut state, body);
    if body.events.motion_refusal.is_some() {
        return Ok(MotionStepResult::from_events(std::mem::take(&mut body.events), body.ctx.frame));
    }
    let mut events = std::mem::take(&mut body.events);
    let result = match turn {
        KernelTurn::Walk => {
            if body.baseline.is_some() { return Err(invalid); }
            let mut result = super::walk(&mut motion.walker, body.clusters, body.ctx, body.facing);
            events.extend(result.events);
            result.events = events;
            result
        }
        KernelTurn::Done => {
            if let Some(baseline) = body.baseline {
                events.ground_contact = baseline.transition_to(body.clusters.ground.on_ground);
            }
            body.clusters.effects.spend(body.ctx.dt);
            let half = super::write_sweep_sample(body.clusters, entry, body.ctx.frame.down(),
                crate::frame::thread::step_window(body.ctx.admission));
            super::apply_world_hazard_gate(body.ctx.world, body.clusters, body.ctx.frame, half, &mut events);
            super::refresh_on_support(body.clusters, body.ctx);
            MotionStepResult::from_events(events, body.ctx.frame)
        }
    };
    let walker = KernelTraits::of_walker(&motion.walker);
    let mut traits = K::traits(&params, &state, walker);
    traits.attached |= result.events.contacts.iter().any(|c| c.kind == ContactKind::Attachment);
    traits.pose = body.pose.or(traits.pose);
    if traits.pose.is_some_and(|i| usize::from(i) >= K::CLIPS.len()) { return Err(invalid); }
    let k = &body.clusters.kinematics;
    if !k.vel.is_finite() || !k.pos.is_finite() || !k.facing.is_finite()
        || ![traits.top_speed, traits.brake, traits.coast, traits.ground_speed.unwrap_or(0.0)]
            .iter().all(|v| v.is_finite()) {
        return Err(RefusalReason::Numeric(crate::frame::NumericFault::NonFinite));
    }
    motion.answer = match turn {
        KernelTurn::Walk if traits == walker => KernelAnswer::Walker,
        KernelTurn::Walk => KernelAnswer::WalkWithTraits(traits),
        KernelTurn::Done => KernelAnswer::Kernel(traits),
    };
    motion.state = store(&state).ok_or(invalid)?;
    Ok(result)
}

/// A kernel can change velocity directly. Displacement always uses the
/// same material and portal sweeps as the built-in movement policies.
pub struct KernelBody<'a, 'b> {
    clusters: &'a mut BodyClustersMut<'b>,
    ctx: &'a MotionStepContext<'a>,
    admission: Option<MotionAdmission<'a>>,
    facing: f32,
    launched: bool,
    baseline: Option<super::GroundContactBaseline>,
    events: FrameEvents,
    pose: Option<u8>,
}

impl KernelBody<'_, '_> {
    pub fn launched(&self) -> bool { self.launched }
    pub fn dt(&self) -> f32 { self.ctx.dt }
    pub fn input_stick(&self) -> crate::reference_frame::LocalAxes { self.ctx.input.axes }
    pub fn pressed(&self, key: MovementAction) -> bool { self.ctx.input.movement.pressed(key) }
    pub fn held(&self, key: MovementAction) -> bool { self.ctx.input.movement.held(key) }
    pub fn facing(&self) -> f32 { self.clusters.kinematics.facing }
    pub fn velocity(&self) -> Vec2 { self.clusters.kinematics.vel }
    pub fn size(&self) -> Vec2 { self.clusters.kinematics.size() }
    pub fn down(&self) -> Vec2 { self.ctx.frame.down() }
    pub fn side(&self) -> Vec2 { self.ctx.frame.side() }
    pub fn gravity(&self) -> Vec2 { self.ctx.frame.acceleration() }
    pub fn speed_scale(&self) -> f32 { self.clusters.kinematics.material.scale() as f32 }
    pub fn on_ground(&self) -> bool { self.clusters.ground.on_ground }
    pub fn in_water(&self) -> bool { self.clusters.env_contact.water.is_some() }
    pub fn on_ladder(&self) -> bool { self.clusters.env_contact.climbable.is_some() }
    pub fn set_facing(&mut self, direction: f32) {
        if direction != 0.0 { self.clusters.kinematics.facing = direction.signum(); }
    }
    pub fn set_velocity(&mut self, velocity: Vec2) { self.clusters.kinematics.vel = velocity; }
    pub fn accelerate(&mut self, acceleration: Vec2) {
        self.set_velocity(self.velocity() + acceleration * self.dt());
    }
    pub fn fall(&mut self, terminal: f32) {
        let cap = terminal.max(self.velocity().dot(self.down()));
        self.accelerate(self.gravity());
        let excess = (self.velocity().dot(self.down()) - cap).max(0.0);
        self.set_velocity(self.velocity() - excess * self.down());
    }
    pub fn op(&mut self, op: MovementOp) { self.events.operations.push(op); }
    pub fn pose(&mut self, clip: u8) { self.pose = Some(clip); }
    pub fn reset(&mut self, cause: ResetCause) { self.events.reset = Some(cause); }

    fn sense(&mut self, offset: Vec2, delta: Vec2) -> Option<Contact> {
        if self.events.motion_refusal.is_some() || delta == Vec2::ZERO { return None; }
        let mut shape = *self.clusters.kinematics;
        shape.pos += offset;
        let query = || -> Result<_, Refusal> {
            let Some(hit) = self.ctx.world.material_probe(shape, delta, self.down(), 1.0, self.admission)? else {
                return Ok(None);
            };
            let normal = hit.contact.normal;
            let kind = match normal.dot(self.down()) {
                d if d < -0.5 => ContactKind::Support,
                d if d > 0.5 => ContactKind::Head,
                _ => ContactKind::Side,
            };
            Ok(Some(Contact {
                kind, met: None, normal, point: hit.contact.point, toi: hit.contact.toi as f32,
                surface_velocity: hit.collider.step_in_root(&hit.contact, self.admission)?,
                impact_speed: 0.0, involuntary: false, source: hit.collider.source(),
            }))
        };
        match query() {
            Ok(contact) => contact,
            Err(reason) => { self.events.motion_refusal = Some(reason); None }
        }
    }

    pub fn ground_within(&mut self, reach: f32) -> Option<Contact> {
        self.sense(Vec2::ZERO, self.down() * reach)
    }

    pub fn ground_normal(&mut self) -> Option<Vec2> {
        self.ground_within(self.speed_scale()).map(|hit| hit.normal)
    }

    pub fn ceiling_within(&mut self, reach: f32) -> Option<Contact> {
        self.sense(Vec2::ZERO, -self.down() * reach)
    }

    pub fn wall_within(&mut self, reach: f32) -> Option<Contact> {
        self.sense(Vec2::ZERO, self.side() * self.facing() * reach)
    }

    /// Check for a floor under the next body position.
    pub fn ledge_ahead(&mut self, reach: f32) -> bool {
        let offset = self.side() * self.facing() * reach;
        self.sense(offset, self.down() * self.speed_scale()).is_none()
            && self.events.motion_refusal.is_none()
    }

    pub fn clear(&mut self, delta: Vec2) -> bool {
        self.sense(Vec2::ZERO, delta).is_none() && self.events.motion_refusal.is_none()
    }

    /// Publish adhesion only if the body touches the indicated face.
    pub fn attach(&mut self, normal: Vec2) -> bool {
        let Some(mut contact) = self.sense(Vec2::ZERO, -normal * self.speed_scale()) else { return false };
        contact.kind = ContactKind::Attachment;
        self.events.contacts.push(contact);
        true
    }

    pub fn ride_support(&mut self) -> bool {
        let Some(hit) = self.ground_within(self.speed_scale()) else { return false };
        self.shift(hit.surface_velocity + self.ctx.world.drag_of(&hit) * self.dt())
    }

    pub fn slide(&mut self) -> bool { self.shift(self.velocity() * self.dt()) }

    /// Sweep the side axis first. Stop on the first refused sweep.
    pub fn shift(&mut self, delta: Vec2) -> bool {
        use crate::collision_semantics::{Axis, gravity_axis};
        use crate::geometry::AabbExt;
        if self.events.motion_refusal.is_some() { return false; }
        if !delta.is_finite() || !self.velocity().is_finite() {
            self.events.motion_refusal = Some(refused(RefusalReason::Numeric(crate::frame::NumericFault::NonFinite)));
            return false;
        }
        let g = self.down();
        let vertical = gravity_axis(g);
        let body = &mut *self.clusters;
        if self.baseline.is_none() {
            match super::establish_axis_ground_contact_baseline(self.ctx.world, body, self.ctx.frame, self.admission) {
                Ok(baseline) => self.baseline = Some(baseline),
                Err(e) => { self.events.motion_refusal = Some(e); return false; }
            }
        }
        for axis in [vertical.perpendicular(), vertical] {
            let travel = match axis { Axis::X => delta.x, Axis::Y => delta.y };
            let feet = body.kinematics.aabb().feet_coord(g);
            if axis == vertical { body.ground.on_ground = false; }
            self.events.constraint_conflicts.extend(super::super::collision::sweep_player_axis_clusters(
                self.ctx.world, body.kinematics, body.ground, body.wall, body.body_mode,
                body.env_contact, axis, travel, feet, false, g, &mut self.events.contacts,
                &mut self.admission, &mut self.events.motion_refusal, body.carrier,
            ));
            if self.events.motion_refusal.is_some() { return false; }
        }
        true
    }
}
