//! What a rewind of one guest's room does to the other rooms, and to state
//! that is on no entity of a room (static review 2026-12-24, S3, S7 to S9,
//! S11 and S26).
//!
//! Alice (seat 0) is in the hub and Bob (seat 1) in the lab, both guests of a
//! host that rewinds guest rooms. A probe in the simulation does one act of a
//! room on one tick. Then a late input rewinds a room across that tick, and
//! the act runs again.

use ambition_app::{AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::combat::{components::DefeatDrops, loot::DefeatSpoils};
use ambition_platformer2d::cutscene::{ActiveCutscene, CutsceneBeat, CutsceneRuntime, CutsceneScript};
use ambition_platformer2d::engine_core::ControlFrame;
use ambition_platformer2d::platformer::lifecycle::{
    InRoomInstance, LiveRoomInstance, ModeVisit, RoomInstanceRoot, RoomReplay, SessionSpawnScope,
};
use ambition_platformer2d::platformer::schedule::{ObjectHitSlot, SimScheduleExt as _};
use ambition_platformer2d::platformer::sim_id::SimId;
use ambition_platformer2d::session::reset::{install_attempt_scoped, AttemptScoped, PerLiveRoom};
use ambition_platformer2d::time::SimTick;
use bevy::prelude::*;

use crate::a_room_rewinds_alone::{guest_sends, guests_in_two_rooms_with};

/// Each act of the probe: the tick and the room it happens in.
#[derive(Resource, Clone, Copy)]
struct Act {
    tick: u64,
    room: LiveRoomInstance,
}

/// The ticks on which a room's block was spent.
#[derive(Resource, Default)]
struct Spent(PerLiveRoom<Vec<u64>>);

impl AttemptScoped for Spent {
    type Attempt = Vec<u64>;

    fn attempts(&self) -> &PerLiveRoom<Vec<u64>> {
        &self.0
    }

    fn attempts_mut(&mut self) -> &mut PerLiveRoom<Vec<u64>> {
        &mut self.0
    }
}

/// Steps of the first player's run, which a mode owner keeps.
#[derive(Component, Default)]
struct RunSteps(u32);

fn step_runs(mut runs: Query<&mut RunSteps>) {
    for mut run in &mut runs {
        run.0 += 1;
    }
}

/// On the act's tick, in the act's room: a body falls and leaves a coin, and
/// a block is spent.
fn act(
    act: Option<Res<Act>>,
    tick: Res<SimTick>,
    roots: Query<&LiveRoomInstance, With<RoomInstanceRoot>>,
    session: Option<Res<ambition_platformer2d::platformer::lifecycle::ActiveSessionScope>>,
    mut spoils: MessageWriter<DefeatSpoils>,
    mut spent: ResMut<Spent>,
) {
    let Some(act) = act.filter(|act| act.tick == tick.0 && roots.iter().any(|room| *room == act.room)) else { return };
    let scope = session.map_or(SessionSpawnScope::UNSCOPED, |session| session.spawn_scope()).in_room(Some(act.room));
    spoils.write(DefeatSpoils {
        body: Entity::PLACEHOLDER,
        parent: SimId::singleton("rewind_probe", "fallen"),
        scope,
        // Far from each body, so nobody takes it.
        pos: Vec2::new(-4000.0, -4000.0),
        economy: None,
        role: Some(DefeatDrops { source: "rewind_probe".into(), coins: 1, ..Default::default() }),
    });
    spent.0.in_room_mut(act.room).push(act.tick);
}

struct Rooms {
    host: Platformer2dSimHarness,
    hub: LiveRoomInstance,
    lab: LiveRoomInstance,
    clients: [Entity; 2],
}

impl Rooms {
    fn new() -> Self {
        Self::with(|_| {})
    }

    fn with(more: impl Fn(&mut App)) -> Self {
        let (host, hub, lab, clients, _) = guests_in_two_rooms_with(|app| {
            let sim = app.sim_schedule();
            install_attempt_scoped::<Spent, _>(app, sim, || true);
            app.add_systems(sim, act.before(ObjectHitSlot).in_set(ambition_platformer2d::platformer::schedule::CombatSet::Resolve));
            app.add_systems(sim, step_runs);
            more(app);
        });
        Self { host, hub, lab, clients }
    }

    fn now(&self) -> u64 {
        self.host.world().resource::<SimTick>().0
    }

    /// One tick with an input on time from each seat but `silent`.
    fn step(&mut self, silent: Option<usize>) {
        let next = self.now() + 1;
        for seat in [0, 1].into_iter().filter(|seat| Some(*seat) != silent) {
            guest_sends(&mut self.host, self.clients, seat, next, ControlFrame::default());
        }
        self.host.app_mut().update();
    }

    /// Six ticks in which `seat` is silent, with an act in `room` on the
    /// third; then, if `late`, the input of the first of them arrives and
    /// walks, which rewinds the room of `seat` across the act.
    fn act_in(&mut self, room: LiveRoomInstance, seat: usize, late: bool) -> u64 {
        let first = self.now() + 1;
        self.host.world_mut().insert_resource(Act { tick: first + 2, room });
        for _ in 0..6 {
            self.step(Some(seat));
        }
        if late {
            let walk = ControlFrame { axis_x: 1.0, ..Default::default() };
            guest_sends(&mut self.host, self.clients, seat, first, walk);
            self.step(Some(seat));
            let stats = self.host.world().resource::<ambition_hosted_world::RoomRollbackStats>();
            assert_eq!(stats.last_rewound_from, Some(first), "premise: the late input rewound its room");
        }
        first + 2
    }

    fn coins(&mut self, room: LiveRoomInstance) -> usize {
        let world = self.host.world_mut();
        world
            .query::<(&ambition_platformer2d::combat::components::FeatureId, &InRoomInstance)>()
            .iter(world)
            .filter(|(id, at)| id.as_str() == "coin:rewind_probe" && at.0 == room)
            .count()
    }

    fn spent(&self, room: LiveRoomInstance) -> Vec<u64> {
        self.host.world().resource::<Spent>().0.in_room(room).cloned().unwrap_or_default()
    }
}

/// S3 and S9: what a room's act made, and what it spent, is the same after a
/// rewind that runs the act again as after a run with no rewind.
#[test]
fn an_act_that_runs_again_leaves_its_coin_and_spends_its_block_once() {
    let mut rooms = Rooms::new();
    let lab = rooms.lab;
    rooms.act_in(lab, 1, false);
    assert_eq!(rooms.coins(lab), 1, "premise: the fallen body leaves a coin");

    let mut rooms = Rooms::new();
    let lab = rooms.lab;
    let at = rooms.act_in(lab, 1, true);
    assert_eq!(rooms.coins(lab), 1, "the coin of the replayed tick");
    assert_eq!(rooms.spent(lab), [at], "the block is spent by the tick that happened, once");
}

/// S3's second half and S8: a rewind of one room makes no second coin in the
/// other, and does not make its spent block whole.
#[test]
fn a_rewind_leaves_the_loot_and_the_spent_blocks_of_the_other_room() {
    let mut rooms = Rooms::new();
    let hub = rooms.hub;
    let at = rooms.act_in(hub, 1, true);
    assert_eq!(rooms.coins(hub), 1, "the rewind of the lab made the hub's coin again");
    assert_eq!(rooms.spent(hub), [at], "the rewind of the lab made the hub's block whole");
}

/// S7: a scene at a line that waits for a dismiss plays on in its room while
/// another room rewinds.
#[test]
fn a_rewind_leaves_the_other_rooms_scene_at_its_line() {
    let mut rooms = Rooms::new();
    let line = CutsceneBeat::Dialogue {
        to: None,
        speaker: "npc_alice".into(),
        text: "Wait here.".into(),
        speaker_character_id: String::new(),
    };
    rooms.host.world_mut().insert_resource(ActiveCutscene::playing(
        CutsceneRuntime::new(CutsceneScript::new("rewind_probe", vec![line])),
        Some(rooms.hub.ordinal()),
    ));
    let lab = rooms.lab;
    rooms.act_in(lab, 1, true);
    assert!(
        rooms.host.world().resource::<ActiveCutscene>().iter().any(|scene| scene.script_id() == "rewind_probe"),
        "the hub's scene ended while the lab went back"
    );
}

/// S11 and S26: a mode owner is the first player's run. A rewind of another
/// room does not step it again, and does not move its visit there.
#[test]
fn a_rewind_of_another_room_does_not_step_the_first_players_run() {
    let mut rooms = Rooms::new();
    let visit = ModeVisit::default().after("rewind_probe_room");
    let run = rooms.host.world_mut().spawn((visit, RunSteps::default())).id();
    let begun = rooms.now();
    let lab = rooms.lab;
    rooms.act_in(lab, 1, true);
    let ticks = rooms.now() - begun;
    assert_eq!(u64::from(rooms.host.world().get::<RunSteps>(run).expect("the run lives").0), ticks, "one step for each tick");
    assert!(rooms.host.world().get_resource::<RoomReplay>().is_none(), "no replay is left open");
}

/// S37 and S40: a flag that a room writes on a tick that did not happen is not
/// in the save. One that did happen is, once no rewind can take it back.
#[test]
fn a_flag_of_a_tick_that_did_not_happen_is_not_saved() {
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    use ambition_platformer2d::platformer::lifecycle::{hold_flag_write, HeldSaveWrites};
    const FLAG: &str = "erased_rewind_probe";
    // The erasure of the first run only: the late input takes its cause away.
    fn erase(world: &mut World) {
        let tick = world.resource::<SimTick>().0;
        let Some(act) = world.get_resource::<Act>().copied().filter(|act| act.tick == tick) else { return };
        if !world.contains_resource::<RoomReplay>() {
            assert!(hold_flag_write(world, Some(act.room), FLAG, true), "a room that rewinds alone holds its write");
        }
    }
    let run = |late: bool| {
        let mut rooms = Rooms::with(|app| {
            let sim = app.sim_schedule();
            app.add_systems(sim, erase.in_set(ambition_platformer2d::platformer::schedule::CombatSet::Resolve));
        });
        let lab = rooms.lab;
        rooms.act_in(lab, 1, late);
        assert!(!rooms.host.world().resource::<AmbitionGameSave>().data().flag(FLAG), "the save has a tick that may run again");
        assert_eq!(rooms.host.world().resource::<HeldSaveWrites>().held_flags().any(|id| id == FLAG), !late);
        for _ in 0..ambition_platformer2d::platformer::lifecycle::ROOM_REWIND_HORIZON_TICKS + 10 {
            rooms.step(None);
        }
        let saved = rooms.host.world().resource::<AmbitionGameSave>().data().flag(FLAG);
        saved
    };
    assert!(run(false), "control: the act that happened settles");
    assert!(!run(true), "the save holds an act that the rewind took back");
}

/// S2 and S12: a card game is its room's. A rewind of another room leaves it
/// and its player's seat as they are, and a rewind of its own room runs the
/// game's time once for each tick.
#[test]
fn a_rewind_leaves_a_card_game_as_a_run_without_one_does() {
    use ambition_platformer2d::characters::{actor::BodyWallet, control::{DrivingParticipant, PlayerSlot}};
    use ambition_tables::{claim::{games_everywhere, AtActivity}, poker::{sit_down, PokerGames, PokerTables}};
    const TABLE: &str = "wet_whistle";
    // The hub's player (seat 0) or the lab's (seat 1) sits, and then the lab
    // goes back.
    let game_after = |seat: u8, late: bool| {
        let mut rooms = Rooms::new();
        let lab = rooms.lab;
        let world = rooms.host.world_mut();
        let body = world
            .query::<(Entity, &DrivingParticipant)>()
            .iter(world)
            .find(|(_, driver)| driver.0 == PlayerSlot(seat))
            .map(|(body, _)| body)
            .expect("a body for the seat");
        world.entity_mut(body).insert(BodyWallet { balance: 100 });
        let table = world.resource::<PokerTables>().get(TABLE).unwrap().clone();
        sit_down(world, body, &table).unwrap();
        for _ in 0..4 {
            rooms.step(None);
        }
        rooms.act_in(lab, 1, late);
        if !late {
            rooms.step(Some(1));
        }
        let world = rooms.host.world();
        assert!(world.get::<AtActivity>(body).is_some(), "seat {seat} is still at the table");
        assert_eq!(world.get::<BodyWallet>(body).unwrap().balance, 100);
        let games: Vec<_> = games_everywhere::<PokerGames>(world).into_iter().filter(|games| games.0.contains_key(TABLE)).collect();
        assert_eq!(games.len(), 1, "the game goes on");
        games[0].checksum()
    };
    for seat in [0, 1] {
        assert_eq!(game_after(seat, true), game_after(seat, false), "the game of seat {seat}, after a rewind and without one");
    }
}

/// The act of a probe that runs with the whole world: the room, on its tick,
/// while that room is not hidden by another's replay.
fn acting_room(world: &mut World) -> Option<LiveRoomInstance> {
    let tick = world.resource::<SimTick>().0;
    let act = world.get_resource::<Act>().copied().filter(|act| act.tick == tick)?;
    let mut roots = world.query_filtered::<&LiveRoomInstance, With<RoomInstanceRoot>>();
    let shown = roots.iter(world).any(|room| *room == act.room);
    shown.then_some(act.room)
}

/// A press on a locked door spends one key, also when the room runs the press
/// again, and the flag is not in the save while that tick may run again.
#[test]
fn a_key_that_turns_again_is_spent_once() {
    use ambition_platformer2d::characters::control::DrivingParticipant;
    use ambition_platformer2d::items::{ItemCatalog, OwnedItems};
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    use ambition_platformer2d::world::rooms::{key_lock_open_flag, DoorLockPressed};
    const ZONE: &str = "lab_key_door";
    fn press(world: &mut World) {
        let Some(room) = acting_room(world) else { return };
        let mut players = world.query_filtered::<(Entity, &InRoomInstance), With<DrivingParticipant>>();
        let body = players.iter(world).find(|(_, at)| at.0 == room).map(|(body, _)| body).expect("a player is in the room");
        world.write_message(DoorLockPressed { zone: ZONE.into(), body, at: Vec2::ZERO });
    }
    for late in [false, true] {
        let mut rooms = Rooms::with(|app| {
            let sim = app.sim_schedule();
            app.add_systems(sim, press.in_set(ambition_platformer2d::platformer::schedule::CombatSet::Resolve));
        });
        let world = rooms.host.world_mut();
        let key = world.resource::<ItemCatalog>().item_by_dialog_id("barrowwardkey").expect("the key ships");
        world.resource_mut::<OwnedItems>().put_back(key, 2);
        let held = world.resource::<OwnedItems>().count(key);
        let lab = rooms.lab;
        rooms.act_in(lab, 1, late);
        let world = rooms.host.world();
        assert_eq!(world.resource::<OwnedItems>().count(key), held - 1, "late: {late}");
        assert!(!world.resource::<AmbitionGameSave>().data().flag(&key_lock_open_flag(ZONE)), "saved before its tick is sure");
        for _ in 0..ambition_platformer2d::platformer::lifecycle::ROOM_REWIND_HORIZON_TICKS + 10 {
            rooms.step(None);
        }
        assert!(rooms.host.world().resource::<AmbitionGameSave>().data().flag(&key_lock_open_flag(ZONE)), "late: {late}");
    }
}

/// A rest in one room moves the day clock once: a rewind of that room rests
/// again from the same hour, and a rewind of another room keeps the rest.
#[test]
fn a_rest_moves_the_day_once_when_a_room_rewinds() {
    use ambition_platformer2d::authored_logic::{AuthoredAsk, CommandCatalog, RunAuthoredCommand};
    use ambition_platformer2d::time::{DayClock, DayCycle};
    fn rest(world: &mut World) {
        let Some(room) = acting_room(world) else { return };
        let call = world.resource::<CommandCatalog>().prepare_line("world.wait 30").expect("the command prepares");
        world.write_message(RunAuthoredCommand::prepared(&call, AuthoredAsk::new("test", "rest")).in_room(Some(room)));
    }
    let hours = |rooms: &Rooms| {
        let world = rooms.host.world();
        let (clock, cycle) = (*world.resource::<DayClock>(), *world.resource::<DayCycle>());
        f64::from(clock.day.max(1)) * 24.0 + f64::from(clock.seconds) / f64::from(cycle.day_length_s) * 24.0
    };
    // The rest is in the hub. Then nothing goes back, the hub does, or the lab.
    for rewound in [None, Some(0), Some(1)] {
        let mut rooms = Rooms::with(|app| {
            let sim = app.sim_schedule();
            app.add_systems(sim, rest.in_set(ambition_platformer2d::platformer::schedule::CombatSet::Resolve));
        });
        let before = hours(&rooms);
        let hub = rooms.hub;
        rooms.act_in(hub, rewound.unwrap_or(1), rewound.is_some());
        let passed = hours(&rooms) - before;
        assert!((30.0..31.0).contains(&passed), "seat {rewound:?} went back, and {passed} hours passed");
    }
}
