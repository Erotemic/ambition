//! Reusable developer-tooling state and simulation-side logic.
//!
//! Owns:
//!
//! - [`dev_tools`] — the [`DeveloperTools`](dev_tools::DeveloperTools) debug/
//!   gizmo toggle resource, the reflected editable player-tuning / ability /
//!   stats resources + their engine conversions, the movement/debug profile
//!   enums, and the inspector-visibility run conditions. Plus the live-edit
//!   sync systems that push inspector edits onto the authoritative player body
//!   (they name body clusters and controller authority).
//! - [`profiling`] — the startup profiler marks (read by audio + setup).
//! - [`runtime_census`] — the profiling-only workload censuses (off unless
//!   `AMBITION_PROFILE_CENSUS` is set) and the clock every census samples on.
//! - [`persistence`] — `DeveloperTools` disk persistence (developer.ron).
//! - [`contribute_editable_ability_mask`] — the simulation system that offers the
//!   admitted ability mask and temporary grants to controlled bodies.
//!
//! Presentation UI remains in `ambition_app`; gameplay tracing remains with the
//! simulation state it samples.

pub mod brain_override;
pub mod dev_tools;
/// The authored world file's mtime watch + reload status — the state half of
/// the Developer page's auto-apply row.
pub mod hot_reload;
pub mod persistence;
pub mod perception_extent;
pub mod population_cap;
pub mod profiling;
/// Profiling-only allocation and archetype-churn attribution (`perf_probe` feature).
#[cfg(feature = "perf_probe")]
pub mod perf_probe;
/// The profiling-only workload censuses and the shared census clock they sample on.
pub mod runtime_census;
pub mod sim_plugin;

pub use hot_reload::{apply_saved_edits, poll_world_source_changes, saved_edits_apply, WorldSourceHotReload};
pub use persistence::DeveloperPersistenceSchedulePlugin;
pub use sim_plugin::{DevInspectorMirrorSet, DevToolsSimPlugin};

use bevy::prelude::*;

use ambition_characters::control::DrivingParticipant;
use dev_tools::EditableAbilitySet;

/// Marker type that owns the editable ability-set domain in
/// `PendingMechanicalEdits`. Identity is the type, not the label; see
/// `MechanicalDomain`.
pub struct EditableAbilitySetDomain;

pub fn ability_set_domain() -> ambition_platformer2d_core::MechanicalDomain {
    ambition_platformer2d_core::MechanicalDomain::of::<EditableAbilitySetDomain>(
        "editable_ability_set",
    )
}

/// Whether god mode's master switch is on. A composition without developer
/// tools has no god mode to turn off, and admits what the editor holds.
fn god_mode_on(developer: Option<&dev_tools::DeveloperTools>) -> bool {
    developer.is_none_or(|developer| developer.god_mode.enabled)
}

/// The mask and access grant to admit: the editor's selection, with God Blink
/// and All Abilities withheld while god mode is off.
fn admitted_selection(editable: &EditableAbilitySet, god_mode: bool) -> (ambition_platformer2d_core::AbilitySet, bool) {
    let mut mask = editable.as_engine();
    if !god_mode {
        mask.unrestricted_blink = false;
    }
    (mask, editable.unlock_all_abilities && god_mode)
}

/// Raise a changed developer ability selection as a proposal.
///
/// Runs in `PreUpdate`, not the sim schedule. Reading the live
/// `EditableAbilitySet` inside `GgrsSchedule` would apply the current inspector
/// value to body state that a rewind had just restored.
pub fn propose_editable_abilities(
    editable: Res<EditableAbilitySet>,
    active: Res<dev_tools::ActiveEditableAbilityMask>,
    mut pending: ResMut<ambition_platformer2d_core::PendingMechanicalEdits>,
    mut developer: Option<ResMut<dev_tools::DeveloperTools>>,
    owner: Option<Res<ambition_persistence::save::SaveOwner>>,
    // God mode's master switch as last seen: turning it over re-admits the mask.
    mut last_god_mode: Local<Option<bool>>,
) {
    let god_mode = god_mode_on(developer.as_deref());
    let god_mode_turned = last_god_mode.replace(god_mode).is_some_and(|last| last != god_mode);
    // Exclude `is_added`: Bevy counts insertion as a change, and the mirror is
    // inserted before content seeds. Proposing that would stop the new session on
    // frame one.
    let edited = editable.is_changed() && !editable.is_added();
    if !edited && !god_mode_turned {
        return;
    }
    if let Some(developer) = developer.as_mut().filter(|_| edited) {
        developer.unlock_all_abilities = editable.unlock_all_abilities;
    }
    if let (Some(developer), Some(owner)) = (developer.as_mut().filter(|_| edited), owner.as_deref()) {
        let selected = developer.god_blink_experiences.contains(owner.current());
        if selected != editable.unrestricted_blink {
            if editable.unrestricted_blink {
                developer
                    .god_blink_experiences
                    .insert(owner.current().to_owned());
            } else {
                developer.god_blink_experiences.remove(owner.current());
            }
        }
    }
    let (mask, unlock_all_abilities) = admitted_selection(&editable, god_mode);
    if active.mask == Some(mask) && active.unlock_all_abilities == unlock_all_abilities {
        pending.take(ability_set_domain());
        return;
    }
    pending.propose(ability_set_domain());
}

