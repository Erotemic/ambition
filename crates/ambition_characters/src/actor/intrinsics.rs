//! What a character's BODY is, as authored data — the facts that are true
//! of the creature however it is spawned and whoever drives it.
//!
//! ```text
//! CharacterLocomotion   how this body MOVES     run speed, style, surface cling
//! ContactDamage         does touching it hurt   strength, amount
//! ```
//!
//! neither is a controller fact. How FAST a body can go is a capability;
//! how fast it CHOOSES to go while patrolling is `BrainProfile`'s
//! `patrol_effort`, expressed as a fraction of this. The archetype vocabulary
//! already separates them exactly this way (`run_speed` vs `patrol_effort`), and
//! that separation is the thing worth carrying across rather than the row.

use crate::brain::MoveStyleSpec;

/// How this body moves under its own power.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterLocomotion {
    /// Ground-run capability, px/s — the fastest this body can locomote,
    /// and the only absolute speed a character authors.
    ///
    /// §4.7: locomotion crosses the brain→body seam as normalized effort. This
    /// is the body half of that sentence — a driver emits a throttle in `[0,1]`
    /// and the integrator resolves `locomotion * run_speed`, so a possessed
    /// crawler and a patrolling one share one top speed and differ only in how
    /// hard each asks for it.
    pub run_speed: f32,
    /// Locomotion STYLE — walk, crawl, hover, the shape of the gait.
    pub move_style: MoveStyleSpec,
    /// Walks surfaces hugging the surface normal: a wall/ceiling crawler
    /// with ledge-aware patrol, rather than a body that falls off ceilings.
    #[serde(default)]
    pub surface_walker: bool,
    /// Surface-walker only: a hit knocks this body off its surface — it loses
    /// cling and falls for a moment before re-attaching. `false` keeps a
    /// crawler holding on when struck.
    #[serde(default)]
    pub cling_breaks_on_hit: bool,
    /// Whether ordinary locomotion ignores gravity before any ability input.
    /// This is baseline body behavior, not the capability to fly. `None` means
    /// the character is silent; `Some(false)` explicitly authors a grounded
    /// baseline. Preparation resolves silence before spawning the body.
    #[serde(default)]
    pub baseline_free_flight: Option<bool>,
    /// Whether this body stands by its centre of gravity
    /// ([`ambition_platformer2d_core::Balance`]): `None` (the default) stands
    /// on the lip of a ledge; `Some(())` takes the long body's balance, and a
    /// row may state its own numbers. A long or heavy body (a giant, a dog)
    /// says `Some`, so it does not stand on a sliver of its box.
    #[serde(default)]
    pub balance: Option<ambition_platformer2d_core::Balance>,
    /// Resistance to walking through other bodies that have this capability.
    #[serde(default)]
    pub body_contact: Option<ambition_platformer2d_core::movement::BodyContact>,
}

impl Default for CharacterLocomotion {
    fn default() -> Self {
        Self {
            // zero, not a guessed default, and that is deliberate: a
            // character that authors a locomotion block and forgets its speed
            // should stand still visibly rather than inherit somebody's idea of
            // a walk. There is no "ordinary" run speed for a body that could be
            // a mite or a giant.
            run_speed: 0.0,
            move_style: MoveStyleSpec::Walk,
            surface_walker: false,
            cling_breaks_on_hit: false,
            // SILENT, not grounded — see the field.
            baseline_free_flight: None,
            balance: None,
            body_contact: None,
        }
    }
}

/// A powered ground mount uses the normal floor and gravity rules.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct GroundDrive {
    /// Forward and upward speeds at entry, in pixels per second.
    pub launch: (f32, f32),
    /// Minimum closing speed for a frontal impact.
    pub impact_speed: f32,
    pub damage: i32,
    pub knockback: f32,
    pub break_sfx: String,
}

