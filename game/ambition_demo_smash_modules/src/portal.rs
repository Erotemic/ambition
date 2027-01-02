//! Open a portal recovery pair at the places selected on the casting beat.
//! The body falls toward the entrance while the pair opens.

use ambition_combat_port::BodyPort;
use ambition_combat_port::{
    MoveEffect, MoveEffectPort, HoldStatus, HoldStatusPort, SetVelocity, SetVelocityPort, StatusTickPort,
};
use ambition_extension_sdk::{native_module, 
    phases::TECHNIQUE_EXECUTION, record, EntryDescriptor, Fault, Invocation,
    Limits, ModuleDescriptor, Port, SchemaKey, TriggerBinding,
};
use ambition_portal_port::{
    HeldPairOutcome, HeldPortalPair, HeldPortalPairPort, HeldPortalPairsPort, PortalEnd,
    RecoverySpace, RecoverySpacePort,
};

/// The effect key a move authors for a portal pair. The Smash crate installs
/// this module for its catalog's key (`install_module_technique`).
pub const PORTAL_PAIR: &str = "smash.portal_pair";

/// The status a fighter holds while her pair is open.
pub const OPEN: &str = "smash.portals_open";

/// The entry that keeps a fighter's pair open.
pub const HOLD: &str = "smash.portals_hold";

record! {
    /// A fighter's pair.
    pub struct Pair = SchemaKey::new(crate::PROVIDER, "portal.pair", 1);
    /// Whether it is open.
    1 open: bool,
    /// The slot it is held in. Each opening takes the next, so a pair that
    /// closed on its use is never asked for again.
    2 slot: u32,
    /// The tick it opened: its clock runs from the tick after.
    3 opened_tick: u64,
    /// World seconds before it closes.
    4 remaining_s: f32,
    5 entrance: [f32; 2],
    /// How far above the entrance the exit is.
    7 rise: f32,
    8 half_length: f32,
    9 half_thickness: f32,
    /// The entrance's colour; the exit's is its partner.
    10 look: u32,
    11 closes_on_use: bool,
    12 opening_s: f32,
    13 cast: Option<u32>,
    14 exit: [f32; 2],
    15 match_cast: bool,
}

pub fn module() -> ModuleDescriptor {
    let module = native_module!(crate::PROVIDER, "portal");
    let open_path = format!("{}/{PORTAL_PAIR}", module.key);
    let entry = |name: &'static str, trigger, selector: &'static str, reads, after, run| EntryDescriptor {
        reads,
        writes: vec![Pair::KEY],
        requests: if name == PORTAL_PAIR {
            vec![HeldPortalPairPort::KEY, HoldStatusPort::KEY, SetVelocityPort::KEY]
        } else {
            vec![HeldPortalPairPort::KEY, HoldStatusPort::KEY]
        },
        after,
        limits: Limits { max_requests: 3 },
        ..EntryDescriptor::new(
            name,
            TECHNIQUE_EXECUTION,
            TriggerBinding { port: trigger, selector: selector.into() },
            run,
        )
    };
    ModuleDescriptor {
        schemas: vec![Pair::schema()],
        entries: vec![
            entry(PORTAL_PAIR, MoveEffectPort::KEY, PORTAL_PAIR, vec![BodyPort::KEY, RecoverySpacePort::KEY], Vec::new(), open),
            // After an opening of the same tick, so a fighter who opens a
            // second pair holds the new one and lets the old one go.
            entry(HOLD, StatusTickPort::KEY, OPEN, vec![BodyPort::KEY, HeldPortalPairsPort::KEY], vec![open_path.into()], hold),
        ],
        ..module
    }
}

