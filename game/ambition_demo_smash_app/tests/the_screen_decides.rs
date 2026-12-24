//! The select screen has to be drivable by a controller, not only by a test.
//!
//! Unit tests that drive `SmashSelect` directly cannot show that anything in
//! the app writes to it. These tests press through the screen.
//!
//! The rectangles come from `select_screen::layout`, a pure function of the
//! viewport, so a headless app clicks exactly where a windowed one draws.

use ambition_demo_smash::select::{
    SlotOccupant, SlotPick, SmashRoster, SmashSelect, MAX_SELECT_SOURCES, MAX_SMASH_SEATS,
};
use ambition_demo_smash::select_screen::cursor::{HitRect, SelectCursors};
use ambition_demo_smash::select_screen::layout::SelectLayout;
use ambition_demo_smash::select_screen::{CardName, CursorNode, RoleButtonLabel, SlotToken};
use ambition_demo_smash_app::build_demo_app;
use ambition_platformer2d::input::{MenuControlFrame, SeatMenuFrames};
use bevy::prelude::*;

/// Plug in `count` controllers. The screen offers one seat per pad, so a
/// test must say how many people are in the room.
fn plug_in(app: &mut App, count: usize) {
    // Spawn pads; do not insert the order. With the `input` feature,
    // `track_local_device_order` rebuilds `LocalDeviceOrder` from live
    // `Gamepad` entities every frame, so a hand-inserted order is replaced.
    let pads: Vec<Entity> = (0..count)
        .map(|_| {
            app.world_mut()
                .spawn(bevy::input::gamepad::Gamepad::default())
                .id()
        })
        .collect();
    app.update();
    // Without the `input` feature, nothing derives the order. Seed it only
    // in that case, so the test does not fight the tracker when it runs.
    let derived = app
        .world()
        .get_resource::<ambition_platformer2d::input::LocalDeviceOrder>()
        .map(|order| order.connected().len())
        .unwrap_or(0);
    if derived < count {
        app.world_mut()
            .insert_resource(ambition_platformer2d::input::LocalDeviceOrder::from_devices(pads));
    }
}

/// What this test is holding down, per seat, until it releases.
#[derive(Resource, Default, Clone)]
struct Held(Vec<(u8, MenuControlFrame)>);

/// Put the press into the port after the host has rebuilt it. Under
/// `--features input`, `populate_seat_menu_frames` clears and refills
/// `SeatMenuFrames` every frame. So the injection is a system, ordered where
/// a real device's press lands: after the producer, before the screen reads.
fn install_press_port(app: &mut App) {
    app.init_resource::<Held>();
    app.add_systems(
        Update,
        (|held: Res<Held>, mut frames: ResMut<SeatMenuFrames>| {
            for (seat, frame) in &held.0 {
                frames.set(*seat, *frame);
            }
        })
        .in_set(ambition_platformer2d::input::InputSet::Consume)
        .before(ambition_demo_smash::SmashSelectSet),
    );
}

fn press(app: &mut App, seat: u8, frame: MenuControlFrame) {
    app.world_mut().resource_mut::<Held>().0 = vec![(seat, frame)];
    app.update();
    // Release, so a held button is not a new press next frame: the screen
    // reads edges.
    app.world_mut().resource_mut::<Held>().0.clear();
    app.world_mut().resource_mut::<SeatMenuFrames>().clear();
    app.update();
}

fn confirm() -> MenuControlFrame {
    MenuControlFrame {
        select: true,
        ..Default::default()
    }
}

fn back() -> MenuControlFrame {
    MenuControlFrame {
        back: true,
        ..Default::default()
    }
}

fn arrow(direction: &str) -> MenuControlFrame {
    let mut frame = MenuControlFrame::default();
    match direction {
        "left" => frame.left = true,
        "right" => frame.right = true,
        "up" => frame.up = true,
        _ => frame.down = true,
    }
    frame
}

/// A portrait index this composition actually has.
///
/// The standalone demo's grid is short: `SMASH_ROSTER` is filtered to what
/// the catalog carries, and this app composes none of Ambition's cast. So
/// tests pick "the nth fighter, or the last one". Two slots on one fighter
/// is a mirror match, which the screen allows.
fn nth_of(fighters: &SmashRoster, index: usize) -> usize {
    index.min(fighters.len().saturating_sub(1))
}

fn nth(app: &App, index: usize) -> usize {
    let count = app.world().resource::<SmashRoster>().len();
    assert!(count > 0, "an empty grid is a screen that cannot be worked");
    index.min(count - 1)
}

/// The screen's own geometry, which it both draws and hit-tests. Built from
/// the app's own roster: a layout built from the wrong count would put the
/// cursor between two cells.
fn layout(app: &App) -> SelectLayout {
    SelectLayout::for_viewport(None, app.world().resource::<SmashRoster>().cell_count())
}

/// Where a participating slot's token is placed on the current page.
fn placed_token(app: &App, slot: usize) -> HitRect {
    let geometry = layout(app);
    ambition_demo_smash::select_screen::token_rect(
        &geometry,
        app.world().resource::<SmashSelect>(),
        app.world().resource::<SmashRoster>(),
        slot,
    )
    .unwrap_or_else(|| panic!("slot {slot} has no placed token on this page"))
}

