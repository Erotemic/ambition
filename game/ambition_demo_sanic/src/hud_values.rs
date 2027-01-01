//! The values that his HUD file (`assets/data/hud.ron`) names beside the
//! engine's: the clock of the act and its two cards.

use ambition_platformer2d::content::{hole, ShownText};
use ambition_platformer2d::presentation::gameplay_presentation::{
    HudSourceAppExt, HudSubject, HudValue, HudWhose,
};
use bevy::prelude::*;

use crate::{SanicActPhase, SanicActState};

pub fn install(app: &mut App) {
    app.hud_source("sanic.act_time", HudWhose::Shared, "the clock of the act; it stops at the goal", |world, _, _| {
        Some(HudValue::Text(crate::act_clock_text(match phase(world)? {
            SanicActPhase::Running => act(world)?.elapsed,
            SanicActPhase::Cleared { time, .. } => time,
        })))
    })
    .hud_source("sanic.act_title", HudWhose::Body, "the name of the act, for its first seconds", title)
    .hud_source("sanic.act_results", HudWhose::Shared, "the tally of the act, once it is cleared", |world, _, _| {
        let SanicActPhase::Cleared { time, rings, .. } = phase(world)? else { return None };
        let pack = crate::pack::PACK.selected_in(world);
        Some(HudValue::Text(results_card(crate::rules::sanic_rules_in(&pack), crate::text::sanic_text_in(&pack), time, rings)))
    });
}

fn act(world: &World) -> Option<&SanicActState> {
    world.try_query::<&SanicActState>()?.iter(world).next()
}

fn phase(world: &World) -> Option<SanicActPhase> {
    act(world).map(|act| act.phase.clone())
}

fn title(world: &World, runner: HudSubject, _: &str) -> Option<HudValue> {
    let pack = crate::pack::PACK.selected_in(world);
    let rules = crate::rules::sanic_rules_in(&pack);
    let act = act(world).filter(|act| matches!(act.phase, SanicActPhase::Running) && act.elapsed < rules.act.title_seconds);
    act?;
    let spec = ambition_platformer2d::world::rooms::live_room_spec_of(world, runner.body?)?;
    let (name, number) = crate::act_title(rules, &spec.id)?;
    Some(HudValue::Text(title_card(crate::text::sanic_text_in(&pack), &name, number)))
}

/// The card while an act is young: its name and its number.
pub fn title_card(text: &ShownText, name: &str, number: u8) -> String {
    text.fill("card.act_title", &[hole("name", &name), hole("number", &number)])
}

/// The card when an act is cleared after `time` seconds with `rings` held.
pub fn results_card(rules: &crate::rules::SanicRules, text: &ShownText, time: f32, rings: i32) -> String {
    text.fill(
        "card.act_clear",
        &[hole("time", &crate::act_time_text(time)), hole("rings", &rings), hole("score", &crate::act_score(rules, time, rings))],
    )
}
