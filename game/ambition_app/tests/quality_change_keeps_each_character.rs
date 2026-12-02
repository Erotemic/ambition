#![cfg(all(feature = "input", feature = "visible"))]

//! Changing visual quality may change a resident sheet tier, never its character identity.
//! The direct-gameplay fixture requires the primary player token to be resident and to
//! change path, then verifies its character file root is unchanged.

use bevy::asset::AssetServer;
use bevy::prelude::*;

fn boot() -> App {
    // `shell_hosted: false` — DIRECT gameplay, not the launcher.
    let mut app =
        ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, false, crate::common::in_the_sandbox_hub);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));
    app
}

#[test]
#[ignore = "requires a GPU or a software graphics adapter"]
fn a_parts_only_player_waits_for_gpu_upload_and_skips_a_superseded_tier() {
    use ambition_platformer2d::asset_manager::image_stages::AppGpuPreparedImages;
    use ambition_platformer2d::game_shell::ShellCommand;
    use ambition_platformer2d::persistence::settings::{TextureResolutionScale, UserSettings, VisualQualityProfile};
    use ambition_platformer2d::render::rendering::{PlayerVisual, actors::{BoundSpriteQuality, PlayerSpriteCharacter}};
    use ambition_platformer2d::render::rendering::actors::rigged::{RiggedPresentation, RiggedPresentedBy};
    use ambition_platformer2d::sprite_sheet::{character::NO_BAKED_IMAGE, game_assets::GameAssets};
    use bevy::render::render_asset::RenderAssetBytesPerFrame;
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

    let app = crate::shell_host_rendered::rendered_app_with(ambition_app::app::VisibleRenderMode::OffscreenGpu);
    let mut app = crate::local_play_modes::gpu_capture(app, "parts-only-player-quality.png", UVec2::new(960, 540));
    let hold_upload = Arc::new(AtomicBool::new(false));
    let requested_hold = hold_upload.clone();
    app.add_systems(Last,
        (move |mut budget: ResMut<RenderAssetBytesPerFrame>| {
            if requested_hold.load(Ordering::Relaxed) {
                budget.max_bytes = Some(0);
            }
        }).after(ambition_app::host::render_asset_budget::pace_render_asset_uploads),
    );
    crate::shell_host_rendered::settle(&mut app);
    let request = |app: &mut App, profile| {
        app.world_mut().resource_mut::<UserSettings>().video.quality.profile = profile;
    };
    request(&mut app, VisualQualityProfile::Potato);
    app.world_mut().write_message(ShellCommand::GoTo(ambition_content::provider::AMBITION_GAMEPLAY_ROUTE.into()));
    crate::shell_host_rendered::settle(&mut app);
    let player = app.world_mut().query_filtered::<Entity, With<PlayerVisual>>()
        .iter(app.world()).next().expect("the starting player");
    let id = app.world().get::<PlayerSpriteCharacter>(player).unwrap().id.clone();
    let bound = |app: &App| *app.world().get::<BoundSpriteQuality>(player).unwrap();
    let prepared = |app: &App, page: AssetId<Image>| {
        app.world().resource::<AppGpuPreparedImages>().is_prepared(page.untyped())
    };
    let current = |app: &App, tier| {
        let world = app.world();
        let sheet = world.resource::<GameAssets>().characters.sheet(&id).unwrap();
        (sheet.resolved_tier == tier).then(|| {
            assert!(sheet.parts_only());
            assert_eq!(sheet.texture, NO_BAKED_IMAGE);
            sheet.presentation_images().into_iter().cloned().collect::<Vec<_>>()
        })
    };
    let visible = |app: &App| {
        let world = app.world();
        let owner = world.get::<RiggedPresentedBy>(player).expect("the player has a rig owner").owner();
        let rig = world.get::<RiggedPresentation>(owner).unwrap();
        if rig.impostor.is_some() {
            let root = world.get::<Sprite>(player).unwrap();
            assert_ne!(root.image, NO_BAKED_IMAGE);
            assert!(world.get::<ViewVisibility>(player).unwrap().get());
            assert!(prepared(app, root.image.id()));
        } else {
            let mut any = false;
            for &slot in &rig.slots {
                if world.get::<ViewVisibility>(slot).unwrap().get() {
                    let page = &world.get::<Sprite>(slot).unwrap().image;
                    assert!(rig.pages.pages.contains(page));
                    assert!(prepared(app, page.id()), "a visible part uses an unprepared page");
                    any = true;
                }
            }
            assert!(any, "there are no visible parts for the player");
        }
        owner
    };
    let start = bound(&app);
    assert_eq!(start.scale, TextureResolutionScale::Potato);
    let old = visible(&app);
    let original: Vec<_> = current(&app, start.scale).unwrap().iter().map(Handle::id).collect();

    hold_upload.store(true, Ordering::Relaxed);
    request(&mut app, VisualQualityProfile::Ultra);
    let mut waiting_for_decode = false;
    let mut superseded = None;
    for _ in 0..240 {
        app.update();
        assert_eq!(bound(&app), start, "the root moved before Full uploaded");
        assert_eq!(visible(&app), old);
        if let Some(pages) = current(&app, TextureResolutionScale::Full) {
            let server = app.world().resource::<AssetServer>();
            let decoded = pages.iter().all(|page| server.is_loaded_with_dependencies(page));
            assert!(pages.iter().all(|page| !prepared(&app, page.id())));
            if decoded {
                superseded = Some(pages);
                break;
            }
            waiting_for_decode = true;
        }
    }
    assert!(waiting_for_decode, "the trace missed the Full decode wait");
    let superseded = superseded.expect("Full decoded while GPU upload was held");
    for _ in 0..3 {
        app.update();
        assert_eq!(bound(&app), start);
        assert_eq!(visible(&app), old);
        assert!(superseded.iter().all(|page| !prepared(&app, page.id())));
    }

    request(&mut app, VisualQualityProfile::Medium);
    let mut completed = false;
    let mut saw_half = false;
    for _ in 0..240 {
        app.update();
        let stamp = bound(&app);
        let owner = visible(&app);
        if !saw_half && current(&app, TextureResolutionScale::Half).is_some() {
            assert_eq!(stamp, start, "the root moved before the upload hold ended");
            saw_half = true;
            hold_upload.store(false, Ordering::Relaxed);
        }
        if stamp.scale == TextureResolutionScale::Half {
            assert_ne!(owner, old);
            let pages = current(&app, stamp.scale).unwrap();
            assert!(pages.iter().all(|page| prepared(&app, page.id())));
            completed = true;
            break;
        }
        assert_eq!(stamp, start, "the superseded Full sheet reached the player");
        assert_eq!(owner, old);
    }
    assert!(completed, "the replacement Half sheet never reached the player");
    let half = bound(&app);
    let half_owner = visible(&app);
    let superseded_ids: Vec<_> = superseded.iter().map(Handle::id).collect();
    let mut retired_old = false;
    for _ in 0..60 {
        app.update();
        assert_eq!(bound(&app), half);
        assert_eq!(visible(&app), half_owner);
        if original.iter().all(|&page| !prepared(&app, page))
            && superseded_ids.iter().all(|&page| prepared(&app, page)) {
            retired_old = true;
            break;
        }
    }
    assert!(retired_old, "the superseded pages did not complete or the old pages did not retire");
    drop(superseded);
    for _ in 0..60 {
        app.update();
        assert_eq!(bound(&app), half);
        assert_eq!(visible(&app), half_owner);
        if superseded_ids.iter().all(|&page| !prepared(&app, page)) {
            return;
        }
    }
    panic!("the superseded pages are still resident");
}

