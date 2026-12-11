//! Zeno's Aqueduct: out of the Math dimension's town, west along the
//! aqueduct (`game/ambition_map_assets/ambition_content/generators/math_town/make_specs.py`).
//!
//! Jon (2026-10-30): "out of town zones with enemies". The player starts on
//! the aqueduct's deck, walks by keys (`common::walk`) east along it over the
//! gate hall's roof into the town's street, and back out along it to the
//! aqueduct.

use ambition_platformer2d::engine_core as ae;

use crate::common::world::{a_session_in, go};

const ZENO: &str = "math_zeno_aqueduct";
const STREET: &str = "math_town_street";
const AQUEDUCT_END: &str = "math_aqueduct_end";
const HOTEL_SQUARE: &str = "math_hotel_square";

#[test]
#[ignore = "dev check: change the rooms or people of the Zeno Aqueduct"]
fn the_aqueduct_runs_from_town_out_to_zenos_reservoir_and_back() {
    let mut app = a_session_in(ZENO);
    go(&mut app, AQUEDUCT_END, Some("math_zeno_aqueduct_east"));
    go(&mut app, HOTEL_SQUARE, Some("math_aqueduct_end_east"));
    go(&mut app, STREET, Some("math_hotel_square_deck_east"));
    go(&mut app, HOTEL_SQUARE, Some("math_town_street_aqueduct_west"));
    go(&mut app, AQUEDUCT_END, Some("math_hotel_square_deck_west"));
    go(&mut app, ZENO, Some("math_aqueduct_end_west"));
}

/// Walk from the Fractal Woods across the two ridge districts and back.
#[test]
#[ignore = "dev check: change the rooms or people of the Zeno Aqueduct"]
fn the_fractal_woods_lie_east_of_the_summit() {
    let mut app = a_session_in("math_fractal_woods");
    go(&mut app, "math_counting_gardens", Some("math_fractal_woods_west"));
    go(&mut app, "math_tessellation_commons", Some("math_counting_gardens_west"));
    go(&mut app, STREET, Some("math_tessellation_commons_west"));
    go(&mut app, "math_tessellation_commons", Some("math_town_street_summit_east"));
    go(&mut app, "math_counting_gardens", Some("math_tessellation_commons_east"));
    go(&mut app, "math_fractal_woods", Some("math_counting_gardens_east"));
}

/// Ivo keeps the Fractal Woods (`math.yarn` `woods_ivo`).
#[test]
#[ignore = "dev check: change the rooms or people of the Zeno Aqueduct"]
fn the_groundskeeper_of_the_fractal_woods_talks() {
    let mut app = a_session_in("math_fractal_woods");
    crate::common::world::talk(&mut app, "npc_math_ivo", "What do you do here?");
}

/// Zeno, halfway along the aqueduct's deck, talks (`math.yarn`
/// `zeno_halfway`): from the deck's town end, past the mite and the owl.
#[test]
#[ignore = "dev check: change the rooms or people of the Zeno Aqueduct"]
fn zeno_is_halfway_to_the_reservoir() {
    let mut app = a_session_in(ZENO);
    crate::common::world::talk(&mut app, "npc_math_zeno", "How far have you got?");
}

/// The Mobius Mine under the woods: Felix Kleinbottle talks (`math.yarn`
/// `mine_kleinbottle`); up the shaft's ladder to the woods, and back down
/// the ladder in their hole.
#[test]
#[ignore = "dev check: change the rooms or people of the Zeno Aqueduct"]
fn the_mobius_mine_lies_under_the_fractal_woods() {
    let mut app = a_session_in("math_mobius_mine");
    crate::common::world::talk(&mut app, "npc_math_kleinbottle", "What do you mine?");
    go(&mut app, "math_fractal_woods", Some("math_mobius_mine_shaft"));
    go(&mut app, "math_mobius_mine", Some("math_fractal_woods_shaft"));
}

/// The Tower of Hanoi, under the gate hall down a ladder: Brother Lucas
/// keeps the count (`math.yarn` `hanoi_lucas`), and the hall is back up.
#[test]
#[ignore = "dev check: change the rooms or people of the Zeno Aqueduct"]
fn the_tower_of_hanoi_lies_under_the_gate_hall() {
    let mut app = a_session_in("math_tower_of_hanoi");
    crate::common::world::talk(&mut app, "npc_math_lucas", "What happens when the last disk is moved?");
    go(&mut app, "math_gate_hall", Some("math_tower_of_hanoi_up"));
    go(&mut app, "math_tower_of_hanoi", Some("math_gate_hall_down"));
}

