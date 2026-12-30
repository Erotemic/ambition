//! The visual-effects MESSAGE vocabulary — the presentation-neutral data a
//! simulation system emits to ask for a cue, with NO renderer attached.
//!
//! This lives in the foundation crate (not in `presentation`) so a sim system
//! that only fires a one-shot effect ("spawn an impact here", "blink dust from
//! A to B") does not depend on the whole rendering module. The presentation
//! layer owns the subscriber that turns each [`VfxMessage`] into actual
//! particle / effect / speech-bubble entities, and resolves an [`FxId`] to the
//! sheet row and packed cue the authored name already names.
//!
//! Headless builds simply omit the subscriber: messages accumulate and drain
//! without spawning anything, so gameplay stays ECS-native and testable.

use bevy::prelude::*;

use crate::fx::FxId;
use crate::fracture_material::FragmentTuning;
pub use ambition_entity_catalog::placements::FractureStyle;
pub use ambition_entity_catalog::ground_ring::RingShape;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, SessionScopeId};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

// VFX depends on generic geometry only; the message vocabulary has no
// platformer dependency.
use ambition_geometry::{self as ae, AabbExt};

/// Artwork for an upward affection burst. All styles share the same motion,
/// lifetime and particle budget; only the rendered glyph and palette differ.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HeartStyle {
    #[default]
    Organic,
    Circuit,
    Digital,
}

/// Particle flavour for a [`VfxMessage::Burst`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleKind {
    Spark,
    /// A small round mote, drawn out when it is fast, which shrinks away: a
    /// footstep, a landing, a scuff. The default for anything that kicks up the ground. A plain
    /// square at the lowest quality.
    Dust,
    /// A billow that swells, hangs and tears: the plume of a hard launch. It
    /// is many times the size of dust, so use it only where something smokes.
    Smoke,
    Shard,
    /// One coin, thrown up and falling back ([`VfxMessage::CoinPop`]).
    Coin,
    /// A heart that drifts up and fades: affection, not force.
    Heart,
    /// A bright line drawn stretched along its own velocity: the jet of a
    /// blast. It slows and thins as it fades, and does not fall.
    Streak,
    /// A five-pointed star that tumbles and falls: the comic mark of a stomp.
    Star,
}

impl ParticleKind {
    /// The kind a module names on the burst port (`ambition.feedback.burst`).
    pub fn named(name: &str) -> Option<ParticleKind> {
        Some(match name {
            "spark" => ParticleKind::Spark,
            "dust" => ParticleKind::Dust,
            "smoke" => ParticleKind::Smoke,
            "shard" => ParticleKind::Shard,
            "heart" => ParticleKind::Heart,
            "streak" => ParticleKind::Streak,
            "star" => ParticleKind::Star,
            _ => return None,
        })
    }
}

/// The kind of debris to emit at an impact or a destruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhysicsDebrisCue {
    Impact,
    Breakable,
    BossRagdoll,
}

/// Typed physics-debris message (the debris twin of [`VfxMessage`]).
/// `room` is the live room the debris is thrown in: the room of the body or
/// the feature that broke. Two live rooms share one coordinate space, so the
/// position does not say which room.
#[derive(Message, Clone, Copy, Debug)]
pub struct DebrisBurstMessage {
    pub room: Option<LiveRoomInstance>,
    pub pos: ae::Vec2,
    pub cue: PhysicsDebrisCue,
    pub tick: u64,
}

/// A particle burst thrown off when a strike lands on a body (CM8). `Copy` so it
/// rides the projected [`HurtFeedback`] with no allocation. Turn it into a real
/// [`VfxMessage::Burst`] with [`HitBurst::message`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitBurst {
    pub count: u32,
    pub speed: f32,
    pub color: [f32; 4],
    pub kind: ParticleKind,
}

impl HitBurst {
    /// Reusable red shard spray for a solid body hit.
    pub const HURT: Self = Self {
        count: 14,
        speed: 300.0,
        color: [1.0, 0.34, 0.28, 0.88],
        kind: ParticleKind::Shard,
    };

    /// This burst as a positioned [`VfxMessage`].
    pub fn message(self, pos: ae::Vec2) -> VfxMessage {
        VfxMessage::Burst {
            pos,
            count: self.count,
            speed: self.speed,
            color: self.color,
            kind: self.kind,
        }
    }
}

