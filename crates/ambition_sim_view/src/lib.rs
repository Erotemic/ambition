//! Plain-data observation boundary over simulation state.
//!
//! Tick views read authoritative state at the end of simulation. Frame views
//! sample the latest state after the frame's simulation steps. Observers read
//! these views through the same one-way boundary.

use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
/// Squashed bodies, for presentation (crushing C6).
pub mod squash_view;
pub mod affordances;
mod anim_index;
mod attack_vfx_view;
pub mod camera_policy;
pub mod camera_snapshot;
#[cfg(all(test, feature = "simulation"))]
mod camera_scenarios;
mod combat_geometry_view;
pub mod combat_geometry_observer;
mod body_geometry_observer;
pub mod geometry_inspection;
#[cfg(feature = "simulation")]
pub mod interaction_reach_observer;
mod control_prompt;
mod defense_view;
#[cfg(feature = "dialogue")]
mod dialog_view;
mod facts;
mod status_facts;
pub use status_facts::BodyStatusFacts;
mod live_room_rows;
pub mod local_view;
mod passage_view;
mod tall_mount;
mod pose_view;
pub mod presented_pose;
mod rollback_registration;
pub mod talking;
mod view_index;
mod trail_snapshot;
pub use trail_snapshot::{TrailSnapshot, TrailStrip, TrailStripState};
#[cfg(feature = "simulation")]
pub use trail_snapshot::snapshot_emitted_trails;

pub use anim_index::{
    ActorAnimFrame, ActorRoadBody, ActorRoadBodyItem, ActorAnimIndex, BossFrameIndex, BossFrameView,
    ClipRequest, ClipTime, HazardLaneFact, ACTOR_ROAD_WRITER, SMASH_CHARGE_CLIP,
};
pub use combat_geometry_view::{
    rebuild_combat_strikes_view, CombatBodyGeometry, CombatBodyGeometryView, CombatGeometryView,
    CombatRayView, CombatStrikeGeometryView, CombatStrikesView, HurtboxSource,
};
pub use control_prompt::{
    derive_weapon_readiness, project_interact_verb, project_prompt_readiness, publish_frontend_context_prompt,
    rebuild_control_prompt,
    ControlContextKind, ControlPrompt, ControlPromptRebuilt, LegendPiece, PromptEntry, PromptNaming,
    LEGEND_ACTION_OPEN,
};
// Re-exported so `ControlPrompt` consumers (the touch overlay) can name the
// slot vocabulary without a direct `entity_catalog` dep.
pub use ambition_entity_catalog::action_scheme::{ActionId, ControlSlot, VisualId};
pub use attack_vfx_view::{rebuild_attack_vfx_views, AttackVfxView};
pub use camera_snapshot::{local_view_facts, CameraViewState, PresentedViewState};
pub use defense_view::{defense_cue_causes, DefenseCueCauses};
#[cfg(feature = "dialogue")]
pub use dialog_view::{
    rebuild_dialog_view, rebuild_slot_dialog_views, CutsceneLineView, DialogControls, DialogView, SlotDialogView,
};
#[cfg(all(feature = "dialogue", feature = "simulation"))]
pub use dialog_view::rebuild_cutscene_line_views;
#[cfg(feature = "dialogue")]
pub use ambition_dialog::DialogConfirmAction;

