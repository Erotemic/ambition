//! Movement engine tests, split by topic.
//!
//! Submodules:
//! - [`clock`] — sim-vs-control clock separation, tiny-dt safety.
//! - [`ability_gates`] — pure "ability flag controls behavior" sanity.
//! - [`blink`] — press / hold / precision aim / soft-wall pass / grace.
//! - [`glide_and_air`] — glide cap, fast-fall, fly toggle, pogo.
//! - [`wall_collision`] — one-way, wall-jump, wall-cling, side-contact.
//! - [`climbing`] — ladder regions and Climbing body mode.
//! - [`ledge_grab`] — ledge grab latch + climb completion.
//! - [`combat_actions`] — dodge roll and shield/parry.
//! - [`jump_squat`] — authored grounded startup before a jump takes off.
//!
//! Shared fixtures (`step_scratch`, `test_world`) live here;
//! submodules reach them via `super::`. Each test constructs a
//! `BodyClusterScratch` via
//! `BodyClusterScratch::new_with_abilities(spawn, abilities)` and
//! drives it through the cluster-native `_scratch` entry points.

use super::*;
use crate::body_clusters::BodyClusterScratch;
#[allow(unused_imports)]
use crate::test_support::*;
use crate::{Vec2, World};

pub(super) fn step_scratch(
    world: &World,
    scratch: &mut BodyClusterScratch,
    input: InputState,
) -> FrameEvents {
    update_player_with_tuning_scratch(world, scratch, input, 1.0 / 60.0, TEST_TUNING)
}

pub(super) fn test_world() -> World {
    let w = 1600.0;
    let h = 900.0;
    World {
        name: "movement test world".to_string(),
        size: Vec2::new(w, h),
        spawn: Vec2::new(210.0, h - 95.0),
        blocks: (vec![
            crate::world::Block::solid("floor", Vec2::new(0.0, h - 48.0), Vec2::new(w, 48.0)),
            crate::world::Block::solid("left wall", Vec2::new(0.0, 0.0), Vec2::new(36.0, h)),
            crate::world::Block::solid("right wall", Vec2::new(w - 36.0, 0.0), Vec2::new(36.0, h)),
            crate::world::Block::solid("ceiling", Vec2::new(0.0, 0.0), Vec2::new(w, 24.0)),
        ]).into(),
        water_regions: Vec::new(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
    }
}

mod ability_gates;
mod adhesive_crawler;
mod balance;
mod blink;
mod c4_reaction_seams;
mod chart_change;
mod classic_platformer;
mod climbing;
mod clock;
mod combat_actions;
mod contacts;
mod crush;
mod dash_styles;
mod glide_and_air;
mod hazard_footprint;
mod hazard_sweep;
mod jump_squat;
mod ledge_grab;
mod slopes;
mod step_box_world_reads;
mod stopping;
mod support_frame;
mod submerged;
mod swimming;
mod sweep_sample;
mod transit_record;
mod wall_collision;
mod water_through_openings;
mod wire;
mod grapple;
mod world_edges;
