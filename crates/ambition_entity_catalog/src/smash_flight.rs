//! Authored payload of a flight along a drawn way: `smash.flight`.
//! `ambition_fighter_specials::flight` moves the body.

use serde::{Deserialize, Serialize};

use crate::EffectRef;

pub const FLIGHT: &str = "smash.flight";
/// A rise that keeps the speed that the body had when the move began.
pub const MOMENTUM_LIFT: &str = "smash.momentum_lift";

/// One part of the way.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightLeg {
    /// The points of the way after its start `(0.0, 0.0)`, body-local (`+x` ahead, `+y` down). A smooth curve goes through them.
    pub way: Vec<(f32, f32)>,
    pub seconds: f32,
    /// The stick at the start of the leg picks its side: `+x` is then toward the stick. With no stick it is ahead.
    #[serde(default)]
    pub side_by_stick: bool,
    /// With no stick, `+x` of this leg is behind the body.
    #[serde(default)]
    pub else_behind: bool,
    /// The effect at the start of the leg, mirrored with its side: the line of the way.
    #[serde(default)]
    pub vfx: String,
    /// The body hangs for [`PRESS_WAITS_S`] at the start of the leg and flies it only if the special is pressed.
    /// A press in the last part of the leg before it counts too.
    #[serde(default)]
    pub needs_press: bool,
    /// The way instead if the stick points up at the start of the flight. Read on the first leg.
    /// In the air it is taken one time before the body lands.
    #[serde(default)]
    pub up_way: Vec<(f32, f32)>,
    /// What the body does at the start of the leg, where it is then.
    #[serde(default)]
    pub leaves: Option<EffectRef>,
}

/// Another body of the same look, on the way that the fighter did not take.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightTwin {
    /// Its catalog row.
    pub character: String,
    /// The part of the move's damage that its blow does.
    pub part: f32,
    /// How long it stays after its way.
    pub lingers_s: f32,
    pub vfx: String,
    /// The size of `vfx`.
    #[serde(default = "one")]
    pub vfx_scale: f32,
    /// The part of its damage with which it repeats the fighter's next attack while it stays. `0.0` repeats nothing.
    #[serde(default)]
    pub echo: f32,
}

fn one() -> f32 {
    1.0
}

/// How long a leg waits for its press.
pub const PRESS_WAITS_S: f32 = 0.25;

/// What the way does to a foe who touches it after the body has passed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightTrace {
    pub damage: i32,
    /// Feel multiplier of the push.
    pub knockback: f32,
    /// Half of the width of one mark, and the time between two marks.
    pub half: f32,
    pub every_s: f32,
    pub stays_s: f32,
    /// The effect at each mark.
    #[serde(default)]
    pub vfx: String,
    #[serde(default)]
    pub vfx_scale: f32,
}

/// A thing that stands where the flight began: the planet that he circles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightPost {
    /// From the start of the flight, `+x` ahead.
    pub at: (f32, f32),
    pub vfx: String,
    pub vfx_scale: f32,
    pub damage: i32,
    pub knockback: f32,
    pub half: f32,
    pub stays_s: f32,
}

/// Authored parameters of one flight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightParams {
    pub legs: Vec<FlightLeg>,
    /// Move in steps of this many seconds, as the cells of an automaton do. `0.0` is smooth.
    #[serde(default)]
    pub step_s: f32,
    /// How far the stick turns the way, in degrees.
    #[serde(default)]
    pub bend_degrees: f32,
    /// The part of its speed that the body keeps at the end.
    #[serde(default)]
    pub keeps: f32,
    /// A jump or an attack leaves the flight early.
    #[serde(default)]
    pub can_leave: bool,
    /// The effect that starts when the body leaves early: what it rode flies on.
    #[serde(default)]
    pub left_behind: Option<EffectRef>,
    /// What starts where the body is when a blow ends its flight: the rocket goes off early.
    #[serde(default)]
    pub on_struck: Option<EffectRef>,
    /// The middle of each leg's effect from the start of the leg, and its size.
    #[serde(default)]
    pub vfx_at: (f32, f32),
    #[serde(default)]
    pub vfx_scale: f32,
    #[serde(default)]
    pub trace: Option<FlightTrace>,
    #[serde(default)]
    pub post: Option<FlightPost>,
    /// The whole way turns to where the stick points. With no stick it is as drawn.
    #[serde(default)]
    pub aimed: bool,
    /// Letting go of the special leaves the flight early, along the way.
    #[serde(default)]
    pub leaves_on_release: bool,
    /// The speed along the way at the end, early or not. `0.0` keeps a part of its own (`keeps`).
    #[serde(default)]
    pub leave_speed: f32,
    /// The end of the flight is the end of the move.
    #[serde(default)]
    pub ends_move: bool,
    /// It rides on a floor: a strike of a foe from under its feet stops there.
    #[serde(default)]
    pub floor: bool,
    #[serde(default)]
    pub twin: Option<FlightTwin>,
}

