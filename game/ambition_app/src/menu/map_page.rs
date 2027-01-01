//! The map page shared by the Cube and Grid menus.

use ambition_platformer2d::{
    lives::life::LifeLedger,
    engine_core::BodyKinematics,
    platformer::{sim_id::SimId, lifecycle::AuthoredOccurrences},
    actors::body::journey::{whereabouts_of, Whereabouts},
    menu::map::view::{MapPin, MapPinKind},
};
use ambition_platformer2d::menu::map::browser::{
    MapAccess, MapAction, MapAtlas, MapBrowser, MapBrowserView, MapEntryLook, MapHierarchy, MapTime,
};
use ambition_platformer2d::menu::map::MapMenuState;
use ambition_platformer2d::menu::MenuPageModel;
use ambition_platformer2d::world::{
    area_cards::AreaCards,
    scoped_rules::{ActiveRoom, DeclaredRules},
};
use std::sync::Arc;

use bevy::ecs::system::SystemParam;
use ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog;
use bevy::prelude::*;

use super::model::{MenuPage, MenuPageAction};

mod chart;
mod presentation;
pub(crate) use chart::{draw_wanted_charts, MapCharts};
pub use presentation::build_map_page;
pub(crate) use presentation::{time_line, MAP_FRAME};

/// The frame's width over its height on screen: the page is 3:2 (the cube's
/// face, `MenuCubeGeometry::oot_like`), so a percent of width is 1.5 percent
/// of height.
pub(crate) const MAP_FRAME_ASPECT: f32 = MAP_FRAME.w * 1.5 / MAP_FRAME.h;

#[cfg(any(feature = "bevy_ui_menu", feature = "kaleidoscope_menu"))]
pub(crate) fn frame_aspect(
    backend: ambition_platformer2d::menu::backend::InventoryUiBackend,
    region: Option<&super::regions::MenuRegion>,
) -> f32 {
    use ambition_platformer2d::menu::{
        backend::InventoryUiBackend, render::bevy_ui::menu_page_size,
    };

    if backend == InventoryUiBackend::Grid {
        if let Some(rect) = region.and_then(|region| region.0) {
            let size = menu_page_size(rect.size());
            return size.x * MAP_FRAME.w / (size.y * MAP_FRAME.h);
        }
    }
    MAP_FRAME_ASPECT
}

/// Build a menu page from the active map level.
pub type MapPageBuilder =
    Arc<dyn Fn(Option<&MapBrowserView>) -> MenuPageModel<MenuPage, MenuPageAction> + Send + Sync>;

/// Replace the shared map page presentation for a game.
#[derive(Resource, Clone)]
pub struct MapPagePresentation(pub MapPageBuilder);

impl MapPagePresentation {
    pub fn new(
        build: impl Fn(Option<&MapBrowserView>) -> MenuPageModel<MenuPage, MenuPageAction>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        Self(Arc::new(build))
    }
}

/// What the Map page is built from: the map's rooms and visits, the room the
/// player is in, and the game's presentation.
#[derive(SystemParam)]
pub(crate) struct MapPageSource<'w, 's> {
    map: Option<Res<'w, MapMenuState>>,
    pending: Option<Res<'w, ambition_platformer2d::session::lifecycle_commit::PendingLifecycleCommit>>,
    ledger: Option<Res<'w, LifeLedger>>,
    occurrences: Option<Res<'w, AuthoredOccurrences>>,
    bodies: Query<'w, 's, (Entity, &'static SimId, &'static BodyKinematics)>,
    hierarchy: Option<Res<'w, MapHierarchy>>,
    rollback: Option<Res<'w, ambition_platformer2d::rollback::RollbackSessionOwnership>>,
    network: Option<Res<'w, ambition_platformer2d::platformer::lifecycle::NetworkMenuPause>>,
    presentation: Option<Res<'w, MapPagePresentation>>,
    areas: Option<Res<'w, DeclaredRules<AreaCards>>>,
    charts: Option<Res<'w, MapCharts>>,
    catalog: Option<Res<'w, Platformer2dAssetCatalog>>,
    // Optional: a menu in an app with no rooms (a menu test, a shell with no
    // session) still draws its other pages; the Map page then shows no map.
    room: Option<ambition_platformer2d::world::rooms::LiveRoomSpecs<'w, 's>>,
    day: super::day_time::DayTime<'w>,
}

