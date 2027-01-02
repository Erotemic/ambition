//! A panel of `panels.ron` in the shipped composition: a player buys at it
//! with a real pad, and what it did rewinds.

use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::authored_logic::{AuthoredAsk, CommandCatalog, RunAuthoredCommand};
use ambition_platformer2d::characters::actor::{BodyCombat, BodyWallet, CharacterForm};
use ambition_platformer2d::input::participant::SeatInputContexts;
use ambition_platformer2d::items::OwnedItems;
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::runtime::activity_seat::{AtActivity, ACTIVITY_CONTEXT};
use ambition_platformer2d::runtime::panels::{open_panel, view_of, OpenPanel};
use ambition_platformer2d::world::panels::{PanelFile, PanelPress, PanelRowState, PanelView, PanelViews};
use ambition_platformer2d::world::scoped_rules::{DeclaredRules, RulesScope};
use bevy::prelude::*;

use crate::common::{base, fixed_60hz_room_options, walk::the_player};
use crate::local_play_modes::{seat_one_bodies, session, tap, the_primary};

fn updates(app: &mut App, count: usize) {
    for _ in 0..count {
        app.update();
    }
}

fn purse(world: &World, body: Entity) -> i32 {
    world.get::<BodyWallet>(body).unwrap().balance
}

fn has(world: &World, item: &str) -> u32 {
    world.resource::<OwnedItems>().count(ambition_platformer2d::items::item_catalog(world).item_by_id(item).unwrap())
}

fn ended(world: &World, panel: &str) -> Vec<String> {
    let prefix = format!("panel.{panel}.");
    let flags = world.resource::<AmbitionGameSave>().data().flags();
    flags.iter().filter(|flag| flag.on).filter_map(|flag| flag.id.strip_prefix(&prefix)).filter(|end| *end != "played").map(str::to_owned).collect()
}

/// Ambition's own panels, and `more`.
fn with_panels(world: &mut World, more: &str) {
    let more: PanelFile = ron::from_str(more).unwrap();
    assert!(world.resource_mut::<DeclaredRules<PanelFile>>().amend(RulesScope::UntaggedRooms, |file| file.0.extend(more.0)));
}

fn row<'a>(view: &'a PanelView, key: &str) -> &'a ambition_platformer2d::world::panels::PanelRowView {
    view.rows.iter().find(|row| row.key == key).unwrap_or_else(|| panic!("no row {key} in {view:?}"))
}

#[test]
fn a_player_buys_at_the_hub_shop_with_a_pad() {
    let (mut app, pads) = session(1, true);
    tap(&mut app, pads[0], GamepadButton::South);
    updates(&mut app, 20);
    let body = the_primary(&mut app);
    app.world_mut().entity_mut(body).insert(BodyWallet { balance: 20 });
    let form = app.world().get::<CharacterForm>(body).unwrap().id().to_owned();
    let line = format!("panel.open {form} hub_shop");
    let command = app.world().resource::<CommandCatalog>().prepare_line(&line).unwrap();
    app.world_mut().write_message(RunAuthoredCommand::prepared(&command, AuthoredAsk::new("test", "panel")));
    updates(&mut app, 8);
    assert_eq!(app.world().get::<OpenPanel>(body).map(|open| open.panel.as_str()), Some("hub_shop"));
    assert_eq!(app.world().resource::<SeatInputContexts>().for_seat(0).owner(), Some(ACTIVITY_CONTEXT));

    let view = view_of(app.world(), body).unwrap();
    assert_eq!((view.purse, view.cursor), (Some(20), 0));
    assert_eq!(row(&view, "fireball").state, PanelRowState::Off("You need 20 more coins".into()));
    assert_eq!(app.world().resource::<PanelViews>().0, [(0, view)], "a drawer sees what the simulation sees");

    let cells = has(app.world(), "healthcell");
    tap(&mut app, pads[0], GamepadButton::South);
    updates(&mut app, 4);
    assert_eq!((purse(app.world(), body), has(app.world(), "healthcell")), (12, cells + 1));
    tap(&mut app, pads[0], GamepadButton::DPadDown);
    updates(&mut app, 4);
    assert_eq!(view_of(app.world(), body).unwrap().cursor, 1);
    tap(&mut app, pads[0], GamepadButton::East);
    updates(&mut app, 4);
    assert!(app.world().get::<OpenPanel>(body).is_none() && app.world().get::<AtActivity>(body).is_none());
    assert_eq!(ended(app.world(), "hub_shop"), ["healthcell"], "a story can ask what the player took last");
}

