//! Backend-agnostic menu action dispatcher.
//!
//! Maps [`MenuPageAction`] into game effects (equip/use, page changes, settings,
//! quit/reset, System drill-down) so the grid and cube backends call one path.

use bevy::prelude::*;

use ambition_platformer2d::menu::ActiveMenuPages;

use crate::menu::effects::{
    dispatch_item_confirm, MenuAction, MenuBodySource, MenuItemRequests,
};
use crate::menu::kaleidoscope_app::{
    back_edge_focus, close_system_entry, play_ui, rotate_sfx, KaleidoscopeCursor,
    KaleidoscopeSystemNav, SystemMenuParams,
};
use crate::menu::model::{
    system_rows_with_quality_prompt, MenuFocus, MenuPage, MenuPageAction, SystemRow,
};
use crate::menu::quality_confirm::VisualQualityConfirmState;
use ambition_platformer2d::items::OwnedItems;
use ambition_platformer2d::persistence::settings::UserSettings;
use ambition_platformer2d::settings_menu::settings::{
    apply_settings_option, settings_menu_model, SettingsOptionId, SettingsOptionKind,
};
use ambition_platformer2d::settings_menu::system::SystemMenuAction;
use ambition_platformer2d::sfx::SfxWriter;

/// Dispatch a [`MenuPageAction`]. Item Equip/Use reuse the grid's shared
/// [`dispatch_item_confirm`] (no portal/equip/heal duplication); page-change sets
/// the active page so the lib rotates that face to the camera.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_menu_action(
    menu: Entity,
    owner: ambition_platformer2d::input::ParticipantId,
    action: MenuPageAction,
    pages: &mut ActiveMenuPages<MenuPage, MenuPageAction>,
    system_nav: &mut KaleidoscopeSystemNav,
    cursor: &mut KaleidoscopeCursor,
    owned: &OwnedItems,
    body_source: &MenuBodySource,
    settings: &mut UserSettings,
    quality_confirm: &mut VisualQualityConfirmState,
    close_menu: &mut bool,
    commands: &mut Commands,
    requests: &mut MenuItemRequests,
    sfx: &mut SfxWriter,
    system: &mut SystemMenuParams,
) {
    match action {
        MenuPageAction::Map(_) => unreachable!("the map handles its own actions"),
        // A cell with no item: nothing to do but say so.
        MenuPageAction::Cell(_) => {
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_ERROR);
        }
        MenuPageAction::OpenItemGroup(_, group) => {
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_TAB_CHANGE);
            system_nav.open_items = Some(group);
            let equipped = body_source.read(owner).map(|body| body.equipped).unwrap_or_default();
            cursor.mark_keyboard(MenuFocus::Item(body_source.cells(Some(group)).landing(&equipped)));
        }
        MenuPageAction::CloseItemGroup => {
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_BACK);
            let closed = system_nav.open_items.take();
            let box_cell = closed.and_then(|group| body_source.cells(None).groups.get(group).map(|group| group.cell));
            cursor.mark_keyboard(MenuFocus::Item(box_cell.unwrap_or(0)));
        }
        MenuPageAction::Equip(_, item) | MenuPageAction::Use(_, item) => {
            let decided =
                dispatch_item_confirm(owner, item, owned, body_source, settings, requests);
            // Pick the confirm sound from the RESOLVED action so equip/unequip/use
            // are distinct, and a no-op (not owned / nothing to do) gives error feedback.
            let id = match decided {
                MenuAction::Equip(_) => ambition_platformer2d::sfx::ids::UI_MENU_EQUIP,
                MenuAction::Unequip(_) | MenuAction::TakeOff(_) => ambition_platformer2d::sfx::ids::UI_MENU_UNEQUIP,
                MenuAction::CallVehicle(_) => {
                    *close_menu = true;
                    ambition_platformer2d::sfx::ids::UI_MENU_ACCEPT
                }
                MenuAction::UseConsumable(_) | MenuAction::TogglePresentation(_) => ambition_platformer2d::sfx::ids::UI_MENU_ACCEPT,
                MenuAction::Inspect(_) | MenuAction::NotOwned(_) => {
                    ambition_platformer2d::sfx::ids::UI_MENU_ERROR
                }
            };
            play_ui(sfx, id);
            info!("cube action: {:?} \u{2192} {:?}", item, decided);
        }
        MenuPageAction::ChangePage(page) => {
            let from = pages.active;
            system_nav.open_items = None;
            play_ui(sfx, rotate_sfx(from, page));
            pages.active = Some(page);
            // Fix 1: land the cursor on the new page's "back" edge button — the one
            // that turns BACK toward the page we came from — so an immediate select /
            // rotate goes home and the arriving control is highlighted.
            cursor.mark_keyboard(back_edge_focus(from, page));
            info!("cube page \u{2192} {:?}", page);
        }
        MenuPageAction::System(option) => {
            apply_system_option(option, settings, quality_confirm, close_menu, sfx);
        }
        MenuPageAction::SystemStep(option, dir) => {
            // Fix 2: a ◀ / ▶ click zone on a value row steps the setting in the given
            // direction through the SAME IR path the keyboard LEFT/RIGHT uses. Value
            // rows never close the menu. Visual quality is transactional: stepping it
            // only edits the pending profile until the user selects Apply.
            if option == SettingsOptionId::VisualQuality {
                quality_confirm.step_from(settings.video.quality.profile, dir);
            } else {
                let _ = apply_settings_option(option, dir, settings);
            }
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_SLIDER_TICK);
            info!("cube system step: {:?} dir {}", option, dir);
        }
        MenuPageAction::SystemOption(opt) => {
            // Radio / Language / Developer screen options apply against their live
            // resource (radio auditions + keeps the menu open; dev toggles mutate
            // DeveloperTools). The menu never closes from these.
            let id = system.apply_option(menu, opt);
            play_ui(sfx, id);
            info!("cube system option: {:?}", opt);
        }
        MenuPageAction::ConfirmVisualQuality => {
            if let Some(profile) = quality_confirm.take_confirmed() {
                settings.video.quality.profile = profile;
                focus_visual_quality_setting_row(menu, settings, system_nav, cursor, system);
                play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_ACCEPT);
                info!("cube system action: confirmed visual quality {:?}", profile);
            } else {
                play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_ERROR);
                info!("cube system action: confirm visual quality with no pending profile");
            }
        }
        MenuPageAction::CancelVisualQuality => {
            quality_confirm.cancel();
            focus_visual_quality_setting_row(menu, settings, system_nav, cursor, system);
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_BACK);
            info!("cube system action: cancelled visual quality change");
        }
        MenuPageAction::CloseMenu => {
            quality_confirm.cancel();
            *close_menu = true;
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_CLOSE);
        }
        MenuPageAction::SystemAction(SystemMenuAction::ResetNewGame) => {
            // Immediate, no-confirm: queue the reset and fold the menu shut.
            system.request_reset();
            *close_menu = true;
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_ACCEPT);
            info!("cube system action: reset sandbox");
        }
        MenuPageAction::SystemAction(SystemMenuAction::QuitToHome) => {
            // Immediate: retire the live session and return to the host's title
            // screen via the same semantic ShellCommand used by F10 and the
            // shell pause menu. The router resolves QuitToHome to the
            // host-relative home route, so this row names no route. Fold the menu
            // shut (which also unpauses) as the session tears down.
            commands.write_message(ambition_platformer2d::game_shell::ShellCommand::QuitToHome);
            *close_menu = true;
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_ACCEPT);
            info!("cube system action: quit to title");
        }
        MenuPageAction::SystemAction(SystemMenuAction::ChooseHome(seat, index)) => {
            system.choose_home.write(ambition_platformer2d::session::join::ChooseHome {
                seat: ambition_platformer2d::characters::control::PlayerSlot(seat), index,
            });
            *close_menu = true;
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_ACCEPT);
        }
        MenuPageAction::SystemAction(SystemMenuAction::LeaveSeat(seat)) => {
            // Immediate: the seat leaves on the next simulation tick. Fold the
            // menu shut, which unpauses, so that tick runs.
            system.request_leave(seat);
            *close_menu = true;
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_ACCEPT);
            info!("cube system action: seat {seat} leaves");
        }
        MenuPageAction::SystemAction(SystemMenuAction::Activity(row)) => {
            // The activity reads it. Fold the menu shut, which unpauses.
            commands.write_message(ambition_platformer2d::game_shell::PauseRowChosen { player: owner, row });
            *close_menu = true;
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_ACCEPT);
            info!("cube system action: {row}");
        }
        MenuPageAction::SystemAction(SystemMenuAction::Quit) => {
            // Immediate: request application exit and fold the menu shut.
            commands.write_message(bevy::app::AppExit::Success);
            *close_menu = true;
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_ACCEPT);
            info!("cube system action: quit to desktop");
        }
        MenuPageAction::SystemAction(SystemMenuAction::ResetAllSettings) => {
            // Immediate, no-confirm: reset every persisted settings/dev resource
            // (the same set the pause menu's ResetAllSettings restores), then fold
            // the menu shut. The close also unpauses (the reset-pause fix).
            // `save_settings_on_change` then persists the defaulted `UserSettings`.
            quality_confirm.cancel();
            system.reset_all_settings(settings);
            *close_menu = true;
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_ACCEPT);
            info!("cube system action: reset all settings");
        }
        MenuPageAction::OpenSystemEntry(entry) => {
            if entry.parent().is_some_and(|parent| system_nav.open_entry != Some(parent)) {
                return;
            }
            quality_confirm.cancel();
            // Drill INTO an entry: show its screen rows, land the cursor on the
            // first row. The republish picks up the new drill state + cursor.
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_TAB_CHANGE);
            system_nav.open_entry = Some(entry);
            cursor.mark_keyboard(MenuFocus::System(0));
            info!("cube system entry \u{2192} {:?}", entry);
        }
        MenuPageAction::CloseSystemEntry => {
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_BACK);
            quality_confirm.cancel();
            let model = system.model(settings, menu, None);
            close_system_entry(&model, system_nav, cursor);
        }
    }
}

