#![cfg(feature = "rl_sim")]
//! A character with a transform is one character, and the Hall shows each of
//! its looks on one body.
//!
//! Jon, 2026-10-13: "We also need to make Hinter's transformed variant and
//! normal variant two sides of the same character. ... In the hall each
//! transform character should have a dialog option that requests that they do
//! a transform to a particular state".
//!
//! The shipped app, the generated Hall and the three shipped catalogs. The
//! conversation's `<<transform>>` writes a `WearRequested`; this writes the
//! same message, because the simulation harness has no dialog box to choose
//! in (the choice itself is in `hall.yarn`, and the dialogue lint reads it).

use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::characters::actor::{RecharacterizeBody, CharacterForm};
use bevy::prelude::{Entity, Name};

fn wearers(sim: &mut ambition_app::Platformer2dSimHarness, character: &str) -> Vec<Entity> {
    let world = sim.world_mut();
    let mut query = world.query::<(Entity, &CharacterForm)>();
    query
        .iter(world)
        .filter(|(_, worn)| worn.id() == character)
        .map(|(entity, _)| entity)
        .collect()
}

fn ask(sim: &mut ambition_app::Platformer2dSimHarness, body: Entity, character: &str) {
    let id = ambition_platformer2d::platformer::lifecycle::LiveBodyId::of_entity(sim.world(), body)
        .expect("a placed body has a SimId");
    sim.world_mut()
        .write_message(ambition_platformer2d::actors::body::WearRequested {
            body: id,
            character: CharacterForm::new(character).character().clone(),
        });
}

#[test]
fn the_parrots_first_generation_keeps_the_same_gameplay_body() {
    use ambition_platformer2d::characters::actor::{BodyHealth, WornSkin};
    use ambition_platformer2d::combat::hurtbox_resolution::ResolvedHurtboxes;
    use ambition_platformer2d::engine_core::BodyKinematics;
    use ambition_platformer2d::sprite_sheet::{
        SpriteContent,
        character::{CharacterAnim, CharacterAnimator, CharacterSpriteAsset},
        character::sheets::{SheetTuning, try_load_spec_for_target},
    };

    const PARROT: &str = "stochastic_parrot";
    const FIRST: &str = "stochastic_parrot_first_look";

    let mut sim = fixed_60hz_room_sim("hall_of_characters");
    sim.step_n(base(), 10);
    let [body] = wearers(&mut sim, PARROT).try_into().expect("one parrot in the Hall");
    let state = |sim: &ambition_app::Platformer2dSimHarness| {
        let world = sim.world();
        let kin = world.get::<BodyKinematics>(body).expect("the parrot has a body");
        (
            kin.canonical_size,
            world.get::<BodyHealth>(body).cloned(),
            world.get::<ResolvedHurtboxes>(body).cloned(),
        )
    };
    let before = state(&sim);
    ask(&mut sim, body, FIRST);
    sim.step_n(base(), 4);
    assert_eq!(sim.world().get::<CharacterForm>(body).unwrap().id(), PARROT);
    assert_eq!(sim.world().get::<WornSkin>(body).unwrap().id(), FIRST);
    assert_eq!(state(&sim), before);

    ask(&mut sim, body, PARROT);
    sim.step_n(base(), 4);
    assert!(sim.world().get::<WornSkin>(body).is_none());
    assert_eq!(state(&sim), before);

    let content = sim.world().resource::<SpriteContent>();
    let animator = |target| {
        let spec = try_load_spec_for_target(content, target, &SheetTuning::new(1.0, 1))
            .expect("the generation has a published sheet");
        CharacterAnimator::new(&CharacterSpriteAsset {
            spec,
            texture: Default::default(),
            layout: Default::default(),
            pages: Vec::new(),
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: None,
        })
    };
    let mut current_art = animator("stochastic_parrot_v2");
    let mut first_art = animator("stochastic_parrot");
    for art in [&mut current_art, &mut first_art] {
        art.request_clip(["dive_bomb"], CharacterAnim::Idle);
        art.slave_clip_to(Some(0.6));
        art.tick(0.0);
        assert_eq!(art.frame, 5);
    }
    current_art.request_clip(["windup", "idle"], CharacterAnim::Idle);
    first_art.request_clip(["windup", "idle"], CharacterAnim::Idle);
    assert_eq!(current_art.drawn_clip(), Some("windup"));
    assert_eq!(first_art.drawn_clip(), Some("idle"));
}