#[test]
fn two_players_want_the_last_sword() {
    last_sale(false);
}

#[test]
fn two_players_want_the_last_sword_with_room_rewind() {
    last_sale(true);
}

fn last_sale(independent: bool) {
    use ambition_platformer2d::engine_core::{ConfirmedFrameBoundary, ConfirmedFrameBoundaryPublished, RoomConfirmations};
    use ambition_platformer2d::platformer::schedule::{GameplaySimulationRoot, SimScheduleExt};
    #[derive(Resource)]
    struct HoldAt(i32);
    use ambition_platformer2d::platformer::lifecycle::SimulationIslands;
    use ambition_platformer2d::item_runtime::committed_bag::{HeldBagOperations, proposing_room, retract_room};
    use ambition_platformer2d::time::SimTick;
    let (mut app, pads) = session(2, true);
    tap(&mut app, pads[0], GamepadButton::South);
    tap(&mut app, pads[1], GamepadButton::Start);
    updates(&mut app, 20);
    let bodies = [the_primary(&mut app), seat_one_bodies(&mut app)[0]];
    with_panels(app.world_mut(), r#"{ "last": ( title: "Last one", rows: [
        ( key: "bomb", text: "Bomb", stock: 1, trade: ( pay_coins: 6, grants: { "bomb": 1 } ) ),
        ( key: "bye", text: "Goodbye", closes: true, run: "world.set_flag said_goodbye true" ),
    ] ) }"#);
    let bombs = has(app.world(), "bomb");
    for body in bodies {
        app.world_mut().entity_mut(body).insert(BodyWallet { balance: 10 });
        open_panel(app.world_mut(), body, "last").unwrap();
    }
    updates(&mut app, 8);
    let press = |app: &mut App, slot: u8, press: PanelPress| {
        use ambition_platformer2d::characters::control::{PlayerSlot, SeatActivityPresses};
        app.world_mut().resource_mut::<SeatActivityPresses>().press(PlayerSlot(slot), press.press());
    };
    let choice = |app: &App, body| app.world().get::<OpenPanel>(body).unwrap().last.clone();
    if independent {
        let tick = app.world().resource::<SimTick>().0;
        app.insert_resource(SimulationIslands);
        let room = proposing_room(app.world(), bodies[0]).expect("the buyer has a room");
        // The local host publishes its own boundary each tick. Hold the room
        // at a known cut after publication and before any buyer can act.
        let sim = app.sim_schedule();
        app.add_systems(sim, (move |world: &mut World| {
            let Some(limit) = world.get_resource::<HoldAt>() else { return };
            let current = world.get_resource::<ConfirmedFrameBoundary>()
                .map_or(world.resource::<SimTick>().0 as i32 + 1, |boundary| boundary.current);
            world.insert_resource(RoomConfirmations::new(current, vec![(room.ordinal(), limit.0)]));
        }).after(ConfirmedFrameBoundaryPublished).before(GameplaySimulationRoot));
        app.insert_resource(HoldAt(tick as i32));
        press(&mut app, 0, PanelPress::Pick(0));
        updates(&mut app, 4);
        let held = app.world().resource::<HeldBagOperations>();
        assert_eq!(held.len(), 1, "decisions {:?}, choice {:?}, tick {} after {tick}",
            held.decisions(), choice(&app, bodies[0]), app.world().resource::<SimTick>().0);
        retract_room(app.world_mut(), room, tick);
        assert!(app.world().resource::<HeldBagOperations>().is_empty());
        // The wallet can change after the proposal. A refusal keeps the stock.
        press(&mut app, 0, PanelPress::Pick(0));
        updates(&mut app, 4);
        app.world_mut().get_mut::<BodyWallet>(bodies[0]).unwrap().balance = 0;
        app.world_mut().remove_resource::<HoldAt>();
        app.world_mut().remove_resource::<RoomConfirmations>();
        updates(&mut app, 4);
        assert_eq!(choice(&app, bodies[0]), None);
        assert_eq!(has(app.world(), "bomb"), bombs);
        assert_eq!(row(&view_of(app.world(), bodies[0]).unwrap(), "bomb").left, Some(1));
        app.world_mut().get_mut::<BodyWallet>(bodies[0]).unwrap().balance = 10;
        let tick = app.world().resource::<SimTick>().0 as i32;
        app.insert_resource(HoldAt(tick));
    }
    for slot in 0..2 {
        press(&mut app, slot, PanelPress::Pick(0));
    }
    updates(&mut app, 4);
    if independent {
        assert_eq!(app.world().resource::<HeldBagOperations>().len(), 2);
        assert!(bodies.iter().all(|body| choice(&app, *body).is_none()));
        app.world_mut().remove_resource::<HoldAt>();
        app.world_mut().remove_resource::<RoomConfirmations>();
        updates(&mut app, 4);
    }
    assert_eq!(choice(&app, bodies[0]).as_deref(), Some("bomb"));
    assert_eq!(choice(&app, bodies[1]), None);
    assert_eq!((purse(app.world(), bodies[0]), purse(app.world(), bodies[1])), (4, 10), "one of them pays");
    assert_eq!(has(app.world(), "bomb"), bombs + 1);
    let second = view_of(app.world(), bodies[1]).unwrap();
    assert_eq!((row(&second, "bomb").left, &row(&second, "bomb").state), (Some(0), &PanelRowState::Off("Sold out".into())));

    // A row that closes runs its command. A hit ends the other panel.
    press(&mut app, 0, PanelPress::Pick(1));
    app.world_mut().get_mut::<BodyCombat>(bodies[1]).unwrap().recoil_lock_timer = 0.3;
    updates(&mut app, 4);
    assert!(app.world().resource::<AmbitionGameSave>().data().flag("said_goodbye"));
    for body in bodies {
        assert!(app.world().get::<OpenPanel>(body).is_none() && app.world().get::<AtActivity>(body).is_none());
    }
}