/// Broad physical surface used only to resolve an attack-owned material
/// selector into a concrete contact sound. This is deliberately small: it is
/// not a general rendering material system, and the attack still owns whether
/// it asks for material-aware audio at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImpactMaterial {
    /// Living / soft tissue: wet, dense contact.
    #[default]
    Flesh,
    /// Articulated machine body: hard shell plus internal crunch.
    Robot,
    /// Rigid world metal: bright ring over a hard impact.
    Metal,
    /// A rigid surface with a short impact.
    Solid,
}

/// How one body reacts to being struck (CM8): the victim-owned half of hit
/// feedback. It is a default hurt sound plus the optional particle spray and
/// physics debris. An attack contributes only its strike sound, which
/// overrides `sfx` but not the spray. So an enemy struck by another enemy uses
/// [`HurtFeedback::ENEMY`] and never the player's red hurt burst, and the
/// player always keeps its hurt flash.
/// [`PhysicsDebrisCue`] are small enums).
/// WHAT A CONNECT WAS, for the spark that marks it.
///
/// Resolved by the one hit-feedback emitter from facts the hit already has
/// (its damage against the room's light/heavy line, the victim's material,
/// the launch), never inferred in the renderer. A sender with no hit behind
/// it (a deflect, a cut rope, a shot on a wall) sends [`Self::PLAIN`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImpactBlow {
    /// The hit's damage over the room's heavy line: `1.0` is a hit that just
    /// lands heavy, a jab is a fraction, a charged smash is past one. `1.0`
    /// where the room draws no line.
    pub strength: f32,
    /// Did the room call it heavy (`StrikeWeightRules`)?
    pub heavy: bool,
    /// The struck body's material, for the spark's family.
    pub material: ImpactMaterial,
    /// The launch direction in world space, when the hit threw the victim;
    /// the spark is turned along it.
    pub launch: Option<ae::Vec2>,
}

impl ImpactBlow {
    /// An ordinary mark with no hit behind it.
    pub const PLAIN: Self = Self {
        strength: 1.0,
        heavy: false,
        material: ImpactMaterial::Flesh,
        launch: None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HurtFeedback {
    /// The sound this body makes when hit and the attack authored no strike
    /// sound of its own.
    pub sfx: ambition_sfx::SfxId,
    /// The physical body family used when an attack asks for a material-aware
    /// contact variant. Ordinary attacks ignore it.
    pub material: ImpactMaterial,
    /// The particle spray this body throws on a solid hit, if any.
    pub burst: Option<HitBurst>,
    /// The physics debris this body throws on a solid hit, if any.
    pub debris: Option<PhysicsDebrisCue>,
}

impl HurtFeedback {
    pub const PLAYER: Self = Self {
        sfx: ambition_sfx::ids::PLAYER_DAMAGE,
        material: ImpactMaterial::Robot,
        burst: Some(HitBurst::HURT),
        debris: Some(PhysicsDebrisCue::Impact),
    };

    /// An ordinary body's reaction: a plain `player.hit` tick, no spray, no
    /// debris. Every non-player body defaults to this, so enemy-vs-enemy contact
    /// no longer throws the player's hurt burst.
    pub const ENEMY: Self = Self {
        sfx: ambition_sfx::ids::PLAYER_HIT,
        material: ImpactMaterial::Flesh,
        burst: None,
        debris: None,
    };

    /// A mechanical actor: same conservative visual reaction as an ordinary
    /// enemy, but material-aware player attacks resolve to a crunchy machine hit.
    pub const ROBOT: Self = Self {
        sfx: ambition_sfx::ids::PLAYER_HIT,
        material: ImpactMaterial::Robot,
        burst: None,
        debris: None,
    };

    /// A rigid metal world surface. Used by breakables / props only when the
    /// striking attack explicitly requests material-aware contact audio.
    pub const METAL: Self = Self {
        sfx: ambition_sfx::ids::WORLD_ROCK_HIT,
        material: ImpactMaterial::Metal,
        burst: None,
        debris: None,
    };
}

impl Default for HurtFeedback {
    fn default() -> Self {
        Self::ENEMY
    }
}

/// Which slash-effect ART to play, independent of which way it points.
/// `Arc` is the sweeping energy crescent (most swings); `Poke` is the tapered
/// lance/thrust (down-tilt). Orientation is carried separately as a world
/// `dir`, so one art serves every direction under any gravity — the effect is
/// oriented in the attacker's reference frame, not screen space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlashKind {
    Arc,
    Poke,
    /// The blade goes up across the front of the body, as the art is drawn
    /// (for a body that faces right). The effect is TURNED to the strike, and
    /// a half turn makes a rise a fall: the producer names the row that is
    /// right after the turn (`slash_kind_for`).
    Rise,
    /// The blade comes down across the front of the body.
    Fall,
}

impl SlashKind {
    /// The art for an authored strike tag, for a strike that faces `facing`.
    ///
    /// The effect is drawn turned to the strike's direction. A strike to the
    /// left is the art turned half about, which is the art mirrored AND
    /// upside down. So a rise to the left is the picture of a fall, turned.
    pub fn for_tag(tag: &str, facing: f32) -> Self {
        let mirrored = facing < 0.0;
        match tag {
            "slash_poke" => Self::Poke,
            "slash_rise" if mirrored => Self::Fall,
            "slash_rise" => Self::Rise,
            "slash_fall" if mirrored => Self::Rise,
            "slash_fall" => Self::Fall,
            _ => Self::Arc,
        }
    }
}

/// Which directional ROW / pose to play for a slash effect.
/// `Side` is the broad forward sweep, `Up` the anti-air overhead arc, and
/// `Down` the downward cleave / poke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlashPose {
    Side,
    Up,
    Down,
}