/// What this body can be RIDDEN as, and what it can ride (ADR 0020), and
/// where another body can stand on it.
///
/// A shark is rideable because of what a shark IS, and a pirate can board one for the same kind of
/// reason; neither is a decision the placement or the driver makes.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterMount {
    /// The mount CLASS this body offers when ridden. `None` = not a mount.
    ///
    /// Content-defined (`"shark"`, `"mech"`): a rider may board this body only
    /// if its own [`Self::pilotable_classes`] contains this string.
    #[serde(default)]
    pub class: Option<String>,
    /// The mount classes this body may PILOT. Empty = it rides nothing.
    #[serde(default)]
    pub pilotable_classes: Vec<String>,
    /// Damage this MOUNT splashes onto its rider when it dies. `None` = the
    /// rider drops unharmed, which is the ordinary dismount; `Some(n)` is a
    /// mech exploding under whoever was driving it.
    #[serde(default)]
    pub death_splash: Option<i32>,
    /// Where a rider's SOLES rest, as an offset `(x, y)` from this mount's
    /// centre in world units (+y down), authored for a mount FACING RIGHT and
    /// mirrored with its facing: a place on the mount, true for any rider (the
    /// rider stands on it on its own feet). `None` = the mount's top, which
    /// suits a creature ridden on its back; a giant whose rider stands on one
    /// shoulder says where the shoulder is.
    #[serde(default)]
    pub saddle: Option<(f32, f32)>,
    /// The rider is inside this mount and is not drawn (a ship).
    #[serde(default)]
    pub encloses: bool,
    /// Travel speed along the facing and down axes. Zero forward speed permits steering.
    #[serde(default)]
    pub cruise: Option<(f32, f32)>,
    /// Upward speed for a jump from this mount.
    #[serde(default)]
    pub jump_off_speed: Option<f32>,
    #[serde(default)]
    pub drive: Option<GroundDrive>,
    /// The body a room seats on this mount conducts it: it poses the mount's
    /// hands and chooses the rows the mount and its hands are drawn with. So a
    /// hand of a mount seated this way is built as the rider's: on the rider's
    /// side, posed by it, a combatant, and its death the rider's to rule.
    /// `false`: the hands are the mount's own, ridden or not.
    #[serde(default)]
    pub rider_conducts: bool,
    /// The span of the body's back: what a rider's conductor reads as "on
    /// its back" while it is ridden. It is NOT ground by itself: a body
    /// stands on the `ledges` and the `slope` in it. `None` = the body has
    /// no back to climb, and its `ledges` and `slope` are not ground. The
    /// back and its ground are facts of the body: a body that is no mount
    /// (`class: None`) has them too, and they are ground ridden or not.
    #[serde(default)]
    pub back: Option<MountBack>,
    /// The one-way ground of a body that has a `back`: each place its art
    /// shows that a body can stand (a shoulder, the level part of a horn). A
    /// gap between two ledges is not ground.
    #[serde(default)]
    pub ledges: Vec<MountBack>,
    /// More one-way ground of a body that has a `back`, that FOLLOWS ITS
    /// ART: each is a standing surface its sheet publishes
    /// (`surface:<name>:a` / `:b` anchors of each frame), read in the row and
    /// frame the mount is drawn in, so it leans and lifts as the drawing does
    /// (the top of each of the giant gnu's shoulders).
    #[serde(default)]
    pub drawn_ledges: Vec<String>,
    /// The drawn ledge the `saddle` is on (one of `drawn_ledges`): the seat
    /// rises and falls with it, so a rider stands on the surface that is
    /// drawn. `None`: the seat is where `saddle` says.
    #[serde(default)]
    pub saddle_on: Option<String>,
    /// A slope of the body that another body walks (the rump up to the
    /// shoulders): a line of points `(x, y)` about the mount's centre
    /// (+y down), from left to right, for a mount facing right, mirrored with
    /// the side it is drawn facing. Empty = none. It moves with the mount.
    #[serde(default)]
    pub slope: Vec<(f32, f32)>,
    /// The standing surface the sheet publishes for the `slope` (its
    /// `surface:<name>:a` / `:b` anchors are the slope's two ends where the
    /// art is drawn): the whole slope is carried by the move of its ends, so
    /// it bobs and turns with the drawing. `None`: it moves with the mount
    /// only.
    #[serde(default)]
    pub slope_follows: Option<String>,
}

