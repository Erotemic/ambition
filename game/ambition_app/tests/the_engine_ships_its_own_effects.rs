//! The engine draws its effects from art the ENGINE ships.
//!
//! Ambition's intro prop table listed `generic_explosions` beside a cart and a piano; nothing else
//! in the workspace listed any FX sheet at all. So in Smash, Sanic and Mary-O every effect degraded
//! to one particle burst, forever, while 189 authored effect rows sat on disk unreachable. An
//! engine that draws an asset has to be able to ship it.
//!
//! asserted on the composed SHIPPED host, not a hand-built App: "the
//! engine ships it" is a claim about the composition, and a fixture that
//! inserted the sheets itself would prove nothing about what a player gets.

use ambition_app::app::{build_visible_app_with, VisibleRenderMode};
use ambition_platformer2d::characters::load_demand::CharacterLoadDemand;
use ambition_platformer2d::render::fx::resolve_drawable;
use ambition_platformer2d::sprite_sheet::fx::{core_fx_targets, fx_sheets};
use ambition_platformer2d::sprite_sheet::game_assets::GameAssets;
use ambition_platformer2d::vfx::FxId;
use bevy::prelude::*;

/// Boot far enough for the engine's `Startup` asset binding to have run.
fn booted() -> App {
    let mut app = build_visible_app_with(VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    app.update();
    app
}

/// AN AUTHORED EFFECT DRAWS FROM A REAL SHEET, AND NO GAME REGISTERED IT.
///
/// The assertion runs through `resolve_drawable`, the exact decision
/// `spawn_effect` makes: `Some` is art, `None` is the particle fallback. Asking
/// the engine rather than re-deriving its lookup is what keeps this from
/// drifting away from what the renderer does.
///
/// Absent-there and drawable-here together say the ENGINE is the one shipping the art — and a
/// world where no assets loaded at all fails the second half rather than passing the first.
#[test]
fn effects_draw_from_engine_shipped_sheets_with_no_game_registering_them() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
    let app = booted();
    let assets = app
        .world()
        .get_resource::<GameAssets>()
        .expect("the composed host binds game assets");

    assert!(
        assets.characters.props.get("generic_explosions").is_none(),
        "NON-VACUITY: the intro's LDtk-prop registration of the explosion sheet \
         is gone. If this is Some again, some game is registering FX art as a \
         level prop and the assertions below stopped measuring the engine."
    );

    // The CORE set at boot — the generic vocabulary and projectile art. The
    // character-owned sheets follow their character (below); before 2026-09-02
    // all thirteen decoded here and sat resident in every room.
    let mut core: Vec<&str> = core_fx_targets(&sprite_content).collect();
    core.sort_unstable();
    assert_eq!(
        assets.fx.targets(),
        core,
        "the core FX sheets decoded at boot, and only those"
    );
    assert!(
        fx_sheets(&sprite_content).len() > assets.fx.len(),
        "NON-VACUITY: some sheets are character-owned, or the seam below tests nothing"
    );

    for (name, sheet) in [
        ("classic_burst", "content://ambition_shared/sprites/full/generic_explosions"),
        ("sonic_boom", "content://ambition_shared/sprites/full/generic_exotic_fx"),
    ] {
        let (effect, _asset, slot) = resolve_drawable(&sprite_content, Some(assets), FxId::new(name))
            .unwrap_or_else(|| panic!("`{name}` must resolve to sheet art, not a particle burst"));
        assert_eq!(effect.name, name);
        assert_eq!(effect.sheet, sheet);
        assert_eq!(
            effect.slot, slot,
            "the slot the LOADED spec resolves must be the slot the baked index named"
        );
    }

    // …and an id no sheet carries still falls back, so the check above is a
    // property of the name rather than of `resolve_drawable` answering `Some`.
    assert!(resolve_drawable(&sprite_content, Some(assets), FxId::new("kaboom")).is_none());
}