#[test]
fn the_hall_seats_a_character_once_and_a_transform_puts_each_look_on_that_body() {
    let mut sim = fixed_60hz_room_sim("hall_of_characters");
    sim.step_n(base(), 10);

    for (character, looks) in [
        ("npc_jeff_hinter", &["npc_jeff_hinter_armored"][..]),
        ("sanic", &["super_sanic"][..]),
        ("mary_o", &["mary_o_tall", "mary_o_tall_classic", "mary_o_fire", "mary_o_cosmic"][..]),
    ] {
        let bodies = wearers(&mut sim, character);
        assert_eq!(bodies.len(), 1, "the Hall seats `{character}` {} times", bodies.len());
        let body = bodies[0];
        let worn = |sim: &ambition_app::Platformer2dSimHarness| {
            sim.world().get::<CharacterForm>(body).expect("the body stays").id().to_string()
        };
        let name = |sim: &ambition_app::Platformer2dSimHarness| {
            sim.world().get::<Name>(body).map(|name| name.as_str().to_string())
        };
        let own_name = name(&sim);
        let mut name_of_a_look = None;

        for look in looks {
            assert!(
                wearers(&mut sim, look).is_empty(),
                "`{look}` is a look of `{character}`, and the Hall gives it a place of its own"
            );
            ask(&mut sim, body, look);
            sim.step_n(base(), 4);
            // A look the prepared cast does not hold is refused, and the body
            // wears again what it wore: this is the look, applied.
            assert_eq!(worn(&sim), *look, "`{character}` did not become `{look}`");
            assert!(
                sim.world().get::<RecharacterizeBody>(body).is_none(),
                "the template of `{look}` was asked for and never applied"
            );
            assert_ne!(name(&sim), own_name, "`{character}` wears `{look}` and is still named as before");
            name_of_a_look = name(&sim);
        }

        // The way back: the same body is the character again.
        ask(&mut sim, body, character);
        sim.step_n(base(), 4);
        assert_eq!(worn(&sim), character);
        // (A body that is built is named by its placement, and a body that
        // wears is named by its character, so the name is not the first one.)
        assert_ne!(name(&sim), name_of_a_look, "`{character}` is itself again and has the name of a look");
        assert_eq!(wearers(&mut sim, character), vec![body]);
    }
}

/// A look whose sheet has a `transform` row plays it when the body changes
/// into the look, and a look with no such row changes at once.
///
/// The armor of Jeff Hinter closes on him in that row (Jon, 2026-10-13: "The
/// armor transform should look like a manifold shrinkwrapping over to 'fit'
/// his body"). The sheet he wears with no armor has no `transform` row.
#[test]
fn a_look_with_a_transform_row_plays_it_when_the_body_changes_into_it() {
    use ambition_platformer2d::actors::body::transform_beat::TransformBeat;
    use ambition_platformer2d::sprite_sheet::character::CharacterAnim;

    let mut sim = fixed_60hz_room_sim("hall_of_characters");
    sim.step_n(base(), 10);
    let body = wearers(&mut sim, "npc_jeff_hinter")[0];

    ask(&mut sim, body, "npc_jeff_hinter_armored");
    sim.step_n(base(), 4);
    let beat = sim
        .world()
        .get::<TransformBeat>(body)
        .expect("the armored look has a `transform` row, and no beat plays it");
    assert_eq!(beat.policy.anim, CharacterAnim::Transform);
    assert!(beat.policy.duration > 0.0, "the beat is as long as the row, and the row has no length");

    // The beat ends when the row has played.
    let frames = (beat.policy.duration * 60.0).ceil() as u32 + 4;
    sim.step_n(base(), frames);
    assert!(sim.world().get::<TransformBeat>(body).is_none(), "the beat did not end with its row");

    // The way back: his own sheet has no `transform` row, so he changes at once.
    ask(&mut sim, body, "npc_jeff_hinter");
    sim.step_n(base(), 4);
    assert!(sim.world().get::<TransformBeat>(body).is_none(), "a sheet with no `transform` row asked for a beat");
}