/// The pair a press opens, after `previous`, aimed by the stick's
/// horizontal part. Every other number is the move's, which admission
/// checked, so a missing one is a fault.
pub fn pair_of(special: &MoveEffect, aim_x: f32, previous: &Pair, tick: u64) -> Result<Pair, Fault> {
    let number = |path: &'static str| special.need(path);
    // The tilt turns both normals together; turning one would change where
    // the pair sends her, not its angle. Positive leans toward +x. Both
    // angles are optional in the move and absent means none: a pair with no
    // aim range ignores the stick.
    let angle = |path: &str| special.number(path).unwrap_or(0.0);
    let facing = if special.facing < 0.0 { -1.0 } else { 1.0 };
    let tilt = (angle("tilt_degrees") + facing * angle("lean_degrees")
        + aim_x.clamp(-1.0, 1.0) * angle("aim_tilt_degrees")).to_radians();
    let rise = number("rise")?;
    let [x, y] = special.position;
    Ok(Pair {
        open: true,
        slot: previous.slot.wrapping_add(1),
        opened_tick: tick,
        remaining_s: number("lifetime_s")? + angle("opening_s"),
        entrance: special.position,
        rise,
        half_length: number("half_extent[0]")?,
        half_thickness: number("half_extent[1]")?,
        look: number("channel_index")? as u32,
        closes_on_use: special.flag("close_on_transit").ok_or(Fault::Module("close_on_transit".into()))?,
        opening_s: angle("opening_s"),
        exit: [x + tilt.sin() * rise, y - tilt.cos() * rise],
        ..Pair::default()
    })
}

/// The held pair `pair` asks for: the entrance facing up, the exit up the
/// shaft facing down, both level.
pub fn held(pair: &Pair) -> HeldPortalPair {
    let end = |at: [f32; 2], normal: [f32; 2]| PortalEnd {
        at,
        normal,
        half_length: pair.half_length,
        half_thickness: Some(pair.half_thickness),
    };
    let look = pair.look as u8;
    HeldPortalPair {
        slot: pair.slot,
        ends: [end(pair.entrance, [0.0, -1.0]), end(pair.exit, [0.0, 1.0])],
        looks: [look, look ^ 1],
        closes_on_use: pair.closes_on_use,
        opening_s: pair.opening_s, frame_cast: pair.match_cast, guide_rims: pair.match_cast,
    }
}

/// A tick of an open pair: spent from the tick after it opened; `None` when
/// it closes.
pub fn age(pair: &Pair, tick: u64, dt: f32) -> Option<Pair> {
    if !pair.open {
        return None;
    }
    let remaining_s = if tick > pair.opened_tick { pair.remaining_s - dt } else { pair.remaining_s };
    (remaining_s > 0.0).then(|| Pair { remaining_s, ..pair.clone() })
}

fn status(held: bool) -> HoldStatus {
    HoldStatus { kind: OPEN.into(), held }
}

/// Select a clear landing column. Use the stage spawn column if the local
/// support search has no space for the aperture and the emerging body.
fn plan_exit(pair: &Pair, aim: f32, facing: f32, space: &RecoverySpace, reposition_onstage: bool) -> [f32; 2] {
    let [x, y] = pair.entrance;
    let [half_x, half_y] = space.half;
    let [width, height] = space.size;
    let half_span = half_x.max(pair.half_length);
    let clear = |[px, py]: [f32; 2]| {
        px >= half_span && px <= width - half_span && py >= 8.0 && py + 2.0 * half_y <= height
            && space.solids.iter().all(|&[left, top, right, bottom]| {
                px + half_span <= left || px - half_span >= right
                    || py + 2.0 * half_y + 8.0 <= top || py - 8.0 >= bottom
            })
    };
    let aim_x = if aim.abs() > 0.18 { pair.exit[0] - x } else { 0.0 };
    let inset = half_x + 8.0;
    if reposition_onstage && space.solids.iter().any(|&[left, top, right, _]| {
        (left + half_x..=right - half_x).contains(&x) && y + half_y <= top + 8.0
    }) {
        let toward = if aim_x != 0.0 { aim_x } else { 100.0 * facing.signum() };
        let clear_landing = |[px, py]: [f32; 2]| {
            clear([px, py]) && space.solids.iter().any(|&[left, top, right, _]| {
                (left + inset..=right - inset).contains(&px) && top >= py + 2.0 * half_y + 8.0
            })
        };
        for shift in [toward, toward * 0.5, -toward, 0.0] {
            let point = [x + shift, (y - 138.0).max(8.0)];
            if clear_landing(point) {
                return point;
            }
        }
    }
    space.solids.iter().flat_map(|&[left, top, right, _]| {
        let lo = (left + inset).max(pair.half_length);
        let hi = (right - inset).min(width - pair.half_length);
        let base_x = x.clamp(lo.min(hi), hi);
        let desired_x = base_x + aim_x;
        let middle = (lo + hi) * 0.5;
        [desired_x.clamp(lo.min(hi), hi), base_x, middle, lo, hi].into_iter().filter_map(move |px| {
            let py = (top - 2.0 * half_y - 26.0).max(8.0);
            let point = [px, py];
            (lo <= hi && clear(point) && py + 2.0 * half_y + 12.0 <= top)
                .then_some((point, (px - desired_x).abs() + (x - base_x).abs() + (py - y).abs() * 0.25))
        })
    }).min_by(|(a, cost_a), (b, cost_b)| {
        cost_a.total_cmp(cost_b).then(a[0].total_cmp(&b[0])).then(a[1].total_cmp(&b[1]))
    }).map(|(point, _)| point).unwrap_or_else(|| {
        let px = space.spawn[0];
        let roof = space.solids.iter()
            .filter(|block| px + half_span > block[0] && px - half_span < block[2])
            .map(|block| block[1])
            .fold(space.spawn[1] + half_y, f32::min);
        [px, roof - 2.0 * half_y - 12.0]
    })
}

