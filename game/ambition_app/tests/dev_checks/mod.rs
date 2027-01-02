//! Dev checks: tests that you run when you work on their subject, and that no
//! suite runs.
//!
//! A dev check is a real test. It compiles with the aggregate, so it does not
//! rot, and it can fail. It is not a preventive test: its subject is one part
//! of the game (one world's rooms, one composition, one tuned scene), and a
//! change elsewhere is unlikely to break it in a way that a suite test does not
//! also show. Each run of it costs much time (most take one to ten minutes).
//!
//! Each test has `#[ignore = "dev check: <when to run it>"]`. The default lane
//! skips ignored tests, and the heavy lane (`--heavy`) skips this module
//! (`--skip dev_checks::`). `app_it_sync` refuses a test here without that
//! reason, and a file here that this module does not include.
//!
//! Run the checks of one subject:
//!
//! ```text
//! ./run_tests.sh -p ambition_app -k dev_checks::<module> -- --ignored
//! ```
//!
//! Put a test here when it walks or plays one part of the content, or when it
//! repeats a suite test in a second composition. Keep a test in the suite when
//! it guards an engine contract that any change can break.
//!
//! The modules, and when to run them:

/// Run when you change the rooms or people of the Bamboo Pass.
pub(crate) mod the_bamboo_pass;

/// Run when you change the rooms of Dr. Tad Small.
pub(crate) mod the_laboratory_of_dr_tad_small;

/// Run when you change the rooms or people of Castle Godwin's lower floor.
pub(crate) mod the_castle_kitchens;

/// Run when you change the consignment errand or the rooms it crosses.
pub(crate) mod the_consignment_errand;

/// Run when you change the rooms, people or fight of the Elemental Mine.
pub(crate) mod the_elemental_mine;

/// Run when you change the rooms or people of the Eureka Tether.
pub(crate) mod the_eureka_tether;

/// Run when you change the rooms, people or fights of the Fantasy country.
pub(crate) mod the_fantasy_country;

/// Run when you change the rooms or portals of the Gnu-ton Handle.
pub(crate) mod the_gnu_ton_handle;

/// Run when you change the rooms, the talk or the day of Jean, Garrett's mother.
pub(crate) mod jeans_house;

/// Run when you change the Kitchen Arena, its cooks or its food.
pub(crate) mod the_kitchen_arena;

/// Run when you change the rooms or people of the Magical dimension.
pub(crate) mod the_magical_dimension;

/// Run when you change the rooms or people of the Ninja Village.
pub(crate) mod the_ninja_village;

/// Run when you change the rooms or people of the Orbital Station.
pub(crate) mod the_orbital_station;

/// Run when you change the rooms or people of the Pirate Port.
pub(crate) mod the_pirate_port;

/// Run when you change the rooms or people of the Searchlight Moor.
pub(crate) mod the_searchlight_moor;

/// Run when you change the rooms or people of the Tar Pits.
pub(crate) mod the_tar_pits;

/// Run when you change the rooms of the Voyage of the Beagle.
pub(crate) mod the_voyage_rooms;

/// Run when you change the check at Springtime or its people.
pub(crate) mod the_check_at_springtime;

/// Run when you change the rooms or people of the Wreckers' Reef.
pub(crate) mod the_wreckers_reef;

/// Run when you change the rooms or people of the Zeno Aqueduct.
pub(crate) mod the_zeno_aqueduct;

/// Run when you change the rooms, people or show of Hylbert's Hotel.
pub(crate) mod hylberts_hotel;

/// Run when you change the rooms, lenses or boss of the spectral wing, or to
/// watch it (`scripts/dev/film_play.sh spectral_wing`).
pub(crate) mod the_spectral_wing_is_played;

/// Run when you change the interiors of Math town.
pub(crate) mod math_town_interiors;

/// Run when you change the cove's sky lookout or its crew.
pub(crate) mod pirate_sky_crew;

/// Run when you change the agent's walk from the hub to Alice and Bob. The
/// keyboard playthrough of that route stays in the suite.
pub(crate) mod a_walked_route_of_the_persistent_world;

/// Run when you change the rooms, people or levers of the History dimension.
pub(crate) mod the_history_dimension;

/// Run when you change the rooms, people or mechanisms of the Art dimension.
pub(crate) mod the_art_dimension;

/// Run when you change the rooms, keys or fight of the Noodly Temple.
pub(crate) mod the_noodly_temple;

/// Run when you change the rooms that the gates reach, or their routes.
pub(crate) mod the_gate_network;

/// Run when you change the rendered composition or its render app.
pub(crate) mod a_playthrough_of_the_persistent_world;

/// Run when you change the final boss's fight: it prints each part's length
/// and cost.
mod the_final_boss_is_played_through;

/// Run when you change any room, talk, scene or fight of the opening.
pub(crate) mod the_opening_is_played_to_the_inn;


/// Run when you change the notice or windup rows of the pirate crew or the duelists.
pub(crate) mod an_enemy_notices_then_telegraphs;

/// Run when you change the transform offers of the frontier or of Hinter's hall conversation.
pub(crate) mod a_transform_choice_changes_the_look_of_the_one_body;

/// Run when you change the rooms, cast or coconuts of the Primeval Trail.
pub(crate) mod the_primeval_trail;

/// Run when you work on the kernel lift double carry (queue): a known red.
pub(crate) mod kernel_lift_double_carry;

/// Run when you tune the fighter brain: the duel measurement scripts run it.
pub(crate) mod smash_cpus_damage_each_other;

/// Run when you change Surprise Supplies, its loading dock, or Zorlack's talks.
pub(crate) mod zorlacks_career;

/// Run when you change the rooms of the high country.
pub(crate) mod the_high_country;

/// Run when you change the rooms of the brine mills.
pub(crate) mod the_brine_mills;

/// Run when you change the wards of the Western capital.
pub(crate) mod the_capital_is_a_climb;

/// Run when you change the brine cavern of the salt mine.
pub(crate) mod the_brine_cavern_is_climbed_by_pogo;

/// Run when you tune Wolfenstein's moves.
pub(crate) mod the_wolfs_leaps;

/// Run when you change the Inugami's chase or its route.
pub(crate) mod the_inugami_chase;

/// Run when you change the final boss's fight.
pub(crate) mod the_final_boss_is_made_to_miss;

/// Run when you change the scenes round the final boss's fight.
pub(crate) mod the_final_boss_briefs_his_agent;

/// Run when you change the fight on the moving train.
pub(crate) mod the_fight_on_the_train;

/// Run when you change the rivals of Roo Badely, or the `callers` system.
pub(crate) mod the_rivals_of_roo;

/// Run when you change the Voyage of the Beagle.
pub(crate) mod the_voyage_of_the_beagle;

/// Run when you change a stretch of the railway or the way through it.
pub(crate) mod the_western_stretches;

/// Run when you change the days of Hobford in `npc_lives.ron`.
pub(crate) mod hobfords_days;

/// Run with AMBITION_SLICE to check a demo.
pub(crate) mod small_demos;

/// Run when you change the salt mine, its party or its fight.
pub(crate) mod one_full_trip_to_the_salt_mine;

/// Run when you change the road from Slatepine to the Weir Hold.
pub(crate) mod the_western_road_of_fantasy;

/// Run when you change the staging of the workshop, or how a sent person walks.
pub(crate) mod the_first_morning_at_the_desk;