impl MapPageSource<'_, '_> {
    /// Get the live room of the supplied body.
    #[cfg(feature = "bevy_ui_menu")]
    pub(crate) fn room(
        &self,
        body: Option<Entity>,
    ) -> Option<ambition_platformer2d::platformer::lifecycle::LiveRoomInstance> {
        self.room.as_ref()?.live().of(body?)
    }

    fn current(&self, body: Option<Entity>) -> Option<&str> {
        Some(self.room.as_ref()?.spec_of(body?)?.id.as_str())
    }

    fn travel_block(&self, body: Option<Entity>) -> Option<&'static str> {
        if !cfg!(feature = "dev_tools") {
            Some("menu.map.travel_build")
        } else if self.pending.as_ref().is_some_and(|pending| pending.peek().is_some()) {
            Some("menu.map.travel_pending")
        } else if self.current(body).is_none() || self.network.is_some()
            || self.rollback.as_ref().is_some_and(|owner| owner.has_remote_peers())
        {
            Some("menu.map.travel_unavailable")
        } else {
            None
        }
    }

    fn access<'a>(&'a self, map: &'a MapMenuState, body: Option<Entity>) -> MapAccess<'a> {
        let current_room = self.current(body);
        let developer = cfg!(feature = "dev_tools");
        MapAccess {
            current_room,
            visited: &map.visited,
            reveal_all: developer && map.reveal_all,
            can_travel: self.travel_block(body).is_none(),
        }
    }

    pub(crate) fn view(
        &self,
        body: Option<Entity>,
        browser: Option<&MapBrowser>,
        aspect: f32,
    ) -> Option<MapBrowserView> {
        let map = self.map.as_ref()?;
        if map.rooms.is_empty() {
            return None;
        }
        let mut rooms = std::borrow::Cow::Borrowed(map.rooms.as_slice());
        if let (Some(ledger), Some(specs), Some((_, guest, _))) =
            (&self.ledger, &self.room, body.and_then(|body| self.bodies.get(body).ok()))
        {
            for id in ledger.companions_of(guest) {
                let location = self.bodies.iter().find(|(_, who, _)| **who == id)
                    .and_then(|(body, _, kin)| Some((specs.spec_of(body)?.id.clone(), kin.pos)))
                    .or_else(|| match whereabouts_of(self.occurrences.as_deref()?, specs.rooms(), &id) {
                        Whereabouts::At { room, at } => Some((room, at)),
                        _ => None,
                    });
                if let Some((room, at)) = location {
                    if let Some(node) = rooms.to_mut().iter_mut().find(|node| node.id == room) {
                        node.pins.push(MapPin { at: Vec2::new(at.x, at.y), kind: MapPinKind::Companion });
                    }
                }
            }
        }
        let atlas = MapAtlas::new(rooms.iter(), self.hierarchy.as_deref()).with_recent(&map.recent);
        let mut view = browser
            .unwrap_or(&MapBrowser::default())
            .view(&atlas, self.access(map, body), aspect);
        view.travel_block = self.travel_block(body);
        view.time = self.time();
        let mode = body.and_then(|body| self.room.as_ref()?.spec_of(body)).and_then(|spec| spec.metadata.mode.as_deref());
        let areas = self.areas.as_ref().and_then(|areas| areas.governing(ActiveRoom::live(mode)));
        view.dress(|room| {
            let area = areas.and_then(|areas| areas.of(room));
            let tint = area.map_or(chart::NO_AREA, |area| {
                area.tint.unwrap_or_else(|| chart::colour_of_name(&area.name))
            });
            Some(MapEntryLook {
                chart: self.charts.as_ref()?.of(room, tint),
                area: area.map(|area| area.name.clone()),
            })
        });
        if let (Some(charts), Some(catalog)) = (&self.charts, &self.catalog) {
            view.resolve_pictures(|path| charts.picture(path, catalog));
        }
        Some(view)
    }

    /// The game's day and time. None in a game with no days, and before its
    /// first day begins.
    pub(crate) fn time(&self) -> Option<MapTime> {
        self.day.now().map(|(time, _)| time)
    }

    #[cfg(all(
        feature = "input",
        any(feature = "bevy_ui_menu", feature = "kaleidoscope_menu")
    ))]
    pub(crate) fn apply(
        &self,
        browser: &mut MapBrowser,
        body: Option<Entity>,
        action: MapAction,
        aspect: f32,
    ) -> ambition_platformer2d::menu::map::browser::MapOutcome<'_> {
        use ambition_platformer2d::menu::map::browser::MapOutcome;
        let Some(map) = self.map.as_ref().filter(|map| !map.rooms.is_empty()) else {
            return if action == MapAction::Up {
                MapOutcome::Close
            } else {
                MapOutcome::Stay
            };
        };
        let atlas = MapAtlas::new(&map.rooms, self.hierarchy.as_deref()).with_recent(&map.recent);
        browser.apply(&atlas, self.access(map, body), aspect, action)
    }

    #[cfg(all(
        feature = "input",
        any(feature = "bevy_ui_menu", feature = "kaleidoscope_menu")
    ))]
    pub(crate) fn adjust_viewport(
        &self,
        browser: &mut MapBrowser,
        body: Option<Entity>,
        pan: Vec2,
        zoom: f32,
        aspect: f32,
    ) {
        if let Some(map) = self.map.as_ref() {
            browser.adjust_viewport(
                &MapAtlas::new(&map.rooms, self.hierarchy.as_deref()),
                self.access(map, body),
                aspect,
                pan,
                zoom,
            );
        }
    }

    #[cfg(all(
        feature = "input",
        any(feature = "bevy_ui_menu", feature = "kaleidoscope_menu")
    ))]
    pub(crate) fn pinch_viewport(
        &self,
        browser: &mut MapBrowser,
        body: Option<Entity>,
        aspect: f32,
        from: Vec2,
        to: Vec2,
        scale: f32,
    ) {
        if let Some(map) = self.map.as_ref() {
            browser.pinch_viewport(
                &MapAtlas::new(&map.rooms, self.hierarchy.as_deref()),
                self.access(map, body),
                aspect,
                from,
                to,
                scale,
            );
        }
    }

    /// The Map page for `view`, as the game draws it.
    pub(crate) fn page(
        &self,
        view: Option<&MapBrowserView>,
    ) -> MenuPageModel<MenuPage, MenuPageAction> {
        match &self.presentation {
            Some(presentation) => (presentation.0)(view),
            None => build_map_page(view),
        }
    }

    /// Whether the map's rooms or visits, or the game's presentation, changed
    /// this frame.
    #[cfg(feature = "bevy_ui_menu")]
    pub(crate) fn changed(&self) -> bool {
        self.map.as_ref().is_some_and(|map| map.is_changed())
            || self.presentation_changed()
            || self
                .hierarchy
                .as_ref()
                .is_some_and(|hierarchy| hierarchy.is_changed())
            || self
                .network
                .as_ref()
                .is_some_and(|network| network.is_changed())
            || self.areas.as_ref().is_some_and(|areas| areas.is_changed())
            || self.charts.as_ref().is_some_and(|charts| charts.is_changed())
            || self
                .rollback
                .as_ref()
                .is_some_and(|rollback| rollback.is_changed())
            || self
                .room
                .as_ref()
                .is_some_and(|rooms| rooms.set_is_changed())
    }

    /// Whether the game's presentation was inserted or replaced this frame:
    /// the one change a by-value [`MapBrowserView`] key cannot see.
    pub(crate) fn presentation_changed(&self) -> bool {
        self.presentation.as_ref().is_some_and(|p| p.is_changed())
    }
}

