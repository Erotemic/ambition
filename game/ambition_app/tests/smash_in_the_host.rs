#![cfg(feature = "input")]
//! Smash, from the title screen — the whole way in and the whole way back.
//!
//! Listing it in the multi-game host is what makes the crossover claim its own source comment
//! makes — *"the crossover claim moves to where it belongs — Ambition HOSTING this experience
//! alongside its own"* — a thing that runs rather than a thing that is argued.
//!
//! Gated on the `input` feature: the presses here are REAL keys through the real
//! host input stack, which is where three of the four playtest defects lived.
//!
//! It also exercises the one shape no other provider has: a launcher row that
//! opens a QUESTION. Every other entry activates its gameplay route directly;
//! this one opens character select, which is a frontend route of the provider's
//! own, and the stage arrives only once the screen has decided.

use ambition_platformer2d::sim::ControlButton;
use bevy::asset::AssetPlugin;
use bevy::image::ImagePlugin;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::transform::TransformPlugin;
use bevy::MinimalPlugins;

use ambition_app::app::shell_host;
use ambition_demo_smash::select::{SlotOccupant, SmashSelect};
use ambition_demo_smash::select_screen::cursor::SelectCursors;
use ambition_demo_smash::select_screen::layout::SelectLayout;
use ambition_platformer2d::game_shell::{ShellCommand, ShellLauncherCommand, ShellRouter};
use leafwing_input_manager::prelude::Buttonlike;

/// The real shell-host composition PLUS the real host input stack, headless —
/// the same shape `participant_input.rs` uses.
///
/// the input stack is not optional here, it is the point. A test that
/// wrote `SeatMenuFrames` by hand would be testing a resource the host REBUILDS
/// from its participants every frame: the select screen's whole complaint list
/// ("Start does not add a CPU", "there is no start on a keyboard") lived in the
/// span between a key and that resource, which hand-set frames skip over.
fn shell_host_app() -> App {
    shell_host_app_booting_to(None)
}

/// [`shell_host_app`], booting to `route` when one is named: the road
/// `AMBITION_BOOT_ROUTE` takes. A `GoTo` written before the first update is
/// not that road: the shell's own `Initialize` follows it in the same frame
/// and replaces it with the launcher.
fn shell_host_app_booting_to(route: Option<&str>) -> App {
    shell_host_app_with(route, |_| {})
}

fn shell_host_app_with(route: Option<&str>, configure: impl FnOnce(&mut App)) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    // PINNED, because `app.update()` is otherwise a unit of WALL CLOCK.
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));
    app.add_plugins(AssetPlugin::default());
    app.add_plugins(ImagePlugin::default());
    app.add_plugins(TransformPlugin);
    app.add_plugins(StatesPlugin);
    app.init_state::<ambition_platformer2d::platformer::schedule::GameMode>();
    app.insert_resource(shell_host::AmbitionShellHosted);
    configure(&mut app);
    ambition_app::app::init_sandbox_resources(&mut app);
    ambition_app::app::add_simulation_plugins(&mut app);
    app.add_plugins(ambition_platformer2d::host::PlatformerHostPlugins);
    match route {
        Some(route) => shell_host::compose_ambition_shell_host_booting_to(&mut app, route),
        None => shell_host::compose_ambition_shell_host(&mut app),
    }
    app
}

fn settle(app: &mut App) {
    for _ in 0..6 {
        app.update();
    }
}

fn active_route(app: &App) -> Option<String> {
    app.world()
        .resource::<ShellRouter>()
        .active
        .as_ref()
        .map(|active| active.route_id.as_str().to_owned())
}

/// Move the launcher cursor onto the row labelled `label` and confirm it.
fn launch_row(app: &mut App, label: &str) {
    let index = app
        .world()
        .resource::<ambition_platformer2d::game_shell::ShellExperienceRegistry>()
        .launch_entries()
        .iter()
        .position(|entry| entry.label == label)
        .unwrap_or_else(|| panic!("no launcher row labelled {label:?}"));
    app.world_mut()
        .write_message(ShellLauncherCommand::Activate(index));
    settle(app);
}

/// Tap a key on the KEYBOARD and release it. The screen reads edges, so a held
/// key is not a second press.
fn tap(app: &mut App, key: KeyCode) {
    Buttonlike::press(&key, app.world_mut());
    app.update();
    Buttonlike::release(&key, app.world_mut());
    app.update();
}

/// Click whatever the cursor is over.
fn confirm(app: &mut App) {
    tap(app, KeyCode::Enter);
}

/// Put the cursor on something and click it.
///
/// The position is written the way a MOUSE writes it; the click is a real
/// keyboard Enter travelling the host's whole participant chain, which is what
/// this file exists to exercise. That every widget is also REACHABLE by arrows
/// alone is `the_screen_decides::the_arrows_alone_can_work_the_whole_screen`,
/// where a bare demo app makes it cheap to assert.
fn click(app: &mut App, rect: ambition_demo_smash::select_screen::cursor::HitRect) {
    // Same reason as `pad_click` below: four cursors, and `confirm` presses the
    // keyboard, whose seat is a composition fact rather than this helper's.
    {
        let mut cursors = app.world_mut().resource_mut::<SelectCursors>();
        for seat in 0..4 {
            cursors
                .seat_mut(seat)
                .expect("seat is bounded by the loop")
                .move_to(rect.center());
        }
    }
    confirm(app);
}

/// The screen's own geometry — the same rectangles it draws.
///
/// from the HOST's assembled roster. In this composition the grid is the
/// crossover cast (every character tagged `smash`, plus the demo's own four),
/// not the four a standalone demo offers — and a layout built from the wrong
/// count puts every click one cell off.
fn screen(app: &App) -> SelectLayout {
    SelectLayout::for_viewport(
        None,
        app.world()
            .resource::<ambition_demo_smash::select::SmashRoster>()
            // CELLS, not fighters: the grid's last square is RANDOM, and a
            // layout built from the fighter count puts every click one cell off
            // at the end of the last row.
            .cell_count(),
    )
}

/// Where an active slot's placed token is drawn. The token has no independent
/// home/rest coordinate: when it is not carried, its pick determines this rect.
fn placed_token(app: &App, slot: usize) -> ambition_demo_smash::select_screen::cursor::HitRect {
    let layout = screen(app);
    ambition_demo_smash::select_screen::token_rect(
        &layout,
        app.world().resource::<SmashSelect>(),
        app.world()
            .resource::<ambition_demo_smash::select::SmashRoster>(),
        slot,
    )
    .unwrap_or_else(|| panic!("slot {slot} has no placed token on the current page"))
}

/// One person at a keyboard, against one CPU, from the buttons.
///
/// Slot 1 takes the only source; slot 2 has none left, so its button skips
/// straight to CPU. Then a fighter each, then START.
fn decide_a_solo_match(app: &mut App) {
    let layout = screen(app);
    click(app, layout.role_button(0));
    click(app, layout.role_button(1));
    for (slot, character) in [(0usize, 0usize), (1, 1)] {
        let token = placed_token(app, slot);
        click(app, token);
        click(
            app,
            layout.portrait(character).expect("an authored portrait"),
        );
    }
    click(app, layout.start_button());
}

#[test]
fn the_title_screen_opens_character_select_and_the_screen_starts_the_match() {
    let mut app = shell_host_app();
    settle(&mut app);

    launch_row(&mut app, "Smash Siblings");
    assert_eq!(
        active_route(&app).as_deref(),
        Some(ambition_demo_smash::SMASH_SELECT_ROUTE),
        "the Smash row opens the select screen; landing on the stage would mean \
         the host chose the fighters"
    );
    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
            .is_none(),
        "nothing has been decided yet"
    );

    // One person, one keyboard: take a controller, add a CPU, pick two
    // fighters, start.
    let layout = screen(&app);
    click(&mut app, layout.role_button(0));
    click(&mut app, layout.role_button(1));
    assert_eq!(
        app.world().resource::<SmashSelect>().slot(1).occupant,
        SlotOccupant::Cpu,
        "a card no controller reaches has to be able to become a CPU"
    );
    for (slot, character) in [(0usize, 0usize), (1, 1)] {
        let token = placed_token(&app, slot);
        click(&mut app, token);
        click(
            &mut app,
            layout.portrait(character).expect("an authored portrait"),
        );
    }
    click(&mut app, layout.start_button());
    settle(&mut app);

    let roster = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("the screen decided a match and published it")
        .clone();
    assert_eq!(roster.participants.len(), 2);

    // The stage. Preparation and activation are the SAME lifecycle every other
    // provider rides — the select screen only asked for the route.
    ambition_app::app::readiness::step_until_ready(&mut app, ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)
        .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_demo_smash::SMASH_GAMEPLAY_ROUTE));
    assert_eq!(
        active_route(&app).as_deref(),
        Some(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE),
        "the decided match never reached the stage"
    );
    assert!(
        app.world()
            .resource::<ambition_platformer2d::game_shell::ActiveGameplaySession>()
            .0
            .is_some(),
        "the stage route activated no gameplay session"
    );

    // THE WAY OUT. Ambition's own rooms have the kaleidoscope pause menu, so
    // the host suppresses the universal one while they are live; a demo's mode
    // must NOT suppress it, or a player who entered from the title screen has no
    // Quit to Title and no way back to the launcher at all.
    assert!(
        !app.world()
            .resource::<ambition_platformer2d::game_shell::ShellPauseMenuSuppressed>()
            .0,
        "the universal pause menu is suppressed during a Smash match, so the row \
         that leaves it does not exist"
    );

    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    assert_eq!(
        active_route(&app).as_deref(),
        Some(shell_host::AMBITION_LAUNCHER_ROUTE),
        "quitting a hosted demo returns to the host's title screen"
    );
}

/// A rematch has to be possible.
///
/// The roster the select screen publishes is an ordinary resource that outlives
/// the session, and every seat stayed locked in — so coming back to the screen
/// found it already decided and already spent: nothing to press, nowhere to go.
/// Only a host that can return here makes that reachable, which is why it lands
/// with the launcher row.
#[test]
fn coming_back_to_the_select_screen_offers_a_fresh_match() {
    let mut app = shell_host_app();
    settle(&mut app);

    launch_row(&mut app, "Smash Siblings");
    decide_a_solo_match(&mut app);
    ambition_app::app::readiness::step_until_ready(&mut app, ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)
        .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_demo_smash::SMASH_GAMEPLAY_ROUTE));

    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");
    settle(&mut app);

    assert_eq!(
        active_route(&app).as_deref(),
        Some(ambition_demo_smash::SMASH_SELECT_ROUTE)
    );
    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
            .is_none(),
        "the previous match's roster is still standing, so the screen believes a \
         match is already under way and will never start another"
    );
    assert_eq!(
        app.world().resource::<SmashSelect>().slot(0).occupant,
        SlotOccupant::Absent,
        "every slot is still decided from last time, so nothing can be pressed"
    );
    assert!(
        !app.world()
            .resource::<ambition_demo_smash::select_screen::StartRequested>()
            .0,
        "the previous START is still asked for, so the screen leaves on the \
         frame it opens"
    );

    // And it really does start again.
    decide_a_solo_match(&mut app);
    settle(&mut app);
    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
            .is_some(),
        "a second match could not be decided"
    );
}

/// THE TWO-PARTICIPANT FLOW, to its end: select → lock in → match → PAUSE.
///
/// The select half is covered above. Two people could start a match together and then not pause
/// it.
///
/// The press has to enter where a real one enters.
#[test]
fn two_participants_start_a_match_and_can_still_pause_it() {
    use ambition_platformer2d::input::InputParticipant;

    let mut app = shell_host_app();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");

    // SPAWN A PAD, do not spawn the participant. The host derives its seats
    // from live `Gamepad` entities every frame and despawns any it did not
    // declare, so a hand-spawned `InputParticipant` is gone by the next update —
    // the same "the resource is derived, the pads are the fact" trap the select
    // screen's own tests hit.
    // A pad alone is not a seat: the host seats participants from the DECLARED
    // seat count, so a lobby that never opened has one seat however many pads
    // are plugged in. Both facts are needed.
    // SPAWN PADS. The select screen declares its seat count FROM the live
    // pads and the host derives participants from that declaration, so an
    // inserted `LocalSeatOffer` is clobbered on the next frame — the pads
    // are the fact, the same trap the select screen's own tests carry a note
    // about.
    let pads: Vec<Entity> = (0..2)
        .map(|_| app.world_mut().spawn(bevy::input::gamepad::Gamepad::default()).id())
        .collect();
    settle(&mut app);
    settle(&mut app);
    let seated = {
        let world = app.world_mut();
        let mut q = world.query::<&InputParticipant>();
        q.iter(world).count()
    };
    assert!(
        seated >= 2,
        "two participants have to actually exist or this proves nothing: {seated}"
    );

    assert!(
        !app.world()
            .resource::<ambition_platformer2d::game_shell::ShellPauseMenu>()
            .open,
        "nothing is paused before anybody presses anything"
    );

    // The select screen is a frontend: there Escape is Back and controller
    // Start keeps the shell menu (the binding contract,
    // docs/planning/contextual-input-and-island-pause-2026-11-24.md).
    for value in [1.0, 0.0] {
        app.world_mut().write_message(bevy::input::gamepad::RawGamepadEvent::Button(
            bevy::input::gamepad::RawGamepadButtonChangedEvent::new(pads[0], GamepadButton::Start, value),
        ));
        app.update();
    }
    settle(&mut app);

    assert!(
        app.world()
            .resource::<ambition_platformer2d::game_shell::ShellPauseMenu>()
            .open,
        "with two participants seated, Start must still reach the pause menu — a couch \
         game you can start together and cannot pause is the regression this pins"
    );
}

/// ⭐⭐ **THE STAGE'S DECLARED LAUNCH LAW REACHES THE BRAIN THAT RANKS ITS
/// FINISHERS BY IT — IN THE SHIPPED HOST.**
///
/// The fighter brain used to evaluate `base + growth × victim_damage` and argue
/// the ruleset's factors away; it now reads them off
/// [`WorldView::launch_law`], which `actors/update.rs` fills from
/// `ResolvedCombatTuning`. Every layer of that is unit-tested and every layer
/// would still pass if NOTHING INSTALLED THE RESOURCE: the reader carries
/// `Option<Res<..>>` for headless minimalism, so "absent" resolves to the
/// identity law and the brain quietly goes back to ranking kits the old way.
///
/// ⛔ That is the failure `resolved_combat_tuning.rs` was written about, one
/// hop further along: *"The question to ask is never 'is the reader right' but
/// which plugin installs it"*. So this asks the composed host.
///
/// ⚠ **BOTH READINGS DISCRIMINATE AGAINST THAT EXACT FAILURE.** The smash
/// stage declares a `base_knockback_scale` where the engine default is `1.0`
/// (its percent scale is now `1.0`, which no longer discriminates, so the
/// base scale carries that half), and George's own facet authors a knockback weight of
/// `1.35` where an unauthored body is the reference `1.0`. A view built from a
/// missing resource, or peers collected without their `CombatTuning`, reads
/// `1.0` for both.
#[test]
fn a_seated_fighters_view_carries_the_launch_law_this_stage_declares() {
    use ambition_platformer2d::characters::brain::{Brain, StateMachineCfg};

    let mut app = shell_host_app();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");
    settle(&mut app);
    // Slot 0 is the keyboard human wearing George; slot 1 is the CPU whose
    // brain this reads. George is seated because his 1.35 is the weight the
    // second assertion is about — a stand-in would perceive as the reference
    // body and the reading could not tell a live `CombatTuning` from a default.
    pick_and_start(&mut app, ambition_demo_smash::SMASH_GEORGE_BOOUL);

    // The declared law is read off a view, and a view only exists once the
    // brain has been ticked at least once — so this loops on the PROPERTY
    // rather than counting frames past the 3-2-1 opening.
    const OBSERVATION_BUDGET: usize = 900;
    let mut law: Option<(
        ambition_platformer2d::characters::perception::LaunchLaw,
        Vec<f32>,
    )> = None;
    for _ in 0..OBSERVATION_BUDGET {
        app.update();
        let world = app.world_mut();
        let mut q = world.query::<&Brain>();
        law = q.iter(world).find_map(|brain| match brain {
            Brain::StateMachine(StateMachineCfg::Fighter { state, .. }) => {
                let view = state.perception.perceive()?;
                Some((
                    view.launch_law,
                    view.actors.iter().map(|a| a.knockback_weight).collect(),
                ))
            }
            _ => None,
        });
        if law.is_some() {
            break;
        }
    }
    let (law, perceived_weights) = law.unwrap_or_else(|| {
        panic!(
            "no seated fighter brain had observed a world view within \
             {OBSERVATION_BUDGET} updates. This is the PREMISE failing: \
             either the CPU seat is not carrying a `Fighter` brain, or its \
             perception requirement is not `TacticalWorld` and it never \
             builds a view at all — and neither is a statement about the \
             launch law"
        )
    });

    let declared_scale = ambition_demo_smash::smash_combat_rules()
        .victim_percent_knockback_scale
        .expect("Smash states its percent curve");
    assert_eq!(
        law.growth_scale, declared_scale,
        "the stage declares a percent curve of {} and the brain is ranking \
         its finishers under {}. The engine default is 1.0, so this reads as \
         'nothing in the composed host installs `ResolvedCombatTuning` where \
         the actor update can see it' — every unit test below still passes",
        declared_scale, law.growth_scale,
    );
    // ⛔ IDENTITY IS THE TRUTH HERE, NOT A WEAK ASSERTION. The stage declares
    // `growth_base: None` — it ran `48 / 0.25 / 1.40` once and retired it in
    // favour of explicitly authored `knockback_growth`. Writing the retired
    // constants in would make this arm certify a law nothing runs; what it
    // pins is that an UNDECLARED curve arrives as identity rather than as
    // whatever a stale projection last held.
    assert_eq!(
        law.growth_base,
        ambition_platformer2d::combat::rules::GrowthBaseCurve::IDENTITY,
        "this stage declares no growth-base curve, so the brain must spend \
         the identity one the hit resolver does"
    );
    assert_eq!(
        law.rage, 1.0,
        "nobody has been hit yet, so the attacker's rage multiplier is 1.0. \
         A value here at the opening means rage is being read off something \
         other than this body's own damage meter"
    );

    let declared_base = ambition_demo_smash::smash_combat_rules()
        .base_knockback_scale
        .expect("Smash states how hard a fresh hit throws");
    assert_eq!(
        law.base_scale, declared_base,
        "the stage scales a growing launch's base by {} and the brain ranks its          moves under {}: the engine default is 1.0, so nothing in the composed          host installs `ResolvedCombatTuning` where the actor update can see it",
        declared_base, law.base_scale,
    );

    assert!(
        perceived_weights.contains(&1.35),
        "no perceived actor carries George's authored knockback weight of \
         1.35: {perceived_weights:?}. The brain divides the percent term by \
         this, so a view that reports the reference 1.0 for every body ranks \
         every kit against a fighter nobody is playing"
    );
}

#[test]
fn a_two_participant_roster_actually_seats_two_bodies() {
    use ambition_platformer2d::versus_match::MatchSeat;

    let mut app = shell_host_app();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");

    decide_a_solo_match(&mut app);
    settle(&mut app);

    let declared = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("the screen decided a match")
        .participants
        .len();
    assert_eq!(declared, 2, "the roster is the premise of this test");

    ambition_app::app::readiness::step_until_ready(&mut app, ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)
        .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_demo_smash::SMASH_GAMEPLAY_ROUTE));
    // Give activation room to seat everybody.
    for _ in 0..60 {
        app.update();
    }

    let seated = {
        let world = app.world_mut();
        let mut q = world.query::<&MatchSeat>();
        let mut seats: Vec<usize> = q.iter(world).map(|seat| seat.0).collect();
        seats.sort_unstable();
        seats
    };
    assert_eq!(
        seated.len(),
        declared,
        "the roster declared {declared} participants and {} bodies were seated: {seated:?}",
        seated.len()
    );

    let report: Vec<String> = {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &MatchSeat)>();
        let rows: Vec<(Entity, usize)> = q.iter(world).map(|(e, s)| (e, s.0)).collect();
        rows.into_iter()
            .map(|(entity, seat)| {
                let mut names: Vec<String> = world
                    .inspect_entity(entity)
                    .expect("seated body exists")
                    .map(|info| info.name().shortname().to_string())
                    .collect();
                names.sort();
                format!(
                    "seat {seat}: {} components [{}]",
                    names.len(),
                    names.join(", ")
                )
            })
            .collect()
    };
    for row in &report {
        eprintln!("[seat-census] {row}");
    }

    // WHO each seat actually IS. The roster names them `Duelist A`/`Duelist B`;
    // this says whether the BODY agrees, which is a different question and the
    // one the touch bezel answers by showing the subject's verbs.
    {
        let world = app.world_mut();
        let mut q = world.query::<(
            &MatchSeat,
            Option<&ambition_platformer2d::characters::actor::CharacterForm>,
            Option<&ambition_platformer2d::engine_core::BodyAbilities>,
            &Name,
        )>();
        let mut rows: Vec<String> = q
            .iter(world)
            .map(|(seat, worn, abilities, name)| {
                format!(
                    "seat {}: name={:?} worn={:?} abilities={:?}",
                    seat.0,
                    name.as_str(),
                    worn.map(|w| w.0.as_str()),
                    abilities.map(|a| format!("{:?}", a.abilities))
                )
            })
            .collect();
        rows.sort();
        for row in rows {
            eprintln!("[seat-identity] {row}");
        }
    }

    // Seat 0 is player-bodied; seat 1 is actor-bodied. `BodyPoseView` is a
    // player-body read model, while actor-bodied presentation uses `ActorAnimIndex`,
    // so headless tests cannot prove that the actor-bodied fighter is rendered.
    assert!(
        seated.len() == 2,
        "the census above is the useful output; this pins the premise"
    );
}

/// Adopted and spawned seats must agree on every per-body field declared by
/// the match roster: fighter abilities, stocks, and opening suspension.
/// Character-owned physical baselines may legitimately differ across seats and
/// are tested by seating/character construction instead.
#[test]
fn an_adopted_seat_and_a_spawned_seat_agree_on_every_roster_declared_field() {
    use ambition_platformer2d::versus_match::MatchSeat;

    let mut app = shell_host_app();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");
    decide_a_solo_match(&mut app);
    settle(&mut app);
    ambition_app::app::readiness::step_until_ready(&mut app, ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)
        .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_demo_smash::SMASH_GAMEPLAY_ROUTE));
    for _ in 0..60 {
        app.update();
    }

    let rows: Vec<(usize, String, Option<u32>, bool)> = {
        let world = app.world_mut();
        let mut q = world.query::<(
            &MatchSeat,
            &ambition_platformer2d::engine_core::BodyAbilities,
            Option<&ambition_platformer2d::actor::FighterStocks>,
            Option<&ambition_platformer2d::characters::control::ControlHolds>,
        )>();
        let mut rows: Vec<(usize, String, Option<u32>, bool)> = q
            .iter(world)
            .map(|(seat, abilities, stocks, held)| {
                (
                    seat.0,
                    format!("{:?}", abilities.abilities),
                    stocks.map(|s| s.started_with),
                    held.is_some(),
                )
            })
            .collect();
        rows.sort_by_key(|(seat, ..)| *seat);
        rows
    };
    assert!(
        rows.len() >= 2,
        "this test needs an adopted seat AND a spawned one; got {}",
        rows.len()
    );

    // Each seat has the stage's levelling of ITS OWN fighter's authored verbs.
    // Not one set for everybody: a fighter keeps the verbs between the floor
    // and the ceiling that it authors (pogo, the wall verbs, S0.7), so robot
    // v3 (seat 0) wall-jumps and George (seat 1) does not.
    let expected: Vec<String> = {
        let world = app.world();
        let roster = world
            .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
            .expect("the screen decided a match");
        let registry =
            world.resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>();
        rows.iter()
            .map(|(seat, ..)| {
                let character = &roster.participants[*seat].character;
                let authored = registry.get(character.as_str()).and_then(|prepared| prepared.abilities);
                let effective = ambition_platformer2d::versus_match::effective_abilities(
                    authored,
                    roster.rules.abilities,
                )
                .expect("the smash stage declares its abilities");
                format!("{effective:?}")
            })
            .collect()
    };
    for ((seat, abilities, ..), expected) in rows.iter().zip(&expected) {
        assert_eq!(
            abilities, expected,
            "seat {seat} does not have the verbs the stage levels its fighter to. \
             An adopted seat keeps what the session gave it unless the roster \
             overrides — that is the bug this pins, found four times in four \
             different fields."
        );
    }
    // Non-vacuity: the two fighters author different verbs, so the levelling
    // is per fighter and a single shared set would fail above.
    assert_ne!(rows[0].1, rows[1].1, "the two seats' fighters level to one set");

    let (first_seat, _, first_stocks, first_held) = &rows[0];
    for (seat, _, stocks, held) in &rows[1..] {
        assert_eq!(
            stocks, first_stocks,
            "seat {seat} and seat {first_seat} started with different stocks"
        );
        assert_eq!(
            held, first_held,
            "seat {seat} and seat {first_seat} disagree about the opening hold — \
             one fighter could act before the other, which `opens_suspended` \
             declares for the whole match"
        );
    }
}