/// Jon (2026-10-30): "Make sure it's actually 64". The tower has the 64
/// golden disks, each its own prop (`hanoi_disk_01` .. `hanoi_disk_64`), each
/// on one of the three needles, stacked with no gap, and never a larger on a
/// smaller. The player jumps from the floor onto the top disk.
#[test]
#[ignore = "dev check: change the rooms or people of the Zeno Aqueduct"]
fn the_tower_of_hanoi_has_sixty_four_disks_never_a_larger_on_a_smaller() {
    use ambition_app::AgentAction;
    use ambition_platformer2d::platformer::lifecycle::session_world_component;
    use ambition_platformer2d::world::rooms::RoomSet;
    use crate::common::walk::{Pad, walk_to};
    use crate::common::{base, fixed_60hz_room_sim};

    let mut sim = fixed_60hz_room_sim("math_tower_of_hanoi");
    let live = ambition_platformer2d::world::rooms::sole_live_room_definition(sim.world()).cloned().expect("a live room");
    let spec = session_world_component::<RoomSet>(sim.world()).expect("a room set").spec(&live).clone();
    let needles: Vec<f32> = spec.props.iter().filter(|p| p.kind == "hanoi_needle").map(|p| p.pos.x).collect();
    assert_eq!(needles.len(), 3, "the tower has three needles");
    // (size, centre, top, bottom) of each disk.
    let mut disks: Vec<(u32, f32, f32, f32)> = spec
        .props
        .iter()
        .filter_map(|p| {
            let size = p.kind.strip_prefix("hanoi_disk_")?.parse().ok()?;
            Some((size, p.pos.x, p.pos.y - p.size.y * 0.5, p.pos.y + p.size.y * 0.5))
        })
        .collect();
    let mut sizes: Vec<u32> = disks.iter().map(|d| d.0).collect();
    sizes.sort_unstable();
    assert_eq!(sizes, (1..=64).collect::<Vec<_>>(), "each of the 64 disks, once");

    let floor = disks.iter().map(|d| d.3).fold(f32::MIN, f32::max);
    disks.sort_by(|a, b| b.3.total_cmp(&a.3));
    let mut tallest = (0, floor);
    for x in &needles {
        let stack: Vec<_> = disks.iter().filter(|d| (d.1 - x).abs() < 1.0).collect();
        let mut under = (u32::MAX, floor);
        for &&(size, _, top, bottom) in &stack {
            assert!(size < under.0, "disk {size} is on disk {}, a smaller one, on the needle at x {x}", under.0);
            assert!((bottom - under.1).abs() < 0.5, "disk {size} does not lie on what is under it (x {x})");
            under = (size, top);
        }
        if stack.len() > tallest.0 {
            tallest = (stack.len(), under.1);
        }
    }
    let on_needles: usize = needles.iter().map(|x| disks.iter().filter(|d| (d.1 - x).abs() < 1.0).count()).sum();
    assert_eq!(on_needles, 64, "every disk is on a needle");

    // Each disk has a one-way surface. Jump through the disk above to land
    // on it.
    let (_, top) = tallest;
    let x = needles.iter().copied().find(|x| disks.iter().filter(|d| (d.1 - x).abs() < 1.0).any(|d| d.2 == top)).unwrap();
    let stack_edge = spec
        .props
        .iter()
        .filter(|p| p.kind.starts_with("hanoi_disk_") && (p.pos.x - x).abs() < 1.0)
        .map(|p| p.pos.x + p.size.x * 0.5)
        .fold(f32::MIN, f32::max);
    walk_to(&mut Pad::new(&mut sim), ae::Vec2::new(stack_edge + 40.0, floor - 30.0))
        .expect("walk to the foot of the tallest stack");
    let reached_top = (0..600).any(|_| {
        let player = sim.observation();
        let feet = player.player_pos.1 + player.player_size.1 * 0.5;
        if player.on_ground && (feet - top).abs() < 2.0 {
            return true;
        }
        let move_x = ((x - player.player_pos.0) / 24.0).clamp(-1.0, 1.0);
        sim.step(AgentAction { move_x, jump: player.on_ground, jump_held: true, ..base() });
        false
    });
    assert!(reached_top, "reach top disk y={top}: {:?}", sim.observation().player_pos);
    assert_eq!(sim.observation().active_room, "math_tower_of_hanoi");
}

