//! Developer-page toggle plumbing for the cube menu's System tab: the read/
//! write context structs and the snapshot/apply functions shared with the
//! pause-menu Developer rows.

use super::*;

/// The set of resources the Developer screen reads/writes. The dev-toggle path
/// spans THREE resources: most toggles live on `DeveloperTools`, but the global
/// debug flags live on [`DeveloperRuntimeState`] and the LDtk hot-reload toggle
/// lives on [`WorldSourceHotReload`] — mirroring the pause-menu Developer page,
/// which aggregates the same three. Bundled so [`dev_snapshot`] /
/// [`apply_dev_toggle`] stay single-source for every Developer row.
pub(crate) struct DevToggleRead<'a> {
    pub(crate) abilities: Option<&'a ambition_platformer2d::dev_tools::dev_tools::EditableAbilitySet>,
    pub(crate) dev: &'a ambition_platformer2d::dev_tools::dev_tools::DeveloperTools,
    pub(crate) dev_state: &'a ambition_platformer2d::dev_tools::DeveloperRuntimeState,
    pub(crate) ldtk_reload: &'a ambition_platformer2d::dev_tools::WorldSourceHotReload,
    // The Menu Backend row mirrors the `\` hotkey; its value label is the active
    // frontend (Grid / Cube), read from `InventoryUiBackend`.
    pub(crate) backend: InventoryUiBackend,
    // The Portal FX row's live effect (view cones / masks / off). Option so
    // fixtures without the resource still render the row (as "n/a").
    #[cfg(feature = "portal_render")]
    pub(crate) portal_effect: Option<&'a ambition_platformer2d::portal_presentation::PortalEffectSelection>,
    // Portal camera continuity's live mode. Option so fixtures/non-portal
    // builds render the row as unavailable without storing a duplicate default.
    #[cfg(feature = "portal_render")]
    pub(crate) portal_camera:
        Option<&'a ambition_platformer2d::portal_presentation::PortalCameraContinuitySelection>,
    // The Gravity row's ambient direction (down/left/up/right). Option so
    // fixtures without the resource still render the row (as "n/a").
    pub(crate) base_gravity: Option<&'a ambition_platformer2d::world::BaseGravity>,
    // The live room whose ambient the row shows and the cycle turns.
    pub(crate) gravity_room: Option<ambition_platformer2d::platformer::lifecycle::LiveRoomInstance>,
    // The game's day and time, for the rows that move it. `None` in a game
    // with no days.
    pub(crate) day_time: Option<(
        ambition_platformer2d::menu::map::browser::MapTime,
        ambition_platformer2d::time::DayPhase,
    )>,
}

pub(crate) struct DevToggleWrite<'a> {
    pub(crate) abilities: Option<&'a mut ambition_platformer2d::dev_tools::dev_tools::EditableAbilitySet>,
    pub(crate) dev: &'a mut ambition_platformer2d::dev_tools::dev_tools::DeveloperTools,
    pub(crate) dev_state: &'a mut ambition_platformer2d::dev_tools::DeveloperRuntimeState,
    pub(crate) ldtk_reload: &'a mut ambition_platformer2d::dev_tools::WorldSourceHotReload,
    pub(crate) backend: &'a mut InventoryUiBackend,
    #[cfg(feature = "portal_render")]
    pub(crate) portal_effect: Option<&'a mut ambition_platformer2d::portal_presentation::PortalEffectSelection>,
    #[cfg(feature = "portal_render")]
    pub(crate) portal_camera:
        Option<&'a mut ambition_platformer2d::portal_presentation::PortalCameraContinuitySelection>,
    // The Gravity row PUBLISHES a request as a host intent; the sim applies it
    // (`BaseGravity` is rollback state). `None` in a fixture without the
    // gravity plugin, where the row is a no-op.
    pub(crate) gravity_requests: Option<&'a mut dyn AmbientGravitySink>,
    // The day-clock rows ask through this. `None` in a fixture: a no-op.
    pub(crate) clock: Option<&'a mut dyn ClockAdvanceSink>,
}

/// Where the day-clock rows send their request: the live session's clock in
/// the game, a recorder in a fixture.
pub(crate) trait ClockAdvanceSink {
    fn ask(&mut self, request: ambition_platformer2d::time::ClockAdvanceRequest);
}

impl ClockAdvanceSink for crate::menu::day_time::ClockAdvance<'_, '_> {
    fn ask(&mut self, request: ambition_platformer2d::time::ClockAdvanceRequest) {
        crate::menu::day_time::ClockAdvance::ask(self, request);
    }
}