/// This is the check the whole couch slice exists to pass, and nothing weaker
/// substitutes for it. A lobby that can OFFER two seats is not evidence that two
/// people's inputs stay apart — the versus stage has the same test for two PADS
/// and it is what caught two seats reading one device.

#[test]
fn a_keyboard_player_and_a_pad_player_drive_different_fighters() {
    use ambition_platformer2d::engine_core::BodyKinematics;
    use ambition_platformer2d::versus_match::MatchSeat;
    use bevy::input::gamepad::GamepadButton;

    fn pad_set(app: &mut App, pad: Entity, button: GamepadButton, value: f32) {
        app.world_mut()
            .write_message(bevy::input::gamepad::RawGamepadEvent::Button(
                bevy::input::gamepad::RawGamepadButtonChangedEvent::new(pad, button, value),
            ));
    }

    let mut app = shell_host_app();
    // ONE pad. Under the couch policy that is two seats — the keyboard's and
    // this one's. Under the old pad-only count it was one, and this test could
    // not have been written.
    let pad = app
        .world_mut()
        .spawn(bevy::input::gamepad::Gamepad::default())
        .id();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");
    settle(&mut app);

    // BOTH SOURCES WORK THE SCREEN. One cursor, two hands — the keyboard
    // takes card one and the PAD takes card two, so this test still proves the
    // pad reaches the lobby at all and not only the match.
    //
    // Joining is explicit now: the keyboard press claims card one for input
    // source 0 and the pad press claims card two for input source 1. The screen
    // must not reconstruct that ownership later by scanning for a free device.
    let layout = screen(&app);
    // Putting them all on the rect makes the press land there whoever it belongs to, which is what
    // this helper was always saying.
    let pad_click = |app: &mut App, rect: ambition_demo_smash::select_screen::cursor::HitRect| {
        {
            let mut cursors = app.world_mut().resource_mut::<SelectCursors>();
            for seat in 0..4 {
                cursors
                    .seat_mut(seat)
                    .expect("seat is bounded by the loop")
                    .move_to(rect.center());
            }
        }
        pad_set(app, pad, GamepadButton::South, 1.0);
        app.update();
        pad_set(app, pad, GamepadButton::South, 0.0);
        app.update();
        settle(app);
    };

    click(&mut app, layout.role_button(0));
    pad_click(&mut app, layout.role_button(1));
    assert_eq!(
        app.world().resource::<SmashSelect>().slot(1).occupant,
        SlotOccupant::Controller { device: 1 },
        "the pad's click did not reach the screen, or card two took the \
         keyboard's own source"
    );

    // AND THE CARD SAYS WHICH DEVICE IT IS. The button read `CONTROLLER 1` / `CONTROLLER
    // 2`, which is the slot's own numbering said back to it.
    settle(&mut app);
    {
        let world = app.world_mut();
        let mut q = world.query::<(
            &ambition_demo_smash::select_screen::RoleButtonLabel,
            &bevy::prelude::Text,
        )>();
        let mut labels: Vec<(usize, String)> =
            q.iter(world).map(|(l, t)| (l.0, t.0.clone())).collect();
        labels.sort();
        assert_eq!(
            labels
                .iter()
                .take(2)
                .map(|(_, text)| text.as_str())
                .collect::<Vec<_>>(),
            vec!["KEYBOARD", "PAD 1"],
            "the two seated cards do not name their devices: {labels:?}"
        );
    }

    let token_zero = placed_token(&app, 0);
    click(&mut app, token_zero);
    click(&mut app, layout.portrait(0).expect("an authored portrait"));
    let token_one = placed_token(&app, 1);
    pad_click(&mut app, token_one);
    pad_click(&mut app, layout.portrait(1).expect("an authored portrait"));
    click(&mut app, layout.start_button());
    settle(&mut app);

    ambition_app::app::readiness::step_until_ready(&mut app, ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)
        .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_demo_smash::SMASH_GAMEPLAY_ROUTE));
    for _ in 0..90 {
        app.update();
    }

    let bodies: Vec<(usize, Entity)> = {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &MatchSeat)>();
        let mut rows: Vec<(usize, Entity)> = q.iter(world).map(|(e, s)| (s.0, e)).collect();
        rows.sort_by_key(|(seat, _)| *seat);
        rows
    };
    assert!(
        bodies.len() >= 2,
        "a keyboard player and a pad player have to seat two fighters; got {}",
        bodies.len()
    );
    let (seat_one, body_one) = bodies[0];
    let (seat_two, body_two) = bodies[1];

    // Milestone 3: stable session seats. Two seats, and they are 0 and 1 —
    // not two entities that both think they are player one.
    assert_eq!(
        (seat_one, seat_two),
        (0, 1),
        "two players have to hold two DIFFERENT seats"
    );
    // Each player must drive a distinct body/control subject. Character IDs may
    // match because mirror matches are valid.
    assert_ne!(
        body_one, body_two,
        "both seats are driving the same body, so one player is a spectator with \
         a cursor"
    );

    // The round opens on a countdown; a body held by it cannot be moved by
    // anybody, which would make the measurement below about the ceremony.
    wait_for_the_round_to_go_live(&mut app);
    let x = |app: &App, body: Entity| app.world().get::<BodyKinematics>(body).unwrap().pos.x;
    let (start_one, start_two) = (x(&app, body_one), x(&app, body_two));

    // Exercise both input sources: pad isolation alone does not prove that the
    // keyboard seat has control authority.

    // Player two walks right on the PAD. Nothing is touched on the keyboard.
    pad_set(&mut app, pad, GamepadButton::DPadRight, 1.0);
    // A third of a second: enough to tell which body a device drives, short
    // of the stage's edge for any fighter on the grid (a fighter that runs off
    // and respawns reads as a huge move of the OTHER body's x).
    for _ in 0..20 {
        app.update();
    }
    let moved_two = x(&app, body_two) - start_two;
    let moved_one = x(&app, body_one) - start_one;
    assert!(
        moved_two.abs() > 1.0,
        "the pad player pressed right and their fighter did not move \
         ({moved_two:.2}px): the second seat is a spectator"
    );
    // A RATIO, not an absolute: a fighter driven by a source it does not own
    // would travel a comparable distance, so the two failures are orders of
    // magnitude apart and the threshold does not have to guess where "still" is.
    assert!(
        moved_one.abs() < moved_two.abs() * 0.25,
        "the pad moved the KEYBOARD player's fighter ({moved_one:.2}px against the \
         pad player's {moved_two:.2}px) - the two seats are reading the same source.\n\
         ⚠ READ THE SIGNS BEFORE BELIEVING THAT SENTENCE. Two seats on one device \
         move the SAME way. Opposite signs — especially the presser going BACKWARDS \
         — is CONTACT push-apart between two overlapping fighters, which this \
         message reported as crosstalk for a day on 2026-08-07 (it was \
         `realize_seat` keying a body by its CHARACTER, so a mirror match put both \
         seats on one anti-clump slot; fixed in 65d31c116). The bodies are {:.2}px \
         apart on x at this measurement.",
        (x(&app, body_two) - x(&app, body_one)).abs()
    );

    // Let the pad player settle, then do it the other way round.
    pad_set(&mut app, pad, GamepadButton::DPadRight, 0.0);
    for _ in 0..120 {
        app.update();
    }
    let (before_one, before_two) = (x(&app, body_one), x(&app, body_two));

    // Player ONE walks right on the KEYBOARD. The pad is released.
    Buttonlike::press(&KeyCode::ArrowRight, app.world_mut());
    // A third of a second: enough to tell which body a device drives, short
    // of the stage's edge for any fighter on the grid (a fighter that runs off
    // and respawns reads as a huge move of the OTHER body's x).
    for _ in 0..20 {
        app.update();
    }
    Buttonlike::release(&KeyCode::ArrowRight, app.world_mut());
    let keyboard_moved_one = x(&app, body_one) - before_one;
    let keyboard_moved_two = x(&app, body_two) - before_two;
    assert!(
        keyboard_moved_one.abs() > 1.0,
        "the KEYBOARD player pressed right and their fighter did not move \
         ({keyboard_moved_one:.2}px): seat one has no control authority, which \
         the pad-only half of this test could never have caught"
    );
    assert!(
        keyboard_moved_two.abs() < keyboard_moved_one.abs() * 0.25,
        "the keyboard moved the PAD player's fighter ({keyboard_moved_two:.2}px \
         against the keyboard player's {keyboard_moved_one:.2}px).\n\
         ⚠ SAME WARNING AS THE PAD HALF ABOVE — check the signs and the separation \
         ({:.2}px apart on x here) before concluding the seats share a source. This \
         is the assertion that misreported contact push-apart as crosstalk on \
         2026-08-07.",
        (x(&app, body_two) - x(&app, body_one)).abs()
    );
}

/// A decided match freezes local input topology from human participants, not
/// roster length. CPU fighters do not allocate local GGRS/input seats. Mixed
/// keyboard/pad separation is covered separately; this fixture pins the
/// one-human-plus-CPU case.
#[test]
fn a_decided_match_freezes_the_local_seating() {
    use ambition_platformer2d::input::LocalSeatTopology;

    let mut app = shell_host_app();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");
    decide_a_solo_match(&mut app);
    settle(&mut app);

    let declared = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("the screen decided a match")
        .participants
        .len();
    assert_eq!(declared, 2, "the roster is this test's premise");

    ambition_app::app::readiness::step_until_ready(&mut app, ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)
        .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_demo_smash::SMASH_GAMEPLAY_ROUTE));
    for _ in 0..30 {
        app.update();
    }

    let topology = app
        .world()
        .get_resource::<LocalSeatTopology>()
        .cloned()
        .expect(
            "a decided match left no frozen seating — the mechanism that stops the \
             roster and the session disagreeing is not installed in this build",
        );
    assert!(
        topology.is_frozen(),
        "the topology exists but was never captured"
    );
    let humans = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("the screen decided a match")
        .participants
        .iter()
        .filter(|p| {
            matches!(
                p.controller,
                ambition_platformer2d::actor::ControllerBinding::Human { .. }
            )
        })
        .count();
    assert_eq!(
        humans, 1,
        "one human and one CPU is this test's premise — if the screen stopped \
         adding a CPU this proves nothing"
    );
    assert!(
        humans < declared,
        "…and the two counts must DIFFER, or the assertion below cannot tell \
         'counts humans' from 'counts participants'"
    );
    assert_eq!(
        topology.declared_seats(),
        Some(humans),
        "the frozen seating counts the people playing, not the roster's rows: a \
         CPU needs a body and a brain, never a device or a rollback handle"
    );
    assert_eq!(topology.players(), humans);
}

/// TWO SEATED FIGHTERS SWING THEIR OWN JABS, NOT THE STAGE'S — P3.26's
/// central claim, on live bodies in the shipped host.
///
/// The row says Smash must consume *each character's actual moves*. The
/// ratchets beside it count who AUTHORS a moveset; this asks the question one
/// step later and where it actually matters: does the authored table reach a
/// seated body, and does it stay that character's?
///
/// the verb IDS are identical for both fighters and that is by design —
/// `jab`, `tilt_up`, `smash_forward` are the genre's standard map, and every
/// character authors the same names. So an id census proves nothing here; the
/// FRAME DATA is where a character lives, and it is what this compares.
///
/// the admiral is BODY-INCOMPLETE, which is why it is the fighter chosen:
/// its prepared definition cannot build a body on its own
/// (`the_cast_that_still_needs_a_body_assist_only_shrinks` counts it among the
/// fourteen), so it is the case where an authored moveset is most likely to be
/// lost on the way to a seat. It is not.
///
/// this is the shape P3.26 already recorded going wrong once: a match's
/// borrowed action-set grant regenerated the moveset FROM ITSELF, and eleven
/// authored timelines became one derived swipe on the only path that seats a
/// fighter.
#[test]
fn two_seated_fighters_carry_their_own_frame_data_for_the_same_verb() {
    use ambition_platformer2d::versus_match::MatchSeat;

    let mut app = shell_host_app();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");
    settle(&mut app);
    // A long blade and a short fist: both author `jab`, and the two tables
    // disagree about every number in it.
    app.world_mut()
        .insert_resource(ambition_demo_smash::select::SmashRoster(vec![
            "npc_pirate_admiral".to_string(),
            "goblin".to_string(),
        ]));
    decide_a_solo_match(&mut app);
    settle(&mut app);
    for _ in 0..60 {
        app.update();
    }

    let world = app.world_mut();
    let mut query = world.query::<(
        &MatchSeat,
        &ambition_platformer2d::combat::moveset::ActorMoveset,
    )>();
    let mut jabs: Vec<(usize, f32, f32, i32)> = query
        .iter(world)
        .filter_map(|(seat, moveset)| {
            let jab = moveset.0.moves.iter().find(|m| m.id == "jab")?;
            let frames = jab.frame_data();
            Some((seat.0, frames.startup_s, frames.reach, frames.max_damage))
        })
        .collect();
    jabs.sort_by_key(|(seat, ..)| *seat);

    assert_eq!(
        jabs.len(),
        2,
        "expected two seated fighters carrying a `jab`; got {jabs:?}. A seat with \
         no jab at all means the authored table did not reach the body, which is \
         the failure this test exists for"
    );
    let (_, admiral_startup, admiral_reach, admiral_damage) = jabs[0];
    let (_, goblin_startup, goblin_reach, goblin_damage) = jabs[1];

    // The admiral's authored jab: slower, longer, harder. `pirate_admiral_moveset`
    // says it in words — "even the jab is a blade: it starts slower than the
    // goblin's whole punish window and reaches half a body further".
    assert!(
        admiral_startup > goblin_startup,
        "the admiral's jab starts in {admiral_startup}s and the goblin's in \
         {goblin_startup}s — the blade is not slower than the fist, so at least \
         one seat is not swinging its own table"
    );
    assert!(
        admiral_reach > goblin_reach,
        "the admiral reaches {admiral_reach}px and the goblin {goblin_reach}px"
    );
    assert!(
        admiral_damage > goblin_damage,
        "the admiral's jab does {admiral_damage} and the goblin's {goblin_damage}"
    );

    // This says the two tables are actually different objects.
    assert!(
        (admiral_startup - goblin_startup).abs() > 1e-4
            && (admiral_reach - goblin_reach).abs() > 1e-4,
        "both seats report the same jab ({admiral_startup}s / {admiral_reach}px), \
         so the numbers above are one table read twice"
    );
}

/// Every fighter the Smash demo registers fights with the table its move file
/// carries.
///
/// The tables are content in the demo's pack: `smash_duelist_a.ron`, which the
/// second duelist borrows with no prefixes, and George's `smash_moveset.ron`
/// beside his facet. This compares the prepared cast with the files, so a
/// compiled table that still reached a seat, or a borrow that stopped
/// resolving, fails here.
#[test]
fn every_smash_demo_fighter_fights_with_the_table_its_file_carries() {
    let mut app = shell_host_app();
    settle(&mut app);
    let registry =
        app.world()
            .resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>();
    let shipped = |id: &str| ambition_demo_smash::smash_pack::PACK.moveset(id);
    let stand_in = shipped(ambition_demo_smash::SMASH_CHARACTER_ID);
    for (id, file) in [
        (ambition_demo_smash::SMASH_CHARACTER_ID, &stand_in),
        // The second duelist wears the first one's table, not a table of its own.
        (ambition_demo_smash::SMASH_OPPONENT_ID, &stand_in),
        (
            ambition_demo_smash::SMASH_GEORGE_BOOUL,
            &shipped(ambition_demo_smash::SMASH_GEORGE_BOOUL),
        ),
    ] {
        assert!(
            file.moves.len() >= 20,
            "`{id}`'s table has {} move(s), which is not a shipped table",
            file.moves.len()
        );
        let prepared = registry
            .get(id)
            .unwrap_or_else(|| panic!("`{id}` is not in the prepared cast"));
        let worn = prepared
            .authored_moveset
            .as_ref()
            .unwrap_or_else(|| panic!("`{id}` is prepared with no authored moves"));
        // Name the moves that differ. A whole-table dump is thousands of lines.
        let differing: Vec<&str> = file
            .moves
            .iter()
            .filter(|mv| worn.move_by_id(&mv.id) != Some(*mv))
            .map(|mv| mv.id.as_str())
            .chain(
                worn.moves
                    .iter()
                    .filter(|mv| file.move_by_id(&mv.id).is_none())
                    .map(|mv| mv.id.as_str()),
            )
            .collect();
        assert!(
            worn == file,
            "`{id}` fights with a table that is not the one its move file \
             carries; the moves that differ: {differing:?} (verbs equal: {})",
            worn.verbs == file.verbs
        );
    }
}

/// The crossover fighters, every form included, fight with the table their
/// own demo's move file carries.
///
/// Mary-O and Sanic state their moves in their demos' packs, and each form
/// (Mary-O tall and fire, Super Sanic) borrows its fighter's table with no
/// prefixes. This compares the prepared cast with the files, through the
/// same `PACK.moveset` each demo registers with.
#[test]
fn the_crossover_fighters_and_their_forms_fight_with_their_files_tables() {
    let mut app = shell_host_app();
    settle(&mut app);
    let grid = app.world().resource::<ambition_demo_smash::select::SmashRoster>();
    assert!(grid.ids().any(|id| id == ambition_demo_sanic::AVECICICIC_CHARACTER_ID));
    assert!(!grid.ids().any(|id| id == ambition_demo_sanic::SANIC_CHARACTER_ID));
    let skins = app.world().resource::<ambition_demo_smash::select::SmashSkins>();
    assert_eq!(
        skins.look(ambition_demo_sanic::AVECICICIC_CHARACTER_ID, 1),
        Some(ambition_demo_sanic::SANIC_CHARACTER_ID),
    );
    // Mary-O's tall fighter wears her tall look, then her cosmic and fire
    // looks: each drawn in every row of the tall sheet (`smash_skin` rows of
    // her demo's catalog).
    assert_eq!(
        skins.0.get("mary_o_tall").map(Vec::as_slice),
        Some(&["mary_o_tall_cosmic".to_string(), "mary_o_tall_fire".to_string()][..]),
    );
    let registry =
        app.world()
            .resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>();
    let mary_o = ambition_demo_mary_o::pack::PACK.moveset("mary_o");
    let sanic = ambition_demo_sanic::pack::PACK.moveset(ambition_demo_sanic::SANIC_CHARACTER_ID);
    for (id, file) in [
        ("mary_o", &mary_o),
        ("mary_o_tall", &mary_o),
        ("mary_o_fire", &mary_o),
        (ambition_demo_sanic::AVECICICIC_CHARACTER_ID, &sanic),
        (ambition_demo_sanic::SANIC_CHARACTER_ID, &sanic),
        (ambition_demo_sanic::SUPER_SANIC_CHARACTER_ID, &sanic),
    ] {
        assert!(file.moves.len() >= 15, "`{id}`'s file carries {} move(s)", file.moves.len());
        let worn = registry
            .get(id)
            .unwrap_or_else(|| panic!("`{id}` is not in the prepared cast"))
            .authored_moveset
            .as_ref()
            .unwrap_or_else(|| panic!("`{id}` is prepared with no authored moves"));
        let differing: Vec<&str> = file
            .moves
            .iter()
            .filter(|mv| worn.move_by_id(&mv.id) != Some(*mv))
            .map(|mv| mv.id.as_str())
            .collect();
        assert!(
            worn == file,
            "`{id}` fights with a table that is not its demo's file; the moves that \
             differ: {differing:?} (verbs equal: {})",
            worn.verbs == file.verbs
        );
    }
}

/// WHICH BODY DOES A GRID FIGHTER ACTUALLY MOVE ON? Measured at the seat.
///
/// ⭐⭐ A SEAT ALWAYS GETS A BODY, AND THE QUESTION IS WHAT IT IS COMPOSED OVER.
/// `MatchRules::body_over` lays the stage's few numbers over the seat's facet
/// body, else the character's catalog feel, else the game's DEFAULT FIGHTER
/// (`base_body` in Smash's `match_rules.ron`). Before the default existed the
/// last answer was the seed's own `BodyMovementTuning::BASELINE` — the
/// WANDERING-ENEMY body, gravity 1450, run accel 650, fall cap 760 — and 21 of
/// 23 grid fighters played on it (measured 2026-08-26 to 2026-10-12, as a
/// ratchet that could only shrink). Nobody chose that base; this pins the one
/// Smash chose.
#[test]
fn a_grid_fighter_that_authors_no_feel_is_seated_on_smashs_default_fighter() {
    // Read, never restated: the numbers are `match_rules.ron`'s.
    let base = ambition_demo_smash::smash_match_rules(&ambition_demo_smash::smash_pack::PACK.prepared())
        .base_body
        .expect("Smash's match rules state a default fighter body")
        .over(ambition_platformer2d::engine_core::DEFAULT_TUNING);
    // The wandering-enemy body, spelled out so a failure says which one it is.
    const ENEMY_GRAVITY: f32 = 1450.0;
    const ENEMY_RUN_ACCEL: f32 = 650.0;

    let mut app = shell_host_app();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");
    settle(&mut app);

    let (authored, silent): (Vec<String>, Vec<String>) = {
        let registry = app
            .world()
            .resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>(
        );
        let roster = app
            .world()
            .resource::<ambition_demo_smash::select::SmashRoster>();
        // ⭐⭐ TWO AUTHORITIES, AND THE CENSUS MUST ASK BOTH OR IT CANNOT
        // MEASURE ITS OWN FIX. A character states its body on its catalog row
        // (which is its feel everywhere it appears) OR, for its FIGHTER self
        // only, in its `smash_fighter` facet — which reaches the seat as
        // `MatchParticipant::body` and never touches the definition. Asking only
        // the definition would leave this ratchet stuck at 17 while the work
        // was being done.
        roster.ids().map(str::to_string).partition(|id| {
            registry.get(id).is_some_and(|character| {
                character.movement_tuning.is_some() || character.fighter_body.is_some()
            })
        })
    };
    assert!(
        !authored.is_empty(),
        "no fighter on the grid authors a movement feel at all, so this census \
         is measuring an empty registry rather than the content: {silent:?}"
    );

    // AND THE CENSUS IS NOT THE PROOF — it names the population, and a seated
    // body is what says the population actually moves that way. Forcing the grid
    // is the same instrument `the_puppy_slug_forced_onto_the_stage_keeps_the_body_it_authored`
    // uses.
    let subject = silent
        .first()
        .cloned()
        .expect("the ratchet below is vacuous once every fighter authors a feel");
    {
        let registry = app
            .world()
            .resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>(
        );
        assert!(
            registry.get(&subject).is_some() && registry.get("goblin").is_some(),
            "`{subject}` or the opponent is not registered in the shipped host, \
             so this cannot force a seat"
        );
    }
    app.world_mut()
        .insert_resource(ambition_demo_smash::select::SmashRoster(vec![
            subject.clone(),
            "goblin".to_string(),
        ]));
    decide_a_solo_match(&mut app);
    settle(&mut app);
    ambition_app::app::readiness::step_until_ready(&mut app, ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)
        .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_demo_smash::SMASH_GAMEPLAY_ROUTE));
    for _ in 0..60 {
        app.update();
    }

    let seated: Vec<(usize, f32, f32, f32)> = {
        let world = app.world_mut();
        let mut query = world.query::<(
            &ambition_platformer2d::versus_match::MatchSeat,
            &ambition_platformer2d::engine_core::AuthoredMovementTuning,
        )>();
        let mut rows: Vec<(usize, f32, f32, f32)> = query
            .iter(world)
            .map(|(seat, tuning)| {
                (
                    seat.0,
                    tuning.0.gravity,
                    tuning.0.run_accel,
                    tuning.0.max_fall_speed,
                )
            })
            .collect();
        rows.sort_by_key(|(seat, ..)| *seat);
        rows
    };
    assert_eq!(
        seated.len(),
        2,
        "the stage seated {} bodies carrying a movement feel, so nothing below \
         measures a forced seat: {seated:?}",
        seated.len()
    );
    let (_, gravity, run_accel, max_fall_speed) = seated[0];
    assert_eq!(
        (gravity, run_accel, max_fall_speed),
        (base.gravity, base.run_accel, base.max_fall_speed),
        "`{subject}` authors no movement feel and is seated on gravity \
         {gravity} / run accel {run_accel} / fall cap {max_fall_speed}, not on \
         Smash's default fighter ({} / {} / {}). The wandering-enemy body is \
         {ENEMY_GRAVITY} / {ENEMY_RUN_ACCEL} / 760",
        base.gravity,
        base.run_accel,
        base.max_fall_speed,
    );
    assert_ne!(
        (base.gravity, base.run_accel),
        (ENEMY_GRAVITY, ENEMY_RUN_ACCEL),
        "Smash's default fighter IS the wandering-enemy body, so the assertion \
         above cannot tell the two apart"
    );
}