/// A CHARACTER-OWNED SHEET DECODES WHEN ITS CHARACTER IS REALIZED, NOT BEFORE.
///
/// `cell_birth` is the Perfect Cellular Automaton's up-tilt effect, on
/// `pca_vfx`: a particle burst at boot (nobody who fires it exists), sheet art
/// once the engine's demand drain realizes the fighter — the same road a room
/// transition or a spawn takes. Driven on the shipped host for the same reason
/// as above: the seam is in `materialize_character_demand`, and a fixture that
/// loaded the sheet itself would prove nothing about who owes it.
#[test]
fn a_characters_own_effect_sheet_follows_its_realization() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
    let mut app = booted();
    let fx = |app: &App| {
        let assets = app.world().resource::<GameAssets>();
        (
            assets.fx.contains("content://ambition_shared/sprites/full/pca_vfx"),
            resolve_drawable(&sprite_content, Some(assets), FxId::new("cell_birth")).is_some(),
        )
    };
    assert_eq!(fx(&app), (false, false), "premise: nobody at boot fires a PCA effect");

    app.world_mut()
        .resource_mut::<CharacterLoadDemand>()
        .request("perfect_cellular_automaton");
    // The sheet handle exists when the character is realized. The reveal
    // barrier waits for the asynchronous image decode.
    for _ in 0..8 {
        app.update();
        if fx(&app).0 {
            break;
        }
    }
    assert_eq!(
        fx(&app),
        (true, true),
        "realizing the fighter demanded `pca_vfx`, and its effect resolves to sheet art"
    );
}