/// What a refused portal operation shows. Only an actual numeric failure
/// shows IEEE 754; a finite scale beyond the gameplay cap is a policy
/// refusal and shows its own accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultGlyph {
    /// A nonfinite input: `NaN`.
    NotANumber,
    /// An overflow: `+Inf` and `-Inf`.
    Infinity,
    /// An underflow: `+0`, `-0` and a vanishing mantissa.
    SignedZero,
    /// A value the representation cannot hold or resolve: hexadecimal bit
    /// fragments.
    BitPattern,
    /// A finite scale beyond the gameplay cap: `EXPONENT BIAS`.
    ExponentBias,
}

/// The live room an effect is drawn in, and the effect.
///
/// Positions in a [`VfxMessage`] are in the coordinates of a live room, and
/// two live rooms use one coordinate space, so a position alone does not say
/// which room's view draws the effect. The producer says it: `room` is the
/// live room of the body, item or placement that made the effect.
///
/// `room: None` is an UNROOMED row: the room of its subject cannot be told
/// (`LiveRooms::of` gives `None` for an unstamped entity while two rooms are
/// live). It is drawn in the sole live room, and not at all while two rooms
/// are live.
#[derive(Message, Clone, Debug)]
pub struct VfxInRoom {
    pub room: Option<LiveRoomInstance>,
    pub vfx: VfxMessage,
}

/// The writer of [`VfxInRoom`] for a producer of effects.
#[derive(bevy::ecs::system::SystemParam)]
pub struct VfxWriter<'w> {
    messages: MessageWriter<'w, VfxInRoom>,
    tick: Option<bevy::prelude::Res<'w, ambition_time::SimTick>>,
}

impl<'w> VfxWriter<'w> {
    pub fn tick(&self) -> u64 {
        self.tick.as_deref().map_or(0, |tick| tick.get())
    }

    /// Write `vfx` for the live room `room`. A producer with a body passes the
    /// body's room by the rule of `LiveRooms::of`, so a body and its effect
    /// agree on the room. `None` is an unroomed row; see [`VfxInRoom`]. There
    /// is no writer without a room argument, so a producer cannot write an
    /// unroomed row by omission.
    pub fn write_in(&mut self, room: Option<LiveRoomInstance>, vfx: VfxMessage) {
        self.messages.write(VfxInRoom { room, vfx });
    }

    /// This writer, bound to the live room `room`: for an emitter that writes
    /// several effects for one body.
    pub fn for_room(&mut self, room: Option<LiveRoomInstance>) -> VfxForRoom<'_, 'w> {
        VfxForRoom { writer: self, room }
    }
}

