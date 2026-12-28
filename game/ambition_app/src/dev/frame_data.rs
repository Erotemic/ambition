//! Frame data, live: every move in play as a training display prints it.
//!
//! The combat overlay's phase bar (F1, `Combat` preset) shows where a move's
//! clock is against its windows. This panel prints the numbers: the frame the
//! move is on, the frame it hits on, its active frames and its recovery
//! (`MoveFrameReadout`). With the frame-step panel beside it, a move can be
//! walked one frame at a time and read.
//!
//! Under the moves it prints the exchange: the combo on each fighter, the
//! frame advantage of the last contact and the guard that is left
//! (`ExchangeLog`). Its buttons put a Smash match back to its start on a
//! chosen percent. They write the simulation, so they are off while a peer is
//! connected. The dummies are on the select screen's CPU button.

use ambition_platformer2d::actor::MatchSeat;
use ambition_platformer2d::combat::exchange::{self, ExchangeLog};
use ambition_platformer2d::combat::moveset::frame_readout::MoveFrameReadout;
use ambition_platformer2d::combat::moveset::MovePlayback;
use ambition_platformer2d::dev_tools::dev_tools::DeveloperTools;
use ambition_platformer2d::platformer::schedule::{GameplaySimulationRoot, SimScheduleExt as _};
use bevy::prelude::*;
use bevy_inspector_egui::bevy_egui::{egui, EguiContext, EguiPrimaryContextPass, PrimaryEguiContext};

pub(crate) struct FrameDataPanelPlugin;

impl Plugin for FrameDataPanelPlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        app.init_resource::<ExchangeLog>()
            .add_systems(sim, log_the_exchange.after(GameplaySimulationRoot))
            .add_systems(EguiPrimaryContextPass, frame_data_ui);
    }
}

fn panel_is_open(world: &World) -> bool {
    world.get_resource::<DeveloperTools>().is_some_and(|tools| tools.inspector_visible)
}

/// Log the exchange while the panel is open, from the tick that it opened.
fn log_the_exchange(world: &mut World, mut was_open: Local<bool>) {
    let open = panel_is_open(world);
    if open && !*was_open {
        *world.resource_mut::<ExchangeLog>() = ExchangeLog::default();
    }
    *was_open = open;
    if open {
        exchange::observe_exchange(world);
    }
}

/// Every move in play, one line each, seats first in seat order.
fn readouts(world: &mut World) -> Vec<String> {
    let hz = ambition_platformer2d::runtime::SIM_TICK_HZ as f32;
    let mut rows: Vec<(Option<usize>, String)> = world
        .query::<(Entity, &MovePlayback, Option<&MatchSeat>, Option<&Name>)>()
        .iter(world)
        .map(|(body, playback, seat, name)| {
            let who = match (seat, name) {
                (Some(seat), _) => format!("P{}", seat.0 + 1),
                (None, Some(name)) => name.to_string(),
                (None, None) => format!("{body}"),
            };
            (seat.map(|seat| seat.0), format!("{who}: {}", MoveFrameReadout::of(playback, hz).line()))
        })
        .collect();
    rows.sort_by(|a, b| (a.0.is_none(), a.0, &a.1).cmp(&(b.0.is_none(), b.0, &b.1)));
    rows.into_iter().map(|(_, line)| line).collect()
}

/// The combo on each fighter, its guard, and the last contact's advantage.
fn exchange_lines(world: &mut World) -> Vec<String> {
    let fighters = exchange::sample(world);
    let log = world.resource::<ExchangeLog>();
    let mut lines: Vec<String> = fighters
        .iter()
        .map(|(&seat, fighter)| {
            let combo = log.combo(seat);
            let mut line = format!("P{}: {}%  hit by {} for {}", seat + 1, fighter.damage_taken, combo.hits, combo.damage);
            if let Some(late) = combo.late_by {
                line.push_str(&format!("  ({late} f late for a longer combo)"));
            }
            if let Some(shield) = fighter.shield {
                line.push_str(&format!("  shield {:.0}%", shield * 100.0));
            }
            line
        })
        .collect();
    if let Some(last) = log.last_advantage() {
        let how = if last.blocked { "blocked" } else { "hit" };
        lines.push(format!("P{} is {:+} on {how} against P{}", last.attacker + 1, last.ticks, last.victim + 1));
    }
    lines
}

/// Put the match back to its start on `percent`, and start the local rollback
/// timeline again from there.
fn reset_match(world: &mut World, percent: u32) {
    use ambition_demo_smash::training::{reset_fighters, TrainingReset};
    use bevy::ecs::system::RunSystemOnce;
    if let Err(problem) = world.run_system_once_with(reset_fighters, TrainingReset::at_percent(percent)) {
        warn!("the training reset did not run: {problem}");
        return;
    }
    ambition_platformer2d::rollback::rebase_local_timeline_onto_published_content(world);
}

fn frame_data_ui(world: &mut World) {
    if !panel_is_open(world) {
        return;
    }
    let Ok(context) = world
        .query_filtered::<&mut EguiContext, With<PrimaryEguiContext>>()
        .single(world)
    else {
        return;
    };
    let mut context = context.clone();
    let tick = world
        .get_resource::<ambition_platformer2d::sim::SimTick>()
        .map(|tick| tick.get());
    let lines = readouts(world);
    let exchange = exchange_lines(world);
    let may_reset = !exchange.is_empty() && ambition_platformer2d::rollback::locally_rebasable_timeline(world);
    let mut reset = None;
    egui::Window::new("Frame data")
        .default_width(520.0)
        .resizable(true)
        .show(context.get_mut(), |ui| {
            if let Some(tick) = tick {
                ui.label(format!("sim tick {tick}"));
            }
            if lines.is_empty() {
                ui.label("no move in play");
            }
            for line in &lines {
                ui.monospace(line);
            }
            if exchange.is_empty() {
                return;
            }
            ui.separator();
            for line in &exchange {
                ui.monospace(line);
            }
            ui.add_enabled_ui(may_reset, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Reset the fighters on");
                    for percent in [0, 50, 100, 150] {
                        if ui.button(format!("{percent}%")).clicked() {
                            reset = Some(percent);
                        }
                    }
                });
            });
        });
    if let Some(percent) = reset {
        reset_match(world, percent);
    }
}