/// Put one seat's cursor somewhere, as a mouse does.
/// `the_arrows_alone_can_work_the_whole_screen` covers the pad path.
fn point_at(app: &mut App, seat: u8, rect: HitRect) {
    app.world_mut()
        .resource_mut::<SelectCursors>()
        .seat_mut(seat as usize)
        .expect("seat is bounded by the caller's seat count")
        .move_to(rect.center());
}

/// Point at something and press confirm from `seat`.
fn click(app: &mut App, seat: u8, rect: HitRect) {
    point_at(app, seat, rect);
    press(app, seat, confirm());
}

fn slot(app: &App, index: usize) -> ambition_demo_smash::select::SlotCard {
    app.world().resource::<SmashSelect>().slot(index)
}

/// Every string the cards are currently showing, in slot order.
fn card_text(app: &mut App) -> Vec<(String, String)> {
    let mut roles: Vec<(usize, String)> = app
        .world_mut()
        .query::<(&RoleButtonLabel, &Text)>()
        .iter(app.world())
        .map(|(label, text)| (label.0, text.0.clone()))
        .collect();
    roles.sort_by_key(|(slot, _)| *slot);
    let mut names: Vec<(usize, String)> = app
        .world_mut()
        .query::<(&CardName, &Text)>()
        .iter(app.world())
        .map(|(name, text)| (name.0, text.0.clone()))
        .collect();
    names.sort_by_key(|(slot, _)| *slot);
    roles
        .into_iter()
        .zip(names)
        .map(|((_, role), (_, name))| (role, name))
        .collect()
}

/// A pad that is plugged in gets a cursor before it gets a seat, so player
/// two can press their own card's role button to join.
///
/// The other half: a seat with no device and nobody in it draws nothing.
#[test]
fn a_plugged_in_pad_has_a_cursor_before_anybody_admits_it() {
    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 2);
    app.update();
    app.update();

    // Premise: plugging a pad in does not seat it. Otherwise this test could
    // not tell the two rules apart.
    assert_eq!(
        slot(&app, 1).occupant,
        SlotOccupant::Absent,
        "seat 1 joined by itself, so this test cannot tell the two rules apart"
    );

    let shown: Vec<(usize, bool)> = {
        let world = app.world_mut();
        let mut q = world.query::<(&CursorNode, &Visibility)>();
        let mut rows: Vec<(usize, bool)> = q
            .iter(world)
            .map(|(node, visibility)| (node.0, *visibility != Visibility::Hidden))
            .collect();
        rows.sort_by_key(|(seat, _)| *seat);
        rows
    };
    assert_eq!(
        shown.len(),
        MAX_SELECT_SOURCES,
        "the screen did not make one cursor per input source: {shown:?}"
    );
    assert!(
        shown[1].1,
        "seat 1 has a pad and no cursor, so its player cannot press their own \
         role button to join: {shown:?}"
    );
    assert!(
        !shown[3].1,
        "seat 3 has no device and nobody in it, and still drew a hand: {shown:?}"
    );
}

/// Two people take controllers, drag a fighter each, and click START: the
/// whole loop, through the only surface a player has.
#[test]
fn two_players_take_controllers_pick_fighters_and_the_battle_starts() {
    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 2);
    app.update();
    let layout = layout(&app);

    click(&mut app, 0, layout.role_button(0));
    click(&mut app, 1, layout.role_button(1));
    assert_eq!(
        slot(&app, 0).occupant,
        SlotOccupant::Controller { device: 0 },
        "a click on the first card's button did not seat anybody"
    );
    assert_eq!(
        slot(&app, 1).occupant,
        SlotOccupant::Controller { device: 1 },
        "the second card took the first card's controller"
    );

    // Pick up each player's placed token, then place it on a portrait.
    let token = placed_token(&app, 0);
    click(&mut app, 0, token);
    let cell = layout.portrait(nth(&app, 0)).expect("an authored portrait");
    click(&mut app, 0, cell);
    let token = placed_token(&app, 1);
    click(&mut app, 1, token);
    let cell = layout.portrait(nth(&app, 1)).expect("an authored portrait");
    click(&mut app, 1, cell);
    assert_eq!(slot(&app, 0).pick, Some(SlotPick::Fighter(nth(&app, 0))));
    assert_eq!(slot(&app, 1).pick, Some(SlotPick::Fighter(nth(&app, 1))));

    // It must not start yet: a screen that launches the instant the last
    // token lands cannot be read.
    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
            .is_none(),
        "the match started before anybody asked it to"
    );

    click(&mut app, 0, layout.start_button());
    let roster = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("clicking START publishes the roster the screen decided")
        .clone();
    assert_eq!(roster.participants.len(), 2);
    let fighters = app.world().resource::<SmashRoster>().clone();
    assert_eq!(
        roster.participants[0].character,
        fighters
            .get(nth_of(&fighters, 0))
            .expect("a fighter")
            .into()
    );
    assert_eq!(
        roster.participants[1].character,
        fighters
            .get(nth_of(&fighters, 1))
            .expect("a fighter")
            .into()
    );
}