/// `SmashRoster::assemble` FILTERS to what the catalog carries, and that is
/// correct behaviour — a host that composes only some providers shows only the
//// GEORGE IS HEAVY BECAUSE HIS OWN PACKAGE SAYS SO.
///
/// A hosted versus match holds a population no sandbox room holds: seated
/// fighters carrying the movement feel their rows author, and the match's own
/// bookkeeping. The rollback census sweeps rooms at rest, so it never saw this
/// population. This sweeps the live match with the same rule.
#[test]
fn every_component_in_a_hosted_match_is_registered_derived_or_waived() {
    use ambition_platformer2d::versus_match::MatchSeat;

    let mut app = shell_host_app();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");
    decide_a_solo_match(&mut app);
    settle(&mut app);
    ambition_app::app::readiness::step_until_ready(&mut app, ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)
        .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_demo_smash::SMASH_GAMEPLAY_ROUTE));
    for _ in 0..60 {
        app.update();
    }
    let seated = {
        let world = app.world_mut();
        let mut q = world.query_filtered::<(), (
            With<MatchSeat>,
            With<ambition_platformer2d::engine_core::AuthoredMovementTuning>,
        )>();
        q.iter(world).count()
    };
    assert_eq!(
        seated, 2,
        "the premise: two seated fighters carrying their movement feel"
    );
    let unaccounted = crate::rollback_coverage::unaccounted_components_in(app.world_mut());
    assert!(
        unaccounted.is_empty(),
        "components on a hosted match's simulated entities that the rollback \
         vocabulary does not register, derive, or waive: {unaccounted:#?}"
    );
}

/// ⭐ THE SMASH DEMO'S CAST IS ITS PACK, AND EACH FIGHTER IS PREPARED AS THE
/// RUST REGISTRATION THE PACK REPLACED BUILT IT (AP58).
///
/// The demo registers its cast with `PACK.cast(..).register(app)`: every
/// catalog row, its move table and its facet. The expected values here are the
/// ones the deleted Rust loop stated: the name, the sheet, the player-grade
/// feel and the ability kit. The kit is compared as the match applies it
/// (`granted` floor, `permitted` ceiling), because that is the kit a seated
/// fighter plays with. Weights are held by
/// `george_carries_the_knockback_weight_his_own_facet_authors`.
#[test]
fn the_smash_demos_cast_is_prepared_from_its_pack_as_the_rust_registration_built_it() {
    use ambition_demo_smash::{SMASH_CHARACTER_ID, SMASH_GEORGE_BOOUL, SMASH_OPPONENT_ID};
    use ambition_platformer2d::engine_core::{AbilitySet, MatchAbilities};

    let mut app = shell_host_app();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");
    settle(&mut app);
    let registry =
        app.world()
            .resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>();
    let registered_kit = AbilitySet {
        move_horizontal: true,
        jump: true,
        variable_jump: true,
        double_jump: true,
        fast_fall: true,
        attack: true,
        pogo: true,
        directional_primary: true,
        shield: true,
        dodge: true,
        ledge_grab: true,
        ..AbilitySet::NONE
    };
    let rule = MatchAbilities {
        granted: ambition_demo_smash::smash_fighter_kit(&ambition_demo_smash::smash_pack::PACK.prepared()),
        permitted: ambition_demo_smash::smash_fighter_ceiling(&ambition_demo_smash::smash_pack::PACK.prepared()),
    };
    for (id, name, sheet) in [
        (SMASH_CHARACTER_ID, "Robot v3", "player_robot_v3"),
        (SMASH_OPPONENT_ID, "Robot v2", "player_robot_v2"),
        (SMASH_GEORGE_BOOUL, "George Booul", "george_booul"),
    ] {
        let prepared = registry
            .get(id)
            .unwrap_or_else(|| panic!("`{id}` is not in the shipped host's prepared cast"));
        assert_eq!(prepared.display_name, name, "{id}");
        assert_eq!(prepared.sheet.as_deref(), Some(sheet), "{id}");
        // No feel of its own anywhere: as a fighter it plays on Smash's
        // default fighter (`MatchRules::seat_body`), never the actor baseline.
        assert_eq!(
            prepared.movement_tuning, None,
            "`{id}` states a feel of its own, which would outrank Smash's default \
             fighter in every match it plays"
        );
        assert_eq!(
            rule.apply(prepared.abilities),
            rule.apply(Some(registered_kit)),
            "`{id}` plays a different kit in a match"
        );
    }
}

/// A fighter you picked in Smash does not follow you into Ambition.
///
/// match, quit to the title, enter Ambition — and the body you control is still
/// the Oni Leader, while the Oni Leader NPC standing in the room is a second
/// copy of the same character.
///
/// * `MatchParticipantRoster` is a global resource with no lifetime, so a roster
///   Smash published outlived every Smash route.
/// * `dress_the_primary_player_as_their_own_pick` runs in the plain `Update`
///   schedule gated on nothing but that roster, so it redressed whatever body
///   the next experience put the player in.
///
/// the assertion is the CHARACTER, not the resource. A test that only checked
/// the roster was gone would pass against a fix that released it one frame after
/// the body had already been redressed.
#[test]
fn a_fighter_picked_in_smash_does_not_follow_the_player_into_ambition() {
    let mut app = shell_host_app();
    settle(&mut app);

    launch_row(&mut app, "Smash Siblings");
    pick_and_start(&mut app, ONI_LEADER);
    ambition_app::app::readiness::step_until_ready(&mut app, ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)
        .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_demo_smash::SMASH_GAMEPLAY_ROUTE));
    assert_eq!(
        active_route(&app).as_deref(),
        Some(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE),
        "the decided match never reached the stage, so this is not testing the leak"
    );
    // The premise: in Smash the pick IS a fighter on the stage.
    let seated: Vec<String> = {
        let world = app.world_mut();
        let mut q = world.query_filtered::<
            &ambition_platformer2d::character::CharacterForm,
            With<ambition_platformer2d::versus_match::MatchSeat>,
        >();
        q.iter(world).map(|worn| worn.id().to_owned()).collect()
    };
    assert!(
        seated.iter().any(|id| id == ONI_LEADER),
        "the fighter the lobby picked never reached the stage, so this is not \
         testing anything: seated {seated:?}"
    );
    assert_eq!(
        primary_player_character(&mut app),
        None,
        "a MATCH built a home avatar. Nothing should own a controllable body \
         beside the match's own cast"
    );

    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
            .is_none(),
        "the roster Smash published outlived every Smash route"
    );
    assert_eq!(
        app.world()
            .resource::<ambition_platformer2d::input::SessionSeatingSource>(),
        &ambition_platformer2d::input::SessionSeatingSource::Devices,
        "the seat count Smash decided outlived the match, so the next \
         experience's session is sized by a match that has ended"
    );

    launch_row(&mut app, "Ambition");
    ambition_app::app::readiness::step_until_ready(&mut app, ambition_content::provider::AMBITION_GAMEPLAY_ROUTE)
        .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_content::provider::AMBITION_GAMEPLAY_ROUTE));
    assert_eq!(
        active_route(&app).as_deref(),
        Some(ambition_content::provider::AMBITION_GAMEPLAY_ROUTE),
        "Ambition never opened, so nothing here is about what the player controls"
    );
    settle(&mut app);

    let controlled = primary_player_character(&mut app);
    assert_eq!(
        controlled.as_deref(),
        Some(ambition_content::character_catalog::starting_character(ambition_content::pack::shipped()).as_str()),
        "the body Ambition constructed is wearing {controlled:?} — the fighter \
         the Smash lobby picked, not the character Ambition's provider starts \
         with"
    );

    // AND THE NPC IS STILL SOMEBODY ELSE. The visible half of the report was
    // a duplicate: a controlled body wearing the same character as the NPC
    // standing in the room. Whatever Ambition staged, exactly one body may be
    // the player's.
    let oni_bodies = bodies_wearing(&mut app, ONI_LEADER);
    assert!(
        oni_bodies <= 1,
        "{oni_bodies} bodies are wearing {ONI_LEADER} in Ambition, so the room's \
         NPC has a copy of itself walking around under the player's control"
    );
}

const ONI_LEADER: &str = "npc_ninja_shadow_oni_leader";

/// Pick `character_id` for slot 0, a CPU for slot 1, and press START.
///
/// By ID through the assembled roster, never by grid index: the crossover cast
/// is whatever the host composed, so a literal index silently becomes a
/// different fighter the day a provider is added.
fn pick_and_start(app: &mut App, character_id: &str) {
    let index = app
        .world()
        .resource::<ambition_demo_smash::select::SmashRoster>()
        .0
        .iter()
        .position(|id| id == character_id)
        .unwrap_or_else(|| panic!("{character_id} is not in this host's smash roster"));
    let layout = screen(app);
    click(app, layout.role_button(0));
    click(app, layout.role_button(1));
    let token_zero = placed_token(app, 0);
    click(app, token_zero);
    click(
        app,
        layout
            .portrait(index)
            .unwrap_or_else(|| panic!("no portrait cell for {character_id}")),
    );
    let token_one = placed_token(app, 1);
    click(app, token_one);
    click(app, layout.portrait(0).expect("an authored portrait"));
    click(app, layout.start_button());
    settle(app);
}

/// What the PRIMARY player's body is wearing, if there is one.
fn primary_player_character(app: &mut App) -> Option<String> {
    app.world_mut()
        .query_filtered::<&ambition_platformer2d::character::CharacterForm, ambition_platformer2d::actor::PrimaryPlayerOnly>()
        .iter(app.world())
        .next()
        .map(|worn| worn.id().to_owned())
}

/// How many bodies — of any kind — are wearing `character_id`.
fn bodies_wearing(app: &mut App, character_id: &str) -> usize {
    app.world_mut()
        .query::<&ambition_platformer2d::character::CharacterForm>()
        .iter(app.world())
        .filter(|worn| worn.id() == character_id)
        .count()
}

// ── HOW FAR A LOBBY'S DECISION GETS ─────────────────────────────────────────
//
// start the match, only one character spawns in. Additionally it does not let me
// make a CPU vs CPU match."*
//
// the existing coverage cannot see this, and the reason is a category
// error. `a_two_participant_roster_actually_seats_two_bodies` counts seats for
// ONE configuration — the one that works — and every other test in this file
// stops at the route or the session. So four different lobbies that fail in
// three different ways all present to the suite as "not tested", and the two
// that deadlock do it by WAITING, which is indistinguishable from "waiting one
// more tick" to anything that only looks at the end state.
//
// so the assertion is the STAGE REACHED, not a seat count. A permanent
// refusal and a temporary wait are different answers and must never again share
// a shape; `MatchStart` is that distinction made observable.

/// How far a decided lobby got.
///
/// every arm is derived from WORLD STATE — the roster resource, the
/// `MatchSeat` bodies, `ActiveMatch`, `MatchPreparationProblems`. Deliberately not
/// from log capture: the adoption mismatch happens to warn today and the
/// character-id refusal happens to be silent, and an oracle keyed on that
/// difference would be pinned to which failures currently remember to speak.
#[derive(Clone, Debug, PartialEq, Eq)]
enum MatchStart {
    /// START did nothing: the screen refused to publish a roster at all.
    SelectionRefused,
    /// A roster was published and the composition said it cannot seat it.
    PreparationRefused,
    ActivationStalled,
    /// The match is live, with this many bodies wearing a `MatchSeat`.
    Activated {
        seats: usize,
    },
}

/// Press one slot's role button `presses` times.
///
/// The keyboard is source zero, so it can own at most one card. Pressing an
/// empty card with a source that already owns another card makes the new card a
/// CPU; a different input source must press if a second human is meant to join.
fn cycle_role(app: &mut App, slot: usize, presses: usize) {
    for _ in 0..presses {
        let layout = screen(app);
        click(app, layout.role_button(slot));
    }
}

/// Drag `slot`'s token onto the portrait of `character_id`.
///
/// By id through the assembled roster like [`pick_and_start`], never by grid
/// index — and this probe leans on that harder than any other test here,
/// because the whole point of one of its cases is WHICH character was picked.
fn pick_fighter(app: &mut App, slot: usize, character_id: &str) {
    let index = app
        .world()
        .resource::<ambition_demo_smash::select::SmashRoster>()
        .0
        .iter()
        .position(|id| id == character_id)
        .unwrap_or_else(|| panic!("{character_id} is not in this host's smash roster"));
    let layout = screen(app);
    let token = placed_token(app, slot);
    click(app, token);
    click(
        app,
        layout
            .portrait(index)
            .unwrap_or_else(|| panic!("no portrait cell for {character_id}")),
    );
}

/// Press START and report how far the decision got.
///
/// The budget here is only an upper bound on patience, and reaching it IS the stall verdict.
fn start_and_report(app: &mut App) -> MatchStart {
    let layout = screen(app);
    click(app, layout.start_button());
    settle(app);

    // No roster means START declined — `start_the_battle_when_asked` asks
    // `SmashSelect::roster()` for one and gets `None` from a screen that is not
    // ready. Nothing left to wait for.
    if app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .is_none()
    {
        return MatchStart::SelectionRefused;
    }

    for _ in 0..300 {
        app.update();
        if app
            .world()
            .get_resource::<ambition_platformer2d::versus_match::MatchPreparationProblems>()
            .is_some()
        {
            return MatchStart::PreparationRefused;
        }
        if app
            .world()
            .get_resource::<ambition_platformer2d::versus_match::ActiveMatch>()
            .is_some()
        {
            // COUNT THE ORPHANS TOO, or this oracle goes green over a broken
            // game. Seats are not the whole picture: the session also spawns a
            // home body from the stage's `StartingCharacter`, and while a human
            // seat ADOPTED that body the two were the same thing. Once every
            // fighter is built by the match, an unclaimed home body is a third
            // actor standing on the platform — one the camera follows and the
            // player still drives, while their actual fighter waits elsewhere.
            //
            // A seat count cannot see that, so it would report `Activated{2}` about a stage you
            // cannot play.
            let world = app.world_mut();
            let mut seated = world.query::<&ambition_platformer2d::versus_match::MatchSeat>();
            let seats = seated.iter(world).count();
            let mut loose = world.query_filtered::<Entity, (
                With<ambition_platformer2d::characters::control::DrivingParticipant>,
                Without<ambition_platformer2d::versus_match::MatchSeat>,
            )>();
            let orphans = loose.iter(world).count();
            assert_eq!(
                orphans, 0,
                "the match activated with {seats} seats and {orphans} controllable \
                 bodies that are NOT in it. A stage that builds its own cast must \
                 not also be handed a home avatar nobody claimed — the camera \
                 follows it, input drives it, and the fighter the player chose \
                 stands somewhere else"
            );
            return MatchStart::Activated { seats };
        }
    }
    MatchStart::ActivationStalled
}

/// Run out the opening ceremony.
///
/// The Smash ruleset opens 3 — 2 — 1 — GO: every fighter carries the
/// opening's `ControlHold` until the count ends, so a test that presses a
/// button on the tick the stage appears is pressing it at a held body and
/// measuring the ceremony rather than the input. Waiting is what a player
/// does too.
///
/// ⛔ READY IS "SEATS, AND NONE HELD BY THE OPENING", NOT "NONE HELD". With no
/// seats, "none held" is also true, before the match is built (measured
/// 2026-09-12: it returned at once). So this waits until the cast exists.
/// It waits on the condition, under the wall-clock ceiling, and not for a
/// count of frames: in company the activation is late (seen at frame 83), and
/// a fixed 240 frames can end before the 180-tick count does.
fn wait_for_the_round_to_go_live(app: &mut App) {
    use ambition_platformer2d::characters::control::{ControlHold, ControlHolds};
    let started = std::time::Instant::now();
    loop {
        let (seats, held) = {
            let world = app.world_mut();
            let mut q = world.query_filtered::<Option<&ControlHolds>, With<ambition_platformer2d::versus_match::MatchSeat>>();
            q.iter(world).fold((0usize, 0usize), |(seats, held), holds| {
                (seats + 1, held + usize::from(holds.is_some_and(|holds| holds.holds(ControlHold::Opening))))
            })
        };
        if seats > 0 && held == 0 {
            return;
        }
        assert!(
            started.elapsed() < ambition_app::app::readiness::READINESS_CEILING,
            "the round did not go live: {seats} seat(s), {held} held by the opening"
        );
        app.update();
    }
}

/// SETTLE THE MATCH THE WAY THE FIGHTERS DO — knock every seat but the first
/// out until the stocks loop reaches its own verdict, and hand it back.
///
/// ⛔⛔ WHY NOT `MatchAbandonRequest`, WHICH IS THIS FILE'S USUAL SHORTCUT: an
/// abandon settles as a `NoContest`, and a `NoContest` is the one verdict the
/// simulation does NOT reach. It comes from a latch made outside the sim that
/// does not rewind, so it cannot be "speculative" in the sense the two guards
/// below are about — and since 2026-08-26 it deliberately skips the confirmation
/// wait for exactly that reason. A guard about predicted verdicts settled by the
/// abandon road would be measuring the carve-out rather than the rule.
///
/// ⛔ AND A KNOCKOUT IS NOT ONE `write_message` + ONE `update`. `App::update()`
/// is a FRAME; the stocks loop runs on SIM TICKS, and a frame can carry none. A
/// message written and left for two frames is a knockout that never happened, so
/// this re-writes until the body visibly answers — `PendingRespawn` appearing,
/// or the match settling.
///
/// ⚠ the respawn wait is the rule `stocks.rs::knock_out` documents:
/// `spend_fighter_stocks` refuses a body that is still `PendingRespawn`, so two
/// knockouts back to back are ONE spent stock without it.
fn settle_the_match_by_knockout(app: &mut App) {
    use ambition_platformer2d::versus_match::StocksMatchSettled;

    // ⛔ HOLD THE CALLER'S BOUNDARY ACROSS OUR OWN TICKS. Nothing in this host
    // maintains `ConfirmedFrameBoundary`, and an ABSENT one confirms everything
    // by its own doc — so a helper that ticked without re-inserting it would
    // hand the caller's "predicted" arm a confirmed world.
    let boundary = app
        .world()
        .get_resource::<ambition_platformer2d::engine_core::ConfirmedFrameBoundary>()
        .copied();
    let running = app
        .world()
        .get_resource::<ambition_platformer2d::versus_match::ActiveMatch>()
        .cloned()
        .expect("a live match to settle");
    let tick = |app: &mut App| {
        app.update();
        if let Some(boundary) = boundary {
            app.world_mut().insert_resource(boundary);
        }
    };
    let settled = |app: &App| {
        app.world()
            .get_resource::<StocksMatchSettled>()
            .is_some_and(|s| s.settled(&running))
    };

    let victims: Vec<Entity> = {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &ambition_platformer2d::versus_match::MatchSeat)>();
        let mut rows: Vec<(usize, Entity)> = q.iter(world).map(|(e, seat)| (seat.0, e)).collect();
        rows.sort_by_key(|(seat, _)| *seat);
        assert!(
            rows.len() > 1,
            "this match seated {} fighters, so knocking out everybody but the \
             first decides nothing",
            rows.len()
        );
        rows.into_iter().skip(1).map(|(_, e)| e).collect()
    };

    // Bounded well above any authored stock count; `settled` is what ends it.
    for _ in 0..60 {
        if settled(app) {
            return;
        }
        for &body in &victims {
            if settled(app) {
                return;
            }
            for _ in 0..240 {
                if app
                    .world()
                    .get::<ambition_platformer2d::actor::PendingRespawn>(body)
                    .is_none()
                {
                    break;
                }
                tick(app);
            }
            app.world_mut()
                .write_message(ambition_platformer2d::actor::BodyKnockedOut {
                    body,
                    cause: ambition_platformer2d::combat::HitSource::LeftTheWorld,
                });
            // Wait for the sim to ANSWER, not merely for a frame to pass.
            for _ in 0..30 {
                tick(app);
                if settled(app)
                    || app
                        .world()
                        .get::<ambition_platformer2d::actor::PendingRespawn>(body)
                        .is_some()
                    || app
                        .world()
                        .get::<ambition_platformer2d::actor::FighterEliminated>(body)
                        .is_some()
                {
                    break;
                }
            }
        }
    }
    assert!(
        settled(app),
        "sixty rounds of knockouts never decided this match, so the guard below \
         is about nothing"
    );
}

/// Every seated fighter's x, in seat order.
fn seat_positions(app: &mut App) -> Vec<f32> {
    let world = app.world_mut();
    let mut q = world.query::<(
        &ambition_platformer2d::versus_match::MatchSeat,
        &ambition_platformer2d::engine_core::BodyKinematics,
    )>();
    let mut rows: Vec<(usize, f32)> = q
        .iter(world)
        .map(|(seat, kin)| (seat.0, kin.pos.x))
        .collect();
    rows.sort_by_key(|(seat, _)| *seat);
    rows.into_iter().map(|(_, x)| x).collect()
}

/// ⭐⭐ EXIT MATCH ENDS THE MATCH AS A NO CONTEST (D207).
///
/// Jon, W8 playtest: *"During an active Smash match, the system/pause menu needs
/// an explicit `Exit Match`... It should not award an ordinary winner/loser
/// result... add it at the semantic match-outcome layer rather than encoding it
/// as some special winner value."*
///
/// ⭐ SO THE ASSERTION IS THE VERDICT'S IDENTITY, not its absence of a winner.
/// `NoContest` and `Draw` both have no winner, and a test that asked
/// `winner.is_none()` would have been green against the exact conflation Jon
/// asked to remove — which is the shape the message used to have.
///
/// Real Escape, real arrows, real Enter, through the host's own pause menu.
#[test]
fn exit_match_ends_the_match_as_a_no_contest_and_returns_to_select() {
    use bevy::ecs::message::Messages;

    let mut app = open_the_lobby();
    pick_and_start(&mut app, PREPARED_FIGHTER);
    wait_for_the_round_to_go_live(&mut app);
    assert_eq!(
        active_route(&app).as_deref(),
        Some(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE),
        "the match never reached the stage, so there is nothing to exit"
    );

    // Open the system menu and pick the row the STAGE contributed. Found by
    // label rather than by index: the row set grows, and a hand-counted number
    // of Down presses is a test pinning a layout.
    tap(&mut app, KeyCode::Escape);
    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::game_shell::ShellAbandonOffer>()
            .is_some(),
        "a live match offered the pause menu nothing to exit, so the row is not \
         there to pick"
    );
    tap(&mut app, KeyCode::ArrowDown);
    confirm(&mut app);

    let verdict = {
        let messages = app
            .world()
            .resource::<Messages<ambition_platformer2d::actor::StocksMatchDecided>>();
        let mut cursor = messages.get_cursor();
        cursor.read(messages).last().cloned()
    }
    .expect("Exit Match did not end the match at all");
    assert_eq!(
        verdict.outcome,
        ambition_platformer2d::actor::MatchVerdict::NoContest,
        "an abandoned match was decided as something the fighters achieved"
    );

    // ⭐⭐ AND IT GOES HOME ON THE PRESS. Jon, 2026-08-26: *"skip the no
    // contest presentation for now and just exit to the character select menu
    // immediately."* The budget is what makes this an assertion rather than a
    // restatement: `return_to_select_seconds` is 4.5 SECONDS, so a countdown road
    // cannot pass a loop this short, and the old behaviour would have.
    const IMMEDIATE: usize = 30;
    let mut frames = 0;
    while frames < IMMEDIATE {
        if active_route(&app).as_deref() == Some(ambition_demo_smash::SMASH_SELECT_ROUTE) {
            break;
        }
        app.update();
        frames += 1;
    }
    assert_eq!(
        active_route(&app).as_deref(),
        Some(ambition_demo_smash::SMASH_SELECT_ROUTE),
        "an exited match kept the player on the stage for more than {IMMEDIATE} frames, \
         so it is still going home by the winner-card countdown"
    );
    // ⛔ AND NO CARD WAS PUT UP ON THE WAY OUT. A NO CONTEST readout is the
    // presentation Jon asked to skip; asserting only the route would stay green
    // with the card flashing for four and a half seconds first.
    assert!(
        app.world()
            .resource::<ambition_platformer2d::presentation::HudReadouts>()
            .get(&ambition_demo_smash::SMASH_ANNOUNCE_HUD_SLOT.into())
            .is_none(),
        "exiting the match still announced a result, so the no-contest card is \
         still in the road out"
    );
    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::game_shell::ShellAbandonOffer>()
            .is_none(),
        "the offer outlived its match, so the select screen's own pause menu now \
         offers to exit a match that is not running"
    );
}