/// A [`VfxWriter`] bound to one live room: every effect it writes is drawn in
/// that room. Made by [`VfxWriter::for_room`].
pub struct VfxForRoom<'a, 'w> {
    writer: &'a mut VfxWriter<'w>,
    room: Option<LiveRoomInstance>,
}

impl VfxForRoom<'_, '_> {
    pub fn tick(&self) -> u64 {
        self.writer.tick()
    }

    /// Write `vfx` for this writer's room.
    pub fn write(&mut self, vfx: VfxMessage) {
        self.writer.write_in(self.room, vfx);
    }

    /// The live room this writer is bound to. A producer that also throws
    /// debris or asks for another effect gives it the same room.
    pub fn room(&self) -> Option<LiveRoomInstance> {
        self.room
    }

    /// The listening space of this writer's room: a sound made beside this
    /// effect is heard where the effect is seen.
    pub fn sfx_space(&self) -> Option<ambition_sfx::SfxSpace> {
        sfx_space(self.room)
    }
}

/// The listening space of a live room: its sounds are heard only by the views
/// that frame it (ISL-1b). `None`: every listener.
pub fn sfx_space(room: Option<LiveRoomInstance>) -> Option<ambition_sfx::SfxSpace> {
    room.map(|room| ambition_sfx::SfxSpace(room.ordinal()))
}

/// How the source came apart.
#[derive(Clone, Copy, Debug)]
pub enum BreakMotion {
    Strike { contact: ae::Vec2, inward: ae::Vec2 },
    Cut { contact: ae::Vec2, inward: ae::Vec2 },
    Collapse,
    Script,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakCause {
    Hit,
    Pogo,
    Stand,
    Consumption,
}

/// One accepted change to a destructible source.
#[derive(Clone, Debug)]
pub struct BreakableImpact {
    pub feature: String,
    pub appearance: Option<ambition_entity_catalog::prop_appearance::PropAppearance>,
    pub progress: ambition_entity_catalog::placements::FractureProgress,
    pub object: SimId,
    pub session: Option<SessionScopeId>,
    pub ordinal: u64,
    pub cause: BreakCause,
    pub old_hp: i32,
    pub new_hp: i32,
    pub max_hp: i32,
    pub blow: ImpactBlow,
    /// A blade's cut through a severable source: the cuts before it and this
    /// one, and whether the source still stands after it.
    pub sever: Option<crate::sever::SeverStage>,
    /// The cuts the source stood after when this impact landed: a blow that
    /// shatters a cut sign breaks only what was left of it.
    pub standing: crate::sever::SeverCuts,
}

#[derive(Clone, Debug)]
pub enum FractureSource {
    Breakable(BreakableImpact),
    /// The ID of an existing prop visual in the effect's room.
    Prop(String),
    /// Sample the idle sheet after the actor leaves the simulation.
    Actor { facing_left: bool },
    Synthetic,
}

/// Source pose at the time of an accepted impact or a synthetic break.
#[derive(Clone, Debug)]
pub struct Fracture {
    pub source: FractureSource,
    pub look: Option<String>,
    pub bounds: ae::Aabb,
    pub motion: BreakMotion,
    pub down: ae::Vec2,
    pub depth_lane: i8,
    pub material: FragmentTuning,
    pub landing: Option<ambition_sfx::SfxId>,
    pub style: FractureStyle,
    pub pattern_seed: u64,
    pub launch_seed: u64,
    pub tick: u64,
}

/// The room and tick that created a visible fragment or its dust.
#[derive(Component, Clone, Copy, Debug)]
pub struct FractureVisual(pub ambition_platformer2d_shared_tangle::lifecycle::RoomWrite);

impl Fracture {
    pub fn synthetic(
        look: Option<String>,
        bounds: ae::Aabb,
        motion: BreakMotion,
        seed: u64,
        tick: u64,
    ) -> Self {
        Self {
            source: FractureSource::Synthetic,
            look,
            bounds,
            motion,
            down: ae::Vec2::Y,
            material: FragmentTuning::default(),
            landing: None,
            style: FractureStyle::Automatic,
            depth_lane: 0,
            pattern_seed: seed,
            launch_seed: seed,
            tick,
        }
    }