/// A player who never touched the grid still starts the match, on random.
#[test]
fn a_player_who_never_touched_the_grid_starts_on_random() {
    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 2);
    app.update();
    let layout = layout(&app);

    click(&mut app, 0, layout.role_button(0));
    click(&mut app, 1, layout.role_button(1));
    // Only slot 0 chooses. Slot 1 is left exactly as joining made it.
    let token = placed_token(&app, 0);
    click(&mut app, 0, token);
    let cell = layout.portrait(nth(&app, 1)).expect("an authored portrait");
    click(&mut app, 0, cell);
    assert_eq!(
        slot(&app, 1).pick,
        Some(SlotPick::Random),
        "the untouched slot is not on random, so this test is not about random"
    );

    click(&mut app, 0, layout.start_button());
    for _ in 0..8 {
        app.update();
    }
    let fighters = app.world().resource::<SmashRoster>().clone();
    let roster = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("a decided screen with a random seat did not start a match")
        .clone();
    assert_eq!(roster.participants.len(), 2);
    assert_eq!(
        roster.participants[0].character,
        fighters.get(nth(&app, 1)).expect("a fighter").into(),
        "the slot that CHOSE did not get what it chose"
    );
    assert!(
        fighters
            .0
            .iter()
            .any(|id| id.as_str() == roster.participants[1].character.as_str()),
        "the random seat drew `{}`, which is not on the grid",
        roster.participants[1].character
    );
}

/// A token has only two presentation states: placed on its selection or carried.
/// Clicking empty space while carrying does not create an arbitrary resting
/// coordinate, and B while carrying is a no-op.
#[test]
fn a_carried_token_stays_in_hand_until_it_reaches_a_selection() {
    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 1);
    app.update();
    let layout = layout(&app);

    click(&mut app, 0, layout.role_button(0));
    let cell = layout.portrait(nth(&app, 1)).expect("an authored portrait");
    click(&mut app, 0, cell);
    assert_eq!(slot(&app, 0).pick, Some(SlotPick::Fighter(nth(&app, 1))));

    let token = placed_token(&app, 0);
    click(&mut app, 0, token);
    click(&mut app, 0, layout.title());
    assert_eq!(
        slot(&app, 0).pick,
        Some(SlotPick::Fighter(nth(&app, 1))),
        "empty-space interaction changed the token owner's selection"
    );
    assert_eq!(
        app.world()
            .resource::<SelectCursors>()
            .seat(0)
            .expect("seat 0")
            .carrying,
        Some(0),
        "empty-space interaction invented a resting token state"
    );

    press(&mut app, 0, back());
    assert_eq!(
        app.world()
            .resource::<SelectCursors>()
            .seat(0)
            .expect("seat 0")
            .carrying,
        Some(0),
        "B dropped a token that was already in hand"
    );
}

/// The cards say what each slot decided. This reads the same text the
/// player reads, not only that the cards exist.
#[test]
fn the_cards_say_what_each_slot_has_decided() {
    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 2);
    app.update();
    let layout = layout(&app);

    let fresh = card_text(&mut app);
    assert_eq!(fresh.len(), MAX_SMASH_SEATS, "four cards, one per slot");
    for (role, name) in &fresh {
        assert_eq!(role, "NOT PLAYING");
        assert!(
            name.contains("no fighter"),
            "an empty card claimed a fighter"
        );
    }

    click(&mut app, 0, layout.role_button(0));
    let token = placed_token(&app, 0);
    click(&mut app, 0, token);
    let cell = layout.portrait(nth(&app, 0)).expect("an authored portrait");
    click(&mut app, 0, cell);
    click(&mut app, 1, layout.role_button(1));
    click(&mut app, 1, layout.role_button(1)); // → CPU

    let decided = card_text(&mut app);
    // The source name, not the slot number. `plug_in(2)` gives pads and a
    // keyboard, and the keyboard is source zero under the couch policy.
    assert_eq!(decided[0].0, "KEYBOARD");
    assert_eq!(
        decided[0].1, "George Booul",
        "the card shows `{}` rather than the fighter's display name — the \
         catalog lookup the portraits also depend on did not resolve",
        decided[0].1
    );
    assert_eq!(decided[1].0, "CPU");
    assert_eq!(decided[3].0, "NOT PLAYING");
}

/// A participating slot's token is on screen: it is the only thing tying a
/// card to the grid.
#[test]
fn a_participating_slot_puts_a_visible_token_on_the_grid() {
    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 1);
    app.update();
    let layout = layout(&app);

    let visible = |app: &mut App| -> Vec<(usize, bool)> {
        let mut rows: Vec<(usize, bool)> = app
            .world_mut()
            .query::<(&SlotToken, &Visibility)>()
            .iter(app.world())
            .map(|(token, visibility)| (token.0, *visibility != Visibility::Hidden))
            .collect();
        rows.sort_by_key(|(slot, _)| *slot);
        rows
    };
    assert!(
        visible(&mut app).iter().all(|(_, shown)| !shown),
        "a screen nobody has joined is already showing tokens"
    );

    click(&mut app, 0, layout.role_button(0));
    app.update();
    let rows = visible(&mut app);
    assert!(rows[0].1, "the slot that joined has no token to drag");
    assert!(
        rows[1..].iter().all(|(_, shown)| !shown),
        "slots nobody is at grew tokens"
    );
}