/// ⭐⭐ THE MATCH CLOCK DOES NOT START UNTIL THE CAST IS RELEASED (D212).
///
/// ⛔⛔ THE DEFECT THIS PINS: the timeout and the item cadence both read
/// `ActiveMatch::ticks_since_activation`, which counts from the tick the cast was
/// BUILT. Every second of "3, 2, 1" came off the clock the fighters were about
/// to play against, and each consumer patched around the ceremony its own way —
/// the timeout not at all, the spawner with a hand-written `elapsed == 0`.
///
/// ⭐ THIS IS THE PRODUCTION PATH FOR THE CEREMONY HALF, and it lives here
/// rather than beside the clock's other tests because `PreparedMatch` has no
/// constructor outside `prepare_match`: a unit fixture could only get a
/// countdown by having one added to a production type. A real match has a real
/// one.
#[test]
fn the_match_clock_does_not_start_until_the_cast_is_released() {
    use ambition_platformer2d::versus_match::live_match_clock::LiveMatchTicks;

    let mut app = open_the_lobby();
    pick_and_start(&mut app, PREPARED_FIGHTER);

    // Step until the cast is BUILT — the point the old reading started counting
    // from — and check the ceremony is genuinely still running, or the
    // assertion below is about nothing.
    let mut held = 0usize;
    for _ in 0..600 {
        app.update();
        held = {
            let world = app.world_mut();
            let mut q = world.query_filtered::<
                &ambition_platformer2d::versus_match::MatchSeat,
                With<ambition_platformer2d::characters::control::ControlHolds>,
            >();
            q.iter(world).count()
        };
        if held > 0 {
            break;
        }
    }
    assert!(
        held > 0,
        "no fighter was ever held by an opening ceremony, so this match has none \
         and the test cannot see one excluded"
    );

    let counted = |app: &App| {
        let active = app
            .world()
            .get_resource::<ambition_platformer2d::versus_match::ActiveMatch>()
            .cloned()
            .expect("a match is live");
        app.world().resource::<LiveMatchTicks>().of(&active)
    };

    // ⭐ THE CEREMONY RUNS AND THE CLOCK DOES NOT. Ticks are passing — the cast
    // exists, the world is moving — and none of them are match time.
    //
    // ⛔ ASKED WHILE THE HOLD IS ON, not for a fixed twenty frames. Twenty was a
    // number that fit inside a three-second ceremony, so it silently encoded the
    // ceremony's LENGTH into a test about what the clock does DURING one; the
    // moment the ceremony got shorter the window outlasted it and the failure
    // read as "the countdown came off the clock" when nothing of the sort had
    // happened. The condition is the hold, and the hold is observable.
    let mut held_frames = 0;
    for _ in 0..600 {
        let still_held = {
            let world = app.world_mut();
            let mut q = world.query_filtered::<
                &ambition_platformer2d::versus_match::MatchSeat,
                With<ambition_platformer2d::characters::control::ControlHolds>,
            >();
            q.iter(world).count() > 0
        };
        if !still_held {
            break;
        }
        held_frames += 1;
        assert_eq!(
            counted(&app),
            0,
            "the opening countdown came off the match clock, so a match with a \
             ceremony starts already spent"
        );
        app.update();
    }
    assert!(
        held_frames > 0,
        "the hold was already off before a single frame of the ceremony was \
         observed, so nothing above measured the clock during one"
    );

    wait_for_the_round_to_go_live(&mut app);
    for _ in 0..30 {
        app.update();
    }
    assert!(
        counted(&app) > 0,
        "the clock never started, so this match can never time out"
    );
}

/// ⭐⭐ AND THE ROW IS WITHDRAWN THE MOMENT THE MATCH SETTLES (D211).
///
/// The GPT 5.6 correction pass: withdraw `Exit Match` once
/// `StocksMatchSettled::settled(active)`. A decided match is STILL ACTIVE — the
/// winner card is up and the return countdown is running — so `ActiveMatch`
/// alone cannot answer this, and the row stood for those four seconds offering
/// to stop something already stopped. Pressing it did nothing: the abandon
/// road's once-only latch discards a verdict for a match that already has one.
///
/// ⛔ THE ASSERTION HOLDS ALL THREE AT ONCE — still on the stage, `ActiveMatch`
/// still installed, offer gone. Drop either of the first two and this passes for
/// the wrong reason, because the offer is also withdrawn when the route changes
/// and when the match resource goes away, and both of those happen shortly
/// after.
#[test]
fn a_settled_match_withdraws_the_exit_row_while_the_winner_card_is_still_up() {
    let mut app = open_the_lobby();
    pick_and_start(&mut app, PREPARED_FIGHTER);
    wait_for_the_round_to_go_live(&mut app);
    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::game_shell::ShellAbandonOffer>()
            .is_some(),
        "a live match offered nothing to exit, so this test cannot see it withdrawn"
    );

    // Settle it by the engine's own match-level verb — the same one the row
    // itself writes — rather than by reaching into the settlement resource.
    let running = app
        .world()
        .get_resource::<ambition_platformer2d::versus_match::ActiveMatch>()
        .cloned()
        .expect("a live match");
    app.world_mut().insert_resource(
        ambition_platformer2d::runtime::stocks_match::MatchAbandonRequest::stop(&running),
    );
    app.update();
    app.update();

    let active = app
        .world()
        .get_resource::<ambition_platformer2d::versus_match::ActiveMatch>()
        .cloned();
    assert!(
        active.is_some(),
        "the match resource was gone already, so this frame proves nothing about \
         withdrawing on SETTLEMENT"
    );
    assert_eq!(
        active_route(&app).as_deref(),
        Some(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE),
        "the route changed already, so this frame proves nothing about \
         withdrawing on SETTLEMENT"
    );
    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::versus_match::StocksMatchSettled>()
            .is_some_and(|settled| settled
                .settled(active.as_ref().expect("checked just above"))),
        "the match did not settle, so the condition under test never became true"
    );

    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::game_shell::ShellAbandonOffer>()
            .is_none(),
        "the match is over and the pause menu still offers to exit it — a row \
         whose press the abandon latch discards"
    );
}

/// Open the lobby from the title screen.
pub(crate) fn open_the_lobby() -> App {
    let mut app = shell_host_app();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");
    app
}

/// A fighter this host has REGISTERED, so seating can build one.
const PREPARED_FIGHTER: &str = "player_robot_v3";

/// A second registered fighter for tests that must distinguish seat ordering.
const OTHER_PREPARED_FIGHTER: &str = ambition_demo_smash::SMASH_GEORGE_BOOUL;

/// A CPU in an earlier slot than the person.
///
/// The invariant: seat ORDER cannot decide whether a match starts. Every
/// seat is built the same way from the same prepared plan, so which card holds
/// the person is a detail of the lobby and nothing else.
///
/// Seating ADOPTED the primary player's existing body for a human seat and refused until that body
/// already wore the picked fighter; `dress_the_primary_player_as_their_own_pick` dressed it as
/// `participants.first()` rather than as the participant bound to primary input. A CPU first meant
/// the body wore the CPU's fighter, the human seat waited for a costume it would never be given,
/// and one seat waiting meant no seat was built — the resolve pass returned from the whole
/// system.
///
/// What survives is the requirement, which no longer depends on any of those mechanisms.
#[test]
fn a_cpu_ordered_before_the_person_still_starts_the_match() {
    let mut app = open_the_lobby();
    cycle_role(&mut app, 0, 2); // Absent → Controller → CPU, freeing the source
    cycle_role(&mut app, 1, 1); // …which the person then takes
                                // Different fighter IDs make seat ordering observable.
    pick_fighter(&mut app, 0, OTHER_PREPARED_FIGHTER);
    pick_fighter(&mut app, 1, PREPARED_FIGHTER);

    assert_eq!(
        start_and_report(&mut app),
        MatchStart::Activated { seats: 2 },
        "a lobby whose first card is a CPU did not seat both fighters, so seat \
         ORDER is deciding whether a match starts"
    );
}

/// A refusal the ENGINE produced reaches the PERSON who chose the roster.
///
/// Nothing displayed it.
///
/// the refusal is INSERTED here rather than provoked through the grid, and
/// that is deliberate. Provoking it needs an id the composition cannot seat,
/// and the grid now filters to exactly the ids it CAN seat — so the only honest
/// way to reach this arm through the UI is to break the filter, which would
/// make the test a test of the filter. What is being pinned is the BINDING: a
/// standing refusal is on screen, in the player's words, instead of "Ready".
/// The refusal's own content is pinned where it can never go vacuous:
/// `prepared_match::tests::an_unbuildable_character_is_refused_by_name`, which
/// names an id no composition will ever register.
///
/// its host-level twin is DELETED, and the deletion is the point. That
/// test picked `npc_emmy_noether` — a portrait the grid drew and seating could not
/// build — and its own doc said it would go vacuous the day the Hall cast was
/// registered. That day came: Noether is in the registered cast, the grid filters
/// on the prepared registry, and the test had become a check that a working
/// thing works. A reproduction that content repaired is history, not coverage.
#[test]
fn a_preparation_refusal_is_shown_instead_of_ready() {
    use ambition_platformer2d::versus_match::{MatchPreparationProblems, RosterProblem};

    let mut app = open_the_lobby();
    cycle_role(&mut app, 0, 2);
    cycle_role(&mut app, 1, 2);
    pick_fighter(&mut app, 0, PREPARED_FIGHTER);
    pick_fighter(&mut app, 1, OTHER_PREPARED_FIGHTER);
    settle(&mut app);

    let prompt = |app: &mut App| -> Vec<String> {
        let world = app.world_mut();
        let mut q = world.query_filtered::<&bevy::prelude::Text, bevy::prelude::With<
            ambition_demo_smash::select_screen::SelectPrompt,
        >>();
        q.iter(world).map(|text| text.0.clone()).collect()
    };
    let before = prompt(&mut app);
    assert!(
        !before.is_empty(),
        "the select screen draws no prompt at all, so this measures nothing"
    );
    assert!(
        before.iter().all(|line| !line.contains("cannot start")),
        "the screen is already refusing before anything refused: {before:?}"
    );

    app.world_mut().insert_resource(MatchPreparationProblems {
        problems: vec![RosterProblem {
            seat: 1,
            detail: "asks for a character this composition cannot build".to_string(),
        }],
    });
    settle(&mut app);

    let after = prompt(&mut app);
    assert!(
        after
            .iter()
            .any(|line| line.contains("cannot start") && line.contains("cannot build")),
        "preparation refused the roster and the screen never said so. It read \
         {after:?} — a permanent failure presenting as a wait, which is the \
         exact shape this landing exists to remove."
    );
}

/// THE SECOND MATCH OF A SESSION MUST ALSO BE A MATCH.
///
/// *"a fresh restart and then player vs cpu works, but the next match does
/// not work … there is some bad global state, we need to be careful about this,
/// over-relying on global state has happened several times."* What he sees is
/// fighters standing still in the air with the menu still responding — so the
/// bodies are built and something that should be driving them is not.
///
/// `coming_back_to_the_select_screen_offers_a_fresh_match` was green over
/// this the whole time, and the reason is the exact trap this repo keeps
/// falling into: it asserts the screen is RESET — the roster gone, the slots
/// empty, START not still asked for — and every one of those is a PRESENCE
/// check. A second match that opens and then never moves satisfies all of them.
/// Only an assertion about MOTION catches it.
///
/// So this drives the whole cycle a person drives: decide a match, watch it
/// move, quit to the title, decide another, and watch THAT move.
#[test]
fn a_second_match_in_the_same_session_still_fights() {
    let mut app =
        ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));
    for _ in 0..ambition_app::app::shared_host_startup_ticks(app.world_mut()) * 2 {
        app.update();
    }
    settle(&mut app);

    let run_a_match = |app: &mut App, which: &str| {
        if active_route(app).as_deref() != Some(ambition_demo_smash::SMASH_SELECT_ROUTE) {
            launch_row(app, "Smash Siblings");
            settle(app);
        }
        decide_a_solo_match(app);
        settle(app);
        ambition_app::app::readiness::step_until_ready(app, ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)
            .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_demo_smash::SMASH_GAMEPLAY_ROUTE));
        assert_eq!(
            active_route(app).as_deref(),
            Some(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE),
            "{which} match never reached the stage"
        );
        for _ in 0..90 {
            app.update();
        }
        let seats = seat_positions(app);
        assert_eq!(
            seats.len(),
            2,
            "{which} match seated {} fighters, not two",
            seats.len()
        );
        let start = seats;
        for _ in 0..300 {
            app.update();
        }
        let moved: f32 = seat_positions(app)
            .iter()
            .zip(&start)
            .map(|(now, then)| (now - then).abs())
            .fold(0.0, f32::max);
        moved
    };

    let first = run_a_match(&mut app, "the first");
    assert!(
        first > 1.0,
        "even the FIRST match's fighters never moved ({first:.2}px), so this \
         fixture is measuring something other than what Jon reported"
    );

    // BACK TO THE SELECT SCREEN, not the title: that is the shorter loop a
    // person actually takes between matches, and the one the existing
    // `coming_back_to_the_select_screen_offers_a_fresh_match` stops at.
    app.world_mut().write_message(ShellCommand::GoTo(
        ambition_platformer2d::game_shell::ShellRouteId::new(
            ambition_demo_smash::SMASH_SELECT_ROUTE,
        ),
    ));
    settle(&mut app);

    let second = run_a_match(&mut app, "the second");
    assert!(
        second > 1.0,
        "the SECOND match of the session seated two fighters and they never \
         moved ({second:.2}px against the first match's {first:.2}px). The \
         bodies exist and nothing drives them — state from the first match \
         outlived it."
    );

    // Exercise both in-experience retirement and full launcher exit.
    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    let third = run_a_match(&mut app, "the third, after quitting to the title");
    assert!(
        third > 1.0,
        "a match started after quitting to the title seated two fighters and \
         they never moved ({third:.2}px)"
    );
}

/// Quitting a paused match must restore global mode and clock state before the
/// next session. The test exits through the bare title command, starts a CPU-only
/// match with no primary player to repair time state, and requires its fighters
/// to move.
#[test]
fn quitting_a_paused_match_to_the_title_does_not_freeze_the_next_one() {
    let mut app =
        ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));
    app.world_mut()
        .spawn(bevy::input::gamepad::Gamepad::default());
    for _ in 0..ambition_app::app::shared_host_startup_ticks(app.world_mut()) * 2 {
        app.update();
    }
    settle(&mut app);

    // This fixture only asks for one local human. The keyboard/source-zero
    // drives that card; the second card is deliberately CPU.
    fn set_role(app: &mut App, slot: usize, want_person: bool) {
        for _ in 0..4 {
            let seated = matches!(
                app.world().resource::<SmashSelect>().slot(slot).occupant,
                SlotOccupant::Controller { .. }
            );
            let is_cpu = matches!(
                app.world().resource::<SmashSelect>().slot(slot).occupant,
                SlotOccupant::Cpu
            );
            if (want_person && seated) || (!want_person && is_cpu) {
                return;
            }
            cycle_role(app, slot, 1);
        }
        panic!(
            "slot {slot} would not take {} — it reads {:?}",
            if want_person { "a person" } else { "a CPU" },
            app.world().resource::<SmashSelect>().slot(slot).occupant
        );
    }

    // (how far the SIMULATION moved a fighter, how far its SPRITE moved, how
    // many of the seats were drawn at all)
    let run_a_match = |app: &mut App, which: &str, channels: usize| -> (f32, f32, usize) {
        if active_route(app).as_deref() != Some(ambition_demo_smash::SMASH_SELECT_ROUTE) {
            launch_row(app, "Smash Siblings");
            settle(app);
        }
        set_role(app, 0, channels >= 1);
        set_role(app, 1, false);
        pick_fighter(app, 0, PREPARED_FIGHTER);
        pick_fighter(app, 1, OTHER_PREPARED_FIGHTER);
        let layout = screen(app);
        click(app, layout.start_button());
        ambition_app::app::readiness::step_until_ready(app, ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)
            .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_demo_smash::SMASH_GAMEPLAY_ROUTE));
        assert_eq!(
            active_route(app).as_deref(),
            Some(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE),
            "{which} never reached the stage"
        );
        for _ in 0..90 {
            app.update();
        }
        let start = seat_positions(app);
        assert_eq!(start.len(), 2, "{which} seated {} fighters", start.len());
        let drawn_before = drawn_seat_positions(app);
        for _ in 0..300 {
            app.update();
        }
        let simulated = seat_positions(app)
            .iter()
            .zip(&start)
            .map(|(now, then)| (now - then).abs())
            .fold(0.0, f32::max);
        let drawn_after = drawn_seat_positions(app);
        (
            simulated,
            travel(&drawn_before, &drawn_after),
            drawn_after.len(),
        )
    };

    let (person_sim, person_drawn, person_sprites) =
        run_a_match(&mut app, "the person-versus-CPU match", 1);
    assert!(
        person_sim > 1.0 && person_drawn > 1.0 && person_sprites == 2,
        "even the FIRST match did not move ({person_sim:.2}px simulated, \
         {person_drawn:.2}px drawn across {person_sprites} sprites), so this \
         fixture is measuring something other than what Jon reported"
    );

    // MID-MATCH, AND PAUSED — which is how a person reaches "Quit to Title"
    // at all: the row only exists on the pause menu.
    //
    // The route reached the launcher, the resource census came back CLEAN, and the world was
    // still stopped — so the next match built its fighters, seated them, framed them, and never
    // advanced a tick. *"the characters are just stuck in air"*, with a menu that still
    // answered, because menus do not run on sim time.
    //
    // Asserting through the writer that already got it right would pin the fix and leave the gap.
    // This is the F10 path, and the in-world system menu's, and the scripted sweep's.
    {
        use ambition_platformer2d::platformer::schedule::GameMode;
        app.world_mut()
            .resource_mut::<bevy::state::state::NextState<GameMode>>()
            .set(GameMode::Paused);
        settle(&mut app);
        assert_eq!(
            app.world()
                .resource::<bevy::state::state::State<GameMode>>()
                .get(),
            &GameMode::Paused,
            "the match did not pause, so quitting from a paused match is not \
             what this test is about to do"
        );
    }
    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    {
        use ambition_platformer2d::platformer::schedule::GameMode;
        assert_eq!(
            app.world()
                .resource::<bevy::state::state::State<GameMode>>()
                .get(),
            &GameMode::Playing,
            "the session was retired and the world is still stopped. A mode that \
             stops the world describes a LIVE session; there is no session"
        );
    }

    let (cpu_sim, cpu_drawn, cpu_sprites) =
        run_a_match(&mut app, "the CPU-versus-CPU match after it", 0);
    assert!(
        cpu_sim > 1.0,
        "a CPU-versus-CPU match started after quitting a person's match seated \
         two fighters and the SIMULATION never moved them ({cpu_sim:.2}px, \
         against the first match's {person_sim:.2}px)."
    );
    // The two measurements are one assertion only if presentation cannot fail on its own, and in
    // this repo it can and does, silently.
    assert_eq!(
        cpu_sprites, 2,
        "the second match's fighters are simulating and {cpu_sprites} of them \
         are DRAWN. A stage nobody can see is the same defect as a stage that \
         does not move."
    );
    assert!(
        cpu_drawn > 1.0,
        "the second match's fighters moved {cpu_sim:.2}px in the simulation and \
         their sprites moved {cpu_drawn:.2}px. The world is advancing and the \
         picture of it is not — which is what a person calls a freeze."
    );
}

/// Where each seat's sprite is DRAWN, by the body id the match gave it.
///
/// not `seat_positions`, and the difference is the whole point. That
/// reads `BodyKinematics` — the simulation's own answer. This reads the entity
/// the renderer spawned for the same body, which is the only thing a person
/// ever sees. A match can pass the first and fail the second.
fn drawn_seat_positions(app: &mut App) -> Vec<(String, Vec2)> {
    let world = app.world_mut();
    let mut q = world.query::<(
        &ambition_platformer2d::render::rendering::FeatureVisual,
        &GlobalTransform,
    )>();
    let mut rows: Vec<(String, Vec2)> = q
        .iter(world)
        .filter(|(visual, _)| visual.id.contains("#seat"))
        .map(|(visual, at)| (visual.id.clone(), at.translation().truncate()))
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows
}

/// The furthest any one sprite moved between two readings, matched by id.
///
/// A sprite that was DESPAWNED and rebuilt somewhere else is not travel, so
/// only ids present in both readings count.
fn travel(before: &[(String, Vec2)], after: &[(String, Vec2)]) -> f32 {
    after
        .iter()
        .filter_map(|(id, now)| {
            before
                .iter()
                .find(|(was, _)| was == id)
                .map(|(_, then)| now.distance(*then))
        })
        .fold(0.0, f32::max)
}

/// A MATCH THAT HAS JUST ENDED IN A DRAW MUST NOT RESTART ITSELF.
///
/// In a platform fighter that is simply false. `take_eliminated_fighters_out_of_play` DESPAWNS
/// an eliminated fighter, and a simultaneous final-stock ring-out is a supported draw — so a
/// match that has legitimately just finished sits at `ActiveMatch = current`, zero seats, for
/// the whole 4.5 seconds the winner card is up. Activation fell through and rebuilt the entire
/// prepared cast with fresh stocks, underneath the announcement.
///
/// the KO is injected, for the reason `stocks.rs` gives at length: earning
/// a simultaneous final-stock ring-out from two CPUs is a test of the arena, not
/// of this seam. Everything else here is real — a real lobby, a real prepared
/// plan, a real session, real seated bodies, the real elimination and despawn.
/// The stocks are set to one because that is the state a last stock IS.
#[test]
fn a_draw_does_not_rebuild_the_cast_it_just_finished() {
    use ambition_platformer2d::combat::components::FighterStocks;
    use ambition_platformer2d::combat::stocks::{BodyKnockedOut, StocksMatchDecided};

    let mut app = open_the_lobby();
    cycle_role(&mut app, 0, 2);
    cycle_role(&mut app, 1, 2);
    pick_fighter(&mut app, 0, PREPARED_FIGHTER);
    pick_fighter(&mut app, 1, OTHER_PREPARED_FIGHTER);
    assert_eq!(
        start_and_report(&mut app),
        MatchStart::Activated { seats: 2 },
        "the fixture never got a live two-seat match to finish"
    );

    // Down to the last stock apiece.
    let bodies: Vec<Entity> = {
        let world = app.world_mut();
        let mut q =
            world.query_filtered::<Entity, With<ambition_platformer2d::versus_match::MatchSeat>>();
        q.iter(world).collect()
    };
    assert_eq!(
        bodies.len(),
        2,
        "expected two seated fighters to finish off"
    );
    for body in &bodies {
        app.world_mut()
            .entity_mut(*body)
            .insert(FighterStocks::new(1));
    }

    // BOTH, in the same frame: the double ring-out that is a draw.
    for body in &bodies {
        app.world_mut()
            .resource_mut::<Messages<BodyKnockedOut>>()
            .write(BodyKnockedOut {
                body: *body,
                cause: ambition_platformer2d::combat::HitSource::LeftTheWorld,
            });
    }
    // ONE update, then read: the decision lands on the very first tick and a
    // Bevy message is gone two frames later. A cursor opened after settling
    // would report an empty buffer and read as "the draw never happened".
    app.update();
    {
        let messages = app.world().resource::<Messages<StocksMatchDecided>>();
        let mut cursor = messages.get_cursor();
        let decided: Vec<_> = cursor.read(messages).cloned().collect();
        assert_eq!(
            decided.len(),
            1,
            "the double knockout did not end the match, so what follows would be \
             measuring an ordinary live match"
        );
        assert_eq!(
            decided[0].outcome,
            ambition_platformer2d::actor::MatchVerdict::Draw,
            "a simultaneous final-stock ring-out was not a draw"
        );
    }
    // A stocks verdict names the match it is about, so the honest question is whether the one
    // that is running has been decided.
    assert!(
        ambition_platformer2d::versus_match::the_live_match_is_settled(
            app.world()
        ),
        "the ruleset does not consider this match settled"
    );

    let seats_after_the_draw = seat_positions(&mut app).len();
    assert_eq!(
        seats_after_the_draw, 0,
        "the eliminated fighters were not despawned, so this test is not in the \
         state it is about — zero seats with a live receipt is the whole premise"
    );

    // AND NOW THE FRAMES THE WINNER CARD IS UP FOR. Two seconds, well
    // inside the 4.5 the announcement stands, and every one of them a tick on
    // which activation runs and asks whether it has work to do.
    for _ in 0..120 {
        app.update();
    }

    let world = app.world_mut();
    let mut seats = world.query::<&ambition_platformer2d::versus_match::MatchSeat>();
    let rebuilt = seats.iter(world).count();
    assert_eq!(
        rebuilt, 0,
        "{rebuilt} fighters came back after the match they were in ended in a \
         draw. The winner card is still on screen and a fresh cast with full \
         stocks is fighting underneath it: activation read 'no bodies' as 'no \
         match' and rebuilt the plan it had already built."
    );
    assert!(
        world
            .get_resource::<ambition_platformer2d::versus_match::ActiveMatch>()
            .is_some(),
        "the finished match's receipt is gone, so nothing can tell the ruleset \
         which match it just decided"
    );
}