    pub fn with_style(mut self, style: FractureStyle) -> Self {
        self.style = style;
        self
    }

    pub fn breaks_apart(&self) -> bool {
        match &self.source {
            FractureSource::Breakable(impact) => impact.new_hp == 0,
            FractureSource::Prop(_) | FractureSource::Actor { .. } | FractureSource::Synthetic => true,
        }
    }

    pub fn gravity_dir(&self) -> ae::Vec2 {
        self.down.try_normalize().unwrap_or(ae::Vec2::Y)
    }

    pub fn direction(&self) -> ae::Vec2 {
        let down = self.gravity_dir();
        match self.motion {
            BreakMotion::Strike { inward, .. } | BreakMotion::Cut { inward, .. } => inward.try_normalize().unwrap_or(-down),
            BreakMotion::Collapse => down,
            BreakMotion::Script => -down,
        }
    }

    pub fn dust_origin(&self) -> ae::Vec2 {
        match self.motion {
            BreakMotion::Strike { contact, .. } | BreakMotion::Cut { contact, .. } => contact,
            BreakMotion::Collapse | BreakMotion::Script => self.bounds.center(),
        }
    }
}

/// A visual effect: the payload of [`VfxInRoom`]. Emitted by simulation
/// systems; the presentation-side subscriber spawns the actual particle /
/// impact / slash entities. See the module docs.
#[derive(Clone, Debug)]
pub enum VfxMessage {
    /// A short accent for a defeated body.
    DefeatAccent { pos: ae::Vec2 },
    /// Hold a picture of the find above the body that took it.
    ShowFind { owner: Entity, pos: ae::Vec2, prop: String },
    Fracture(Fracture),
    Burst {
        pos: ae::Vec2,
        count: u32,
        speed: f32,
        color: [f32; 4],
        kind: ParticleKind,
    },
    /// Something happened that particles tell the player. The authored row of
    /// the cue is the look ([`crate::cue`]); the sender does not choose one.
    Cue(crate::cue::CueAt),
    /// Flat rings of light that open outward from a point on a floor, real or
    /// not, one after another: a push off the air, or the pulse of an aura.
    GroundRings {
        /// Their centre: the feet.
        pos: ae::Vec2,
        /// Their outline: the character's own.
        shape: RingShape,
        /// How wide each is when it is fully open.
        width: f32,
        /// How many, a moment apart.
        count: u32,
        /// How long each takes to open and fade.
        seconds: f32,
        color: [f32; 4],
    },
    /// A flash of splinters of light that shoot up and out from a point: a
    /// kick off the air.
    KickFlash {
        /// Where they shoot from: the feet.
        pos: ae::Vec2,
        /// How long the longest is.
        reach: f32,
        color: [f32; 4],
    },
    /// A connect's spark, at the contact point. The blow says how hard it
    /// reads and which way it threw the victim; the presentation picks the
    /// authored row, its size and its rotation from that and nothing else.
    Impact {
        pos: ae::Vec2,
        blow: ImpactBlow,
    },
    /// A coin popping out of a struck block.
    ///
    /// The block credits the wallet separately; this only draws the coin pop and
    /// never creates a collectible or collidable entity.
    ///
    ///  its own variant rather than a one-particle `Burst`, because a burst
    /// fans its particles around a circle: a single one leaves at whatever angle
    /// index zero lands on, which is sideways. "Out of the block" means UP.
    CoinPop {
        pos: ae::Vec2,
    },
    /// A portal operation refused for a numeric reason, drawn at the mouth
    /// that refused it: the letters IEEE 754 and the fault's symbols. It is a
    /// presentation of the refusal, never a value in simulation state.
    ///
    /// Simulation writes it on every tick the operation stays refused; the
    /// presentation draws one effect per `episode` while it keeps arriving,
    /// so a held refusal or a rewound and replayed tick is not drawn twice.
    PortalFault {
        /// The centre of the refusing aperture.
        pos: ae::Vec2,
        /// Its normal: the glyphs leave the mouth along it.
        normal: ae::Vec2,
        /// Its half length: the glyphs spread along its face.
        half_length: f32,
        glyph: FaultGlyph,
        /// The refused operation: its body, link and reason.
        episode: u64,
    },
    /// Hearts rising from `pos`, as when a pet is petted.
    ///
    /// Its own variant rather than a `Burst`: a burst fans its particles out
    /// around a circle, and hearts drift UP.
    Hearts {
        pos: ae::Vec2,
        count: u32,
        style: HeartStyle,
    },
    /// [`Self::Effect`] riding `owner`: drawn at `pos` on the frame it opens,
    /// then kept at that offset from where `owner` is drawn (its presented
    /// pose), as a slash keeps to its swinger. If `owner` goes, the effect
    /// stays where it last was.
    EffectOn {
        owner: Entity,
        pos: ae::Vec2,
        fx: FxId,
        scale: f32,
        pose: FxPose,
    },
    /// Draw the authored effect `fx`, at `pos`.
    ///
    ///  the whole vocabulary is the name: presentation resolves [`FxId`] to
    /// the sheet that holds that row and draws it. Any of the 189 shipped rows
    /// is reachable, and adding art adds looks with no engine edit — which is
    /// why this is not `kind: ExplosionKind` any more.
    Effect {
        pos: ae::Vec2,
        fx: FxId,
        scale: f32,
        /// Explicit orientation; use [`FxPose::UPRIGHT`] when no mirroring or
        /// rotation is intended.
        pose: FxPose,
    },
    BlinkEffects {
        from: ae::Vec2,
        to: ae::Vec2,
        precision: bool,
    },
    /// A melee slash effect, drawn for the swing `shape` — where the swing
    /// starts, which way it goes, how far, and how wide it is at each end. The
    /// renderer places, orients and sizes the art from that alone.
    ///
    /// `pose` chooses which authored row to use (`side` / `up` / `down`) so the
    /// presentation matches the move's real strike silhouette instead of
    /// rotating one generic arc for every attack.
    ///
    /// Preserve the swing shape through the message so presentation can fit the
    /// effect to the actual strike geometry. See [`ae::SwingShape`].
    Slash {
        /// The swing, in the STRIKING BODY'S frame — origin relative to the
        /// attacker, not to the world.
        ///
        /// Owner-local so presentation can follow the body for the full swing,
        /// matching the hitbox's owner anchoring.
        shape: ae::SwingShape,
        /// Who is swinging. Presentation re-places the effect on this body every
        /// frame, which is the same anchoring rule the hitbox already uses.
        owner: bevy::prelude::Entity,
        /// The strike that this effect shows.
        strike: bevy::prelude::Entity,
        kind: SlashKind,
        pose: SlashPose,
    },
    ResetEffects {
        from: ae::Vec2,
        to: ae::Vec2,
    },
    /// A line of speech, opened at `pos`. With a `speaker` it keeps its
    /// offset from where that body is drawn, and replaces the line that body
    /// said before. With `None` it stays at `pos`.
    SpeechBubble {
        mood: Option<ambition_entity_catalog::BarkMood>,
        speaker: Option<Entity>,
        pos: ae::Vec2,
        text: String,
    },
    /// Large words across the screen of each view that frames the room, for
    /// `seconds`: a caption for the moment (a boss's last word). A later
    /// caption in the room replaces an earlier one.
    Caption {
        text: String,
        seconds: f32,
    },
    /// A burst thrown in one direction: `count` particles leave `pos` inside
    /// a cone of half-angle `spread` (radians) about `toward` (a unit vector,
    /// world space, +y down). A [`Self::Burst`] throws in every direction.
    Jet {
        pos: ae::Vec2,
        toward: ae::Vec2,
        spread: f32,
        count: u32,
        speed: f32,
        color: [f32; 4],
        kind: ParticleKind,
    },
    /// A column of light that shoots from `pos` along `toward` (a unit vector,
    /// world space, +y down) to `length`, then thins and fades over `seconds`.
    Beam {
        pos: ae::Vec2,
        toward: ae::Vec2,
        length: f32,
        width: f32,
        color: [f32; 4],
        seconds: f32,
    },
    /// A bolt of lightning between two ends, LEASED by `key` for `hold`
    /// seconds: the same key written again renews it and moves its ends. See
    /// [`crate::lightning`].
    Lightning {
        key: crate::lightning::LightningKey,
        from: crate::lightning::LightningEnd,
        to: crate::lightning::LightningEnd,
        look: crate::lightning::LightningLook,
        hold: f32,
    },
    /// Arcs of lightning crawling over `owner` (an ellipse of `half` about
    /// `center`, offsets from where the body is drawn), LEASED by `key` for
    /// `hold` seconds. See [`crate::lightning`].
    LightningAura {
        key: crate::lightning::LightningKey,
        owner: Entity,
        center: ae::Vec2,
        half: ae::Vec2,
        look: crate::lightning::LightningLook,
        hold: f32,
    },
    /// The body with this feature id plays its short bark pose. Emitted with an
    /// ambient bark's speech bubble. The pose's timer belongs to presentation,
    /// so a rewind cannot leave it on the simulated body.
    BarkGesture {
        feature_id: String,
        seconds: f32,
    },
    /// The drawing of `owner` (its own, or that of the visual with its feature
    /// id) comes apart into horizontal lines, or, `arrives`, comes together
    /// from them, in `seconds`.
    BodyDissolve {
        owner: Entity,
        feature_id: Option<String>,
        arrives: bool,
        seconds: f32,
    },
}

/// The identity of a mark in a live room.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AttackMarkKey {
    pub owner: Entity,
    pub entry: std::sync::Arc<str>,
    pub slot: u32,
}

