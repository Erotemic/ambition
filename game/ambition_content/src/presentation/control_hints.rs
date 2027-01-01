//! The controls of the local seat in its part of the screen.
use ambition_entity_catalog::action_scheme::ControlSlot;
use ambition_input::{
    ActiveDevice, ButtonRoute, InputAction, InputOwner, InputParticipant, InputProfile,
    NamedControl, ParticipantContexts, ParticipantId, SeatActiveDevices, SeatBindings,
};
use ambition_persistence::settings::UserSettings;
use ambition_render::{
    control_glyphs::ControlGlyphImages,
    ui_fonts::{UiFontWeight, UiFonts},
    ui_surface::ParticipantSurface,
};
use ambition_sim_view::{ControlContextKind, ControlPrompt};
use bevy::prelude::*;

use crate::hotel::express::HotelExpress;

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, show);
}

#[derive(Component)]
struct Strip;

struct Hint {
    label: String,
    button: NamedControl,
    image: Option<Handle<Image>>,
    ready: bool,
}

struct Layout {
    rect: Rect,
    seat: ParticipantId,
    profile: InputProfile,
    panel: bool,
    hints: Vec<Hint>,
}

fn show(
    mut commands: Commands,
    settings: Res<UserSettings>,
    prompt: Option<Res<ControlPrompt>>,
    devices: Option<Res<SeatActiveDevices>>,
    bindings: Option<Res<SeatBindings>>,
    express: Option<Res<HotelExpress>>,
    participants: Query<(&InputParticipant, &ParticipantContexts)>,
    surfaces: ParticipantSurface,
    glyphs: ControlGlyphImages,
    fonts: Option<Res<UiFonts>>,
    roots: Query<Entity, With<Strip>>,
    mut drawn: Local<Option<Layout>>,
) {
    let context = || {
        let prompt = prompt.as_ref()?;
        let bindings = bindings.as_ref()?;
        let panel = express.as_deref().and_then(|e| e.open.as_ref());
        let seat = panel.map_or(ParticipantId::PRIMARY, |open| ParticipantId(open.seat));
        let device = devices.as_deref()?.for_seat(seat.slot());
        // The dialogue box names the controls of its own participant.
        if !settings.controls.control_hints
            || device == ActiveDevice::Touch
            || matches!(
                prompt.context,
                ControlContextKind::Empty | ControlContextKind::Dialogue
            )
        {
            return None;
        }
        let rect = surfaces.rect(Some(InputOwner::Participant(seat)))?;
        let profile = ButtonRoute::from_contexts(
            participants
                .iter()
                .find(|(p, _)| p.id == seat)
                .map(|(_, contexts)| contexts),
        )
        .profile;
        Some((
            rect,
            seat,
            profile,
            panel.is_some(),
            device,
            prompt,
            bindings,
        ))
    };
    let Some((rect, seat, profile, panel, device, prompt, bindings)) = context() else {
        for entity in &roots {
            commands.entity(entity).despawn();
        }
        *drawn = None;
        return;
    };
    let dirty = glyphs.is_changed()
        || fonts.as_ref().is_some_and(|v| v.is_changed())
        || prompt.is_changed()
        || bindings.is_changed()
        || devices.as_ref().is_some_and(|v| v.is_changed())
        || drawn
            .as_ref()
            .is_none_or(|d| (d.rect, d.seat, d.profile, d.panel) != (rect, seat, profile, panel));
    if dirty {
        let map = bindings.for_profile(seat.slot(), profile);
        let mut hints = Vec::new();
        let mut room = rect.width() - 24.;
        let mut add = |label: &str, control: Option<NamedControl>| {
            let Some(button) = control else { return };
            let image = button.glyph.as_deref().and_then(|path| glyphs.load(path));
            let width = 34. + 9. * (button.label.chars().count() + label.chars().count()) as f32;
            if room >= width {
                room -= width;
                hints.push(Hint {
                    label: label.into(),
                    button,
                    image,
                    ready: false,
                });
            }
        };
        if profile == InputProfile::Gameplay && !panel {
            for slot in [
                ControlSlot::Interact,
                ControlSlot::Jump,
                ControlSlot::Attack,
                ControlSlot::Burst,
                ControlSlot::Special,
                ControlSlot::Shield,
                ControlSlot::Grab,
                ControlSlot::Projectile,
                ControlSlot::Utility,
            ] {
                if let Some(entry) = prompt.entries.iter().find(|e| e.slot == slot && e.ready) {
                    add(&entry.label, entry.control.clone());
                }
            }
            add("Left", map.named_for(&InputAction::MoveLeft, device));
            add("Right", map.named_for(&InputAction::MoveRight, device));
        } else if profile != InputProfile::Blocked {
            let confirm = if panel {
                "Press key"
            } else {
                prompt.menu_confirm.as_deref().unwrap_or("Select")
            };
            add(confirm, map.named_for(&InputAction::MenuSelect, device));
            add("Back", map.named_for(&InputAction::MenuBack, device));
            add("Up", map.named_for(&InputAction::MenuNavigateUp, device));
            add(
                "Down",
                map.named_for(&InputAction::MenuNavigateDown, device),
            );
            add(
                "Left",
                map.named_for(&InputAction::MenuNavigateLeft, device),
            );
            add(
                "Right",
                map.named_for(&InputAction::MenuNavigateRight, device),
            );
        }
        *drawn = Some(Layout {
            rect,
            seat,
            profile,
            panel,
            hints,
        });
    }
    let Some(model) = drawn.as_mut() else { return };
    let mut redraw = dirty || (roots.is_empty() && !model.hints.is_empty());
    for hint in &mut model.hints {
        if !hint.ready
            && hint
                .image
                .as_ref()
                .is_some_and(|image| glyphs.is_ready(image))
        {
            hint.ready = true;
            redraw = true;
        }
    }
    if !redraw {
        return;
    }
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    if model.hints.is_empty() {
        return;
    }
    let mut node = Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(16.),
        ..default()
    };
    let mut rect = model.rect;
    rect.max.y -= 5.;
    rect.min.y = rect.max.y - 34.;
    surfaces.place(&mut node, rect);
    let font = fonts
        .as_deref()
        .map(|fonts| fonts.text_font(15., UiFontWeight::Semibold))
        .unwrap_or_else(|| TextFont::from_font_size(15.));
    commands
        .spawn((Strip, node, Pickable::IGNORE, GlobalZIndex(47)))
        .with_children(|row| {
            for hint in &model.hints {
                row.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(6.),
                        padding: UiRect::axes(Val::Px(8.), Val::Px(3.)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.055, 0.09, 0.91)),
                    Pickable::IGNORE,
                ))
                .with_children(|item| {
                    if let Some(image) = hint.image.as_ref().filter(|_| hint.ready) {
                        item.spawn((
                            ImageNode::new(image.clone()),
                            Node {
                                width: Val::Px(24.),
                                height: Val::Px(24.),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ));
                    } else {
                        item.spawn((
                            Text::new(&hint.button.label),
                            font.clone(),
                            TextColor(Color::srgb(1., 0.81, 0.42)),
                            Pickable::IGNORE,
                        ));
                    }
                    item.spawn((
                        Text::new(&hint.label),
                        font.clone(),
                        TextColor(Color::WHITE),
                        Pickable::IGNORE,
                    ));
                });
            }
        });
}
