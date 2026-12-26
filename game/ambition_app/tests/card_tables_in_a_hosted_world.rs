//! The card tables of a hosted world: the host alone plays them, a guest
//! presses and sees them, and a room that rewinds takes its own table along.

use std::collections::VecDeque;

use ambition_app::Platformer2dSimHarness;
use ambition_hosted_world::bevy_replicon::prelude::*;
use ambition_hosted_world::bevy_replicon::test_app::ServerTestAppExt as _;
use ambition_hosted_world::{GuestInput, GuestSeat, HostedRole, InputFromSeat, LocalSeat, RewindsGuestRooms, RoomRollbackStats};
use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
use ambition_platformer2d::engine_core::{ActivityPress, ControlFrame};
use ambition_tables::claim::{games_everywhere, AtActivity};
use ambition_tables::hosted::HostedTablesPlugin;
use ambition_tables::poker::{rules::{PlayerAction, PokerEvent}, Ask, PokerGame, PokerGames, PokerTables, TableBeat};
use ambition_tables::war::{WarGame, WarGames, WarTables, TURN_UP};
use bevy::prelude::*;

use crate::a_guests_room_rewinds_on_the_host::{host_with_rooms, Alice};
use crate::a_hosted_guest_shows_the_hosts_bodies::booted_with;
use crate::hosted_world::{simulate_nothing, LATENCY};

const ALICE: PlayerSlot = PlayerSlot(0);
const BOB: PlayerSlot = PlayerSlot(1);

fn body_of(sim: &mut Platformer2dSimHarness, seat: PlayerSlot) -> Entity {
    let world = sim.world_mut();
    world.query::<(Entity, &DrivingParticipant)>().iter(world).find(|(_, driver)| driver.0 == seat).expect("the seat drives a body").0
}

fn at_war(sim: &mut Platformer2dSimHarness, seat: PlayerSlot) {
    let def = sim.world().resource::<WarTables>().get("hobford_inn").unwrap().clone();
    let body = body_of(sim, seat);
    ambition_tables::war::sit_down(sim.world_mut(), body, &def).unwrap();
}

fn pressing(press: ActivityPress, now: bool) -> ControlFrame {
    ControlFrame { activity: if now { press } else { ActivityPress::default() }, ..Default::default() }
}

/// A linked host and guest, with Bob's seat on the guest.
fn linked() -> [Platformer2dSimHarness; 2] {
    let with_tables = |role| booted_with(role, move |app| { app.add_plugins(HostedTablesPlugin { role }); });
    let (mut host, mut guest) = (with_tables(HostedRole::Host), with_tables(HostedRole::Guest));
    simulate_nothing(&mut guest);
    // The guest's own devices are those of its first player.
    guest.world_mut().insert_resource(LocalSeat(BOB));
    guest.world_mut().insert_resource(InputFromSeat(ALICE));
    host.app_mut().connect_client(guest.app_mut());
    let world = host.world_mut();
    let client = world.query_filtered::<Entity, With<ConnectedClient>>().single(world).unwrap();
    world.entity_mut(client).insert(GuestSeat(BOB));
    [host, guest]
}

/// One frame of both ends: the guest's input, then the host's rows.
fn frame([host, guest]: &mut [Platformer2dSimHarness; 2], alices: ControlFrame, bobs: ControlFrame) {
    guest.drive_seat(0, bobs);
    guest.app_mut().update();
    host.app_mut().exchange_with_client(guest.app_mut());
    host.drive_seat(0, alices);
    host.app_mut().update();
    host.app_mut().exchange_with_client(guest.app_mut());
}

fn poker(sim: &Platformer2dSimHarness) -> Option<&PokerGame> {
    games_everywhere::<PokerGames>(sim.world()).into_iter().find_map(|games| games.0.get("wet_whistle_friendly")).map(|game| &**game)
}

fn war(sim: &Platformer2dSimHarness) -> Option<&WarGame> {
    games_everywhere::<WarGames>(sim.world()).into_iter().find_map(|games| games.0.get("hobford_inn")).map(|game| &**game)
}

/// The hour is the light, the weather and the timetables: a guest who comes in
/// the morning of its own game stands in the host's evening.
#[test]
fn a_guest_has_the_hosts_hour() {
    use ambition_platformer2d::time::{DayClock, DayCycle};
    let mut ends = linked();
    let cycle = *ends[0].world().resource::<DayCycle>();
    let evening = DayClock { day: 3, ..DayClock::at_hour(&cycle, 19.0) };
    *ends[0].world_mut().resource_mut::<DayClock>() = evening;
    assert_ne!(ends[1].world().resource::<DayClock>().day, 3, "control: the guest has its own day");
    for _ in 0..90 {
        frame(&mut ends, ControlFrame::default(), ControlFrame::default());
    }
    let [host, guest] = ends.each_ref().map(|end| *end.world().resource::<DayClock>());
    assert_eq!((host.day, guest.day), (3, 3));
    assert!((host.seconds - guest.seconds).abs() <= 2.5, "{host:?} and {guest:?}");
}

