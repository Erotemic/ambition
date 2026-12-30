//! The listener can pass a conversation or use the normal Talk control.
use super::*;
use crate::overheard::OverheardView;
use ambition_entity_catalog::action_scheme::ControlSlot;
use ambition_input::InputOwner;
use ambition_platformer2d_shared_tangle::gameplay_presentation::ResolvedGameplayPresentation;
use ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot;
use ambition_sim_view::{ControlContextKind, ControlPrompt};

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct CaptionInputs<'w> {
    time: Option<Res<'w, Time>>,
    layout: Option<Res<'w, ResolvedGameplayPresentation>>,
    prompt: Option<Res<'w, ControlPrompt>>,
    glyphs: ambition_render::control_glyphs::ControlGlyphImages<'w>,
}

pub(super) fn sync_ambition_overheard_ui(
    mut commands: Commands,
    overheard: Option<Res<OverheardView>>,
    views: DialogViews,
    roots: Query<Entity, With<AmbitionOverheardRoot>>,
    surface: ParticipantSurface,
    mut state: ResMut<AmbitionOverheardBox>,
    inputs: BoxInputs,
    caption: CaptionInputs,
) {
    let occupied = views.iter().any(|(_, view, _)| view.active)
        || caption.prompt.as_ref().is_some_and(|p| {
            matches!(
                p.context,
                ControlContextKind::Menu | ControlContextKind::Dialogue
            )
        });
    let mut rect = surface.rect(Some(InputOwner::Primary));
    let touch = caption
        .layout
        .as_ref()
        .is_some_and(|p| p.controls.primary_actions.is_some());
    if let (Some(area), Some(layout)) = (&mut rect, &caption.layout) {
        area.min = area.min.max(layout.display_safe_rect.min);
        area.max = area.max.min(layout.display_safe_rect.max);
    }
    let visible = rect.is_some() && !occupied && overheard.as_ref().is_some_and(|v| v.0.active);
    let look = &inputs.tuning.0.overheard_look;
    let step = caption
        .time
        .as_ref()
        .map_or(1.0, |time| time.delta_secs() / look.fade_s);
    let exposure = if occupied || rect.is_none() {
        0.0
    } else if visible {
        (state.exposure + step).min(1.0)
    } else {
        (state.exposure - step).max(0.0)
    };
    let changed = overheard.as_ref().is_some_and(|v| v.is_changed());
    if !(changed
        || visible != state.shown
        || exposure != state.exposure
        || state.drawn.viewport != rect
        || state.touch != touch
        || inputs.changed()
        || caption.prompt.as_ref().is_some_and(|p| p.is_changed()))
    {
        return;
    }
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    state.drawn.viewport = rect;
    state.touch = touch;
    state.shown = visible;
    state.exposure = exposure;
    if visible {
        state.last = overheard.as_deref().cloned();
    } else if exposure == 0.0 {
        state.last = None;
        state.drawn.playback.clear();
    }
    let AmbitionOverheardBox { last, drawn, .. } = &mut *state;
    if let (Some(view), Some(area)) = (last, rect) {
        spawn_overheard_strip(
            &mut commands,
            &inputs,
            &surface,
            &caption,
            view,
            area,
            drawn,
            touch,
            exposure,
        );
    }
}

#[derive(Component)]
pub(super) struct SpeakerMark(Entity);

pub(super) fn follow_speaker(
    surface: ParticipantSurface,
    cameras: Query<&ResolvedCameraSnapshot>,
    bodies: Query<&ambition_platformer2d::engine_core::BodyKinematics>,
    mut marks: Query<(&SpeakerMark, &mut Node)>,
) {
    for (mark, mut node) in &mut marks {
        let owner = InputOwner::Primary;
        let Some(((frame, area), body)) = surface
            .view(owner)
            .and_then(|view| cameras.get(view).ok()?.0.as_ref())
            .zip(surface.gameplay_rect(Some(owner)))
            .zip(bodies.get(mark.0).ok())
        else {
            node.display = Display::None;
            continue;
        };
        let view = &frame.snapshot;
        let head = body.aabb().min;
        let delta = Vec2::new(
            body.pos.x - view.center_world.x,
            head.y - view.center_world.y - 12.0,
        );
        let size = Vec2::new(view.visible_view.x, view.visible_view.y);
        let position =
            area.center() + Mat2::from_angle(view.rotation_radians) * delta / size * area.size();
        node.display = if area.contains(position) {
            Display::Flex
        } else {
            Display::None
        };
        let offset = position - surface.display_rect().min - Vec2::splat(4.0);
        node.left = Val::Px(offset.x);
        node.top = Val::Px(offset.y);
    }
}