/// The stage button is reachable and changes the match. A button that
/// cycles a resource nothing reads still changes its label, so this also
/// asserts that the prepared world followed.
#[test]
fn the_stage_button_cycles_the_stage_the_match_will_prepare() {
    use ambition_demo_smash::{SmashStageChoice, SmashStageOffer};

    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 0);
    app.update();
    let layout = layout(&app);

    assert_eq!(
        *app.world().resource::<SmashStageOffer>(),
        SmashStageOffer::Stage(SmashStageChoice::of(&ambition_demo_smash::smash_pack::PACK.prepared(), ambition_demo_smash::SMASH_STAGE_ROOM_ID)),
        "the default is the stage every recorded measurement was taken on"
    );

    click(&mut app, 0, layout.stage_button());
    assert_eq!(
        *app.world().resource::<SmashStageOffer>(),
        SmashStageOffer::Stage(SmashStageChoice::of(&ambition_demo_smash::smash_pack::PACK.prepared(), ambition_demo_smash::SMASH_PLATFORM_STAGE_ROOM_ID)),
        "pressing the stage button did not change the stage"
    );

    // The label the player reads followed the value.
    assert!(
        stage_label_text(&mut app).contains("Platforms"),
        "the button still reads {:?} after the stage changed — a control that \
         lies about what it sets",
        stage_label_text(&mut app)
    );

    // It cycles through a full lap, so a stage unreachable from the button
    // fails here.
    for stage in SmashStageChoice::all(&ambition_demo_smash::smash_pack::PACK.prepared()).into_iter().skip(2) {
        click(&mut app, 0, layout.stage_button());
        assert_eq!(
            *app.world().resource::<SmashStageOffer>(),
            SmashStageOffer::Stage(stage),
            "an offered stage is not reachable from the button"
        );
    }
    click(&mut app, 0, layout.stage_button());
    assert_eq!(*app.world().resource::<SmashStageOffer>(), SmashStageOffer::Random, "Random follows the last stage");
    assert!(stage_label_text(&mut app).contains("RANDOM"), "the button reads {:?}", stage_label_text(&mut app));
    click(&mut app, 0, layout.stage_button());
    assert_eq!(
        *app.world().resource::<SmashStageOffer>(),
        SmashStageOffer::Stage(SmashStageChoice::of(&ambition_demo_smash::smash_pack::PACK.prepared(), ambition_demo_smash::SMASH_STAGE_ROOM_ID)),
        "the stage cycle does not return to its start"
    );
}

/// START under a Random stage prepares one of the offered stages, the one the
/// match's agreed seed draws, so two peers that agree on the lobby agree on it.
#[test]
fn a_random_stage_resolves_from_the_agreed_seed_at_start() {
    use ambition_demo_smash::{SmashStageChoice, SmashStageOffer};

    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 2);
    app.update();
    let layout = layout(&app);
    let stages = SmashStageChoice::all(&ambition_demo_smash::smash_pack::PACK.prepared()).len();
    for _ in 0..stages {
        click(&mut app, 0, layout.stage_button());
    }
    assert_eq!(*app.world().resource::<SmashStageOffer>(), SmashStageOffer::Random);

    click(&mut app, 0, layout.role_button(0));
    click(&mut app, 1, layout.role_button(1));
    let token = placed_token(&app, 0);
    click(&mut app, 0, token);
    let cell = layout.portrait(nth(&app, 0)).expect("an authored portrait");
    click(&mut app, 0, cell);
    let token = placed_token(&app, 1);
    click(&mut app, 1, token);
    let cell = layout.portrait(nth(&app, 1)).expect("an authored portrait");
    click(&mut app, 1, cell);
    let seed = ambition_demo_smash::agreed_match_seed(app.world().resource::<ambition_demo_smash::select::SmashSelect>());
    click(&mut app, 0, layout.start_button());

    assert!(
        app.world().get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>().is_some(),
        "premise: START published a match"
    );
    assert_eq!(
        *app.world().resource::<SmashStageChoice>(),
        SmashStageOffer::Random.resolve(&ambition_demo_smash::smash_pack::PACK.prepared(), seed),
        "the match does not play the stage its seed draws"
    );
    assert_eq!(*app.world().resource::<SmashStageOffer>(), SmashStageOffer::Random, "START rewrote the button");
}

/// The stage button's fill and each token's rim are `select_look`'s
/// (`smash_rules.ron`).
#[test]
fn the_buttons_and_tokens_wear_the_files_colours() {
    let mut app = build_demo_app();
    plug_in(&mut app, 0);
    app.update();
    let look = ambition_demo_smash::select_screen::select_look(&ambition_demo_smash::smash_pack::PACK.prepared());
    let [r, g, b] = look.button;
    let fills: Vec<Color> = app
        .world_mut()
        .query::<(&Name, &BackgroundColor)>()
        .iter(app.world())
        .filter(|(name, _)| name.as_str() == "stage button")
        .map(|(_, fill)| fill.0)
        .collect();
    assert_eq!(fills, vec![Color::srgb(r, g, b)], "the stage button's fill");
    let [r, g, b, a] = look.token_rim;
    let rims: Vec<BorderColor> = app
        .world_mut()
        .query_filtered::<&BorderColor, With<SlotToken>>()
        .iter(app.world())
        .copied()
        .collect();
    assert!(!rims.is_empty(), "premise: the tokens are spawned");
    assert!(rims.iter().all(|rim| *rim == BorderColor::all(Color::srgba(r, g, b, a))), "each token's rim: {rims:?}");
}

