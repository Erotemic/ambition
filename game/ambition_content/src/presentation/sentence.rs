//! Time served covers only the local view of the person who served it.
use ambition_input::ParticipantId;
use ambition_platformer2d::{
    characters::control::DrivingParticipant, lives::law::LawLedger, rollback::LocalPlayers,
};
use ambition_platformer2d_shared_tangle::{
    lifecycle::{LiveSessionScope, SpawnSessionScopedExt},
    sim_id::SimId,
};
use ambition_render::{
    ui_fonts::{UiFontWeight, UiFonts},
    ui_surface::ParticipantSurface,
};
use bevy::prelude::*;

#[derive(Component)]
pub(super) struct Sentence(ParticipantId);

pub(super) fn show(
    mut commands: Commands,
    ledger: Option<Res<LawLedger>>,
    bodies: Query<(&DrivingParticipant, &SimId)>,
    local: Option<Res<LocalPlayers>>,
    scope: LiveSessionScope,
    surface: ParticipantSurface,
    fonts: Option<Res<UiFonts>>,
    mut panels: Query<(Entity, &Sentence, &mut Node)>,
) {
    let Some(scope) = scope.get() else { return };
    let serving = |id: &SimId| ledger.as_ref().is_some_and(|ledger| ledger.serving(id));
    if panels.is_empty() && !bodies.iter().any(|(_, id)| serving(id)) {
        return;
    }
    let here = |id: ParticipantId| {
        local
            .as_ref()
            .is_none_or(|local| local.0.contains(&usize::from(id.slot())))
    };
    let seats: Vec<_> = bodies
        .iter()
        .map(|(seat, _)| ParticipantId(seat.0 .0))
        .filter(|id| here(*id))
        .collect();
    for (entity, panel, _) in &panels {
        if !seats.contains(&panel.0)
            || !bodies
                .iter()
                .any(|(seat, id)| seat.0 .0 == panel.0.slot() && serving(id))
        {
            commands.entity(entity).despawn();
        }
    }
    for (seat, id) in &bodies {
        if !serving(id) {
            continue;
        }
        let owner = ParticipantId(seat.0 .0);
        let Some(area) = surface.menu_rect(owner, &seats) else {
            continue;
        };
        if let Some((_, _, mut node)) = panels.iter_mut().find(|(_, s, _)| s.0 == owner) {
            surface.place(&mut node, area);
            continue;
        }
        let mut node = Node {
            padding: UiRect::all(Val::Px(20.)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        };
        surface.place(&mut node, area);
        let font = fonts
            .as_ref()
            .map(|f| f.text_font(22., UiFontWeight::Semibold))
            .unwrap_or_default();
        commands
            .spawn_in_session(
                scope,
                (
                    Sentence(owner),
                    node,
                    BackgroundColor(Color::BLACK),
                    ZIndex(47),
                ),
            )
            .with_child((
                Text::new("One hour for each ten coins. It was mostly paperwork."),
                font,
                TextColor(Color::WHITE),
                TextLayout::justify(Justify::Center),
            ));
    }
}
