//! The Cards route puts the table menu over the saloon. The table takes
//! the place of the menu when the player chooses a game.

use ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog;
use ambition_platformer2d::game_shell::{ShellCommand, ShellPauseMenu};
use ambition_platformer2d::input::MenuControlFrame;
use ambition_platformer2d::platformer::camera_layers::{ACTIVITY_CAMERA_ORDER, ACTIVITY_UNDER_HUD_CAMERA_ORDER};
use ambition_platformer2d::sfx::{ids, SfxEmitter, SfxMessage, SfxWriter};
use bevy::prelude::*;
use bevy_cards::core::Card;

use ambition_platformer2d::render::{panel_ui::{PanelPainter, PanelRowButton}, ui_surface::ParticipantSurface};
use ambition_platformer2d::world::panels::{PanelRowView, PanelRowState, PanelSpec, PanelView};
use crate::{CardGame, skin::{load_image, Room}};

#[derive(Resource, Debug)]
pub struct GameChoice {
    pub panel: PanelView,
    above: usize,
    pub(crate) taken: Option<CardGame>,
}

impl GameChoice {
    pub(crate) fn at(game: Option<CardGame>) -> Self {
        let spec: PanelSpec = ron::from_str(include_str!("../assets/data/panels.ron")).expect("the card menu");
        let problems = spec.problems_as("table");
        assert!(problems.is_empty(), "card menu {problems:?}");
        let rows: Vec<_> = spec.rows.into_iter().enumerate().map(|(number, row)| PanelRowView {
            number: number as u16, key: row.key, text: row.text, detail: row.detail, state: PanelRowState::Open,
            icon: None, price: 0, left: None,
        }).collect();
        let cursor = game.and_then(|game| rows.iter().position(|row| row.key == game.key())).unwrap_or(0);
        let panel = PanelView {
            panel: "table".into(), title: spec.title, text: spec.text, kind: spec.kind, cursor, rows, ..default()
        };
        Self { panel, above: cursor, taken: None }
    }

    fn step(&mut self, right: i32, down: i32) -> bool {
        let leave = self.panel.rows.len();
        let place = &mut self.panel.cursor;
        let before = *place;
        if *place == leave {
            if down < 0 || right != 0 { *place = self.above; }
        } else if down > 0 {
            (self.above, *place) = (*place, leave);
        } else {
            *place = (*place as i32 + right).rem_euclid(leave as i32) as usize;
        }
        *place != before
    }
}

#[derive(Component)]
pub(crate) struct ChoiceScene(usize, Vec2);

#[derive(Component)]
pub(crate) struct ChoiceCamera;

pub(crate) fn show_the_choice(
    mut commands: Commands,
    choice: Option<Res<GameChoice>>,
    cameras: Query<Entity, With<ChoiceCamera>>,
    scene: Query<(Entity, &ChoiceScene)>,
    surface: ParticipantSurface,
    painter: PanelPainter,
    server: Option<Res<AssetServer>>,
    catalog: Option<Res<Platformer2dAssetCatalog>>,
) {
    let size = surface.display_rect().size();
    for (entity, drawn) in &scene {
        if choice.as_ref().is_some_and(|c| c.panel.cursor == drawn.0 && size == drawn.1) { return; }
        commands.entity(entity).despawn();
    }
    let Some(choice) = choice else {
        for entity in &cameras { commands.entity(entity).despawn(); }
        return;
    };
    let camera = cameras.single().unwrap_or_else(|_| commands.spawn((
        ChoiceCamera, Camera2d, Camera {
            order: ACTIVITY_UNDER_HUD_CAMERA_ORDER,
            clear_color: ClearColorConfig::Custom(Color::srgb(0.1, 0.05, 0.03)), ..default()
        }, bevy::camera::visibility::RenderLayers::none(),
    )).id());
    let image = |name: &str| server.as_deref().and_then(|server| load_image(server, catalog.as_deref(), name));
    let view = &choice.panel;
    commands.spawn((
        ChoiceScene(view.cursor, size), UiTargetCamera(camera),
        Node {
            width: Val::Percent(100.), height: Val::Percent(100.), flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center, justify_content: JustifyContent::Center,
            row_gap: Val::VMin(2.), overflow: Overflow::clip(), ..default()
        },
    )).with_children(|root| {
        if let Some(room) = image(Room::Saloon.file()) {
            root.spawn((
                Node { position_type: PositionType::Absolute, min_width: Val::Percent(100.), min_height: Val::Percent(100.), aspect_ratio: Some(2400. / 1400.), ..default() },
                ImageNode { image: room, color: Color::srgb(0.42, 0.38, 0.36), ..default() }, Pickable::IGNORE,
            ));
        }
        let cards = image("cards");
        painter.menu(root, size, view, Some("Leave"), Some(&|tile, row, height| {
            if let (Some(cards), Some(game)) = (&cards, CardGame::from_key(&row.key)) {
                fan(tile, game, cards, height);
            }
        }));
    });
}

