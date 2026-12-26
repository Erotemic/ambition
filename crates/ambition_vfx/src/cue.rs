//! What an effect tells the player, and the authored look of each meaning.
//!
//! A sender names what happened ([`ParticleCue`]) and gives the facts of it
//! ([`CueAt`]). It gives no count, speed or colour: those are rows of
//! `data/particle_looks.ron`, and a game replaces a row in its own pack
//! (schema [`SCHEMA`]). A row can be empty: the meaning has no particles.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use ambition_platformer2d_core as ae;
use serde::de::IntoDeserializer;
use serde::Deserialize;

use crate::vfx::{ParticleKind, RingShape};

pub const SCHEMA: &str = "particle_looks";

macro_rules! cues {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {
        /// One meaning. Two events that a player must tell apart are two cues.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum ParticleCue { $($(#[$doc])* $name),* }

        impl ParticleCue {
            pub const ALL: &'static [ParticleCue] = &[$(ParticleCue::$name),*];

            /// The cue that a module names on the cue port
            /// (`ambition.feedback.cue`), as the look tables name it.
            pub fn named(name: &str) -> Option<ParticleCue> {
                let name: serde::de::value::StrDeserializer<'_, serde::de::value::Error> = name.into_deserializer();
                ParticleCue::deserialize(name).ok()
            }
        }
    };
}

cues! {
    /// Feet push off the ground or a wall: a jump.
    FootPush,
    /// Feet meet the ground.
    FootLand,
    /// Feet start a dash or turn out of a run.
    FootSkid,
    /// A jump off the head of another body.
    Footstool,
    /// A body comes down on the head of an enemy and squashes it. At the top
    /// of the enemy's head.
    Stomp,
    /// A second jump, off the air.
    DoubleJump,
    /// A roll up from a ledge.
    LedgeRoll,
    /// A strike while the body climbs from a ledge.
    LedgeAttack,
    /// A jump from a ledge.
    LedgeJump,
    /// The hands take a ledge.
    LedgeCatch,
    /// A hard arrival at a floor or a wall that the body chose.
    Splat,
    /// The same, but the body was thrown.
    Crash,
    Knockdown,
    Dash,
    DodgeRoll,
    SpotDodge,
    AirDodge,
    GetupRoll,
    /// The body refuses a knockdown.
    Tech,
    /// Free flight starts or stops.
    FlightToggle,
    SwimStroke,
    ShieldUp,
    ShieldBreak,
    /// A blow lands and has no effect.
    ArmouredHit,
    /// A held guard turns a blow.
    GuardTurn,
    /// A blow breaks a held guard.
    GuardBreak,
    /// A conversation starts.
    Talk,
    Switch,
    ChestOpen,
    ItemCollect,
    /// A broken object is whole again.
    ObjectRespawn,
    /// A peaceful person becomes hostile. At the top of the head.
    Provoked,
    /// The blow that takes a boss's last health.
    BossLastBlow,
    /// A boss is defeated.
    BossDefeat,
    BossPhase,
    /// A shot of a defeated boss goes away.
    BossShotGone,
    /// A helper of a defeated boss goes away.
    BossMinionGone,
    /// A body comes into a room and the scene does not continue.
    RoomArrival,
    /// A scripted shove throws a body.
    Shove,
    /// A heavy gate leaves the floor.
    GateLift,
    /// A foot of a giant comes down in its walk.
    HeavyStep,
    /// A giant's foot, fist or whole body hits the floor and shakes it.
    HeavyLanding,
    /// A giant pushes off the floor.
    HeavyPush,
    /// A giant slides or runs hard. It goes back along the run.
    HeavySkid,
    /// A giant meets a wall. It goes out from the wall.
    WallCrash,
    /// The crest of a shock that runs along the floor, as it goes by.
    GroundWave,
    /// Grit comes off stone that something shakes: a warning.
    RubbleTrickle,
    /// A rock breaks off a ceiling.
    RockBreak,
    /// Helpers of a boss come into the room.
    MinionArrive,
    /// A cloud that hides a body that comes or goes.
    SmokeBomb,
    /// A machine that is hurt or too hot smokes.
    MachineSmoke,
    /// One puff from the chimney of a steam engine. It stays where it was
    /// made, so an engine that runs draws a trail.
    ChimneyPuff,
    /// Electricity jumps from a body, a coil or the floor.
    ElectricArc,
    /// Honey is thrown, or lands.
    HoneySplat,
    /// Honey that lies on the floor bubbles: do not stand there.
    HoneyBubble,
    /// Stuffing comes out of a stuffed animal.
    Stuffing,
    BalloonPop,
    /// The platform of a returned fighter comes, and goes.
    RespawnPlatform,
    RespawnPlatformGone,
}

/// One cue, where it is and the facts of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CueAt {
    pub cue: ParticleCue,
    pub pos: ae::Vec2,
    /// Which way it goes (world space, +y down). Zero: it has no direction.
    pub toward: ae::Vec2,
    /// Away from the floor there: against the gravity of the body.
    pub up: ae::Vec2,
    /// How strong it is, `0..=1`.
    pub strength: f32,
    /// How tall the body is, in world units.
    pub size: f32,
    /// The outline of this character's rings.
    pub ring: RingShape,
}