#[test]
fn the_bull_and_train_robber_play_both_directions_of_their_transform() {
    use ambition_platformer2d::actors::body::transform_beat::TransformBeat;
    use ambition_platformer2d::sprite_sheet::character::CharacterAnim;

    let mut sim = fixed_60hz_room_sim("hall_of_characters");
    sim.step_n(base(), 10);

    for (character, other_form) in [
        ("mechanical_bull", "mechanical_bull_minotaur"),
        ("train_robber", "train_robber_robot"),
    ] {
        let bodies = wearers(&mut sim, character);
        assert_eq!(bodies.len(), 1, "the Hall seats {character} once");
        let body = bodies[0];
        assert!(wearers(&mut sim, other_form).is_empty());

        for form in [other_form, character] {
            ask(&mut sim, body, form);
            sim.step_n(base(), 4);
            assert_eq!(wearers(&mut sim, form), vec![body]);
            let beat = sim.world().get::<TransformBeat>(body)
                .unwrap_or_else(|| panic!("no transform animation plays on arrival in {form}"));
            assert_eq!(beat.policy.anim, CharacterAnim::Transform);
            assert!(beat.remaining > 0.0);
            let frames = (beat.policy.duration * 60.0).ceil() as u32 + 4;
            sim.step_n(base(), frames);
            assert!(sim.world().get::<TransformBeat>(body).is_none());
        }
    }
}

/// The host witness: the shipped presentation app in the Hall, and real key
/// presses. Interact opens his conversation, the arrow keys go to the choice
/// "Put the armor on.", and Enter takes it.
///
/// The two tests above write the `WearRequested` themselves. This one proves
/// the road to it: the choice in `hall.yarn`, its `<<transform>>` command, and
/// the request (REVIEW-1013 item 2).
#[test]
fn the_armor_choice_of_his_hall_conversation_puts_the_armor_on_him() {
    use crate::alices_reading_reaches_bob::npc;
    use ambition_platformer2d::actors::body::transform_beat::TransformBeat;

    let mut app = app_in_room("hall_of_characters");
    let hinter = npc(&mut app, "npc_jeff_hinter");
    choose_form_in_conversation(&mut app, hinter, "Put the armor on.");

    let worn = app.world().get::<CharacterForm>(hinter).expect("the body stays").id();
    assert_eq!(worn, "npc_jeff_hinter_armored");
    assert!(app.world().get::<TransformBeat>(hinter).is_some());
}

#[test]
fn the_bull_and_train_robber_offer_their_forms_in_the_frontier() {
    use crate::alices_reading_reaches_bob::{dialog_active, npc};
    use ambition_platformer2d::actors::body::transform_beat::TransformBeat;

    for (room, character, other_form, open, close) in [
        ("frontier_livery", "mechanical_bull", "mechanical_bull_minotaur", "Show me the minotaur.", "Show me the bull."),
        ("frontier_sprocket_row", "train_robber", "train_robber_robot", "Show me the robot.", "Show me the locomotive."),
    ] {
        let mut app = app_in_room(room);
        let body = npc(&mut app, character);
        for (choice, form) in [(open, other_form), (close, character)] {
            choose_form_in_conversation(&mut app, body, choice);
            let worn = app.world().get::<CharacterForm>(body).expect("the body stays").id();
            assert_eq!(worn, form);
            assert!(app.world().get::<TransformBeat>(body).is_some());
            assert!(!dialog_active(&app), "the conversation stays open after {choice}");
        }
    }
}