/// Authored parameters of a rise that keeps the speed of the body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MomentumLiftParams {
    /// The time from this event to the rise. The speed is read at the event.
    pub after_s: f32,
    /// The rise with no speed at all.
    pub rise: f32,
    /// How much more height each 100 px/s of fall gives, as a part of the plain height.
    pub gain_per_100: f32,
    /// The most that a fall can add.
    pub most: f32,
    /// The part of the sideways speed that is added to the drift.
    pub drift: f32,
    /// The effect at the rise, larger with the speed that was kept.
    pub vfx: String,
    /// While the body falls, the row `<ring>_1` to `<ring>_5` round it says how much it has. Empty for none.
    #[serde(default)]
    pub ring: String,
}

pub fn check_momentum_lift_params(params: &crate::ParamValue) -> Result<(), String> {
    let lift: MomentumLiftParams = params.hydrate().map_err(|error| error.to_string())?;
    if !(lift.rise > 0.0 && lift.after_s >= 0.0 && lift.gain_per_100 >= 0.0 && lift.most >= 0.0) {
        return Err("a momentum lift needs a rise above zero, and no negative gain".into());
    }
    Ok(())
}

/// Burn a tank in any direction while the special is held.
pub const THRUST: &str = "smash.thrust";

/// Authored parameters of a tank that burns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThrustParams {
    pub fuel_s: f32,
    pub speed: f32,
    /// A tap burns this long.
    pub least_s: f32,
    /// The puff at the nozzle (empty for none: fire about the body is an ignition look), its size, and the time between two.
    pub vfx: String,
    pub vfx_scale: f32,
    pub every_s: f32,
    /// How far behind the way of the body the nozzle is.
    pub nozzle: f32,
    /// What the steam does to a foe: at most `hits` times.
    pub damage: i32,
    pub knockback: f32,
    pub half: f32,
    pub hits: u32,
    /// How strongly it pulls up beside the stick: a stick to the side then flies up and to the side.
    /// A stick that points down is not changed. `0.0` flies where the stick points.
    #[serde(default)]
    pub rises: f32,
    /// How fast the way can turn, in degrees per second. `0.0` turns at once.
    #[serde(default)]
    pub turn_deg_per_s: f32,
    /// With the head against the underside of a floor, it goes out round an edge that is this near, in pixels.
    #[serde(default)]
    pub rounds_edge: f32,
}

pub fn check_thrust_params(params: &crate::ParamValue) -> Result<(), String> {
    let thrust: ThrustParams = params.hydrate().map_err(|error| error.to_string())?;
    if !(thrust.fuel_s > 0.0 && thrust.speed > 0.0 && thrust.every_s > 0.0 && thrust.half > 0.0 && thrust.least_s <= thrust.fuel_s && thrust.rises >= 0.0 && thrust.rounds_edge >= 0.0 && thrust.turn_deg_per_s >= 0.0) {
        return Err("a tank needs fuel, a speed, a time between puffs and a size above zero, and holds its least burn".into());
    }
    Ok(())
}

impl MomentumLiftParams {
    /// Which of the five steps of the ring a fall at `fall` fills. `0` is an empty ring, and it is not shown.
    pub fn step(&self, fall: f32) -> u32 {
        let more = (fall.max(0.0) / 100.0 * self.gain_per_100).min(self.most);
        if self.most > 0.0 { (5.0 * more / self.most + 1e-4) as u32 } else { 0 }
    }

    /// The velocity of the rise for a body that moved at `side` and fell at `fall`.
    pub fn velocity(&self, side: f32, fall: f32) -> (f32, f32) {
        let more = (fall.max(0.0) / 100.0 * self.gain_per_100).min(self.most);
        // The height goes with the square of the speed.
        (side * self.drift, -self.rise * (1.0 + more).sqrt())
    }
}

impl FlightParams {
    pub fn seconds(&self) -> f32 {
        self.legs.iter().map(|leg| leg.seconds).sum()
    }
}

