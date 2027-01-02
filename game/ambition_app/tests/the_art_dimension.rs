//! The Art dimension: its gate is EASEL.
//!
//! The quarters (`game/ambition_map_assets/ambition_content/generators/art_dimension/`): the
//! plaza with the ring, the sketchbook cliffs over it, the sculpture garden
//! east of it, the inkfall caverns under both, the unfinished gallery by a
//! door in the garden, and the places of four arts for the arts that are not paint:
//! fiction (the story stacks, the library of endings), performance (the
//! amphitheatre, backstage), music (the resonant reach, the concert hall) and
//! teknis, the art of making (the workshop deeps, the loom hall), and the
//! Picture Palace (writers, directors and their machines). Round them is the
//! country (`generators/art_country/`, `docs/planning/game/art-country.md`): a
//! town for each art and the roads between them. This asks the game what the
//! generators take as given: that the
//! rooms join as the flat map says, that each room places its cast, that a
//! pigment opens its own door of the colour gate and no other, that the lever
//! in the caverns opens the plaza's drain, and that the palette lift carries
//! a rider up to the cliffs, that the Curator by the ring talks, that the
//! three chimes of the reach open the concert hall's stage, and that the
//! crane's lever swings the bridge over the deeps' pit, and that an eraser
//! rubs out its wall of scribble.

use std::collections::BTreeSet;

use crate::common::{base, fixed_60hz_room_options};
use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::ldtk_map::LdtkProject;

pub(crate) fn room(id: &str) -> Platformer2dSimHarness {
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(id)).unwrap_or_else(|e| panic!("`{id}` builds: {e}"));
    for _ in 0..30 {
        sim.step(base());
    }
    sim
}

/// The gate solids that stand in the live room, by name (a gated wall is
/// `gated_lock:<its id>`).
pub(crate) fn standing(sim: &mut Platformer2dSimHarness) -> BTreeSet<String> {
    ambition_platformer2d::platformer::lifecycle::sole_live_room_component::<ambition_platformer2d::world::FeatureEcsWorldOverlay>(
        sim.world_mut(),
    )
    .expect("the live room has a collision overlay")
    .gate_solids
    .iter()
    .map(|solid| solid.name.clone())
    .collect()
}

pub(crate) fn stands(sim: &mut Platformer2dSimHarness, wall: &str) -> bool {
    standing(sim).contains(&format!("gated_lock:{wall}"))
}

pub(crate) fn flag(sim: &mut Platformer2dSimHarness, id: &str) -> bool {
    sim.world_mut().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().flag(id)
}

/// How many bodies in the room wear catalog character `id`.
pub(crate) fn wearing(sim: &mut Platformer2dSimHarness, id: &str) -> usize {
    let world = sim.world_mut();
    let mut q = world.query::<&CharacterForm>();
    q.iter(world).filter(|worn| worn.id() == id).count()
}

/// Where the middle of a placed thing is, found by `find` over the room's
/// features of type `F`.
pub(crate) fn centre_of<F: bevy::prelude::Component>(sim: &mut Platformer2dSimHarness, what: &str, find: impl Fn(&F) -> bool) -> (f32, f32) {
    let world = sim.world_mut();
    world
        .query::<(&F, &ambition_platformer2d::engine_core::geometry::CenteredAabb)>()
        .iter(world)
        .find(|(feature, _)| find(feature))
        .map(|(_, aabb)| (aabb.center.x, aabb.center.y))
        .unwrap_or_else(|| panic!("the room has no {what}"))
}

