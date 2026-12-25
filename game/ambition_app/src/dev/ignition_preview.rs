//! Preview an ignition source on a visible body or prop.

#[cfg(feature = "card_view")]
use ambition_platformer2d::render::rendering::card_view::VisibleCardSources;
use ambition_platformer2d::{
    dev_tools::dev_tools::inspector_visible,
    platformer::lifecycle::{LiveRooms, PresentationOf},
    render::rendering::{
        FeatureVisual, IgnitionDraw, IgnitionProjection, IgnitionProjectionSet, PlayerVisual,
        PropVisual, WithBodyImageSource,
    },
    sim_view::{BodyPoseView, FeatureViewIndex},
    vfx::{
        ignition::{IgnitionIntent, IgnitionLook, IgnitionLooks, IgnitionSource, IgnitionSources, COLD_LOOK,
            DEFAULT_LOOK, MAX_INTENSITY},
        vfx::{VfxMessage, VfxWriter}, LightningKey, LightningLook,
    },
    world::governing_rules::RulesOf,
};
use bevy::prelude::*;
use bevy_inspector_egui::bevy_egui::{
    egui, EguiContext, EguiPrimaryContextPass, PrimaryEguiContext,
};

#[derive(Resource)]
struct Preview {
    subject: Option<Entity>,
    enabled: bool,
    aura: bool,
    look: String,
    intensity: f32,
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            subject: None,
            enabled: false,
            aura: false,
            look: DEFAULT_LOOK.into(),
            intensity: 1.0,
        }
    }
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Preview>();
    app.add_systems(EguiPrimaryContextPass, controls.run_if(inspector_visible));
    app.add_systems(Update, apply.before(IgnitionProjectionSet));
    app.add_systems(Update, apply_aura);
}

type Subject = (
    Or<(With<PlayerVisual>, With<FeatureVisual>, With<PropVisual>)>,
    WithBodyImageSource,
);

fn controls(
    mut contexts: Query<&mut EguiContext, With<PrimaryEguiContext>>,
    mut preview: ResMut<Preview>,
    subjects: Query<
        (
            Entity,
            Option<&Name>,
            Option<&FeatureVisual>,
            Option<&PropVisual>,
            Option<&ViewVisibility>,
        ),
        Subject,
    >,
    #[cfg(feature = "card_view")] cards: VisibleCardSources,
    rules: RulesOf<IgnitionLooks>,
    projected: Option<Res<IgnitionProjection>>,
    draws: Query<(&PresentationOf, &IgnitionDraw, &Visibility)>,
) {
    let Ok(mut context) = contexts.single_mut() else {
        return;
    };
    let context = context.get_mut();
    let screen = context.content_rect();
    let left = (screen.right() - 414.0).max(screen.left() + 12.0);
    egui::Window::new("Ignition")
        .default_open(false)
        .default_pos(egui::pos2(left, screen.top() + 12.0))
        .default_width(240.0)
        .order(egui::Order::Foreground)
        .show(context, |ui| {
            let label = |entity: Entity,
                         name: Option<&Name>,
                         feature: Option<&FeatureVisual>,
                         prop: Option<&PropVisual>| {
                if let Some(prop) = prop {
                    format!("{} · {}", prop.kind, prop.id)
                } else if let Some(feature) = feature {
                    feature.id.clone()
                } else {
                    name.map_or_else(|| entity.to_string(), |name| name.as_str().to_owned())
                }
            };
            #[cfg(feature = "card_view")]
            let card_subjects: bevy::ecs::entity::EntityHashSet = cards.iter().collect();
            let mut options: Vec<_> = subjects
                .iter()
                .filter(|(entity, _, _, _, visibility)| {
                    #[cfg(feature = "card_view")]
                    if card_subjects.contains(entity) {
                        return true;
                    }
                    visibility.is_some_and(|visibility| visibility.get())
                        || preview.subject == Some(*entity)
                })
                .map(|(entity, name, feature, prop, _)| {
                    (label(entity, name, feature, prop), entity)
                })
                .collect();
            options.sort_unstable();
            let current = preview
                .subject
                .and_then(|entity| subjects.get(entity).ok())
                .map_or_else(
                    || "Choose a subject".to_owned(),
                    |(entity, name, feature, prop, _)| label(entity, name, feature, prop),
                );
            egui::ComboBox::from_id_salt("ignition_subject")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut preview.subject, None, "No subject");
                    for (name, entity) in options {
                        ui.selectable_value(&mut preview.subject, Some(entity), name);
                    }
                });
            ui.checkbox(&mut preview.enabled, "Preview fire");
            ui.checkbox(&mut preview.aura, "Preview lightning aura");
            let selected = preview.subject.and_then(|body| rules.of(body));
            let mut names = vec![DEFAULT_LOOK, COLD_LOOK];
            if let Some(looks) = selected {
                names.extend(looks.looks.keys().map(String::as_str));
            }
            names.sort_unstable();
            names.dedup();
            egui::ComboBox::from_id_salt("ignition_look")
                .selected_text(preview.look.as_str())
                .show_ui(ui, |ui| {
                    for name in names {
                        ui.selectable_value(&mut preview.look, name.to_owned(), name);
                    }
                });
            ui.add(
                egui::Slider::new(&mut preview.intensity, 0.0..=MAX_INTENSITY).text("Intensity"),
            );
            if let Some(body) = preview.subject {
                if !names_available(selected, &preview.look) {
                    ui.label("This look is unavailable in the selected room.");
                }
                if let Some(wanted) = projected.as_ref().and_then(|projected| projected.get(body)) {
                    ui.separator();
                    ui.label(format!(
                        "{} at {:.2} from {} / {}",
                        wanted.name,
                        wanted.intent.intensity,
                        wanted.source.producer,
                        wanted.source.key,
                    ));
                    ui.label(format!("Regions — {:?}", wanted.regions));
                }
                if let Some((_, draw, _)) = draws.iter().find(|(owner, _, visibility)| {
                    owner.0 == body && **visibility != Visibility::Hidden
                }) {
                    ui.label(format!(
                        "{:?} sample with {} alpha steps · {:.2}",
                        draw.sample, draw.alpha_steps, draw.intensity,
                    ));
                }
            }
        });
}