#[test]
#[ignore = "requires a GPU or a software graphics adapter"]
fn the_train_robbers_shared_page_lives_as_long_as_either_form() {
    check_shared_part_page("frontier_sprocket_row", "train_robber", "train_robber_robot", 110.0);
}

#[test]
#[ignore = "requires a GPU or a software graphics adapter"]
fn the_mechanical_bulls_shared_page_lives_as_long_as_either_form() {
    check_shared_part_page("frontier_livery", "mechanical_bull", "mechanical_bull_minotaur", 65.0);
}

fn check_shared_part_page(room: &str, first: &str, second: &str, player_offset_x: f32) {
    use ambition_app::app::VisibleRenderMode;
    use ambition_platformer2d::actors::body::{WearRequested, transform_beat::TransformBeat};
    use ambition_platformer2d::asset_manager::image_stages::AppGpuPreparedImages;
    use ambition_platformer2d::combat::components::FeatureId;
    use ambition_platformer2d::engine_core::BodyKinematics;
    use ambition_platformer2d::game_shell::ShellCommand;
    use ambition_platformer2d::persistence::settings::{UserSettings, VisualQualityProfile};
    use ambition_platformer2d::platformer::lifecycle::LiveBodyId;
    use ambition_platformer2d::render::rendering::actors::rigged::{RiggedPresentation, RiggedPresentedBy};
    use ambition_platformer2d::render::rendering::FeatureVisual;
    use ambition_platformer2d::sprite_sheet::character::CharacterAnimator;
    use ambition_platformer2d::sprite_sheet::game_assets::GameAssets;
    use bevy::prelude::*;
    use std::collections::BTreeSet;

    let library = std::env::var_os("AMBITION_SHARED_PARTS_TEST_LIBRARY").map(std::path::PathBuf::from);
    let app = crate::shell_host_rendered::rendered_app_in_room_with(VisibleRenderMode::OffscreenGpu, Some(room), |app| {
        if let Some(path) = &library {
            ambition_platformer2d::content::libraries::install(
                app.world_mut(), path.parent().unwrap(), &[path.file_name().unwrap().to_string_lossy().into()], None,
            ).expect("install the local shared-parts comparison library");
        }
    });
    let mut app = crate::local_play_modes::gpu_capture(app, &format!("{first}-shared-parts.png"), UVec2::new(960, 540));
    crate::shell_host_rendered::settle(&mut app);
    app.world_mut().resource_mut::<UserSettings>().video.quality.profile = VisualQualityProfile::Ultra;
    let route = ambition_content::provider::AMBITION_GAMEPLAY_ROUTE;
    app.world_mut().write_message(ShellCommand::GoTo(route.into()));
    crate::common::step_until_route_is_active_and_settled(&mut app, route);
    let body = crate::alices_reading_reaches_bob::npc(&mut app, first);
    let id = LiveBodyId::of_entity(app.world(), body).expect("the body has a SimId");
    let at = app.world().get::<BodyKinematics>(body).unwrap().pos;
    let player = crate::neighbor_prefetch_prepares_rooms::alice(&mut app);
    crate::alices_reading_reaches_bob::put_body_at(&mut app, player, at + Vec2::new(player_offset_x, 0.0));
    for _ in 0..20 {
        app.update();
    }
    let feature = app.world().get::<FeatureId>(body).unwrap().0.clone();
    let visual = app.world_mut().query::<(Entity, &FeatureVisual)>().iter(app.world())
        .find(|(_, candidate)| candidate.id == feature)
        .expect("the placement has a visual").0;
    let prepared = |world: &World, page: AssetId<Image>| {
        world.resource::<AppGpuPreparedImages>().is_prepared(page.untyped())
    };
    let shown = |world: &World| {
        let entity = world.get::<RiggedPresentedBy>(visual).expect("the visual has a part presentation").owner();
        let rig = world.get::<RiggedPresentation>(entity).unwrap();
        assert!(rig.pages.pages.iter().all(|page| prepared(world, page.id())));
        let any = rig.slots.iter().any(|slot| world.get::<ViewVisibility>(*slot).is_some_and(|v| v.get()));
        assert!(any || rig.impostor.is_some(), "the body has no visible parts");
        (rig.pages.flipbook.target.clone(), rig.pages.pages.iter().map(Handle::id).collect::<BTreeSet<_>>())
    };
    let payload = |world: &World, pages: &BTreeSet<AssetId<Image>>| {
        let images = world.resource::<Assets<Image>>();
        pages.iter().map(|page| {
            let image = images.get(*page).expect("the part page has an image descriptor");
            u64::from(image.width()) * u64::from(image.height()) * 4
        }).sum::<u64>()
    };

    for (from, to) in [(first, second), (second, first)] {
        let (source, original) = shown(app.world());
        let source_bytes = payload(app.world(), &original);
        assert_eq!(source.rsplit('/').next(), Some(from));
        app.world_mut().write_message(WearRequested { body: id.clone(), character: CharacterForm::new(to).character().clone() });
        let mut frames = BTreeSet::new();
        let mut replacement = None;
        for _ in 0..300 {
            app.update();
            let (target, pages) = shown(app.world());
            if target.rsplit('/').next() == Some(to) {
                let animator = app.world().get::<CharacterAnimator>(visual).expect("the visual has an animator");
                let row = animator.drawn_row().and_then(|row| animator.spec.row_name(row));
                if row.is_some_and(|name| name.starts_with("transform")) {
                    frames.insert(animator.frame);
                }
                if app.world().get::<TransformBeat>(body).is_none() {
                    replacement = Some(pages);
                    break;
                }
            } else {
                assert_eq!(target, source);
                assert_eq!(pages, original);
            }
        }
        assert!(frames.len() > 1, "the transform to {to} did not draw successive frames");
        assert_eq!(app.world().get::<CharacterForm>(body).unwrap().id(), to);
        let replacement = replacement.expect("the transform finished on the new parts");
        let shared = original.intersection(&replacement).count();
        assert_eq!(shared, 1, "both forms must use one prepared shared page");
        let private: Vec<_> = original.difference(&replacement).copied().collect();
        assert!(!private.is_empty());
        let combined: BTreeSet<_> = original.union(&replacement).copied().collect();
        eprintln!("{from} to {to}: {source_bytes} bytes on entry, {} bytes together, {shared} shared pages", payload(app.world(), &combined));

        let retired = app.world_mut().resource_mut::<GameAssets>().characters.retire_realizations([from.to_string()]);
        assert!(retired.contains(from), "the unused realization was not retired");
        for _ in 0..120 {
            app.update();
            assert_eq!(shown(app.world()).1, replacement);
            if private.iter().all(|page| !prepared(app.world(), *page)) {
                break;
            }
        }
        assert!(private.iter().all(|page| !prepared(app.world(), *page)), "an unused private page stayed prepared");
    }
}