/// Restore this experience's preference through the mechanical edit admission.
pub fn reset_editable_abilities_on_activation(
    mut activated: MessageReader<ambition_platformer2d_shared_tangle::lifecycle::SessionScopeActivated>,
    mut editable: ResMut<EditableAbilitySet>,
    mut active: ResMut<dev_tools::ActiveEditableAbilityMask>,
    mut pending: ResMut<ambition_platformer2d_core::PendingMechanicalEdits>,
    developer: Option<Res<dev_tools::DeveloperTools>>,
    owner: Option<Res<ambition_persistence::save::SaveOwner>>,
) {
    if activated.read().count() == 0 {
        return;
    }
    let defaults = EditableAbilitySet::default();
    let god_blink = developer
        .as_deref()
        .zip(owner.as_deref())
        .is_some_and(|(developer, owner)| developer.god_blink_experiences.contains(owner.current()));
    *editable = EditableAbilitySet {
        unrestricted_blink: god_blink,
        unlock_all_abilities: developer.as_deref().map_or(true, |dev| dev.unlock_all_abilities),
        ..defaults
    };
    active.mask = Some(defaults.as_engine());
    active.unlock_all_abilities = false;
    pending.take(ability_set_domain());
    // A stored preference cannot bypass a peer host's mechanical edit policy.
    let (mask, unlock_all_abilities) = admitted_selection(&editable, god_mode_on(developer.as_deref()));
    if mask.unrestricted_blink || unlock_all_abilities {
        pending.propose(ability_set_domain());
    }
}

/// Admit a developer ability selection. It touches no body.
///
/// Admission and projection are separate, as for `ActivePlayerBodyProfile`.
/// Admission belongs to the host frame and the rollback mutation boundary.
/// Projection must follow body existence, so a body rebuilt during the
/// simulation (reset, room load) gets its abilities on the same tick. See
/// [`contribute_editable_ability_mask`].
pub fn admit_editable_abilities(
    editable_abilities: Res<EditableAbilitySet>,
    mut active_mask: ResMut<dev_tools::ActiveEditableAbilityMask>,
    admission: Option<Res<ambition_platformer2d_core::MechanicalEditAdmission>>,
    mut pending: ResMut<ambition_platformer2d_core::PendingMechanicalEdits>,
    developer: Option<Res<dev_tools::DeveloperTools>>,
) {
    let (mask, unlock_all_abilities) = admitted_selection(&editable_abilities, god_mode_on(developer.as_deref()));
    let proposed = pending.is_pending(ability_set_domain());
    if proposed
        && matches!(
            admission.as_deref(),
            Some(ambition_platformer2d_core::MechanicalEditAdmission::Refuse)
        )
    {
        return;
    }
    if proposed {
        active_mask.mask = Some(mask);
        active_mask.unlock_all_abilities = unlock_all_abilities;
        pending.take(ability_set_domain());
    } else if active_mask.mask.is_none() {
        // Seed the baseline when nothing is pending. The continuous `base ∩ mask`
        // reconciliation is not a mechanical edit and must work from frame one.
        active_mask.mask = Some(mask);
        active_mask.unlock_all_abilities = unlock_all_abilities
            && !matches!(admission.as_deref(), Some(ambition_platformer2d_core::MechanicalEditAdmission::Refuse));
    }
}