fn apply_aura(
    preview: Res<Preview>,
    features: Option<Res<FeatureViewIndex>>,
    visuals: Query<Option<&FeatureVisual>, Subject>,
    poses: Query<&BodyPoseView>,
    rooms: LiveRooms,
    mut vfx: VfxWriter,
) {
    let Some(visual) = preview.subject.filter(|_| preview.aura) else { return };
    let Ok(feature) = visuals.get(visual) else { return };
    let room = rooms.of(visual);
    let owner = feature.and_then(|feature| features.as_ref()?.source_in(&feature.id, room)).unwrap_or(visual);
    let Ok(pose) = poses.get(owner) else { return };
    vfx.write_in(room, VfxMessage::LightningAura {
        key: LightningKey::scoped(Some(owner), &format!("dev.preview.aura.{room:?}")),
        owner,
        center: Default::default(),
        half: pose.size * 0.72,
        look: LightningLook::AURA,
        hold: 0.15,
    });
}

fn names_available(looks: Option<&IgnitionLooks>, name: &str) -> bool {
    let fallback = IgnitionLooks::default();
    looks.unwrap_or(&fallback).resolve(Some(name)).is_some()
}

fn apply(
    mut commands: Commands,
    preview: Res<Preview>,
    mut previous: Local<Option<Entity>>,
    rules: RulesOf<IgnitionLooks>,
    subjects: Query<(), Subject>,
    mut sources: Query<Option<&mut IgnitionSources>>,
) {
    let fallback = IgnitionLooks::default();
    let current = preview
        .subject
        .filter(|body| preview.enabled && preview.intensity > 0.0 && subjects.contains(*body))
        .and_then(|body| {
            rules
                .of(body)
                .unwrap_or(&fallback)
                .resolve(Some(&preview.look))
                .map(|look| (body, look))
        });
    if current.is_none() && previous.is_none() {
        return;
    }
    let source = IgnitionSource {
        producer: "dev.ignition_preview".into(),
        key: "preview".into(),
    };
    let subject = current.map(|(entity, _)| entity);
    if let Some(old) = previous.filter(|old| subject != Some(*old)) {
        if let Ok(Some(mut values)) = sources.get_mut(old) {
            values.set(
                source.clone(),
                IgnitionIntent {
                    look: IgnitionLook::FIRE,
                    intensity: 0.0,
                },
            );
            if values.is_empty() {
                commands.entity(old).try_remove::<IgnitionSources>();
            }
        }
    }
    *previous = subject;
    let Some((body, look)) = current else { return };
    let Ok(values) = sources.get_mut(body) else {
        return;
    };
    let intent = IgnitionIntent {
        look,
        intensity: preview.intensity,
    };
    if let Some(mut values) = values {
        values.set_named(source, preview.look.clone(), intent);
    } else {
        let mut values = IgnitionSources::default();
        values.set_named(source, preview.look.clone(), intent);
        commands.entity(body).try_insert(values);
    }
}
