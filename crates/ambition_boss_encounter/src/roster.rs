//! The lib's generic boss-encounter base.
//!
//! The actor crate (`ambition_characters::boss_encounter`) owns the spec
//! schema and the phase state machine. Named boss encounter specs are
//! content: they live in `ambition_content/assets/data/boss_encounters/*.ron`
//! and are contributed through `ambition_content::bosses::register` into the
//! App-local `BossCatalog`. This module keeps only `gradient_sentinel`, the
//! in-lib generic fallback that `BossProfile::generic` clones for an unknown
//! boss id. It has no RON of its own (it is the default).

use super::BossEncounterSpec;

/// The generic boss-encounter base, as an extension trait over the machinery schema.
pub trait BossSpecRoster: Sized {
    fn gradient_sentinel() -> Self;
}

impl BossSpecRoster for BossEncounterSpec {
    fn gradient_sentinel() -> Self {
        Self {
            id: "gradient_sentinel".into(),
            name: "Gradient Sentinel".into(),
            max_hp: 36,
            phase1_to_transition_hp: 0.66,
            phase2_to_enrage_hp: 0.22,
            intro_seconds: 2.4,
            transition_seconds: 1.6,
            enrage_seconds: 0.0,
            phase_shockwave: true,
            // Gradient Sentinel: violin track from the first beat of every phase, including Intro.
            music_intro: "fast_paced_violin_boss".into(),
            music_phase1: "fast_paced_violin_boss".into(),
            music_phase2: "fast_paced_violin_boss".into(),
            music_enrage: "fast_paced_violin_boss".into(),
            intro_scene: None,
            music_intro_from: 0.0,
            // The generic base carries no bespoke External gates.
            extra_phase_triggers: Vec::new(),
            wake_radius: None,
            slow_motion_finish: false,
            quiet_finish: false,
            name_card: Default::default(),
            successors_wake: Default::default(),
            scale: 1.0,
            escort: false,
            retry_from_transition: false,
        }
    }
}