/// Ask for the powers god mode states (none while it is off). The core
/// publisher admits them like any mechanical edit. Runs in
/// `MechanicalEditSet::Propose`.
pub fn propose_god_mode_powers(
    developer: Res<dev_tools::DeveloperTools>,
    mut proposed: ResMut<ambition_platformer2d_core::developer_powers::ProposedDeveloperPowers>,
    mut pending: ResMut<ambition_platformer2d_core::PendingMechanicalEdits>,
) {
    ambition_platformer2d_core::developer_powers::propose_developer_powers(
        developer.god_mode.powers(),
        &mut proposed,
        &mut pending,
    );
}

/// This crate's key in the primary player's [`AbilityContributions`].
///
/// [`AbilityContributions`]: ambition_platformer2d_core::AbilityContributions
pub const EDITABLE_ABILITY_MASK: &str = "dev.editable_ability_mask";

/// Apply the admitted mask and access grants to controlled bodies. Physical
/// limits still apply. `project_body_abilities` computes the result.
///
/// It runs in the simulation, where bodies are built, so a new body gets its
/// admitted abilities on the same tick. It reads the mask, not the editor
/// resource (see [`dev_tools::ActiveEditableAbilityMask`]). While an edit
/// awaits admission, bodies use the last admitted value. A control handoff
/// still withdraws the old body's contribution.
pub fn contribute_editable_ability_mask(
    active_mask: Res<dev_tools::ActiveEditableAbilityMask>,
    mut bodies: Query<(Option<&ambition_platformer2d_core::AbilityBase>, &mut ambition_platformer2d_core::AbilityContributions, Has<DrivingParticipant>)>,
) {
    let Some(mask) = active_mask.mask else {
        return;
    };
    use ambition_platformer2d_core::{AbilityContribution, AbilityGrant};
    let god_blink = mask.unrestricted_blink;
    let granted = if god_blink { AbilityGrant::GodBlink.to_set() } else { ambition_platformer2d_core::AbilitySet::NONE };
    let ceiling = AbilityContribution::Ceiling(ambition_platformer2d_core::AbilitySet {
        unrestricted_blink: true,
        ..mask.union(granted)
    });
    const GOD_BLINK: &str = "dev.god_blink";
    const ALL_ABILITIES: &str = "dev.all_abilities";
    for (base, mut contributions, controlled) in &mut bodies {
        if !controlled {
            for key in [EDITABLE_ABILITY_MASK, GOD_BLINK, ALL_ABILITIES] {
                if contributions.get(key).is_some() { contributions.clear(key); }
            }
            continue;
        }
        if contributions.get(EDITABLE_ABILITY_MASK) != Some(ceiling) {
            contributions.set(EDITABLE_ABILITY_MASK, ceiling);
        }
        if let Some(base) = base.filter(|_| active_mask.unlock_all_abilities) {
            contributions.set(ALL_ABILITIES, AbilityContribution::AccessGrant(
                base.abilities,
            ));
        } else {
            contributions.clear(ALL_ABILITIES);
        }
        if god_blink {
            let grant = AbilityContribution::Lend(granted);
            if contributions.get(GOD_BLINK) != Some(grant) {
                contributions.set(GOD_BLINK, grant);
            }
        } else if contributions.get(GOD_BLINK).is_some() {
            contributions.clear(GOD_BLINK);
        }
    }
}

/// Developer/debug state: debug flags and the HUD flash timer. Keyboard preset
/// selection is owned by persisted user settings, not duplicated here.
#[derive(Resource)]
pub struct DeveloperRuntimeState {
    pub debug: bool,
    pub slowmo: bool,
    /// How far slow-motion slows the sim clock when [`Self::slowmo`] is on.
    pub slowmo_scale: f32,
    pub preset_flash: f32,
}

/// Ask the clock to slow while developer slow-motion is on.
///
/// The dev crate sends a `ClockRequester::DevTool` request; the kernel does
/// not read developer state. `RegimePolicy` grants it in `Solo` and denies it
/// in `RLDeterministic` and `Cinematic`. `apply_clock_scale_requests` takes
/// the `min`, so the strongest slowdown wins and order does not matter.
///
/// Write every frame, not on the toggle edge: requests are reduced per frame,
/// so a one-shot write is replaced by the default on the next tick.
pub fn request_developer_slow_motion(
    dev_state: bevy::prelude::Res<DeveloperRuntimeState>,
    mut writer: bevy::prelude::MessageWriter<ambition_time::time_control::ClockScaleRequest>,
) {
    if !dev_state.slowmo {
        return;
    }
    writer.write(ambition_time::time_control::ClockScaleRequest {
        domain: ambition_time::ClockDomain::SimClock,
        scale: dev_state.slowmo_scale,
        requester: ambition_time::time_control::ClockRequester::DevTool,
        reason: "dev_slowmo",
    });
}