/// Set the first velocity so the body reaches the entrance after it opens.
/// If a floor or the lower blast line is close, the arc first rises.
fn entry_arc(pair: &Pair, space: &RecoverySpace, dt: f32) -> (f32, f32) {
    let [x, y] = pair.entrance;
    let [half_x, half_y] = space.half;
    let travel_s = pair.opening_s + 0.085;
    let gravity = space.gravity;
    let terminal = space.terminal_speed;
    let slow_drop = 28.0;
    // Account for the step that applies gravity before it integrates position.
    let warm_speed = slow_drop + gravity * dt * 0.5;
    let until_cap = if gravity > 0.0 {
        ((terminal - warm_speed) / gravity).clamp(0.0, travel_s)
    } else {
        travel_s
    };
    let arrival = terminal.min(warm_speed + gravity * travel_s);
    let fall = warm_speed * until_cap + 0.5 * gravity * until_cap * until_cap + arrival * (travel_s - until_cap);
    // The step that crosses the entrance must end above the lower blast line,
    // or the body falls out of the stage in the tick that would take it.
    let room = (arrival * dt + 2.0).max(7.0);
    let mut travel = fall.min(space.fall_limit - y - room);
    for &[left, top, right, _] in &space.solids {
        if left < x + half_x && right > x - half_x && top >= y + half_y - 4.0 {
            travel = travel.min(top - (y + half_y) - 3.0);
        }
    }
    let uncapped = travel / travel_s - 0.5 * gravity * travel_s;
    let warm_start = if uncapped + gravity * travel_s > terminal {
        terminal - (2.0 * gravity * (terminal * travel_s - travel)).max(0.0).sqrt()
    } else {
        uncapped
    };
    (y + travel, warm_start - gravity * dt * 0.5)
}

/// Adjacent indexed pairs are about 42 degrees apart on a half wheel.
/// Give each seat three consecutive pairs. The fighter selects the first
/// pair in that group. Keep the low bit for the direction of travel.
fn match_look(seat: u32, slot: u32, authored: u32) -> u32 {
    let shade = (slot.wrapping_sub(1) % 3 + (authored / 2) % 3) % 3;
    2 * (3 * seat + shade) + (authored & 1)
}