fn focus_visual_quality_setting_row(
    menu: Entity,
    settings: &UserSettings,
    system_nav: &KaleidoscopeSystemNav,
    cursor: &mut KaleidoscopeCursor,
    system: &SystemMenuParams,
) {
    let model = system.model(settings, menu, None);
    let rows = system_rows_with_quality_prompt(&model, system_nav.open_entry, None);
    if let Some(idx) = rows
        .iter()
        .position(|row| *row == SystemRow::Setting(SettingsOptionId::VisualQuality))
    {
        cursor.mark_keyboard(MenuFocus::System(idx));
    }
}

/// Apply a System-face option (SELECT/confirm) by mutating `UserSettings` through
/// the shared settings IR ([`apply_settings_option`]): toggles flip, cycles +
/// sliders advance one step (confirm = next), and `Close` folds the menu. The SFX
/// is chosen from the option's IR `kind` (toggle on/off, slider tick, close).
/// Persistence is NOT re-implemented here: the existing `save_settings_on_change`
/// system writes `settings.ron` whenever `UserSettings` changes, so mutating the
/// resource is the whole job.
fn apply_system_option(
    option: SettingsOptionId,
    settings: &mut UserSettings,
    quality_confirm: &mut VisualQualityConfirmState,
    close_menu: &mut bool,
    sfx: &mut SfxWriter,
) {
    if option == SettingsOptionId::VisualQuality {
        quality_confirm.step_from(settings.video.quality.profile, 1);
        play_ui(sfx, ambition_platformer2d::sfx::ids::UI_SLIDER_TICK);
        info!(
            "cube system pending visual quality: {:?}",
            quality_confirm.pending()
        );
        return;
    }

    // Resolve the option's kind BEFORE mutating, so a toggle reports its NEW state
    // and a slider/cycle gets a tick. `Close` is the only kind that folds the menu.
    let kind = settings_menu_model(settings)
        .categories
        .iter()
        .flat_map(|c| c.options.iter())
        .find(|o| o.id == option)
        .map(|o| o.kind)
        .unwrap_or(SettingsOptionKind::Action);

    // Confirm advances like Next (dir 0 == next/toggle/up in the IR).
    let closed = apply_settings_option(option, 0, settings);
    if closed {
        *close_menu = true;
        play_ui(sfx, ambition_platformer2d::sfx::ids::UI_MENU_CLOSE);
        info!("cube system option: {:?}", option);
        return;
    }

    match kind {
        SettingsOptionKind::Toggle(_) => {
            // Read the now-current state from the rebuilt model for the on/off SFX.
            let on = settings_menu_model(settings)
                .categories
                .iter()
                .flat_map(|c| c.options.iter())
                .find(|o| o.id == option)
                .map(|o| matches!(o.kind, SettingsOptionKind::Toggle(true)))
                .unwrap_or(false);
            play_ui(
                sfx,
                if on {
                    ambition_platformer2d::sfx::ids::UI_TOGGLE_ON
                } else {
                    ambition_platformer2d::sfx::ids::UI_TOGGLE_OFF
                },
            );
        }
        SettingsOptionKind::Cycle { .. } | SettingsOptionKind::Slider { .. } => {
            play_ui(sfx, ambition_platformer2d::sfx::ids::UI_SLIDER_TICK);
        }
        SettingsOptionKind::Action => {}
    }
    info!("cube system option: {:?}", option);
}