/// Wind down the HUD's preset flash.
///
/// The value is written by a room commit and read by the app's HUD; nothing in
/// the sim reads it.
///
/// Runs in `Update` on the render clock, not in the sim schedule. It is not
/// rollback state, so in a rewinding schedule each resimulated tick would
/// decay it again.
pub fn decay_developer_presentation_flash(
    time: ambition_time::PresentationTime,
    mut dev_state: bevy::prelude::ResMut<DeveloperRuntimeState>,
) {
    dev_state.preset_flash = (dev_state.preset_flash - time.wall_dt()).max(0.0);
}

impl Default for DeveloperRuntimeState {
    fn default() -> Self {
        Self {
            debug: false,
            slowmo: false,
            // The value it carried in the feel table.
            slowmo_scale: 0.25,
            preset_flash: 1.2,
        }
    }
}

impl DeveloperRuntimeState {
    pub fn debug_enabled(&self) -> bool {
        self.debug
    }
}

/// Which layers of the combat overlay to draw.
///
/// The layers are independent because the questions are. "Is this volume
/// inside the sprite?" needs the art; "where does this reach?" is easier
/// without it; "why did this miss?" wants hurtboxes without strikes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CombatOverlayLayers {
    /// The rendered character art. Off draws the world grid instead, which is
    /// what `DebugArtMode::Hidden` means.
    pub art: bool,
    /// The coarse collision envelope and the effective hurtboxes.
    pub hurtboxes: bool,
    /// Live strike volumes and the move/timing readout.
    pub strikes: bool,
}

impl Default for CombatOverlayLayers {
    /// Everything: the preset a tool asking for "the combat overlay" means.
    fn default() -> Self {
        Self {
            art: true,
            hurtboxes: true,
            strikes: true,
        }
    }
}

/// Turn the combat overlay on, everywhere it is gated.
///
/// The gizmo pass has three gates: the debug flag, the gizmo toggle, and the
/// per-view fields. All are off in a plain build, and missing any one gives a
/// picture with no hit volumes. Tools that want combat geometry call this, so
/// the gates are listed in one place.
///
/// Idempotent: safe to call every frame, which is what a capture tool must do —
/// settings load and the developer-tools default both write this state, so a
/// startup-only write is a race against whichever of them runs last.
pub fn force_combat_overlay(
    state: &mut DeveloperRuntimeState,
    tools: &mut dev_tools::DeveloperTools,
    layers: CombatOverlayLayers,
) {
    if !state.debug {
        state.debug = true;
    }
    if !tools.gizmos_enabled {
        tools.gizmos_enabled = true;
    }
    if tools.debug_view_mode != dev_tools::DebugViewMode::Combat {
        tools.apply_debug_view_mode(dev_tools::DebugViewMode::Combat, false);
    }
    let mut providers = Vec::new();
    if layers.hurtboxes {
        providers.extend(["body.material", "combat.hurt", "combat.breakables"]);
    }
    if layers.strikes {
        providers.extend(["combat.strikes", "combat.move_preview", "combat.projectiles", "combat.contact"]);
    }
    if tools.observed_geometry_only.is_some()
        || tools.show_observed_geometry != !providers.is_empty()
        || tools.observed_geometry_preset != providers
        || !tools.observed_geometry_excluded.is_empty()
    {
        tools.set_observed_geometry_preset(!providers.is_empty(), &providers);
    }
    tools.observed_geometry_subject = dev_tools::GeometrySubjectSelection::Room;
    tools.show_feature_hitboxes = false;
    tools.show_player_hitbox = layers.hurtboxes;
    tools.show_combat_preview = layers.strikes;
    tools.debug_art_mode = match (layers.art, tools.debug_art_mode) {
        (false, _) => dev_tools::DebugArtMode::Hidden,
        (true, dev_tools::DebugArtMode::Hidden) => dev_tools::DebugArtMode::Normal,
        (true, mode) => mode,
    };
}

#[cfg(test)]
mod ability_admission_tests {
    use super::*;