/// The game's cards, held in a fan at the top of its tile.
fn fan(tile: &mut ChildSpawnerCommands, game: CardGame, cards: &Handle<Image>, height: f32) {
    let hand = Card::parse_list(game.fan()).expect("the cards of a tile are cards");
    let middle = (hand.len() as f32 - 1.0) / 2.0;
    // Two cards cross, and more spread, inside the tile.
    let (apart, turn): (f32, f32) = match hand.len() {
        2 => (11.0, 0.3),
        3 => (7.0, 0.16),
        _ => (4.2, 0.12),
    };
    for (index, card) in hand.into_iter().enumerate() {
        let from_middle = index as f32 - middle;
        let unit = height / 30.;
        let width = 17. * unit;
        tile.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.),
                margin: UiRect::left(Val::Px(from_middle * apart * unit - width * 0.5)),
                top: Val::Px((2. + from_middle * from_middle * apart * turn * 0.5) * unit),
                width: Val::Px(width),
                height: Val::Px(23.8 * unit),
                ..default()
            },
            UiTransform::from_rotation(Rot2::radians(from_middle * turn)),
            Pickable::IGNORE,
            ImageNode { image: cards.clone(), rect: Some(bevy_cards::skin::face_rect(card, crate::skin::FACE_CELL, crate::skin::FACE_GAP)), ..default() },
        ));
    }
}

/// Read the player's menu presses and pointer, and mark the chosen place.
#[allow(clippy::too_many_arguments)]
pub(crate) fn choose(
    choice: Option<ResMut<GameChoice>>,
    shell_menu: Option<Res<ShellPauseMenu>>,
    mut menu: Option<ResMut<MenuControlFrame>>,
    pointed: Query<(&PanelRowButton, &Interaction), Changed<Interaction>>,
    mut cameras: Query<&mut Camera, With<ChoiceCamera>>,
    cursor: Option<Res<bevy::ecs::message::Messages<bevy::window::CursorMoved>>>,
    mut shell: MessageWriter<ShellCommand>,
    mut sfx: SfxWriter,
) {
    let Some(mut choice) = choice else { return };
    // A menu above the choice draws on the HUD camera.
    let under = shell_menu.is_some_and(|menu| menu.open);
    let order = if under { ACTIVITY_UNDER_HUD_CAMERA_ORDER } else { ACTIVITY_CAMERA_ORDER };
    for mut camera in &mut cameras {
        if camera.order != order {
            camera.order = order;
        }
    }
    if under || choice.taken.is_some() {
        return;
    }
    let press = menu.as_deref().copied().unwrap_or_default();
    let mut select = press.select;
    let mut moved = choice.step(i32::from(press.right) - i32::from(press.left), i32::from(press.down) - i32::from(press.up));
    for (place, interaction) in &pointed {
        let pointed = *interaction == Interaction::Hovered && cursor.as_ref().is_some_and(|events| !events.is_empty());
        if place.seat.is_none() && (*interaction == Interaction::Pressed || pointed) {
            moved |= choice.panel.cursor != usize::from(place.number);
            choice.panel.cursor = usize::from(place.number);
            select |= *interaction == Interaction::Pressed;
        }
    }
    let sound = if press.back || press.start || (select && choice.panel.cursor == choice.panel.rows.len()) {
        shell.write(ShellCommand::QuitToHome);
        // The launcher can be there in this same frame. It must not take the
        // press that left the card games as a choice of its own.
        if let Some(menu) = menu.as_deref_mut() {
            *menu = MenuControlFrame::default();
        }
        ids::UI_MENU_BACK
    } else if select {
        let row = &choice.panel.rows[choice.panel.cursor];
        let Some(game) = CardGame::from_key(&row.key) else {
            warn!("unknown card game {}", row.key);
            return;
        };
        choice.taken = Some(game);
        ids::UI_MENU_ACCEPT
    } else if moved {
        ids::UI_MENU_MOVE
    } else {
        return;
    };
    sfx.write(SfxMessage::PlayWithGain { id: sound, emitter: SfxEmitter::Global, gain: 1.0 });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_goes_round_the_games_and_down_to_the_way_out() {
        let mut choice = GameChoice::at(Some(CardGame::War));
        assert_eq!(choice.panel.cursor, 1);
        assert!(choice.step(1, 0) && choice.step(1, 0) && choice.panel.cursor == 0);
        assert!(choice.step(1, 0) && choice.panel.cursor == 1);
        assert!(!choice.step(0, -1));
        assert!(choice.step(0, 1) && choice.panel.cursor == choice.panel.rows.len());
        assert!(!choice.step(0, 1));
        assert!(choice.step(0, -1) && choice.panel.cursor == 1, "up goes back to the tile");
    }

    #[test]
    fn each_game_has_its_key_and_its_cards() {
        for game in CardGame::ALL {
            assert_eq!(CardGame::from_key(game.key()), Some(game));
            assert!(Card::parse_list(game.fan()).is_some());
        }
        assert_eq!(CardGame::from_key("bridge"), None);
    }
}