#[cfg(any(
    feature = "kaleidoscope_menu",
    all(feature = "input", feature = "bevy_ui_menu")
))]
pub(crate) fn navigate(
    menu: Entity,
    input: &ambition_platformer2d::input::MenuControlFrame,
    actions: &mut MessageWriter<ambition_platformer2d::menu::MenuActionActivated<MenuPageAction>>,
) {
    let dx = i8::from(input.right) - i8::from(input.left);
    let dy = i8::from(input.down) - i8::from(input.up);
    let action = if input.back {
        MapAction::Up
    } else if input.map_search {
        MapAction::Search
    } else if input.map_star {
        MapAction::Star
    } else if input.map_places {
        MapAction::Places
    } else if input.map_places_held {
        MapAction::HoldPlaces((input.elapsed * 1000.).round() as u16)
    } else if input.map_home {
        MapAction::Home
    } else if input.map_zoom_in || input.map_zoom_out {
        MapAction::StepZoom(if input.map_zoom_in { 1 } else { -1 })
    } else if input.analog != Vec2::ZERO && !input.direction_pressed && !input.select {
        let delta = input.analog * input.elapsed.clamp(0., 0.1) * 32767. * 0.85;
        MapAction::Roam { x: delta.x.round() as i16, y: delta.y.round() as i16, dx, dy }
    } else if dx != 0 || dy != 0 {
        MapAction::Move(dx, dy)
    } else if input.select {
        MapAction::Confirm
    } else if input.list_direction != 0 {
        MapAction::RepeatList(input.list_direction)
    } else {
        return;
    };
    actions.write(ambition_platformer2d::menu::MenuActionActivated {
        menu,
        action: MenuPageAction::Map(action),
    });
}

