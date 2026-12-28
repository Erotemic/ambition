use super::*;
use bevy::text::{RemSize, TextLayoutInfo};
use bevy::ui::ComputedUiRenderTargetInfo;

/// An item's picture in its cell.
#[derive(Component)]
pub(super) struct MenuIcon;

/// Give each item picture its own shape once it is loaded.
pub(super) fn fit_menu_icons(
    images: Option<Res<Assets<Image>>>,
    mut icons: Query<(Ref<ImageNode>, &mut Node), With<MenuIcon>>,
) {
    let Some(images) = images else { return };
    let loaded = images.is_changed();
    for (icon, mut node) in &mut icons {
        if !loaded && !icon.is_changed() {
            continue;
        }
        let size = icon.rect.map(|rect| rect.size()).or_else(|| images.get(&icon.image).map(|image| image.size_f32()));
        let Some(size) = size else { continue };
        let shape = Some(size.x / size.y.max(1.0));
        if node.aspect_ratio != shape {
            node.aspect_ratio = shape;
        }
    }
}

/// The authored maximum size, and the size that the text starts at. The
/// visible text can shrink to its layout box.
///
/// [`fit_menu_text`] runs after Bevy's text system, so a size that it sets
/// draws one frame later. `start` is thus the size that the fit settles at
/// when the text is not too wide.
#[derive(Component, Clone, Copy, PartialEq)]
pub(super) struct MenuTextFit {
    maximum: TextMaximum,
    fit_height: bool,
    pub(super) start: FontSize,
    row: Option<RowCaption>,
}

/// A caption of a row, which has its label at the left and its value at the right.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum RowCaption {
    /// Takes the width that the value leaves.
    Label,
    /// Takes the width that it needs, to [`VALUE_WIDTH`] of the row.
    Value,
}

/// The most of a row's width that its value takes.
pub(super) const VALUE_WIDTH: f32 = 0.65;
/// A row's text shrinks to this part of its size at the least. Text that is
/// still too wide is cut at its box: rows of one list keep near one size.
const LEAST_ROW_TEXT: f32 = 0.75;

#[derive(Clone, Copy, PartialEq)]
enum TextMaximum {
    Target(FontSize),
    PageHeight(f32),
}

/// Bevy's default line height, as a factor of the font size.
const LINE_HEIGHT: f32 = 1.2;
/// Layout rounds a box to pixels, so a start size leaves this much free.
const BOX_ROUNDING: f32 = 1.0;

impl MenuTextFit {
    /// A line of page text, `percent` of the page height.
    pub(super) fn line(percent: f32, surface: Vec2) -> Self {
        Self {
            maximum: TextMaximum::PageHeight(percent),
            fit_height: false,
            start: FontSize::Px(menu_page_size(surface).y * percent / 100.0),
            row: None,
        }
    }

    /// The text of a control or a tab, in a box `height` logical pixels high.
    pub(super) fn caption(text: &str, height: f32, surface: Vec2) -> Self {
        let maximum = FontSize::Vh(CONTROL_TEXT_VH);
        let lines = text.lines().count().max(1) as f32;
        let room = ((height - BOX_ROUNDING) / LINE_HEIGHT / lines).floor().max(1.0);
        Self {
            maximum: TextMaximum::Target(maximum),
            fit_height: true,
            start: if room < surface.y * CONTROL_TEXT_VH / 100.0 { FontSize::Px(room) } else { maximum },
            row: None,
        }
    }

    pub(super) fn in_row(self, row: RowCaption) -> Self {
        Self { row: Some(row), ..self }
    }

    pub(super) fn text_font(&self, font: Option<&bevy::text::FontSource>) -> TextFont {
        TextFont {
            font: font.cloned().unwrap_or_default(),
            font_size: self.start,
            ..default()
        }
    }
}

