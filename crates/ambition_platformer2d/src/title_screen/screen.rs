//! Draws the title screen. See [the module](super).

use bevy::prelude::*;

use crate::game_shell::BasicShellUiRoot;
use ambition_platformer2d_world::ui_theme::UiThemes;
use crate::game_shell::{LauncherTab, ShellExperienceRegistry, ShellLaunchEntry, ShellLauncherState};
use ambition_menu::render::bevy_ui::{AmbitionMenuControlKind, BevyUiMenuPanel, BevyUiMenuTab};
use ambition_menu::{MenuControlKind, MenuVisualState};
use crate::persistence::settings::{ResolvedVisualQuality, TextureResolutionScale};
use crate::sprite_sheet::game_assets::ParallaxTheme;

use super::look::TitleLook;

/// The scene behind the row `entry`. An `entry` of `None` is the Exit row, and
/// a scene of `None` is the flat colour.
///
/// Each provider names the look of its row (`launcher_look`); this resolves
/// the name to a backdrop theme. No route name is read.
fn scene_of(entry: Option<&ShellLaunchEntry>, look: &TitleLook) -> Option<ParallaxTheme> {
    entry.map_or(look.exit_scene.as_deref(), |entry| entry.look.as_deref().or(look.scene.as_deref())).and_then(ParallaxTheme::from_key)
}

/// The root of the backdrop: one for the title screen, behind the menu.
#[derive(Component)]
pub struct TitleBackdrop;

/// One scene of the backdrop. `shown` goes to `wanted` over `TitleLook::fade_s`; a
/// scene that is not wanted and not shown is taken away.
#[derive(Component)]
pub struct TitleScene {
    pub theme: ParallaxTheme,
    /// The folder of its images: the resolution of the quality tier it was
    /// made at.
    subdir: &'static str,
    shown: f32,
    wanted: f32,
}

/// One layer of a scene, and how much it drifts.
#[derive(Component)]
struct TitleLayer {
    depth: f32,
}

pub struct TitleScreenPlugin;

impl Plugin for TitleScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TitleLook>();
        app.add_systems(
            Update,
            (
                (show_the_scene_of_the_cursor, fade_and_drift_the_scenes).chain().run_if(the_launcher_is_up),
                take_the_backdrop_away
                    .run_if(not(the_launcher_is_up))
                    .run_if(any_with_component::<TitleBackdrop>),
            )
                // An app that does not draw has no backdrop.
                .run_if(resource_exists::<AssetServer>)
                .run_if(resource_exists::<Time>)
                .run_if(resource_exists::<ShellLauncherState>)
                .run_if(resource_exists::<ShellExperienceRegistry>),
        );
        // After the menu is made (`Update`) and before its layout, so a menu
        // is never drawn for one frame in the renderer's shape: a change of
        // tab makes the menu again, and that frame would show as a blink.
        // The launcher menu is the basic shell presentation's.
                app.add_systems(
            PostUpdate,
            style_the_launcher_menu
                .before(bevy::ui::UiSystems::Layout)
                .run_if(the_launcher_is_up)
                .run_if(resource_exists::<Time>),
        );
    }
}

