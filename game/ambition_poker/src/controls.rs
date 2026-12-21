//! The table's controls in Ambition: which of the player's devices play
//! it, which buttons stay with the game's menus, and the prompts.
//!
//! The table reads only the player's own keyboard and pads, and only while
//! the table has the player's input: a pause menu, a conversation or a
//! cutscene above it takes the input, and the table waits. A key that closes
//! one of them is not a press at the table. The surface that has the input
//! draws on top: the table over the game's HUD while the player plays, and
//! under the HUD camera (which draws the menus) while a menu has it. The buttons that open the
//! game's menus from the table (Start, the inventory, the map) stay with the
//! menus: the table does not bind them.
//!
//! The table's bindings ([`PokerBindings`]) say which key and which pad
//! button press each control. The prompts name them for the device that the
//! player holds now, as every other prompt in the game does: a key's picture
//! on a keyboard, the pad's own button on a pad (Circle on a DualSense, the
//! mirrored A on a Switch pad), and no hint on a touch screen, where each
//! button is its own prompt.

use ambition_platformer2d::input::{
    ActiveDevice, ButtonRoute, InputAction, InputParticipant, NamedControl, ParticipantContexts, ParticipantId,
    PhysicalControl, SeatActiveDevices, SeatBindings, SeatDeviceOwners,
};
use ambition_platformer2d::presentation::gameplay_presentation::DisplaySafeAreaInsets;
use ambition_platformer2d::render::control_glyphs::ControlGlyphImages;
use bevy::input::gamepad::Gamepad;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy_poker::ui::Control;
use ambition_platformer2d::platformer::camera_layers::{ACTIVITY_CAMERA_ORDER, ACTIVITY_UNDER_HUD_CAMERA_ORDER};
use bevy_poker::{ControlPrompts, PokerBindings, PokerInputSource, PokerSession, Press, Prompt, TableCameraOrder, TableDisplayInsets, TableViewer};

use crate::in_world::POKER_CONTEXT;
use crate::tables::PLAYER_SEAT;

pub(crate) fn fit_to_safe_area(
    display: Option<Res<DisplaySafeAreaInsets>>,
    mut table: ResMut<TableDisplayInsets>,
) {
    if let Some(display) = display {
        let insets = display.0;
        table.set_if_neq(TableDisplayInsets {
            top_left: Vec2::new(insets.left, insets.top),
            bottom_right: Vec2::new(insets.right, insets.bottom),
        });
    }
}

/// The participant who plays the table's human seat. The table has one, and
/// the primary participant opens it (from the launcher or a story).
const PLAYER: ParticipantId = ParticipantId::PRIMARY;

/// The player's viewer: the one drawn from the player's seat.
fn is_players(viewer: &TableViewer) -> bool {
    viewer.seat == Some(PLAYER_SEAT)
}

/// The menus a player opens from the table keep their buttons.
const MENU_ACTIONS: [InputAction; 3] = [InputAction::Start, InputAction::Inventory, InputAction::Map];

fn as_control(press: Press) -> PhysicalControl {
    match press {
        Press::Key(key) => PhysicalControl::Key(key),
        Press::Button(button) => PhysicalControl::Button(button),
    }
}

/// The table's bindings without the controls that `menus` use.
fn bindings_beside(menus: &[PhysicalControl]) -> PokerBindings {
    let mut bindings = PokerBindings::default();
    bindings.0.retain(|binding| !menus.contains(&as_control(binding.press)));
    bindings
}

/// While the table has the player's input, read the player's devices only.
/// Reading starts a frame after the table gets the input, so a press that
/// closed the menu above it does not reach the table.
#[allow(clippy::too_many_arguments)]
pub(crate) fn route_the_seat(
    session: Option<Res<PokerSession>>,
    owners: SeatDeviceOwners,
    participants: Query<(&InputParticipant, &ParticipantContexts)>,
    seat_bindings: Option<Res<SeatBindings>>,
    pads: Query<Entity, With<Gamepad>>,
    mut viewers: Query<(&TableViewer, &mut PokerInputSource, &mut TableCameraOrder)>,
    mut bindings: ResMut<PokerBindings>,
    mut owned_before: Local<bool>,
) {
    let viewer = viewers.iter_mut().find(|(viewer, ..)| is_players(viewer));
    let (Some(_), Some((_, mut source, mut order))) = (session, viewer) else {
        *owned_before = false;
        return;
    };
    let slot = PLAYER.slot();
    // A composition with no participants (a headless test) reads as the
    // plugin does alone.
    let Some((_, contexts)) = participants.iter().find(|(participant, _)| participant.id == PLAYER) else {
        source.set_if_neq(PokerInputSource::default());
        return;
    };
    let resolved = contexts.resolved();
    let owns = resolved.first() == Some(&POKER_CONTEXT);
    if owns != *owned_before {
        debug!("poker: the table {} the player's input ({resolved:?})", if owns { "has" } else { "waits for" });
    }
    let next = PokerInputSource {
        reading: owns && *owned_before,
        keyboard: owners.keyboard_seat() == Some(slot),
        pads: Some(pads.iter().filter(|pad| owners.pad_seat(*pad) == Some(slot)).collect()),
    };
    *owned_before = owns;
    source.set_if_neq(next);
    order.set_if_neq(TableCameraOrder(if owns { ACTIVITY_CAMERA_ORDER } else { ACTIVITY_UNDER_HUD_CAMERA_ORDER }));

    let profile = ButtonRoute::from_contexts(Some(contexts)).profile;
    let menus: Vec<PhysicalControl> = seat_bindings
        .as_deref()
        .map(|seats| {
            let seat = seats.for_profile(slot, profile);
            MENU_ACTIONS.iter().flat_map(|action| seat.controls(action).iter().cloned()).collect()
        })
        .unwrap_or_default();
    bindings.set_if_neq(bindings_beside(&menus));
}