fn spawn_overheard_strip(
    commands: &mut Commands,
    inputs: &BoxInputs,
    surface: &ParticipantSurface,
    caption: &CaptionInputs,
    view: &OverheardView,
    area: Rect,
    state: &mut AmbitionDialogBox,
    touch: bool,
    alpha: f32,
) {
    let dialogue = &view.0;
    let look = &inputs.tuning.0.overheard_look;
    let words =
        lowered_ambition_text(inputs.pack.get()).expect("the selected pack supplies dialogue text");
    let name = dialogue.speaker_label.trim();
    let SpeakerPortrait {
        portrait_image,
        portrait_source_rect,
        sick,
        monogram,
        accent,
    } = speaker_portrait(inputs, dialogue, name, &mut state.playback);
    let accent = accent.mix(&Color::WHITE, 0.53).with_alpha(alpha);
    let ink = rgb(look.ink).with_alpha(alpha);
    let mut profile = DialogLayoutProfile::for_viewport(area.size());
    let diameter = look
        .portrait
        .min(area.height() * 0.14)
        .min(area.width() * 0.11);
    profile.portrait_width = diameter;
    profile.portrait_height = diameter;
    profile.portrait_border = 0.0;
    profile.portrait_padding = 0.0;
    profile.speaker_font_size = diameter * 0.34 - 12.0;
    let font = |size: f32, weight| {
        inputs.ui_fonts.as_deref().map_or_else(
            || TextFont {
                font_size: FontSize::Px(size),
                ..default()
            },
            |fonts| fonts.text_font(size, weight),
        )
    };
    let width = (area.width() * look.width_fraction)
        .max(520.0)
        .min(look.max_width)
        .min(area.width() - 16.0);
    let mut root = Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: if touch {
            JustifyContent::FlexStart
        } else {
            JustifyContent::FlexEnd
        },
        padding: UiRect {
            top: Val::Px((area.height() * 0.078).min(84.0) - look.slide * (1.0 - alpha)),
            bottom: Val::Px(18.0 - look.slide * (1.0 - alpha)),
            ..default()
        },
        ..default()
    };
    surface.place(&mut root, area);
    if let Some(body) = view.2.mark {
        commands.spawn((
            AmbitionOverheardRoot,
            SpeakerMark(body),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(8.0),
                height: Val::Px(8.0),
                border_radius: BorderRadius::MAX,
                display: Display::None,
                ..default()
            },
            BackgroundColor(accent),
            ZIndex(43),
        ));
    }
    commands
        .spawn((
            root,
            AmbitionOverheardRoot,
            ZIndex(44),
            Name::new("Overheard caption"),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(width),
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                    column_gap: Val::Px(10.0),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    ..default()
                },
                BackgroundColor(rgb(look.panel).with_alpha(look.opacity * alpha)),
            ))
            .with_children(|strip| {
                for right in [false, true] {
                    let line = Val::Px(look.bracket);
                    let edge = if right == view.2.right {
                        accent
                    } else {
                        accent.with_alpha(alpha * 0.35)
                    };
                    strip.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: if right { Val::Auto } else { Val::Px(0.0) },
                            right: if right { Val::Px(0.0) } else { Val::Auto },
                            width: Val::Px(10.0),
                            height: Val::Percent(100.0),
                            border: UiRect {
                                left: if right { Val::ZERO } else { line },
                                right: if right { line } else { Val::ZERO },
                                top: line,
                                bottom: line,
                            },
                            ..default()
                        },
                        BorderColor::all(edge),
                    ));
                }
                spawn_portrait(
                    strip,
                    portrait_image,
                    portrait_source_rect,
                    sick,
                    &monogram,
                    accent,
                    &profile,
                    &font,
                    &inputs.tuning.0.dialog_look,
                    BorderRadius::MAX,
                );
                let available = width - diameter - 44.0 - if view.1 { 128.0 } else { 0.0 };
                let count = name.chars().count() + 2 + view.2.letters;
                let two_lines = available * 2.0 / (0.6 * count as f32);
                let size = (profile.body_font_size * look.font_scale).min(two_lines.max(11.0));
                strip
                    .spawn((
                        Text::new(format!("{name}  ")),
                        font(size, UiFontWeight::Semibold),
                        TextColor(accent),
                        TextLayout::new(Justify::Left, LineBreak::WordOrCharacter),
                        Node {
                            flex_grow: 1.0,
                            flex_basis: Val::Px(0.0),
                            min_width: Val::Px(0.0),
                            ..default()
                        },
                    ))
                    .with_child((
                        TextSpan::new(dialogue.body.clone()),
                        font(size, UiFontWeight::Regular),
                        TextColor(ink),
                    ));
                if view.1 {
                    let control = caption.prompt.as_deref().and_then(|p| {
                        p.entries
                            .iter()
                            .find(|entry| entry.slot == ControlSlot::Interact)?
                            .control
                            .as_ref()
                    });
                    let image = control.and_then(|c| caption.glyphs.load(c.glyph.as_deref()?));
                    let join = words.line("dialog.join");
                    let hint = if let Some(image) = image {
                        strip.spawn((
                            ImageNode {
                                color: Color::WHITE.with_alpha(alpha),
                                ..ImageNode::new(image)
                            },
                            Node {
                                height: Val::Px(size * 1.5),
                                ..default()
                            },
                        ));
                        join.to_owned()
                    } else {
                        let key =
                            control.map_or(words.line("dialog.interact"), |c| c.label.as_str());
                        format!("{key}  {join}")
                    };
                    strip.spawn((
                        Text::new(hint),
                        font(size * 0.78, UiFontWeight::Semibold),
                        TextColor(ink),
                        AmbitionDialogContinueHint,
                    ));
                }
            });
        });
}