fn the_launcher_is_up(launcher: Option<Res<ShellLauncherState>>) -> bool {
    launcher.is_some_and(|launcher| launcher.active)
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where a layer is at `seconds`: in the middle of the view, and to one side
/// of it by its drift.
fn layer_left(look: &TitleLook, depth: f32, seconds: f32) -> Val {
    let swing = (seconds * std::f32::consts::TAU / look.drift_period_s).sin();
    Val::Vw(-(look.layer_vw - 100.0) * 0.5 + depth * look.drift_vw * swing)
}

/// Want the scene of the row the cursor is on, and make it if it is not there.
fn show_the_scene_of_the_cursor(
    mut commands: Commands,
    look: Res<TitleLook>,
    launcher: Res<ShellLauncherState>,
    registry: Res<ShellExperienceRegistry>,
    quality: Option<Res<ResolvedVisualQuality>>,
    asset_server: Res<AssetServer>,
    time: Res<Time>,
    roots: Query<Entity, With<TitleBackdrop>>,
    mut scenes: Query<&mut TitleScene>,
    mut order: Local<i32>,
) {
    let budget = quality.as_deref().map(|quality| &quality.budget.parallax);
    // ⛔ No parallax: no backdrop. It returned and left the backdrop that
    // was there.
    if budget.is_some_and(|budget| !budget.enabled) {
        for root in &roots {
            commands.entity(root).try_despawn();
        }
        return;
    }
    let subdir = budget.map_or(TextureResolutionScale::Full, |budget| budget.resolution_scale).parallax_subdir();
    // The settings tab has no game under the cursor, and an Exit row can name
    // no scene: the scene stays.
    let present_scene = || scenes.iter().find(|scene| scene.wanted > 0.5).map(|scene| scene.theme);
    let wanted = match launcher.tab {
        LauncherTab::Home => {
            let entries = registry.launch_entries();
            let row = entries.iter().filter(|entry| entry.available).nth(launcher.selected);
            scene_of(row, &look).or_else(|| if row.is_none() { present_scene() } else { None })
        }
        LauncherTab::Settings => present_scene(),
    };

    let root = roots.iter().next().unwrap_or_else(|| {
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(look.colour()),
                // Behind the menu (1000) and behind each control on the screen.
                GlobalZIndex(-100),
                TitleBackdrop,
                Name::new("title backdrop"),
            ))
            .id()
    });

    // A scene of another quality tier is not the wanted scene: the scene of
    // the new tier fades in over it. It kept the images of the tier it was
    // made at.
    let mut present = false;
    for mut scene in &mut scenes {
        let is_wanted = Some(scene.theme) == wanted && scene.subdir == subdir;
        present |= is_wanted;
        scene.wanted = if is_wanted { 1.0 } else { 0.0 };
    }
    let Some(wanted) = wanted.filter(|_| !present) else {
        return;
    };
    // The first scene of the screen is there at once: there is nothing to fade from.
    let shown = if scenes.is_empty() { 1.0 } else { 0.0 };
    *order += 1;
    let seconds = time.elapsed_secs();
    commands.entity(root).with_children(|root| {
        root.spawn((
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            // The newest scene is in front, so it fades in over the one before.
            ZIndex(*order),
            TitleScene { theme: wanted, subdir, shown, wanted: 1.0 },
            Name::new(format!("title scene: {}", wanted.key())),
        ))
        .with_children(|scene| {
            for (layer, depth) in look.layers() {
                let mut image = ImageNode::new(asset_server.load(format!("{subdir}/{}_{layer}.png", wanted.key())));
                image.color = Color::WHITE.with_alpha(smoothstep(shown));
                scene.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Vw(look.layer_vw),
                        aspect_ratio: Some(1.0),
                        // Its middle on the middle of the view.
                        top: Val::Percent(50.0),
                        margin: UiRect::top(Val::Vw(-look.layer_vw * 0.5)),
                        ..default()
                    },
                    UiTransform::from_translation(Val2::new(layer_left(&look, depth, seconds), Val::ZERO)),
                    image,
                    TitleLayer { depth },
                ));
            }
        });
    });
}

/// Move each scene to the alpha it is wanted at, and each layer along its drift.
fn fade_and_drift_the_scenes(
    mut commands: Commands,
    look: Res<TitleLook>,
    time: Res<Time>,
    mut scenes: Query<(Entity, &mut TitleScene)>,
    mut layers: Query<(&ChildOf, &TitleLayer, &mut UiTransform, &mut ImageNode)>,
) {
    let step = time.delta_secs() / look.fade_s;
    for (entity, mut scene) in &mut scenes {
        scene.shown = if scene.wanted > scene.shown { (scene.shown + step).min(1.0) } else { (scene.shown - step).max(0.0) };
        if scene.shown <= 0.0 && scene.wanted <= 0.0 {
            commands.entity(entity).try_despawn();
        }
    }
    let seconds = time.elapsed_secs();
    for (parent, layer, mut place, mut image) in &mut layers {
        let Ok((_, scene)) = scenes.get(parent.parent()) else {
            continue;
        };
        // A transform moves the picture and starts no layout.
        place.translation.x = layer_left(&look, layer.depth, seconds);
        image.color = Color::WHITE.with_alpha(smoothstep(scene.shown));
    }
}

/// The launcher is gone (a game is on, or a card): so is its backdrop.
fn take_the_backdrop_away(mut commands: Commands, roots: Query<Entity, With<TitleBackdrop>>) {
    for root in &roots {
        commands.entity(root).try_despawn();
    }
}

/// `entity` is a part of the launcher's menu: one of the `steps` entities
/// above it is the launcher's root.
fn in_the_launcher(entity: Entity, steps: usize, parents: &Query<&ChildOf>, roots: &Query<(), With<BasicShellUiRoot>>) -> bool {
    parents.iter_ancestors(entity).take(steps).any(|above| roots.contains(above))
}