/// The ways between the rooms, each way both ways. The plaza, the cliffs and
/// the garden are a loop, and so are the plaza, the caverns and the garden.
#[test]
pub(crate) fn the_rooms_of_the_art_dimension_join_as_the_flat_map_says() {
    const WAYS: [(&str, &str); 66] = [
        ("art_painters_plaza", "art_sketchbook_cliffs"),
        ("art_painters_plaza", "art_sculpture_garden"),
        ("art_sketchbook_cliffs", "art_sculpture_garden"),
        ("art_painters_plaza", "art_inkfall_caverns"),
        ("art_sculpture_garden", "art_inkfall_caverns"),
        ("art_sculpture_garden", "art_gallery_unfinished"),
        ("art_amphitheatre", "art_story_stacks"),
        ("art_sketchbook_cliffs", "art_resonant_reach"),
        ("art_inkfall_caverns", "art_workshop_deeps"),
        ("art_story_stacks", "art_library_of_endings"),
        ("art_amphitheatre", "art_backstage"),
        ("art_resonant_reach", "art_concert_hall"),
        ("art_workshop_deeps", "art_loom_hall"),
        ("art_painters_plaza", "art_curators_studio"),
        ("art_curators_studio", "museum_first_gallery"),
        ("museum_first_gallery", "museum_storeroom"),
        ("museum_storeroom", "museum_steps"),
        ("museum_steps", "museum_matinee"),
        ("museum_orrery", "museum_recovery"),
        ("museum_matinee", "museum_orrery"),
        ("museum_first_gallery", "museum_early_works"),
        ("museum_early_works", "museum_alice_and_bob"),
        ("museum_alice_and_bob", "museum_first_morning"),
        // The country: Ultramarine and the west.
        ("art_ultramarine_street", "art_painters_plaza"),
        ("art_ultramarine_street", "art_ultramarine_roofs"),
        ("art_ultramarine_street", "art_ultramarine_cafe"),
        ("art_ultramarine_roofs", "art_sketchbook_cliffs"),
        ("art_phthalo_shore", "art_ultramarine_street"),
        ("art_phthalo_shore", "art_phthalo_lake"),
        ("art_phthalo_shore", "art_lawn_green"),
        ("art_phthalo_lake", "art_inkfall_caverns"),
        ("art_lawn_green", "art_great_lawn"),
        ("art_lawn_green", "art_yellow_orchard"),
        ("art_great_lawn", "art_yellow_orchard"),
        ("art_great_lawn", "art_crimson_hills"),
        ("art_yellow_orchard", "art_crimson_hills"),
        // The main road through Off-White, to the forest.
        ("art_great_lawn", "art_story_stacks"),
        ("art_story_stacks", "art_press_row"),
        ("art_amphitheatre", "art_press_row"),
        ("art_press_row", "art_press_hall"),
        ("art_press_row", "art_umber_road"),
        ("art_umber_road", "art_umber"),
        ("art_umber", "art_sap_green_forest"),
        ("art_sap_green_forest", "art_sap_green_deep"),
        // The low road, through Crimson.
        ("art_crimson_hills", "art_crimson"),
        ("art_crimson", "art_picture_palace"),
        ("art_crimson", "art_midnight_black"),
        ("art_midnight_black", "art_umber_road"),
        // The mountain road, and the towns on it.
        ("art_resonant_reach", "art_chartreuse"),
        ("art_resonant_reach", "art_alabaster"),
        ("art_alabaster", "art_marble_canyon"),
        ("art_chartreuse", "art_marble_canyon"),
        ("art_workshop_deeps", "art_marble_canyon"),
        ("art_marble_canyon", "art_silver_mountains"),
        ("art_silver_mountains", "art_sad_purple"),
        ("art_sad_purple", "art_amphitheatre"),
        ("art_sad_purple", "art_sad_purple_clinic"),
        // The house of each town that a visitor can go into.
        ("art_ultramarine_street", "art_ultramarine_salon"),
        ("art_ultramarine_street", "museum_first_gallery"),
        ("art_lawn_green", "art_lawn_green_house"),
        ("art_yellow_orchard", "art_orchard_farmhouse"),
        ("art_press_row", "art_press_books"),
        ("art_crimson", "art_crimson_stage"),
        ("art_chartreuse", "art_chartreuse_factory"),
        ("art_alabaster", "art_alabaster_cathedral"),
        ("art_umber", "art_umber_shop"),
    ];
    let manifest = ambition_content::worlds::world_manifest();
    let project = LdtkProject::load_default_for_dev(&manifest).expect("the world loads");
    let rooms = project.to_room_set(&manifest, &ambition_app::composed_ldtk_vocabulary()).expect("the world composes");
    let index = |id: &str| rooms.room_index_by_id(id).unwrap_or_else(|| panic!("the world has no room `{id}`"));
    let restricted = index("museum_old_gates");
    let lounge = index("museum_recovery");
    assert!(rooms.route(restricted, lounge).is_some());
    assert!(rooms.route(lounge, restricted).is_none());
    for (a, b) in WAYS {
        let (from, to) = (index(a), index(b));
        assert!(rooms.neighboring_room_indices_of(from).contains(&to), "`{a}` has no way to `{b}`");
        assert!(rooms.neighboring_room_indices_of(to).contains(&from), "`{b}` has no way back to `{a}`");
    }
}