/// How the light of a mark lies in its box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkShape {
    /// It wells up from the lower edge.
    Ground,
    /// A streak along the box, which may be turned.
    Band,
    /// A halo as wide as the box.
    Round,
}

impl MarkShape {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "ground" => Self::Ground,
            "band" => Self::Band,
            "round" => Self::Round,
            _ => return None,
        })
    }
}

/// The warning or strike mark for a box in world space.
#[derive(Clone, Debug)]
pub struct AttackMark {
    pub key: AttackMarkKey,
    pub room: LiveRoomInstance,
    pub center: ae::Vec2,
    pub half: ae::Vec2,
    pub progress: f32,
    pub active: bool,
    pub shape: MarkShape,
    pub angle: f32,
    /// Linear RGBA: alpha is its strength.
    pub color: [f32; 4],
    /// Seconds of gameplay it stays when it is not asked for again.
    pub hold_s: f32,
    /// The extension phase that asked for it. Each phase replaces its own
    /// marks only.
    pub phase: std::borrow::Cow<'static, str>,
}

/// The attack marks from the latest gameplay step.
#[derive(Resource, Default)]
pub struct AttackMarks(pub Vec<AttackMark>);

/// Effect orientation in the frame of the emitter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FxPose {
    /// Mirror horizontally: the move's committed facing pointed left.
    pub mirror: bool,
    /// Rotation in radians, from the owner's gravity frame — the same angle the
    /// SPRITE renderer stands a body up with, so a body and the effect hanging
    /// off it cannot disagree about which way is up.
    pub angle: f32,
}