impl CueAt {
    pub fn new(cue: ParticleCue, pos: ae::Vec2) -> Self {
        Self { cue, pos, toward: ae::Vec2::ZERO, up: ae::Vec2::NEG_Y, strength: 1.0, size: 48.0, ring: RingShape::default() }
    }

    pub fn toward(self, toward: ae::Vec2) -> Self {
        Self { toward, ..self }
    }

    pub fn up(self, up: ae::Vec2) -> Self {
        Self { up, ..self }
    }

    pub fn strength(self, strength: f32) -> Self {
        Self { strength, ..self }
    }

    pub fn body(self, size: f32, ring: RingShape) -> Self {
        Self { size, ring, ..self }
    }
}

/// How the particles of a layer leave.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Throw {
    /// In every direction.
    #[default]
    All,
    /// From a ring around the place, into it.
    Inward,
    /// Low along the floor, to both sides.
    Ground,
    /// Up, in a cone of this half-angle in radians.
    Up(f32),
    /// Along the direction of the cue, in a cone of this half-angle. A cue
    /// with no direction goes up.
    Along(f32),
}

fn one() -> f32 {
    1.0
}

/// One part of a look. A look draws all its layers together.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum LookLayer {
    Particles {
        kind: ParticleKind,
        count: u32,
        /// Units per second, for the fastest.
        speed: f32,
        color: [f32; 4],
        #[serde(default)]
        throw: Throw,
        /// Times the usual size, and times the usual life.
        #[serde(default = "one")]
        size: f32,
        #[serde(default = "one")]
        life: f32,
        /// Downward acceleration in place of the kind's own. Negative rises.
        #[serde(default)]
        fall: Option<f32>,
        /// The part of the count and speed that a cue of strength 0 has.
        #[serde(default = "one")]
        weakest: f32,
    },
    /// Flat rings of light that open on the floor. `width` is in body heights.
    Rings { count: u32, width: f32, seconds: f32, color: [f32; 4] },
    /// Splinters of light that shoot up. `reach` is in body heights.
    Flash { reach: f32, color: [f32; 4] },
}

/// The look of each cue that one table states.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct ParticleLooks(pub BTreeMap<ParticleCue, Vec<LookLayer>>);

static SHARED: LazyLock<ParticleLooks> = LazyLock::new(|| {
    ron::from_str(include_str!("../data/particle_looks.ron")).expect("the shared particle looks parse")
});

/// The look of `cue`: the row of the game, else the shared row.
pub fn look_of(game: Option<&ParticleLooks>, cue: ParticleCue) -> &[LookLayer] {
    game.and_then(|looks| looks.0.get(&cue)).or_else(|| SHARED.0.get(&cue)).map_or(&[], Vec::as_slice)
}

/// What is wrong with a table, for its admission.
pub fn problems(looks: &ParticleLooks) -> Vec<String> {
    let mut problems = Vec::new();
    for (cue, layers) in &looks.0 {
        for layer in layers {
            let (color, numbers): ([f32; 4], Vec<f32>) = match *layer {
                LookLayer::Particles { speed, color, size, life, weakest, throw, count, .. } => {
                    if !(1..=64).contains(&count) {
                        problems.push(format!("{cue:?}: a layer has from 1 to 64 particles, not {count}"));
                    }
                    let spread = match throw {
                        Throw::Up(spread) | Throw::Along(spread) => spread,
                        _ => 0.0,
                    };
                    (color, vec![speed, size, life, weakest, spread])
                }
                LookLayer::Rings { width, seconds, color, .. } => (color, vec![width, seconds]),
                LookLayer::Flash { reach, color } => (color, vec![reach]),
            };
            if color.iter().any(|channel| !(0.0..=1.0).contains(channel)) {
                problems.push(format!("{cue:?}: {color:?} has a channel that is not from 0 to 1"));
            }
            if numbers.iter().any(|n| !n.is_finite() || *n < 0.0) {
                problems.push(format!("{cue:?}: a number is negative or not finite in {layer:?}"));
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_table_states_every_cue_and_is_sound() {
        for cue in ParticleCue::ALL {
            assert!(SHARED.0.contains_key(cue), "{cue:?} has no row; an empty row says that it has no particles");
        }
        assert_eq!(problems(&SHARED), Vec::<String>::new());
    }

    #[test]
    fn a_module_names_a_cue_as_the_tables_do() {
        assert_eq!(ParticleCue::named("foot_land"), Some(ParticleCue::FootLand));
        assert_eq!(ParticleCue::named("FootLand"), None);
    }

    #[test]
    fn a_game_replaces_a_row_and_can_empty_it() {
        let game = ParticleLooks(BTreeMap::from([(ParticleCue::FootLand, Vec::new())]));
        assert!(look_of(Some(&game), ParticleCue::FootLand).is_empty());
        assert_eq!(look_of(Some(&game), ParticleCue::FootSkid), look_of(None, ParticleCue::FootSkid));
        assert!(!look_of(None, ParticleCue::FootLand).is_empty());
    }
}