/// Dialogue facts are ready for this frame's presenters.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DialogViewSync;
pub use facts::*;
pub use local_view::{
    compose_local_views, resolve_view_subjects, AdaptiveSplit, spawn_local_view,
    the_only_view, BoundLocalView, LocalView, LocalViewId, PlacedByLiveRoomSplit,
    PresentedForView, PresentsView, ResolvedViewSubject, SplitForLiveRoom, ViewParticipant,
    ViewPlacement, ViewSubject, ViewsOnHand,
};
#[cfg(feature = "simulation")]
pub use local_view::split_views_by_live_room;
pub use passage_view::{GateRipple, PassageLookView, PassageViews};
pub use tall_mount::TallMounts;
#[cfg(feature = "simulation")]
use passage_view::rebuild_passage_views;
pub use pose_view::{FootSupport, FootSupports, StopClock, TurnClock};
pub use pose_view::{
    mark_bodies_the_death_look_took, rebuild_launched_bodies_view, TakenByDeathLook, rebuild_shield_views, BodyPoseView, ReactionHold, GuardBreakFact, GuardBreaksView, PoseGeometry, LaunchedBodiesView,
    LaunchedBodyFact, ShieldRingFact, ShieldRingsView, LOOK_UP_CLIP, LOOK_DOWN_CLIP,
};
pub use presented_pose::{
    DeclaredPoseWarps, PresentationPhase, CrossingLeg, PresentedCrossing, PresentedFeaturePoses, PresentedPose, PresentedPosePlugin, PresentedPoseSet,
    PresentedPoseStage,
};
pub use view_index::{
    BreakableView,
    rebuild_actor_render_index,
    rebuild_nameplate_index, ActorRenderIndex, ActorRenderView, BossRenderIndex, BossRenderView, BossStageView,
    DomainFeatureRows, GroundItemRows, FeatureView, FeatureViewIndex, OrderBlock, SeverCutsView, NameplateFact, NameplateIndex,
    StatedFeatureViews,
};

pub use view_index::rebuild_feature_view_index;

/// Publish observation views on their readers' clocks. Keep tick observations
/// and animation clocks in the simulation.
pub struct FeatureViewSyncSchedulePlugin;

/// Publish render data from the last simulation step in this frame.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameViewSync;