/// What the stage button is currently showing.
fn stage_label_text(app: &mut App) -> String {
    use ambition_demo_smash::select_screen::StageButtonLabel;
    app.world_mut()
        .query_filtered::<&Text, With<StageButtonLabel>>()
        .iter(app.world())
        .next()
        .map(|text| text.0.clone())
        .unwrap_or_default()
}

/// One person, one keyboard, a fight.
///
/// With one seat per pad, a floor of one, every decided seat human, and two
/// needed for a match, a lone keyboard player could not start anything. The
/// player adds a CPU.
#[test]
fn a_player_alone_can_add_a_cpu_and_start_the_match() {
    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 0);
    app.update();
    let layout = layout(&app);

    click(&mut app, 0, layout.role_button(0));
    assert_eq!(
        slot(&app, 0).occupant,
        SlotOccupant::Controller { device: 0 },
        "the only source in the room did not reach the first card"
    );
    // The second card has no source left, so its button skips the controller
    // option: one press, not two.
    click(&mut app, 0, layout.role_button(1));
    assert_eq!(
        slot(&app, 1).occupant,
        SlotOccupant::Cpu,
        "a lone player's second card offered a controller nobody is holding"
    );

    for (slot_index, character) in [(0usize, 0usize), (1, 1)] {
        let token = placed_token(&app, slot_index);
        click(&mut app, 0, token);
        let cell = layout
            .portrait(nth(&app, character))
            .expect("an authored portrait");
        click(&mut app, 0, cell);
    }
    click(&mut app, 0, layout.start_button());

    let roster = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("one player and one CPU is a match")
        .clone();
    assert_eq!(roster.participants.len(), 2);
    assert!(
        roster.participants[1].controller.brain_profile().is_some(),
        "the second seat is a CPU on the screen and a human in the roster"
    );
}

/// The arrows alone can work the whole screen.
///
/// Every stop is on something clickable, so a pad reaches the cards, the
/// grid, the tokens, and START without a pointer. If snapping loses a
/// direction, part of the screen becomes unreachable.
#[test]
fn the_arrows_alone_can_work_the_whole_screen() {
    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 1);
    app.update();

    // Down from the grid must reach the cards, then their buttons. The walk
    // stops on the first button it reaches: below it is the card's portrait,
    // which cycles the fighter's skins.
    let position = |app: &App| {
        app.world()
            .resource::<SelectCursors>()
            .seat(0)
            .expect("seat 0")
            .position
    };
    let layout = layout(&app);
    let on_a_button = |at: Vec2| (0..MAX_SMASH_SEATS).any(|slot| layout.role_button(slot).contains(at));
    for _ in 0..12 {
        if on_a_button(position(&app)) {
            break;
        }
        press(&mut app, 0, arrow("down"));
    }
    assert!(
        on_a_button(position(&app)),
        "pressing down twelve times never reached a card's button — it stopped \
         at {:?}",
        position(&app)
    );
    // And one more step down reaches the card's portrait, where a pad picks
    // a skin; then back up to the button.
    press(&mut app, 0, arrow("down"));
    assert!(
        (0..MAX_SMASH_SEATS).any(|slot| layout.card_portrait(slot).contains(position(&app))),
        "down from a card's button did not reach its portrait: {:?}",
        position(&app)
    );
    press(&mut app, 0, arrow("up"));
    assert!(on_a_button(position(&app)), "up from the portrait did not come back to the button");

    // And it can act there.
    press(&mut app, 0, confirm());
    assert!(
        (0..MAX_SMASH_SEATS).any(|slot| slot_participates(&app, slot)),
        "confirm on a card's button did nothing"
    );

    // Back up into the grid.
    for _ in 0..12 {
        press(&mut app, 0, arrow("up"));
    }
    let position = app
        .world()
        .resource::<SelectCursors>()
        .seat(0)
        .expect("seat 0")
        .position;
    assert!(
        (0..app.world().resource::<SmashRoster>().cell_count()).any(|index| layout
            .portrait(index)
            .is_some_and(|cell| cell.contains(position))),
        "pressing up twelve times never got back to the portrait grid — it \
         stopped at {position:?}"
    );
}

fn slot_participates(app: &App, index: usize) -> bool {
    app.world()
        .resource::<SmashSelect>()
        .slot(index)
        .occupant
        .participates()
}