    /// Turning god mode off withholds God Blink and All Abilities and every
    /// power, and turning it on again restores the selections it kept.
    #[test]
    fn the_god_mode_master_switch_gates_every_power_and_keeps_the_selections() {
        let mut developer = dev_tools::DeveloperTools::default();
        developer.god_mode.undying = true;
        developer.god_mode.open_locked_doors = true;
        let editable = EditableAbilitySet { unrestricted_blink: true, unlock_all_abilities: true, ..Default::default() };

        let (mask, unlock) = admitted_selection(&editable, god_mode_on(Some(&developer)));
        assert!(mask.unrestricted_blink && unlock);
        assert!(developer.god_mode.powers().undying && developer.god_mode.powers().open_locked_doors);

        developer.god_mode.enabled = false;
        let (mask, unlock) = admitted_selection(&editable, god_mode_on(Some(&developer)));
        assert!(!mask.unrestricted_blink && !unlock);
        assert_eq!(developer.god_mode.powers(), ambition_platformer2d_core::DeveloperPowers::default());
        assert!(developer.god_mode.undying, "the selection is kept while god mode is off");
    }

    #[test]
    fn developer_ability_overrides_end_at_the_next_session() {
        use ambition_characters::control::PlayerSlot;
        use ambition_platformer2d_core::{AbilityContributions, AbilitySet};
        use ambition_platformer2d_shared_tangle::lifecycle::{SessionScopeActivated, SessionScopeId};

        let mut app = App::new();
        app.init_resource::<EditableAbilitySet>();
        app.init_resource::<dev_tools::ActiveEditableAbilityMask>();
        app.init_resource::<ambition_platformer2d_core::PendingMechanicalEdits>();
        app.add_message::<SessionScopeActivated>();
        app.add_systems(
            PreUpdate,
            (propose_editable_abilities, admit_editable_abilities, contribute_editable_ability_mask).chain(),
        );
        app.add_systems(Update, reset_editable_abilities_on_activation);
        let body = app.world_mut().spawn((
            DrivingParticipant(PlayerSlot(0)), AbilityContributions::default(),
        )).id();
        app.update();
        {
            let mut editable = app.world_mut().resource_mut::<EditableAbilitySet>();
            editable.unrestricted_blink = true;
            editable.jump = false;
        }
        app.update();
        let base = AbilitySet::basic();
        let effective = |app: &App, entity| {
            app.world().get::<AbilityContributions>(entity).unwrap().apply(base)
        };
        assert!(effective(&app, body).unrestricted_blink);
        assert!(!effective(&app, body).jump);

        // A new body within the session keeps the admitted override.
        let rebuilt = app.world_mut().spawn((
            DrivingParticipant(PlayerSlot(1)), AbilityContributions::default(),
        )).id();
        app.update();
        assert!(effective(&app, rebuilt).unrestricted_blink);

        app.world_mut().write_message(SessionScopeActivated(SessionScopeId(2)));
        app.update();
        let next = app.world_mut().spawn((
            DrivingParticipant(PlayerSlot(0)), AbilityContributions::default(),
        )).id();
        app.update();
        for entity in [body, rebuilt, next] {
            assert_eq!(effective(&app, entity), base);
        }
        assert!(!app.world().resource::<EditableAbilitySet>().unrestricted_blink);
        assert!(!app.world().resource::<ambition_platformer2d_core::PendingMechanicalEdits>()
            .is_pending(ability_set_domain()));
    }

    /// Admission must not depend on a body existing. Otherwise an edit proposed
    /// while the primary player is absent stays pending and re-enters the
    /// admission decision every frame. The fixture has no player on purpose. The
    /// projection half is covered by `avatar::starting_character::tests::live_refresh`.
    #[test]
    fn an_ability_edit_is_admitted_with_no_player_to_project_onto() {
        let mut app = App::new();
        app.init_resource::<EditableAbilitySet>();
        app.init_resource::<dev_tools::ActiveEditableAbilityMask>();
        app.init_resource::<ambition_platformer2d_core::PendingMechanicalEdits>();
        app.init_resource::<ambition_platformer2d_core::MechanicalEditAdmission>();
        app.add_systems(Update, (admit_editable_abilities, contribute_editable_ability_mask).chain());

        // A mask that differs from the default, so "it arrived" is a real
        // difference rather than two defaults agreeing.
        let default_mask = EditableAbilitySet::default();
        {
            let mut editable = app.world_mut().resource_mut::<EditableAbilitySet>();
            editable.double_jump = !default_mask.double_jump;
        }
        let proposed = app.world().resource::<EditableAbilitySet>().as_engine();
        assert_ne!(
            proposed,
            default_mask.as_engine(),
            "the fixture proposed the default mask, so the assertion below would \
             hold whether or not anything was admitted",
        );
        app.world_mut()
            .resource_mut::<ambition_platformer2d_core::PendingMechanicalEdits>()
            .propose(ability_set_domain());

        app.update();

        assert!(
            !app.world()
                .resource::<ambition_platformer2d_core::PendingMechanicalEdits>()
                .is_pending(ability_set_domain()),
            "the proposal is STILL pending with no player in the world, so it \
             re-enters the admission/rebase decision on every frame until a body \
             happens to exist",
        );
        assert_eq!(
            app.world()
                .resource::<dev_tools::ActiveEditableAbilityMask>()
                .mask,
            Some(proposed),
            "nothing recorded WHAT was admitted, so a body built later projects \
             whatever the editor panel holds at that moment instead",
        );
    }

