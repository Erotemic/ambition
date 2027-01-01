//! The cabin and the sounds it uses during a trip.
pub const LIFT: &str = "math_hotel_lift";
pub const DOORS_CLOSE: &str = "world.lift.doors_close";
pub const DOORS_OPEN: &str = "world.lift.doors_open";
pub const DEPART: &str = "world.lift.depart";
pub const CHIME: &str = "world.lift.chime";
pub const MOTOR: &str = "world.lift.motor";

pub const CUES: [&str; 5] = [DOORS_CLOSE, DEPART, MOTOR, CHIME, DOORS_OPEN];
