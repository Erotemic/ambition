//! The lines Smash shows, as data in its pack (`assets/data/smash_text.ron`):
//! the match's cards, the select screen, the pause offer and the launcher row.
//!
//! The demo declares each line and the holes it fills ([`SmashText`]), so the
//! pack's compile refuses a line the file leaves out, a line no code shows,
//! and a hole no code fills, each named by its key.

use ambition_platformer2d::content::{lowered_shown_text, shown_text_schema, SchemaRegistration, ShownText, TextKey, TextKeys};

/// The authored FILE kind: the lines the demo shows.
pub const SMASH_TEXT_SCHEMA: &str = "smash_text";

/// Each line Smash shows.
pub struct SmashText;

impl TextKeys for SmashText {
    const KEYS: &'static [TextKey] = &[
        TextKey::with("banner.winner", &["name"]),
        TextKey::plain("results.winner"),
        TextKey::plain("results.knockouts"),
        TextKey::plain("results.falls"),
        TextKey::plain("results.dealt"),
        TextKey::plain("banner.draw"),
        TextKey::plain("banner.no_contest"),
        TextKey::plain("announce.sudden_death"),
        TextKey::plain("announce.go"),
        TextKey::plain("pause.exit_label"),
        TextKey::plain("pause.exit_detail"),
        TextKey::plain("prompt.choose"),
        TextKey::plain("launcher.label"),
        TextKey::plain("launcher.description"),
        TextKey::plain("launcher.preparing"),
        TextKey::plain("select.title"),
        TextKey::plain("select.back"),
        TextKey::plain("select.start"),
        TextKey::plain("select.random"),
        TextKey::with("select.slot", &["number"]),
        TextKey::with("select.stage", &["stage"]),
        TextKey::with("select.stocks", &["stocks"]),
        TextKey::with("select.clock", &["clock"]),
        TextKey::with("select.handicap", &["percent"]),
        TextKey::with("select.cpu_level", &["level"]),
        TextKey::plain("select.solo"),
        TextKey::plain("select.team_attack_off"),
        TextKey::plain("select.team_attack_on"),
        TextKey::plain("select.hazards_off"),
        TextKey::plain("select.hazards_on"),
        TextKey::plain("select.not_playing"),
        TextKey::with("select.controller", &["number"]),
        TextKey::plain("select.cpu"),
        TextKey::plain("select.keyboard"),
        TextKey::with("select.pad", &["number"]),
        TextKey::with("select.pad_missing", &["number"]),
        TextKey::plain("select.needs_two"),
        TextKey::plain("select.drag_tokens"),
        TextKey::plain("select.one_team"),
        TextKey::with("select.refused", &["refusal"]),
        TextKey::plain("select.ready"),
    ];
}

/// The schema, for the pack's `content_pack! { schemas: [..] }`.
pub fn smash_text_schema() -> SchemaRegistration {
    shown_text_schema::<SmashText>(
        SMASH_TEXT_SCHEMA,
        "smash_demo",
        "The lines the Smash demo shows: the match's cards, the select screen, the pause offer and the launcher row.",
    )
}

/// The lines, as the demo's pack states them.
pub fn smash_text(packs: &ambition_platformer2d::content::SelectedPacks) -> ambition_platformer2d::content::PackRow<ShownText> {
    smash_text_of(packs.of(&crate::smash_pack::PACK))
}

/// [`smash_text`] in `generation`: what a caller with no system boundary reads.
pub fn smash_text_of(generation: ambition_platformer2d::content::PackGeneration) -> ambition_platformer2d::content::PackRow<ShownText> {
    generation.row(smash_text_in)
}

/// [`smash_text`] in `pack`.
pub(crate) fn smash_text_in(pack: &ambition_platformer2d::content::PreparedContentPack) -> &ShownText {
    lowered_shown_text(pack, SMASH_TEXT_SCHEMA)
        .expect("the demo's pack states its lines (`data/smash_text.ron`)")
}

/// The line `key`.
pub fn line(selected_pack: &ambition_platformer2d::content::PreparedContentPack, key: &str) -> String {
    crate::text::smash_text_in(selected_pack).line(key).to_string()
}