/// A phone can work this lobby: the prompt says a surface owns the screen,
/// and it says so in the screen's own words.
///
/// The touch overlay reads exactly this resource to decide what is drawn and
/// what is tappable. `ControlContextKind::Empty` hides the move stick AND the
/// confirm buttons — and a hidden node takes no drags — so on `Empty` the only
/// live controls are Menu and Back, and a screen steered by a cursor cannot be
/// worked at all.
///
/// both halves, because they have different owners and either can regress
/// alone. The context comes from smash's capturing `SELECT_CONTEXT` claim
/// (`declare_the_select_input_context`); the verb comes from its published
/// `UiCue` (`publish_the_select_ui_cue`). Dropping the claim gives `Empty`;
/// dropping the cue leaves the generic "Select" — which is why this asserts the
/// specific verb rather than merely that some verb exists.
#[test]
fn the_smash_lobby_hands_a_touch_screen_a_live_prompt() {
    use ambition_platformer2d::input::{SeatInputContexts, SELECT_CONTEXT};
    use ambition_platformer2d::sim_view::{ControlContextKind, ControlPrompt};

    let app = open_the_lobby();
    assert_eq!(
        active_route(&app).as_deref(),
        Some("smash_select"),
        "the launcher row opens character select"
    );
    assert_eq!(
        app.world()
            .resource::<SeatInputContexts>()
            .primary()
            .owner(),
        Some(SELECT_CONTEXT),
        "the screen claims the seat, so nothing else is arbitrating these presses"
    );

    let prompt = app.world().resource::<ControlPrompt>();
    assert_eq!(
        prompt.context,
        ControlContextKind::Menu,
        "`Empty` here would hide the stick and the confirm buttons, leaving a \
         phone with no way to move the cursor"
    );
    assert_eq!(
        prompt.menu_confirm.as_deref(),
        Some("Choose"),
        "the lobby's own verb, not the generic fallback — a `Select` here means \
         the cue never reached the prompt"
    );
}

/// THE COORDINATES `capture_scene` DOCUMENTS STILL SEAT A MATCH.
///
/// It is not: [`click`] is `SelectCursors::seat_mut(0).move_to(rect.center())` and THEN
/// `tap(Enter)`, and the POSITION is the load-bearing half. A key is an edge with no position,
/// so the tool's `Enter` fired wherever the cursor already sat, all four slots stayed `NOT
/// PLAYING`, and every `--route smash_gameplay` capture for days photographed an empty stage —
/// which is why no Smash change had ever been looked at.
///
/// so the tool grew the one step that carries a position: `touch:XxY`,
/// two real `TouchInput` messages down the phone road. This is the guard on
/// the literal numbers its doc block prints. They are literals on purpose —
/// re-deriving them here would pin the LAYOUT, which `layout::tests` already
/// does, and would agree with a stale doc forever.
///
/// the whole road, not the arithmetic: a finger through this host's real
/// input stack, ending in a `MatchParticipantRoster` of two CPUs on two
/// fighters that each AUTHOR A REPERTOIRE — which is the state a watcher has to
/// be able to photograph to answer "do the two kits behave differently at all".
#[test]
fn the_capture_tools_documented_taps_seat_two_cpus_on_two_fighters() {
    use ambition_demo_smash::select::SlotPick;
    use bevy::input::touch::{TouchInput, TouchPhase};

    // The `--press touch:...` list in `capture_scene`'s header, in order.
    const ROLE_BUTTON_0: Vec2 = Vec2::new(167.0, 523.0);
    const ROLE_BUTTON_1: Vec2 = Vec2::new(482.0, 523.0);
    // ⛔⛔ AND THE FIRST ONE HAD DRIFTED AGAIN — measured 2026-08-26, and the
    // check below is why nobody saw it. `PORTRAIT_A` was landing on grid CELL 0
    // (`player_robot_v3`), not cell 1, so the command this row exists to
    // document answered *"do the two AUTHORED kits read differently"* with the
    // wrong half of the pair. The assertion only said the two picks DIFFER, and
    // two wrong fighters differ perfectly well.
    //
    // ⭐ SO THE FIGHTERS ARE NAMED NOW, not just counted. A grid cell is a
    // POSITION and the roster behind it grows — appending a fighter moves cell
    // one — so a literal that is only checked for being ON the grid is a literal
    // that goes quietly wrong every time the cast changes.
    //
    // Re-derived from `SelectLayout::portrait` centres, not by eye. With 25
    // cells (since Fia) the grid is 5 x 5: cell 1 is (574.96, 96.0) and cell 4
    // is (770.08, 96.0).
    //
    // ⛔⛔ AND THEY MOVED AGAIN ON 2026-08-27, for a reason the last drift did
    // not have: `6a7517dc6` seated two more fighters, and 21 cells re-flow the
    // grid to SIX columns where 19 gave a different pitch. So the cells did not
    // shift along by one — every column moved, and the old points landed in the
    // GAPS between cells. Both taps missed, both tokens went home, and the picks
    // came back `[Random, Random]`. ⭐ The FIGHTERS are unchanged: George Booul
    // is still cell 1 and R. Badely still cell 4, which is exactly why
    // naming them rather than trusting the literals is what caught this.
    //
    // Moved again 2026-12-14, when Mallory and her forms joined the roster
    // (`5a5bb1ce0`) and the grid's pitch changed. George Booul is still cell
    // 1, at (542.44, 96.0), and R. Badely still cell 4, at (737.56, 96.0),
    // read from `SelectLayout::portrait`.
    const PORTRAIT_A: Vec2 = Vec2::new(542.0, 96.0);
    const PORTRAIT_B: Vec2 = Vec2::new(738.0, 96.0);
    /// The pair the documented capture is FOR: the demo's own authored fighter
    /// against Ambition's own. Named, because a cell index is not a character.
    const WANTED: [&str; 2] = ["smash_george_booul", "npc_pirate_admiral"];
    const START: Vec2 = Vec2::new(1191.0, 446.0);

    /// One tap of the glass, the way winit reports one: a `Started` and an
    /// `Ended` message a frame apart, folded by Bevy's own
    /// `touch_screen_input_system`. Nothing here writes `Touches`.
    fn glass_tap(app: &mut App, id: u64, at: Vec2) {
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            app.world_mut().write_message(TouchInput {
                phase,
                position: at,
                window: Entity::PLACEHOLDER,
                force: None,
                id,
            });
            app.update();
        }
        app.update();
    }

    let mut app = open_the_lobby();
    let layout = screen(&app);

    // Each documented point is still ON the widget it names. A layout change
    // that moved one would otherwise show up as a capture of the wrong screen.
    assert!(
        layout.role_button(0).contains(ROLE_BUTTON_0)
            && layout.role_button(1).contains(ROLE_BUTTON_1),
        "the documented role-button taps are off their buttons: {:?} / {:?}",
        layout.role_button(0),
        layout.role_button(1)
    );
    assert!(
        layout.start_button().contains(START),
        "the documented START tap is off the button: {:?}",
        layout.start_button()
    );

    let mut id = 0;
    let mut tap = |app: &mut App, at: Vec2| {
        id += 1;
        glass_tap(app, id, at);
    };
    // Twice each: the first press takes the only source as a CONTROLLER, the
    // second cycles it to CPU. Two CPUs is the match a capture wants — nobody
    // is holding a pad in front of a screenshot.
    tap(&mut app, ROLE_BUTTON_0);
    tap(&mut app, ROLE_BUTTON_0);
    tap(&mut app, ROLE_BUTTON_1);
    tap(&mut app, ROLE_BUTTON_1);
    assert_eq!(
        (
            app.world().resource::<SmashSelect>().slot(0).occupant,
            app.world().resource::<SmashSelect>().slot(1).occupant
        ),
        (SlotOccupant::Cpu, SlotOccupant::Cpu),
        "two taps a card did not reach CPU on both cards"
    );

    // Tokens are state-derived now: both CPUs begin on Random, offset there by
    // slot so they remain individually manipulable. Ask the live state where
    // they are instead of maintaining a second set of layout constants.
    let token_zero = placed_token(&app, 0).center();
    let token_one = placed_token(&app, 1).center();
    tap(&mut app, token_zero);
    tap(&mut app, PORTRAIT_A);
    tap(&mut app, token_one);
    tap(&mut app, PORTRAIT_B);

    let picks: Vec<Option<SlotPick>> = (0..2)
        .map(|slot| app.world().resource::<SmashSelect>().slot(slot).pick)
        .collect();

    assert!(
        matches!(picks[0], Some(SlotPick::Fighter(_)))
            && matches!(picks[1], Some(SlotPick::Fighter(_))),
        "a documented portrait tap chose no fighter: {picks:?} — a `Random` \
         here means the tap missed the grid and the token went home"
    );
    // ⭐⭐ WHICH fighters, not merely two of them. See `WANTED`.
    let chosen: Vec<String> = {
        let grid = app
            .world()
            .resource::<ambition_demo_smash::select::SmashRoster>();
        picks
            .iter()
            .map(|pick| match pick {
                Some(SlotPick::Fighter(cell)) => grid
                    .ids()
                    .nth(*cell)
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("<cell {cell} is off the grid>")),
                other => format!("{other:?}"),
            })
            .collect()
    };
    assert_eq!(
        chosen,
        WANTED.map(str::to_string).to_vec(),
        "the documented taps seat {chosen:?}, and the capture they document is \
         supposed to put the demo's authored fighter beside Ambition's. A grid \
         cell is a POSITION: appending a fighter moves cell one, so these \
         literals go wrong every time the cast changes and only naming the \
         characters catches it"
    );

    tap(&mut app, START);
    settle(&mut app);

    let roster = app
        .world()
        .get_resource::<ambition_platformer2d::actor::MatchParticipantRoster>()
        .expect("the documented tap sequence never started a match")
        .clone();
    assert_eq!(roster.participants.len(), 2, "{roster:?}");
    assert!(
        roster
            .participants
            .iter()
            .all(|seat| seat.controller.brain_profile().is_some()),
        "a seat the screen made a CPU arrived as a human, so the capture \
         photographs a fighter nobody is driving"
    );

    // AND THE CLAIM THAT SURVIVES A ROSTER REORDER: both seats wear a
    // fighter that AUTHORS ITS OWN MOVE TIMELINES.
    //
    // Every reorder of `SMASH_ROSTER` re-flows the grid under these two literal points, and
    // "different" stays true however far they slide: for months they sat on Sanic, whose repertoire
    // is the shared stand-in table, and the documented command kept answering this row's standing
    // product question with a body that has nothing to show.
    //
    // the property the command is FOR is not "two cells" but "two authored
    // kits", so that is what is asserted, against the same oracle
    // `smash_roster_movesets::every_fighters_growth_is_a_tuning_choice_and_never_a_unit_slip`
    // ratchets — `PreparedCharacterDefinition::authored_moveset`, the field the
    // stage actually reads. deliberately NOT two hard-coded ids: naming
    // `smash_george_booul` and `npc_pirate_admiral` here would pin WHICH
    // fighters, and the header's promise is about what a watcher can SEE, which
    // any two authored fighters keep. Reorder the roster and this fails with the
    // fighter it drifted onto; author a kit for Sanic and it goes on passing.
    let registry =
        app.world()
            .resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>();
    let seated: Vec<(String, bool)> = roster
        .participants
        .iter()
        .map(|seat| {
            let authored = registry
                .get(seat.character.as_str())
                .is_some_and(|definition| definition.authored_moveset.is_some());
            (seat.character.as_str().to_string(), authored)
        })
        .collect();
    // A vacuity guard on the oracle itself: an `authored_moveset` that had
    // silently become `None` for EVERYBODY would make the assertion below a
    // statement about a field nothing fills.
    //
    //  the guard asks the hazard directly instead: is the field FILLED for anybody?
    assert!(
        app.world()
            .resource::<ambition_demo_smash::select::SmashRoster>()
            .ids()
            .any(|id| registry
                .get(id)
                .is_some_and(|definition| definition.authored_moveset.is_some())),
        "no fighter on the grid reports an authored moveset, so the check below \
         is a statement about a field nothing fills"
    );
    assert!(
        seated.iter().all(|(_, authored)| *authored),
        "a documented portrait tap seated a fighter with NO authored moveset: \
         {seated:?}. The grid re-flowed under these literal points and the \
         command in `capture_scene`'s header now photographs the generic floor \
         — which is exactly how this row's product question got answered wrong \
         twice. Re-derive the two portrait points from `SelectLayout::portrait` \
         for the cells the authored fighters now occupy, and fix the header."
    );
    assert_ne!(
        seated[0].0, seated[1].0,
        "both documented portrait taps landed on the SAME fighter, so the \
         capture cannot show two kits side by side"
    );
}

/// Fighters from different home games must use this match's common health pool
/// when reporting damage percent. The test applies the same damage through the
/// real channel to fighters with different authored home-game health scales and
/// requires equal percent readings.
#[test]
fn a_fighter_from_another_game_reads_its_percent_against_this_stages_pool() {
    use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};

    // The grid seats Tall Mary-O rather than the short form.
    const CROSSOVER: &str = "mary_o_tall";
    // Use a native fighter with a different home-game health scale.
    const NATIVE: &str = "player_robot_v3";

    let mut app = shell_host_app();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");
    settle(&mut app);

    // THE POISON, and without it the assertion below is unfalsifiable.
    // The two characters have to really arrive at this stage carrying different
    // pools, or "both seats agree" would also be true of a build that had
    // stopped reading authored vitals at all.
    let authored = |app: &App, id: &str| -> Option<i32> {
        app.world()
            .resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>()
            .get(id)
            .expect("this stage cannot seat a character it has not prepared")
            .vitals
            .max_health
    };
    let crossover_pool = authored(&app, CROSSOVER);
    let native_pool = authored(&app, NATIVE);
    assert_ne!(
        crossover_pool, native_pool,
        "{CROSSOVER} and {NATIVE} author the same pool now, so this test can no \
         longer tell a levelled match from an unlevelled one. Pick two \
         characters whose home games disagree, or delete this test with the \
         defect it guards."
    );
    assert_eq!(
        crossover_pool,
        Some(1),
        "{CROSSOVER} is a one-hit-kill platformer protagonist and its own game \
         says so; if that changed, this test is measuring a different world"
    );
    assert_eq!(
        native_pool,
        Some(60),
        "{NATIVE} is supposed to bring a real authored pool of its own, so the \
         two characters disagree by a factor of sixty before the match speaks"
    );

    let roster = app
        .world()
        .resource::<ambition_demo_smash::select::SmashRoster>()
        .0
        .clone();
    let portrait_of = |id: &str| {
        roster
            .iter()
            .position(|entry| entry == id)
            .unwrap_or_else(|| panic!("{id} is not on the assembled grid: {roster:?}"))
    };

    let layout = screen(&app);
    click(&mut app, layout.role_button(0));
    click(&mut app, layout.role_button(1));
    for (slot, character) in [(0usize, CROSSOVER), (1, NATIVE)] {
        let token = placed_token(&app, slot);
        click(&mut app, token);
        click(
            &mut app,
            layout
                .portrait(portrait_of(character))
                .expect("an authored portrait"),
        );
    }
    click(&mut app, layout.start_button());
    // Past the 3-2-1 opening hold, so nothing below is refused for being held.
    wait_for_the_round_to_go_live(&mut app);

    let seated = |app: &mut App| -> Vec<(String, Entity, i32, i32, f32)> {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &CharacterForm, &BodyHealth)>();
        let mut rows: Vec<(String, Entity, i32, i32, f32)> = q
            .iter(world)
            .map(|(entity, worn, health)| {
                (
                    worn.id().to_string(),
                    entity,
                    health.max(),
                    health.damage_taken(),
                    health.damage_percent(),
                )
            })
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        rows
    };

    let bodies = seated(&mut app);
    assert_eq!(
        bodies.len(),
        2,
        "the screen has to seat both fighters or nothing below measures anything: \
         {bodies:?}"
    );
    let pools: Vec<i32> = bodies.iter().map(|(_, _, max, ..)| *max).collect();
    assert_eq!(
        pools,
        vec![
            ambition_demo_smash::smash_percent_reference(&ambition_demo_smash::smash_pack::PACK.prepared()),
            ambition_demo_smash::smash_percent_reference(&ambition_demo_smash::smash_pack::PACK.prepared())
        ],
        "two seats in one match are being read against two different hundreds: \
         {bodies:?}"
    );

    // The SAME damage at each of them, down the real channel.
    //
    // That is the mechanic working; it just makes a one-shot injection a coin flip. Each
    // attempt is the original test — the same hit at each body, four frames to resolve — and
    // the loop stops as soon as both have registered one.
    const BITE: i32 = 20;
    let mut after = bodies.clone();
    for _ in 0..12 {
        bite_both(&mut app, &bodies, BITE);
        after = seated(&mut app);
        if after.iter().all(|(_, _, _, taken, _)| *taken >= BITE) {
            break;
        }
        // Let any evade window and its endlag expire before trying again.
        for _ in 0..30 {
            app.update();
        }
    }
    for (id, _, _, taken, _) in &after {
        assert!(
            *taken >= BITE,
            "the hit never reached {id} in twelve attempts, so this test \
             measures nothing: {after:?}"
        );
    }
    fn bite_both(app: &mut App, bodies: &[(String, Entity, i32, i32, f32)], bite: i32) {
        for (_, body, ..) in bodies {
            let at = app
                .world()
                .get::<ambition_platformer2d::actor::BodyKinematics>(*body)
                .expect("a seated fighter has a body")
                .pos;
            let volume: ambition_platformer2d::engine_core::CombatVolume =
                ambition_platformer2d::engine_core::Aabb::new(
                    at,
                    ambition_platformer2d::engine_core::Vec2::new(40.0, 40.0),
                )
                .into();
            app.world_mut()
                .write_message(ambition_platformer2d::combat::events::HitEvent { status: None,
                    origin: None,
                    properties: Default::default(),
                    contact: None,
                    pieces: Vec::new(),
                    strike_sfx: None,
                    volume,
                    damage: bite,
                    source: ambition_platformer2d::combat::events::HitSource::Melee,
                    attacker: None,
                    room: None,
                    target: ambition_platformer2d::combat::events::HitTarget::Body(*body),
                    mode: ambition_platformer2d::combat::events::HitMode::Knockback,
                    knockback: None,
                    ignored_targets: Vec::new(),
                                    attacker_move_instance: None,
                });
        }
        for _ in 0..4 {
            app.update();
        }
    }
    // WHAT ONE POINT OF DAMAGE READS AS, per fighter. Compared as a scale
    // rather than as a total, because these two are in a live match and the
    // brains land their own hits — what must agree is the exchange rate, not the
    // running score. Before the match declared its own pool this was 1.0 for
    // Mary-O (a point of damage is a whole meter) and 0.01 for George.
    let scale = |(id, _, _, taken, pct): &(String, Entity, i32, i32, f32)| {
        assert!(
            *taken > 0,
            "{id} has taken no damage, so its scale is undefined"
        );
        *pct / *taken as f32
    };
    let crossover_scale = scale(&after[0]);
    let native_scale = scale(&after[1]);
    assert!(
        (crossover_scale - native_scale).abs() < 1e-6,
        "one point of damage reads as {crossover_scale} on {} and {native_scale} \
         on {} — a fighter's HOME GAME is still sizing its meter: {after:?}",
        after[0].0,
        after[1].0
    );
    let declared = 1.0 / ambition_demo_smash::smash_percent_reference(&ambition_demo_smash::smash_pack::PACK.prepared()) as f32;
    assert!(
        (crossover_scale - declared).abs() < 1e-6,
        "both fighters agree, and they agree on the wrong number: this stage \
         declares {} as a full meter, so a point of damage is {declared} of one, \
         not {crossover_scale}",
        ambition_demo_smash::smash_percent_reference(&ambition_demo_smash::smash_pack::PACK.prepared())
    );
}

// ─── — Shield is its OWN action, not a flavour of Special ───────
//
// participant control/action. Shield input -> can hold/release shield. Special
// input -> activates authored special behavior. One cannot accidentally
// masquerade as the other."*
//
// Every case below drives the SHIPPED keyboard preset (`arrows_zxc`) through the
// host's real participant chain: `E` is the shield key and `G` is the special
// key on that preset. Reading them off the preset rather than naming a device
// would test a table; pressing them is what tests the game.

/// The shield key on the default keyboard preset (`arrows_zxc`).
const SHIELD_KEY: KeyCode = KeyCode::KeyE;
/// The special key on the same preset — deliberately a DIFFERENT physical key,
/// which is what makes the two masquerade cases below separable at all.
const SPECIAL_KEY: KeyCode = KeyCode::KeyG;

/// Seat a person (seat 0, on the keyboard) as `fighter` against one CPU, start
/// the match, and hand back the person's body once the opening hold is off.
fn a_person_fighting_as(fighter: &str) -> (App, Entity) {
    use ambition_platformer2d::versus_match::MatchSeat;

    let mut app = open_the_lobby();
    cycle_role(&mut app, 0, 1); // the person takes the only source (the keyboard)
    cycle_role(&mut app, 1, 1); // no source left, so: CPU
    pick_fighter(&mut app, 0, fighter);
    pick_fighter(&mut app, 1, PREPARED_FIGHTER);
    assert_eq!(
        start_and_report(&mut app),
        MatchStart::Activated { seats: 2 },
        "the lobby refused to start a person-versus-CPU match"
    );
    wait_for_the_round_to_go_live(&mut app);

    let body = {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &MatchSeat)>();
        let mut rows: Vec<(usize, Entity)> = q.iter(world).map(|(e, s)| (s.0, e)).collect();
        rows.sort_by_key(|(seat, _)| *seat);
        assert!(!rows.is_empty(), "a started match seated no fighter at all");
        rows[0].1
    };
    (app, body)
}

fn guard_is_up(app: &App, body: Entity) -> bool {
    app.world()
        .get::<ambition_platformer2d::engine_core::body_clusters::BodyShieldState>(body)
        .map(|shield| shield.active)
        .unwrap_or(false)
}

/// Run until `property` holds or the give-up ceiling expires; report whether it
/// ever held and how many updates it took.
///
/// The ceiling is patience, never the measurement.
fn hold_until(app: &mut App, mut property: impl FnMut(&App) -> bool) -> Option<usize> {
    for updates in 0..180 {
        if property(app) {
            return Some(updates);
        }
        app.update();
    }
    None
}

