//! Retain parallax themes for live rooms and their neighbors.

use bevy::prelude::*;

use crate::sprite_sheet::game_assets::{GameAssets, ParallaxTheme};
// ⛔ Through the FACADE, not `ambition_platformer2d_world` directly. The app is a
// consumer like any other and the compiler enforces it: the world crate is not
// an `ambition_app` dependency, which is the capability boundary working.

/// Keep each live room's theme plus its one-hop neighbours'; drop the rest.
///
/// Run when the live rooms or the selected skies change. It read the sole live room, so while two rooms were live
/// it did not run and no theme was retired (OW1).
pub(crate) fn retire_departed_parallax_themes(
    rooms: crate::world::rooms::LiveRoomSpecs,
    stages: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<crate::world::rooms::RoomSetPieces>,
    mut assets: ResMut<GameAssets>,
    // The keep-set of the last run.
    mut kept: Local<Vec<ParallaxTheme>>,
    // The live rooms of the last run: the keep-set is a function of them and
    // the room set, so it is built only when either changes. Building it each
    // frame looked up every live room's neighbours and their themes.
    mut last_live: Local<Vec<(String, Option<String>)>>,
    mut last_themes: Local<crate::sprite_sheet::game_assets::RoomThemes>,
) {
    let selections = || rooms.live_rooms().map(|(room, definition)| {
        (definition.id(), stages.in_room(room).and_then(|stage| stage.sky.theme.as_deref()))
    });
    let live_unchanged = selections().eq(last_live.iter().map(|(id, theme)| (id.as_str(), theme.as_deref())));
    // The theme tables are large: they are compared only when they can differ.
    if live_unchanged && !rooms.set_is_changed() && (!assets.is_changed() || *last_themes == assets.room_themes) {
        return;
    }
    let live: Vec<crate::world::rooms::LiveRoomDefinition> = rooms.live_rooms().map(|(_, definition)| definition.clone()).collect();
    *last_live = selections().map(|(id, theme)| (id.to_owned(), theme.map(str::to_owned))).collect();
    last_themes.clone_from(&assets.room_themes);
    let mut keep = parallax_keep_set(&assets.room_themes, rooms.rooms(), &live);
    for (room, definition) in rooms.live_rooms() {
        let Some(stage) = stages.in_room(room).filter(|stage| stage.sky.theme.is_some()) else { continue };
        let metadata = stage.sky.metadata(&definition.spec().metadata);
        for (theme, composition) in assets.room_themes.backdrops_for_room(&metadata) {
            for source in std::iter::once(theme).chain(composition.source_layers().map(|(source, _)| source)) {
                if !keep.contains(&source) { keep.push(source); }
            }
        }
    }
    // ⛔ Only on a change. Running every frame would call `retain` on a map that
    // has not moved, and would fight `ensure_parallax_layers_for_room` on the
    // frame a new theme is being loaded.
    if keep.is_empty() || *kept == keep {
        return;
    }
    *kept = keep.clone();

    let before = assets.parallax_layers.resident_themes();
    // The terrain skin of a theme is kept as long as its parallax.
    assets.room_dressing.retain_themes(|theme| keep.contains(&theme));
    let retired = assets
        .parallax_layers
        .retain_themes(|theme| keep.contains(&theme));
    if retired == 0 {
        return;
    }

    let departed = before
        .into_iter()
        .filter(|theme| !keep.contains(theme))
        .map(ParallaxTheme::key)
        .collect::<Vec<_>>();
    let live_ids = live.iter().map(|room| room.id()).collect::<Vec<_>>();
    bevy::log::info!(
        target: "crate::assets",
        "[parallax] retired {retired} layers of themes [{}] — keeping [{}] for live room(s) [{}] and their neighbours",
        departed.join(", "),
        keep.iter().copied().map(ParallaxTheme::key).collect::<Vec<_>>().join(", "),
        live_ids.join(", "),
    );
}

/// The themes to keep: each live room's, then each one's one-hop
/// neighbours', each once, in that order.
pub(crate) fn parallax_keep_set(
    themes: &crate::sprite_sheet::game_assets::RoomThemes,
    rooms: &crate::world::rooms::RoomSet,
    live: &[crate::world::rooms::LiveRoomDefinition],
) -> Vec<ParallaxTheme> {
    let mut keep = Vec::new();
    let mut add = |definition: &crate::world::rooms::LiveRoomDefinition| {
        {
            let room = definition.spec();
            for (theme, composition) in themes.backdrops_for_room(&room.metadata) {
                for source in std::iter::once(theme).chain(composition.source_layers().map(|(source, _)| source)) {
                    if !keep.contains(&source) { keep.push(source); }
                }
            }
            // The room skin can differ from its backdrop.
            if let Some(theme) = ParallaxTheme::named_by_room_metadata(&room.metadata) {
                for source in std::iter::once(theme).chain(themes.alternate(theme)) {
                    if !keep.contains(&source) { keep.push(source); }
                }
            }
            for skin in room.door_skins().chain(room.look_zone_terrains()).filter_map(ParallaxTheme::from_key)
            {
                if !keep.contains(&skin) {
                    keep.push(skin);
                }
            }
        }
    };
    for room in live {
        add(room);
    }
    for room in live {
        for neighbour in rooms.neighbors_of(room) {
            if let Ok(neighbour) = rooms.resolve(&neighbour) {
                add(&neighbour);
            }
        }
    }
    keep
}