fn app_in_room(room: &str) -> bevy::prelude::App {
    use ambition_app::app::{build_visible_app_with, VisibleRenderMode};
    let mut app = build_visible_app_with(VisibleRenderMode::NoWindow, false, |app| {
        app.insert_resource(ambition_app::app::StartRoomOverride(room.to_owned()));
        app.insert_resource(ambition_app::app::StartRoomMustResolve);
    });
    for _ in 0..ambition_app::app::shared_host_startup_ticks(app.world_mut()) + 30 {
        app.update();
    }
    app
}

fn choose_form_in_conversation(app: &mut bevy::prelude::App, body: Entity, choice: &str) {
    use crate::alices_reading_reaches_bob::{dialog_active, put_body_at, tap};
    use ambition_platformer2d::dialog::DialogState;
    use ambition_platformer2d::engine_core::BodyKinematics;
    use bevy::prelude::KeyCode;

    let at = app.world().get::<BodyKinematics>(body).expect("a live NPC").pos;
    let player = crate::neighbor_prefetch_prepares_rooms::alice(app);
    put_body_at(app, player, at);
    for _ in 0..10 {
        app.update();
    }
    tap(app, KeyCode::KeyF);
    for _ in 0..30 {
        if dialog_active(app) {
            break;
        }
        app.update();
    }
    assert!(dialog_active(app), "Interact did not open the conversation for {choice}");

    // Press through his line until the choices are offered.
    let labels = |app: &bevy::prelude::App| -> Vec<String> {
        app.world().resource::<DialogState>().options().iter().map(|choice| choice.label.clone()).collect()
    };
    for _ in 0..20 {
        if !labels(app).is_empty() {
            break;
        }
        tap(app, KeyCode::Space);
    }
    let offered = labels(app);
    let wanted = offered
        .iter()
        .position(|label| label == choice)
        .unwrap_or_else(|| panic!("expected `{choice}` among {offered:?}"));
    for _ in 0..offered.len() {
        if app.world().resource::<DialogState>().selected_option() == wanted {
            break;
        }
        tap(app, KeyCode::ArrowDown);
    }
    assert_eq!(
        app.world().resource::<DialogState>().selected_option(),
        wanted,
        "the arrow keys did not reach `{choice}`"
    );
    tap(app, KeyCode::Space);
    for _ in 0..8 {
        app.update();
    }
}

