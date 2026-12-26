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
        let Some(size) = images.get(&icon.image).map(|image| image.size_f32()) else { continue };
        let shape = Some(size.x / size.y.max(1.0));
        if node.aspect_ratio != shape {
            node.aspect_ratio = shape;
        }
    }
}

/// The authored maximum size. The visible text can shrink to its layout box.
#[derive(Component, Clone, Copy)]
pub(super) struct MenuTextFit {
    maximum: TextMaximum,
    fit_height: bool,
}

#[derive(Clone, Copy)]
enum TextMaximum {
    Target(FontSize),
    PageHeight(f32),
}

impl MenuTextFit {
    pub(super) fn line(percent: f32) -> Self {
        Self {
            maximum: TextMaximum::PageHeight(percent),
            fit_height: false,
        }
    }
    pub(super) fn box_size(maximum: FontSize) -> Self {
        Self {
            maximum: TextMaximum::Target(maximum),
            fit_height: true,
        }
    }
}

pub(super) fn apply_dynamic_text(
    mut texts: Query<
        (&crate::MenuDynamicTextContent, &mut Text),
        Changed<crate::MenuDynamicTextContent>,
    >,
) {
    for (content, mut text) in &mut texts {
        if text.0 != content.0 {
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
        Ref<MenuTextFit>,
        &mut TextFont,
    )>,
) {
    for (parent, layout, target, fit, mut font) in &mut texts {
        let Ok((node, page_parent)) = boxes.get(parent.parent()) else {
            continue;
        };
        let page = match fit.maximum {
            TextMaximum::PageHeight(_) => page_parent.and_then(|parent| boxes.get(parent.parent()).ok()),
            TextMaximum::Target(_) => None,
        };
        if !node.is_changed()
            && !page.as_ref().is_some_and(|(page, _)| page.is_changed())
            && !layout.is_changed()
            && !target.is_changed()
            && !fit.is_changed()
            && !rem.is_changed()
        {
            continue;
        }
        let maximum_font = match fit.maximum {
            TextMaximum::Target(size) => size,
            TextMaximum::PageHeight(percent) => {
                let Some((page, _)) = page else { continue; };
                FontSize::Px(page.content_box().size().y * page.inverse_scale_factor() * percent / 100.0)
            }
        };
        let available = node.content_box().size().x * node.inverse_scale_factor();
        let measured = layout.size.x;
        if available <= 0.0 { continue; }
        if measured <= 0.0 {
            if font.font_size != maximum_font { font.font_size = maximum_font; }
            continue;
        }
        let maximum = maximum_font.eval(target.logical_size(), rem.0);
        let current = font.font_size.eval(target.logical_size(), rem.0);
        let mut ratio = available / measured;
        if fit.fit_height && layout.size.y > 0.0 {
            let height = node.content_box().size().y * node.inverse_scale_factor();
            if height <= 0.0 {
                continue;
            }
            ratio = ratio.min(height / layout.size.y);
        }
        let fitted = current * ratio;
        let wanted = if fitted >= maximum {
            maximum_font
        } else {
            FontSize::Px(fitted.floor().max(1.0))
        };
        if font.font_size != wanted {
            font.font_size = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MenuColor, MenuDynamicText, MenuDynamicTextContent, MenuPageModel, MenuTextAlign};
    use bevy::camera::{ComputedCameraValues, RenderTargetInfo};

    #[test]
    fn text_fits_its_menu_region_and_recovers_without_changing_another_menu() {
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
                    focused: None,
                    focused_tab: None,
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
}