/// Each tick is simulated again some ticks later, and compared: a purchase
/// moves the coins, the item and the stock one time.
#[test]
fn a_purchase_rewinds_with_its_coins_and_its_stock() {
    let options = fixed_60hz_room_options("central_hub_complex").with_sync_test_rollback_settings(4, 10);
    let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
    sim.step_n(base(), 30);
    let body = the_player(sim.world_mut());
    with_panels(sim.world_mut(), r#"{ "few": ( title: "Three bombs", rows: [
        ( key: "bomb", text: "Bomb", stock: 3, trade: ( pay_coins: 6, grants: { "bomb": 1 } ) ),
    ] ) }"#);
    sim.world_mut().get_mut::<BodyWallet>(body).unwrap().balance = 100;
    let bombs = has(sim.world(), "bomb");
    open_panel(sim.world_mut(), body, "few").unwrap();
    sim.rebase_rollback_history().unwrap();
    for _ in 0..5 {
        sim.step(AgentAction { activity: PanelPress::Accept.press(), ..base() });
        sim.step_n(base(), 6);
    }
    let world = sim.world();
    assert_eq!((purse(world, body), has(world, "bomb")), (82, bombs + 3), "three were there");
    assert_eq!(row(&view_of(world, body).unwrap(), "bomb").left, Some(0));
    sim.step(AgentAction { activity: PanelPress::Leave.press(), ..base() });
    sim.step_n(base(), 12);
    assert_eq!(ended(sim.world(), "few"), ["bomb"]);
}