/// Where the Gravity row sends its request: the host-intent ledger in the
/// game, nothing in a fixture.
pub(crate) trait AmbientGravitySink {
    fn request(&mut self, request: ambition_platformer2d::world::AmbientGravityRequest);
}

impl AmbientGravitySink
    for ambition_platformer2d::platformer::host_intents::HostIntentWriter<
        '_,
        '_,
        ambition_platformer2d::world::AmbientGravityRequest,
    >
{
    fn request(&mut self, request: ambition_platformer2d::world::AmbientGravityRequest) {
        self.write(request);
    }
}

/// Read every developer toggle/cycle into a [`DevSnapshot`] for the SYSTEM IR. The
/// single place mapping the three dev resources onto [`DevToggleId`]s for display.
pub(crate) fn dev_snapshot(ctx: DevToggleRead<'_>) -> DevSnapshot {
    use DevToggleId as D;
    let dev = ctx.dev;
    let mut values = Vec::with_capacity(DevToggleId::ALL.len());
    // Global dev flags (DeveloperRuntimeState) — resource-backed debug rows.
    values.push(DevSnapshot::toggle(
        D::DebugOverlay,
        ctx.dev_state.debug_enabled(),
    ));
    values.push(DevSnapshot::toggle(D::SlowMotion, ctx.dev_state.slowmo));
    // God Mode page: the master switch, then each power's own selection
    // (kept while the master switch is off).
    let god = &dev.god_mode;
    values.push(DevSnapshot::toggle(D::GodMode, god.enabled));
    values.push(DevSnapshot::toggle(D::GodBlink, ctx.abilities.is_some_and(|a| a.unrestricted_blink)));
    values.push(DevSnapshot::toggle(D::GodAbilities, ctx.abilities.is_some_and(|a| a.unlock_all_abilities)));
    values.push(DevSnapshot::toggle(D::GodDoors, god.open_locked_doors));
    values.push(DevSnapshot::toggle(D::GodAddresses, god.every_address));
    values.push(DevSnapshot::toggle(D::GodLight, god.light));
    values.push(DevSnapshot::toggle(D::GodItems, god.every_item));
    values.push(DevSnapshot::toggle(D::GodHealth, god.undying));
    values.push(DevSnapshot::toggle(D::GodMana, god.full_mana));
    values.push(DevSnapshot::toggle(D::GodDamage, god.overwhelming_damage));
    values.push(DevSnapshot::toggle(D::GodPhaseShots, god.phase_skipping_shots));
    values.push(DevSnapshot::toggle(D::Inspector, dev.inspector_visible));
    values.push(DevSnapshot::toggle(
        D::WorldInspector,
        dev.world_inspector_visible,
    ));
    values.push(DevSnapshot::toggle(D::Gizmos, dev.gizmos_enabled));
    values.push(DevSnapshot::toggle(D::ShowHud, dev.show_hud));
    values.push(DevSnapshot::toggle(
        D::ShowHitboxes,
        dev.debug_hitboxes_enabled(),
    ));
    values.push(DevSnapshot::toggle(D::FillDebugBoxes, dev.fill_debug_boxes));
    values.push(DevSnapshot::toggle(D::MicroGrid, dev.show_micro_grid));
    values.push(DevSnapshot::toggle(D::CameraFrame, dev.show_camera_frame));
    values.push(DevSnapshot::toggle(D::Navigation, dev.show_navigation));
    values.push(DevSnapshot::toggle(D::Journeys, dev.show_journeys));
    values.push(DevSnapshot::toggle(D::ObservedGeometry, dev.show_observed_geometry));
    values.push(DevSnapshot::cycle(D::ObservedGeometryProvider, dev.observed_geometry_label()));
    values.push(DevSnapshot::cycle(D::ObservedGeometrySubject, dev.observed_subject_label().to_owned()));
    values.push(DevSnapshot::toggle(D::PresentedComparison, dev.show_presented_comparison));
    values.push(DevSnapshot::toggle(D::OverviewCamera, dev.overview_camera));
    values.push(DevSnapshot::cycle(
        D::DebugViewMode,
        dev.debug_view_mode.label(),
    ));
    values.push(DevSnapshot::cycle(
        D::DebugArtMode,
        dev.debug_art_mode.label(),
    ));
    values.push(DevSnapshot::cycle(
        D::PlayerBodyProfile,
        dev.player_body_profile.label(),
    ));
    values.push(DevSnapshot::cycle(
        D::MovementProfile,
        dev.movement_profile.label(),
    ));
    // LDtk hot-reload (WorldSourceHotReload) — the resource-backed LDtk row.
    values.push(DevSnapshot::toggle(
        D::LdtkAutoApply,
        ctx.ldtk_reload.auto_apply,
    ));
    // Menu frontend (InventoryUiBackend) — the `\`-hotkey row, a cycle whose value
    // label is the active frontend name.
    values.push(DevSnapshot::cycle(D::MenuBackend, ctx.backend.label()));
    // Portal FX (PortalEffectSelection, host adapter) — the A/B profiling
    // cycle over the compiled-in portal transit visuals.
    #[cfg(feature = "portal_render")]
    values.push(DevSnapshot::cycle(
        D::PortalEffect,
        ctx.portal_effect.map_or("n/a", |s| s.active.label()),
    ));
    #[cfg(not(feature = "portal_render"))]
    values.push(DevSnapshot::cycle(D::PortalEffect, "not compiled"));
    // Portal camera continuity (PortalCameraContinuitySelection) — separate from
    // Portal FX so seamless/pop camera behavior can be A/B'd independently.
    #[cfg(feature = "portal_render")]
    values.push(DevSnapshot::cycle(
        D::PortalCamera,
        ctx.portal_camera.map_or("n/a", |s| s.mode.label()),
    ));
    #[cfg(not(feature = "portal_render"))]
    values.push(DevSnapshot::cycle(D::PortalCamera, "not compiled"));
    // Gravity (BaseGravity) — the `\`-hotkey row, a cycle whose value label is the
    // active ambient direction (Down / Left / Up / Right).
    values.push(DevSnapshot::cycle(
        D::Gravity,
        ctx.base_gravity.map_or("n/a", |g| g.direction_label(ctx.gravity_room)),
    ));
    // The day clock: the hour row shows the time, the phase row the phase.
    values.push(DevSnapshot::cycle(
        D::AdvanceHour,
        ctx.day_time.map_or("n/a".into(), |(time, _)| crate::menu::map_page::time_line(time)),
    ));
    values.push(DevSnapshot::cycle(
        D::AdvanceDayPhase,
        ctx.day_time.map_or("n/a", |(_, phase)| match phase {
            ambition_platformer2d::time::DayPhase::Morning => "Morning",
            ambition_platformer2d::time::DayPhase::Day => "Day",
            ambition_platformer2d::time::DayPhase::Evening => "Evening",
            ambition_platformer2d::time::DayPhase::Night => "Night",
        }),
    ));
    DevSnapshot { values, ..default() }
}