/// Apply each menu action once, independent of the selected renderer.
#[cfg(all(
    feature = "input",
    any(feature = "bevy_ui_menu", feature = "kaleidoscope_menu")
))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn menu_action_activated(
    mut activated: MessageReader<ambition_platformer2d::menu::MenuActionActivated<MenuPageAction>>,
    mut menus: Query<(
        Entity,
        &ambition_platformer2d::inventory_ui::InventoryMenu,
        &mut ActiveMenuPages<MenuPage, MenuPageAction>,
        &mut KaleidoscopeCursor,
        &mut KaleidoscopeSystemNav,
        &mut VisualQualityConfirmState,
        &mut ambition_platformer2d::inventory_ui::InventoryUiState,
    )>,
    owned: Res<OwnedItems>,
    body_source: MenuBodySource,
    mut settings: ResMut<UserSettings>,
    mut commands: Commands,
    mut requests: MenuItemRequests,
    mut sfx: SfxWriter,
    mut system: SystemMenuParams,
    map_page: super::map_page::MapPageSource,
    regions: Query<&super::regions::MenuRegion>,
    mut map_travel: super::map_page::MapTravel,
    mut map_browsers: Query<&mut ambition_platformer2d::menu::map::browser::MapBrowser>,
    #[cfg(feature = "kaleidoscope_menu")] mut cube_scrolls: Query<&mut crate::menu::kaleidoscope_app::KaleidoscopeScroll>,
    #[cfg(feature = "bevy_ui_menu")] mut grids: Query<
        &mut crate::menu::grid_backend::GridMenuTabState,
    >,
) {
    for activation in activated.read() {
        let Ok((
            menu_entity,
            menu_owner,
            mut pages,
            mut cursor,
            mut system_nav,
            mut quality_confirm,
            mut overlay,
        )) = menus.get_mut(activation.menu)
        else {
            continue;
        };
        if !overlay.visible {
            continue;
        }
        if let MenuPageAction::Map(action) = activation.action {
            use ambition_platformer2d::menu::map::browser::{MapAction, MapOutcome};
            if pages.active != Some(MenuPage::Map) {
                continue;
            }
            if let Ok(mut browser) = map_browsers.get_mut(menu_entity) {
                if action == MapAction::Canvas {
                    continue;
                }
                let body = body_source.read(menu_owner.owner);
                let aspect = super::map_page::frame_aspect(system.backend(), regions.get(menu_entity).ok());
                let close = match map_page.apply(&mut browser, body.as_ref().map(|body| body.entity), action, aspect) {
                    MapOutcome::Stay => false,
                    MapOutcome::ToggleStar(id) => {
                        if !settings.map_stars.remove(id) { settings.map_stars.insert(id.to_owned()); }
                        browser.set_stars(&settings.map_stars);
                        false
                    }
                    MapOutcome::Close => {
                        play_ui(&mut sfx, ambition_platformer2d::sfx::ids::UI_MENU_CLOSE);
                        true
                    }
                    MapOutcome::TravelTo(target) => {
                        let queued = map_travel.request(&map_page, body, target);
                        play_ui(&mut sfx, if queued {
                            ambition_platformer2d::sfx::ids::UI_MENU_ACCEPT
                        } else {
                            ambition_platformer2d::sfx::ids::UI_MENU_ERROR
                        });
                        queued
                    }
                };
                if close {
                    quality_confirm.cancel();
                    overlay.close();
                }
            }
            continue;
        }
        let mut close_menu = false;
        let previous_entry = system_nav.open_entry;
        crate::menu::dispatch::dispatch_menu_action(
            menu_entity,
            menu_owner.owner,
            activation.action,
            &mut pages,
            &mut system_nav,
            &mut cursor,
            &owned,
            &body_source,
            &mut settings,
            &mut quality_confirm,
            &mut close_menu,
            &mut commands,
            &mut requests,
            &mut sfx,
            &mut system,
        );
        let changed_screen = previous_entry != system_nav.open_entry;
        #[cfg(feature = "kaleidoscope_menu")]
        if changed_screen {
            if let Ok(mut scroll) = cube_scrolls.get_mut(menu_entity) {
                scroll.system_window_start = None;
            }
        }
        #[cfg(feature = "bevy_ui_menu")]
        if let Ok(mut grid) = grids.get_mut(menu_entity) {
            if changed_screen {
                grid.reset_navigation();
            }
            grid.invalidate();
        }
        if close_menu {
            quality_confirm.cancel();
            overlay.close();
        }
    }
}