impl bevy::prelude::Plugin for FeatureViewSyncSchedulePlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        let sim = app.sim_schedule();
        use bevy::prelude::IntoScheduleConfigs;
        // Owned here (anti-god rule 5): the plugin that rebuilds the index
        // initializes it; consumers only read.
        //
        // ⛔ THESE THREE USED TO BE INITIALISED BY THE RUNTIME while their nine
        // siblings below were initialised here, and the rule above was stated in
        // this file the whole time. `rebuild_feature_view_index`,
        // `rebuild_actor_render_index` and `rebuild_boss_render_index` are
        // scheduled a few lines down, so this plugin is where the rule says they
        // belong. A capability that cannot initialise its own state is one the
        // composition layer has to know about — see
        // `docs/planning/engine/architecture.md` (decomposition doctrine).
        app.init_resource::<ambition_platformer2d_shared_tangle::markers::FramedCast>();
        app.init_resource::<ambition_platformer2d_shared_tangle::markers::CastFramingTuning>();
        app.init_resource::<view_index::FeatureViewIndex>();
        app.init_resource::<view_index::SeverCutsView>();
        app.init_resource::<view_index::StatedFeatureViews>();
        app.init_resource::<view_index::ActorRenderIndex>();
        app.init_resource::<view_index::BossRenderIndex>();
        app.init_resource::<ActorAnimIndex>();
        app.init_resource::<talking::TalkingBodies>();
        app.init_resource::<ShieldRingsView>();
        app.init_resource::<LaunchedBodiesView>();
        app.init_resource::<squash_view::SquashedViews>();
        app.init_resource::<GuardBreaksView>();
        app.init_resource::<BossFrameIndex>();
        app.init_resource::<NameplateIndex>();
        #[cfg(feature = "dialogue")]
        {
            app.init_resource::<DialogView>();
            app.add_systems(bevy::prelude::Update,
                (
                    rebuild_dialog_view,
                    rebuild_slot_dialog_views,
                    #[cfg(feature = "simulation")]
                    rebuild_cutscene_line_views,
                ).in_set(DialogViewSync)
                    .after(ambition_dialog::DialogFrameSet::Narrative));
            app.add_systems(bevy::prelude::Update,
                talking::speakers_of_the_boxes_talk.in_set(FrameViewSync).after(DialogViewSync)
                    .after(talking::advance_talking_bodies).before(anim_index::rebuild_actor_anim_index));
        }
        app.init_resource::<ControlPrompt>();
        app.init_resource::<PassageViews>();
        app.init_resource::<CombatStrikesView>();
        // What F1 and headless inspection read of it (GOBS-1).
        combat_geometry_observer::install(app);
        body_geometry_observer::install(app);
        #[cfg(feature = "simulation")]
        interaction_reach_observer::install(app);
        // The frontend half of the prompt: while a startup/launcher context
        // owns the participant's actions, the owning surface's cue labels the
        // confirm control (the sim-side rebuild yields on those frames).
        // Frame clock, between cue publication and the input consumers.
        app.add_systems(
            bevy::prelude::Update,
            publish_frontend_context_prompt
                .after(ambition_input::InputSet::PublishCues)
                .before(ambition_input::InputSet::Consume),
        );
        use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase;
        app.configure_sets(
            bevy::prelude::Update,
            FrameViewSync
                .in_set(PresentedPoseSet)
                .after(Platformer2dSimulationPhase::FeatureViewSync)
                .before(presented_pose::PresentedPoseStage::Resample)
                .before(Platformer2dSimulationPhase::PresentationVisualSync),
        );
        app.add_systems(
            bevy::prelude::Update,
            (
                (rebuild_feature_view_index, rebuild_nameplate_index).chain(),
                pose_view::rebuild_body_pose_views,
                (talking::advance_talking_bodies, anim_index::rebuild_actor_anim_index).chain(),
                rebuild_actor_render_index,
                // A host with no character catalog (an SDK game) has no forms
                // to resolve, and the system needs the catalog.
                rebuild_attack_vfx_views.run_if(bevy::prelude::resource_exists::<
                    ambition_characters::actor::character_catalog::CharacterCatalog>),
                rebuild_combat_strikes_view,
                squash_view::rebuild_squashed_views,
            )
                .in_set(FrameViewSync),
        );
        app.configure_sets(
            bevy::prelude::Update,
            DomainFeatureRows
                .in_set(FrameViewSync)
                .after(facts::rebuild_dynamic_feature_views)
                .after(facts::rebuild_held_item_view)
                .after(facts::rebuild_hostile_wielded_items_view)
                .before(rebuild_feature_view_index),
        );
        app.configure_sets(bevy::prelude::Update, GroundItemRows.in_set(DomainFeatureRows));
        app.add_systems(
            bevy::prelude::Update,
            (rebuild_shield_views, rebuild_launched_bodies_view)
                .after(PresentedPoseSet)
                .before(Platformer2dSimulationPhase::PresentationVisualSync),
        );
        app.add_systems(
            sim,
            (
                // Overlay clocks advance right before their one reader
                // rebuilds the pose snapshot (§A9 ordering, preserved). The
                // overlay ADVANCE mutates sim components, so it stays defined
                // in the sim heart; this plugin only schedules it.
                #[cfg(feature = "simulation")]
                (
                    ambition_platformer2d_actor::body::advance_body_anim_overlay_clocks,
                    anim_index::advance_actor_anim_poses,
                )
                    .chain(),
                #[cfg(feature = "simulation")]
                pose_view::advance_body_pose_history
                    .after(ambition_platformer2d_actor::body::advance_body_anim_overlay_clocks),
                #[cfg(not(feature = "simulation"))]
                (anim_index::advance_actor_anim_poses, pose_view::advance_body_pose_history).chain(),
                mark_bodies_the_death_look_took,
                // A body in a passage draws what its passage says, over the
                // pose the rebuild picked.
                #[cfg(feature = "simulation")]
                rebuild_passage_views
                    .after(pose_view::advance_body_pose_history)
                    .after(anim_index::advance_actor_anim_poses),
                // "What does each control do right now" for the controlled
                // subject — the touch overlay reads this instead of the sim.
                rebuild_control_prompt.in_set(ControlPromptRebuilt),
                // ⛔ AFTER the rebuild, and OUTSIDE its cache. The rebuild skips
                // quiet frames on purpose; a fire-rate floor decays every tick,
                // so reading it in there would re-derive the scheme all the way
                // through every recharge.
                derive_weapon_readiness.before(project_prompt_readiness),
                project_prompt_readiness.after(ControlPromptRebuilt),
                // The Interact verb follows the nearest interactable, which
                // moves as the body walks: also outside the cache.
                project_interact_verb
                    .after(ControlPromptRebuilt)
                    .after(affordances::AffordancesSystemSet::Compute),
            )
                .in_set(Platformer2dSimulationPhase::FeatureViewSync),
        );
    }
}

// Domain-owned rollback declaration; the host supplies the backend registrar.
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct SimViewDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for SimViewDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
}

#[cfg(test)]
mod moving_view_tests;

#[cfg(test)]
#[path = "../../ambition_input/tests/support/catalog.rs"]
mod fixture_catalog;