/// Apply a single developer toggle/cycle to `DeveloperTools`. `dir` selects the
/// direction for cycles (`<0` prev, otherwise next); toggles flip regardless. This
/// is the single place that mutates `DeveloperTools` from the cube, so the dev
/// menu and the inspector stay in lock-step on field semantics.
pub(crate) fn apply_dev_toggle(ctx: DevToggleWrite<'_>, id: DevToggleId, dir: i32) {
    use DevToggleId as D;
    let dev = ctx.dev;
    match id {
        // Global dev flags on `DeveloperRuntimeState` (mirrors the pause menu's
        // `SettingsItem::DebugOverlay` / `SlowMotion` arms).
        D::DebugOverlay => ctx.dev_state.debug = !ctx.dev_state.debug,
        D::SlowMotion => ctx.dev_state.slowmo = !ctx.dev_state.slowmo,
        D::GodBlink => {
            if let Some(abilities) = ctx.abilities {
                abilities.unrestricted_blink = !abilities.unrestricted_blink;
            }
        }
        D::GodAbilities => {
            if let Some(abilities) = ctx.abilities {
                abilities.unlock_all_abilities = !abilities.unlock_all_abilities;
            }
        }
        D::GodMode => dev.god_mode.enabled = !dev.god_mode.enabled,
        D::GodDoors => dev.god_mode.open_locked_doors = !dev.god_mode.open_locked_doors,
        D::GodAddresses => dev.god_mode.every_address = !dev.god_mode.every_address,
        D::GodLight => dev.god_mode.light = !dev.god_mode.light,
        D::GodItems => dev.god_mode.every_item = !dev.god_mode.every_item,
        D::GodHealth => dev.god_mode.undying = !dev.god_mode.undying,
        D::GodMana => dev.god_mode.full_mana = !dev.god_mode.full_mana,
        D::GodDamage => dev.god_mode.overwhelming_damage = !dev.god_mode.overwhelming_damage,
        D::GodPhaseShots => dev.god_mode.phase_skipping_shots = !dev.god_mode.phase_skipping_shots,
        D::Inspector => dev.inspector_visible = !dev.inspector_visible,
        D::WorldInspector => dev.world_inspector_visible = !dev.world_inspector_visible,
        D::Gizmos => dev.gizmos_enabled = !dev.gizmos_enabled,
        D::ShowHud => dev.show_hud = !dev.show_hud,
        D::ShowHitboxes => dev.set_debug_hitboxes(!dev.debug_hitboxes_enabled()),
        D::FillDebugBoxes => { dev.mark_debug_view_custom(); dev.fill_debug_boxes = !dev.fill_debug_boxes; },
        D::MicroGrid => { dev.mark_debug_view_custom(); dev.show_micro_grid = !dev.show_micro_grid; },
        D::CameraFrame => { dev.mark_debug_view_custom(); dev.show_camera_frame = !dev.show_camera_frame; },
        D::Journeys => { dev.mark_debug_view_custom(); dev.show_journeys = !dev.show_journeys; },
        D::Navigation => { dev.mark_debug_view_custom(); dev.show_navigation = !dev.show_navigation; },
        D::ObservedGeometry => { dev.mark_debug_view_custom(); dev.show_observed_geometry = !dev.show_observed_geometry; },
        D::ObservedGeometryProvider => dev.cycle_observed_geometry_provider(dir),
        D::ObservedGeometrySubject => dev.cycle_observed_geometry_subject(dir),
        D::PresentedComparison => dev.show_presented_comparison = !dev.show_presented_comparison,
        D::OverviewCamera => dev.overview_camera = !dev.overview_camera,
        // A preset is its toggles: choosing it applies them (and its art).
        D::DebugViewMode => {
            let mode = if dir < 0 { dev.debug_view_mode.prev() } else { dev.debug_view_mode.next() };
            dev.apply_debug_view_mode(mode, true);
        }
        D::DebugArtMode => {
            dev.debug_art_mode = if dir < 0 { dev.debug_art_mode.prev() } else { dev.debug_art_mode.next() };
        }
        D::PlayerBodyProfile => {
            dev.player_body_profile = if dir < 0 {
                dev.player_body_profile.prev()
            } else {
                dev.player_body_profile.next()
            };
        }
        D::MovementProfile => {
            dev.movement_profile = if dir < 0 {
                dev.movement_profile.prev()
            } else {
                dev.movement_profile.next()
            };
        }
        // LDtk auto-reload on `WorldSourceHotReload` (mirrors the pause
        // menu's `SettingsItem::LdtkAutoApply` arm, including the status line).
        D::LdtkAutoApply => {
            let r = &mut *ctx.ldtk_reload;
            r.auto_apply = !r.auto_apply;
            r.last_status = format!(
                "saved edits {}",
                if r.auto_apply { "enabled" } else { "disabled" }
            );
        }
        // Cycle the menu frontend — the in-menu equivalent of the `\` hotkey
        // (`toggle_inventory_backend`). Only two states, so direction is moot; flip.
        D::MenuBackend => {
            let next = (*ctx.backend).next();
            *ctx.backend = next;
        }
        // Portal FX: cycle the compiled-in portal transit visuals on the
        // presentation crate's selection resource (absent under fixtures /
        // non-portal builds: no-op).
        D::PortalEffect => {
            #[cfg(feature = "portal_render")]
            if let Some(selection) = ctx.portal_effect {
                selection.cycle(dir);
            }
            #[cfg(not(feature = "portal_render"))]
            let _ = dir;
        }
        // Portal camera continuity: cycle the crate-owned selection resource.
        // This is intentionally NOT mirrored into DeveloperTools.
        D::PortalCamera => {
            #[cfg(feature = "portal_render")]
            if let Some(selection) = ctx.portal_camera {
                selection.cycle(dir);
            }
            #[cfg(not(feature = "portal_render"))]
            let _ = dir;
        }
        // Cycle ambient gravity (down → left → up → right) by REQUEST — the
        // in-menu equivalent of the `\` hotkey, so sideways/inverted gravity is
        // reachable on mobile; the sim's `apply_ambient_gravity_requests` does
        // the step. Direction is moot (always steps forward); absent under
        // fixtures: no-op.
        D::Gravity => {
            let _ = dir;
            if let Some(requests) = ctx.gravity_requests {
                requests.request(ambition_platformer2d::world::AmbientGravityRequest::Cycle);
            }
        }
        // Time only goes forward, so both directions step it on.
        D::AdvanceHour | D::AdvanceDayPhase => {
            if let Some(clock) = ctx.clock {
                clock.ask(if id == D::AdvanceHour {
                    ambition_platformer2d::time::ClockAdvanceRequest::Hours(1)
                } else {
                    ambition_platformer2d::time::ClockAdvanceRequest::NextPhase
                });
            }
        }
    }
}
