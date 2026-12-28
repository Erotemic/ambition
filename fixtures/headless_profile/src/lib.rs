//! The smallest thing A9 calls a supported profile: a body that moves against
//! world geometry, with no renderer, no audio, no inventory, no encounters and
//! no game content.
//!
//! # What it deliberately does NOT ask for
//!
//! Its manifest names `ambition_platformer2d` with `default-features = false`
//! and no feature list. Anything in its compile closure is something the engine
//! supplies implicitly, and that is the measurement — see the A9 row.
//!
//! # Why it is a separate fixture from `minimal_game`
//!
//! `minimal_game` boots BOTH faces from one module on purpose, and its windowed
//! arm is the slice-B leak it was written to pin. That makes it the windowed
//! sentinel: it asks for the renderer, so the renderer is legitimately in its
//! closure and no ratchet built on it can say a featureless consumer links none.

use ambition_platformer2d::app::prelude::*;

pub const HEADLESS_EXPERIENCE: &str = "headless_profile";

/// The entire game: one walker, one floor.
#[derive(Default)]
pub struct HeadlessModule;

impl GameModule for HeadlessModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest::new(HEADLESS_EXPERIENCE)
    }

    fn define(&self, module: &mut ModuleDraft) {
        module
            .game(
                GameDescription::new(HEADLESS_EXPERIENCE, "Headless Profile")
                    .summary("A body and a floor — the A9 minimum, and nothing else")
                    .start(experience::ROOM_ID, experience::CHARACTER_ID),
            )
            .characters(experience::ROSTER_RON)
            .no_audio()
            .rooms(vec![experience::room()]);
    }
}

pub mod experience;