/// THE PROBE. A SMASH FIGHTER'S SHIELD BUTTON RAISES THEIR GUARD, starts no
/// authored move, and lowers the guard on release.
///
/// Every one of the fourteen smash fighters is granted `AbilitySet::shield` by `smash_fighter_kit()`,
/// and thirteen of them throw an ordinary special, so thirteen fighters had their guard erased
/// every frame by a gate that had never heard of them.
///
/// George Booul is the fighter this demo owns and his special is his own — which
/// is exactly the population the old gate refused, and the non-vacuity assertions
/// below say so out loud rather than trusting the roster to stay that way.
#[test]
fn a_smash_fighters_shield_input_raises_and_lowers_their_guard() {
    let (mut app, body) = a_person_fighting_as(OTHER_PREPARED_FIGHTER);

    eprintln!(
        "[d146-shield] seat 0 PlayerEntity = {}",
        app.world()
            .get::<ambition_platformer2d::platformer::markers::PlayerEntity>(body)
            .is_some()
    );

    // NON-VACUITY, both terms. A fighter without the shield ability could
    // never raise a guard, and a fighter whose special IS a shield move would
    // pass through the very exception this test exists to delete.
    let abilities = app
        .world()
        .get::<ambition_platformer2d::engine_core::BodyAbilities>(body)
        .expect("a seated fighter carries its ability set")
        .abilities;
    assert!(
        abilities.shield,
        "this fighter has no shield ability, so nothing below could raise a guard"
    );
    let special = app
        .world()
        .get::<ambition_platformer2d::characters::brain::ActionSet>(body)
        .expect("a seated fighter carries its action set")
        .special
        .clone();
    eprintln!("[d146-shield] seat 0 special = {special:?}");
    assert!(
        !matches!(
            special.as_ref(),
            Some(ambition_platformer2d::characters::brain::SpecialActionSpec::Special(key))
                if key == "bubble_shield"
        ),
        "this fighter's special IS the bubble shield, so it would ride the old \
         gate's exception and prove nothing about the other thirteen"
    );

    assert!(
        !guard_is_up(&app, body),
        "the guard is up before anybody touched the shield button"
    );

    // HOLD, for long enough that a special fired by the shield press would
    // have started: SHIELD CANNOT MASQUERADE AS SPECIAL either.
    Buttonlike::press(&SHIELD_KEY, app.world_mut());
    let mut raised: Option<usize> = None;
    let mut played: Option<String> = None;
    for update in 1..=180 {
        app.update();
        if raised.is_none() && guard_is_up(&app, body) {
            raised = Some(update);
        }
        if played.is_none() {
            played = app
                .world()
                .get::<ambition_platformer2d::combat::moveset::MovePlayback>(body)
                .map(|playback| playback.spec.id.clone());
        }
    }
    assert!(
        raised.is_some(),
        "a smash fighter held the SHIELD button and no guard came up. Shield is \
         its own participant action — it is not a variant of Special, and it must \
         not depend on which special this body happens to carry"
    );
    assert_eq!(
        played, None,
        "holding SHIELD started an authored move. Shield holds a guard; it does \
         not activate authored behaviour, and a shield that fires a special is \
         the masquerade pointing the other way"
    );

    // RELEASE. A guard that cannot come down is a guard nobody can play around.
    Buttonlike::release(&SHIELD_KEY, app.world_mut());
    let lowered = hold_until(&mut app, |app| !guard_is_up(app, body));
    assert!(
        lowered.is_some(),
        "the guard never came down after the shield button was released"
    );
    eprintln!(
        "[d146-shield] guard up after {:?} updates, down after {:?}",
        raised, lowered
    );
}

/// SPECIAL CANNOT MASQUERADE AS SHIELD. The other half is in
/// `a_smash_fighters_shield_input_raises_and_lowers_their_guard`.
///
/// Pressing Special must not raise a guard on a body whose special is not a
/// shield move. Without this the fix could have been "keep the guard alive for
/// everybody", which is not a separation of the two actions — it is the same
/// conflation pointing the other way.
///
/// NON-VACUOUS: the press has to reach the body. A test where Special did
/// nothing at all would pass this perfectly, so it asserts the special MOVE
/// started as well as that no guard came up.
#[test]
fn pressing_special_does_not_raise_a_guard_on_a_fighter_whose_special_is_not_one() {
    use ambition_platformer2d::combat::moveset::MovePlayback;

    let (mut app, body) = a_person_fighting_as(OTHER_PREPARED_FIGHTER);
    assert!(
        !guard_is_up(&app, body),
        "the guard is up before anybody pressed anything"
    );

    Buttonlike::press(&SPECIAL_KEY, app.world_mut());
    let mut fired: Option<String> = None;
    let mut raised = false;
    for _ in 0..180 {
        app.update();
        raised |= guard_is_up(&app, body);
        if fired.is_none() {
            fired = app
                .world()
                .get::<MovePlayback>(body)
                .map(|playback| playback.spec.id.clone());
        }
    }
    Buttonlike::release(&SPECIAL_KEY, app.world_mut());

    assert!(
        fired.is_some(),
        "pressing SPECIAL started no move at all, so this fighter never received \
         the press and the guard claim below is vacuous"
    );
    assert!(
        !raised,
        "pressing SPECIAL raised this fighter's guard (it played {fired:?}). \
         Special activates the authored special behaviour; a guard is the Shield \
         action's job, and a special that raises one by accident is exactly the \
         masquerade Jon named"
    );
}

// for smash. My preferred smash layout for an xbox controller is a=normal,
// x=special, b=jump, y=grab (we don't have grab yet), left trigger is shield.
// The rest of the bindings are normal I think."*
//
// …and the sentence that made it an architecture task rather than a table edit:
// *"Well, B=jump is the way I like my smash controller, It's probably non
// standard. Will need to have control profiles eventually."*

/// Put a value on a pad button through the raw device seam, the way every other
/// gamepad probe in this repo does.
fn pad_hold(app: &mut App, pad: Entity, button: GamepadButton, value: f32) {
    app.world_mut()
        .write_message(bevy::input::gamepad::RawGamepadEvent::Button(
            bevy::input::gamepad::RawGamepadButtonChangedEvent::new(pad, button, value),
        ));
}

/// Put every hand on `rect`, then confirm with this physical pad. The all-hand
/// placement avoids asserting the local channel index in a helper; the raw pad
/// event is what decides which cursor actually clicks.
fn pad_click(
    app: &mut App,
    pad: Entity,
    rect: ambition_demo_smash::select_screen::cursor::HitRect,
) {
    {
        let mut cursors = app.world_mut().resource_mut::<SelectCursors>();
        for seat in 0..4 {
            cursors
                .seat_mut(seat)
                .expect("seat is bounded by the loop")
                .move_to(rect.center());
        }
    }
    pad_hold(app, pad, GamepadButton::South, 1.0);
    app.update();
    pad_hold(app, pad, GamepadButton::South, 0.0);
    app.update();
    settle(app);
}

/// Seat a keyboard person at slot 0 and a PAD player at slot 1 as `fighter`,
/// start the match, and hand back the pad, the pad player's body, and the app.
///
/// Slot 1 is the pad because the pad explicitly presses that card's role control.
fn a_pad_player_fighting_as(fighter: &str) -> (App, Entity, Entity) {
    a_pad_player_fighting_on_stage(fighter, 0)
}

fn a_pad_player_fighting_on_stage(fighter: &str, stage_steps: usize) -> (App, Entity, Entity) {
    use ambition_platformer2d::versus_match::MatchSeat;

    let mut app = shell_host_app();
    // ONE pad: under the couch policy that is two seats, the keyboard's and this
    // one's.
    let pad = app
        .world_mut()
        .spawn(bevy::input::gamepad::Gamepad::default())
        .id();
    settle(&mut app);
    launch_row(&mut app, "Smash Siblings");
    settle(&mut app);

    cycle_role(&mut app, 0, 1); // keyboard explicitly claims card one
    let second_card = screen(&app).role_button(1);
    pad_click(&mut app, pad, second_card); // pad explicitly claims card two
    assert_eq!(
        app.world().resource::<SmashSelect>().slot(1).occupant,
        SlotOccupant::Controller { device: 1 },
        "seat 1 is not on the pad, so every measurement below would be about the \
         keyboard seat wearing the pad's name"
    );
    pick_fighter(&mut app, 0, PREPARED_FIGHTER);
    pick_fighter(&mut app, 1, fighter);
    for _ in 0..stage_steps {
        let stages = screen(&app).stage_button();
        click(&mut app, stages);
    }
    assert_eq!(
        start_and_report(&mut app),
        MatchStart::Activated { seats: 2 },
        "the lobby refused to start a keyboard-versus-pad match"
    );
    wait_for_the_round_to_go_live(&mut app);

    let body = {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &MatchSeat)>();
        let mut rows: Vec<(usize, Entity)> = q.iter(world).map(|(e, s)| (s.0, e)).collect();
        rows.sort_by_key(|(seat, _)| *seat);
        assert!(
            rows.len() >= 2,
            "a two-seat match seated {} bodies",
            rows.len()
        );
        rows[1].1
    };
    (app, pad, body)
}

fn pad_axis(app: &mut App, pad: Entity, axis: GamepadAxis, value: f32) {
    use bevy::input::gamepad::{RawGamepadAxisChangedEvent, RawGamepadEvent};
    app.world_mut().write_message(RawGamepadEvent::Axis(
        RawGamepadAxisChangedEvent::new(pad, axis, value),
    ));
}

#[test]
fn delete_restarts_the_selected_cast_on_the_host() {
    use ambition_platformer2d::{
        actor::FighterStocks,
        characters::{actor::CharacterForm, control::DrivingParticipant},
        versus_match::{ActiveMatch, MatchSeat},
    };

    let cast = |app: &mut App| {
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &MatchSeat, &CharacterForm, Option<&DrivingParticipant>, &FighterStocks)>();
        let mut seats: Vec<_> = query.iter(world).map(|(body, seat, form, driver, stocks)| {
            (seat.0, form.0.clone(), driver.map(|driver| driver.0), stocks.remaining, body)
        }).collect();
        seats.sort_by_key(|seat| seat.0);
        seats
    };
    for count in [2, 4] {
        let mut app = shell_host_app();
        let pad = app.world_mut().spawn(Gamepad::default()).id();
        settle(&mut app);
        launch_row(&mut app, "Smash Siblings");
        cycle_role(&mut app, 0, 1);
        let role = screen(&app).role_button(1);
        pad_click(&mut app, pad, role);
        for seat in 2..count {
            cycle_role(&mut app, seat, 1);
        }
        for (seat, fighter) in ["player_robot_v3", "npc_gnu_ton", "npc_alice", "goblin"].into_iter().take(count).enumerate() {
            pick_fighter(&mut app, seat, fighter);
        }
        assert_eq!(start_and_report(&mut app), MatchStart::Activated { seats: count });
        wait_for_the_round_to_go_live(&mut app);
        let old = app.world().resource::<ActiveMatch>().instance();
        let before = cast(&mut app);
        assert_eq!(before.len(), count);
        assert!(before[0].2.is_some() && before[1].2.is_some());
        assert_ne!(before[0].2, before[1].2);
        assert!(before.iter().skip(2).all(|seat| seat.2.is_none()));
        if count == 2 {
            let scout = before[0].4;
            use ambition_platformer2d::characters::action_scheme::DerivedActionScheme;
            use ambition_platformer2d::entity_catalog::action_scheme::ControlSlot;
            let scheme = app.world().get::<DerivedActionScheme>(scout).unwrap().scheme.as_ref().unwrap();
            assert!(!scheme.has_slot(ControlSlot::Projectile));
            tap(&mut app, KeyCode::KeyV);
            let world = app.world_mut();
            assert!(world.query::<&ambition_platformer2d::projectiles::ProjectileOwner>()
                .iter(world).all(|owner| owner.0 != scout));
        }
        app.world_mut().get_mut::<FighterStocks>(before[0].4).unwrap().remaining = 1;

        tap(&mut app, KeyCode::Delete);
        assert!(hold_until(&mut app, |app| app.world().get_resource::<ActiveMatch>()
            .is_some_and(|active| active.instance() != old)).is_some(), "Delete did not start a fresh match");
        let after = cast(&mut app);
        assert_eq!(after.len(), count);
        for (before, after) in before.into_iter().zip(after) {
            assert_eq!((&before.0, &before.1, &before.2, &before.3), (&after.0, &after.1, &after.2, &after.3));
            assert_ne!(before.4, after.4);
        }
    }
}

/// The two authored portal recoveries show both mouths before they take the owner.
#[test]
fn portal_recoveries_wait_before_transit_on_the_host() {
    use ambition_platformer2d::{actor, combat::moveset::MovePlayback, engine_core as ae, portal::PlacedPortal};

    for (character, move_id, side, aim, stage_steps) in [
        ("npc_alice", "elliptic_curve", -1.0, 0.0, 2),
        ("npc_gnu_ton", "action_at_a_distance", 1.0, -0.6, 1),
    ] {
        let (mut app, pad, owner) = a_pad_player_fighting_on_stage(character, stage_steps);
        let world = app.world_mut();
        let stocks = world.get::<actor::FighterStocks>(owner).unwrap().remaining;
        let mut rooms = world.query::<&ae::RoomGeometry>();
        let stage = rooms.iter(world).next().unwrap();
        let deck = stage.0.blocks.iter().max_by(|a, b| {
            (a.aabb.max.x - a.aabb.min.x).total_cmp(&(b.aabb.max.x - b.aabb.min.x))
        }).unwrap().aabb;
        let edge = if side < 0.0 { deck.min.x } else { deck.max.x };
        // Alice starts outside the former portal range. GNU-ton starts low
        // enough that falling freely during the opening would lose a stock.
        let start = if side < 0.0 {
            ae::Vec2::new(edge - 410.0, deck.min.y + 102.0)
        } else {
            ae::Vec2::new(edge + 58.0, stage.0.size.y + stage.0.edges.fall - 15.0)
        };
        {
            let mut bodies = world.query::<(&mut actor::MotionModel, actor::BodyClusterQueryData)>();
            let (mut motion, mut body) = bodies.get_mut(world, owner).unwrap();
            let mut clusters = body.as_clusters_mut();
            actor::transit_body(&mut motion, &mut clusters, start, actor::TransitVelocity::Zero);
            clusters.kinematics.vel = ae::Vec2::new(side * 175.0, 280.0);
        }
        pad_axis(&mut app, pad, GamepadAxis::LeftStickX, aim);
        pad_axis(&mut app, pad, GamepadAxis::LeftStickY, 1.0);
        if character == "npc_gnu_ton" {
            pad_hold(&mut app, pad, GamepadButton::East, 1.0);
        }
        pad_hold(&mut app, pad, GamepadButton::West, 1.0);
        for _ in 0..3 {
            app.update();
        }
        pad_axis(&mut app, pad, GamepadAxis::LeftStickX, 0.0);
        pad_axis(&mut app, pad, GamepadAxis::LeftStickY, 0.0);
        pad_hold(&mut app, pad, GamepadButton::West, 0.0);
        pad_hold(&mut app, pad, GamepadButton::East, 0.0);
        let world = app.world();
        let playing = world.get::<MovePlayback>(owner).map(|playback| playback.spec.id.as_str());
        assert_eq!(playing, Some(move_id), "{character} after a physical up-special at {start:?}; body {:?}, controls {:?}",
            world.get::<ae::BodyKinematics>(owner).map(|body| body.pos),
            world.get::<ambition_platformer2d::characters::control::ActorControl>(owner).map(|control| &control.0));

        let mut opening_ticks = 0;
        let mut ready = false;
        let mut traversed = false;
        let mut previous_y = app.world().get::<ae::BodyKinematics>(owner).unwrap().pos.y;
        for _ in 0..100 {
            app.update();
            let world = app.world_mut();
            let mut portals = world.query::<&PlacedPortal>();
            let (visible, linked) = portals.iter(world).filter(|portal| portal.opening.is_some())
                .fold((0, 0), |(visible, linked), portal| (visible + 1, linked + usize::from(portal.is_open())));
            assert!(linked == 0 || linked == 2, "{character}: the mouths opened at different times");
            opening_ticks += usize::from(visible == 2 && linked == 0);
            if side > 0.0 && visible == 2 && linked == 0 && opening_ticks == 15 {
                let entrance = portals.iter(world)
                    .find(|portal| portal.normal == -ae::Vec2::Y && portal.opening.is_some()).unwrap();
                let (x, half) = (entrance.pos.x, entrance.opening_half_length());
                let mut body = world.get_mut::<ae::BodyKinematics>(owner).unwrap();
                // Enter just outside the fit interval and contact the inner rim.
                body.pos.x = x - (half - body.size().x * 0.5 + 3.0);
            }
            ready |= linked == 2;
            let y = world.get::<ae::BodyKinematics>(owner).unwrap().pos.y;
            if previous_y - y > 110.0 {
                assert!(ready, "{character} crossed a pair before it opened");
                traversed = true;
                break;
            }
            previous_y = y;
        }
        assert!(opening_ticks >= 18, "{character} showed the opening for {opening_ticks} ticks");
        assert!(traversed, "{character} did not use its open pair");
        assert!(hold_until(&mut app, |app| {
            app.world().get::<ae::BodyGroundState>(owner).is_some_and(|ground| ground.on_ground)
        }).is_some(), "{character} did not land after emergence");
        assert_eq!(app.world().get::<actor::FighterStocks>(owner).unwrap().remaining, stocks);
        let world = app.world_mut();
        assert_eq!(world.query::<&PlacedPortal>().iter(world).filter(|portal| {
            portal.opening.is_some() && portal.is_open()
        }).count(), 2, "the pair closed as soon as the fighter recovered");
    }
}

fn smash_strike(
    app: &mut App,
    body: Entity,
    verb: &str,
    hold: bool,
    mut set_attack: impl FnMut(&mut App, bool),
) -> (i32, f32, f32) {
    use ambition_platformer2d::combat::{
        moveset::{ActorMoveset, MovePlayback},
        strike::{Hitbox, HitboxKnockback},
    };

    fn strike(app: &mut App, body: Entity) -> Option<(i32, f32, f32)> {
        let world = app.world_mut();
        world.query::<&Hitbox>().iter(world).find(|hit| hit.owner == body).map(|hit| {
            let HitboxKnockback::LaunchSpeed { base, .. } = hit.knockback else {
                panic!("the authored smash strike has no launch speed");
            };
            (hit.damage, base, hit.facing)
        })
    }

    let wanted = app.world().get::<ActorMoveset>(body).unwrap().0
        .move_for_verb(verb).unwrap().id.clone();
    set_attack(app, true);
    let mut started = None;
    assert!(hold_until(app, |app| {
        if let Some(playback) = app.world().get::<MovePlayback>(body) {
            started.get_or_insert_with(|| playback.spec.id.clone());
            playback.spec.id == wanted
        } else {
            false
        }
    }).is_some(), "the physical attack did not start {wanted}, started {started:?}");

    let mut frozen = None;
    if hold {
        for _ in 0..48 {
            app.update();
            assert!(strike(app, body).is_none(), "{wanted} struck during the hold");
            let playback = app.world().get::<MovePlayback>(body).expect("the hold keeps the move active");
            let fraction = playback.smash_charge_fraction().filter(|f| *f > 0.0);
            if let Some((time, previous)) = frozen {
                assert_eq!(playback.t, time, "the windup advanced during charge");
                assert!(fraction.is_some_and(|f| f > previous), "charge did not grow while the input stayed down");
            }
            if let Some(fraction) = fraction {
                frozen = Some((playback.t, fraction));
            }
        }
        assert!(frozen.is_some(), "{wanted} never held its windup or gained charge");
    }

    set_attack(app, false);
    for _ in 0..60 {
        app.update();
        if let Some(payload) = strike(app, body) {
            let playback = app.world().get::<MovePlayback>(body).unwrap();
            assert_eq!(playback.spec.id, wanted);
            if let Some((time, fraction)) = frozen {
                assert!(playback.t > time && playback.smash_charge_fraction().is_none());
                assert_eq!(playback.charge_fraction(), Some(fraction));
            }
            return payload;
        }
    }
    panic!("{wanted} did not produce a strike after release");
}

#[test]
fn smash_inputs_survive_running_and_buffering_on_the_host() {
    use ambition_platformer2d::{
        actor, combat::moveset::{ActorMoveset, MovePlayback},
        persistence::settings::{RightStickMode, UserSettings},
    };
    let (mut app, pad, alice) = a_pad_player_fighting_as("npc_alice");
    let scout = crate::common::smash::seat(&mut app, 0);
    let grounded = |app: &App| {
        app.world().get::<actor::BodyGroundState>(alice).is_some_and(|ground| ground.on_ground)
    };
    assert!(hold_until(&mut app, grounded).is_some());
    let home = app.world().get::<actor::BodyKinematics>(alice).unwrap().pos;
    let left_stick = |app: &mut App, x, y| {
        pad_axis(app, pad, GamepadAxis::LeftStickX, x);
        pad_axis(app, pad, GamepadAxis::LeftStickY, y);
    };
    let right_stick = |app: &mut App, x, y| {
        pad_axis(app, pad, GamepadAxis::RightStickX, x);
        pad_axis(app, pad, GamepadAxis::RightStickY, y);
    };
    let reset = |app: &mut App| {
        left_stick(app, 0.0, 0.0);
        right_stick(app, 0.0, 0.0);
        for button in [GamepadButton::South, GamepadButton::RightThumb] {
            pad_hold(app, pad, button, 0.0);
        }
        assert!(hold_until(app, |app| app.world().get::<MovePlayback>(alice).is_none()).is_some());
        let world = app.world_mut();
        let mut bodies = world.query::<(&mut actor::MotionModel, actor::BodyClusterQueryData)>();
        let (mut model, mut body) = bodies.get_mut(world, alice).unwrap();
        let mut clusters = body.as_clusters_mut();
        actor::transit_body(&mut model, &mut clusters, home, actor::TransitVelocity::Zero);
        clusters.kinematics.facing = -1.0;
        settle(app);
        assert!(hold_until(app, grounded).is_some());
    };
    let expected = |app: &App, body, verb: &str| {
        app.world().get::<ActorMoveset>(body).unwrap().0.move_for_verb(verb).unwrap().id.clone()
    };
    let expect_move = |app: &mut App, body, verb| {
        let wanted = expected(app, body, verb);
        assert!(hold_until(app, |app| {
            app.world().get::<MovePlayback>(body).is_some_and(|p| p.spec.id == wanted)
        }).is_some(), "the physical input must start {verb} ({wanted})");
    };

    // A press five updates after the flick is still a smash.
    for (x, y, verb) in [
        (-1.0, 0.0, "smash_forward"),
        (0.0, 1.0, "smash_up"),
        (0.0, -1.0, "smash_down"),
    ] {
        reset(&mut app);
        left_stick(&mut app, x, y);
        for _ in 0..5 {
            app.update();
        }
        pad_hold(&mut app, pad, GamepadButton::South, 1.0);
        expect_move(&mut app, alice, verb);
    }

    reset(&mut app);
    left_stick(&mut app, -1.0, 0.0);
    for _ in 0..15 {
        app.update();
    }
    pad_hold(&mut app, pad, GamepadButton::South, 1.0);
    expect_move(&mut app, alice, "attack_dash");

    // With the flick off, the two together are a tilt, and a run is still a
    // dash attack.
    app.world_mut().resource_mut::<UserSettings>().controls.flick_smash = false;
    for (x, y, run, verb) in [
        (-1.0, 0.0, 0, "attack_forward"),
        (0.0, 1.0, 0, "attack_up"),
        (0.0, -1.0, 0, "attack_down"),
        (-1.0, 0.0, 15, "attack_dash"),
    ] {
        reset(&mut app);
        left_stick(&mut app, x, y);
        for _ in 0..run {
            app.update();
        }
        pad_hold(&mut app, pad, GamepadButton::South, 1.0);
        expect_move(&mut app, alice, verb);
    }
    app.world_mut().resource_mut::<UserSettings>().controls.flick_smash = true;

    for (mode, verb) in [
        (RightStickMode::SmashAttack, "smash_forward"),
        (RightStickMode::TiltAttack, "attack_forward"),
    ] {
        reset(&mut app);
        app.world_mut().resource_mut::<UserSettings>().controls.right_stick_mode = mode;
        left_stick(&mut app, -1.0, 0.0);
        for _ in 0..15 {
            app.update();
        }
        right_stick(&mut app, -1.0, 0.0);
        expect_move(&mut app, alice, verb);
    }

    left_stick(&mut app, 0.0, 0.0);
    right_stick(&mut app, 0.0, 0.0);
    assert!(hold_until(&mut app, |app| {
        app.world().get::<MovePlayback>(alice).is_some_and(|p| p.spec.duration_s - p.t < 0.11)
    }).is_some());
    let up_press = |app: &mut App, held| {
        if held {
            left_stick(app, 0.0, 1.0);
        }
        pad_hold(app, pad, GamepadButton::RightThumb, if held { 1.0 } else { 0.0 });
        if held {
            app.update();
            left_stick(app, 0.0, 0.0);
        }
    };
    let up_charged = smash_strike(&mut app, alice, "smash_up", true, |app, held| {
        up_press(app, held);
        if held {
            assert_eq!(
                app.world().get::<MovePlayback>(alice).unwrap().spec.id,
                expected(app, alice, "attack_forward"),
                "the press must enter the buffer during the tilt"
            );
        }
    });
    reset(&mut app);
    let up_tap = smash_strike(&mut app, alice, "smash_up", false, up_press);
    assert!(up_charged.0 > up_tap.0 && up_charged.1 > up_tap.1);
    eprintln!("Alice buffered up smash: tap {up_tap:?}, charged {up_charged:?}");

    let keyboard_down = |app: &mut App, held| {
        for key in [KeyCode::ArrowDown, KeyCode::KeyB] {
            if held {
                Buttonlike::press(&key, app.world_mut());
            } else {
                Buttonlike::release(&key, app.world_mut());
            }
        }
    };
    let down_tap = smash_strike(&mut app, scout, "smash_down", false, keyboard_down);
    assert!(hold_until(&mut app, |app| app.world().get::<MovePlayback>(scout).is_none()).is_some());
    let down_charged = smash_strike(&mut app, scout, "smash_down", true, keyboard_down);
    assert!(down_charged.0 > down_tap.0 && down_charged.1 > down_tap.1);
    eprintln!("Scout keyboard down smash: tap {down_tap:?}, charged {down_charged:?}");

    app.world_mut().resource_mut::<UserSettings>().controls.right_stick_mode = RightStickMode::SmashAttack;
    for button in [Some(GamepadButton::South), Some(GamepadButton::RightThumb), None] {
        let set_attack = |app: &mut App, held| {
            let value = if held { 1.0 } else { 0.0 };
            match button {
                Some(GamepadButton::South) => {
                    left_stick(app, -value, 0.0);
                    if held {
                        app.update();
                        app.update();
                    }
                    pad_hold(app, pad, GamepadButton::South, value);
                }
                Some(button) => pad_hold(app, pad, button, value),
                None => right_stick(app, value, 0.0),
            }
        };
        reset(&mut app);
        let tap = smash_strike(&mut app, alice, "smash_forward", false, set_attack);
        reset(&mut app);
        let charged = smash_strike(&mut app, alice, "smash_forward", true, set_attack);
        assert!(charged.0 > tap.0 && charged.1 > tap.1, "{button:?} charged {charged:?}, tap {tap:?}");
        if button.is_none() {
            assert!(tap.2 > 0.0 && charged.2 > 0.0, "the C-stick aims right while Alice faces left");
        }
        eprintln!("Alice in Smash, {button:?}: tap {tap:?}, charged {charged:?}");
    }
}

