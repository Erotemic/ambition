//! A movement kernel that a game wrote, as plain data on the body.
//!
//! The kernel's parameters and its state are bytes that only it reads, and the
//! engine's walker is under it. What other systems ask of a body's movement is
//! [`KernelTraits`]. See
//! `docs/planning/engine/own-movement-kernel.md`.

use crate::snapshot::{put_bool, put_f32, put_u8, Reader};

use super::{AxisSweptMotion, AxisSweptParams};

/// How many bytes one kernel has for its parameters, and again for its state.
pub const KERNEL_BYTES: usize = 254;

/// Bytes that a kernel owns. The length is part of the value; the tail is zero.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct KernelBytes {
    len: u8,
    bytes: [u8; KERNEL_BYTES],
}

impl KernelBytes {
    pub const EMPTY: Self = Self { len: 0, bytes: [0; KERNEL_BYTES] };

    /// `None` when `bytes` is longer than [`KERNEL_BYTES`].
    pub fn new(bytes: &[u8]) -> Option<Self> {
        let mut made = Self::EMPTY;
        made.bytes.get_mut(..bytes.len())?.copy_from_slice(bytes);
        made.len = bytes.len() as u8;
        Some(made)
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.bytes[..usize::from(self.len)]
    }

    fn put(&self, out: &mut Vec<u8>) {
        put_u8(out, self.len);
        out.extend_from_slice(self.as_slice());
    }

    fn read(r: &mut Reader<'_>) -> Option<Self> {
        let mut made = Self { len: r.u8()?, ..Self::EMPTY };
        for byte in made.bytes.get_mut(..usize::from(made.len))? {
            *byte = r.u8()?;
        }
        Some(made)
    }
}

impl std::fmt::Debug for KernelBytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl serde::Serialize for KernelBytes {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(self.as_slice())
    }
}

/// The stable number of a kernel's name: FNV-1a, 64 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub struct MotionKernelId(u64);

impl MotionKernelId {
    pub const fn of(name: &str) -> Self {
        Self(ambition_snapshot::hash::fnv1a(name.as_bytes()))
    }
}

/// What other systems ask of a body's movement. The default is a body that has
/// none of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct KernelTraits {
    /// What a full stick means, in px/s.
    pub top_speed: f32,
    /// The speed along the surface that the body rides, when it rides one.
    pub ground_speed: Option<f32>,
    /// Braking rates on the ground in px/s²: with the stick against the motion,
    /// and with no stick.
    pub brake: f32,
    pub coast: f32,
    pub air_jumps: u8,
    pub grips_ceiling: bool,
    /// The body holds a surface, so it turns to it as fast as a crawler does.
    pub attached: bool,
    pub running: bool,
    /// The clip of the sheet that shows this state, as an index in the kernel's
    /// clips.
    pub pose: Option<u8>,
}

impl KernelTraits {
    /// What the walker answers.
    pub fn of_walker(walker: &AxisSweptMotion) -> Self {
        let locomotion = &walker.params.locomotion;
        Self {
            top_speed: locomotion.max_run_speed,
            brake: locomotion.ground_brake(),
            coast: locomotion.ground_coast_deceleration(),
            air_jumps: locomotion.air_jumps,
            running: walker.state.running,
            ..Self::default()
        }
    }

    fn read(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self {
            top_speed: r.f32()?,
            ground_speed: { let (rides, speed) = (r.bool()?, r.f32()?); rides.then_some(speed) },
            brake: r.f32()?,
            coast: r.f32()?,
            air_jumps: r.u8()?,
            grips_ceiling: r.bool()?,
            attached: r.bool()?,
            running: r.bool()?,
            pose: { let (shows, clip) = (r.bool()?, r.u8()?); shows.then_some(clip) },
        })
    }
}

/// Who answers for the body's movement: the one that took its last step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum KernelAnswer {
    /// The walker, with the numbers that it has now.
    #[default]
    Walker,
    WalkWithTraits(KernelTraits),
    Kernel(KernelTraits),
}

/// A body that moves by a kernel of its game.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomMotion {
    pub kernel: MotionKernelId,
    pub(crate) params: KernelBytes,
    pub(crate) state: KernelBytes,
    /// The engine's walker under the kernel. It takes each tick that the kernel
    /// gives it, and it answers the parts of the engine that ask for an axis body.
    pub walker: AxisSweptMotion,
    pub(crate) answer: KernelAnswer,
}

impl CustomMotion {
    /// A new body: the kernel's state is empty, which each kernel reads as its default.
    pub fn new(kernel: MotionKernelId, params: KernelBytes, walker: AxisSweptParams) -> Self {
        Self { kernel, params, state: KernelBytes::EMPTY, walker: AxisSweptMotion::new(walker), answer: KernelAnswer::Walker }
    }

    pub fn traits(&self) -> KernelTraits {
        match self.answer {
            KernelAnswer::Walker => KernelTraits::of_walker(&self.walker),
            KernelAnswer::Kernel(traits) | KernelAnswer::WalkWithTraits(traits) => traits,
        }
    }

    /// Everything but the walker, which the motion codec writes as it writes an
    /// axis body.
    pub(crate) fn put(&self, out: &mut Vec<u8>) {
        crate::snapshot::put_u64(out, self.kernel.0);
        self.params.put(out);
        self.state.put(out);
        let (tag, traits) = match self.answer {
            KernelAnswer::Walker => return put_u8(out, 0),
            KernelAnswer::Kernel(traits) => (1, traits),
            KernelAnswer::WalkWithTraits(traits) => (2, traits),
        };
        put_u8(out, tag);
        put_f32(out, traits.top_speed);
        put_bool(out, traits.ground_speed.is_some());
        put_f32(out, traits.ground_speed.unwrap_or(0.0));
        put_f32(out, traits.brake);
        put_f32(out, traits.coast);
        put_u8(out, traits.air_jumps);
        put_bool(out, traits.grips_ceiling);
        put_bool(out, traits.attached);
        put_bool(out, traits.running);
        put_bool(out, traits.pose.is_some());
        put_u8(out, traits.pose.unwrap_or(0));
    }

    pub(crate) fn read(r: &mut Reader<'_>, walker: impl FnOnce(&mut Reader<'_>) -> Option<AxisSweptMotion>) -> Option<Self> {
        let (kernel, params, state) = (MotionKernelId(r.u64()?), KernelBytes::read(r)?, KernelBytes::read(r)?);
        let answer = match r.u8()? {
            0 => KernelAnswer::Walker,
            1 => KernelAnswer::Kernel(KernelTraits::read(r)?),
            2 => KernelAnswer::WalkWithTraits(KernelTraits::read(r)?),
            _ => return None,
        };
        Some(Self { kernel, params, state, walker: walker(r)?, answer })
    }
}