impl FxPose {
    /// Unmirrored and unrotated — what every emitter that never had an opinion
    /// was already getting.
    pub const UPRIGHT: Self = Self {
        mirror: false,
        angle: 0.0,
    };

    /// A pose from the two authorities a move's authored offset already uses.
    pub fn of(facing: f32, angle: f32) -> Self {
        Self {
            mirror: facing < 0.0,
            angle,
        }
    }
}

/// The sound that accompanies a visual effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxSound {
    /// Use the cue from the effect row.
    Paired,
    /// Use the specified cue.
    Cue(ambition_sfx::SfxId),
    Silent,
}

/// Request an effect and its sound from the presentation system.
#[derive(Message, Clone, Debug)]
pub struct FxRequest {
    pub pos: ae::Vec2,
    pub fx: FxId,
    pub scale: f32,
    pub sfx: FxSound,
    /// Presentation source that owns the effect and its paired audio.
    /// [`PresentationSourceId::unscoped`] delegates to the active context's
    /// primary source.
    pub source: ambition_sfx::PresentationSourceId,
    /// How the art is oriented — see [`FxPose`]. [`FxPose::UPRIGHT`] by default.
    pub pose: FxPose,
    /// The live room the effect is drawn in. `None` is unroomed; see
    /// [`VfxInRoom`].
    pub room: Option<LiveRoomInstance>,
    /// The body the effect rides, if it rides one ([`VfxMessage::EffectOn`]):
    /// it opens at `pos` and keeps that offset from where the body is drawn.
    /// `None`: it stays where it opened.
    pub follows: Option<Entity>,
}