const COUNTER: &str = r#"
fn declare() { #{ provider: "panel_probe", key: "counter",
    schemas: [#{ key: "seen", fields: [#{ tag: 1, name: "opened", kind: "u32" }] },
              #{ key: "heard", fields: [#{ tag: 1, name: "red", kind: "u32" }, #{ tag: 2, name: "left", kind: "u32" }] }],
    entries: [
        #{ key: "open", phase: "actor_think", trigger: #{ port: "story_tick", selector: "switch_lab" },
           writes: ["seen"], requests: ["open_panel"] },
        #{ key: "chosen", phase: "actor_think", trigger: #{ port: "panel_chosen", selector: "colours" },
           writes: ["heard"], requests: ["open_panel"] },
    ] } }
fn rows(red) { [#{ key: "red", text: "Red, " + red }, #{ key: "blue", text: "Blue", off: "There is no blue" }] }
fn open() {
    this.state.seen.opened += 1;
    if this.state.seen.opened != 20 { return; }
    for body in this.trigger.bodies {
        if body.driven { this.requests.push(request("open_panel", #{ body: body.id, panel: "colours", title: "Colours", rows: rows(0) })); }
    }
}
fn chosen() {
    if this.trigger.key == "left" { this.state.heard.left += 1; return; }
    this.state.heard.red += 1;
    this.requests.push(request("open_panel", #{ panel: "colours", title: "Colours", rows: rows(this.state.heard.red) }));
}
"#;

/// A script gives the rows of a panel, hears what the player takes, and
/// changes the rows. Each tick is simulated again and agrees.
#[test]
fn a_script_gives_the_rows_and_hears_the_choice() {
    use ambition_platformer2d::extension::sdk::{FieldRef, SchemaKey, Value};
    use ambition_platformer2d::extension::{BodyRecords, ExtensionFaults};
    let file = std::env::temp_dir().join(format!("ambition_script_panel_{}.rhai", std::process::id()));
    std::fs::write(&file, COUNTER).unwrap();
    let options = fixed_60hz_room_options("switch_lab").with_extension_module_files(vec![file]).with_sync_test_rollback_settings(4, 12);
    let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
    sim.step_n(base(), 40);
    let body = the_player(sim.world_mut());
    let view = view_of(sim.world(), body).expect("the script opened its panel");
    assert_eq!((view.title.as_str(), view.rows[0].text.as_str()), ("Colours", "Red, 0"));
    assert_eq!(view.rows[1].state, PanelRowState::Off("There is no blue".into()));
    for press in [PanelPress::Accept, PanelPress::Pick(0), PanelPress::Pick(1)] {
        sim.step(AgentAction { activity: press.press(), ..base() });
        sim.step_n(base(), 4);
    }
    assert_eq!(view_of(sim.world(), body).unwrap().rows[0].text, "Red, 2", "a row that is off is not taken");
    sim.step(AgentAction { activity: PanelPress::Leave.press(), ..base() });
    sim.step_n(base(), 20);
    sim.rollback_health().unwrap();
    let world = sim.world();
    assert_eq!(world.resource::<ExtensionFaults>().total, 0, "{:?}", world.resource::<ExtensionFaults>().recent);
    assert!(world.get::<OpenPanel>(body).is_none());
    let heard = world.get::<BodyRecords>(body).unwrap().get(&SchemaKey::new("panel_probe", "heard", 1)).unwrap();
    assert_eq!((heard.get(FieldRef(0)).unwrap(), heard.get(FieldRef(1)).unwrap()), (&Value::U32(2), &Value::U32(1)));
    assert_eq!(ended(world, "colours"), ["red"]);
}