/// Every resident token and the full sheet PATH it resolves to.
fn resident(app: &App) -> std::collections::BTreeMap<String, String> {
    let world = app.world();
    let Some(assets) =
        world.get_resource::<ambition_platformer2d::sprite_sheet::game_assets::GameAssets>()
    else {
        return Default::default();
    };
    let server = world.resource::<AssetServer>();
    let mut out = std::collections::BTreeMap::new();
    for (token, asset) in assets.characters.resident_sheets() {
        // A realization drawn from parts alone names no baked page: its first
        // part page is the path it resolves to.
        let named = asset.presentation_images().into_iter().next().unwrap_or(&asset.texture);
        if let Some(path) = server.get_path(named) {
            let p = path.path().to_string_lossy().to_string();
            out.insert(token.to_string(), p);
        }
    }
    out
}

#[test]
#[ignore = "requires a GPU or a software graphics adapter"]
fn eureka_gate_keeps_drawable_pages_during_a_quality_change() {
    use ambition_app::app::VisibleRenderMode;
    use ambition_platformer2d::asset_manager::image_stages::AppGpuPreparedImages;
    use ambition_platformer2d::game_shell::ShellCommand;
    use ambition_platformer2d::persistence::settings::{TextureResolutionScale, UserSettings, VisualQualityProfile};
    use ambition_platformer2d::render::rendering::actors::rigged::{RiggedPresentation, RiggedPresentedBy};
    use ambition_platformer2d::render::rendering::gate_portal_visuals::GateRingLitGlyph;
    use ambition_platformer2d::render::rendering::{actors::BoundSpriteQuality, PropVisual};
    use ambition_platformer2d::sprite_sheet::character::CharacterAnimator;
    use ambition_platformer2d::sprite_sheet::game_assets::GameAssets;
    use ambition_platformer2d::world::rooms::{GateNetworkCatalog, GateNetworkState, GatePortalPhase, GatePortalPhases};
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    const KIND: &str = "triangle_gate_ring";
    const ZONE: &str = "eureka_gate_arrival";
    let library = std::env::var_os("AMBITION_EUREKA_TEST_LIBRARY").map(std::path::PathBuf::from);
    let app = crate::shell_host_rendered::rendered_app_in_room_with(VisibleRenderMode::OffscreenGpu, Some("eureka_gate_court"), |app| {
        if let Some(path) = &library {
            ambition_platformer2d::content::libraries::install(
                app.world_mut(), path.parent().unwrap(), &[path.file_name().unwrap().to_string_lossy().into()], None,
            ).expect("install the local Eureka comparison library");
        }
    });
    let mut app = crate::local_play_modes::gpu_capture(app, "eureka-gate-quality.png", UVec2::new(960, 540));
    crate::shell_host_rendered::settle(&mut app);
    app.world_mut().resource_mut::<UserSettings>().video.quality.profile = VisualQualityProfile::Ultra;
    app.world_mut().write_message(ShellCommand::GoTo(ambition_content::provider::AMBITION_GAMEPLAY_ROUTE.into()));
    crate::shell_host_rendered::settle(&mut app);

    let mut rings = app.world_mut().query::<(Entity, &PropVisual)>();
    let ring = rings.iter(app.world()).find(|(_, prop)| prop.kind == KIND).expect("the court ring").0;
    let ready = |app: &App, image: AssetId<Image>| {
        app.world().resource::<AppGpuPreparedImages>().is_prepared(image.untyped())
    };
    let presentation = |world: &World| {
        world.get::<RiggedPresentedBy>(ring).map(RiggedPresentedBy::owner)
    };
    let binding = |app: &App| {
        let world = app.world();
        let tier = world.get::<BoundSpriteQuality>(ring).expect("the gate has a sheet").scale;
        let animator = world.get::<CharacterAnimator>(ring).unwrap();
        let row = animator.spec.row_name(animator.drawn_row().unwrap()).unwrap();
        let expected = library.is_some() && tier == TextureResolutionScale::Full;
        let owner = presentation(world).and_then(|entity| world.get::<RiggedPresentation>(entity));
        assert!(!expected || owner.is_some(), "the Full ring has no part presentation");
        let image = if let Some(owner) = owner {
            assert_eq!(tier, TextureResolutionScale::Full, "the old part presentation survived the tier switch");
            assert!(owner.impostor.is_none());
            let flipbook = &owner.pages.flipbook;
            let draws = flipbook.frame(row, animator.frame).unwrap();
            assert!(!draws.is_empty());
            let mut image = None;
            for (slot, draw) in owner.slots.iter().zip(draws) {
                assert_ne!(world.get::<Visibility>(*slot), Some(&Visibility::Hidden));
                assert!(world.get::<ViewVisibility>(*slot).unwrap().get());
                let sprite = world.get::<Sprite>(*slot).unwrap();
                let part = &flipbook.parts[draw.part as usize];
                assert_eq!(sprite.rect, Some(part.rect.as_rect()), "the part shows a different frame at {row} {}", animator.frame);
                assert_eq!(sprite.image, owner.pages.pages[part.page as usize]);
                assert!(ready(app, sprite.image.id()));
                image = Some(sprite.image.id());
            }
            assert_eq!(owner.slots.len(), draws.len());
            image.unwrap()
        } else {
            world.get::<Sprite>(ring).expect("the ring has a sprite").image.id()
        };
        assert!(ready(app, image), "the gate selected an atlas page before upload");
        (tier, image)
    };
    let pages = |app: &App| {
        app.world().resource::<GameAssets>().characters.props[KIND]
            .presentation_images().into_iter().map(Handle::id).collect::<Vec<_>>()
    };
    let rgba_bytes = |app: &App, ids: &[AssetId<Image>]| {
        let images = app.world().resource::<Assets<Image>>();
        ids.iter().map(|id| {
            let image = images.get(*id).expect("the atlas page has a descriptor");
            u64::from(image.width()) * u64::from(image.height()) * 4
        }).sum::<u64>()
    };
    assert_eq!(binding(&app).0, TextureResolutionScale::Full);
    let original = pages(&app);
    assert!(original.iter().all(|&id| ready(&app, id)));
    let full_bytes = rgba_bytes(&app, &original);

    app.world_mut().resource_scope(|world, mut network: Mut<GateNetworkState>| {
        network.open_link(world.resource::<GateNetworkCatalog>(), ZONE, "orbital_station_gate_arrival").unwrap();
    });
    let phase = |app: &App| app.world().resource::<GatePortalPhases>().phase(ZONE);
    let mut glyphs = Vec::new();
    let mut check_phase = |app: &App| {
        let world = app.world();
        let animator = world.get::<CharacterAnimator>(ring).unwrap();
        let slot = animator.drawn_row().unwrap();
        if let GatePortalPhase::Opening { .. } = phase(app) {
            assert_eq!(animator.spec.row_name(slot), Some("charge"));
            let count = animator.spec.frame_count_at(slot);
            let frame = (phase(app).sequence_progress().unwrap() * count as f32) as usize;
            assert_eq!(animator.frame, frame.min(count - 1));
        } else if phase(app) == GatePortalPhase::On {
            assert_eq!(animator.spec.row_name(slot), Some("idle"));
        }
        let lit: Vec<_> = world.get::<Children>(ring).into_iter().flatten().copied()
            .filter(|&e| world.get::<GateRingLitGlyph>(e).is_some()).collect();
        if glyphs.is_empty() { glyphs = lit; } else { assert_eq!(glyphs, lit); }
        if let Some(&first) = glyphs.first() {
            let root_z = world.get::<GlobalTransform>(ring).unwrap().translation().z;
            let top_of_ring = presentation(world).and_then(|entity| world.get::<RiggedPresentation>(entity))
                .into_iter().flat_map(|owner| &owner.slots)
                .map(|&slot| world.get::<GlobalTransform>(slot).unwrap().translation().z)
                .fold(root_z, f32::max);
            let tier = world.get::<BoundSpriteQuality>(first).unwrap().scale;
            for &glyph in &glyphs {
                assert_eq!(world.get::<BoundSpriteQuality>(glyph).unwrap().scale, tier);
                assert!(ready(app, world.get::<Sprite>(glyph).unwrap().image.id()));
                assert!(world.get::<GlobalTransform>(glyph).unwrap().translation().z > top_of_ring);
            }
            Some(tier)
        } else {
            None
        }
    };
    for _ in 0..80 {
        app.update();
        check_phase(&app);
        binding(&app);
        if matches!(phase(&app), GatePortalPhase::Opening { .. })
            && phase(&app).sequence_progress().unwrap() >= 0.5 { break; }
    }
    let held = phase(&app);
    assert!(matches!(held, GatePortalPhase::Opening { .. }));
    assert!(check_phase(&app).is_some(), "the open link has no lit glyphs");
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));

    let mut previous = original;
    let mut previous_tier = TextureResolutionScale::Full;
    for (profile, target) in [
        (VisualQualityProfile::Potato, TextureResolutionScale::Potato),
        (VisualQualityProfile::Ultra, TextureResolutionScale::Full),
    ] {
        app.world_mut().resource_mut::<UserSettings>().video.quality.profile = profile;
        let mut replaced = false;
        for _ in 0..240 {
            app.update();
            assert_eq!(phase(&app), held);
            let glyph_tier = check_phase(&app);
            let (tier, image) = binding(&app);
            if tier != target {
                assert_eq!(tier, previous_tier);
                assert!(previous.contains(&image));
                continue;
            }
            let replacement = pages(&app);
            assert!(replacement.contains(&image));
            assert!(replacement.iter().all(|&id| ready(&app, id)));
            if glyph_tier == Some(target) && previous.iter().all(|&id| !ready(&app, id)) {
                let bytes = rgba_bytes(&app, &replacement);
                if target == TextureResolutionScale::Potato {
                    assert!(bytes < full_bytes);
                    eprintln!("Eureka gate ring atlas: {full_bytes} bytes at Ultra, {bytes} at Potato");
                } else {
                    assert_eq!(bytes, full_bytes);
                }
                previous = replacement;
                previous_tier = target;
                replaced = true;
                break;
            }
        }
        assert!(replaced, "the ring did not complete its switch to {target:?}");
    }

    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    for _ in 0..80 {
        app.update();
        check_phase(&app);
        binding(&app);
        if phase(&app) == GatePortalPhase::On { return; }
    }
    panic!("the gate did not finish opening");
}