/// The cast each room places: the kinds, and how many of each.
pub(crate) const CAST: &[(&str, &[(&str, usize)])] = &[
    ("museum_first_gallery", &[("npc_geppetto", 1)]),
    ("art_painters_plaza", &[("npc_art_curator", 1), ("npc_art_pablo_peckasso", 1)]),
    ("art_sketchbook_cliffs", &[("doodle_imp", 7), ("origami_bird", 3)]),
    ("art_sculpture_garden", &[("npc_art_piet_mondriangle", 1), ("living_statue", 2), ("brush_knight", 1)]),
    ("art_inkfall_caverns", &[("ink_wisp", 4), ("doodle_imp", 1), ("brush_knight", 1)]),
    (
        "art_story_stacks",
        &[("bookworm", 3), ("red_herring", 2), ("paper_tiger", 1), ("npc_art_edgar_allan_crow", 1), ("npc_art_agatha_grizzly", 1)],
    ),
    ("art_library_of_endings", &[("npc_art_the_author", 1)]),
    ("art_amphitheatre", &[("mime", 1), ("critic", 2), ("stagehand", 1), ("npc_art_will_shakesbeard", 1)]),
    ("art_backstage", &[("npc_art_marcel_mimeau", 1)]),
    (
        "art_resonant_reach",
        &[("discord_note", 3), ("feedback_wail", 2), ("war_drum", 1), ("npc_art_ludwig_van_beathoven", 1)],
    ),
    ("art_concert_hall", &[("npc_art_johann_sebastian_batch", 1)]),
    (
        "art_picture_palace",
        &[
            ("npc_art_james_camera_ron", 1),
            ("npc_art_gale_anne_herd", 1),
            ("npc_art_isaac_azimuth", 1),
            ("npc_art_arthur_c_clerk", 1),
            ("npc_art_stanley_cubrick", 1),
            ("npc_art_mal9000", 1),
        ],
    ),
    (
        "art_workshop_deeps",
        &[("loom_spider", 2), ("kiln_sprite", 2), ("clay_golem", 1), ("npc_art_leonardo_da_vinchy", 1)],
    ),
];

/// The plaza's palette lift: room px of the floor under it, and of its top
/// where it waits a hop over the floor (`make_specs.py`: `LIFT_SHAFT`,
/// `LIFT_HOP`).
pub(crate) const UNDER_THE_LIFT: ae::Vec2 = ae::Vec2::new(1728.0, 960.0);
pub(crate) const LIFT_TOP: ae::Vec2 = ae::Vec2::new(1728.0, 920.0);

/// Stand on the lever `id` in the live room and press Interact once.
pub(crate) fn press(sim: &mut Platformer2dSimHarness, id: &str) {
    use ambition_platformer2d::interaction_runtime::switches::SwitchFeature;
    let at = centre_of::<SwitchFeature>(sim, id, |feature| feature.activation.id == id);
    sim.teleport_player(at);
    sim.step(base());
    sim.step(AgentAction { interact: true, ..base() });
    for _ in 0..5 {
        sim.step(base());
    }
}