/// Bob, a guest, plays a hand at the host's table from his own machine. What
/// he is shown there is what the host's table did.
#[test]
fn a_guest_plays_poker_at_the_hosts_table() {
    let mut ends = linked();
    let def = ends[0].world().resource::<PokerTables>().get("wet_whistle_friendly").unwrap().clone();
    for seat in [ALICE, BOB] {
        let body = body_of(&mut ends[0], seat);
        ambition_tables::poker::sit_down(ends[0].world_mut(), body, &def).unwrap();
    }
    let world = ends[0].world_mut();
    let mut games = world.query::<&mut PokerGames>().single_mut(world).unwrap();
    std::sync::Arc::make_mut(games.0.get_mut("wet_whistle_friendly").unwrap()).pace = 64;

    let (mut bobs_acts, mut compared, mut bobs_hands) = (0, 0, 0);
    for now in 0..500 {
        let ask = if now % 2 == 0 { PlayerAction::Call } else { PlayerAction::Check };
        frame(&mut ends, pressing(Ask::Act(ask).press(), now % 5 == 0), pressing(Ask::Act(ask).press(), now % 7 == 0));
        let [host, guest] = &mut ends;
        let bob = body_of(guest, BOB);
        let (Some(real), Some(shown)) = (poker(host), poker(guest)) else { continue };
        let Some(chair) = guest.world().get::<AtActivity>(bob).map(|claim| usize::from(claim.seat)) else { continue };
        for beat in &shown.shown {
            if let Some(same) = real.shown.iter().find(|same| same.serial == beat.serial) {
                // Bob has the cards of his own hand, and nobody else's.
                let his = matches!(&same.what, TableBeat::Event(PokerEvent::HoleCards { seat, .. }) if *seat == chair);
                assert_eq!(if his { same.what.clone() } else { same.what.for_the_room() }, beat.what, "beat {}", beat.serial);
                compared += 1;
                bobs_hands += usize::from(his);
            }
        }
        bobs_acts = bobs_acts.max(shown.shown.iter().filter(|beat| matches!(&beat.what, TableBeat::Event(PokerEvent::Acted { seat, .. }) if *seat == chair)).count());
    }
    assert!(bobs_hands > 0, "Bob was never dealt a hand");
    assert!(compared > 0 && bobs_acts > 0, "Bob acted {bobs_acts} times in one hand that he was shown, and {compared} beats agreed");
    assert!(poker(&ends[0]).unwrap().table.hands_dealt() >= 2);

    // Bob gets up on his machine, and his body there has no seat.
    for _ in 0..10 {
        frame(&mut ends, ControlFrame::default(), pressing(ActivityPress::LEAVE, true));
    }
    let [host, guest] = &mut ends;
    for sim in [host, guest] {
        let (alice, bob) = (body_of(sim, ALICE), body_of(sim, BOB));
        assert!(sim.world().get::<AtActivity>(bob).is_none());
        assert!(sim.world().get::<AtActivity>(alice).is_some(), "Alice still sits, on both machines");
    }
}

/// A battle of War waits for the guest's card, and the guest sees it.
#[test]
fn a_guest_turns_a_card_up_in_the_hosts_war() {
    let mut ends = linked();
    at_war(&mut ends[0], ALICE);
    at_war(&mut ends[0], BOB);
    for now in 0..60 {
        frame(&mut ends, pressing(TURN_UP, now == 20), ControlFrame::default());
    }
    assert_eq!(war(&ends[0]).unwrap().war.battles(), 0, "the battle waits for Bob");
    for now in 0..60 {
        frame(&mut ends, ControlFrame::default(), pressing(TURN_UP, now == 0));
    }
    let [host, guest] = &ends;
    let (real, shown) = (war(host).unwrap(), war(guest).unwrap());
    let counts = |game: &WarGame| (0..game.war.players()).map(|player| game.war.count(player)).collect::<Vec<_>>();
    assert_eq!((real.war.battles(), shown.war.battles(), counts(real)), (1, 1, counts(shown)));
    assert_ne!(real.war, shown.war, "the guest was sent the order of the piles");
    assert!(!shown.shown.is_empty());
}