/// The select screen's own score plays in the STANDALONE demo too.
///
/// Companion to
/// `shell_host_rendered::a_providers_own_frontend_route_plays_the_score_written_for_it`.
///
/// The subject is the selected authority, not the declaration: reading a
/// profile back from the registry it was written into would pass under
/// either design.
#[test]
fn the_select_screen_plays_its_own_score_in_the_standalone_demo() {
    use ambition_platformer2d::audio::selection::ActiveAudioSelection;

    let mut app = build_demo_app();
    for _ in 0..6 {
        app.update();
    }

    assert_eq!(
        app.world()
            .resource::<ambition_platformer2d::game_shell::ShellRouter>()
            .active
            .as_ref()
            .map(|active| active.route_id.as_str().to_owned()),
        Some(ambition_demo_smash::SMASH_SELECT_ROUTE.to_owned()),
        "the standalone demo boots onto the select screen",
    );
    assert_eq!(
        app.world()
            .resource::<ActiveAudioSelection>()
            .preferred_track(),
        Some(ambition_demo_smash::SMASH_SELECT_TRACK),
        "the standalone demo's select screen still selects its own score",
    );
    // This does not prove the route declaration answered: here the route and
    // the composition default name the same track. The precedence is pinned
    // by `composition::a_route_that_declares_its_own_sound_is_not_overruled_by_the_default`,
    // and the Ambition host asserts a route whose default differs.
}

/// The stocks button is reachable and the match uses what it says.
///
/// A button that cycles a resource nothing reads still changes its label.
/// So this presses the real button, starts the real match, and reads the
/// count from the roster the screen published. That works because
/// `apply_smash_match_rules` takes the count as an argument.
#[test]
fn the_stocks_button_sets_the_count_the_published_match_is_played_at() {
    use ambition_demo_smash::SmashStockChoice;

    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 2);
    app.update();
    let layout = layout(&app);

    assert_eq!(
        *app.world().resource::<SmashStockChoice>(),
        SmashStockChoice::of(&ambition_demo_smash::smash_pack::PACK.prepared(), 3),
        "the default is the count every recorded ladder number was measured at"
    );

    // One stock, and the label the player reads follows the value.
    click(&mut app, 0, layout.stocks_button());
    assert_eq!(
        *app.world().resource::<SmashStockChoice>(),
        SmashStockChoice::of(&ambition_demo_smash::smash_pack::PACK.prepared(), 5),
        "pressing the stocks button did not change the count"
    );
    click(&mut app, 0, layout.stocks_button());
    assert_eq!(
        *app.world().resource::<SmashStockChoice>(),
        SmashStockChoice::of(&ambition_demo_smash::smash_pack::PACK.prepared(), 1),
        "the stocks button latched instead of cycling"
    );
    assert!(
        stocks_label_text(&mut app).contains('1'),
        "the button reads {:?} after the count changed — a control that lies \
         about what it sets",
        stocks_label_text(&mut app)
    );

    // Any seat can cycle it, as with the stage. Seat 1 moves it on, then back.
    click(&mut app, 1, layout.stocks_button());
    assert_eq!(
        *app.world().resource::<SmashStockChoice>(),
        SmashStockChoice::of(&ambition_demo_smash::smash_pack::PACK.prepared(), 3),
        "only seat zero could change the count — the player-one-centric shape"
    );
    click(&mut app, 1, layout.stocks_button());
    click(&mut app, 1, layout.stocks_button());
    assert_eq!(*app.world().resource::<SmashStockChoice>(), SmashStockChoice::of(&ambition_demo_smash::smash_pack::PACK.prepared(), 1));

    // Seat the two players and start.
    click(&mut app, 0, layout.role_button(0));
    click(&mut app, 1, layout.role_button(1));
    let token = placed_token(&app, 0);
    click(&mut app, 0, token);
    let cell = layout.portrait(nth(&app, 0)).expect("an authored portrait");
    click(&mut app, 0, cell);
    let token = placed_token(&app, 1);
    click(&mut app, 1, token);
    let cell = layout.portrait(nth(&app, 1)).expect("an authored portrait");
    click(&mut app, 1, cell);
    click(&mut app, 0, layout.start_button());

    let roster = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("clicking START publishes the roster the screen decided")
        .clone();
    assert_eq!(
        roster.rules.stocks,
        Some(1),
        "the lobby said one stock and the published match says {:?} — the \
         button is not wired to the match it claims to change",
        roster.rules.stocks
    );
}

/// The clock button is reachable and the match runs the clock it says.
///
/// As for stocks: the real button, the real START, and the clock read from the
/// roster the screen published.
#[test]
fn the_clock_button_sets_the_clock_the_published_match_runs() {
    use ambition_demo_smash::SmashClockChoice;

    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 2);
    app.update();
    let layout = layout(&app);

    assert_eq!(
        *app.world().resource::<SmashClockChoice>(),
        SmashClockChoice::of(&ambition_demo_smash::smash_pack::PACK.prepared(), 480),
        "the default is match_rules.ron's eight minutes"
    );
    // The cycle wraps from the last clock to the first.
    click(&mut app, 0, layout.clock_button());
    assert_eq!(*app.world().resource::<SmashClockChoice>(), SmashClockChoice::of(&ambition_demo_smash::smash_pack::PACK.prepared(), 180));
    assert!(
        clock_label_text(&mut app).contains("3:00"),
        "the button reads {:?} after the clock changed",
        clock_label_text(&mut app)
    );
    // Any seat can cycle it.
    click(&mut app, 1, layout.clock_button());
    assert_eq!(*app.world().resource::<SmashClockChoice>(), SmashClockChoice::of(&ambition_demo_smash::smash_pack::PACK.prepared(), 300));

    click(&mut app, 0, layout.role_button(0));
    click(&mut app, 1, layout.role_button(1));
    let token = placed_token(&app, 0);
    click(&mut app, 0, token);
    let cell = layout.portrait(nth(&app, 0)).expect("an authored portrait");
    click(&mut app, 0, cell);
    let token = placed_token(&app, 1);
    click(&mut app, 1, token);
    let cell = layout.portrait(nth(&app, 1)).expect("an authored portrait");
    click(&mut app, 1, cell);
    click(&mut app, 0, layout.start_button());

    let roster = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("clicking START publishes the roster the screen decided")
        .clone();
    assert_eq!(
        roster.rules.time_limit_ticks,
        300 * 60,
        "the lobby said five minutes and the published match runs {} ticks",
        roster.rules.time_limit_ticks
    );
}