/// The alpha of the cursor's edge at `seconds`.
fn cursor_edge_alpha(look: &TitleLook, seconds: f32) -> f32 {
    let breath = 0.5 + 0.5 * (seconds * std::f32::consts::TAU / look.cursor_breath_s).sin();
    look.cursor_edge_low + (1.0 - look.cursor_edge_low) * breath
}

/// Give the launcher's menu the shape of a title screen (see the module doc).
///
/// Each write is only on a difference, so a menu at rest changes one thing in
/// a frame: the edge of the cursor's row.
fn style_the_launcher_menu(
    mut commands: Commands,
    look: Res<TitleLook>,
    themes: UiThemes,
    time: Res<Time>,
    backdrops: Query<(), With<TitleBackdrop>>,
    roots: Query<(), With<BasicShellUiRoot>>,
    root_ids: Query<Entity, With<BasicShellUiRoot>>,
    parents: Query<&ChildOf>,
    windows: Query<Entity, With<BevyUiMenuPanel>>,
    tabs: Query<(Entity, &BevyUiMenuTab)>,
    rows: Query<(Entity, &MenuVisualState, &AmbitionMenuControlKind)>,
    mut nodes: Query<&mut Node>,
    mut fills: Query<&mut BackgroundColor>,
    mut edges: Query<&mut BorderColor>,
) {
    let mut edge = |entity: Entity, colour: Color| {
        let wanted = BorderColor::all(colour);
        match edges.get_mut(entity) {
            Ok(mut edge) if *edge != wanted => *edge = wanted,
            Ok(_) => {}
            Err(_) => {
                commands.entity(entity).try_insert(wanted);
            }
        }
    };
    let has_backdrop = !backdrops.is_empty();
    let theme = themes.host().colors;

    // With a backdrop behind it, the menu dims it less and the window lets it
    // through. With none, the scrim and the window are as the renderer made them.
    if has_backdrop {
        for root in &root_ids {
            if let Ok(mut scrim) = fills.get_mut(root) {
                if scrim.0 != look.scrim() {
                    scrim.0 = look.scrim();
                }
            }
        }
    }

    for window in &windows {
        if !in_the_launcher(window, 1, &parents, &roots) {
            continue;
        }
        if has_backdrop {
            if let Ok(mut fill) = fills.get_mut(window) {
                if fill.0 != look.window(&theme) {
                    fill.0 = look.window(&theme);
                }
            }
        }
        if let Ok(mut node) = nodes.get_mut(window) {
            let radius = BorderRadius::all(Val::Vh(look.window_radius_vh));
            let border = UiRect::all(Val::Vh(look.window_edge_vh));
            if node.width != Val::Vh(look.window_width_vh) || node.border_radius != radius || node.border != border {
                node.width = Val::Vh(look.window_width_vh);
                node.max_width = Val::Percent(look.window_most_percent);
                node.border_radius = radius;
                node.border = border;
            }
        }
        edge(window, look.window_edge(&theme));
    }

    // The two end tabs are in the top corners of the window: they take its
    // corners, inside its edge.
    let last_tab = tabs.iter().filter(|(tab, _)| in_the_launcher(*tab, 3, &parents, &roots)).map(|(_, tab)| tab.index).max();
    for (entity, tab) in &tabs {
        if !in_the_launcher(entity, 3, &parents, &roots) {
            continue;
        }
        let corner = Val::Vh(look.window_radius_vh - look.window_edge_vh);
        let mut radius = BorderRadius::ZERO;
        if tab.index == 0 {
            radius.top_left = corner;
        }
        if Some(tab.index) == last_tab {
            radius.top_right = corner;
        }
        if let Ok(mut node) = nodes.get_mut(entity) {
            if node.border_radius != radius {
                node.border_radius = radius;
            }
        }
    }

    let cursor_edge = look.cursor_edge(&theme).with_alpha(cursor_edge_alpha(&look, time.elapsed_secs()));
    for (entity, state, kind) in &rows {
        // A scrollbar is not a row.
        if matches!(kind.0, MenuControlKind::Scrollbar) || !in_the_launcher(entity, 3, &parents, &roots) {
            continue;
        }
        if let Ok(mut node) = nodes.get_mut(entity) {
            let radius = BorderRadius::all(Val::Vh(look.row_radius_vh));
            let border = UiRect::all(Val::Vh(look.row_edge_vh));
            if node.border_radius != radius || node.border != border {
                node.border_radius = radius;
                node.border = border;
            }
        }
        edge(entity, if state.focused && !state.disabled { cursor_edge } else { look.row_edge(&theme) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launcher_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), TitleScreenPlugin));
        app.init_asset::<Image>();
        app.insert_resource(TitleLook { exit_scene: Some("cove".into()), ..default() });
        app.insert_resource(ShellLauncherState { active: true, ..default() });
        app.init_resource::<ShellExperienceRegistry>();
        app.insert_resource(ResolvedVisualQuality::default());
        app
    }

    /// (folder, wanted) of each scene, sorted.
    fn scenes(app: &mut App) -> Vec<(&'static str, bool)> {
        let world = app.world_mut();
        let mut query = world.query::<&TitleScene>();
        let mut scenes: Vec<_> = query.iter(world).map(|scene| (scene.subdir, scene.wanted > 0.5)).collect();
        scenes.sort();
        scenes
    }

    fn backdrops(app: &mut App) -> usize {
        let world = app.world_mut();
        world.query_filtered::<(), With<TitleBackdrop>>().iter(world).count()
    }

    /// ⭐ B1: a new quality tier makes the scene again at its resolution,
    /// and with no parallax the backdrop goes.
    #[test]
    fn the_backdrop_follows_the_quality_while_the_launcher_is_up() {
        let mut app = launcher_app();
        app.world_mut().resource_mut::<ResolvedVisualQuality>().budget.parallax.resolution_scale =
            TextureResolutionScale::Full;
        app.update();
        let full = TextureResolutionScale::Full.parallax_subdir();
        assert_eq!(scenes(&mut app), vec![(full, true)], "the premise: one scene");

        let quarter = TextureResolutionScale::Quarter.parallax_subdir();
        app.world_mut().resource_mut::<ResolvedVisualQuality>().budget.parallax.resolution_scale =
            TextureResolutionScale::Quarter;
        app.update();
        let mut expected = vec![(full, false), (quarter, true)];
        expected.sort();
        assert_eq!(scenes(&mut app), expected, "the scene of the new tier comes in over the old");

        app.world_mut().resource_mut::<ResolvedVisualQuality>().budget.parallax.enabled = false;
        app.update();
        assert_eq!(backdrops(&mut app), 0, "no parallax: no backdrop");
    }

    /// ⭐ IN7: a provider with a route name the host has never seen gets the
    /// look it names. The scene was chosen from route-name prefixes, so a new
    /// provider got the hub until this host was edited. The control: with no
    /// look, the row gets the scene of the host.
    #[test]
    fn a_provider_names_the_look_of_its_row() {
        let entry = |look: Option<&str>| ShellLaunchEntry {
            route_id: "zz_new_route".into(),
            label: "New".into(),
            description: String::new(),
            available: true,
            unavailable_reason: None,
            look: look.map(str::to_owned),
        };
        let look = TitleLook { scene: Some("hub".into()), exit_scene: Some("cove".into()), ..default() };
        let scene = |entry: Option<&ShellLaunchEntry>, look| scene_of(entry, look).map(|theme| theme.key().to_owned());
        assert_eq!(scene(Some(&entry(Some("open_sky"))), &look).as_deref(), Some("open_sky"), "the look it names");
        assert_eq!(scene(Some(&entry(None)), &look).as_deref(), Some("hub"), "the control: no look");
        assert_eq!(scene(None, &look).as_deref(), Some("cove"), "the Exit row");
        assert_eq!(scene(Some(&entry(None)), &TitleLook::default()), None, "a host with no scene has the flat colour");
    }

    #[test]
    fn the_edge_of_the_cursor_breathes_and_never_goes_out() {
        let alphas: Vec<f32> = (0..=180).map(|hundredth| cursor_edge_alpha(&TitleLook::default(), hundredth as f32 * 0.01)).collect();
        let (low, high) = alphas.iter().fold((f32::MAX, f32::MIN), |(low, high), a| (low.min(*a), high.max(*a)));
        assert!(low >= TitleLook::default().cursor_edge_low - 1e-4, "the edge of the cursor went down to {low}");
        assert!(high > 0.99 && high <= 1.0, "the edge of the cursor went up to {high}");
    }

    #[test]
    fn a_layer_stays_over_the_whole_view_through_its_drift() {
        for (_, depth) in TitleLook::default().layers() {
            for tenth in 0..=800 {
                let Val::Vw(left) = layer_left(&TitleLook::default(), depth, tenth as f32 * 0.1) else {
                    panic!("a layer is placed in parts of the view's width");
                };
                assert!(left <= 0.0 && left + TitleLook::default().layer_vw >= 100.0, "a layer at depth {depth} leaves a gap at {left}");
            }
        }
    }
}