/// Bob plays rummy at the host's table. His machine has his own hand, and the
/// backs of the others.
#[test]
fn a_guest_plays_rummy_and_is_sent_no_other_hand() {
    use ambition_tables::rummy::{Card, RummyGame, RummyGames, RummyTables};
    let game = |sim: &Platformer2dSimHarness| -> Option<RummyGame> {
        games_everywhere::<RummyGames>(sim.world()).into_iter().find_map(|games| games.0.get("wet_whistle")).map(|game| (**game).clone())
    };
    let mut ends = linked();
    let def = ends[0].world().resource::<RummyTables>().get("wet_whistle").unwrap().clone();
    for seat in [ALICE, BOB] {
        let body = body_of(&mut ends[0], seat);
        ambition_tables::rummy::sit_down(ends[0].world_mut(), body, &def).unwrap();
    }
    let (mut compared, mut bobs_steps) = (0, 0);
    let mut asked = [None; 2];
    for _ in 0..2_000 {
        // Each player reads the table on its own machine.
        let mut turn = |sim: &mut Platformer2dSimHarness, player: PlayerSlot| {
            let body = body_of(sim, player);
            let seat = sim.world().get::<AtActivity>(body).map(|claim| usize::from(claim.seat));
            let ask = seat.zip(game(sim)).and_then(|(seat, game)| {
                let now = game.shown.last().map(|shown| shown.serial);
                let asked = &mut asked[usize::from(player.0)];
                let ask = crate::tables_in_the_world::a_turn_of_rummy(&game.rummy, seat).filter(|_| *asked != now)?;
                *asked = now;
                Some(ask)
            });
            ask.map_or_else(ControlFrame::default, |ask| pressing(ask.press(), true))
        };
        let (alices, bobs) = (turn(&mut ends[0], ALICE), turn(&mut ends[1], BOB));
        frame(&mut ends, alices, bobs);
        let [host, guest] = &mut ends;
        let bob = body_of(guest, BOB);
        let (Some(real), Some(seen)) = (game(host), game(guest)) else { continue };
        let Some(chair) = guest.world().get::<AtActivity>(bob).map(|claim| usize::from(claim.seat)) else { continue };
        for step in &seen.shown {
            let Some(same) = real.shown.iter().find(|same| same.serial == step.serial) else { continue };
            let open = matches!(step.game.phase(), ambition_tables::rummy::Phase::Shown { .. } | ambition_tables::rummy::Phase::Over { .. });
            for seat in 0..real.chairs.len() {
                let hidden = step.game.hand(seat).iter().all(|card| *card == Card::from_index(0).unwrap());
                if seat == chair || open {
                    assert_eq!(step.game.hand(seat), same.game.hand(seat), "step {}", step.serial);
                } else {
                    assert!(hidden, "Bob was sent the hand of seat {seat}");
                }
            }
            compared += 1;
        }
        bobs_steps = bobs_steps.max(seen.shown.iter().filter(|step| matches!(step.news, ambition_tables::rummy::RummyNews::Threw(seat) if seat == chair)).count());
    }
    assert!(compared > 0 && bobs_steps > 0, "{compared} steps agreed, and Bob threw {bobs_steps} cards");
}

/// Alice and Bob each play War, in two rooms.
fn two_wars(late: bool) -> (Vec<WarGame>, RoomRollbackStats) {
    let (mut host, apart) = host_with_rooms(Alice::Apart);
    assert!(apart);
    let client = host.world_mut().spawn(GuestSeat(BOB)).id();
    host.world_mut().insert_resource(RewindsGuestRooms);
    at_war(&mut host, ALICE);
    at_war(&mut host, BOB);
    let mut in_flight: VecDeque<(i32, GuestInput)> = VecDeque::new();
    for now in 1..=400 {
        let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 + 1;
        // Bob is quiet at the end, so that his last press has arrived.
        let bobs = pressing(TURN_UP, now % 11 == 0 && now < 380);
        in_flight.push_back((now, GuestInput { sequence: tick, tick, frame: bobs }));
        while in_flight.front().is_some_and(|(sent, _)| *sent <= if late { now - LATENCY } else { now }) {
            let (_, message) = in_flight.pop_front().unwrap();
            host.world_mut().resource_mut::<Messages<FromClient<GuestInput>>>().write(FromClient { client_id: ClientId::Client(client), message });
        }
        host.drive_seat(0, pressing(TURN_UP, now % 13 == 0));
        host.app_mut().update();
    }
    let mut games: Vec<_> = games_everywhere::<WarGames>(host.world()).into_iter().filter_map(|games| games.0.get("hobford_inn")).map(|game| (**game).clone()).collect();
    games.sort_by_key(|game| format!("{:?}", game.holders));
    (games, *host.world().resource::<RoomRollbackStats>())
}

/// Bob's presses come late, and his room rewinds for them. Both games end as
/// they do when he is on time: his runs again with its room, and Alice's, in
/// the other room, does not.
#[test]
fn a_late_press_replays_the_table_of_its_own_room_only() {
    let (expected, _) = two_wars(false);
    let (late, stats) = two_wars(true);
    assert!(stats.rewinds > 0, "control: no room rewound");
    assert_eq!(expected.len(), 2, "each room has its own game at the table");
    assert!(expected.iter().all(|game| game.war.battles() >= 2 && game.holders.iter().any(|holder| holder.player.is_some())));
    assert_eq!(late, expected);
}