/// The Fibonacci Meadow, east of the Fractal Woods by a side exit, floors
/// level: Farmer Fibbs talks by his counting board (`math.yarn`
/// `meadow_fibbs`), and the woods are back west.
#[test]
#[ignore = "dev check: change the rooms or people of the Zeno Aqueduct"]
fn the_fibonacci_meadow_lies_east_of_the_woods() {
    let mut app = a_session_in("math_fibonacci_meadow");
    crate::common::world::talk(&mut app, "npc_math_fibbs", "How many rabbits do you have?");
    go(&mut app, "math_fractal_woods", Some("math_fibonacci_meadow_west"));
    go(&mut app, "math_fibonacci_meadow", Some("math_fractal_woods_east"));
}

/// Under the Fractal Woods, west of the Mobius Mine on its floor: the roots.
/// The knot of them over the hole up into the woods is shut until the lever
/// under it is pulled; then up into the woods, and back down: a loop.
#[test]
#[ignore = "dev check: change the rooms or people of the Zeno Aqueduct"]
fn the_roots_loop_the_mine_back_up_into_the_woods() {
    use crate::alices_reading_reaches_bob::tap;
    use ambition_platformer2d::engine_core as ae;
    use bevy::prelude::KeyCode;

    let lever = |app: &bevy::prelude::App| {
        app.world()
            .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
            .data()
            .switch("math_roots_knot_lever")
    };
    let mut app = crate::common::world::a_session_in("math_mobius_mine");
    crate::common::world::go(&mut app, "math_fractal_roots", Some("math_mobius_mine_west"));
    assert!(!lever(&app), "control: the knot's lever is not pulled");
    crate::common::world::go_to(&mut app, ae::Vec2::new(324.0, 560.0), "the knot's lever");
    tap(&mut app, KeyCode::KeyF);
    for _ in 0..30 {
        app.update();
    }
    assert!(lever(&app), "the knot's lever is pulled");
    crate::common::world::go(&mut app, "math_fractal_woods", Some("math_fractal_roots_knot"));
    crate::common::world::go(&mut app, "math_fractal_roots", Some("math_fractal_woods_roots"));
}

/// The roots' cracked wall at their west end (a breakable: hit it), chalk
/// dust in the crack: the conjectures behind it (Pierre de Fermette keeps
/// them, `math.yarn` `conjectures_fermette`), and back.
#[test]
#[ignore = "dev check: change the rooms or people of the Zeno Aqueduct"]
fn a_cracked_wall_in_the_roots_hides_the_conjectures() {
    let mut app = a_session_in("math_fractal_roots");
    crate::common::world::break_the_wall(&mut app, "math_roots_cracked_wall", ae::Vec2::new(110.0, 560.0), -1.0);
    go(&mut app, "math_conjectures", Some("secret_math_fractal_roots_west"));
    crate::common::world::talk(&mut app, "npc_math_fermette", "A margin?");
    go(&mut app, "math_fractal_roots", Some("secret_math_conjectures_east"));
}

/// The Observatory on the summit: Johannes Kepplar at the telescope
/// (`math.yarn` `observatory_kepplar`).
#[test]
#[ignore = "dev check: change the rooms or people of the Zeno Aqueduct"]
fn kepplar_keeps_the_observatory() {
    let mut app = a_session_in("math_observatory");
    crate::common::world::talk(&mut app, "npc_math_kepplar", "What are you looking at?");
}

/// The gate hall: the snakes on a Cartesian plane, come through from Mary-O's
/// land, hover over the west gallery (`math.yarn` `hall_cartesian_snakes`).
#[test]
#[ignore = "dev check: change the rooms or people of the Zeno Aqueduct"]
fn the_cartesian_snakes_hover_in_the_gate_hall() {
    let mut app = a_session_in("math_gate_hall");
    crate::common::world::talk(&mut app, "npc_snakes_on_a_cartesian_plane", "How is it?");
}