#[cfg(all(
    feature = "input",
    any(feature = "bevy_ui_menu", feature = "kaleidoscope_menu")
))]
#[derive(SystemParam)]
pub(crate) struct MapTravel<'w, 's> {
    bodies: ambition_platformer2d::platformer::lifecycle::LiveBodies<'w, 's>,
    in_play: Query<
        'w,
        's,
        (),
        (
            With<ambition_platformer2d::engine_core::BodyKinematics>,
            Without<ambition_platformer2d::combat::death_rules::OutOfPlay>,
            Without<ambition_platformer2d::session::rooms::passage::ZonePassage>,
        ),
    >,
    pending:
        Option<Res<'w, ambition_platformer2d::session::lifecycle_commit::PendingLifecycleCommit>>,
    requests: Option<
        ambition_platformer2d::platformer::host_intents::HostIntentWriter<
            'w,
            's,
            ambition_platformer2d::session::rooms::RoomTravelRequested,
        >,
    >,
}

#[cfg(all(
    feature = "input",
    any(feature = "bevy_ui_menu", feature = "kaleidoscope_menu")
))]
impl MapTravel<'_, '_> {
    pub(crate) fn request(
        &mut self,
        source: &MapPageSource,
        body: Option<super::effects::MenuBodyFacts>,
        target: &str,
    ) -> bool {
        use ambition_platformer2d::session::rooms::RoomTravelRequested;

        let Some(body) = body.filter(|body| self.in_play.contains(body.entity)) else {
            return false;
        };
        let Some(rooms) = source
            .room
            .as_ref()
            .filter(|rooms| rooms.spec_of(body.entity).is_some())
        else {
            return false;
        };
        let Some(subject) = self
            .bodies
            .id_of(body.entity)
            .filter(|id| id.room.is_some())
        else {
            return false;
        };
        if rooms.rooms().travel_address(target).is_none()
            || self
                .pending
                .as_ref()
                .is_some_and(|pending| pending.peek().is_some())
        {
            return false;
        }
        let Some(requests) = self.requests.as_mut() else {
            return false;
        };
        requests.write(RoomTravelRequested {
            ticket: None,
            body: subject,
            destination: target.to_owned(),
            arrive_through: None,
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::*;

    use super::{presentation::short_title, MapPagePresentation, MapPageSource};
    use crate::menu::model::MenuPage;
    use ambition_platformer2d::menu::{MenuColor, MenuPageModel};

    /// The page the Map tab shows: the host's placeholder, until the game
    /// inserts its own presentation.
    fn page_title(app: &mut App) -> String {
        app.world_mut()
            .run_system_once(|source: MapPageSource| source.page(None).title)
            .expect("the system runs")
    }

    #[test]
    fn a_game_draws_its_own_map_page_and_the_host_draws_a_plain_one() {
        let mut app = App::new();
        let placeholder = page_title(&mut app);
        app.insert_resource(MapPagePresentation::new(|_| {
            MenuPageModel::new(
                MenuPage::Map,
                "THE GAME'S MAP",
                MenuColor::rgba(0.0, 0.0, 0.0, 1.0),
            )
        }));
        assert_eq!(page_title(&mut app), "THE GAME'S MAP");
        assert_ne!(placeholder, "THE GAME'S MAP");
    }

    #[test]
    fn the_map_page_shows_the_day_and_time_in_a_game_that_has_days() {
        use ambition_platformer2d::menu::map::browser::MapTime;
        use ambition_platformer2d::time::{DayClock, DayCycle};
        let time = |app: &mut App| {
            app.world_mut().run_system_once(|source: MapPageSource| source.time()).expect("the system runs")
        };
        let mut app = App::new();
        assert_eq!(time(&mut app), None, "a game with no days has no time to show");
        app.insert_resource(DayCycle {
            day_length_s: 1440.0, morning_at: 5.0, day_at: 10.0, evening_at: 17.0, night_at: 21.0, start_hour: 8.0,
        });
        app.insert_resource(DayClock::default());
        assert_eq!(time(&mut app), None, "the first day has not begun");
        app.insert_resource(DayClock { day: 3, seconds: 867.0 });
        let shown = time(&mut app).expect("the day has a time");
        assert_eq!(shown, MapTime { day: 3, hour: 14, minute: 20 });
        assert_eq!(super::presentation::time_line(shown), "Day 3, 14:20");
    }

    #[test]
    fn a_room_name_drops_its_article_and_fits_its_room() {
        assert_eq!(short_title("THE QUAD", 20.0), "QUAD");
        assert_eq!(
            short_title(
                "THE GATE DECK: EVERYTHING THE RING BRINGS STOPS AT CUSTOMS",
                20.0
            ),
            "GATE DECK"
        );
        assert_eq!(
            short_title("Castle Godwin: the gatehouse.", 20.0),
            "Gatehouse"
        );
        assert_eq!(
            short_title("THE PIRATE PORT: THE GATE PLAZA", 20.0),
            "GATE PLAZA"
        );
        let cut = short_title("THE WRECKERS' REEF AND ITS LONG SHOAL", 9.0);
        assert!(cut.ends_with('…'), "{cut}");
        assert!(cut.chars().count() <= 12, "{cut}");
    }
}

#[cfg(test)]
mod owner_tests {
    use super::*;
    use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
    use ambition_platformer2d::input::ParticipantId;
    use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
    use bevy::ecs::system::RunSystemOnce;

    fn titles(app: &mut App) -> [Option<String>; 2] {
        app.world_mut()
            .run_system_once(
                |source: MapPageSource, bodies: crate::menu::effects::MenuBodySource| {
                    [ParticipantId(0), ParticipantId(1)].map(|owner| {
                        let body = Some(bodies.read(owner)?.entity);
                        source
                            .view(body, None, MAP_FRAME_ASPECT)?
                            .entries
                            .into_iter()
                            .find(|entry| entry.here)
                            .map(|entry| entry.title)
                    })
                },
            )
            .unwrap()
    }

    #[test]
    fn each_menu_map_follows_its_controlled_body_between_live_rooms() {
        let mut app = App::new();
        let rooms = crate::menu::test_support::two_room_map(&mut app);
        app.world_mut()
            .spawn((DrivingParticipant(PlayerSlot(0)), InRoomInstance(rooms[0])));
        let second = app
            .world_mut()
            .spawn((DrivingParticipant(PlayerSlot(1)), InRoomInstance(rooms[1])))
            .id();
        assert_eq!(
            titles(&mut app),
            [Some("ALPHA".into()), Some("BETA".into())]
        );
        app.world_mut()
            .entity_mut(second)
            .insert(InRoomInstance(rooms[0]));
        assert_eq!(
            titles(&mut app),
            [Some("ALPHA".into()), Some("ALPHA".into())]
        );
        app.world_mut()
            .entity_mut(second)
            .remove::<DrivingParticipant>();
        let next = app
            .world_mut()
            .spawn((DrivingParticipant(PlayerSlot(1)), InRoomInstance(rooms[1])))
            .id();
        assert_eq!(
            titles(&mut app),
            [Some("ALPHA".into()), Some("BETA".into())]
        );
        let duplicate = app
            .world_mut()
            .spawn((DrivingParticipant(PlayerSlot(1)), InRoomInstance(rooms[0])))
            .id();
        assert_eq!(titles(&mut app), [Some("ALPHA".into()), None]);
        app.world_mut().despawn(next);
        app.world_mut().despawn(duplicate);
        assert_eq!(titles(&mut app), [Some("ALPHA".into()), None]);
    }
}