#[test]
fn changing_the_quality_profile_never_changes_which_character_a_token_resolves_to() {
    let mut app = boot();
    for _ in 0..240 {
        app.update();
    }

    // Require the primary player token so the reported character path is actually exercised.
    let worn = {
        let world = app.world_mut();
        let mut q = world.query_filtered::<
            &ambition_platformer2d::characters::actor::CharacterForm,
            With<ambition_platformer2d::platformer::markers::PrimaryPlayer>,
        >();
        q.iter(world).next().map(|w| w.0.as_str().to_owned())
    }
    .expect("a direct gameplay boot has a PrimaryPlayer wearing a character");

    let before = resident(&app);
    assert!(
        before.contains_key(&worn) || before.keys().any(|t| t.eq_ignore_ascii_case(&worn)),
        "the player wears `{worn}`, which is not among the {} resident token(s), \
         so this test would not cover the case Jon reported. Resident: {:?}",
        before.len(),
        before.keys().take(10).collect::<Vec<_>>(),
    );
    // An empty residency table would make the transition check vacuous.
    assert!(
        !before.is_empty(),
        "no character sheets are resident after boot, so this test would pass \
         over an empty transition"
    );

    {
        let mut settings =
            app.world_mut()
                .resource_mut::<ambition_platformer2d::persistence::settings::UserSettings>();
        settings.video.quality.profile =
            ambition_platformer2d::persistence::settings::VisualQualityProfile::Potato;
    }
    for _ in 0..240 {
        app.update();
    }

    let after = resident(&app);

    // Prove the quality transition changed resolved assets before checking
    // identity, because stable file roots alone cannot show the transition ran.
    let moved: Vec<&String> = before
        .iter()
        .filter(|(token, path)| after.get(*token).is_some_and(|now| now != *path))
        .map(|(token, _)| token)
        .collect();
    assert!(
        !moved.is_empty(),
        "no resident token changed its sheet PATH across the quality change, so \
         the transition did not happen and the identity check below would pass \
         over nothing. {} tokens resident.",
        before.len(),
    );
    // The primary player token itself must have moved tiers before checking identity.
    assert!(
        moved.iter().any(|t| t.eq_ignore_ascii_case(&worn)),
        "the player wears `{worn}`, whose sheet did NOT move across the quality \
         change — so the identity assertion below never examines the reported \
         character. {} other token(s) did move: {:?}",
        moved.len(),
        moved.iter().take(8).collect::<Vec<_>>(),
    );

    let file_root = |p: &str| p.rsplit('/').next().unwrap_or(p).to_string();
    let swapped: Vec<String> = before
        .iter()
        .filter_map(|(token, path)| {
            after
                .get(token)
                .filter(|now| file_root(now) != file_root(path))
                .map(|now| format!("  {token}: {path} -> {now}"))
        })
        .collect();
    // FALSIFIED, not assumed: swapping this comparator to full PATHS reports
    // 18 tokens moving `sprites/x.png -> sprites_potato/x.png` — the correct
    // transition — which proves both that the machinery detects a change and
    // that the message names the right thing.
    assert!(
        swapped.is_empty(),
        "a quality change re-pointed {} resident token(s) at a DIFFERENT \
         character's sheet file:\n{}\n\nA tier change may move `sprites/x.png` \
         to `sprites_0_5x/x.png`; it may never change `x`.",
        swapped.len(),
        swapped.join("\n"),
    );
}