/// A card's handicap button sets the percent its fighter starts on, and the
/// published roster carries it as starting damage on that slot's seat.
///
/// An empty card's button does nothing: there is nobody to handicap.
#[test]
fn each_card_s_handicap_button_sets_its_seat_s_starting_damage() {
    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 2);
    app.update();
    let layout = layout(&app);
    let handicap = |app: &App, slot: usize| app.world().resource::<SmashSelect>().slot(slot).handicap;

    click(&mut app, 0, layout.card_handicap(0));
    assert_eq!(handicap(&app, 0), 0, "an empty card took a handicap");

    click(&mut app, 0, layout.role_button(0));
    click(&mut app, 1, layout.role_button(1));
    click(&mut app, 0, layout.card_handicap(0));
    // Any seat may set any card's, as for roles; the walk wraps after 100.
    for _ in 0..2 {
        click(&mut app, 0, layout.card_handicap(1));
    }
    assert_eq!((handicap(&app, 0), handicap(&app, 1)), (50, 100));
    assert_eq!(handicap_label_text(&mut app, 1), "+100%");

    let token = placed_token(&app, 0);
    click(&mut app, 0, token);
    let cell = layout.portrait(nth(&app, 0)).expect("an authored portrait");
    click(&mut app, 0, cell);
    let token = placed_token(&app, 1);
    click(&mut app, 1, token);
    let cell = layout.portrait(nth(&app, 1)).expect("an authored portrait");
    click(&mut app, 1, cell);
    // A new pick keeps the player's handicap.
    assert_eq!((handicap(&app, 0), handicap(&app, 1)), (50, 100));
    click(&mut app, 0, layout.start_button());

    let roster = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("clicking START publishes the roster the screen decided")
        .clone();
    assert_eq!(roster.rules.health_pool, Some(100), "the percent pool this test's numbers assume");
    let starting: Vec<i32> = roster.participants.iter().map(|seat| seat.starting_damage).collect();
    assert_eq!(starting, vec![50, 100], "the lobby said +50% and +100%");
}

/// A card's team button puts its fighter on a side: the published seats carry
/// the teams, and a match with everybody on one team does not start.
#[test]
fn each_card_s_team_button_sets_its_seat_s_side() {
    let mut app = build_demo_app();
    install_press_port(&mut app);
    plug_in(&mut app, 0);
    app.update();
    let layout = layout(&app);
    let team = |slot: usize| layout.card_team(slot).expect("a desktop card shows its team button");

    for slot in 0..4 {
        click(&mut app, 0, layout.role_button(slot));
    }
    // Every card starts on Random, so the screen is decided; put all four on
    // the first team.
    for slot in 0..4 {
        click(&mut app, 0, team(slot));
    }
    click(&mut app, 0, layout.start_button());
    assert!(
        app.world().get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>().is_none(),
        "a match with one side started"
    );
    // The last two go on: one to the second team, one round to none.
    click(&mut app, 0, team(2));
    for _ in 0..2 {
        click(&mut app, 0, team(3));
    }
    click(&mut app, 0, layout.team_attack_button().expect("a desktop strip has the team attack button"));
    click(&mut app, 0, layout.start_button());
    let roster = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("clicking START publishes the roster the screen decided");
    let sides: Vec<_> = roster.participants.iter().map(|seat| seat.team.as_deref().unwrap_or("")).collect();
    assert_eq!(sides, ["Red Team", "Red Team", "Blue Team", "seat 4"]);
    assert_eq!(roster.rules.friendly_fire, Some(true), "the lobby switched team attack on");
    // And the stage's combat rules take it, over the ruleset's own `false`.
    let mut on_stage = None;
    for _ in 0..600 {
        app.update();
        let world = app.world_mut();
        on_stage = world
            .query::<&ambition_platformer2d::combat::rules::RoomCombatTuning>()
            .iter(world)
            .map(|room| room.0.friendly_fire)
            .next();
        if on_stage == Some(true) {
            break;
        }
    }
    assert_eq!(on_stage, Some(true), "the stage does not play with team attack");
}