impl FlightLeg {
    /// The place on the way after `part` of the leg (`0.0` to `1.0`).
    pub fn at(&self, part: f32) -> (f32, f32) {
        let points = self.way.len();
        if points == 0 {
            return (0.0, 0.0);
        }
        let point = |i: isize| match i.clamp(0, points as isize) {
            0 => (0.0, 0.0),
            i => self.way[i as usize - 1],
        };
        let along = part.clamp(0.0, 1.0) * points as f32;
        let from = (along.floor() as isize).min(points as isize - 1);
        let f = along - from as f32;
        let (a, b, c, d) = (point(from - 1), point(from), point(from + 1), point(from + 2));
        // Catmull-Rom.
        let axis = |a: f32, b: f32, c: f32, d: f32| {
            0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f)
        };
        // A straight way is flown at one speed.
        if points == 1 {
            return (c.0 * f, c.1 * f);
        }
        (axis(a.0, b.0, c.0, d.0), axis(a.1, b.1, c.1, d.1))
    }
}

pub fn check_flight_params(params: &crate::ParamValue) -> Result<(), String> {
    let flight: FlightParams = params.hydrate().map_err(|error| error.to_string())?;
    if flight.legs.is_empty() || flight.legs.iter().any(|leg| leg.way.is_empty() || !(leg.seconds > 0.0)) {
        return Err("a flight needs legs, and each leg points and a time".into());
    }
    if flight.vfx_scale <= 0.0 && flight.legs.iter().any(|leg| !leg.vfx.is_empty()) {
        return Err("a leg has an effect, and `vfx_scale` is not above zero".into());
    }
    if flight.trace.as_ref().is_some_and(|trace| !(trace.every_s > 0.0 && trace.stays_s > 0.0 && trace.half > 0.0)) {
        return Err("a trace needs a width and times above zero".into());
    }
    if flight.post.as_ref().is_some_and(|post| !(post.half > 0.0 && post.stays_s > 0.0 && post.vfx_scale > 0.0)) {
        return Err("a post needs a size and a time above zero".into());
    }
    if flight.twin.is_some() && flight.legs[0].up_way.is_empty() {
        return Err("a twin flies the other of two ways, and the first leg has one".into());
    }
    if flight.left_behind.is_some() && !flight.can_leave {
        return Err("`left_behind` never starts: the flight cannot be left".into());
    }
    Ok(())
}

/// The body that a flight makes.
pub fn flight_character_refs(effect: &EffectRef) -> Vec<String> {
    effect.params.hydrate::<FlightParams>().ok().and_then(|flight| flight.twin).map(|twin| twin.character).into_iter().collect()
}

/// The effect that a flight carries.
pub fn flight_effect_refs(effect: &EffectRef) -> Vec<EffectRef> {
    effect.params.hydrate::<FlightParams>().ok().map(|flight| flight.legs.into_iter().filter_map(|leg| leg.leaves).chain(flight.left_behind).chain(flight.on_struck).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_faster_fall_gives_more_height_and_none_gives_less() {
        let lift = MomentumLiftParams { after_s: 0.1, rise: 940.0, gain_per_100: 0.07, most: 0.35, drift: 0.6, vfx: String::new(), ring: String::new() };
        assert_eq!((lift.step(-300.0), lift.step(90.0), lift.step(250.0), lift.step(900.0)), (0, 0, 2, 5));
        let height = |fall: f32| lift.velocity(0.0, fall).1.powi(2) / 940.0_f32.powi(2);
        assert!((height(-300.0) - 1.0).abs() < 1e-4, "a press while she rises is a plain one");
        assert!((height(300.0) - 1.21).abs() < 1e-3);
        assert!((height(2000.0) - 1.35).abs() < 1e-3);
    }

    #[test]
    fn a_way_goes_through_its_points() {
        let leg = FlightLeg { way: vec![(40.0, -60.0), (0.0, -120.0)], seconds: 1.0, side_by_stick: false, else_behind: false, vfx: String::new(), needs_press: false, up_way: Vec::new(), leaves: None };
        assert_eq!(leg.at(0.0), (0.0, 0.0));
        assert_eq!(leg.at(0.5), (40.0, -60.0));
        assert_eq!(leg.at(1.0), (0.0, -120.0));
        let straight = FlightLeg { way: vec![(50.0, -100.0)], seconds: 1.0, side_by_stick: false, else_behind: false, vfx: String::new(), needs_press: false, up_way: Vec::new(), leaves: None };
        assert_eq!(straight.at(0.25), (12.5, -25.0));
    }
}