    #[test]
    fn god_blink_is_lent_to_controlled_bodies_and_withdrawn_without_changing_their_base() {
        use ambition_platformer2d_core::{AbilityContributions, AbilitySet};
        use ambition_characters::control::PlayerSlot;
        let mut app = App::new();
        app.init_resource::<EditableAbilitySet>();
        app.init_resource::<dev_tools::ActiveEditableAbilityMask>();
        app.init_resource::<ambition_platformer2d_core::PendingMechanicalEdits>();
        app.add_systems(Update, (admit_editable_abilities, contribute_editable_ability_mask).chain());
        let bodies: Vec<_> = [PlayerSlot(0), PlayerSlot(1)].into_iter().map(|seat| {
            app.world_mut().spawn((DrivingParticipant(seat), AbilityContributions::default())).id()
        }).collect();
        {
            let mut editable = app.world_mut().resource_mut::<EditableAbilitySet>();
            editable.blink = false;
            editable.precision_blink = false;
        }
        app.update();
        let base = AbilitySet::basic();
        let effective = |app: &App, body| app.world().get::<AbilityContributions>(body).unwrap().apply(base);
        assert!(!effective(&app, bodies[0]).unrestricted_blink);
        app.world_mut().resource_mut::<EditableAbilitySet>().unrestricted_blink = true;
        app.world_mut().resource_mut::<ambition_platformer2d_core::PendingMechanicalEdits>().propose(ability_set_domain());
        app.update();
        for body in &bodies {
            let set = effective(&app, *body);
            assert!(set.blink && set.precision_blink && set.unrestricted_blink);
        }
        app.insert_resource(ambition_platformer2d_core::MechanicalEditAdmission::Refuse);
        app.world_mut().resource_mut::<ambition_platformer2d_core::PendingMechanicalEdits>().propose(ability_set_domain());
        app.world_mut().entity_mut(bodies[1]).remove::<DrivingParticipant>();
        app.update();
        assert_eq!(effective(&app, bodies[1]), base);
        assert!(effective(&app, bodies[0]).unrestricted_blink);
        app.insert_resource(ambition_platformer2d_core::MechanicalEditAdmission::Publish);
        app.world_mut().resource_mut::<EditableAbilitySet>().unrestricted_blink = false;
        app.world_mut().resource_mut::<ambition_platformer2d_core::PendingMechanicalEdits>().propose(ability_set_domain());
        app.update();
        for body in bodies { assert_eq!(effective(&app, body), base); }
    }

