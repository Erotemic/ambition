//! The lines Ambition shows, as data in its pack (`data/ambition_text.ron`):
//! its launcher row and the words of its dialogue box. The host's cover is the host's (`ambition_app`'s
//! `host_text.ron`), not the game's.
//!
//! The game declares each line and the holes it fills ([`AmbitionText`]), so
//! the pack's compile refuses a line the file leaves out, a line no code
//! shows, and a hole no code fills, each named by its key.

use ambition_content_pack::{
    lowered_shown_text, shown_text_schema, PreparedContentPack, SchemaRegistration, ShownText, TextKey, TextKeys,
};

/// The authored FILE kind: the lines Ambition shows.
pub const AMBITION_TEXT_SCHEMA: &str = "ambition_text";

/// Each line Ambition shows.
pub struct AmbitionText;

impl TextKeys for AmbitionText {
    const KEYS: &'static [TextKey] = &[
        TextKey::plain("launcher.label"),
        TextKey::plain("launcher.description"),
        TextKey::plain("launcher.preparing"),
        TextKey::with("dialog.continue_hint", &["confirm", "close"]),
        TextKey::with("dialog.choice_hint", &["up", "down", "confirm", "close"]),
        TextKey::with("dialog.choice_touch_hint", &["confirm", "close"]),
        TextKey::plain("dialog.up"),
        TextKey::plain("dialog.down"),
        TextKey::with("dialog.reveal_hint", &["confirm", "close"]),
        TextKey::with("dialog.wait_hint", &["close"]),
        TextKey::with("dialog.close_hint", &["confirm", "close"]),
        TextKey::with("dialog.close_action", &["back"]),
        TextKey::with("dialog.cutscene_hint", &["confirm", "back"]),
        TextKey::plain("dialog.join"),
        TextKey::plain("dialog.interact"),
        TextKey::plain("dialog.confirm"),
        TextKey::plain("dialog.back"),
        TextKey::plain("dialog.unknown_speaker"),
        TextKey::plain("dialog.more_before"),
        TextKey::plain("dialog.more_after"),
        TextKey::with("dialog.choices", &["first", "last", "total"]),
    ];
}

/// The schema, for Ambition's pack.
pub fn ambition_text_schema() -> SchemaRegistration {
    shown_text_schema::<AmbitionText>(
        AMBITION_TEXT_SCHEMA,
        super::AMBITION_CAPABILITY,
        "The lines Ambition shows: its launcher row and the words of its dialogue box.",
    )
}

/// The lines `pack` states, or `None` when it declares no `ambition_text`
/// source.
pub fn lowered_ambition_text(pack: &PreparedContentPack) -> Option<ShownText> {
    lowered_shown_text(pack, AMBITION_TEXT_SCHEMA).cloned()
}
