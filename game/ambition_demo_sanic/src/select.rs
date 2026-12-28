//! Runner selection before the speedway session starts.

use ambition_platformer2d::{
    game_shell::{
        shell_action_edges, FrontendOwnedEntity, FrontendPresentationKind, ShellCommand,
        ShellRouteCatalog, ShellRouteSpec, ShellRouter,
    },
    input::{
        participant::{context_priority, ContextClaim, ParticipantContexts},
        ActiveUiCues, InputParticipant, InputSet, MenuControlFrame, SeatInputContexts, UiCue,
        SELECT_CONTEXT,
    },
};
use bevy::prelude::*;

use crate::{
    AVECICICIC_CHARACTER_ID, SANIC_CHARACTER_ID, SANIC_GAMEPLAY_ROUTE, SANIC_SELECT_ROUTE,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Runner {
    #[default]
    Avecicicic,
    Sanic,
}

impl Runner {
    pub(crate) fn character_id(self) -> &'static str {
        match self {
            Self::Avecicicic => AVECICICIC_CHARACTER_ID,
            Self::Sanic => SANIC_CHARACTER_ID,
        }
    }
}

#[derive(Resource, Default)]
pub(crate) struct SelectedRunner(pub(crate) Runner);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Action {
    RunAs(Runner),
    Back,
}

const ACTIONS: [Action; 3] = [
    Action::RunAs(Runner::Avecicicic),
    Action::RunAs(Runner::Sanic),
    Action::Back,
];

#[derive(Resource, Default, PartialEq)]
struct Cursor(usize);

pub(crate) fn install(app: &mut App) {
    app.world_mut()
        .get_resource_or_insert_with(ShellRouteCatalog::default)
        .register(ShellRouteSpec::new(SANIC_SELECT_ROUTE, "sanic.select"));
    app.init_resource::<SelectedRunner>()
        .init_resource::<Cursor>()
        .init_resource::<ActiveUiCues>();
    let in_use = |world: &World| world.get_resource::<ShellRouter>().is_some_and(on_select);
    bevy_system_sleep::sleep_until(app, &[], in_use, |app| {
        app.add_systems(Update, claim_input.in_set(InputSet::ResolveContext))
            .add_systems(Update, publish_cue.in_set(InputSet::PublishCues));

        #[cfg(not(feature = "render"))]
        app.add_systems(Update, choose.in_set(InputSet::Consume));

        #[cfg(feature = "render")]
        {
            use ambition_platformer2d::menu::render::bevy_ui::{
                install_bevy_ui_menu_actions, BevyUiMenuInteractionSet,
            };
            app.world_mut()
                .spawn(ambition_platformer2d::menu::MenuInteraction::<Action>::default())
                .insert(SelectMenu);
            install_bevy_ui_menu_actions::<Action>(app);
            app.add_systems(
                Update,
                (choose.after(BevyUiMenuInteractionSet), draw)
                    .chain()
                    .in_set(InputSet::Consume),
            );
        }
    });
}

fn on_select(router: &ShellRouter) -> bool {
    router
        .active
        .as_ref()
        .is_some_and(|active| active.route_id.as_str() == SANIC_SELECT_ROUTE)
}

fn claim_input(
    router: Res<ShellRouter>,
    mut was_open: Local<bool>,
    mut participants: Query<&mut ParticipantContexts, With<InputParticipant>>,
) {
    let open = on_select(&router);
    if open || *was_open {
        for mut contexts in &mut participants {
            if contexts.is_declared(SELECT_CONTEXT) != open {
                contexts.sync(
                    ContextClaim::capturing(SELECT_CONTEXT, context_priority::SELECT),
                    open,
                );
            }
        }
    }
    *was_open = open;
}

fn publish_cue(
    router: Res<ShellRouter>,
    mut was_open: Local<bool>,
    mut cues: ResMut<ActiveUiCues>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let open = on_select(&router);
    if open || *was_open {
        let text = crate::text::sanic_text(&packs);
        ActiveUiCues::sync_marked(
            &mut cues,
            UiCue {
                context: SELECT_CONTEXT,
                priority: context_priority::SELECT,
                submit_label: crate::text::line(&text, "select.choose"),
            },
            open,
        );
    }
    *was_open = open;
}