impl FxRequest {
    /// The effect `fx` at `pos`, drawn in the live room `room`. A producer
    /// with a body passes the body's room by the rule of `LiveRooms::of`.
    /// There is no constructor without a room argument, so a producer cannot
    /// make an unroomed request by omission.
    pub fn new(room: Option<LiveRoomInstance>, pos: ae::Vec2, fx: FxId) -> Self {
        Self {
            pos,
            fx,
            scale: 1.0,
            sfx: FxSound::Paired,
            source: ambition_sfx::PresentationSourceId::unscoped(),
            pose: FxPose::UPRIGHT,
            room,
            follows: None,
        }
    }

    /// The same request, riding `owner` for its whole life.
    pub fn following(mut self, owner: Entity) -> Self {
        self.follows = Some(owner);
        self
    }

    /// The same request, drawn in `pose`.
    pub fn with_pose(mut self, pose: FxPose) -> Self {
        self.pose = pose;
        self
    }

    /// The same request, attributed to a specific presentation source.
    pub fn from_source(mut self, source: ambition_sfx::PresentationSourceId) -> Self {
        self.source = source;
        self
    }

    pub fn classic(room: Option<LiveRoomInstance>, pos: ae::Vec2) -> Self {
        Self::new(room, pos, crate::fx::ids::CLASSIC_BURST)
    }

    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// Say something other than what the art says. The override arm of
    /// [`sfx`](Self::sfx) — a sustained effect asking for the looping variant of
    /// its own row's cue is the case that makes it real, and the only one the
    /// shipped fighter tables use.
    pub fn with_sfx(mut self, sfx: ambition_sfx::SfxId) -> Self {
        self.sfx = FxSound::Cue(sfx);
        self
    }
}

/// A fighter left play: draw the knockout beat where it went out.
///
/// This is a message, not a rebuilt read-model. A rollback host can run
/// several simulation advances per render frame, so a per-advance resource
/// loses intermediate knockouts and shows speculative ones. As an intent it
/// rides the same path as its SFX and camera shake: journalled by producing
/// frame, replaced on resimulation, released on confirmation, discarded if
/// the branch is abandoned.
///
/// It carries the position: a body waiting out its death beat is not placed
/// until the window closes (D201), so its position is readable where the stock
/// is spent. The body is named only for its picture, and it can be gone.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct KnockoutBeatRequested {
    /// The body that left play.
    pub body: Entity,
    /// Its feature id, when another entity draws it (a visual with that id).
    pub feature_id: Option<String>,
    /// Where the body was when it left play, in world space.
    pub pos: ae::Vec2,
    /// Whether that was its LAST stock. The simulation's own answer, never a
    /// comparison of remaining against zero on the presentation side.
    pub eliminated: bool,
    /// Its velocity when it went out, in world units per second. Its length is
    /// scored on the launch trail's own band, so the plume and the blast that
    /// ends it agree about the same flight; its direction aims the blast.
    pub launch: ae::Vec2,
    /// The live room the body left play in (`LiveRooms::of`). The beat is
    /// drawn in that room.
    pub room: Option<LiveRoomInstance>,
}

/// Request a short, spatially distributed sequence of explosion VFX/SFX. Higher
/// level than several [`FxRequest`]s: callers say "fireworks here" and the
/// presentation `process_fireworks_requests` owns the temporal spread + variety.
#[derive(Message, Clone, Debug)]
pub struct FireworksRequest {
    pub origin: ae::Vec2,
    pub count: u32,
    pub spread: ae::Vec2,
    pub duration: f32,
    /// The live room the sequence is drawn in. `None` is unroomed; see
    /// [`VfxInRoom`].
    pub room: Option<LiveRoomInstance>,
}

impl FireworksRequest {
    /// Fireworks around `origin`, drawn in the live room `room`.
    pub fn around(room: Option<LiveRoomInstance>, origin: ae::Vec2) -> Self {
        Self {
            room,
            origin,
            count: 11,
            spread: ae::Vec2::new(360.0, 210.0),
            duration: 2.35,
        }
    }
}