/// True when a size that was shrunk for `old` can be too small for `new`.
pub(super) fn text_got_shorter(old: &str, new: &str) -> bool {
    new.chars().count() < old.chars().count()
}

pub(super) fn apply_dynamic_text(
    mut texts: Query<
        (&crate::MenuDynamicTextContent, &MenuTextFit, &mut Text, &mut TextFont),
        Changed<crate::MenuDynamicTextContent>,
    >,
) {
    for (content, fit, mut text, mut font) in &mut texts {
        if text.0 != content.0 {
            if text_got_shorter(&text.0, &content.0) && font.font_size != fit.start {
                font.font_size = fit.start;
            }
            text.0.clone_from(&content.0);
        }
    }
}

/// Use Bevy's measured width. Keep the authored size when the text fits.
pub(super) fn fit_menu_text(
    rem: Res<RemSize>,
    boxes: Query<(Ref<ComputedNode>, Option<&ChildOf>)>,
    mut texts: Query<(
        &ChildOf,
        Ref<TextLayoutInfo>,
        Ref<ComputedUiRenderTargetInfo>,
        Mut<MenuTextFit>,
        &mut TextFont,
    )>,
) {
    for (parent, layout, target, mut fit, mut font) in &mut texts {
        let Ok((node, page_parent)) = boxes.get(parent.parent()) else {
            continue;
        };
        // The page of a line, or the row of a value.
        let is_value = fit.row == Some(RowCaption::Value);
        let page = (is_value || matches!(fit.maximum, TextMaximum::PageHeight(_)))
            .then(|| page_parent.and_then(|parent| boxes.get(parent.parent()).ok()))
            .flatten();
        if !node.is_changed()
            && !page.as_ref().is_some_and(|(page, _)| page.is_changed())
            && !layout.is_changed()
            && !target.is_changed()
            && !fit.is_changed()
            && !rem.is_changed()
        {
            continue;
        }
        // A value's box follows its text, so the row gives the room.
        let available = match &page {
            Some((row, _)) if is_value => row.content_box().size().x * row.inverse_scale_factor() * VALUE_WIDTH,
            _ => node.content_box().size().x * node.inverse_scale_factor(),
        };
        let maximum_font = match fit.maximum {
            TextMaximum::Target(size) => size,
            TextMaximum::PageHeight(percent) => {
                let Some((page, _)) = page else { continue; };
                FontSize::Px(page.content_box().size().y * page.inverse_scale_factor() * percent / 100.0)
            }
        };
        // The page can have another height than at the spawn. A shorter string
        // starts at the size that the page gives now.
        if matches!(fit.maximum, TextMaximum::PageHeight(_)) && fit.start != maximum_font {
            fit.bypass_change_detection().start = maximum_font;
        }
        let measured = layout.size.x;
        if available <= 0.0 { continue; }
        if measured <= 0.0 {
            if font.font_size != maximum_font { font.font_size = maximum_font; }
            continue;
        }
        let maximum = maximum_font.eval(target.logical_size(), rem.0);
        let current = font.font_size.eval(target.logical_size(), rem.0);
        let mut tallest = f32::INFINITY;
        if fit.fit_height && layout.size.y > 0.0 {
            let height = node.content_box().size().y * node.inverse_scale_factor();
            if height <= 0.0 {
                continue;
            }
            tallest = current * height / layout.size.y;
        }
        let least = if fit.row.is_some() { maximum.min(tallest) * LEAST_ROW_TEXT } else { 0.0 };
        let fitted = (current * available / measured).max(least).min(tallest);
        let wanted = if fitted >= maximum {
            maximum_font
        } else {
            FontSize::Px(fitted.floor().max(1.0))
        };
        // Layout rounds each box to pixels. Hold the size when the change is no
        // more than that rounding: a visible step for it is a flicker.
        let rounding = match fit.maximum {
            TextMaximum::PageHeight(percent) => percent / 100.0,
            TextMaximum::Target(_) => 0.0,
        };
        let change = wanted.eval(target.logical_size(), rem.0) - current;
        if !(-rounding..=1.0).contains(&change) {
            font.font_size = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MenuColor, MenuControlKind, MenuRect, MenuDynamicText, MenuDynamicTextContent, MenuPageModel, MenuTextAlign};
    use bevy::camera::{ComputedCameraValues, RenderTargetInfo};

    const SURFACE: Vec2 = Vec2::new(1280.0, 720.0);

    /// Bevy's real layout and text systems on a 1280x720 target, with no GPU.
    fn real_text_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::image::ImagePlugin::default(),
            bevy::input::InputPlugin,
            bevy::picking::PickingPlugin,
            bevy::picking::InteractionPlugin,
            bevy::picking::input::PointerInputPlugin,
            bevy::window::WindowPlugin::default(),
            bevy::text::TextPlugin,
            bevy::ui::UiPlugin::default(),
            BevyUiMenuRestylePlugin,
        ));
        app.init_asset::<bevy::image::TextureAtlasLayout>();
        app.world_mut().spawn((
            Camera2d,
            IsDefaultUiCamera,
            Camera {
                computed: ComputedCameraValues {
                    target_info: Some(RenderTargetInfo {
                        physical_size: UVec2::new(1280, 720),
                        scale_factor: 1.0,
                    }),
                    ..default()
                },
                ..default()
            },
        ));
        app
    }

    #[test]
    fn text_fits_its_menu_region_and_recovers_without_changing_another_menu() {
        let mut app = real_text_app();
        let menus = [0, 1].map(|_| {
            app.world_mut()
                .spawn(crate::MenuInteraction::<()>::default())
                .id()
        });
        let long = "SYSTEM - REBIND CONTROLS HEADING 1/32";
        let mut page = MenuPageModel::<(), ()>::new((), "System", MenuColor::BLACK);
        page.text(
            50.0,
            12.0,
            5.0,
            long,
            MenuTextAlign::Center,
            MenuColor::WHITE,
        );
        page.text(50.0, 50.0, 4.0, "First detail line", MenuTextAlign::Center, MenuColor::WHITE);
        page.text(50.0, 55.0, 4.0, "Second detail line", MenuTextAlign::Center, MenuColor::WHITE);
        page.control(
            crate::MenuRect::new(12.0, 25.0, 44.0, 8.0),
            crate::MenuControlKind::Item,
            "Contextual\nBlink",
            Some("equipped".into()),
            false,
            false,
            Some(()),
        );
        page.dynamic_text(1, 75.0, 70.0, 4.0, MenuTextAlign::Center, MenuColor::WHITE);
        let tabs = [BevyUiMenuTabSpec::new((), "A long menu tab")];
        let roots = menus.map(|menu| {
            let mut commands = app.world_mut().commands();
            let root = spawn_bevy_ui_menu(
                &mut commands,
                &BevyUiMenuView {
                    menu,
                    tabs: &tabs,
                    active_tab: 0,
                    page: &page,
                    surface: Vec2::new(640.0, 720.0),
                    focused: None,
                    focused_tab: None,
                    theme: Default::default(),
                },
            );
            commands.entity(root).insert(Node {
                position_type: PositionType::Absolute,
                width: Val::Px(640.0),
                height: Val::Px(720.0),
                ..default()
            });
            root
        });
        for _ in 0..12 {
            app.update();
        }
        let mut query = app
            .world_mut()
            .query::<(Entity, &crate::MenuSurface, &Text)>();
        let headings = menus.map(|menu| {
            query
                .iter(app.world())
                .find(|(_, owner, text)| owner.0 == menu && text.0 == long)
                .unwrap()
                .0
        });
        let fits = |app: &App, text: Entity| {
            let parent = app.world().get::<ChildOf>(text).unwrap().parent();
            let node = app.world().get::<ComputedNode>(parent).unwrap();
            let layout = app.world().get::<TextLayoutInfo>(text).unwrap();
            assert!(
                layout.size.x > 0.0,
                "the real text pipeline must measure the heading"
            );
            assert!(
                layout.size.x <= node.content_box().size().x * node.inverse_scale_factor() + 0.01,
                "the text must fit in its own layout box"
            );
        };
        for text in headings {
            fits(&app, text);
        }
        let mut captions = app.world_mut().query::<(Entity, &MenuTextFit, &Text)>();
        for (entity, fit, text) in captions.iter(app.world()) {
            if text.0.is_empty() {
                continue;
            }
            fits(&app, entity);
            if fit.fit_height {
                let parent = app.world().get::<ChildOf>(entity).unwrap().parent();
                let bounds = app.world().get::<ComputedNode>(parent).unwrap();
                let layout = app.world().get::<TextLayoutInfo>(entity).unwrap();
                assert!(
                    layout.size.y
                        <= bounds.content_box().size().y * bounds.inverse_scale_factor() + 0.01
                );
            }
        }

        let detail_lines = |app: &mut App, menu| {
            let mut query = app.world_mut().query::<(&crate::MenuSurface, &Text, &ComputedNode, &UiGlobalTransform)>();
            let mut bounds = |label: &str| {
                let (_, _, node, transform) = query.iter(app.world())
                    .find(|(owner, text, _, _)| owner.0 == menu && text.0 == label).unwrap();
                (transform.translation.y, node.size().y)
            };
            let first = bounds("First detail line");
            let second = bounds("Second detail line");
            assert!(second.0 - first.0 >= (first.1 + second.1) * 0.5,
                "page text must fit between its authored line positions");
        };
        for menu in menus { detail_lines(&mut app, menu); }
        let first_size = app.world().get::<TextFont>(headings[0]).unwrap().font_size;
        let other_tick = app
            .world()
            .entity(headings[1])
            .get_ref::<TextFont>()
            .unwrap()
            .last_changed();
        app.world_mut().get_mut::<Node>(roots[0]).unwrap().width = Val::Px(320.0);
        for _ in 0..8 {
            app.update();
        }
        fits(&app, headings[0]);
        for menu in menus { detail_lines(&mut app, menu); }
        assert_ne!(
            app.world().get::<TextFont>(headings[0]).unwrap().font_size,
            first_size
        );
        assert_eq!(
            app.world()
                .entity(headings[1])
                .get_ref::<TextFont>()
                .unwrap()
                .last_changed(),
            other_tick
        );
        let settled_tick = app
            .world()
            .entity(headings[0])
            .get_ref::<TextFont>()
            .unwrap()
            .last_changed();
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(
            app.world()
                .entity(headings[0])
                .get_ref::<TextFont>()
                .unwrap()
                .last_changed(),
            settled_tick
        );
        app.world_mut().get_mut::<Node>(roots[0]).unwrap().width = Val::Px(1280.0);
        for _ in 0..8 {
            app.update();
        }
        fits(&app, headings[0]);
        let line = app.world().get::<ChildOf>(headings[0]).unwrap().parent();
        let body = app.world().get::<ChildOf>(line).unwrap().parent();
        let page = app.world().get::<ComputedNode>(body).unwrap();
        let maximum = page.content_box().size().y * page.inverse_scale_factor() * 0.05;
        assert_eq!(app.world().get::<TextFont>(headings[0]).unwrap().font_size, FontSize::Px(maximum));

        let before_height_resize = app.world().get::<TextFont>(headings[0]).unwrap().font_size;
        app.world_mut().get_mut::<Node>(roots[0]).unwrap().height = Val::Px(360.0);
        for _ in 0..8 { app.update(); }
        for menu in menus { detail_lines(&mut app, menu); }
        assert_ne!(app.world().get::<TextFont>(headings[0]).unwrap().font_size, before_height_resize);
        assert_eq!(app.world().entity(headings[1]).get_ref::<TextFont>().unwrap().last_changed(), other_tick);

        let dynamic = app
            .world_mut()
            .query::<(Entity, &crate::MenuSurface, &MenuDynamicText)>()
            .iter(app.world())
            .find(|(_, owner, _)| owner.0 == menus[0])
            .unwrap()
            .0;
        app.world_mut()
            .get_mut::<MenuDynamicTextContent>(dynamic)
            .unwrap()
            .0 = long.into();
        for _ in 0..8 {
            app.update();
        }
        assert_eq!(app.world().get::<Text>(dynamic).unwrap().0, long);
        fits(&app, dynamic);
        let line = app.world().get::<ChildOf>(dynamic).unwrap().parent();
        let body = app.world().get::<ChildOf>(line).unwrap().parent();
        let line_center = app
            .world()
            .get::<UiGlobalTransform>(line)
            .unwrap()
            .translation;
        let body_center = app
            .world()
            .get::<UiGlobalTransform>(body)
            .unwrap()
            .translation;
        let body_width = app.world().get::<ComputedNode>(body).unwrap().size().x;
        assert!((line_center.x - body_center.x - body_width * 0.25).abs() < 1.0);
        let text_center = app
            .world()
            .get::<UiGlobalTransform>(dynamic)
            .unwrap()
            .translation;
        assert!((text_center.x - line_center.x).abs() < 1.0);
    }

    /// A page as the flat menus make it: a title, a row for each value, an
    /// item cell and a footer.
    fn cursor_page(values: &[(u8, &str)]) -> MenuPageModel<(), u8> {
        let mut page = MenuPageModel::new((), "Paused", MenuColor::BLACK);
        page.text(50.0, 14.0, 5.0, "Paused", MenuTextAlign::Center, MenuColor::WHITE);
        for (index, (action, value)) in values.iter().enumerate() {
            page.control(
                row(index),
                MenuControlKind::Action,
                format!("Row {action}"),
                Some((*value).into()),
                false,
                false,
                Some(*action),
            );
        }
        page.control(
            MenuRect::new(12.0, 50.0, 30.0, 12.0),
            MenuControlKind::Item,
            "Contextual\nBlink",
            Some("on".into()),
            false,
            false,
            Some(99),
        );
        page.text(50.0, 90.0, 2.6, "Up / Down select", MenuTextAlign::Center, MenuColor::WHITE);
        page
    }

    fn row(index: usize) -> MenuRect {
        MenuRect::new(12.0, 22.0 + 7.4 * index as f32, 76.0, 6.0)
    }

    /// Show the page with the cursor on a row, as each host does: change the
    /// live tree, or spawn one.
    fn show(app: &mut App, page: &MenuPageModel<(), u8>, cursor: usize) {
        use bevy::ecs::system::SystemState;
        let world = app.world_mut();
        let menu = world.query_filtered::<Entity, With<crate::MenuInteraction<u8>>>().iter(world).next();
        let menu = menu.unwrap_or_else(|| world.spawn(crate::MenuInteraction::<u8>::default()).id());
        let root = world.query_filtered::<Entity, With<BevyUiMenuRoot>>().iter(world).next();
        let mut state = SystemState::<(Commands, BevyUiMenuPageBodies<u8>)>::new(world);
        let (mut commands, mut bodies) = state.get_mut(world).unwrap();
        let tabs = [BevyUiMenuTabSpec::new((), "Paused")];
        let view = BevyUiMenuView {
            menu,
            tabs: &tabs,
            active_tab: 0,
            page,
            surface: SURFACE,
            focused: Some(crate::MenuFocusKey::of(MenuControlKind::Action, row(cursor))),
            focused_tab: None,
            theme: Default::default(),
        };
        if !root.is_some_and(|root| bodies.update(&mut commands, root, &view, None, None)) {
            assert!(root.is_none(), "the live tree did not take the view");
            spawn_bevy_ui_menu(&mut commands, &view);
        }
        state.apply(world);
    }

    /// Each text with its drawn size.
    fn drawn(app: &mut App) -> Vec<(String, Vec2)> {
        let mut texts: Vec<_> = app
            .world_mut()
            .query::<(&Text, &TextLayoutInfo)>()
            .iter(app.world())
            .map(|(text, layout)| (text.0.clone(), layout.size))
            .collect();
        texts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.x.total_cmp(&b.1.x)));
        assert!(texts.iter().all(|(_, size)| size.x > 0.0), "{texts:?}");
        texts
    }

    const LONG: &str = "A long value that does not fit in its part of the row that it is in, at any size that is easy to read";

    #[test]
    fn a_new_menu_opens_at_the_size_it_keeps() {
        let mut app = real_text_app();
        show(&mut app, &cursor_page(&[(0, "80%"), (1, "On")]), 0);
        app.update();
        let first = drawn(&mut app);
        for _ in 0..12 {
            app.update();
        }
        assert_eq!(first, drawn(&mut app));
    }

    #[test]
    fn a_cursor_move_changes_no_text_size() {
        let mut app = real_text_app();
        let page = cursor_page(&[(0, "80%"), (1, LONG)]);
        show(&mut app, &page, 0);
        for _ in 0..12 {
            app.update();
        }
        let still = drawn(&mut app);
        show(&mut app, &page, 1);
        app.update();
        assert_eq!(drawn(&mut app), still);
    }

    #[test]
    fn a_list_that_scrolls_keeps_its_rows_and_their_sizes() {
        let mut app = real_text_app();
        let rows = |app: &mut App| {
            let mut rows: Vec<_> = app
                .world_mut()
                .query::<(Entity, &AmbitionMenuControl<u8>, &MenuVisualState, &BackgroundColor, Has<BevyUiMenuFocused>)>()
                .iter(app.world())
                .filter(|(_, control, ..)| control.action != Some(99))
                .map(|(entity, control, state, background, marked)| {
                    assert_eq!(state.focused, marked);
                    (control.focus.row, entity, control.action, background.0)
                })
                .collect();
            rows.sort_by_key(|row| row.0);
            rows
        };
        show(&mut app, &cursor_page(&[(0, LONG), (1, "Shift"), (2, "Space")]), 2);
        for _ in 0..12 {
            app.update();
        }
        let before = rows(&mut app);
        show(&mut app, &cursor_page(&[(1, "Shift"), (2, "Space"), (3, "Tab")]), 1);
        app.update();
        let after = rows(&mut app);
        assert_eq!(
            before.iter().map(|row| row.1).collect::<Vec<_>>(),
            after.iter().map(|row| row.1).collect::<Vec<_>>(),
        );
        assert_eq!(after.iter().map(|row| row.2).collect::<Vec<_>>(), [Some(1), Some(2), Some(3)]);
        assert_eq!(after[1].3, before[2].3, "the cursor's colour moved with it in the same frame");
        assert_ne!(after[2].3, before[2].3);
        // The row whose old value was shrunk shows its new value at full size.
        let first = drawn(&mut app);
        for _ in 0..12 {
            app.update();
        }
        assert_eq!(first, drawn(&mut app));
    }

    /// A list mixes rows with step zones and rows without. After a scroll each
    /// zone is still over its own row.
    #[test]
    fn a_step_zone_stays_over_its_row_after_a_scroll() {
        let page = |rows: &[(u8, bool)]| {
            let mut page = MenuPageModel::new((), "Video", MenuColor::BLACK);
            for (index, (action, zones)) in rows.iter().enumerate() {
                let at = row(index);
                let kind = MenuControlKind::OptionToggle;
                page.control(at, kind, format!("Row {action}"), Some("On".into()), false, false, Some(*action));
                for (x, side) in [(at.x, 100), (at.x + at.w - 6.0, 200)] {
                    if *zones {
                        let zone = MenuRect::new(x, at.y, 6.0, at.h);
                        page.control(zone, MenuControlKind::OptionChoice, "<", None, false, false, Some(action + side));
                    }
                }
            }
            page
        };
        let mut app = real_text_app();
        show(&mut app, &page(&[(0, true), (1, false), (2, true)]), 0);
        app.update();
        show(&mut app, &page(&[(1, false), (2, true)]), 0);
        app.update();
        let mut bodies = app.world_mut().query_filtered::<&Children, With<BevyUiMenuBody>>();
        let drawn: Vec<u8> = bodies.single(app.world()).unwrap().iter()
            .filter_map(|child| app.world().get::<AmbitionMenuControl<u8>>(child)?.action)
            .collect();
        assert_eq!(drawn, [1, 2, 102, 202]);
    }

    /// The window grows while a menu is open. A shorter description is then
    /// drawn at the size that it keeps, from its first frame.
    #[test]
    fn a_shorter_text_after_a_resize_starts_at_the_size_it_keeps() {
        let mut app = real_text_app();
        let mut page = MenuPageModel::<(), u8>::new((), "Items", MenuColor::BLACK);
        page.dynamic_text(1, 50.0, 70.0, 4.0, MenuTextAlign::Center, MenuColor::WHITE);
        show(&mut app, &page, 0);
        let line = app.world_mut().query_filtered::<Entity, With<MenuDynamicText>>().single(app.world()).unwrap();
        let say = |app: &mut App, text: &str, frames: usize| {
            app.world_mut().get_mut::<MenuDynamicTextContent>(line).unwrap().0 = text.into();
            for _ in 0..frames {
                app.update();
            }
            app.world().get::<TextFont>(line).unwrap().font_size
        };
        let small = say(&mut app, "A bomb that waits", 12);
        let mut camera = app.world_mut().query::<&mut Camera>().single_mut(app.world_mut()).unwrap();
        camera.computed.target_info.as_mut().unwrap().physical_size = UVec2::new(1920, 1080);
        let large = say(&mut app, "A bomb that waits for you", 12);
        assert_ne!(small, large, "the premise: the text grows with the window");
        let first = say(&mut app, "A bomb", 1);
        assert_eq!((first, say(&mut app, "A bomb", 12)), (large, large));
    }

    /// A value too long for its row keeps 75% of the size of the other rows
    /// and is cut at its box. The label keeps its size and its place.
    #[test]
    fn a_long_value_stays_near_the_size_of_its_list() {
        let mut app = real_text_app();
        show(&mut app, &cursor_page(&[(0, "80%"), (1, &LONG.repeat(2))]), 0);
        for _ in 0..12 {
            app.update();
        }
        let mut texts = app.world_mut().query::<(&Text, &TextFont, &UiGlobalTransform, &ComputedNode, &ChildOf)>();
        let mut read = |text: &str| {
            let (_, font, at, node, parent) = texts.iter(app.world()).find(|(it, ..)| it.0 == text).unwrap();
            let size = font.font_size.eval(SURFACE, 16.0);
            (size, at.translation.x - node.size().x * 0.5, app.world().get::<ComputedNode>(parent.parent()).unwrap().size().x)
        };
        let (short, long) = (read("80%"), read(&LONG.repeat(2)));
        assert!((short.0 - 20.0).abs() < 0.01 && long.0 == 15.0, "{short:?} {long:?}");
        let row_width = menu_page_size(SURFACE).x * 0.76;
        assert!(long.2 <= row_width * VALUE_WIDTH + 1.0, "{long:?}");
        let labels = (read("Row 0"), read("Row 1"));
        assert_eq!((labels.0.0, labels.0.1), (labels.1.0, labels.1.1));
        assert!(labels.0.1 < short.1, "the label is at the left of its value");
    }
}