/// A span of a mount (its back, or a ledge of one-way ground), in world units
/// about the mount's centre (+y down), authored for a mount FACING RIGHT and
/// mirrored with the side it is drawn facing, as [`CharacterMount::saddle`] is.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct MountBack {
    /// The back's two ends along x.
    pub left: f32,
    pub right: f32,
    /// The back's top: where a body stands.
    pub top: f32,
    pub thickness: f32,
}

/// This body's two hands. Each hand is a body of its own, built from
/// [`Self::character`] beside its host and joined to it as a limb, so the
/// planner builds a body that states hands as one host and two hand rows.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterHands {
    /// The character each hand is built from.
    pub character: String,
    /// Where the RIGHT hand rests, as an offset `(x, y)` from the host's
    /// centre in world units (+y down); the left rests at its mirror. `None` =
    /// a rest beside the body, sized from the body. The one authority for it:
    /// spawn writes it to each hand's `Limb::home_offset`, and whatever poses
    /// the hands reads it back from there.
    #[serde(default)]
    pub rest: Option<(f32, f32)>,
    /// The limbs it has besides its two hands, each built from
    /// [`Self::character`] in a slot of its own (a giant's leg that kicks).
    #[serde(default)]
    pub more: Vec<CharacterLimb>,
}

/// A limb of a body besides its two hands: its slot (a `LimbSlot` name) and
/// where it rests, as an offset `(x, y)` from the host's centre in world
/// units (+y down).
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterLimb {
    pub slot: String,
    pub rest: (f32, f32),
}

/// Touching this body hurts.
///
/// Absent (`None` on a definition) means it does not, which is the ordinary
/// case: most characters harm only through their moves.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContactDamage {
    /// Knockback strength of the contact — how hard being touched throws you.
    pub strength: f32,
    /// Damage dealt by the contact.
    pub amount: i32,
    /// Whom the touch hurts.
    #[serde(default)]
    pub hurts: ContactVictims,
}

impl Default for ContactDamage {
    fn default() -> Self {
        Self {
            strength: 0.5,
            amount: 1,
            hurts: ContactVictims::Players,
        }
    }
}

/// Whom a body's touch hurts (Q192, 2026-12-03: player-only unless authored
/// otherwise).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum ContactVictims {
    /// Only a body a player drives. Fights between NPCs go through moves, so
    /// an ally whose strike is short is not beaten by a foe's touch alone.
    #[default]
    Players,
    /// Any body the toucher targets.
    Anyone,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A locomotion block authors its speed or gets nothing, so a missing
    /// number is visible as a body that does not move rather than as one that
    /// moves like something else.
    #[test]
    fn an_unauthored_run_speed_is_zero_rather_than_a_guess() {
        assert_eq!(CharacterLocomotion::default().run_speed, 0.0);
        let crawler: CharacterLocomotion =
            ron::from_str("(run_speed: 36.0, move_style: Slither, surface_walker: true)")
                .expect("the authored form parses");
        assert_eq!(crawler.run_speed, 36.0);
        assert!(crawler.surface_walker);
        assert!(!crawler.cling_breaks_on_hit, "unauthored, so it holds on");
    }

    /// A misspelled knob is a refusal, the same contract `ArchetypeSpec` and
    /// `BrainProfile` carry: without it, `surfacewalker: true` compiles clean
    /// and the crawler falls off the ceiling with nothing to read.
    #[test]
    fn an_unknown_knob_is_rejected() {
        let parsed: Result<CharacterLocomotion, _> =
            ron::from_str("(run_speed: 36.0, move_style: Walk, surfacewalker: true)");
        assert!(parsed.is_err());
        let parsed: Result<ContactDamage, _> = ron::from_str("(strength: 0.5, amount: 1, x: 2)");
        assert!(parsed.is_err());
    }
}