#[test]
fn mary_o_charges_a_down_smash_from_a_run() {
    use ambition_platformer2d::{
        actor::{BodyGroundState, BodyKinematics, BodyMotionFacts},
        combat::moveset::MovePlayback,
        persistence::settings::{RightStickMode, UserSettings},
    };
    let (mut app, pad, mary) = a_pad_player_fighting_as("mary_o_tall");
    app.world_mut().resource_mut::<UserSettings>().controls.right_stick_mode = RightStickMode::SmashAttack;
    let ready = |app: &App| {
        app.world().get::<BodyGroundState>(mary).is_some_and(|ground| ground.on_ground)
            && app.world().get::<MovePlayback>(mary).is_none()
    };
    assert!(hold_until(&mut app, ready).is_some());
    let side = app.world().get::<BodyKinematics>(mary).unwrap().facing;
    let down = |app: &mut App, held| {
        pad_axis(app, pad, GamepadAxis::RightStickY, if held { -1.0 } else { 0.0 });
    };
    let tap = smash_strike(&mut app, mary, "smash_down", false, down);
    assert!(hold_until(&mut app, ready).is_some());
    pad_axis(&mut app, pad, GamepadAxis::LeftStickX, side);
    assert!(hold_until(&mut app, |app| {
        app.world().get::<BodyMotionFacts>(mary).is_some_and(|motion| motion.running)
    }).is_some(), "Mary-O did not run before the smash");
    let charged = smash_strike(&mut app, mary, "smash_down", true, |app, held| {
        down(app, held);
        if held {
            app.update();
            pad_axis(app, pad, GamepadAxis::LeftStickX, 0.0);
        }
    });
    assert!(charged.0 > tap.0 && charged.1 > tap.1);
    eprintln!("Mary-O right stick down smash: tap {tap:?}, charged from run {charged:?}");
}

#[test]
fn alice_charges_the_same_controller_gesture_in_ambition() {
    use ambition_platformer2d::{
        actor::{BodyGroundState, BodyKinematics, PrimaryPlayerOnly},
        combat::moveset::MovePlayback,
        persistence::settings::{RightStickMode, UserSettings},
        session::initial_body::StartingCharacter,
    };

    let mut app = shell_host_app_with(None, |app| {
        crate::common::in_the_sandbox_hub(app);
        app.insert_resource(ambition_app::app::StartingCharacterOverride(StartingCharacter::new("npc_alice")));
    });
    let pad = app.world_mut().spawn(bevy::input::gamepad::Gamepad::default()).id();
    settle(&mut app);
    launch_row(&mut app, "Ambition");
    ambition_app::app::readiness::step_until_ready(&mut app, ambition_content::provider::AMBITION_GAMEPLAY_ROUTE).unwrap();
    assert_eq!(primary_player_character(&mut app).as_deref(), Some("npc_alice"));
    let world = app.world_mut();
    let alice = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
    let can_attack = |app: &App| {
        app.world().get::<BodyGroundState>(alice).is_some_and(|ground| ground.on_ground)
            && app.world().get::<MovePlayback>(alice).is_none()
    };
    app.world_mut().resource_mut::<UserSettings>().controls.right_stick_mode = RightStickMode::SmashAttack;
    let stick = |app: &mut App, held| pad_axis(app, pad, GamepadAxis::RightStickX, if held { 1.0 } else { 0.0 });
    assert!(hold_until(&mut app, can_attack).is_some());
    app.world_mut().get_mut::<BodyKinematics>(alice).unwrap().facing = -1.0;
    let tap = smash_strike(&mut app, alice, "smash_forward", false, stick);
    assert!(hold_until(&mut app, can_attack).is_some());
    app.world_mut().get_mut::<BodyKinematics>(alice).unwrap().facing = -1.0;
    let charged = smash_strike(&mut app, alice, "smash_forward", true, stick);
    assert!(charged.0 > tap.0 && charged.1 > tap.1, "Ambition charged {charged:?}, tap {tap:?}");
    assert!(tap.2 > 0.0 && charged.2 > 0.0, "the C-stick aims right while Alice faces left");
    eprintln!("Alice in Ambition, right stick: tap {tap:?}, charged {charged:?}");
}

/// Every move id this body reaches through a `special*` verb, read off its OWN
/// authored moveset.
///
/// derived, never a hand-listed id. Which move George's neutral special
/// is, is his sheet's business; what this test is about is whether the PAD
/// reaches it. A literal `"bivalence"` here would go quiet the day he is
/// re-authored and would still pass.
/// Every move a `special` press can legitimately produce.
///
/// ⛔⛔ THE VERB-BOUND MOVES ARE NOT THE WHOLE ANSWER, and this test found that
/// out the honest way: it went red the day George's neutral special acquired a
/// price. A move with a `meter_cost` names a `when_refused` variant, and when the
/// body cannot pay, `MoveAdmission::offer` starts THAT — a move which deliberately
/// has no verb of its own, so a set built from `verbs` alone never contains it.
///
/// ⇒ A refusal variant of an authored special IS an authored special; it is the
/// answer the fighter gives to that same press on an empty meter. ⚠ ONE HOP, and
/// deliberately: that is exactly how far the engine follows the chain
/// (`MoveAdmission::offer` does not follow the variant's own `when_refused`), so
/// following further here would accept moves the press can never produce.
fn authored_specials_of(app: &mut App, body: Entity) -> std::collections::BTreeSet<String> {
    use ambition_platformer2d::combat::moveset::ActorMoveset;
    app.world()
        .get::<ActorMoveset>(body)
        .map(|moveset| {
            let contract = &moveset.0;
            let mut ids: std::collections::BTreeSet<String> = contract
                .verbs
                .iter()
                .filter(|(verb, _)| verb.starts_with("special"))
                .map(|(_, id)| id.clone())
                .collect();
            for id in ids.clone() {
                if let Some(variant) = contract
                    .move_by_id(&id)
                    .and_then(|spec| spec.gates.when_refused.clone())
                {
                    ids.insert(variant);
                }
            }
            ids
        })
        .unwrap_or_default()
}

/// Hold `button` and report the first authored move that starts, if any.
///
/// `app.update()` is NOT one tick of sim time — the loop is a CEILING on
/// patience, and the answer is whatever the property said, never the count.
fn move_started_while_holding(
    app: &mut App,
    pad: Entity,
    body: Entity,
    button: GamepadButton,
) -> Option<String> {
    use ambition_platformer2d::combat::moveset::MovePlayback;
    pad_hold(app, pad, button, 1.0);
    let mut fired = None;
    for _ in 0..180 {
        app.update();
        if fired.is_none() {
            fired = app
                .world()
                .get::<MovePlayback>(body)
                .map(|playback| playback.spec.id.clone());
        }
    }
    pad_hold(app, pad, button, 0.0);
    for _ in 0..30 {
        app.update();
    }
    fired
}

/// X IS SPECIAL ON A PAD, AND IT REACHES THE FIGHTER'S AUTHORED SPECIAL.
///
/// The default pad is fully assigned, so `presets.rs` deliberately declined to double-bind one and
/// left it to a remap pass that never came. A pad player could not throw a special at all.
///
/// A game's `GameControls` are what make it possible without a remap, because
/// they PERMUTE an assigned pad rather than adding to it: X was Attack, Attack
/// moved to A, and X is free for Special.
///
/// non-vacuity is the `authored_specials_of` set, not a literal id. If the
/// press reached nothing at all `fired` is `None`; if it reached the wrong verb
/// the id is outside the set. Both fail with the id printed.
#[test]
fn on_the_smash_pad_x_fires_the_fighters_authored_special() {
    let (mut app, pad, body) = a_pad_player_fighting_as(OTHER_PREPARED_FIGHTER);

    let specials = authored_specials_of(&mut app, body);
    assert!(
        !specials.is_empty(),
        "this fighter authors no special at all, so pressing X could not prove \
         anything about reaching one"
    );

    let fired = move_started_while_holding(&mut app, pad, body, GamepadButton::West);
    let fired = fired.expect(
        "pressing X on the pad started NO move. Either the smash layout never \
         reached this seat's InputMap, or Special still has no gamepad button",
    );
    assert!(
        specials.contains(&fired),
        "pressing X played `{fired}`, which is not one of this fighter's authored \
         specials {specials:?} — X is bound to the wrong verb under the smash layout"
    );
}