/// Each control's first key (or pad button, on a pad) as `device` names it,
/// and whether it is a hold. Empty for touch.
fn named(bindings: &PokerBindings, device: ActiveDevice) -> HashMap<Control, (NamedControl, bool)> {
    let mut named = HashMap::default();
    if device == ActiveDevice::Touch {
        return named;
    }
    let pad = !device.draws_keyboard_glyphs();
    for binding in &bindings.0 {
        let control = match binding.press {
            Press::Key(key) if !pad => PhysicalControl::Key(key),
            Press::Button(button) if pad => PhysicalControl::Button(button),
            _ => continue,
        };
        for each in &binding.controls {
            named.entry(*each).or_insert_with(|| (NamedControl::of(&control, device), binding.hold));
        }
    }
    named
}

/// Name the table's controls on the player's viewer for the player's
/// device, again when the device, the bindings or the published pictures
/// change.
pub(crate) fn name_the_controls(
    mut commands: Commands,
    bindings: Res<PokerBindings>,
    devices: Option<Res<SeatActiveDevices>>,
    images: ControlGlyphImages,
    viewers: Query<(Entity, &TableViewer, Option<&ControlPrompts>)>,
    mut named_for: Local<Option<ActiveDevice>>,
) {
    let Some((viewer, _, prompts)) = viewers.iter().find(|(_, viewer, _)| is_players(viewer)) else {
        *named_for = None;
        return;
    };
    let device = devices.as_deref().map_or_else(ActiveDevice::default, |devices| devices.for_seat(PLAYER.slot()));
    // A new viewer has no prompts yet.
    if *named_for == Some(device) && !bindings.is_changed() && !images.is_changed() && prompts.is_some() {
        return;
    }
    *named_for = Some(device);
    debug!("poker: the controls are named for {device:?}");
    let next = ControlPrompts(
        named(&bindings, device)
            .into_iter()
            .map(|(control, (named, hold))| {
                let image = named.glyph.as_deref().and_then(|path| images.load(path));
                (control, Prompt { label: named.label, image, hold })
            })
            .collect(),
    );
    if prompts != Some(&next) {
        commands.entity(viewer).insert(next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d::input::GamepadStyle;

    /// Each pad family names the table's buttons in its own words and
    /// pictures; a keyboard names its keys; touch names nothing.
    #[test]
    fn each_device_names_the_controls_in_its_own_words_and_pictures() {
        let bindings = PokerBindings::default();
        let of = |device, control| {
            let named = named(&bindings, device);
            named.get(&control).map(|(n, hold)| (n.label.clone(), n.glyph.clone().unwrap_or_default(), *hold))
        };
        let glyph = |name: &str| format!("sprites/full/input_glyphs/input_glyph_{name}.png");
        let pad = ActiveDevice::Gamepad;

        assert_eq!(of(ActiveDevice::Keyboard, Control::Fold), Some(("F".into(), glyph("key_f"), false)));
        assert_eq!(of(ActiveDevice::Mouse, Control::Close), Some(("Enter".into(), glyph("key_enter"), false)));
        assert_eq!(of(ActiveDevice::Keyboard, Control::AllIn), Some(("A".into(), glyph("key_a"), false)));

        assert_eq!(of(pad(GamepadStyle::XboxLike), Control::Fold), Some(("B".into(), glyph("xbox_east"), false)));
        assert_eq!(of(pad(GamepadStyle::XboxLike), Control::AllIn), Some(("X".into(), glyph("xbox_west"), true)));
        assert_eq!(of(pad(GamepadStyle::PlayStation), Control::Fold), Some(("Circle".into(), glyph("playstation_east"), false)));
        assert_eq!(of(pad(GamepadStyle::PlayStation), Control::CheckCall), Some(("Cross".into(), glyph("playstation_south"), false)));
        assert_eq!(of(pad(GamepadStyle::Switch), Control::Fold), Some(("A".into(), glyph("switch_east"), false)));
        assert_eq!(of(pad(GamepadStyle::Switch), Control::Raise), Some(("X".into(), glyph("switch_north"), false)));
        // An unclassified pad is drawn as an Xbox pad.
        assert_eq!(of(pad(GamepadStyle::Generic), Control::Face), Some(("RT".into(), glyph("xbox_right_trigger2"), false)));

        assert_eq!(of(ActiveDevice::Touch, Control::Fold), None);
    }

    /// A control the game's menus use is not the table's: the prompt and
    /// the press both leave it.
    #[test]
    fn the_menus_keep_their_buttons() {
        use bevy::input::gamepad::GamepadButton;
        let beside = bindings_beside(&[PhysicalControl::Key(KeyCode::KeyF), PhysicalControl::Button(GamepadButton::East)]);
        assert!(beside.first(Control::Fold, false).is_none());
        assert!(beside.first(Control::Fold, true).is_none());
        assert!(beside.first(Control::CheckCall, true).is_some());
        // Ambition's menus open with Start, Escape and the stick clicks; the
        // table binds none of them.
        let menus = [KeyCode::Escape, KeyCode::KeyI, KeyCode::KeyM].map(PhysicalControl::Key).into_iter()
            .chain([GamepadButton::Start, GamepadButton::LeftThumb, GamepadButton::RightThumb].map(PhysicalControl::Button))
            .collect::<Vec<_>>();
        assert_eq!(bindings_beside(&menus), PokerBindings::default());
    }
}