    #[test]
    fn god_blink_preserves_each_acquired_blink_tier_and_upgrades_made_while_active() {
        use ambition_platformer2d_core::{AbilityContributions, AbilitySet, AbilityGrant};
        use ambition_characters::control::PlayerSlot;
        let tiers = [AbilityGrant::Blink, AbilityGrant::PrecisionBlink, AbilityGrant::BlinkThroughWalls];
        for acquired in [AbilitySet::NONE,
            tiers[0].to_set(),
            tiers[0].to_set().union(tiers[1].to_set()),
            tiers[0].to_set().union(tiers[1].to_set()).union(tiers[2].to_set())] {
            let mut app = App::new();
            app.init_resource::<EditableAbilitySet>();
            app.init_resource::<dev_tools::ActiveEditableAbilityMask>();
            app.init_resource::<ambition_platformer2d_core::PendingMechanicalEdits>();
            app.add_systems(Update, (admit_editable_abilities, contribute_editable_ability_mask).chain());
            let body = app.world_mut().spawn((DrivingParticipant(PlayerSlot(0)), AbilityContributions::default())).id();
            let effective = |app: &App, base| app.world().get::<AbilityContributions>(body).unwrap().apply(base);
            app.update();
            assert_eq!(effective(&app, acquired), acquired);
            app.world_mut().resource_mut::<EditableAbilitySet>().unrestricted_blink = true;
            app.world_mut().resource_mut::<ambition_platformer2d_core::PendingMechanicalEdits>().propose(ability_set_domain());
            app.update();
            let lent = effective(&app, acquired);
            assert!(lent.unrestricted_blink);
            assert_eq!(lent.blink_through_soft_walls, acquired.blink_through_soft_walls);
            assert_eq!(lent.blink_through_hard_walls, acquired.blink_through_hard_walls);
            let upgraded = acquired.union(AbilityGrant::PrecisionBlink.to_set());
            app.world_mut().resource_mut::<EditableAbilitySet>().unrestricted_blink = false;
            app.world_mut().resource_mut::<ambition_platformer2d_core::PendingMechanicalEdits>().propose(ability_set_domain());
            app.update();
            assert_eq!(effective(&app, acquired), acquired);
            assert_eq!(effective(&app, upgraded), upgraded);
        }
    }

    /// A refused edit is not admitted. This fails if admission drained the domain
    /// unconditionally.
    #[test]
    fn a_refused_ability_edit_stays_pending_and_admits_nothing() {
        let mut app = App::new();
        app.init_resource::<EditableAbilitySet>();
        app.init_resource::<dev_tools::ActiveEditableAbilityMask>();
        app.init_resource::<ambition_platformer2d_core::PendingMechanicalEdits>();
        app.insert_resource(ambition_platformer2d_core::MechanicalEditAdmission::Refuse);
        app.add_systems(Update, (admit_editable_abilities, contribute_editable_ability_mask).chain());
        app.world_mut()
            .resource_mut::<ambition_platformer2d_core::PendingMechanicalEdits>()
            .propose(ability_set_domain());

        app.update();

        assert!(
            app.world()
                .resource::<ambition_platformer2d_core::PendingMechanicalEdits>()
                .is_pending(ability_set_domain()),
            "a REFUSED edit was drained: the refusal became a front door the \
             unadmitted value walks through",
        );
        assert_eq!(
            app.world()
                .resource::<dev_tools::ActiveEditableAbilityMask>()
                .mask,
            None,
            "a refused edit was recorded as the admitted mask",
        );
    }
}

#[cfg(test)]
mod developer_runtime_state_tests {
    use super::*;

    #[test]
    fn debug_overlay_defaults_off_for_every_game() {
        assert!(!DeveloperRuntimeState::default().debug);
    }

    /// The HUD flash winds down.
    ///
    /// The decay itself is tested here. Other `DevToolsSimPlugin` systems need
    /// resources from crates this one does not depend on, so the registration is
    /// checked in the shipped app (see below).
    #[test]
    fn the_developer_flash_decays_through_a_system_this_crate_registers() {
        use bevy::prelude::*;

        // 1. The decay, and its floor. A HUD that tests `> 0.0` needs the clamp.
        let mut world = World::new();
        world.insert_resource(DeveloperRuntimeState {
            preset_flash: 0.05,
            ..Default::default()
        });
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_millis(20));
        world.insert_resource(time);
        world.insert_resource(ambition_time::ClockState::default());
        let mut run =
            bevy::ecs::system::IntoSystem::into_system(decay_developer_presentation_flash);
        run.initialize(&mut world);
        run.run((), &mut world).expect("the decay system runs");
        let once = world.resource::<DeveloperRuntimeState>().preset_flash;
        assert!(once < 0.05, "the flash did not wind down at all: {once}");
        run.run((), &mut world).expect("the decay system runs");
        run.run((), &mut world).expect("the decay system runs");
        assert_eq!(
            world.resource::<DeveloperRuntimeState>().preset_flash,
            0.0,
            "the flash ran past zero, so a HUD asking `> 0.0` never stops drawing it"
        );

        // 2. The registration guard is `the_developer_hud_flash_still_winds_down`
        //    in `game/ambition_app/tests/`, which boots a real app. A bare
        //    `App::new()` cannot run this plugin's schedule, and without a Bevy debug
        //    feature the graph does not report system names.
    }
}