/// The hazards button takes the saw out of the sawmill stage.
#[test]
fn the_hazards_button_decides_whether_the_stage_has_its_hazards() {
    use ambition_demo_smash::{SmashStageChoice, SmashStageOffer};
    let hazards_in_the_match = |clicks: usize| {
        let mut app = build_demo_app();
        install_press_port(&mut app);
        plug_in(&mut app, 0);
        app.update();
        let layout = layout(&app);
        for slot in 0..2 {
            click(&mut app, 0, layout.role_button(slot));
        }
        let saw = SmashStageChoice::of(&ambition_demo_smash::smash_pack::PACK.prepared(), "smash_saw_stage");
        app.world_mut().insert_resource(SmashStageOffer::Stage(saw));
        for _ in 0..clicks {
            click(&mut app, 0, layout.hazards_button().expect("a desktop strip has the hazards button"));
        }
        click(&mut app, 0, layout.start_button());
        for _ in 0..600 {
            app.update();
            let world = app.world_mut();
            if world.query::<&ambition_platformer2d::actor::MatchSeat>().iter(world).count() == 2 {
                return world.query::<&ambition_platformer2d::combat::hazard_runtime::HazardFeature>().iter(world).count();
            }
        }
        panic!("the match never seated its fighters");
    };
    assert_eq!(hazards_in_the_match(0), 1, "the stage has its saw");
    assert_eq!(hazards_in_the_match(1), 0, "the saw is off");
}

/// A CPU card's level button sets the policy level its seat plays at; a
/// person's card has no level.
#[test]
fn a_cpu_card_s_level_button_sets_the_level_its_seat_plays_at() {
    use ambition_platformer2d::actor::ControllerBinding;

    let mut app = build_demo_app();
    install_press_port(&mut app);
    // No pad: seat 0 (the keyboard, or the desktop cursor) is the only
    // source. Under a policy where the keyboard is a source of its own
    // (`JoinToClaim`), keyboard + one pad would be two people.
    plug_in(&mut app, 0);
    app.update();
    let layout = layout(&app);
    let level = |app: &App, slot: usize| app.world().resource::<SmashSelect>().slot(slot).cpu_level;

    // A person at card 0, CPUs at cards 1 and 2 (no second source to seat).
    click(&mut app, 0, layout.role_button(0));
    click(&mut app, 0, layout.role_button(1));
    click(&mut app, 0, layout.role_button(2));
    let occupants: Vec<_> = (0..3)
        .map(|slot| app.world().resource::<SmashSelect>().slot(slot).occupant)
        .collect();
    assert!(
        matches!(occupants[..], [SlotOccupant::Controller { .. }, SlotOccupant::Cpu, SlotOccupant::Cpu]),
        "{occupants:?}"
    );
    click(&mut app, 0, layout.card_cpu_level(0));
    assert_eq!(level(&app, 0), 0, "a person's card took a CPU level");
    assert_eq!((level(&app, 1), level(&app, 2)), (5, 5), "a CPU card starts on the stage's level");
    for _ in 0..4 {
        click(&mut app, 0, layout.card_cpu_level(2));
    }
    assert_eq!(level(&app, 2), 9);
    assert_eq!(cpu_level_label_text(&mut app, 2), "Lv 9");

    // Every seated card starts on Random, so the screen is ready.
    click(&mut app, 0, layout.start_button());
    let roster = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("clicking START publishes the roster the screen decided")
        .clone();
    let brains: Vec<Option<String>> = roster
        .participants
        .iter()
        .map(|seat| match &seat.controller {
            ControllerBinding::Cpu { brain_profile } => brain_profile.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(brains, vec![None, Some("duelist_l5".into()), Some("duelist_l9".into())]);
}

/// What one CPU card's level button is currently showing.
fn cpu_level_label_text(app: &mut App, slot: usize) -> String {
    use ambition_demo_smash::select_screen::CpuLevelButtonLabel;
    app.world_mut()
        .query::<(&CpuLevelButtonLabel, &Text)>()
        .iter(app.world())
        .find(|(label, _)| label.0 == slot)
        .map(|(_, text)| text.0.clone())
        .unwrap_or_default()
}

/// What one card's handicap button is currently showing.
fn handicap_label_text(app: &mut App, slot: usize) -> String {
    use ambition_demo_smash::select_screen::HandicapButtonLabel;
    app.world_mut()
        .query::<(&HandicapButtonLabel, &Text)>()
        .iter(app.world())
        .find(|(label, _)| label.0 == slot)
        .map(|(_, text)| text.0.clone())
        .unwrap_or_default()
}

/// What the clock button is currently showing.
fn clock_label_text(app: &mut App) -> String {
    use ambition_demo_smash::select_screen::ClockButtonLabel;
    app.world_mut()
        .query_filtered::<&Text, With<ClockButtonLabel>>()
        .iter(app.world())
        .next()
        .map(|text| text.0.clone())
        .unwrap_or_default()
}

/// What the stocks button is currently showing.
fn stocks_label_text(app: &mut App) -> String {
    use ambition_demo_smash::select_screen::StocksButtonLabel;
    app.world_mut()
        .query_filtered::<&Text, With<StocksButtonLabel>>()
        .iter(app.world())
        .next()
        .map(|text| text.0.clone())
        .unwrap_or_default()
}