/// Y ON THE PAD STARTS THE FIGHTER'S AUTHORED GRAB.
///
/// a passing capture chain is not evidence about this, which is the
/// general form worth keeping: a hand-driven chain pins the FUNCTION and says
/// nothing about the WIRING.
///
/// non-vacuity is asserted twice, because either half could make this pass
/// for the wrong reason. The fighter has to author a grab at all (otherwise
/// pressing Y correctly does nothing), and the pad has to bind Y to Grab
/// (otherwise this measures some other button's verb).
#[test]
fn on_the_smash_pad_y_starts_the_fighters_authored_grab() {
    use ambition_platformer2d::combat::moveset::ActorMoveset;

    let (mut app, pad, body) = a_pad_player_fighting_as(OTHER_PREPARED_FIGHTER);

    // Non-vacuity 1: this fighter answers the grab verb.
    let grab_id = app
        .world()
        .get::<ActorMoveset>(body)
        .and_then(|moveset| {
            moveset
                .0
                .move_for_verb(ambition_platformer2d::entity_catalog::GRAB_VERB)
                .map(|spec| spec.id.clone())
        })
        .expect(
            "this fighter authors no grab, so pressing Y could not prove \
             anything about reaching one",
        );

    // Non-vacuity 2: Y is where the smash layout puts Grab.
    {
        use ambition_platformer2d::input::{
            ActionBindings, PhysicalControl, InputAction,
        };
        use leafwing_input_manager::prelude::InputMap;
        let world = app.world_mut();
        let mut q = world.query_filtered::<
            &InputMap<InputAction>,
            With<ambition_platformer2d::input::InputParticipant>,
        >();
        // The pad's seat: the keyboard's seat binds no button, and the query
        // states no order between the two.
        let bound: Vec<PhysicalControl> = q
            .iter(world)
            .map(|map| {
                ActionBindings::from_map(map)
                    .controls(&ambition_platformer2d::input::verbs::GRAB)
                    .iter()
                    .filter(|control| matches!(control, PhysicalControl::Button(_)))
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .find(|buttons| !buttons.is_empty())
            .unwrap_or_default();
        assert_eq!(
            bound,
            vec![PhysicalControl::Button(GamepadButton::North)],
            "inside a smash match Grab has to be on Y, or the press below is \
             about some other button"
        );
    }

    let fired = move_started_while_holding(&mut app, pad, body, GamepadButton::North);
    let fired = fired.expect(
        "pressing Y on the pad started NO move. The fighter authors a grab \
         and the pad binds Y to Grab, so the break is between them — the \
         seat's control frame, or the action scheme's Grab slot, which \
         STRIPS `grab_pressed` when the slot is absent",
    );
    assert_eq!(
        fired, grab_id,
        "pressing Y played `{fired}` rather than this fighter's grab `{grab_id}`"
    );
}

#[test]
fn on_the_smash_pad_b_jumps_and_a_attacks() {
    use ambition_platformer2d::engine_core::BodyKinematics;

    let (mut app, pad, body) = a_pad_player_fighting_as(OTHER_PREPARED_FIGHTER);
    let specials = authored_specials_of(&mut app, body);

    // How far off its resting height this body gets while `button` is held.
    fn excursion_while_holding(
        app: &mut App,
        pad: Entity,
        body: Entity,
        button: GamepadButton,
        frames: usize,
    ) -> f32 {
        let rest = app.world().get::<BodyKinematics>(body).unwrap().pos.y;
        pad_hold(app, pad, button, 1.0);
        let mut furthest = 0.0f32;
        for _ in 0..frames {
            app.update();
            let now = app.world().get::<BodyKinematics>(body).unwrap().pos.y;
            furthest = furthest.max((now - rest).abs());
        }
        pad_hold(app, pad, button, 0.0);
        // Land, so the next case is not measuring this one's arc.
        for _ in 0..120 {
            app.update();
        }
        furthest
    }

    // B — the button that is Blink in Ambition and Jump here.
    let jumped = excursion_while_holding(&mut app, pad, body, GamepadButton::East, 60);
    assert!(
        jumped > 24.0,
        "B never left the ground ({jumped:.2}px). Under the smash layout B is \
         Jump; under the base preset it is Blink, so this is what a layout that \
         did not reach the seat looks like"
    );

    // A — the button that is Jump in Ambition and the normal attack here.
    //
    // both halves, because either alone passes a build where A does both.
    // The move channel says A reaches an attack; the height says it is not ALSO
    // still jumping. `y` is sampled over a short window on purpose — 30 frames
    // into a jump this body is already ~127px up, and a short window is also the
    // one least likely to catch a launch from the CPU across the stage.
    let hopped = excursion_while_holding(&mut app, pad, body, GamepadButton::South, 30);
    let fired = move_started_while_holding(&mut app, pad, body, GamepadButton::South).expect(
        "pressing A on the pad started no move at all — A is Attack under the \
         smash layout, and an unbound A is what the permutation failing looks like",
    );
    assert!(
        !specials.contains(&fired),
        "pressing A played `{fired}`, one of this fighter's SPECIALS {specials:?}. \
         A is the normal attack; the special lives on X"
    );
    assert!(
        hopped < 24.0,
        "pressing A moved this fighter {hopped:.2}px vertically against the {jumped:.2}px \
         B moved it — A is still Jump, so the layout swapped nothing"
    );
}

/// THE RULING: THE PROFILE LEAVES WITH THE GAME.
///
/// standard."* Non-standard is precisely why it may not become the default —
/// A=Jump stays right for Ambition, and the ONE regression that would matter
/// most is a smash match teaching the whole host that B jumps.
///
/// This is the behavioural half of that claim; the pure half
/// (`installing_the_smash_layout_does_not_move_the_generic_preset`, in
/// `ambition_input::game_controls`) says the shared preset function is untouched. Here
/// the same host that just played a smash match is asked what its seat's pad
/// says afterwards, through the live `InputMap` the router actually reads.
#[test]
fn quitting_a_smash_match_gives_the_pad_back() {
    use ambition_platformer2d::input::{
        ActionBindings, PhysicalControl, InputAction,
    };
    use leafwing_input_manager::prelude::InputMap;

    fn pad_verbs(app: &mut App, action: InputAction) -> Vec<PhysicalControl> {
        let world = app.world_mut();
        let mut q = world.query_filtered::<
            &InputMap<InputAction>,
            With<ambition_platformer2d::input::InputParticipant>,
        >();
        // Any seat that has a pad: the layout is a fact about the GAME, so
        // every pad seat carries the same answer. A keyboard seat binds no
        // button, and the query states no order between seats.
        q.iter(world)
            .map(|map| {
                ActionBindings::from_map(map)
                    .controls(&action)
                    .iter()
                    .filter(|control| matches!(control, PhysicalControl::Button(_)))
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .find(|buttons| !buttons.is_empty())
            .unwrap_or_default()
    }

    let (mut app, _pad, _body) = a_pad_player_fighting_as(OTHER_PREPARED_FIGHTER);

    assert_eq!(
        pad_verbs(&mut app, ambition_platformer2d::input::verbs::JUMP),
        vec![PhysicalControl::Button(GamepadButton::East)],
        "inside a smash match Jump has to be on B, or nothing else here is a \
         measurement of anything"
    );
    assert_eq!(
        pad_verbs(&mut app, ambition_platformer2d::input::verbs::SPECIAL),
        vec![PhysicalControl::Button(GamepadButton::West)],
        "inside a smash match Special has to be on X"
    );

    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    assert_eq!(
        active_route(&app).as_deref(),
        Some(shell_host::AMBITION_LAUNCHER_ROUTE),
        "the match never ended, so the release below was never asked for"
    );
    // Give the recipe→map rebuild its frame.
    for _ in 0..10 {
        app.update();
    }

    assert_eq!(
        pad_verbs(&mut app, ambition_platformer2d::input::verbs::JUMP),
        vec![PhysicalControl::Button(GamepadButton::South)],
        "⛔ ONE SMASH MATCH REDEFINED THE HOST'S PAD. A=Jump is Ambition's \
         default and a mode's layout is a LOAN: the declaration goes back when \
         its experience leaves, exactly like the stage's combat rules"
    );
    assert!(
        pad_verbs(&mut app, ambition_platformer2d::input::verbs::SPECIAL).is_empty(),
        "Special kept a gamepad button after the smash experience left. The \
         default pad is fully assigned and declines to double-bind one; only a \
         layout may claim one, and only for as long as it is declared"
    );
}

/// Special is a word of Smash and of no other game (Jon, 2026-12-22): every
/// game in the host declares its controls, and only Smash's name it. Ambition's
/// map then binds it to no control of any device.
#[test]
fn only_smash_speaks_special_and_ambition_binds_no_control_to_it() {
    use ambition_platformer2d::input::{ActionBindings, GameControls, GameControlsCatalog, InputAction};
    use ambition_platformer2d::game_shell::ShellExperienceRegistry;
    use leafwing_input_manager::prelude::InputMap;

    let (mut app, _pad, _body) = a_pad_player_fighting_as(OTHER_PREPARED_FIGHTER);
    let world = app.world();
    assert!(world.resource::<GameControls>().speaks(ambition_platformer2d::input::verbs::SPECIAL), "a smash match has lost Special");
    let catalog = world.resource::<GameControlsCatalog>();
    let undeclared: Vec<_> = world
        .resource::<ShellExperienceRegistry>()
        .iter()
        .map(|experience| experience.id.as_str())
        .filter(|experience| catalog.get(experience).is_none())
        .collect();
    assert!(undeclared.is_empty(), "these games never said what their controls are: {undeclared:?}");
    let special: Vec<_> = catalog
        .iter()
        .filter(|(_, controls)| controls.speaks(ambition_platformer2d::input::verbs::SPECIAL))
        .map(|(experience, _)| experience)
        .collect();
    assert_eq!(special, [ambition_demo_smash::SMASH_EXPERIENCE]);

    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    app.world_mut().write_message(ShellCommand::GoTo(ambition_content::provider::AMBITION_GAMEPLAY_ROUTE.into()));
    for _ in 0..600 {
        if active_route(&app).as_deref() == Some(ambition_content::provider::AMBITION_GAMEPLAY_ROUTE) {
            break;
        }
        app.update();
    }
    assert_eq!(active_route(&app).as_deref(), Some(ambition_content::provider::AMBITION_GAMEPLAY_ROUTE), "Ambition never started");
    for _ in 0..10 {
        app.update();
    }
    let world = app.world_mut();
    let mut maps = world.query_filtered::<&InputMap<InputAction>, With<ambition_platformer2d::input::InputParticipant>>();
    let mut seats = 0;
    for map in maps.iter(world) {
        seats += 1;
        let bindings = ActionBindings::from_map(map);
        assert!(bindings.controls(&ambition_platformer2d::input::verbs::SPECIAL).is_empty(), "Ambition binds Special");
        assert!(!bindings.controls(&ambition_platformer2d::input::verbs::ATTACK).is_empty(), "Ambition lost Attack");
    }
    assert!(seats > 0, "no seat was looked at");
}



// ── how loud is one tick? ────────────────────────────────────────────────

/// Every cue that reached the SFX channel this tick, by its hashed id.
///
/// read off `OwnedSfxMessage`, which is the channel `audio_play_sfx_messages`
/// consumes — so this counts what the audio backend would be asked to play, not
/// what some upstream system intended.
fn cues_this_tick(app: &mut App) -> Vec<String> {
    use ambition_platformer2d::sfx::{OwnedSfxMessage, SfxMessage};
    let Some(messages) = app
        .world()
        .get_resource::<bevy::prelude::Messages<OwnedSfxMessage>>()
    else {
        return Vec::new();
    };
    let mut cursor = messages.get_cursor();
    cursor
        .read(messages)
        .filter_map(|m| match &m.request {
            SfxMessage::Play { id, .. } => Some(format!("{id}")),
            _ => None,
        })
        .collect()
}

/// NO CUE IS ASKED FOR MORE THAN ONCE IN A SINGLE TICK.
///
/// the claim is deliberately about ONE CUE, not about total loudness. A
/// busy scene legitimately plays many DIFFERENT cues at once — that is a mix
/// problem, and it is a taste call. The same cue twice in one tick is never
/// intended by anyone, and it is mechanically ugly rather than merely loud.
#[test]
fn no_single_cue_is_asked_for_twice_in_one_tick_during_a_grab() {
    use std::collections::HashMap;

    let (mut app, pad, body) = a_pad_player_fighting_as(OTHER_PREPARED_FIGHTER);

    let mut worst: (usize, String) = (0, String::new());
    let mut heard_anything = false;
    let mut total_cues = 0usize;
    let mut ticks_with_move = 0usize;
    let mut totals: HashMap<String, usize> = HashMap::new();
    for tick in 0..600 {
        app.update();
        if app
            .world()
            .get::<ambition_platformer2d::combat::moveset::MovePlayback>(body)
            .is_some()
        {
            ticks_with_move += 1;
        }
        // Mash attack, and reach for a grab every so often: an exchange, not a
        // single move.
        match tick % 20 {
            0 => pad_hold(&mut app, pad, GamepadButton::South, 1.0),
            4 => pad_hold(&mut app, pad, GamepadButton::South, 0.0),
            10 => pad_hold(&mut app, pad, GamepadButton::North, 1.0),
            14 => pad_hold(&mut app, pad, GamepadButton::North, 0.0),
            _ => {}
        }
        let cues = cues_this_tick(&mut app);
        total_cues += cues.len();
        if !cues.is_empty() {
            heard_anything = true;
        }
        let mut counts: HashMap<&String, usize> = HashMap::new();
        for cue in &cues {
            *counts.entry(cue).or_default() += 1;
            *totals.entry(cue.clone()).or_default() += 1;
        }
        for (cue, n) in counts {
            if n > worst.0 {
                worst = (n, cue.clone());
            }
        }
    }
    let _ = body;
    println!(
        "[sfx-census] {total_cues} cue(s) over 600 ticks, {ticks_with_move} \
         of them mid-move; worst single tick = {} copies of one cue",
        worst.0.max(1)
    );

    // THE ZERO FLOOR, and it is the whole reason this test is trustworthy.
    // A run that produced NO cues at all would satisfy "no cue played twice"
    // while measuring nothing — which is exactly what a first attempt at this
    // measurement did on a narrower fixture, reporting a confident `0`.
    assert!(
        heard_anything,
        "not one cue reached the SFX channel across 600 ticks of a real match, \
         so this measured nothing at all"
    );
    assert!(
        worst.0 <= 1,
        "cue {} was asked for {} times in a SINGLE tick — that is not {} times \
         louder, it is one sample against phase-aligned copies of itself",
        worst.1,
        worst.0,
        worst.0
    );

    // A flurry is a cue repeating at high rate over TIME, not N copies inside one tick, so a
    // per-tick check alone would have reported that scene clean.
    //
    // the ceiling is deliberately generous — 10 plays/second sustained. A
    // rapid-jab move legitimately machine-guns a cue for a few frames; what
    // nobody authors is one cue holding that rate across a whole second.
    const CUE_PLAYS_PER_SECOND: usize = 10;
    let seconds = 600 / 60;
    for (cue, plays) in &totals {
        assert!(
            *plays <= CUE_PLAYS_PER_SECOND * seconds,
            "cue {cue} played {plays} times in {seconds}s — {:.1}/s sustained, \
             which is the shape of a flurry even though no single tick doubled it",
            *plays as f32 / seconds as f32
        );
    }
}

/// ⛔⛔ LEAVING THE STAGE IS NOT RETRACTABLE, SO IT WAITS FOR A CONFIRMED FRAME.
///
/// The return countdown used to arm on `StocksMatchDecided`, which a SPECULATIVE
/// frame can write, and it lives in a `Local` that GGRS never rewinds. A decision
/// that was later rolled back still sent the player back to the lobby out of a
/// match that was still being fought, and there is no retraction to write — the
/// only fix is not to commit.
///
/// ⭐ THE ARMS STRADDLE `fully_confirmed`, with everything else held still: same
/// settled match, same route, same countdown budget, one field of the boundary
/// different. ⚠ this host publishes NO boundary of its own (there is no GGRS
/// session behind it), so the inserted one survives — which is what makes the
/// first arm possible at all.
#[test]
fn the_return_countdown_does_not_arm_on_a_speculative_verdict() {
    use ambition_platformer2d::engine_core::ConfirmedFrameBoundary;

    let mut app = open_the_lobby();
    pick_and_start(&mut app, PREPARED_FIGHTER);
    wait_for_the_round_to_go_live(&mut app);
    assert!(
        app.world()
            .get_resource::<ConfirmedFrameBoundary>()
            .is_none(),
        "this host publishes a boundary of its own, so the values inserted below \
         are overwritten and neither arm means anything"
    );

    // PREDICTED: the world is ahead of what can never be simulated again.
    app.world_mut().insert_resource(ConfirmedFrameBoundary {
        current: 120,
        confirmed: 100,
        session: 0,
    });
    let running = app
        .world()
        .get_resource::<ambition_platformer2d::versus_match::ActiveMatch>()
        .cloned()
        .expect("a live match");
    settle_the_match_by_knockout(&mut app);

    for _ in 0..600 {
        app.update();
        // Re-assert the prediction: the sim keeps running and nothing else here
        // maintains this resource.
        app.world_mut().insert_resource(ConfirmedFrameBoundary {
            current: 120,
            confirmed: 100,
            session: 0,
        });
    }
    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::versus_match::StocksMatchSettled>()
            .is_some_and(|settled| settled.settled(&running)),
        "the match never settled at all, so the refusal below is about nothing"
    );
    assert_eq!(
        active_route(&app).as_deref(),
        Some(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE),
        "a verdict reached on a SPECULATIVE frame sent the player back to the \
         lobby — and a `Local` countdown cannot be rewound, so nothing was ever \
         going to take that back"
    );

    // CONFIRMED: the same settlement, now unrewindable.
    app.world_mut().insert_resource(ConfirmedFrameBoundary {
        current: 120,
        confirmed: 120,
        session: 0,
    });
    for _ in 0..600 {
        if active_route(&app).as_deref() == Some(ambition_demo_smash::SMASH_SELECT_ROUTE) {
            break;
        }
        app.update();
        app.world_mut().insert_resource(ConfirmedFrameBoundary {
            current: 120,
            confirmed: 120,
            session: 0,
        });
    }
    assert_eq!(
        active_route(&app).as_deref(),
        Some(ambition_demo_smash::SMASH_SELECT_ROUTE),
        "a CONFIRMED verdict never returned the player to select, so the guard \
         above is refusing everything rather than refusing predictions"
    );
}

/// ⭐⭐ "SUDDEN DEATH" STAYS UP, AND THIS IS THE HARNESS THAT WAS MISSING.
///
/// The card lasted about ONE SIMULATION TICK. `announce_the_opening_countdown`
/// owns the slot for any UNSETTLED match, and sudden death deliberately leaves
/// the match unsettled — it is the match CONTINUING, not a result — so the
/// announcer cleared the card on the very next tick while `SuddenDeathBegan`
/// fires once and cannot rewrite it. The fix stands the announcer down on
/// `SuddenDeathEntered`, the canonical latch.
///
/// ⛔⛔ IT WENT IN UNPROVEN, and the reason was written down: `PreparedMatch` has
/// private fields and no constructor, so a unit fixture could only build a system
/// that early-returns — a check that cannot fail. What it needed was a REAL
/// timed match reaching its limit.
///
/// ⭐ AND THE CLOCK IS THE SHORTCUT, not the rule. The stage's limit is eight
/// minutes; nothing about this card depends on how those minutes were spent, and
/// `LiveMatchTicks` IS the state that says how long a match has been fought. So
/// the fixture states a match that has been fought nearly to its limit and lets
/// the real timeout, the real tiebreak and the real announcer do the rest.
#[test]
fn the_sudden_death_card_outlives_the_tick_that_raised_it() {
    use ambition_platformer2d::versus_match::live_match_clock::LiveMatchTicks;
    use ambition_platformer2d::versus_match::SuddenDeathEntered;

    let mut app = open_the_lobby();
    pick_and_start(&mut app, PREPARED_FIGHTER);
    wait_for_the_round_to_go_live(&mut app);

    let active = app
        .world()
        .get_resource::<ambition_platformer2d::versus_match::ActiveMatch>()
        .cloned()
        .expect("a live match");
    let limit = app
        .world()
        .get_resource::<ambition_platformer2d::versus_match::PreparedMatch>()
        .map(|prepared| prepared.rules().time_limit_ticks)
        .expect("the staged match declares a plan");
    assert!(
        limit > 0,
        "this stage runs no clock at all, so there is no timeout to reach"
    );

    // Nearly out of time. Microseconds of live gameplay is what the clock
    // counts; ten ticks short of the limit leaves the timeout to happen for
    // real.
    let micros = u64::from(limit.saturating_sub(10)) * 1_000_000 / 60;
    app.world_mut()
        .insert_resource(LiveMatchTicks::from_snapshot(
            Some(active.instance()),
            micros,
        ));

    let mut raised_on = None;
    for frame in 0..600 {
        app.update();
        if app
            .world()
            .get_resource::<SuddenDeathEntered>()
            .is_some_and(|entered| entered.entered(&active))
        {
            raised_on = Some(frame);
            break;
        }
    }
    assert!(
        raised_on.is_some(),
        "a match ten ticks from its limit never reached sudden death, so this \
         fixture never gets to the card at all"
    );

    // ⛔ THE ASSERTION IS THE DURATION. One tick of the right word is exactly
    // what the bug looked like.
    let reads_sudden_death = |app: &App| {
        app.world()
            .resource::<ambition_platformer2d::presentation::HudReadouts>()
            .get(&ambition_platformer2d::presentation::HudSlotId::from(
                ambition_demo_smash::SMASH_ANNOUNCE_HUD_SLOT,
            ))
            .is_some_and(|readout| readout.text() == "SUDDEN DEATH")
    };
    let mut held = 0;
    for _ in 0..120 {
        if reads_sudden_death(&app) {
            held += 1;
        }
        app.update();
    }
    assert!(
        held > 30,
        "the sudden-death card was up for {held} of 120 frames — the opening \
         announcer is taking the slot back, which is what made it unreadable"
    );
}

/// ⛔⛔ AND THE WINNER CARD IS NOT RETRACTABLE EITHER.
///
/// It read `StocksMatchDecided`, which a SPECULATIVE frame can write — so a
/// rolled-back verdict left NO CONTEST on screen over a match that was still
/// being fought, and there is no retraction to write.
///
/// ⛔ WAITING FOR CONFIRMATION ON THE MESSAGE WOULD NOT DO IT. A reader that
/// keeps its cursor is still bounded by a two-frame channel, so a confirmation
/// arriving later than that loses the announcement rather than delaying it. ⇒
/// the VERDICT moved onto `StocksMatchSettled`, which is rollback state stamped
/// with the match it is about — state has no cursor.
///
/// ⭐ THE ARMS STRADDLE `fully_confirmed` with everything else held still.
#[test]
fn the_winner_card_does_not_show_a_speculative_verdict() {
    use ambition_platformer2d::engine_core::ConfirmedFrameBoundary;

    let mut app = open_the_lobby();
    pick_and_start(&mut app, PREPARED_FIGHTER);
    wait_for_the_round_to_go_live(&mut app);
    assert!(
        app.world()
            .get_resource::<ConfirmedFrameBoundary>()
            .is_none(),
        "this host publishes a boundary of its own, so the values inserted below \
         are overwritten and neither arm means anything"
    );

    let card = |app: &App| -> Option<String> {
        app.world()
            .resource::<ambition_platformer2d::presentation::HudReadouts>()
            .get(&ambition_platformer2d::presentation::HudSlotId::from(
                ambition_demo_smash::SMASH_ANNOUNCE_HUD_SLOT,
            ))
            .map(|readout| readout.text().to_string())
    };
    let predicted = ConfirmedFrameBoundary {
        current: 120,
        confirmed: 100,
        session: 0,
    };
    let confirmed = ConfirmedFrameBoundary {
        current: 120,
        confirmed: 120,
        session: 0,
    };

    app.world_mut().insert_resource(predicted);
    let running = app
        .world()
        .get_resource::<ambition_platformer2d::versus_match::ActiveMatch>()
        .cloned()
        .expect("a live match");
    settle_the_match_by_knockout(&mut app);
    for _ in 0..30 {
        app.update();
        app.world_mut().insert_resource(predicted);
    }
    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::versus_match::StocksMatchSettled>()
            .is_some_and(|settled| settled.settled(&running)),
        "the match never settled, so the refusal below is about nothing"
    );
    assert_eq!(
        card(&app),
        None,
        "a verdict reached on a SPECULATIVE frame was put on the winner card — \
         and a HUD readout cannot be taken back"
    );

    app.world_mut().insert_resource(confirmed);
    for _ in 0..30 {
        app.update();
        app.world_mut().insert_resource(confirmed);
    }
    let shown = card(&app).unwrap_or_default();
    assert!(
        shown.starts_with("WINNER"),
        "a CONFIRMED verdict never reached the card ({shown:?}), so the guard \
         above is refusing everything rather than refusing predictions"
    );
}

/// Jon, 2026-08-25: *"Smash 'quit to title' quits to a DIFFERENT GAME — often
/// Ambition itself. From there a second quit does reach the real title screen."*
///
/// ⭐⭐ THE CONFIRM IS HELD, AND THAT IS THE WHOLE TEST. A one-frame tap PASSES
/// against the defect: the quit and the landing both happen while the key is
/// still down, and the phantom press arrives on the frame after the rebind that
/// leaving Smash triggers. Traced in this very fixture, before the fix:
///
/// ```text
/// f0 select=true   smash_gameplay      <- the real confirm on "Quit to Title"
/// f2 select=false  ambition_launcher   <- Smash's controls retracted, map
///                                        rebuilt, ActionState reset: NOT pressed
/// f3 select=true   ambition_launcher   <- a key nobody touched reads as a NEW press
/// f5 -             ambition_gameplay   <- the launcher launched row 0
/// ```
///
/// ⛔ WHICH IS WHY IT ASSERTS THE ROUTE OVER TIME rather than once. Sampling
/// after the hop lands on the launcher and calls it green; the launch is three
/// frames further on. `home` is the route this app actually booted to, so a
/// renamed launcher route cannot make the assertion vacuous.
///
/// Jon's second sentence is the fix's other half: quitting from Ambition always
/// reached the title because Ambition declares no layout, so there is no rebind
/// and no phantom. See `ambition_input::Rebound`.
#[test]
fn quit_to_title_from_a_smash_match_reaches_the_title_and_stays() {
    let mut app = shell_host_app();
    settle(&mut app);
    let home = active_route(&app);
    assert!(home.is_some(), "the host boots to a title route");

    launch_row(&mut app, "Smash Siblings");
    decide_a_solo_match(&mut app);
    settle(&mut app);
    assert_eq!(
        active_route(&app).as_deref(),
        Some(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE),
        "a match has to actually be running or the quit proves nothing"
    );

    // Escape opens the shell pause menu; walk to "Quit to Title" by NAME rather
    // than by a counted number of rows, so an added audio row cannot quietly
    // re-aim this at "Quit to Desktop".
    tap(&mut app, KeyCode::Escape);
    settle(&mut app);
    focus_pause_row(&mut app, "Quit to Title");

    // HELD, the way a hand holds it, and released well after the shell has landed.
    Buttonlike::press(&KeyCode::Enter, app.world_mut());
    let mut trail: Vec<Option<String>> = Vec::new();
    for frame in 0..150 {
        app.update();
        if frame == 20 {
            Buttonlike::release(&KeyCode::Enter, app.world_mut());
        }
        let now = active_route(&app);
        if trail.last() != Some(&now) {
            trail.push(now);
        }
    }

    // ONE hop, and it ends at the title. A trail with anything after `home` is
    // the defect: the launcher took a press nobody made and started a game.
    assert_eq!(
        trail,
        vec![
            Some(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE.to_owned()),
            home,
        ],
        "Quit to Title must reach the title screen and STAY there"
    );
}

/// Focus a pause control by its displayed label.
fn focus_pause_row(app: &mut App, label: &str) {
    use ambition_platformer2d::menu::{AnyMenuControl, MenuVisualState};

    fn has_label(world: &World, control: Entity, label: &str) -> bool {
        let mut pending = vec![control];
        while let Some(entity) = pending.pop() {
            if world.get::<Text>(entity).is_some_and(|text| text.0 == label) {
                return true;
            }
            if let Some(children) = world.get::<Children>(entity) {
                pending.extend(children.iter());
            }
        }
        false
    }

    let limit = app.world_mut().query_filtered::<Entity, With<AnyMenuControl>>()
        .iter(app.world()).count();
    for _ in 0..=limit {
        let world = app.world_mut();
        let mut query = world.query_filtered::<(Entity, &MenuVisualState), With<AnyMenuControl>>();
        let controls: Vec<_> = query.iter(world)
            .map(|(entity, state)| (entity, state.focused || state.selected)).collect();
        assert!(controls.iter().any(|(entity, _)| has_label(world, *entity, label)),
            "no pause control labelled {label:?}");
        if controls.iter().any(|(entity, focused)| *focused && has_label(world, *entity, label)) {
            return;
        }
        tap(app, KeyCode::ArrowDown);
    }
    panic!("the pause cursor did not reach {label:?}");
}

/// ⭐⭐ ONE MOVE, EACH GAME'S DAMAGE. The robot's moveset states Ambition's
/// damage (health: the jab deals 1, the forward smash 4), and its
/// `smash_fighter` facet states Smash's (percent: 3 and 15). The frames are the
/// same moves in both games; only the damage has two meanings.
///
/// This is the case that caused the split. Before it, both games read one
/// number, so balancing the robot for one game changed the other.
///
/// ⛔ AND A RE-WEAR IN THE MATCH KEEPS THE STAGE'S DAMAGE. A seated body that
/// re-wears its character (`RecharacterizeBody`, a content reload) resolves its
/// kit again through `WornKit::of`. The damage source is one of that
/// resolver's inputs for this reason: applied only at seating, a re-wear would
/// silently put the robot back on its home damage.
#[test]
fn the_robot_deals_health_damage_at_home_and_percent_on_a_smash_stage() {
    use ambition_platformer2d::characters::actor::{RecharacterizeBody, CharacterForm};
    use ambition_platformer2d::combat::moveset::ActorMoveset;
    use ambition_platformer2d::entity_catalog::MovesetContract;

    const ROBOT: &str = "player_robot_v3";
    let damage = |moveset: &MovesetContract, id: &str| -> i32 {
        moveset
            .moves
            .iter()
            .find(|spec| spec.id == id)
            .unwrap_or_else(|| panic!("the robot has no `{id}`"))
            .frame_data()
            .max_damage
    };

    let mut app = shell_host_app();
    settle(&mut app);
    // At home: the prepared kit, which every Ambition room's robot wears.
    let home = app
        .world()
        .resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>()
        .get(ROBOT)
        .expect("the host prepares the robot")
        .kit
        .baseline()
        .1;
    assert_eq!(
        (damage(&home, "jab"), damage(&home, "tilt_forward"), damage(&home, "smash_forward")),
        (1, 1, 4),
        "the robot's home damage is Ambition's health damage"
    );

    launch_row(&mut app, "Smash Siblings");
    settle(&mut app);
    pick_and_start(&mut app, ROBOT);
    wait_for_the_round_to_go_live(&mut app);
    let seated = |app: &mut App| -> (bevy::prelude::Entity, MovesetContract) {
        let world = app.world_mut();
        let mut q = world.query::<(bevy::prelude::Entity, &CharacterForm, &ActorMoveset)>();
        q.iter(world)
            .find(|(_, worn, _)| worn.id() == ROBOT)
            .map(|(entity, _, moveset)| (entity, moveset.0.clone()))
            .expect("no seated body is wearing the robot, so this measures nothing")
    };
    let (body, stage) = seated(&mut app);
    assert_eq!(
        (damage(&stage, "jab"), damage(&stage, "tilt_forward"), damage(&stage, "smash_forward")),
        (3, 6, 15),
        "a seated robot deals the percent its `smash_fighter` facet states"
    );

    app.world_mut().entity_mut(body).insert(RecharacterizeBody);
    for _ in 0..10 {
        app.update();
    }
    assert!(
        !app.world().entity(body).contains::<RecharacterizeBody>(),
        "the re-wear request was never consumed, so the row below proves nothing"
    );
    // THE BODY THAT RE-WORE, by entity: both seats may wear the robot.
    let rewear = app
        .world()
        .get::<ActorMoveset>(body)
        .expect("the re-worn body keeps a moveset")
        .0
        .clone();
    assert_eq!(
        damage(&rewear, "smash_forward"),
        15,
        "a re-wear during the match put the robot back on its home damage"
    );
}

/// What one visit to Mary-O did, read at fixed points of a fixed script.
#[derive(Debug, PartialEq)]
struct MaryOVisit {
    opened: String,
    after_running: String,
    after_the_pole: String,
    after_the_replay: String,
}

fn live_room(app: &App) -> Option<String> {
    ambition_platformer2d::world::rooms::sole_live_room_spec(app.world()).map(|spec| spec.id.clone())
}

/// Where she stands and what her level holds, rounded to a hundredth.
fn mary_o_reading(app: &mut App) -> String {
    use ambition_platformer2d::platformer::markers::PrimaryPlayer;
    let room = live_room(app).unwrap_or_default();
    let world = app.world_mut();
    let pos = world
        .query_filtered::<&ambition_platformer2d::engine_core::BodyKinematics, With<PrimaryPlayer>>()
        .iter(world)
        .next()
        .map(|body| body.pos)
        .expect("Mary-O has a controlled body");
    let level = world
        .query::<&ambition_demo_mary_o::MaryOLevelState>()
        .iter(world)
        .next()
        .map(|level| format!("time {:.2} score {} lives {}", level.time_remaining, level.score, level.lives))
        .expect("Mary-O's level keeps its state");
    format!("{room} at ({:.2}, {:.2}), {level}", pos.x, pos.y)
}

/// Launch Mary-O, run right for four seconds, finish 1-1 at its pole, replay
/// 1-2 once, and go home.
fn visit_mary_o(app: &mut App) -> MaryOVisit {
    use ambition_platformer2d::platformer::markers::PrimaryPlayer;
    launch_row(app, "Mary-O");
    for _ in 0..240 {
        if live_room(app).is_some() {
            break;
        }
        app.update();
    }
    let opened = live_room(app).expect("Mary-O opened a room");
    for frame in 0..240 {
        let mut press = ambition_platformer2d::input::ControlFrame::default();
        press.axis_x = 1.0;
        press.right_pressed = true;
        press.set_pressed(ControlButton::JUMP, frame % 24 == 0);
        press.set_held(ControlButton::JUMP, frame % 24 < 8);
        ambition_platformer2d::sim::drive_control_frame(app.world_mut(), press);
        app.update();
    }
    ambition_platformer2d::sim::drive_control_frame(app.world_mut(), Default::default());
    let after_running = mary_o_reading(app);

    // The room transition: carried to 1-1's own pole, the level takes her on.
    let goal = ambition_demo_mary_o::goal_entry_for_room(&opened);
    {
        let world = app.world_mut();
        let mut body = world
            .query_filtered::<&mut ambition_platformer2d::engine_core::BodyKinematics, With<PrimaryPlayer>>()
            .iter_mut(world)
            .next()
            .expect("Mary-O has a controlled body");
        body.pos = goal;
        body.vel = ambition_platformer2d::engine_core::Vec2::ZERO;
    }
    for _ in 0..1800 {
        app.update();
        if live_room(app).is_some_and(|room| room != opened) {
            break;
        }
    }
    for _ in 0..30 {
        app.update();
    }
    let after_the_pole = mary_o_reading(app);

    app.world_mut()
        .write_message(ambition_platformer2d::session::reset::RoomReplayRequested::manual());
    for _ in 0..30 {
        app.update();
    }
    let after_the_replay = mary_o_reading(app);

    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(app);
    MaryOVisit { opened, after_running, after_the_pole, after_the_replay }
}

/// A game plays the same on its second visit, after two other games had the
/// host: Ambition, Mary-O, Smash, Mary-O. Each game's rules sleep while
/// another plays (`a_games_simulation_systems_sleep_outside_its_rooms`), so
/// a rule that missed its game's arrival or kept state from its last visit
/// would show here as a second visit that differs from the first.
#[test]
fn mary_o_plays_the_same_after_ambition_and_smash_had_the_host() {
    let mut app = shell_host_app();
    settle(&mut app);

    launch_row(&mut app, "Ambition");
    for _ in 0..240 {
        if live_room(&app).is_some() {
            break;
        }
        app.update();
    }
    assert!(live_room(&app).is_some(), "Ambition opened no room");
    for _ in 0..60 {
        app.update();
    }
    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);

    let first = visit_mary_o(&mut app);
    assert_ne!(first.opened, "", "the premise: Mary-O opened a room");
    assert!(
        !first.after_the_pole.starts_with(&first.opened),
        "the premise: finishing {} took her to another level ({})",
        first.opened,
        first.after_the_pole
    );

    launch_row(&mut app, "Smash Siblings");
    decide_a_solo_match(&mut app);
    ambition_app::app::readiness::step_until_ready(&mut app, ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)
        .unwrap_or_else(|missing| panic!("{} was not ready: {missing:?}", ambition_demo_smash::SMASH_GAMEPLAY_ROUTE));
    assert_eq!(
        active_route(&app).as_deref(),
        Some(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE),
        "the premise: a Smash match started"
    );
    for _ in 0..120 {
        app.update();
    }
    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);

    let second = visit_mary_o(&mut app);
    assert_eq!(second, first, "Mary-O's second visit differs from her first");
}

/// The phone profiler must reach an actual all-CPU Smash round through the
/// production hosted select -> gameplay transition, without touch/gamepad
/// events. A profile of character select is not evidence about Smash FPS.
#[test]
fn an_unattended_smash_profile_enters_a_live_all_cpu_round() {
    assert_unattended_smash_profile_enters_live_match("smash", 2);
}

fn assert_unattended_smash_profile_enters_live_match(profile: &str, expected_seats: usize) {
    use ambition_platformer2d::actor::{ControllerBinding, MatchParticipantRoster, MatchSeat};
    use ambition_platformer2d::characters::control::ControlHolds;
    use ambition_platformer2d::input::SessionSeatingSource;
    let mut app = shell_host_app_booting_to(Some(ambition_demo_smash::SMASH_SELECT_ROUTE));
    ambition_platformer2d::scripted_input::install_autoplay(&mut app, profile);

    let mut went_live = false;
    for _ in 0..700 {
        app.update();
        if active_route(&app).as_deref() != Some(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE) {
            continue;
        }
        let mut seated_query = app.world_mut().query::<&MatchSeat>();
        let seated = seated_query.iter(app.world()).count();
        let mut held_query = app.world_mut().query_filtered::<&MatchSeat, With<ControlHolds>>();
        let held = held_query.iter(app.world()).count();
        if seated == expected_seats && held == 0 {
            went_live = true;
            break;
        }
    }
    assert!(went_live, "autoplay captured a menu, held ceremony, or empty stage");
    let roster = app.world().resource::<MatchParticipantRoster>();
    assert_eq!(roster.participants.len(), expected_seats);
    assert_eq!(roster.rules.stocks, Some(40));
    assert!(roster.participants.iter().all(|participant| {
        matches!(&participant.controller, ControllerBinding::Cpu { .. })
    }));
    assert!(matches!(
        app.world().resource::<SessionSeatingSource>(),
        SessionSeatingSource::Decided { channels, .. } if channels.channels() == 0
    ));
    // A merely populated stage with idle brains could still be cheap and
    // produce a false performance baseline. They must actually move.
    let start = seat_positions(&mut app);
    for _ in 0..300 {
        app.update();
    }
    let moved = seat_positions(&mut app)
        .iter()
        .zip(&start)
        .map(|(now, then)| (now - then).abs())
        .fold(0.0_f32, f32::max);
    assert!(moved > 1.0, "autoplay CPUs never moved in the measured match");
}