fn open(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let special = inv.trigger::<MoveEffectPort>()?.clone();
    let aim_x = inv.observe::<BodyPort>()?.as_ref().and_then(|b|b.r#move.as_ref()?.aim).map_or(0.0, |[x, _]| x);
    let mut pair = pair_of(&special, aim_x, &Pair::load(inv)?, inv.tick().expect("a simulation entry"))?;
    let space = inv.observe::<RecoverySpacePort>().ok();
    if let Some(seat) = space.and_then(|space| space.match_seat) {
        pair.look = match_look(seat, pair.slot, pair.look);
    }
    if pair.opening_s > 0.0 {
        pair.cast = inv.occurrence();
        if let Some(space) = space {
            pair.match_cast = space.match_seat.is_some();
            if pair.match_cast || special.flag("land_on_support") == Some(true) {
                pair.exit = plan_exit(&pair, aim_x, special.facing, space, pair.match_cast);
            }
            let (entrance_y, velocity_y) = entry_arc(&pair, space, inv.dt());
            pair.entrance[1] = entrance_y;
            inv.submit::<SetVelocityPort>(SetVelocity { velocity: [0.0, velocity_y] })?;
        }
    }
    pair.store(inv)?;
    inv.submit::<HoldStatusPort>(status(true))?;
    inv.submit::<HeldPortalPairPort>(held(&pair))
}

fn hold(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let mut pair = Pair::load(inv)?;
    let opened_now = inv.tick() == Some(pair.opened_tick);
    let outcome = if pair.opening_s > 0.0 && !opened_now {
        inv.observe::<HeldPortalPairsPort>()?.pairs.iter().find(|record| record.slot == pair.slot
            && record.module == "smash::portal").map(|record| record.outcome)
    } else {
        None
    };
    if outcome == Some(HeldPairOutcome::Open) {
        pair.cast = None;
    }
    let replaced = pair.cast.is_some() && inv.observe::<BodyPort>()?.as_ref().and_then(|b| b.r#move.as_ref().map(|m|m.occurrence)) != pair.cast;
    let abandoned = replaced || matches!(outcome, Some(HeldPairOutcome::ClosedOnUse | HeldPairOutcome::Fizzled
        | HeldPairOutcome::RefusedInvalid | HeldPairOutcome::RefusedNoRoom));
    if let Some(left) = age(&pair, inv.tick().expect("a simulation entry"), inv.dt()).filter(|_| !abandoned) {
        left.store(inv)?;
        inv.submit::<HeldPortalPairPort>(held(&left))
    } else {
        Pair { open: false, ..pair }.store(inv)?;
        inv.submit::<HoldStatusPort>(status(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_recovery_can_return_to_raised_support() {
        let pair = Pair {
            entrance: [300.0, 405.0],
            exit: [300.0, 170.0],
            half_length: 40.0,
            ..Pair::default()
        };
        let space = RecoverySpace {
            half: [18.0, 26.0], size: [640.0, 700.0], spawn: [320.0, 600.0],
            fall_limit: 740.0, gravity: 1100.0, terminal_speed: 500.0, match_seat: None,
            solids: vec![[0.0, 610.0, 640.0, 700.0], [180.0, 400.0, 420.0, 401.0]],
        };
        let [x, y] = plan_exit(&pair, 0.0, 1.0, &space, false);
        assert_eq!(x, 300.0);
        assert!(y + 2.0 * space.half[1] < 400.0);
    }

    /// The step that crosses the entrance ends in the stage, at each speed of
    /// falling and from each height over the lower blast line.
    #[test]
    fn a_low_entrance_leaves_room_for_one_step_of_the_fall() {
        let dt = 1.0 / 60.0;
        for terminal in [320.0, 600.0, 900.0] {
            for above in [15.0, 60.0, 400.0] {
                let space = RecoverySpace {
                    half: [32.0, 41.0], size: [640.0, 640.0], spawn: [320.0, 100.0],
                    fall_limit: 720.0, gravity: 1100.0, terminal_speed: terminal, match_seat: Some(0),
                    solids: Vec::new(),
                };
                let pair = Pair { entrance: [620.0, 720.0 - above], opening_s: 0.42, ..Pair::default() };
                let (entrance, _) = entry_arc(&pair, &space, dt);
                let arrival = f32::min(terminal, 28.0 + 1100.0 * (0.42 + 0.085));
                assert!(entrance + arrival * dt <= 720.0, "terminal {terminal}, {above} above: {entrance}");
            }
        }
    }

    #[test]
    fn a_narrow_support_uses_the_spawn_column() {
        let pair = Pair {
            entrance: [1000.0, 690.0],
            exit: [1210.0, 620.0],
            half_length: 40.0,
            ..Pair::default()
        };
        let space = RecoverySpace {
            half: [18.0, 32.0], size: [640.0, 480.0], spawn: [320.0, 204.0],
            fall_limit: 720.0, gravity: 1100.0, terminal_speed: 320.0, match_seat: Some(0),
            solids: vec![[303.0, 300.0, 337.0, 332.0], [302.0, 112.0, 338.0, 128.0]],
        };
        let [x, y] = plan_exit(&pair, 1.0, 1.0, &space, false);
        assert_eq!(x, space.spawn[0]);
        assert!(y + 2.0 * space.half[1] < 112.0, "the body emerges above the overhead platform");
    }
    use ambition_combat_port::SpecialParam;

    fn special(close_on_transit: bool) -> MoveEffect {
        let params = [
            ("rise", 150.0),
            ("half_extent[0]", 26.0),
            ("half_extent[1]", 6.0),
            ("lifetime_s", 2.5),
            ("tilt_degrees", 0.0),
            ("aim_tilt_degrees", 30.0),
            ("channel_index", 8.0),
        ]
        .into_iter()
        .map(|(path, n)| (path.to_string(), SpecialParam::Number(n)))
        .chain(std::iter::once(("close_on_transit".to_string(), SpecialParam::Flag(close_on_transit))))
        .collect();
        MoveEffect { position: [100.0, 200.0], facing: -1.0, params, ..Default::default() }
    }

    #[test]
    fn casts_cycle_without_sharing_a_colour_with_another_seat() {
        let mut used = std::collections::HashSet::new();
        for seat in 0..4 {
            for slot in 1..=3 {
                let look = match_look(seat, slot, 8);
                let [a, b] = held(&Pair { look, ..Pair::default() }).looks;
                assert_eq!(b, a ^ 1);
                assert!(used.insert(a) && used.insert(b));
                assert_eq!(match_look(seat, slot + 3, 8), look);
            }
        }
    }

    /// The entrance is at her facing up and the exit `rise` above facing
    /// down, in the next slot, coloured as a pair; a right stick leans the
    /// pair right by the aim range, whichever way she faces.
    #[test]
    fn a_press_opens_an_entrance_and_an_exit_above_it() {
        let pair = pair_of(&special(false), 0.0, &Pair { slot: 4, ..Pair::default() }, 9).unwrap();
        let asked = held(&pair);
        assert_eq!(asked.slot, 5);
        assert_eq!((asked.ends[0].at, asked.ends[0].normal), ([100.0, 200.0], [0.0, -1.0]));
        assert_eq!((asked.ends[1].at, asked.ends[1].normal), ([100.0, 50.0], [-0.0, 1.0]));
        assert_eq!((asked.ends[0].half_length, asked.ends[0].half_thickness), (26.0, Some(6.0)));
        assert_eq!((asked.looks, asked.closes_on_use), ([8, 9], false));
        let leaned = held(&pair_of(&special(true), 1.0, &Pair::default(), 9).unwrap());
        assert!((leaned.ends[1].at[0] - (100.0 + 150.0 * 30f32.to_radians().sin())).abs() < 1e-3, "{leaned:?}");
        assert!(leaned.closes_on_use);
    }

    /// The clock runs from the tick after the opening, and the pair closes
    /// when it runs out.
    #[test]
    fn a_pair_closes_when_its_clock_runs_out() {
        let pair = Pair { open: true, opened_tick: 9, remaining_s: 0.5, ..Pair::default() };
        assert_eq!(age(&pair, 9, 0.25).map(|p| p.remaining_s), Some(0.5), "the opening tick spent the clock");
        assert_eq!(age(&pair, 10, 0.25).map(|p| p.remaining_s), Some(0.25));
        assert_eq!(age(&Pair { remaining_s: 0.25, ..pair.clone() }, 10, 0.25), None, "a spent pair stayed open");
        assert_eq!(age(&Pair { open: false, ..pair }, 10, 0.25), None);
    }
}