fn choose(
    router: Res<ShellRouter>,
    menu: Option<Res<MenuControlFrame>>,
    contexts: Option<Res<SeatInputContexts>>,
    #[cfg(feature = "render")] mut taps: MessageReader<
        ambition_platformer2d::menu::MenuActionActivated<Action>,
    >,
    mut cursor: ResMut<Cursor>,
    mut selected: ResMut<SelectedRunner>,
    mut shell: MessageWriter<ShellCommand>,
) {
    #[cfg(feature = "render")]
    let tap = taps.read().last().map(|tap| tap.action);
    #[cfg(not(feature = "render"))]
    let tap = None;
    if !on_select(&router) {
        cursor.set_if_neq(Cursor(0));
        return;
    }
    if router.pending.is_some()
        || !contexts
            .as_deref()
            .is_none_or(|contexts| contexts.primary().allows(SELECT_CONTEXT))
    {
        return;
    }
    let edges = shell_action_edges(menu.as_deref());
    if edges.previous || edges.decrease {
        cursor.0 = (cursor.0 + ACTIONS.len() - 1) % ACTIONS.len();
    } else if edges.next || edges.increase {
        cursor.0 = (cursor.0 + 1) % ACTIONS.len();
    }
    let chosen = if edges.back {
        Some(Action::Back)
    } else {
        tap.or_else(|| edges.confirm.then(|| ACTIONS[cursor.0]))
    };
    match chosen {
        Some(Action::RunAs(runner)) => {
            selected.0 = runner;
            shell.write(ShellCommand::GoTo(SANIC_GAMEPLAY_ROUTE.into()));
        }
        Some(Action::Back) => {
            shell.write(ShellCommand::QuitToHome);
        }
        None => {}
    }
}

#[cfg(feature = "render")]
#[derive(Component)]
struct SelectMenu;

#[cfg(feature = "render")]
#[derive(Component)]
struct SelectRoot;

#[cfg(feature = "render")]
fn draw(
    mut commands: Commands,
    router: Res<ShellRouter>,
    cursor: Res<Cursor>,
    roots: Query<Entity, With<SelectRoot>>,
    menu: Single<Entity, With<SelectMenu>>,
    catalog: Option<Res<ambition_platformer2d::character::CharacterCatalog>>,
    assets: Option<Res<AssetServer>>,
    content: Option<Res<ambition_platformer2d::sprite_sheet::SpriteContent>>,
    font: Option<Res<ambition_platformer2d::menu::render::bevy_ui::MenuFont>>,
    window: ambition_platformer2d::menu::render::bevy_ui::MenuWindow,
    mut bodies: ambition_platformer2d::menu::render::bevy_ui::BevyUiMenuPageBodies<Action>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    use ambition_platformer2d::menu::{
        render::bevy_ui::{spawn_bevy_ui_menu_with_font, BevyUiMenuView},
        MenuColor, MenuControlKind, MenuFocusKey, MenuPageModel, MenuRect, MenuTextAlign,
    };

    let font_arrived = font.as_ref().is_some_and(|font| font.is_changed());
    if on_select(&router) && !roots.is_empty() && !cursor.is_changed() && !font_arrived {
        return;
    }
    let Some(active) = router.active.as_ref().filter(|_| on_select(&router)) else {
        for root in &roots {
            commands.entity(root).despawn();
        }
        return;
    };

    let text = crate::text::sanic_text(&packs);
    let title = crate::text::line(&text, "select.title");
    let mut page = MenuPageModel::new((), title.clone(), MenuColor::rgba(0.03, 0.07, 0.16, 1.0));
    page.text(
        50.0,
        15.0,
        8.0,
        title,
        MenuTextAlign::Center,
        MenuColor::WHITE,
    );
    let row = |index: usize| MenuRect::new(23.0, 31.0 + 18.0 * index as f32, 54.0, 14.0);
    for (index, action) in ACTIONS.into_iter().enumerate() {
        let (label, picture) = match action {
            Action::RunAs(runner) => {
                let id = runner.character_id();
                // The face, not the whole sheet: a sheet can have many frames.
                let picture = catalog
                    .as_ref()
                    .and_then(|catalog| catalog.portrait_ref(id))
                    .and_then(|portrait| {
                        let sheets = ambition_platformer2d::sprite_sheet::baked_sheet_rons::current(content.as_deref()?);
                        let face = sheets.portraits().resolve_face(&portrait.manifest, Some(&portrait.still_clip));
                        Some((
                            sheets.image_path(&portrait.image)?.to_owned(),
                            face.map(|face| (face.x, face.y, face.w, face.h)),
                        ))
                    });
                let label = catalog
                    .as_ref()
                    .and_then(|catalog| catalog.display_name(id))
                    .unwrap_or(id);
                (label.to_owned(), picture)
            }
            Action::Back => (crate::text::line(&text, "select.back"), None),
        };
        let (image, crop) = picture.unzip();
        page.picture_row(row(index), label, image, crop.flatten(), Some(action));
    }
    let view = BevyUiMenuView {
        menu: *menu,
        tabs: &[],
        active_tab: 0,
        page: &page,
        surface: window.surface(),
        focused: Some(MenuFocusKey::of(MenuControlKind::Action, row(cursor.0))),
        focused_tab: None,
        theme: window.host_theme(),
    };
    let font = font.as_deref().and_then(|font| font.0.as_ref());
    if roots.iter().any(|root| bodies.update(&mut commands, root, &view, assets.as_deref(), font)) {
        return;
    }
    for root in &roots {
        commands.entity(root).despawn();
    }
    let root = spawn_bevy_ui_menu_with_font(&mut commands, &view, assets.as_deref(), font);
    commands.entity(root).insert((
        SelectRoot,
        FrontendOwnedEntity::shell(active.activation_id, FrontendPresentationKind::LauncherRoot),
    ));
}