/// FORM-REBIND: the Hall's sheep worn as its cloud takes the cloud's intrinsic
/// configuration (its verbs, its flight, no gravity, aerial tuning), and worn
/// as a sheep again takes back the configuration it was built with.
#[test]
fn the_sheep_worn_as_a_cloud_flies_and_worn_as_a_sheep_again_walks() {
    use ambition_platformer2d::engine_core::body_clusters::{AbilityBase, ActorSurfaceState, BodyFlightState};
    let mut sim = fixed_60hz_room_sim("hall_of_characters");
    sim.step_n(base(), 10);
    let bodies = wearers(&mut sim, "npc_fell_sheep");
    assert_eq!(bodies.len(), 1, "the Hall seats the sheep once");
    let body = bodies[0];
    let configuration = |sim: &ambition_app::Platformer2dSimHarness| {
        let world = sim.world();
        (
            world.get::<AbilityBase>(body).expect("an actor has an ability base").abilities,
            world.get::<ActorSurfaceState>(body).expect("an actor has a surface").gravity_scale,
            world.get::<ambition_platformer2d::combat::actor_tuning::ActorConfig>(body).expect("an actor has a config").tuning.is_aerial,
            world.get::<BodyFlightState>(body).expect("an actor has flight").fly_enabled,
        )
    };
    let built = configuration(&sim);
    assert_eq!((built.1, built.2, built.3), (1.0, false, false), "control: the sheep is built walking");

    let cloud = {
        let world = sim.world();
        let cast = world.resource::<ambition_platformer2d::characters::prepared::PreparedCharacterRegistry>();
        let prepared = cast.get("npc_sheep_cloud").expect("the cast holds the cloud");
        let mut verbs = prepared.actor_abilities;
        verbs.fly = true;
        verbs
    };
    ask(&mut sim, body, "npc_sheep_cloud");
    sim.step_n(base(), 4);
    assert_eq!(configuration(&sim), (cloud, 0.0, true, true), "the sheep worn as a cloud is not configured as a cloud");

    ask(&mut sim, body, "npc_fell_sheep");
    sim.step_n(base(), 4);
    assert_eq!(configuration(&sim), built, "the cloud worn as a sheep again is not the sheep it was built as");
}