/// The ROUND TRIP (asset open work 6): Full → Potato → Full converges back to
/// the sheets the session started with, the worn character's pages are LOADED
/// at the end of each leg (real decode, not a table entry), and no character
/// page is left resident without a realization owning it — a tier swap that
/// leaked the old tier's pages would show here as pages nobody owns.
#[test]
fn a_quality_round_trip_converges_back_with_every_page_loaded_and_nothing_orphaned() {
    use ambition_platformer2d::persistence::settings::{UserSettings, VisualQualityProfile};
    use ambition_platformer2d::sprite_sheet::game_assets::GameAssets;

    let mut app = boot();
    for _ in 0..240 {
        app.update();
    }
    let worn = {
        let world = app.world_mut();
        let mut q = world.query_filtered::<
            &ambition_platformer2d::characters::actor::CharacterForm,
            With<ambition_platformer2d::platformer::markers::PrimaryPlayer>,
        >();
        q.iter(world).next().map(|w| w.0.as_str().to_owned())
    }
    .expect("a direct gameplay boot has a PrimaryPlayer wearing a character");
    let original_profile = app
        .world()
        .resource::<UserSettings>()
        .video
        .quality
        .profile;
    assert_ne!(
        original_profile,
        VisualQualityProfile::Potato,
        "premise: the round trip needs two different tiers"
    );

    // Step until the table is quiet AND every page of the worn sheet is loaded,
    // so a leg is judged on decoded pixels rather than on a fresh table entry.
    let settle = |app: &mut App| {
        let mut quiet = 0;
        let mut last = resident(app);
        for _ in 0..1200 {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(2));
            let now = resident(app);
            let pages_loaded = {
                let assets = app.world().resource::<GameAssets>();
                let server = app.world().resource::<AssetServer>();
                assets.characters.sheet(&worn).is_some_and(|sheet| {
                    if sheet.parts_only() {
                        return sheet
                            .presentation_images()
                            .into_iter()
                            .all(|page| server.is_loaded_with_dependencies(page.id()));
                    }
                    sheet
                        .pages
                        .iter()
                        .all(|page| server.is_loaded_with_dependencies(page.texture.id()))
                })
            };
            if now == last && pages_loaded {
                quiet += 1;
                if quiet >= 30 {
                    return now;
                }
            } else {
                quiet = 0;
                last = now;
            }
        }
        panic!("the residency table never settled with the worn sheet's pages loaded");
    };
    let orphans = crate::common::orphan_character_pages;

    let at_start = settle(&mut app);
    assert!(at_start.contains_key(&worn), "premise: `{worn}` is resident");

    app.world_mut()
        .resource_mut::<UserSettings>()
        .video
        .quality
        .profile = VisualQualityProfile::Potato;
    let at_potato = settle(&mut app);
    assert_ne!(
        at_potato.get(&worn),
        at_start.get(&worn),
        "premise: Potato moved the worn sheet's path"
    );
    let leaked = orphans(&app);
    assert!(
        leaked.is_empty(),
        "after the drop to Potato, {} character page(s) are resident with no realization: {:?}",
        leaked.len(),
        leaked.iter().take(5).collect::<Vec<_>>()
    );

    app.world_mut()
        .resource_mut::<UserSettings>()
        .video
        .quality
        .profile = original_profile;
    let back = settle(&mut app);
    assert_eq!(
        back.get(&worn),
        at_start.get(&worn),
        "the worn sheet did not come back to its original path after the round trip"
    );
    let drifted: Vec<String> = at_start
        .iter()
        .filter(|(token, path)| back.get(*token).is_some_and(|now| now != *path))
        .map(|(token, path)| format!("{token}: {path} -> {}", back[token]))
        .collect();
    assert!(
        drifted.is_empty(),
        "{} token(s) resolve to a different sheet after the round trip than before it: {:?}",
        drifted.len(),
        drifted.iter().take(8).collect::<Vec<_>>()
    );
    let leaked = orphans(&app);
    assert!(
        leaked.is_empty(),
        "after the return to {original_profile:?}, {} character page(s) are resident with no \
         realization: {:?}",
        leaked.len(),
        leaked.iter().take(5).collect::<Vec<_>>()
    );
}
