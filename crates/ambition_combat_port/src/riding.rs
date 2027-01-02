//! A volume that rides its owner, and a burst of particles: what a conducted
//! boss swings and shows.

use ambition_extension_sdk::wire::{self, WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

/// The request port marker for a hitbox that rides its owner.
///
/// Port card (`docs/planning/engine/extension-domain-contracts.md`):
///
/// * **Operation** — put a hitbox at `offset` from the owner's position for
///   `lifetime_s`. It follows the owner, or with `follows_owner` false it
///   stays where it was put: a strike the owner calls for that is not its
///   own body's, such as the buck of the mount it rides. It is a box of `half_extent`, or
///   a circle of `circle_radius`. Its knockback is a feel-scaled launch or a
///   fixed launch speed, along `launch_dir` when given. The owner's own art
///   shows it (`DepictedByOwner`); `name` names it for inspectors.
/// * **Owner** — `ambition_combat::extension`.
/// * **Scope and grant** — the owner is the body the invocation ran for, and
///   the hitbox is on that body's EFFECTIVE side; a body with no faction has
///   its hitboxes refused.
/// * **Time** — offered in `boss_conduct`; the hitbox exists for this tick's
///   combat.
/// * **Read model** — world units, +Y down. The launch declares either world
///   axes or an X axis away from the source. The engine resolves it when the
///   hitbox lands.
pub struct RidingHitboxPort;

/// How a riding hitbox launches what it hits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RidingKnockback {
    /// A multiplier over the victim's standard feel-tuned launch.
    FeelScale(f32),
    /// A launch at `base` speed, growing by `growth` with damage taken.
    LaunchSpeed { base: f32, growth: Option<f32> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct RidingHitbox {
    pub offset: [f32; 2],
    pub half_extent: [f32; 2],
    pub circle_radius: Option<f32>,
    pub damage: i32,
    pub knockback: RidingKnockback,
    pub launch_dir: Option<crate::Launch>,
    pub lifetime_s: f32,
    pub name: String,
    /// The hitbox moves with its owner. False: it stays where it was put.
    pub follows_owner: bool,
}

impl Port for RidingHitboxPort {
    const KEY: PortKey = PortKey::new("ambition.combat.riding_hitbox", 3);
    const ROLE: PortRole = PortRole::Request;
    type Value = RidingHitbox;

    fn encode(v: &RidingHitbox, out: &mut Vec<u8>) {
        wire::put_vec2(out, v.offset);
        wire::put_vec2(out, v.half_extent);
        wire::put_opt(out, v.circle_radius, wire::put_f32);
        wire::put_i32(out, v.damage);
        match v.knockback {
            RidingKnockback::FeelScale(f) => {
                wire::put_u8(out, 0);
                wire::put_f32(out, f);
            }
            RidingKnockback::LaunchSpeed { base, growth } => {
                wire::put_u8(out, 1);
                wire::put_f32(out, base);
                wire::put_opt(out, growth, wire::put_f32);
            }
        }
        wire::put_opt(out, v.launch_dir, |out, direction| ambition_extension_sdk::structure::put(&direction, out));
        wire::put_f32(out, v.lifetime_s);
        wire::put_str(out, &v.name);
        wire::put_bool(out, v.follows_owner);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<RidingHitbox, WireError> {
        let offset = r.vec2()?;
        let half_extent = r.vec2()?;
        let circle_radius = r.opt(WireReader::f32)?;
        let damage = r.i32()?;
        let knockback = match r.u8()? {
            0 => RidingKnockback::FeelScale(r.f32()?),
            1 => RidingKnockback::LaunchSpeed {
                base: r.f32()?,
                growth: r.opt(WireReader::f32)?,
            },
            tag => return Err(WireError::BadTag(tag)),
        };
        Ok(RidingHitbox {
            offset,
            half_extent,
            circle_radius,
            damage,
            knockback,
            launch_dir: r.opt(ambition_extension_sdk::structure::read)?,
            lifetime_s: r.f32()?,
            name: r.str()?.to_owned(),
            follows_owner: r.bool()?,
        })
    }
}

/// The request port marker for a burst of particles.
///
/// Port card:
///
/// * **Operation** — show `count` particles of `kind` (`"dust"`, `"smoke"`, `"spark"`)
///   bursting from `at` at `speed`, in `color` (RGBA, 0..1). Presentation: no
///   simulation state reads it. An unknown kind is refused and logged.
/// * **Owner** — `ambition_boss_encounter::extension` in `boss_conduct` and
///   `ambition_abilities::extension` in `wielded_use` (`VfxMessage::Burst`,
///   the kind by `ParticleKind::named`), each in the live room of the body.
/// * **Time** — offered in `boss_conduct` and `wielded_use`.
pub struct BurstPort;

#[derive(Clone, Debug, PartialEq)]
pub struct Burst {
    pub at: [f32; 2],
    pub count: u32,
    pub speed: f32,
    pub color: [f32; 4],
    pub kind: String,
}

impl Port for BurstPort {
    const KEY: PortKey = PortKey::new("ambition.feedback.burst", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = Burst;

    fn encode(v: &Burst, out: &mut Vec<u8>) {
        wire::put_vec2(out, v.at);
        wire::put_u32(out, v.count);
        wire::put_f32(out, v.speed);
        for c in v.color {
            wire::put_f32(out, c);
        }
        wire::put_str(out, &v.kind);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Burst, WireError> {
        Ok(Burst {
            at: r.vec2()?,
            count: r.u32()?,
            speed: r.f32()?,
            color: [r.f32()?, r.f32()?, r.f32()?, r.f32()?],
            kind: r.str()?.to_owned(),
        })
    }
}

ambition_extension_sdk::port_record! {
    Burst {
        at: [f32; 2],
        count: u32,
        speed: f32,
        color: [f32; 4],
        kind: String,
    }
}
ambition_extension_sdk::script_port!(BurstPort);

/// The request port of one particle cue.
///
/// * **Meaning** — something happened that the player must see. The module
///   names it (`stomp`, as `ambition_vfx::cue::ParticleCue`), and the look is
///   a row of the game's `particle_looks`. Prefer it to [`BurstPort`], which
///   states a look.
/// * **Owner** — `ambition_abilities::extension` (`VfxMessage::Cue`), in the
///   live room of the body. A name that is no cue is refused with a warning.
/// * **Time** — offered in `body_contact`, `boss_conduct` and
///   `technique_execution`.
pub struct CuePort;

#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub cue: String,
    pub at: [f32; 2],
    /// Which way it goes (+y down). Zero: it has no direction.
    pub toward: [f32; 2],
    /// How strong it is, `0..=1`.
    pub strength: f32,
    /// How tall the body is that it happens to, in world units.
    pub size: f32,
}

impl Default for Cue {
    fn default() -> Self {
        Self { cue: String::new(), at: [0.0; 2], toward: [0.0; 2], strength: 1.0, size: 48.0 }
    }
}

impl Port for CuePort {
    const KEY: PortKey = PortKey::new("ambition.feedback.cue", 2);
    const ROLE: PortRole = PortRole::Request;
    type Value = Cue;

    fn encode(v: &Cue, out: &mut Vec<u8>) {
        wire::put_str(out, &v.cue);
        wire::put_vec2(out, v.at);
        wire::put_vec2(out, v.toward);
        wire::put_f32(out, v.strength);
        wire::put_f32(out, v.size);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Cue, WireError> {
        Ok(Cue { cue: r.str()?.to_owned(), at: r.vec2()?, toward: r.vec2()?, strength: r.f32()?, size: r.f32()? })
    }
}

ambition_extension_sdk::port_record! {
    Cue {
        /// A row of `particle_looks` (`heavy_landing`).
        cue: String,
        at: [f32; 2],
        /// Which way it goes (+y down); zero for no direction.
        toward: [f32; 2] = [0.0, 0.0],
        /// From 0 to 1.
        strength: f32 = 1.0,
        /// How tall the body is, in world units.
        size: f32 = 48.0,
    }
}
ambition_extension_sdk::script_port!(CuePort);

/// The request port marker for a speech bubble.
///
/// Port card:
///
/// * **Operation** — show `text` in a speech bubble at `at`.
///   Presentation: no simulation state reads it.
/// * **Owner** — `ambition_boss_encounter::conduct` (`VfxMessage::SpeechBubble`),
///   in the live room of the body the invocation ran for.
/// * **Time** — offered in `boss_conduct`.
pub struct SpeechBubblePort;

#[derive(Clone, Debug, PartialEq)]
pub struct SpeechBubble {
    pub at: [f32; 2],
    pub text: String,
}

impl Port for SpeechBubblePort {
    const KEY: PortKey = PortKey::new("ambition.feedback.speech_bubble", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = SpeechBubble;

    fn encode(v: &SpeechBubble, out: &mut Vec<u8>) {
        wire::put_vec2(out, v.at);
        wire::put_str(out, &v.text);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<SpeechBubble, WireError> {
        Ok(SpeechBubble { at: r.vec2()?, text: r.str()?.to_owned() })
    }
}

ambition_extension_sdk::port_record! {
    SpeechBubble {
        /// World point of the bubble, +Y down.
        at: [f32; 2],
        /// The words in it.
        text: String,
    }
}
ambition_extension_sdk::script_port!(SpeechBubblePort);

/// The request port marker for a caption: large words across the screen.
///
/// Port card:
///
/// * **Operation** — show `text` across the screen for `duration_s` seconds.
///   A later caption replaces an earlier one. Presentation: no simulation
///   state reads it.
/// * **Owner** — `ambition_boss_encounter::conduct` (`VfxMessage::Caption`),
///   for the views that frame the live room of the body the invocation ran
///   for.
/// * **Time** — offered in `boss_conduct`.
pub struct CaptionPort;

#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    pub text: String,
    pub duration_s: f32,
}

impl Port for CaptionPort {
    const KEY: PortKey = PortKey::new("ambition.feedback.caption", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = Caption;

    fn encode(v: &Caption, out: &mut Vec<u8>) {
        wire::put_str(out, &v.text);
        wire::put_f32(out, v.duration_s);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Caption, WireError> {
        Ok(Caption { text: r.str()?.to_owned(), duration_s: r.f32()? })
    }
}

ambition_extension_sdk::port_record! {
    Caption {
        /// The words of the caption.
        text: String,
        /// How long it shows, in seconds.
        duration_s: f32 = 2.0,
    }
}
ambition_extension_sdk::script_port!(CaptionPort);

/// The request port marker for a shake of the camera.
///
/// Port card:
///
/// * **Operation** — shake the camera by `amplitude_px` (world pixels, before
///   the player's shake tuning caps it). Several in one frame settle on the
///   strongest. Presentation: no simulation state reads it.
/// * **Owner** — `ambition_boss_encounter::extension`, as a
///   `CameraShakeRequest`: an intent released on the confirmed frame, so a
///   predicted frame a rollback erases shakes nothing.
/// * **Time** — offered in `boss_conduct`.
pub struct CameraShakePort;

#[derive(Clone, Debug, PartialEq)]
pub struct CameraShake {
    pub amplitude_px: f32,
}

impl Port for CameraShakePort {
    const KEY: PortKey = PortKey::new("ambition.feedback.camera_shake", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = CameraShake;

    fn encode(v: &CameraShake, out: &mut Vec<u8>) {
        wire::put_f32(out, v.amplitude_px);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<CameraShake, WireError> {
        Ok(CameraShake { amplitude_px: r.f32()? })
    }
}

ambition_extension_sdk::port_record! {
    CameraShake {
        /// The size of the camera shake in pixels.
        amplitude_px: f32,
    }
}
ambition_extension_sdk::script_port!(CameraShakePort);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_shake_survives_the_wire() {
        let v = CameraShake { amplitude_px: 9.5 };
        let mut out = Vec::new();
        CameraShakePort::encode(&v, &mut out);
        assert_eq!(CameraShakePort::decode(&mut WireReader::new(&out)).unwrap(), v);
    }

    #[test]
    fn a_caption_survives_the_wire() {
        let v = Caption { text: "TOTALED!".into(), duration_s: 2.5 };
        let mut out = Vec::new();
        CaptionPort::encode(&v, &mut out);
        let mut r = WireReader::new(&out);
        assert_eq!(CaptionPort::decode(&mut r).unwrap(), v);
        r.finish().unwrap();
    }

    #[test]
    fn a_speech_bubble_survives_the_wire() {
        let v = SpeechBubble { at: [12.0, -30.0], text: "Eureka!".into() };
        let mut out = Vec::new();
        SpeechBubblePort::encode(&v, &mut out);
        let mut r = WireReader::new(&out);
        assert_eq!(SpeechBubblePort::decode(&mut r).unwrap(), v);
        r.finish().unwrap();
    }

    #[test]
    fn riding_values_survive_the_wire() {
        for knockback in [
            RidingKnockback::FeelScale(1.3),
            RidingKnockback::LaunchSpeed { base: 560.0, growth: Some(0.0) },
            RidingKnockback::LaunchSpeed { base: 1.0, growth: None },
        ] {
            let h = RidingHitbox {
                offset: [1.0, -2.0],
                half_extent: [3.0, 4.0],
                circle_radius: Some(34.0),
                damage: 2,
                knockback,
                launch_dir: Some(crate::Launch::AwayFrom([-0.5, -0.87])),
                lifetime_s: 0.3,
                name: "fsm_grasp".into(),
                follows_owner: true,
            };
            let mut out = Vec::new();
            RidingHitboxPort::encode(&h, &mut out);
            let mut r = WireReader::new(&out);
            assert_eq!(RidingHitboxPort::decode(&mut r).unwrap(), h);
            r.finish().unwrap();
        }
        let b = Burst { at: [1.0, 2.0], count: 24, speed: 380.0, color: [0.9, 0.8, 0.7, 1.0], kind: "spark".into() };
        let mut out = Vec::new();
        BurstPort::encode(&b, &mut out);
        let mut r = WireReader::new(&out);
        assert_eq!(BurstPort::decode(&mut r).unwrap(), b);
        r.finish().unwrap();
    }
}