#[cfg(test)]
mod tests {
    use super::*;
    fn themes() -> crate::sprite_sheet::game_assets::RoomThemes {
        crate::sprite_sheet::game_assets::RoomThemes {
            alternates: [("hub_clean".into(), "hub_corrupt".into())].into(),
            ..Default::default()
        }
    }

    use crate::world::rooms::{LoadingZone, LoadingZoneActivation, RoomLink, RoomSet, RoomSpec};

    /// Room `id` in theme `theme`, with a door `to_<other>` for each of `doors`.
    fn room(id: &str, theme: ParallaxTheme, doors: &[&str]) -> RoomSpec {
        let mut spec = RoomSpec::new(
            id,
            crate::engine_core::World::new(
                id,
                crate::engine_core::Vec2::new(400.0, 300.0),
                crate::engine_core::Vec2::ZERO,
                Vec::new(),
            ),
        );
        spec.metadata.visual_profile.parallax_theme = Some(theme.key().to_string());
        spec.loading_zones = doors
            .iter()
            .map(|other| LoadingZone { presentation: Default::default(),
                id: format!("to_{other}"),
                name: format!("to_{other}"),
                activation: LoadingZoneActivation::Door,
                aabb: crate::engine_core::Aabb::new(
                    crate::engine_core::Vec2::new(10.0, 10.0),
                    crate::engine_core::Vec2::splat(8.0),
                ),
            })
            .collect();
        spec
    }

    fn link(from: &str, to: &str) -> RoomLink {
        RoomLink {
            from_room: from.into(),
            from_zone: format!("to_{to}"),
            to_room: to.into(),
            to_zone: format!("to_{from}"),
            bidirectional: true,
        }
    }

    /// OW1: with two live rooms, each one's theme and its neighbours' are
    /// kept. `a` (Hub) leads to `b` (Cave); `c` (Lab) leads to `d`
    /// (Basement); `e` (Boss) is no neighbour of a live room. The control is
    /// `a` alone, which keeps Hub and Cave only.
    #[test]
    fn every_live_room_keeps_its_theme_and_its_neighbours() {
        let rooms = RoomSet::from_parts_or_panic(
            "a",
            vec![
                room("a", ParallaxTheme::new("hub"), &["b"]),
                room("b", ParallaxTheme::new("cave"), &["a"]),
                room("c", ParallaxTheme::new("lab"), &["d"]),
                room("d", ParallaxTheme::new("basement"), &["c"]),
                room("e", ParallaxTheme::new("boss"), &[]),
            ],
            vec![link("a", "b"), link("c", "d")],
        );
        assert_eq!(
            parallax_keep_set(&themes(), &rooms, &[rooms.definition(0).unwrap()]),
            vec![ParallaxTheme::new("hub"), ParallaxTheme::new("cave")],
            "control: one live room keeps its theme and its neighbour's"
        );
        assert_eq!(
            parallax_keep_set(&themes(), &rooms, &[rooms.definition(0).unwrap(), rooms.definition(2).unwrap()]),
            vec![ParallaxTheme::new("hub"), ParallaxTheme::new("lab"), ParallaxTheme::new("cave"), ParallaxTheme::new("basement")],
            "two live rooms keep both themes and both neighbourhoods, and not Boss"
        );
    }

    #[test]
    fn a_room_keeps_its_shared_layer_sources_and_its_skin() {
        let mut spec = room("a", ParallaxTheme::new("hub"), &[]);
        spec.metadata.visual_profile.backdrop = Some("grove".into());
        spec.metadata.visual_profile.backdrop_layers.near_background = Some("bamboo".into());
        let themes = serde_json::from_str(r#"{"backdrops":{"grove":{"base":"forest"}}}"#).unwrap();
        let rooms = RoomSet::from_parts_or_panic("a", vec![spec], vec![]);
        let keep = parallax_keep_set(&themes, &rooms, &[rooms.definition(0).unwrap()]);
        for key in ["forest", "bamboo", "hub"] {
            assert!(keep.contains(&ParallaxTheme::new(key)));
        }
    }

    /// A theme that has a corrupted state keeps it: the look of the room
    /// draws it and no room names it. The control is `Hub`, which has none.
    #[test]
    fn a_theme_keeps_its_corrupted_state_with_it() {
        let rooms = RoomSet::from_parts_or_panic(
            "a",
            vec![room("a", ParallaxTheme::new("hub_clean"), &["b"]), room("b", ParallaxTheme::new("hub"), &["a"])],
            vec![link("a", "b")],
        );
        assert_eq!(
            parallax_keep_set(&themes(), &rooms, &[rooms.definition(0).unwrap()]),
            vec![ParallaxTheme::new("hub_clean"), ParallaxTheme::new("hub_corrupt"), ParallaxTheme::new("hub")],
        );
        assert_eq!(parallax_keep_set(&themes(), &rooms, &[rooms.definition(1).unwrap()])[0], ParallaxTheme::new("hub"));
    }
}
