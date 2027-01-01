//! Nodes that take their colours from the theme of the game on the screen.

use ambition_platformer2d_world::ui_theme::{Ink, PanelPicture, UiColors, UiTheme, UiThemes};
use bevy::prelude::*;

/// A role of the theme.
pub type Role = fn(&UiColors) -> Ink;

/// The roles of a node. A system that changes a colour while the game runs
/// reads [`UiThemes`] itself and does not use this.
#[derive(Component, Clone, Copy, Default)]
pub struct Themed {
    pub fill: Option<Role>,
    pub edge: Option<Role>,
    pub text: Option<Role>,
}

impl Themed {
    pub fn fill(role: Role) -> Self {
        Self { fill: Some(role), ..Self::default() }
    }

    pub fn text(role: Role) -> Self {
        Self { text: Some(role), ..Self::default() }
    }
}

pub fn color([r, g, b, a]: Ink) -> Color {
    Color::srgba(r, g, b, a)
}

/// What a box had before the picture of the theme.
#[derive(Component)]
struct Pictured {
    picture: PanelPicture,
    fill: BackgroundColor,
    edge: Option<BorderColor>,
}

/// Put the theme's `panel_picture` on each box with `M`, in place of its fill
/// and its border. Until the picture is loaded the box keeps them.
pub fn picture_the_boxes<M: Component>(app: &mut App) {
    app.add_systems(PostUpdate, picture::<M>
        .run_if(any_with_component::<M>.and_then(resource_exists::<Assets<Image>>))
        .before(bevy::ui::UiSystems::Content));
}

fn picture<M: Component>(
    mut commands: Commands,
    themes: UiThemes,
    assets: Option<Res<AssetServer>>,
    images: Res<Assets<Image>>,
    mut held: Local<Option<(String, Handle<Image>)>>,
    mut boxes: Query<(Entity, &mut BackgroundColor, Option<&mut BorderColor>, Option<&Pictured>), With<M>>,
) {
    let wanted = themes.files().and_then(|files| files.panel_picture.as_ref());
    if held.as_ref().map(|(path, _)| path) != wanted.map(|wanted| &wanted.image) {
        *held = wanted.zip(assets).map(|(wanted, assets)| (wanted.image.clone(), assets.load(wanted.image.clone())));
    }
    let ready = wanted.zip(held.as_ref().map(|(_, image)| image).filter(|image| images.contains(*image)));
    for (entity, mut fill, edge, pictured) in &mut boxes {
        if pictured.map(|pictured| &pictured.picture) == ready.map(|(picture, _)| picture) {
            continue;
        }
        let (old_fill, old_edge) = match pictured {
            Some(pictured) => (pictured.fill, pictured.edge),
            None => (*fill, edge.as_deref().copied()),
        };
        if let Some((picture, image)) = ready {
            *fill = BackgroundColor(Color::NONE);
            if let Some(mut edge) = edge {
                *edge = BorderColor::all(Color::NONE);
            }
            let slices = TextureSlicer { border: BorderRect::all(picture.border), ..default() };
            commands.entity(entity).insert((
                ImageNode::new(image.clone()).with_mode(NodeImageMode::Sliced(slices)),
                Pictured { picture: picture.clone(), fill: old_fill, edge: old_edge },
            ));
        } else {
            *fill = old_fill;
            if let (Some(mut edge), Some(old)) = (edge, old_edge) {
                *edge = old;
            }
            commands.entity(entity).remove::<(ImageNode, Pictured)>();
        }
    }
}

struct ThemedPlugin;

impl Plugin for ThemedPlugin {
    fn build(&self, app: &mut App) {
        // The commands of `Update` have made this frame's nodes by then.
        app.add_systems(PostUpdate, paint.run_if(any_with_component::<Themed>));
    }
}

/// Each face that draws themed nodes installs it.
pub fn install(app: &mut App) {
    if !app.is_plugin_added::<ThemedPlugin>() {
        app.add_plugins(ThemedPlugin);
    }
}

fn paint(
    themes: UiThemes,
    mut drawn: Local<Option<UiTheme>>,
    mut nodes: Query<(Ref<Themed>, Option<&mut BackgroundColor>, Option<&mut BorderColor>, Option<&mut TextColor>)>,
) {
    let theme = themes.here();
    let changed = *drawn != Some(theme);
    *drawn = Some(theme);
    for (roles, fill, edge, text) in &mut nodes {
        if !changed && !roles.is_added() {
            continue;
        }
        let ink = |role: Option<Role>| role.map(|role| color(role(&theme.colors)));
        if let (Some(ink), Some(mut fill)) = (ink(roles.fill), fill) {
            fill.0 = ink;
        }
        if let (Some(ink), Some(mut edge)) = (ink(roles.edge), edge) {
            *edge = BorderColor::all(ink);
        }
        if let (Some(ink), Some(mut text)) = (ink(roles.text), text) {
            text.0 = ink;
        }
    }
}