#[test]
#[ignore = "requires a GPU or a software graphics adapter"]
fn live_effects_keep_their_pages_while_new_effects_follow_visual_quality() {
    use ambition_platformer2d::asset_manager::image_stages::AppGpuPreparedImages;
    use ambition_platformer2d::engine_core::BodyKinematics;
    use ambition_platformer2d::game_shell::ShellCommand;
    use ambition_platformer2d::persistence::settings::{TextureResolutionScale, UserSettings, VisualQualityProfile};
    use ambition_platformer2d::render::rendering::PlayerVisual;
    use ambition_platformer2d::sprite_sheet::{SpriteContent, baked_sheet_rons, fx::fx_sheet_spec};
    use ambition_platformer2d::vfx::{FxPose, VfxInRoom, VfxMessage};
    use bevy::time::TimeUpdateStrategy;
    use std::{sync::atomic::Ordering, time::Duration};

    const EFFECTS: [(&str, &str); 2] = [
        ("classic_burst", "content://ambition_shared/sprites/full/generic_explosions"),
        ("cell_birth", "content://ambition_shared/sprites/full/pca_vfx"),
    ];
    let app = crate::shell_host_rendered::rendered_app_with(VisibleRenderMode::OffscreenGpu);
    let mut app = crate::local_play_modes::gpu_capture(app, "effect-quality.png", UVec2::new(960, 540));
    let hold = crate::local_play_modes::gameplay_upload_hold(&mut app);
    let request = |app: &mut App, profile| {
        app.world_mut().resource_mut::<UserSettings>().video.quality.profile = profile;
    };
    request(&mut app, VisualQualityProfile::Ultra);
    crate::shell_host_rendered::settle(&mut app);
    app.world_mut().write_message(ShellCommand::GoTo(ambition_content::provider::AMBITION_GAMEPLAY_ROUTE.into()));
    crate::common::step_until_route_is_active_and_settled(&mut app, ambition_content::provider::AMBITION_GAMEPLAY_ROUTE);
    assert!(!app.world().resource::<GameAssets>().fx.contains(EFFECTS[1].1));
    app.world_mut().resource_mut::<CharacterLoadDemand>().request("perfect_cellular_automaton");

    let prepared = |app: &App, id: AssetId<Image>| {
        app.world().resource::<AppGpuPreparedImages>().is_prepared(id.untyped())
    };
    let selections = |app: &App| EFFECTS.map(|(_, target)| {
        let sheet = app.world().resource::<GameAssets>().fx.get(target)?;
        Some((sheet.resolved_tier, sheet.texture.id()))
    });
    for _ in 0..180 {
        app.update();
        if selections(&app).into_iter().all(|page| page.is_some_and(|(_, id)| prepared(&app, id))) { break; }
    }
    let original = selections(&app).map(Option::unwrap);
    assert!(original.iter().all(|&(tier, id)| tier != TextureResolutionScale::Potato && prepared(&app, id)));
    let pos = app.world_mut().query_filtered::<&BodyKinematics, With<PlayerVisual>>()
        .iter(app.world()).next().expect("the player is in view").pos;
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    let spawn = |app: &mut App, selected: [(TextureResolutionScale, AssetId<Image>); 2]| -> [Entity; 2] {
        for (name, _) in EFFECTS {
            app.world_mut().write_message(VfxInRoom { room: None, vfx: VfxMessage::Effect {
                pos, fx: FxId::new(name), scale: 1.0, pose: FxPose::UPRIGHT,
            }});
        }
        app.update();
        std::array::from_fn(|i| {
            let name = EFFECTS[i].0;
            let (_, image) = selected[i];
            let world = app.world_mut();
            let mut sprites = world.query::<(Entity, &Name, &Sprite, &ViewVisibility)>();
            let label = format!("VFX effect: {name}");
            sprites.iter(world).find_map(|(entity, name, sprite, visible)| {
                (name.as_str() == label && sprite.image.id() == image && visible.get()).then_some(entity)
            }).expect("the effect draws from the selected page")
        })
    };
    let playing = spawn(&mut app, original);
    let paths = EFFECTS.map(|(_, target)| {
        let content = app.world().resource::<SpriteContent>();
        let potato = ambition_platformer2d::sprite_sheet::character::TextureResolutionScale::Potato;
        let (spec, resolved) = fx_sheet_spec(content, target, potato).unwrap();
        assert_eq!(resolved, potato);
        let path = spec.page_images.first().unwrap();
        baked_sheet_rons::current(content).image_path(path).unwrap_or(path).to_owned()
    });
    hold.store(true, Ordering::Relaxed);
    request(&mut app, VisualQualityProfile::Potato);
    let mut decoded = false;
    for _ in 0..180 {
        app.update();
        assert_eq!(selections(&app), original.map(Some));
        let server = app.world().resource::<AssetServer>();
        if paths.iter().all(|path| server.get_handle::<Image>(path.clone()).is_some_and(|handle| {
            assert!(!prepared(&app, handle.id()));
            server.is_loaded_with_dependencies(&handle)
        })) {
            decoded = true;
            break;
        }
    }
    assert!(decoded, "the selected effects did not request the Potato pages");
    hold.store(false, Ordering::Relaxed);
    let mut replaced = None;
    for _ in 0..180 {
        app.update();
        let selected = selections(&app).map(Option::unwrap);
        assert!(selected.iter().all(|&(_, image)| prepared(&app, image)));
        if selected.iter().all(|&(tier, _)| tier == TextureResolutionScale::Potato) {
            replaced = Some(selected);
            break;
        }
    }
    let replacement = replaced.expect("the Potato pages reached the effect renderer");
    let selected_layouts = |app: &App| EFFECTS.map(|(_, target)| {
        app.world().resource::<GameAssets>().fx.get(target).unwrap().layout.id()
    });
    let layouts = selected_layouts(&app);
    ambition_platformer2d::game_assets::reload_fx_sheets_of_targets(
        app.world_mut(), &EFFECTS.map(|(_, target)| target.to_owned()).into_iter().collect(),
    );
    app.update();
    assert_eq!(selections(&app), replacement.map(Some));
    assert!(selected_layouts(&app).into_iter().zip(layouts).all(|(a, b)| a != b));

    let new = spawn(&mut app, replacement);
    for ((old, (_, page)), new) in playing.into_iter().zip(original).zip(new) {
        assert_ne!(old, new);
        assert_eq!(app.world().get::<Sprite>(old).unwrap().image.id(), page);
        assert!(prepared(&app, page));
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    for _ in 0..180 {
        app.update();
        if playing.into_iter().all(|entity| app.world().get_entity(entity).is_err())
            && original.iter().all(|&(_, page)| !prepared(&app, page)) { return; }
    }
    panic!("the old effect pages did not retire after the effects ended");
}
