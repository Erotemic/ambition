use super::*;

const FIXTURE: &str = r#"(
    schema_version: 1,
    target: "fixture",
    pages: ["fixture_parts.png"],
    frame_size: (20, 30),
    feet_pixel: (10.0, 29.0),
    parts: [
        (name: "a", page: 0, rect: (0, 0, 4, 5), pivot: (2.0, 2.5)),
        (name: "b", page: 0, rect: (5, 0, 3, 3), pivot: (0.0, 0.0)),
    ],
    clips: {
        "idle": (frame_duration_s: 0.1, frames: [
            [(part: 0, at: (-1.0, -20.0), rotation: 0.5, scale: (1.0, 0.9))],
            [(part: 1, at: (0.0, -2.0), rotation: 0.0, scale: (1.0, 1.0)),
             (part: 0, at: (-1.0, -21.0), rotation: 0.0, scale: (1.0, 1.0))],
        ]),
    },
)"#;

#[test]
fn replacing_a_full_table_with_a_quality_table_retires_its_landmarks() {
    use crate::baked_part_flipbooks::BakedPartFlipbook;
    use crate::baked_sheet_rons::{publish_sheet_generation, SheetTexts};

    let tracked = TURNING_BAR.replace("tracks: [\"bar\"]", "tracks: [\"near_hand\"]");
    let mut content = crate::SpriteContent::from_texts(SheetTexts {
        part_flipbooks: vec![("bar", BakedPartFlipbook::Ron(Arc::from(tracked)), "bar_parts.ron")],
        ..Default::default()
    }).unwrap();
    let retained = content.clone();
    assert_eq!(crate::baked_landmarks::landmarks(&content).len(), 1);
    publish_sheet_generation(&mut content, SheetTexts {
        part_flipbooks: vec![("bar.0_5x", BakedPartFlipbook::Ron(Arc::from(TURNING_BAR)), "bar_half_parts.ron")],
        ..Default::default()
    }).unwrap();
    assert!(crate::baked_landmarks::landmarks(&content).is_empty());
    assert_eq!(crate::baked_landmarks::landmarks(&retained).len(), 1);
}

#[test]
fn a_quality_realization_uses_the_admitted_table_after_its_source_is_gone() {
    use crate::baked_part_flipbooks::BakedPartFlipbook;

    let root = std::env::temp_dir().join(format!("ambition_retained_tier_{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("fixture_parts.ron");
    let tier = FIXTURE.replace("schema_version: 1,", "schema_version: 1, texel_scale: 0.5,");
    std::fs::write(&path, tier).unwrap();
    let path = crate::published_tree::kept(path.to_string_lossy());
    let content = crate::SpriteContent::from_texts(crate::baked_sheet_rons::SheetTexts {
        part_flipbooks: vec![
            ("fixture", BakedPartFlipbook::Ron(Arc::from(FIXTURE)), "fixture_parts.ron"),
            ("fixture.0_5x", BakedPartFlipbook::File(path), path),
        ],
        ..Default::default()
    }).unwrap();
    std::fs::remove_dir_all(&root).unwrap();

    let full = RiggedSpriteAsset::baked(&content, "fixture").unwrap();
    let half = full.for_tier(&content, ambition_persistence::settings::TextureResolutionScale::Half)
        .unwrap().expect("the admitted table does not need its source file");
    assert_eq!(half.texel_scale, 0.5);
    assert_eq!(half.parts[0].size, full.parts[0].size);
}

#[test]
fn a_tier_rejects_swapped_parts_with_the_same_part_count() {
    use ambition_persistence::settings::TextureResolutionScale;
    use crate::baked_part_flipbooks::BakedPartFlipbook;

    let mut tier = ambition_sprite_part_format::read_ron(FIXTURE).unwrap();
    tier.parts.swap(0, 1);
    tier.clips.clear();
    tier.texel_scale = 0.5;
    let tier = ron::ser::to_string(&tier).unwrap();
    let content = crate::SpriteContent::from_texts(crate::baked_sheet_rons::SheetTexts {
        part_flipbooks: vec![
            ("fixture", BakedPartFlipbook::Ron(Arc::from(FIXTURE)), "fixture_parts.ron"),
            ("fixture.0_5x", BakedPartFlipbook::Ron(Arc::from(tier)), "fixture_half_parts.ron"),
        ],
        ..Default::default()
    }).unwrap();
    let full = RiggedSpriteAsset::baked(&content, "fixture").unwrap();
    assert_eq!(full.for_tier(&content, TextureResolutionScale::Half), Some(Err(
        RiggedSpriteError::TierPartMismatch { tier: "0_5x", part: 0, found: "b".into(), expected: "a".into() },
    )));
}

#[test]
fn a_published_flipbook_keeps_its_draw_order_and_holds_its_last_frame() {
    let asset = RiggedSpriteAsset::from_published_ron(FIXTURE).expect("the fixture parses");
    assert_eq!(asset.max_draws(), 2);
    assert_eq!(asset.draw_count(), 3);
    assert_eq!(asset.parts[0].rect, URect::new(0, 0, 4, 5));
    let second = asset.frame("idle", 1).unwrap();
    assert_eq!(second.iter().map(|d| d.part).collect::<Vec<_>>(), vec![1, 0]);
    assert_eq!(asset.frame("idle", 9), Some(second), "past the end holds the last frame");
    assert_eq!(asset.frame("walk", 0), None);
}

#[test]
fn a_flipbook_that_names_what_it_does_not_have_is_refused() {
    let bad_part = FIXTURE.replace("(part: 1,", "(part: 7,");
    assert!(matches!(
        RiggedSpriteAsset::from_published_ron(&bad_part),
        Err(RiggedSpriteError::MissingPart { part: 7, .. })
    ));
    let bad_page = FIXTURE.replace("page: 0, rect: (5", "page: 3, rect: (5");
    assert!(matches!(
        RiggedSpriteAsset::from_published_ron(&bad_page),
        Err(RiggedSpriteError::MissingPage { part: 1, page: 3 })
    ));
    let unknown = PART_FLIPBOOK_SCHEMA_VERSION + 1;
    let future = FIXTURE.replace("schema_version: 1", &format!("schema_version: {unknown}"));
    assert!(matches!(
        RiggedSpriteAsset::from_published_ron(&future),
        Err(RiggedSpriteError::Schema { found }) if found == unknown
    ));
}

/// A hybrid states each row of its sheet as a part clip or a baked clip, and
/// a row it states as neither, or as both, is refused.
#[test]
fn a_hybrid_states_each_row_as_parts_or_baked() {
    let hybrid = FIXTURE.replace("    },\n)", "    },\n    baked_clips: [\"transform\"],\n)");
    assert_ne!(hybrid, FIXTURE, "the fixture edit did not apply");
    let asset = RiggedSpriteAsset::from_published_ron(&hybrid).expect("the hybrid parses");
    assert_eq!(asset.realization("idle"), Some(ClipRealization::Parts));
    assert_eq!(asset.realization("transform"), Some(ClipRealization::Baked));
    assert_eq!(asset.realization("walk"), None);
    assert_eq!(asset.frame("transform", 0), None, "a baked clip has no draws");
    assert_eq!(asset.check_rows(["idle", "transform"]), Ok(()));
    assert_eq!(
        asset.check_rows(["idle", "transform", "walk"]),
        Err(RiggedSpriteError::Unrealized("walk".to_owned()))
    );
    assert_eq!(
        asset.check_rows(["idle"]),
        Err(RiggedSpriteError::UnknownRow("transform".to_owned()))
    );
    let both = FIXTURE.replace("    },\n)", "    },\n    baked_clips: [\"idle\"],\n)");
    assert_eq!(
        RiggedSpriteAsset::from_published_ron(&both),
        Err(RiggedSpriteError::TwoRealizations("idle".to_owned()))
    );
}

#[test]
fn a_draw_record_fits_the_planned_budget() {
    assert!(std::mem::size_of::<PartDraw>() <= 32);
}

/// A pirate's flipbook realizes the rows of its baked sheet: the same row
/// names, the same frame counts, the same frame size.
#[test]
fn the_pirate_flipbooks_realize_the_rows_of_their_sheets() {
    let content = &crate::test_support::shared_sprites();
    for target in [
        "pirate_admiral",
        "pirate_lookout",
        "pirate_navigator",
        "pirate_quartermaster",
        "pirate_raider",
    ] {
        let asset = RiggedSpriteAsset::baked(&content, target)
            .unwrap_or_else(|| panic!("`{target}` publishes no part flipbook: run scripts/regen/sprites.sh"));
        let record = crate::character::sheets::record_for_sheet_key(&content, target).expect("a baked sheet");
        let rows: Vec<(&str, usize)> = record
            .rows
            .iter()
            .map(|row| (row.animation.as_str(), row.frame_count as usize))
            .collect();
        let mut clips: Vec<(&str, usize)> = asset
            .clip_names()
            .map(|name| (name, asset.clip(name).unwrap().frame_count()))
            .collect();
        let mut expected = rows.clone();
        clips.sort();
        expected.sort();
        assert_eq!(clips, expected, "`{target}`");
        asset
            .check_rows(rows.iter().map(|(row, _)| *row))
            .unwrap_or_else(|error| panic!("`{target}` {error}"));
        assert_eq!(asset.baked_clip_names().count(), 0, "`{target}` is drawn from parts in every row");
        assert_eq!(
            asset.frame_size,
            UVec2::new(record.frame_width, record.frame_height),
            "`{target}`"
        );
    }
}

/// EVERY published flipbook is one the game can realize: its clips are rows
/// of the sheet published beside it, when it has one (the realization refuses another, a panic
/// in the hall of characters: `robot` named a clip `air_back` its embedded
/// sheet did not have, 2026-10-03), and every quality tier's table is this
/// flipbook's. A sheet and its flipbook are written by one publish; this is
/// the census that they shipped together.
#[test]
fn every_published_flipbook_realizes_its_sheet_at_every_tier() {
    let content = &crate::test_support::shared_sprites();
    use ambition_persistence::settings::TextureResolutionScale;
    let targets: Vec<&str> = crate::baked_part_flipbooks::baked_part_flipbook_targets(&content).collect();
    let mut failures = Vec::new();
    for target in &targets {
        let asset = RiggedSpriteAsset::baked(&content, target).expect("listed");
        // A flipbook drawn wholly from parts (the startup card's close-ups)
        // is realized with no sheet beside it; one that bakes any clip needs
        // the sheet it bakes from.
        match crate::character::sheets::record_for_sheet_key(&content, target) {
            Some(record) => {
                if let Err(error) = asset.check_rows(record.rows.iter().map(|row| row.animation.as_str())) {
                    failures.push(format!("`{target}` {error}"));
                }
            }
            None if asset.baked_clip_names().count() > 0 => {
                failures.push(format!("`{target}`: bakes clips and has no published sheet"));
                continue;
            }
            None => {}
        }
        for tier in [TextureResolutionScale::Half, TextureResolutionScale::Quarter, TextureResolutionScale::Potato] {
            if let Some(Err(error)) = asset.for_tier(&content, tier) {
                failures.push(format!("`{target}` at {tier:?}: {error}"));
            }
        }
    }
    // ⛔ Premise: the census has a population (an unpublished checkout has none).
    assert!(targets.len() >= 100, "only {} published flipbooks: run scripts/regen/sprites.sh", targets.len());
    assert!(failures.is_empty(), "{} flipbook(s) the game would refuse:\n{}", failures.len(), failures.join("\n"));
}

/// PVS-1: the frame correspondence index answers what a scan of the frame
/// answers. Over every frame of every published flipbook and every track, the
/// indexed first draw of a track is the first draw a scan finds, and a track
/// the frame does not draw is absent.
#[test]
fn the_correspondence_index_finds_the_draw_a_scan_finds() {
    let content = &crate::test_support::shared_sprites();
    let targets: Vec<&str> = crate::baked_part_flipbooks::baked_part_flipbook_targets(&content).collect();
    let mut frames = 0;
    for target in &targets {
        let asset = RiggedSpriteAsset::baked(&content, target).expect("listed");
        for row in asset.clip_names().map(str::to_owned).collect::<Vec<_>>() {
            for index in 0..asset.clip(&row).unwrap().frame_count() {
                let span = asset.frame_span(&row, index).unwrap();
                let frame = asset.frame(&row, index).unwrap();
                for track in 0..asset.tracks().len() as u16 {
                    let scanned = frame.iter().position(|draw| draw.track == Some(track));
                    assert_eq!(asset.first_on_track(span, track), scanned, "`{target}` {row}[{index}] track {track}");
                }
                frames += 1;
            }
        }
    }
    assert!(frames >= 1000, "premise: a population of frames ({frames})");
}

/// The road a flipbook is drawn by is the publish's measured verdict: absent
/// means parts; `realize: baked` (parts costlier than the sheet) is read back.
#[test]
fn a_flipbook_states_the_road_it_is_drawn_by() {
    let content = &crate::test_support::shared_sprites();
    // Since PART-FIRST (2026-11-18) the cost rule realizes no published
    // character baked, so the census asks only for the parts road; the baked
    // road is read back from the record below.
    let parts = crate::baked_part_flipbooks::baked_part_flipbook_targets(&content)
        .filter_map(|target| RiggedSpriteAsset::baked(&content, target))
        .filter(|asset| asset.realize == Realize::Parts)
        .count();
    assert!(parts > 0, "the parts road is published: {parts} flipbooks");
    let text = crate::baked_part_flipbooks::published_ron_on_build_host(&content, "director").expect("published");
    let baked = text.replacen("    placement:", "    realize: baked,\n    placement:", 1);
    assert_eq!(RiggedSpriteAsset::from_published_ron(&baked).unwrap().realize, Realize::Baked);
    assert_eq!(RiggedSpriteAsset::from_published_ron(&text).unwrap().realize, Realize::Parts);
}

/// A tier draws the same parts at the same size from its own smaller rects.
#[test]
fn a_tier_keeps_every_part_size_and_samples_its_own_rects() {
    let content = &crate::test_support::shared_sprites();
    use ambition_persistence::settings::TextureResolutionScale;
    let full = RiggedSpriteAsset::baked(&content, "pirate_raider").expect("a published flipbook");
    for tier in [TextureResolutionScale::Half, TextureResolutionScale::Quarter, TextureResolutionScale::Potato] {
        let tiered = full
            .for_tier(&content, tier)
            .unwrap_or_else(|| panic!("no {tier:?} table: run generate_visual_quality_variants.py"))
            .expect("the tier table is this flipbook's");
        assert!(tiered.texel_scale < 1.0, "{tier:?}");
        assert_eq!(tiered.draw_count(), full.draw_count());
        for (part, full_part) in tiered.parts.iter().zip(&full.parts) {
            assert_eq!((part.size, part.pivot), (full_part.size, full_part.pivot));
            let expected = full_part.size * tiered.texel_scale;
            let got = part.rect.size().as_vec2();
            assert!(
                (got - expected.round().max(Vec2::ONE)).abs().max_element() <= 1.0,
                "{tier:?}: a {:?} part has a {got:?} rect",
                full_part.size
            );
        }
    }
    assert_eq!(full.for_tier(&content, TextureResolutionScale::Full).unwrap().unwrap(), full);
}

/// Mary-O is drawn entirely from parts
/// (`docs/systems/rigged-sprites.md`): every row of every
/// form, the transition clips with their effects among them, is a part clip
/// with the sheet's frame count, at every tier.
#[test]
fn mary_os_flipbooks_draw_every_row_from_parts() {
    let content = &crate::test_support::shared_sprites();
    use ambition_persistence::settings::TextureResolutionScale;
    for target in ["mary_o_v2", "mary_o_v2_tall", "mary_o_v2_fire"] {
        let asset = RiggedSpriteAsset::baked(&content, target).unwrap_or_else(|| {
            panic!("`{target}` publishes no part flipbook: run scripts/regen/sprites.sh --target {target}")
        });
        let record = crate::character::sheets::record_for_sheet_key(&content, target).expect("a baked sheet");
        assert!(!record.rows.is_empty(), "`{target}` sheet has no rows");
        asset
            .check_rows(record.rows.iter().map(|row| row.animation.as_str()))
            .unwrap_or_else(|error| panic!("`{target}` {error}"));
        assert_eq!(asset.baked_clip_names().count(), 0, "`{target}` still leaves rows baked");
        // Her locomotion loops tween; transitions and one-frame rows step (D3).
        for row in &record.rows {
            let expected = if ["walk", "crouch_walk", "climb", "swim"].contains(&row.animation.as_str()) {
                ClipTween::Linear
            } else {
                ClipTween::Step
            };
            assert_eq!(asset.clip(&row.animation).unwrap().tween, expected, "`{target}` `{}`", row.animation);
        }
        for row in &record.rows {
            assert_eq!(
                asset.realization(&row.animation),
                Some(ClipRealization::Parts),
                "`{target}` `{}`",
                row.animation
            );
            assert_eq!(
                asset.clip(&row.animation).unwrap().frame_count(),
                row.frame_count as usize,
                "`{target}` `{}`",
                row.animation
            );
        }
        for tier in [
            TextureResolutionScale::Half,
            TextureResolutionScale::Quarter,
            TextureResolutionScale::Potato,
        ] {
            let tiered = asset
                .for_tier(&content, tier)
                .unwrap_or_else(|| panic!("`{target}` has no {tier:?} table"))
                .unwrap_or_else(|error| panic!("`{target}` {tier:?} {error}"));
            for row in &record.rows {
                assert_eq!(
                    tiered.realization(&row.animation),
                    Some(ClipRealization::Parts),
                    "`{target}` {tier:?} `{}`",
                    row.animation
                );
            }
        }
    }
}

/// The flipbooks are on unless the environment turns them off (Jon's
/// go-ahead, 2026-10-01): unset is on, and only an off word refuses them.
#[test]
fn the_flipbooks_are_on_unless_the_environment_turns_them_off() {
    let admits = |value: Option<&str>| RiggedSpriteAdmission::from_setting(value).admit;
    assert_eq!(
        [None, Some("1"), Some("on"), Some(""), Some("0"), Some(" Off "), Some("false"), Some("no")].map(admits),
        [true, true, true, true, false, false, false, false],
        "admitted for: unset, 1, on, empty, 0, Off, false, no"
    );
    assert_eq!(RiggedSpriteAdmission::default(), RiggedSpriteAdmission::ADMIT);
}

/// Schema 2's tween rule (`RiggedSpriteAsset::tween_into`): a tracked draw
/// with the same part in the next frame moves linearly and turns the shorter
/// way; a draw whose part changes to another picture, or that has no track,
/// holds, and one whose part is the same picture redrawn (a part of its size,
/// at its angle and scale, a step no longer than itself) moves, keeping its
/// own part; a longer step is a cut and holds; a clip that steps is
/// the frame itself; the last frame tweens to the first.
#[test]
fn a_tweened_clip_moves_each_track_to_its_next_place() {
    let text = r#"(
        schema_version: 2,
        target: "toy",
        pages: ["toy_parts.png"],
        frame_size: (64, 64),
        feet_pixel: (32.0, 60.0),
        parts: [
            (name: "a", page: 0, rect: (0, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "b", page: 0, rect: (4, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "c", page: 0, rect: (8, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "d", page: 0, rect: (12, 0, 6, 4), pivot: (3.0, 2.0)),
        ],
        tracks: ["arm", "head", "foot", "hand", "bubble"],
        clips: {
            "walk": (frame_duration_s: 0.1, tween: Linear, frames: [
                [(part: 0, at: (0.0, 0.0), rotation: 3.0, scale: (1.0, 1.0), track: 0),
                 (part: 1, at: (5.0, 5.0), rotation: 0.0, scale: (1.0, 1.0), track: 1),
                 (part: 2, at: (7.0, 7.0), rotation: 0.0, scale: (1.0, 1.0)),
                 (part: 1, at: (20.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 2),
                 (part: 1, at: (30.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 3),
                 (part: 1, at: (40.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 4)],
                [(part: 0, at: (10.0, -4.0), rotation: -3.0, scale: (1.0, 1.0), track: 0),
                 (part: 3, at: (9.0, 9.0), rotation: 0.0, scale: (1.0, 1.0), track: 1),
                 (part: 2, at: (24.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 2),
                 (part: 2, at: (34.0, 0.0), rotation: 0.0, scale: (1.0, -1.0), track: 3),
                 (part: 2, at: (40.0, 9.0), rotation: 0.0, scale: (1.0, 1.0), track: 4)],
            ]),
            "idle": (frame_duration_s: 0.1, frames: [
                [(part: 0, at: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 0)],
                [(part: 0, at: (4.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 0)],
            ]),
        },
    )"#;
    let asset = RiggedSpriteAsset::from_published_ron(text).expect("a schema-2 flipbook");
    let mut out = Vec::new();
    asset.tween_into("walk", 0, 0.5, &mut out).unwrap();
    assert_eq!(out[0].at, Vec2::new(5.0, -2.0));
    // 3.0 to -3.0 is 0.28 rad the short way, through pi; not 6 rad back.
    let turned = 3.0 + (std::f32::consts::TAU - 6.0) * 0.5;
    assert!((out[0].rotation - turned).abs() < 1.0e-5, "{}", out[0].rotation);
    assert_eq!(out[1].at, Vec2::new(5.0, 5.0), "a track whose part changes to another size holds");
    assert_eq!((out[3].at, out[3].part), (Vec2::new(22.0, 0.0), 1), "the same picture redrawn moves, as its own part");
    assert_eq!(out[4].at, Vec2::new(30.0, 0.0), "a part change that flips holds");
    assert_eq!(out[5].at, Vec2::new(40.0, 0.0), "a redrawn picture further than its own size away is a cut and holds");
    assert_eq!(out[2].at, Vec2::new(7.0, 7.0), "an untracked draw holds");
    asset.tween_into("walk", 1, 0.5, &mut out).unwrap();
    assert_eq!(out[0].at, Vec2::new(5.0, -2.0), "the last frame tweens to the first");
    asset.tween_into("idle", 0, 0.5, &mut out).unwrap();
    assert_eq!(out[0].at, Vec2::ZERO, "a clip that steps holds its frame");
    assert_eq!(asset.clip("idle").unwrap().tween, ClipTween::Step);
}

/// A wound track shows as much as the body is hurt: none whole, all of it
/// spent, and the rest of the body as it was (Jon, 2026-10-29: the Inugami's
/// eyes "should get redder and more bloodshot as damage against them
/// increases").
#[test]
fn a_wound_shows_as_much_as_the_body_is_hurt() {
    let text = r#"(
        schema_version: 2,
        target: "toy",
        pages: ["toy_parts.png"],
        frame_size: (64, 64),
        feet_pixel: (32.0, 60.0),
        parts: [
            (name: "a", page: 0, rect: (0, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "b", page: 0, rect: (4, 0, 4, 4), pivot: (2.0, 2.0)),
        ],
        tracks: ["eyes", "eyes_wounded"],
        clips: {
            "idle": (frame_duration_s: 0.1, frames: [
                [(part: 0, at: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 0),
                 (part: 1, at: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 1, opacity: 0.0)],
            ]),
        },
    )"#;
    let asset = RiggedSpriteAsset::from_published_ron(&text.replace("schema_version: 2", "schema_version: 3")).expect("a schema-3 flipbook");
    assert_eq!(asset.frame("idle", 0).unwrap()[1].opacity(), 0.0, "control: the wound is published at no opacity");
    for (wounds, shown) in [(0.0, 0.0), (0.4, 0.4), (1.0, 1.0)] {
        let mut out = asset.frame("idle", 0).unwrap().to_vec();
        asset.wounded_by(wounds, &mut out);
        assert_eq!(out[0].opacity(), 1.0, "the eyes themselves are as painted at {wounds}");
        assert!((out[1].opacity() - shown).abs() < 1.0 / 255.0, "hurt {wounds}, its wound shows {}", out[1].opacity());
    }
    assert!(is_wound_track("eyes_wounded") && !is_wound_track("eyes") && !is_wound_track("wound_up"));
}

/// A schema-1 file still reads: untracked clips that step.
#[test]
fn a_schema_one_flipbook_reads_as_untracked_steps() {
    let text = r#"(schema_version: 1, target: "toy", pages: ["p.png"], frame_size: (8, 8), feet_pixel: (4.0, 8.0),
        parts: [(name: "a", page: 0, rect: (0, 0, 2, 2), pivot: (1.0, 1.0))],
        clips: {"idle": (frame_duration_s: 0.1, frames: [[(part: 0, at: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0))]])})"#;
    let asset = RiggedSpriteAsset::from_published_ron(text).expect("a schema-1 flipbook");
    assert_eq!(asset.clip("idle").unwrap().tween, ClipTween::Step);
    assert_eq!(asset.frame("idle", 0).unwrap()[0].track, None);
    let bad = text.replace("scale: (1.0, 1.0))", "scale: (1.0, 1.0), track: 3)");
    assert!(matches!(
        RiggedSpriteAsset::from_published_ron(&bad),
        Err(RiggedSpriteError::MissingTrack { track: 3, .. })
    ));
}

/// Schema 3: the placement rule, a draw's own opacity, and the opacity of a
/// frame that fades as one picture. An in-between moves a draw's opacity with
/// its place; the frame opacity is the current frame's. An older file is
/// snapped and opaque.
#[test]
fn a_schema_three_flipbook_carries_its_placement_and_opacities() {
    let text = r#"(schema_version: 3, target: "toy", pages: ["p.png"], frame_size: (8, 8), feet_pixel: (4.0, 8.0),
        placement: Continuous,
        parts: [(name: "a", page: 0, rect: (0, 0, 2, 2), pivot: (1.0, 1.0))],
        tracks: ["blade"],
        clips: {
            "swing": (frame_duration_s: 0.1, tween: Linear, frames: [
                [(part: 0, at: (0.5, 0.25), rotation: 0.0, scale: (-1.0, 1.0), track: 0, opacity: 0.2)],
                [(part: 0, at: (1.5, 0.25), rotation: 0.0, scale: (-1.0, 1.0), track: 0)],
            ]),
            "death": (frame_duration_s: 0.1, frame_opacity: [1.0, 0.5], frames: [
                [(part: 0, at: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0))],
                [(part: 0, at: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0))],
            ]),
        })"#;
    let asset = RiggedSpriteAsset::from_published_ron(text).expect("a schema-3 flipbook");
    assert_eq!(asset.placement, RigPlacement::Continuous);
    let swing = asset.frame("swing", 0).unwrap()[0];
    assert_eq!((swing.opacity(), swing.scale), (0.2, Vec2::new(-1.0, 1.0)));
    assert_eq!(asset.frame("swing", 1).unwrap()[0].opacity(), 1.0, "an absent opacity is opaque");
    let mut out = Vec::new();
    asset.tween_into("swing", 0, 0.5, &mut out).unwrap();
    assert!((out[0].opacity() - 0.6).abs() < 1.0 / 255.0, "{}", out[0].opacity());
    assert_eq!(out[0].at, Vec2::new(1.0, 0.25));
    assert_eq!(asset.frame_opacity("death", 1), 0.5);
    assert_eq!(asset.frame_opacity("death", 9), 0.5, "past the end holds the last frame");
    assert_eq!(asset.frame_opacity("swing", 0), 1.0);
    let short = text.replace("frame_opacity: [1.0, 0.5]", "frame_opacity: [0.5]");
    assert!(matches!(
        RiggedSpriteAsset::from_published_ron(&short),
        Err(RiggedSpriteError::FrameOpacityCount { opacities: 1, frames: 2, .. })
    ));
    let older = RiggedSpriteAsset::from_published_ron(FIXTURE).expect("a schema-1 flipbook");
    assert_eq!(older.placement, RigPlacement::Snapped);
    assert_eq!(older.frame("idle", 0).unwrap()[0].opacity(), 1.0);
}


/// A draw's tint (a back limb drawn as its front limb, darker) is read from
/// the table, absent is as painted, and it moves linearly in a tween.
#[test]
fn a_draw_tint_is_read_and_tweened() {
    let ron = FIXTURE
        .replace("schema_version: 1", "schema_version: 3")
        .replace(
            "[(part: 0, at: (-1.0, -20.0), rotation: 0.5, scale: (1.0, 0.9))]",
            "[(part: 0, at: (-1.0, -20.0), rotation: 0.5, scale: (1.0, 0.9), tint: (0.8, 0.6, 0.4))]",
        );
    let asset = RiggedSpriteAsset::from_published_ron(&ron).expect("a tinted draw parses");
    let tinted = asset.frame("idle", 0).unwrap()[0];
    assert!((tinted.tint() - Vec3::new(0.8, 0.6, 0.4)).abs().max_element() < 1.0 / 255.0, "{:?}", tinted.tint());
    assert_eq!(asset.frame("idle", 1).unwrap()[1].tint(), Vec3::ONE, "an absent tint draws as painted");
}

/// A build with no source tree decodes each table from the bincode `build.rs`
/// wrote; that must be the flipbook its RON is. Every table, every tier: a
/// field the bincode lost fails here.
///
/// A development build embeds no bincode, so it encodes each table as
/// `build.rs` does (`sprite_tree::read_part_flipbook`, then bincode) and
/// decodes that: the default lanes hold the shipped road too. In an embedded
/// build a table embedded as text is one the build could not read, and fails.
#[test]
fn every_table_decodes_from_its_bincode_to_the_flipbook_its_ron_is() {
    let content = &crate::test_support::shared_sprites();
    use crate::baked_part_flipbooks::{decode_row, part_flipbooks, published_ron_on_build_host, BakedPartFlipbook};
    let mut failures = Vec::new();
    for (key, table, _) in part_flipbooks(&content) {
        let text = published_ron_on_build_host(&content, key).expect("the published file");
        let bytes: Vec<u8> = match table {
            BakedPartFlipbook::Encoded(bytes) => bytes.to_vec(),
            BakedPartFlipbook::Ron(_) | BakedPartFlipbook::File(_) => {
                let published = ambition_sprite_part_format::read_ron(&text).unwrap_or_else(|error| panic!("`{key}` {error}"));
                bincode::serialize(&published).unwrap_or_else(|error| panic!("`{key}` {error}"))
            }
        };
        let whole = |row: BakedPartFlipbook| decode_row(part_flipbooks(content), &(*key, row, ""))
            .unwrap_or_else(|error| panic!("`{key}` {error}")).asset;
        if whole(BakedPartFlipbook::Encoded(bytes.into())) != whole(BakedPartFlipbook::Ron(text.into())) {
            failures.push(format!("`{key}`: decodes to another flipbook than its RON"));
        }
    }
    // ⛔ Premise: the census has a population.
    assert!(part_flipbooks(&content).len() >= 100, "only {} tables", part_flipbooks(&content).len());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `target`'s published flipbook, its body rig, and the rig's bindings.
fn posed(content: &crate::SpriteContent, target: &str) -> (RiggedSpriteAsset, ambition_characters::actor::PreparedBodyRig, PosedParts) {
    let flipbook = RiggedSpriteAsset::baked(&content, target).expect("a published flipbook");
    let rig = ambition_characters::actor::BodyRigDefinition::from_published_ron(
        crate::baked_body_rigs::baked_body_rig(&content, target).expect("a published body rig"),
    )
    .expect("the rig parses")
    .prepare()
    .expect("the rig prepares");
    let posed = PosedParts::bind(&flipbook, &rig, 1.0, 0.02);
    (flipbook, rig, posed)
}

#[test]
fn joint_binding_measures_pixel_error_after_joint_scale() {
    let flipbook = r#"(
        schema_version: 2, target: "scaled", pages: ["scaled.png"],
        frame_size: (20, 30), feet_pixel: (10.0, 29.0),
        parts: [(name: "leg", page: 0, rect: (0, 0, 4, 5), pivot: (2.0, 2.5))],
        tracks: ["leg"],
        clips: {"idle": (frame_duration_s: 0.1, frames: [
            [(part: 0, track: 0, at: (0.0, FIRST_AT), rotation: 0.0, scale: (1.0, 1.0))],
            [(part: 0, track: 0, at: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0))],
            [(part: 0, track: 0, at: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0))],
        ])},
    )"#;
    let rig = r#"(
        schema_version: 1, target: "scaled",
        joints: [(name: "leg", parent: None)],
        clips: {"idle": (looping: true, frame_duration_s: 0.1, frames: [
            [(translation: (0.0, 0.0), rotation: 0.0, scale: (1.0, FIRST_SCALE))],
            [(translation: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0))],
            [(translation: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0))],
        ])},
    )"#;
    for (scale, at, binds) in [("0.25", "0.5", true), ("4.0", "2.4", false)] {
        let flipbook = RiggedSpriteAsset::from_published_ron(&flipbook.replace("FIRST_AT", at)).unwrap();
        let rig = ambition_characters::actor::BodyRigDefinition::from_published_ron(&rig.replace("FIRST_SCALE", scale))
            .unwrap().prepare().unwrap();
        let posed = PosedParts::bind(&flipbook, &rig, 1.0, 0.02);
        assert_eq!(posed.binding(0).is_some(), binds, "joint scale {scale}");
        if !binds {
            continue;
        }
        let (mut joints, mut placed) = (Vec::new(), Vec::new());
        for index in 0..3 {
            assert!(rig.solve("idle", index, &mut joints));
            let frame = flipbook.frame("idle", index).unwrap();
            let unplaced = [PartDraw { at: Vec2::splat(100.0), ..frame[0] }];
            posed.place(&unplaced, &joints, &mut placed);
            assert!(placed[0].at.distance(frame[0].at) <= 1.0, "frame {index}");
        }
    }
}

/// ⭐ ONE SEMANTIC DECOMPOSITION. Mary-O's part flipbook is what her body
/// rig's pose places: every rig part rides a joint (its pivot and angle fixed
/// in the joint's frame, within a pixel and a degree), and the rig's own frame
/// of each clip, through those bindings, puts every draw where the flipbook
/// drew it. The flipbook's transform table is then a cache of the rig's pose,
/// not a second authority (`scripts/measure/measure_track_joints.py` measures every
/// character that publishes both; the pirates do not agree yet).
#[test]
fn mary_os_parts_are_placed_by_her_body_rigs_pose() {
    let content = &crate::test_support::shared_sprites();
    for target in ["mary_o_v2", "mary_o_v2_fire", "mary_o_v2_tall", "mary_o_v2_tall_classic"] {
        let (flipbook, rig, posed) = posed(&content, target);
        assert!(posed.frames_measured() > 0, "{target}: no clip shares its frames with the rig, so this measures nothing");
        let (mut joints, mut placed) = (Vec::new(), Vec::new());
        let mut compared = 0;
        for row in flipbook.clip_names() {
            let Some(rig_clip) = rig.clip(row) else { continue };
            let clip = flipbook.clip(row).unwrap();
            if rig_clip.frames.len() != clip.frame_count() {
                continue;
            }
            for index in 0..clip.frame_count() {
                assert!(rig.solve(row, index, &mut joints));
                let frame = flipbook.frame(row, index).unwrap();
                // ⛔ The frame's own placements are wiped first: the pose
                // alone must put each part back, or a `place` that returned
                // its input would compare every draw with itself.
                let unplaced: Vec<PartDraw> = frame.iter().map(|draw| PartDraw { at: Vec2::ZERO, rotation: 0.0, ..*draw }).collect();
                posed.place(&unplaced, &joints, &mut placed);
                for (drawn, from_pose) in frame.iter().zip(&placed) {
                    // Every rig part a shared frame draws rides a joint. (A row
                    // the rig does not author, `death` or `shrink`, draws parts
                    // nothing here measures.)
                    let name = drawn.track.map(|track| flipbook.tracks()[usize::from(track)].as_str()).unwrap_or("?");
                    if name.starts_with("overlay:") {
                        continue;
                    }
                    assert!(
                        drawn.track.and_then(|track| posed.binding(track)).is_some(),
                        "{target} {row}[{index}]: the part `{name}` rides no joint of the body rig"
                    );
                    compared += 1;
                    let angle = (drawn.rotation - from_pose.rotation + std::f32::consts::PI)
                        .rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    assert!(
                        drawn.at.distance(from_pose.at) <= 1.0 && angle.abs() <= 0.02,
                        "{target} {row}[{index}]: the rig's pose puts part {} at {:?} turned {}, the flipbook at {:?} turned {}",
                        drawn.part,
                        from_pose.at,
                        from_pose.rotation,
                        drawn.at,
                        drawn.rotation
                    );
                }
            }
        }
        assert!(compared > 0, "{target}: no draw compared");
    }
}

/// ⭐ THE ART NAMES THE JOINT. Scout's (`player_robot_v3`) visual body rig
/// names the joint of every part track (`part_bindings`), and through those
/// names his rig's own pose puts each named draw of every frame the two files
/// share where his flipbook drew it. The flipbook draws one raster for each
/// raster that is a half turn of it (an oval visor, a capsule shin), so a
/// draw may come back half a turn from its flipbook place: the same picture.
/// Any other difference is a part the pose does not carry.
#[test]
fn scouts_named_parts_are_placed_by_his_body_rigs_pose() {
    let content = &crate::test_support::shared_sprites();
    let target = "player_robot_v3";
    let flipbook = RiggedSpriteAsset::baked(&content, target).expect("a published flipbook");
    let text = crate::baked_body_rigs::baked_body_rig(&content, target).expect("a published body rig");
    let published = ambition_characters::actor::PublishedBodyRig::from_ron(text).expect("the publication parses");
    let rig = published.definition
        .prepare()
        .expect("the rig prepares");
    let named = published.part_bindings;
    // ⛔ Premise: the rig names joints, or this measures the unnamed road.
    assert!(!named.is_empty(), "the rig names no part's joint");
    let posed = PosedParts::bind_named(&flipbook, &rig, &named, 1.0, 1.0_f32.to_radians());
    assert!(posed.frames_measured() > 1000, "only {} shared frames", posed.frames_measured());
    let (mut joints, mut placed) = (Vec::new(), Vec::new());
    let (mut exact, mut half_turned) = (0, 0);
    for row in flipbook.clip_names() {
        let Some(rig_clip) = rig.clip(row) else { continue };
        let clip = flipbook.clip(row).unwrap();
        if rig_clip.frames.len() != clip.frame_count() {
            continue;
        }
        for index in 0..clip.frame_count() {
            assert!(rig.solve(row, index, &mut joints));
            let frame = flipbook.frame(row, index).unwrap();
            // Wiped first: the pose alone must put each part back.
            let unplaced: Vec<PartDraw> = frame.iter().map(|draw| PartDraw { at: Vec2::ZERO, rotation: 0.0, ..*draw }).collect();
            posed.place(&unplaced, &joints, &mut placed);
            for (drawn, from_pose) in frame.iter().zip(&placed) {
                let Some(name) = drawn.track.map(|track| flipbook.tracks()[usize::from(track)].as_str()) else { continue };
                if !named.contains_key(name) {
                    continue;
                }
                assert!(
                    drawn.track.and_then(|track| posed.binding(track)).is_some(),
                    "{row}[{index}]: the named part `{name}` rides no joint"
                );
                let turn = (drawn.rotation - from_pose.rotation + std::f32::consts::PI)
                    .rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                if drawn.at.distance(from_pose.at) <= 1.0 && turn.abs() <= 1.0_f32.to_radians() {
                    exact += 1;
                } else {
                    assert!(
                        (turn.abs() - std::f32::consts::PI).abs() <= 1.0_f32.to_radians(),
                        "{row}[{index}]: the pose puts `{name}` (part {}) at {:?} turned {}, the flipbook at {:?} turned {}",
                        drawn.part, from_pose.at, from_pose.rotation, drawn.at, drawn.rotation
                    );
                    half_turned += 1;
                }
            }
        }
    }
    eprintln!("[scout rig] {exact} named draws placed exactly, {half_turned} half a turn away (one raster)");
    assert!(exact > 10_000, "only {exact} draws compared");
}

/// ⭐ A CAUGHT LEDGE HOLDS THE HANDS (POSE-CONTINUITY's planted contacts).
/// Scout falls into a ledge catch: the clip blend slides each part from the
/// fall toward `ledge_grab`, which carried his raised hands 24 to 31 px
/// across the ledge. Held, both hands are where `ledge_grab` draws them at
/// every point of the blend, and each arm is one piece: the forearm starts an
/// upper arm's length from the shoulder (where the blend put the shoulder)
/// and the hand a forearm's length from the elbow.
#[test]
fn a_ledge_catch_holds_scouts_hands_on_the_ledge_through_the_blend() {
    let content = &crate::test_support::shared_sprites();
    let target = "player_robot_v3";
    let flipbook = RiggedSpriteAsset::baked(&content, target).expect("a published flipbook");
    let text = crate::baked_body_rigs::baked_body_rig(&content, target).expect("a published body rig");
    let published = ambition_characters::actor::PublishedBodyRig::from_ron(text).unwrap();
    let rig = published.definition.prepare().unwrap();
    let named = published.part_bindings;
    let limbs = published.limbs;
    let posed = PosedParts::bind_named(&flipbook, &rig, &named, 1.0, 1.0_f32.to_radians()).with_limbs(&rig, &limbs);
    let joint = |name: &str| rig.joint_names().iter().position(|joint| joint == name).unwrap() as u16;
    let contacts = crate::character::CharacterAnim::LedgeGrab.planted_contacts();
    assert_eq!(contacts, ["hand_near", "hand_far"]);
    let riding = |draws: &[PartDraw], name: &str| -> Vec<PartDraw> {
        let j = joint(name);
        draws.iter().filter(|d| d.track.and_then(|t| posed.binding(t)).is_some_and(|b| b.joint == j)).copied().collect()
    };
    for (fall, grab) in [("fall", "ledge_grab"), ("fall~mirrored", "ledge_grab~mirrored")] {
        let from = flipbook.frame(fall, 0).expect("a fall frame").to_vec();
        let target_frame = flipbook.frame(grab, 0).expect("a ledge grab frame").to_vec();
        let mut joints = Vec::new();
        assert!(rig.solve(grab, 0, &mut joints));
        let length = |a: &str, b: &str| joints[usize::from(joint(a))].translation.distance(joints[usize::from(joint(b))].translation);
        for side in ["near", "far"] {
            let (upper, lower, end) = (format!("{side}_arm_u"), format!("{side}_arm_l"), format!("{side}_arm_hand"));
            // ⛔ Premise: unheld, the blend slides this hand well off the ledge.
            let mut slid = target_frame.clone();
            blend_from(&from, 0.0, &mut slid);
            let off = riding(&slid, &end).iter().zip(riding(&target_frame, &end)).map(|(a, b)| a.at.distance(b.at)).fold(0.0, f32::max);
            assert!(off > 10.0, "{grab} {side}: the plain blend moves the hand only {off} px");
            for t in [0.0, 0.25, 0.5, 0.75] {
                let mut drawn = target_frame.clone();
                blend_from(&from, t, &mut drawn);
                let shoulder = riding(&drawn, &upper)[0].at;
                assert_eq!(posed.hold(grab, 0, contacts, &mut drawn), 2, "{grab}: both hands held");
                for (now, there) in riding(&drawn, &end).iter().zip(riding(&target_frame, &end)) {
                    assert!(now.at.distance(there.at) <= 1.0, "{grab} {side} t={t}: the hand is at {:?}, the ledge grab draws it at {:?}", now.at, there.at);
                }
                // Scout's limb parts hang on their joint origins (a binding at
                // the pivot), so a part's pivot is its joint.
                let (s, e, w) = (riding(&drawn, &upper)[0].at, riding(&drawn, &lower)[0].at, riding(&drawn, &end)[0].at);
                assert!(s.distance(shoulder) <= 1.0, "{grab} {side} t={t}: the shoulder moved from where the blend put it");
                assert!((s.distance(e) - length(&upper, &lower)).abs() <= 1.0, "{grab} {side} t={t}: the upper arm is {} long, not {}", s.distance(e), length(&upper, &lower));
                assert!((e.distance(w) - length(&lower, &end)).abs() <= 1.0, "{grab} {side} t={t}: the forearm is {} long, not {}", e.distance(w), length(&lower, &end));
            }
        }
    }
}

/// ⭐ A LANDING SWINGS THE ARMS ON (POSE-CONTINUITY's follow-through). On
/// Scout's hard landing, a landing's swing turns each arm about its shoulder
/// so its hand goes down and forward (his arms hang straight down there, so
/// that is forward), the forearm lagging about the elbow, and nods the head; the shoulders, the torso and the legs stay as drawn, each arm keeps
/// its lengths, and a swing of nothing changes nothing.
#[test]
fn a_landing_swings_scouts_arms_down_and_leaves_the_body_as_drawn() {
    let content = &crate::test_support::shared_sprites();
    let target = "player_robot_v3";
    let flipbook = RiggedSpriteAsset::baked(&content, target).expect("a published flipbook");
    let text = crate::baked_body_rigs::baked_body_rig(&content, target).expect("a published body rig");
    let published = ambition_characters::actor::PublishedBodyRig::from_ron(text).unwrap();
    let rig = published.definition.prepare().unwrap();
    let named = published.part_bindings;
    let limbs = published.limbs;
    let posed = PosedParts::bind_named(&flipbook, &rig, &named, 1.0, 1.0_f32.to_radians()).with_limbs(&rig, &limbs);
    let joint = |name: &str| rig.joint_names().iter().position(|joint| joint == name).unwrap() as u16;
    let ride = |draw: &PartDraw| draw.track.and_then(|t| posed.binding(t)).map(|b| b.joint);
    let follow = crate::character::CharacterAnim::LandHard.follow_through().expect("a hard landing swings");
    assert_eq!(follow.toward, crate::character::SwingToward::DownAndForward);
    for (row, forward) in [("land_hard", 1.0), ("land_hard~mirrored", -1.0)] {
        let toward = Vec2::new(forward, 1.0).normalize();
        let frame = flipbook.frame(row, 0).expect("a hard landing frame").to_vec();
        let mut still = frame.clone();
        assert_eq!(posed.follow_through(row, 0, Swing { hands_toward: toward, arms: 0.0, head: 0.0 }, &mut still), 3, "{row}: two arms and a head");
        assert!(still.iter().zip(&frame).all(|(a, b)| a.at.distance(b.at) < 1e-3 && (a.rotation - b.rotation).abs() < 1e-4), "{row}: a swing of nothing moved a part");

        let arms = follow.arms_deg.to_radians();
        let head = follow.head_deg.to_radians();
        let mut swung = frame.clone();
        assert_eq!(posed.follow_through(row, 0, Swing { hands_toward: toward, arms, head }, &mut swung), 3);
        let arm_joints: Vec<u16> = ["near", "far"].iter().flat_map(|side| ["arm_u", "arm_l", "arm_hand"].map(|j| joint(&format!("{side}_{j}")))).collect();
        for (before, after) in frame.iter().zip(&swung) {
            match ride(before) {
                Some(j) if arm_joints.contains(&j) => {}
                Some(j) if j == joint("head") => {
                    assert!((after.rotation - before.rotation - head).abs() < 1e-4, "{row}: the head turned {} not {head}", after.rotation - before.rotation);
                }
                _ => assert!(after.at.distance(before.at) < 1e-3 && (after.rotation - before.rotation).abs() < 1e-4, "{row}: part {} moved", before.part),
            }
        }
        for side in ["near", "far"] {
            // The whole-part tracks, whose pivots sit on their joints (within
            // a fraction of a pixel); a `~mirror` half is placed off its pivot.
            let at = |draws: &[PartDraw], track: &str| {
                let track = flipbook.tracks().iter().position(|name| name == track).unwrap() as u16;
                draws.iter().find(|d| d.track == Some(track)).unwrap().at
            };
            let (u, l, h) = (format!("{side}_arm_u"), format!("{side}_arm_l"), format!("{side}_hand"));
            assert!(at(&swung, &u).distance(at(&frame, &u)) < 0.2, "{row} {side}: the shoulder moved");
            let moved = (at(&swung, &h) - at(&frame, &h)).dot(toward);
            assert!(moved > 1.0, "{row} {side}: the hand went {moved} px down and forward ({:?} -> {:?})", at(&frame, &h), at(&swung, &h));
            for (a, b) in [(&u, &l), (&l, &h)] {
                let (was, now) = (at(&frame, a).distance(at(&frame, b)), at(&swung, a).distance(at(&swung, b)));
                assert!((was - now).abs() < 0.2, "{row} {side}: {a}->{b} was {was} long, is {now}");
            }
        }
    }
}

/// ⭐ POSE IS AN INPUT (the ragdoll seam). A pose no clip authored — Mary-O's
/// idle with one joint turned, as a physics step would turn it — moves the
/// parts that ride that joint, rigidly about it, and leaves every other part
/// where idle drew it. No flipbook frame for that pose exists; the same parts
/// draw it.
#[test]
fn a_pose_no_clip_authored_moves_the_parts_that_ride_the_turned_joint() {
    let content = &crate::test_support::shared_sprites();
    let (flipbook, rig, posed) = posed(&content, "mary_o_v2");
    let mut joints = Vec::new();
    assert!(rig.solve("idle", 0, &mut joints));
    let idle = flipbook.frame("idle", 0).unwrap();
    let mut at_rest = Vec::new();
    posed.place(idle, &joints, &mut at_rest);

    let arm = rig.joint_names().iter().position(|name| name == "near_arm").expect("Mary-O's rig has a near arm") as u16;
    // ⛔ Premise: some part rides the arm, and some does not.
    let rides = |draw: &PartDraw| draw.track.and_then(|track| posed.binding(track)).is_some_and(|binding| binding.joint == arm);
    assert!(idle.iter().any(rides) && !idle.iter().all(rides), "premise: the arm carries some parts and not all");

    let turn = 1.0_f32;
    let pivot = joints[usize::from(arm)].translation;
    use bevy::math::Affine2;
    let swing = Affine2::from_translation(pivot) * Affine2::from_angle(turn) * Affine2::from_translation(-pivot);
    let mut flailing = joints.clone();
    for (index, frame) in flailing.iter_mut().enumerate() {
        // The arm and every joint under it (none in this rig) turn with it.
        if index == usize::from(arm) {
            *frame = swing * *frame;
        }
    }
    let mut moved = Vec::new();
    posed.place(idle, &flailing, &mut moved);
    for ((rest, now), draw) in at_rest.iter().zip(&moved).zip(idle) {
        if rides(draw) {
            let expected = swing.transform_point2(rest.at);
            assert!(now.at.distance(expected) < 1.0e-3, "part {} did not swing with the arm", draw.part);
            assert!((now.rotation - rest.rotation - turn).abs() < 1.0e-4, "part {} did not turn with the arm", draw.part);
        } else {
            assert_eq!((now.at, now.rotation), (rest.at, rest.rotation), "part {} moved, and it does not ride the arm", draw.part);
        }
    }
}

/// A long bar that turns about the centre of a frame that is wide and not
/// tall. It lies along the frame in each of its two frames, and it stands
/// across the frame half-way between them.
const TURNING_BAR: &str = r#"(
    schema_version: 2,
    target: "bar",
    pages: ["bar_parts.png"],
    frame_size: (64, 24),
    feet_pixel: (32.0, 12.0),
    parts: [(name: "bar", page: 0, rect: (0, 0, 60, 4), pivot: (30.0, 2.0))],
    tracks: ["bar"],
    clips: {
        "spin": (frame_duration_s: 0.1, tween: Linear, frames: [
            [(part: 0, at: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 0)],
            [(part: 0, at: (0.0, 0.0), rotation: 3.0, scale: (1.0, 1.0), track: 0)],
        ]),
    },
)"#;

#[test]
fn the_tween_envelope_covers_translation_rotation_and_scale_together() {
    let mut out = Vec::new();
    for turn in [0.0, 0.01, 1.5, 3.1] {
        for scale in [(1.0, 1.0), (-2.0, 0.1), (0.05, -3.0)] {
            for travel in [(0.0, 0.0), (250.0, -350.0)] {
                let mut table = ambition_sprite_part_format::read_ron(TURNING_BAR).unwrap();
                let frames = &mut table.clips.get_mut("spin").unwrap().frames;
                frames[0][0].scale = scale;
                frames[1][0].scale = (scale.1, -scale.0);
                frames[1][0].rotation = turn;
                frames[1][0].at = travel;
                let asset = RiggedSpriteAsset::from_published(table).unwrap();
                for index in 0..2 {
                    for step in 0..=512 {
                        asset.tween_into("spin", index, step as f32 / 512.0, &mut out).unwrap();
                        assert!(asset.reach_past_frame(&out) <= asset.art_overhang + 1.0e-3,
                            "turn={turn} scale={scale:?} travel={travel:?} frame={index} step={step}");
                    }
                }
            }
        }
    }
}

/// THE ROOM A CELL NEEDS COVERS THE IN-BETWEENS OF A TWEENED CLIP.
///
/// `art_overhang` was the reach of the AUTHORED frames. A tweened clip draws
/// between them, and a part that turns between two frames reaches where
/// neither frame does: this bar fits the frame at each end and stands 18 px
/// past it half-way. A cell sized from the authored frames cut it.
#[test]
fn the_overhang_of_a_tweened_clip_covers_its_in_betweens() {
    let asset = RiggedSpriteAsset::from_published_ron(TURNING_BAR).expect("the bar parses");
    for index in 0..2 {
        let reach = asset.reach_past_frame(asset.frame("spin", index).unwrap());
        assert!(reach <= 0.0, "premise: frame {index} of the bar fits the frame, and it reaches {reach} px past");
    }
    let mut out = Vec::new();
    let mut farthest = 0.0_f32;
    for index in 0..2 {
        for step in 0..=200 {
            asset.tween_into("spin", index, step as f32 / 200.0, &mut out).unwrap();
            let reach = asset.reach_past_frame(&out);
            assert!(
                reach <= asset.art_overhang + 1.0e-3,
                "frame {index}, {step}/200 of the way: the bar reaches {reach} px past the frame, and the flipbook states {}",
                asset.art_overhang
            );
            farthest = farthest.max(reach);
        }
    }
    assert!(farthest > 15.0, "premise: half-way, the bar stands past the frame; it reached {farthest} px");
    assert!(
        asset.art_overhang <= farthest + 1.0,
        "the stated overhang, {} px, is more than a pixel past the farthest the bar reaches, {farthest} px",
        asset.art_overhang
    );
}

/// The same law over what is published: no in-between of a tweened clip of a
/// published flipbook reaches past the overhang the flipbook states.
#[test]
fn no_in_between_of_a_published_flipbook_reaches_past_its_overhang() {
    let content = &crate::test_support::shared_sprites();
    let mut out = Vec::new();
    let mut tweened = 0;
    for key in crate::baked_part_flipbooks::baked_part_flipbook_targets(&content) {
        let asset = RiggedSpriteAsset::baked(&content, key).expect("a published flipbook parses");
        let rows: Vec<String> = asset.clip_names().map(str::to_owned).collect();
        for row in rows {
            let clip = asset.clip(&row).unwrap();
            if clip.tween == ClipTween::Step {
                continue;
            }
            tweened += 1;
            for index in 0..clip.frame_count() {
                for step in 0..=16 {
                    asset.tween_into(&row, index, step as f32 / 16.0, &mut out).unwrap();
                    let reach = asset.reach_past_frame(&out);
                    assert!(
                        reach <= asset.art_overhang + 1.0e-3,
                        "`{key}` `{row}` frame {index}, {step}/16 of the way: {reach} px past the frame, stated {}",
                        asset.art_overhang
                    );
                }
            }
        }
    }
    assert!(tweened > 0, "premise: no published flipbook has a tweened clip, so this checked nothing");
}

#[test]
fn a_blink_row_and_its_mirror_have_the_teleport_warp() {
    assert_eq!(BodyWarp::of_row("blink_out"), Some(BodyWarp::TeleportOut));
    assert_eq!(BodyWarp::of_row("blink_in~mirrored"), Some(BodyWarp::TeleportIn));
    assert_eq!(BodyWarp::of_row("idle"), None);
    assert_eq!(BodyWarp::of_row("walk~mirrored"), None);
}

/// The engine's blink is for a sheet whose blink rows draw the body whole.
/// Player robot v3 draws plain poses there (its portal pieces fade, and they
/// are no part of its body). A row that fades its own body (a death) is not
/// whole: the control. A sheet that fades its body in a blink row keeps its
/// own blink; the lists printed below say which sheets those are.
#[test]
fn the_blink_warp_is_for_a_row_that_draws_the_body_whole() {
    let content = &crate::test_support::shared_sprites();
    let whole = |target: &str, row: &str| {
        RiggedSpriteAsset::baked(&content, target)
            .unwrap_or_else(|| panic!("`{target}` has a published flipbook"))
            .row_draws_the_body_whole(row)
    };
    // ⚠ The sheets are untracked, so this reads the sheet THIS machine last
    // published. A machine that has not published the robot since its blink
    // rows became plain poses fails here, and the cure is not in the code.
    for row in ["blink_out", "blink_in", "blink_out~mirrored", "idle"] {
        assert!(
            whole("player_robot_v3", row),
            "player_robot_v3 does not draw its body whole in `{row}`. If this machine's sheet is from \
             before 2026-10-09, publish it again: scripts/regen/sprites.sh --target player_robot_v3"
        );
    }
    // Its death fades the frame as one picture.
    assert!(!whole("player_robot_v3", "death"));
    assert!(!whole("player_robot_v3", "no_such_row"));
    // Each other sheet with a blink row, and what it says. Printed so the
    // set is read from the sheets and not from a list.
    let (mut own_blink, mut engine_blink) = (Vec::new(), Vec::new());
    for target in crate::baked_part_flipbooks::baked_part_flipbook_targets(&content) {
        let Some(flipbook) = RiggedSpriteAsset::baked(&content, target) else { continue };
        if flipbook.clip("blink_out").is_none() {
            continue;
        }
        if flipbook.row_draws_the_body_whole("blink_out") {
            engine_blink.push(target);
        } else {
            own_blink.push(target);
            // Why not: the least frame opacity of the row, and how many draws
            // of a body part are not opaque.
            for row in ["blink_out", "blink_in"] {
                let Some(clip) = flipbook.clips.get(row) else { continue };
                let least = clip.frame_opacity.iter().copied().fold(1.0, f32::min);
                let key = |draw: &PartDraw| draw.track.unwrap_or(draw.part);
                let body: Vec<u16> = flipbook.frame("idle", 0).unwrap_or_default().iter().map(key).collect();
                let (mut faded, mut draws) = (0, 0);
                for (start, len) in &clip.frames {
                    for draw in &flipbook.draws[*start as usize..(*start + *len) as usize] {
                        draws += 1;
                        faded += usize::from(draw.color[3] < 254 && body.contains(&key(draw)));
                    }
                }
                eprintln!(
                    "  {target} {row}: least frame opacity {least:.2}, {faded} of {draws} draws are a \
                     body part that is not opaque, {} frames",
                    clip.frames.len()
                );
            }
        }
    }
    // The control is read from the sheets: the rule must say "not whole" of
    // some published row, or it says "whole" of each row and decides nothing.
    // It was the sheets with a blink of their own, and since 2026-10-09 each
    // published blink row is a plain pose, so that set can be empty.
    let not_whole: usize = crate::baked_part_flipbooks::baked_part_flipbook_targets(&content)
        .filter_map(|target| RiggedSpriteAsset::baked(&content, target))
        .map(|flipbook| flipbook.clips.keys().filter(|row| !flipbook.row_draws_the_body_whole(row)).count())
        .sum();
    assert!(not_whole > 0, "control: each row of each published sheet draws the body whole");
    eprintln!("rows that do not draw the body whole, over all sheets: {not_whole}");
    assert!(engine_blink.contains(&crate::shared_baked_sheet_registry(content).canonical_key("player_robot_v3").unwrap()));
    eprintln!("the engine's blink: {engine_blink:?}");
    eprintln!("their own blink: {own_blink:?}");
}

/// A body that looks up while it walks: its head and its face turn about the
/// head's pivot by the turn of the look-up row's head (at the fraction, against
/// its first frame); its arm is the walk's.
#[test]
fn a_head_turns_up_over_the_walk_as_the_look_up_row_turns_it() {
    const WALK: &str = r#"(
        schema_version: 2,
        target: "toy",
        pages: ["toy_parts.png"],
        frame_size: (64, 64),
        feet_pixel: (32.0, 60.0),
        parts: [
            (name: "a", page: 0, rect: (0, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "b", page: 0, rect: (4, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "c", page: 0, rect: (8, 0, 4, 4), pivot: (2.0, 2.0)),
        ],
        tracks: ["near_arm_u", "head", "face_open"],
        clips: {
            "walk": (frame_duration_s: 0.1, frames: [
                [(part: 0, at: (6.0, -20.0), rotation: 0.3, scale: (1.0, 1.0), track: 0),
                 (part: 1, at: (0.0, -30.0), rotation: 0.1, scale: (1.0, 1.0), track: 1),
                 (part: 2, at: (4.0, -34.0), rotation: 0.1, scale: (1.0, 1.0), track: 2)],
            ]),
            "idle_look_up": (frame_duration_s: 0.1, frames: [
                [(part: 1, at: (0.0, -30.0), rotation: 0.0, scale: (1.0, 1.0), track: 1)],
                [(part: 1, at: (0.0, -30.0), rotation: -0.4, scale: (1.0, 1.0), track: 1)],
                [(part: 1, at: (0.0, -30.0), rotation: -0.8, scale: (1.0, 1.0), track: 1)],
            ]),
        },
    )"#;
    let text = WALK;
    let asset = RiggedSpriteAsset::from_published_ron(text).expect("a schema-2 flipbook");
    let mut out = Vec::new();
    asset.tween_into("walk", 0, 0.0, &mut out).unwrap();
    // Three quarters up: between the second and the last frame, -0.6.
    assert!(asset.head_turned_as("idle_look_up", 0.75, &mut out));
    let turn = -0.6_f32;
    assert!((out[1].rotation - (0.1 + turn)).abs() < 1.0e-5, "the head: {}", out[1].rotation);
    assert_eq!(out[1].at, Vec2::new(0.0, -30.0), "the head turns about its own pivot");
    let off = Vec2::new(4.0, -4.0);
    let face = Vec2::new(0.0, -30.0) + Vec2::new(turn.cos() * off.x - turn.sin() * off.y, turn.sin() * off.x + turn.cos() * off.y);
    assert!((out[2].at - face).length() < 1.0e-4 && (out[2].rotation - (0.1 + turn)).abs() < 1.0e-5, "the face stays on the head");
    assert_eq!((out[0].at, out[0].rotation), (Vec2::new(6.0, -20.0), 0.3), "the arm is the walk's");
    // Level: nothing turns.
    asset.tween_into("walk", 0, 0.0, &mut out).unwrap();
    asset.head_turned_as("idle_look_up", 0.0, &mut out);
    assert_eq!(out[1].rotation, 0.1);

    // A helmet follows the head bone. A hat on the arm stays with the arm.
    let helmet = WALK.replace("schema_version: 2", "schema_version: 12")
        .replace("near_arm_u", "hat")
        .replace("face_open", "helmet")
        .replace("clips: {", r#"head_tracks: ["head", "helmet"], clips: {"#);
    let asset = RiggedSpriteAsset::from_published_ron(&helmet).unwrap()
        .with_tracks(vec!["hat".into(), "head".into(), "shell".into()]);
    for fraction in [0.5_f32, 1.0] {
        asset.tween_into("walk", 0, 0.0, &mut out).unwrap();
        let arm = out[0];
        let radius = out[2].at.distance(out[1].at);
        assert!(asset.head_turned_as("idle_look_up", fraction, &mut out));
        assert_eq!(out[0], arm);
        assert!((out[2].at.distance(out[1].at) - radius).abs() < 1.0e-4);
        assert!((out[2].rotation - (0.1 - 0.8 * fraction)).abs() < 1.0e-5);
    }
}

/// A body hit mid-move winces in the pose it has: its eyes and its jaw take
/// the parts the `hit` row draws, where the walk places them; its skull and
/// its arm are the walk's.
#[test]
fn a_hurt_face_keeps_the_pose_it_is_worn_in() {
    let text = r#"(
        schema_version: 2,
        target: "toy",
        pages: ["toy_parts.png"],
        frame_size: (64, 64),
        feet_pixel: (32.0, 60.0),
        parts: [
            (name: "arm", page: 0, rect: (0, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "skull", page: 0, rect: (4, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "eyes_open", page: 0, rect: (8, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "jaw_shut", page: 0, rect: (12, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "eyes_wince", page: 0, rect: (16, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "jaw_open", page: 0, rect: (20, 0, 4, 4), pivot: (2.0, 2.0)),
        ],
        tracks: ["near_arm_u", "skull", "eyes", "jaw"],
        clips: {
            "walk": (frame_duration_s: 0.1, frames: [
                [(part: 0, at: (6.0, -20.0), rotation: 0.3, scale: (1.0, 1.0), track: 0),
                 (part: 1, at: (0.0, -30.0), rotation: 0.1, scale: (1.0, 1.0), track: 1),
                 (part: 2, at: (4.0, -34.0), rotation: 0.1, scale: (1.0, 1.0), track: 2),
                 (part: 3, at: (5.0, -28.0), rotation: 0.1, scale: (1.0, 1.0), track: 3)],
            ]),
            "hit": (frame_duration_s: 0.1, frames: [
                [(part: 1, at: (-9.0, -26.0), rotation: -0.5, scale: (1.0, 1.0), track: 1),
                 (part: 4, at: (-5.0, -30.0), rotation: -0.5, scale: (1.0, 1.0), track: 2),
                 (part: 5, at: (-4.0, -24.0), rotation: -0.5, scale: (1.0, 1.0), track: 3)],
            ]),
        },
    )"#;
    let asset = RiggedSpriteAsset::from_published_ron(text).expect("a schema-2 flipbook");
    let mut walk = Vec::new();
    asset.tween_into("walk", 0, 0.0, &mut walk).unwrap();
    let mut out = walk.clone();
    assert!(asset.face_as("hit", 0, &mut out));
    assert_eq!((out[2].part, out[3].part), (4, 5), "the face is the hit row's");
    for (worn, walked) in out.iter().zip(&walk) {
        assert_eq!((worn.at, worn.rotation, worn.scale), (walked.at, walked.rotation, walked.scale), "the pose is the walk's");
    }
    assert_eq!((out[0].part, out[1].part), (0, 1), "the arm and the skull are the walk's");
}

/// A seated body speaks with the face of its standing talk row: the mouth takes
/// the place of the mouth at rest, though each has a track of its own, and goes
/// where the seated head is. A head drawn from another side keeps its face.
#[test]
fn a_seated_head_speaks_with_the_face_of_the_talk_row() {
    let text = r#"(
        schema_version: 2,
        target: "toy",
        pages: ["toy_parts.png"],
        frame_size: (64, 64),
        feet_pixel: (32.0, 60.0),
        parts: [
            (name: "head", page: 0, rect: (0, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "shut", page: 0, rect: (4, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "open", page: 0, rect: (8, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "hat", page: 0, rect: (12, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "head_side", page: 0, rect: (16, 0, 4, 4), pivot: (2.0, 2.0)),
        ],
        tracks: ["head", "face_mouth__neutral__rest", "face_mouth__neutral__a", "hat"],
        clips: {
            "talk": (frame_duration_s: 0.1, frames: [
                [(part: 0, at: (0.0, -40.0), rotation: 0.0, scale: (1.0, 1.0), track: 0),
                 (part: 2, at: (3.0, -36.0), rotation: 0.0, scale: (1.0, 1.0), track: 2)],
            ]),
            "chair_sit_idle": (frame_duration_s: 0.1, frames: [
                [(part: 0, at: (-10.0, -20.0), rotation: 0.5, scale: (1.0, 1.0), track: 0),
                 (part: 1, at: (-9.0, -17.0), rotation: 0.5, scale: (1.0, 1.0), track: 1),
                 (part: 3, at: (-10.0, -24.0), rotation: 0.5, scale: (1.0, 1.0), track: 3)],
            ]),
            "sleep": (frame_duration_s: 0.1, frames: [
                [(part: 4, at: (9.0, -6.0), rotation: 1.5, scale: (1.0, 1.0), track: 0),
                 (part: 1, at: (9.0, -5.0), rotation: 1.5, scale: (1.0, 1.0), track: 1)],
            ]),
        },
    )"#;
    let asset = RiggedSpriteAsset::from_published_ron(text).expect("a schema-2 flipbook");
    let mut out = Vec::new();
    asset.tween_into("chair_sit_idle", 0, 0.0, &mut out).unwrap();
    assert!(asset.speak_as("talk", 0, &mut out));
    assert_eq!(out.iter().map(|draw| draw.part).collect::<Vec<_>>(), [0, 2, 3], "one mouth, under the hat");
    let (c, s) = (0.5_f32.cos(), 0.5_f32.sin());
    let mouth = Vec2::new(-10.0 + c * 3.0 - s * 4.0, -20.0 + s * 3.0 + c * 4.0);
    assert!(out[1].at.distance(mouth) < 1.0e-4 && (out[1].rotation - 0.5).abs() < 1.0e-6, "{:?}", out[1]);
    asset.tween_into("sleep", 0, 0.0, &mut out).unwrap();
    let lying = out.clone();
    assert!(!asset.speak_as("talk", 0, &mut out));
    assert_eq!(out, lying);
}

/// A layer rides the head through any row: authored about the head at rest
/// (`idle`'s first frame), its draws move with the skull; its `behind` draws
/// go under the body and the rest over it. Drawn mirrored, it is mirrored
/// about the skull first, so it keeps its turn. Control: unmirrored, a draw
/// keeps its authored offset from the skull.
#[test]
fn a_layer_rides_the_head_and_keeps_its_turn() {
    let text = r#"(
        schema_version: 2,
        target: "toy",
        pages: ["toy_parts.png"],
        frame_size: (64, 64),
        feet_pixel: (32.0, 60.0),
        parts: [
            (name: "skull", page: 0, rect: (0, 0, 4, 4), pivot: (2.0, 2.0)),
            (name: "spirit", page: 0, rect: (4, 0, 4, 4), pivot: (2.0, 2.0)),
        ],
        tracks: ["skull", "spirit_0_behind", "spirit_1"],
        clips: {
            "idle": (frame_duration_s: 0.1, frames: [
                [(part: 0, at: (0.0, -30.0), rotation: 0.0, scale: (1.0, 1.0), track: 0)],
            ]),
            "bite": (frame_duration_s: 0.1, frames: [
                [(part: 0, at: (10.0, -26.0), rotation: 0.4, scale: (1.0, 1.0), track: 0)],
            ]),
            "ring": (frame_duration_s: 0.1, frames: [
                [(part: 1, at: (-12.0, -32.0), rotation: 0.5, scale: (1.0, 1.0), track: 1),
                 (part: 1, at: (12.0, -28.0), rotation: 2.0, scale: (1.0, 1.0), track: 2)],
            ]),
        },
    )"#;
    let asset = RiggedSpriteAsset::from_published_ron(text).expect("a schema-2 flipbook");
    let mut out = Vec::new();
    asset.tween_into("bite", 0, 0.0, &mut out).unwrap();
    assert!(asset.layer_over("ring", 0, false, &mut 0, &mut out));
    let tracks: Vec<_> = out.iter().map(|draw| draw.track).collect();
    assert_eq!(tracks, [Some(1), Some(0), Some(2)], "behind, the body, in front");
    assert_eq!(out[0].at, Vec2::new(-2.0, -28.0), "moved as the skull moved from rest");
    assert_eq!((out[2].at, out[2].rotation), (Vec2::new(22.0, -24.0), 2.0));
    let mut mirrored = Vec::new();
    asset.tween_into("bite", 0, 0.0, &mut mirrored).unwrap();
    asset.layer_over("ring", 0, true, &mut 0, &mut mirrored);
    // Mirrored about the skull (x = 10), turned to its mirror: the body's
    // mirror then draws it as authored about the turned head.
    assert_eq!(mirrored[0].at, Vec2::new(22.0, -28.0));
    assert!((mirrored[2].rotation - (std::f32::consts::PI - 2.0)).abs() < 1.0e-6);
    assert_eq!(mirrored[1], out[1], "the body is as it was");
}

/// The parts of a limb are its `limb:<slot>` tracks: the limb's own, and no
/// other limb's whose slot starts with the same letters.
#[test]
fn a_limb_track_is_named_by_its_slot() {
    assert!(is_limb_track("limb:hand_left", "hand_left"));
    assert!(is_limb_track("limb:hand_left:fist", "hand_left"));
    assert!(!is_limb_track("limb:hand_left_2:fist", "hand_left"));
    assert!(!is_limb_track("limb:hand_right:fist", "hand_left"));
    assert!(!is_limb_track("arm-left-fist", "hand_left"));
}

/// POSE-CONTINUITY: a clip blend starts each draw of the new pose where its
/// track was drawn before the change and ends where the new pose puts it,
/// keeping the new pose's picture; a track the old pose did not draw appears
/// in place, and a finished blend leaves the new pose as it is.
#[test]
fn a_clip_blend_slides_the_new_poses_parts_from_where_the_old_pose_drew_them() {
    let draw = |track: u16, part: u16, x: f32, rotation: f32| PartDraw {
        at: Vec2::new(x, -20.0),
        scale: Vec2::ONE,
        rotation,
        part,
        track: Some(track),
        pose_parent: None,
        color: [255; 4],
    };
    let before = [draw(0, 1, 0.0, 0.0), draw(1, 2, 10.0, 3.0)];
    let after = [draw(0, 7, 40.0, 0.0), draw(1, 8, 10.0, -3.0), draw(2, 9, 5.0, 0.0)];

    let mut halfway = after;
    blend_from(&before, 0.5, &mut halfway);
    assert_eq!(halfway[0].at.x, 20.0, "halfway between where the old pose drew the track and where the new one does");
    assert_eq!(halfway[0].part, 7, "the new pose's picture, not the old one's");
    let turned = halfway[1].rotation;
    assert!((turned.rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI).abs() < 0.2, "turned the shorter way: {turned}");
    assert_eq!(halfway[2], after[2], "a track the old pose did not draw appears where it is");

    let mut done = after;
    blend_from(&before, 1.0, &mut done);
    assert_eq!(done, after, "a finished blend is the new pose");
    let mut started = after;
    blend_from(&before, 0.0, &mut started);
    assert_eq!(started[0].at, before[0].at, "a blend begins at the old pose");
}

// Draw order deliberately starts with the hand, not with its parent.
const HIERARCHY: &str = r#"(
    schema_version: 5, target: "chain", pages: ["chain.png"],
    frame_size: (28, 40), feet_pixel: (14.0, 35.0),
    parts: [(name: "a", page: 0, rect: (0, 0, 2, 2), pivot: (1.0, 1.0)),
            (name: "b", page: 0, rect: (2, 0, 3, 3), pivot: (1.0, 1.0))],
    tracks: ["hand", "root", "elbow", "watch"],
    track_parents: {"hand": "elbow", "elbow": "root", "watch": "root"},
    clips: {"idle": (frame_duration_s: 0.1, tween: Linear, frames: [
        [(part: 0, at: (20.0, -20.0), rotation: 0.0, scale: (1.0, 1.0), track: 0),
         (part: 0, at: (0.0, -20.0), rotation: 0.0, scale: (1.0, 1.0), track: 1),
         (part: 0, at: (10.0, -20.0), rotation: 0.0, scale: (1.0, 1.0), track: 2)],
        [(part: 1, at: (0.0, 0.0), rotation: 1.57079632679, scale: (1.0, 1.0), track: 0),
         (part: 0, at: (0.0, -20.0), rotation: 1.57079632679, scale: (1.0, 1.0), track: 1),
         (part: 0, at: (0.0, -10.0), rotation: 1.57079632679, scale: (1.0, 1.0), track: 2),
         (part: 0, at: (0.0, -15.0), rotation: 1.57079632679, scale: (1.0, 1.0), track: 3)],
    ])},
)"#;

#[test]
fn part_hierarchy_preserves_joint_lengths_in_tweens_and_clip_blends() {
    let asset = RiggedSpriteAsset::from_published_ron(HIERARCHY).unwrap();
    assert!(asset.has_part_hierarchy());
    let mut middle = Vec::new();
    asset.tween_into("idle", 0, 0.5, &mut middle).unwrap();
    let check = |draws: &[PartDraw]| {
        assert_eq!(draws[0].track, Some(0), "paint order is unchanged");
        assert!((draws[0].at.distance(draws[2].at) - 10.0).abs() < 1e-4);
        assert!((draws[2].at.distance(draws[1].at) - 10.0).abs() < 1e-4);
        assert!((draws[2].at.x - 10.0_f32 / 2.0_f32.sqrt()).abs() < 1e-4);
    };
    check(&middle);
    assert_eq!(middle[0].part, 0, "a tween keeps its source raster");
    for i in 0..2 {
        for step in 0..=100 {
            asset.tween_into("idle", i, step as f32 / 100.0, &mut middle).unwrap();
            assert!(asset.reach_past_frame(&middle) <= asset.art_overhang + 1e-4);
        }
    }
    let before = asset.frame("idle", 0).unwrap();
    let after = asset.frame("idle", 1).unwrap();
    let mut blended = after.to_vec();
    asset.blend_from(before, 0.5, &mut blended);
    check(&blended);
    assert_eq!(blended[0].part, 1, "a clip blend keeps its destination raster");
    assert!((blended[3].at.distance(blended[1].at) - 5.0).abs() < 1e-4,
        "a newly visible accessory rides the blended parent");
    let mut done = after.to_vec();
    asset.blend_from(before, 1.0, &mut done);
    assert_eq!(done, after);
    asset.tween_into("idle", 0, 0.0, &mut middle).unwrap();
    assert_eq!(middle, before);
}

#[test]
fn a_bad_part_hierarchy_is_refused_by_the_metadata_compiler_and_reader() {
    for invalid in [
        HIERARCHY.replace("\"elbow\": \"root\"", "\"elbow\": \"hand\""),
        HIERARCHY.replace("\"elbow\": \"root\"", "\"elbow\": \"absent\""),
        HIERARCHY.replace("track: 1)", "track: 3)"),
    ] {
        assert!(matches!(RiggedSpriteAsset::from_published_ron(&invalid), Err(RiggedSpriteError::Hierarchy(_))));
        assert!(ambition_sprite_part_format::compile_metadata("chain_parts.ron", invalid.as_bytes()).is_err());
    }
    let (_, bytes) = ambition_sprite_part_format::compile_metadata("chain_parts.ron", HIERARCHY.as_bytes()).unwrap().unwrap();
    assert_eq!(RiggedSpriteAsset::from_published_bytes(&bytes).unwrap(),
        RiggedSpriteAsset::from_published_ron(HIERARCHY).unwrap());
}

#[test]
fn an_equipment_track_keeps_its_identity_when_its_mount_changes() {
    let source = HIERARCHY.replace(r#""hand": "elbow", "#, "")
        .replace("track: 0)", "track: 0, parent: 2)");
    let text = source.replace("schema_version: 5", "schema_version: 8");
    let asset = RiggedSpriteAsset::from_published_ron(&text).unwrap();
    let mut draws = Vec::new();
    asset.tween_into("idle", 0, 0.5, &mut draws).unwrap();
    assert!((draws[0].at.distance(draws[2].at) - 10.0).abs() < 1e-4);
    assert_eq!(draws[0].pose_parent.map(|id| id.get() - 1), Some(2));

    let changed = text.replace(
        "rotation: 1.57079632679, scale: (1.0, 1.0), track: 0, parent: 2",
        "rotation: 1.57079632679, scale: (1.0, 1.0), track: 0",
    );
    let changed = RiggedSpriteAsset::from_published_ron(&changed).unwrap();
    changed.tween_into("idle", 0, 0.5, &mut draws).unwrap();
    assert_eq!(draws[0].at, Vec2::new(10.0, -10.0));
    assert_eq!(draws[0].part, 0);
    assert_eq!(draws[0].pose_parent, None);

    let mut to = changed.frame("idle", 1).unwrap().to_vec();
    changed.blend_from(changed.frame("idle", 0).unwrap(), 0.5, &mut to);
    assert_eq!(to[0].at, draws[0].at);
    assert_eq!(to[0].track, draws[0].track);
    assert_eq!(to[0].part, 1);

    let (_, bytes) = ambition_sprite_part_format::compile_metadata("chain_parts.ron", text.as_bytes()).unwrap().unwrap();
    assert_eq!(asset, RiggedSpriteAsset::from_published_bytes(&bytes).unwrap());
    for invalid in [source, text.replace("parent: 2", "parent: 3"),
        text.replace(r#""elbow": "root""#, r#""elbow": "hand""#)] {
        assert!(matches!(RiggedSpriteAsset::from_published_ron(&invalid), Err(RiggedSpriteError::Hierarchy(_))));
        assert!(ambition_sprite_part_format::compile_metadata("chain_parts.ron", invalid.as_bytes()).is_err());
    }
}

#[test]
fn smooth_pose_uses_eased_joint_motion_and_linear_opacity() {
    let invalid = HIERARCHY.replace("tween: Linear", "tween: SmoothPose")
        .replace(
            "rotation: 1.57079632679, scale: (1.0, 1.0), track: 1)",
            "rotation: 1.57079632679, scale: (1.0, 1.0), track: 1, opacity: 0.2)",
        );
    assert!(matches!(RiggedSpriteAsset::from_published_ron(&invalid), Err(RiggedSpriteError::Tween(_))));
    assert!(ambition_sprite_part_format::compile_metadata("chain_parts.ron", invalid.as_bytes()).is_err());

    let text = invalid.replace("schema_version: 5", "schema_version: 7");
    let (_, bytes) = ambition_sprite_part_format::compile_metadata("chain_parts.ron", text.as_bytes()).unwrap().unwrap();
    let asset = RiggedSpriteAsset::from_published_bytes(&bytes).unwrap();
    assert_eq!(asset, RiggedSpriteAsset::from_published_ron(&text).unwrap());
    let mut draws = Vec::new();
    asset.tween_into("idle", 0, 0.25, &mut draws).unwrap();
    let angle = std::f32::consts::FRAC_PI_2 * 0.15625;
    assert!((draws[1].rotation - angle).abs() < 1e-4);
    assert!((draws[1].opacity() - 0.8).abs() < 1e-4);
    assert!(draws[0].at.distance(Vec2::new(20.0 * angle.cos(), -20.0 + 20.0 * angle.sin())) < 1e-4);
    assert_eq!(draws[0].part, 0);
}

#[test]
fn a_pose_track_tweens_across_a_raster_change() {
    let graph = r#"track_parents: {"hand": "elbow", "elbow": "root", "watch": "root"}"#;
    let old = RiggedSpriteAsset::from_published_ron(&HIERARCHY.replace(graph, "track_parents: {}")).unwrap();
    let source = HIERARCHY.replace(graph, r#"pose_tracks: ["hand"]"#);
    let text = source.replace("schema_version: 5", "schema_version: 6");
    let asset = RiggedSpriteAsset::from_published_ron(&text).unwrap();
    let mut held = Vec::new();
    let mut moving = Vec::new();
    old.tween_into("idle", 0, 0.5, &mut held).unwrap();
    asset.tween_into("idle", 0, 0.5, &mut moving).unwrap();
    assert_eq!(held[0].at, Vec2::new(20.0, -20.0));
    assert_eq!(moving[0].at, Vec2::new(10.0, -10.0));
    assert!((moving[0].rotation - std::f32::consts::FRAC_PI_4).abs() < 1e-4);
    assert_eq!(moving[0].part, held[0].part);
    assert_eq!(&moving[1..], &held[1..]);
    let (_, bytes) = ambition_sprite_part_format::compile_metadata("chain_parts.ron", text.as_bytes()).unwrap().unwrap();
    assert_eq!(RiggedSpriteAsset::from_published_bytes(&bytes).unwrap(), asset);
    let reflected = text.replace(
        "rotation: 1.57079632679, scale: (1.0, 1.0), track: 0)",
        "rotation: 1.57079632679, scale: (-1.0, 1.0), track: 0)",
    );
    let reflected = RiggedSpriteAsset::from_published_ron(&reflected).unwrap();
    reflected.tween_into("idle", 0, 0.5, &mut moving).unwrap();
    assert_eq!(moving[0], held[0]);
    for invalid in [source, text.replace(r#"pose_tracks: ["hand"]"#, r#"pose_tracks: ["absent"]"#)] {
        assert!(RiggedSpriteAsset::from_published_ron(&invalid).is_err());
        assert!(ambition_sprite_part_format::compile_metadata("chain_parts.ron", invalid.as_bytes()).is_err());
    }
}

/// ⛔ A TURN DOES NOT BLEND. A clip blend between an unmirrored row and a
/// mirrored one (walking left into `turnaround`, idle into
/// `turnaround~mirrored`) changes the hand of most draws; it draws the turn's
/// own pose at every point of the blend, so no part folds flat. A blend in
/// one hand still slides.
#[test]
fn a_blend_into_a_turn_draws_the_turns_own_pose() {
    let content = &crate::test_support::shared_sprites();
    let flipbook = RiggedSpriteAsset::baked(&content, "player_robot_v3").expect("a published flipbook");
    for (from_row, to_row) in [
        ("idle", "turnaround~mirrored"),
        ("idle~mirrored", "turnaround"),
        ("walk~mirrored", "turnaround"),
        ("walk", "turn_away~mirrored"),
    ] {
        let from = flipbook.frame(from_row, 3).expect("a from frame");
        // Frame 0 of a turn faces as the body did; its front views draw
        // most parts unmirrored, so only the renderer's change of row hand
        // sees those as a turn (`a_change_of_row_that_turns_the_body_does_not_blend`).
        for index in [0] {
            let to = flipbook.frame(to_row, index).expect("a turn frame");
            // ⛔ Premise: the rows draw the body in opposite hands.
            assert!(blend_is_a_turn(from, to), "{from_row} -> {to_row}[{index}] is not seen as a turn");
            for t in [0.25, 0.5, 0.75] {
                let mut blended = to.to_vec();
                flipbook.blend_from(from, t, &mut blended);
                assert_eq!(blended, to, "{from_row} -> {to_row}[{index}] t={t}: the turn's pose moved");
            }
        }
    }
    // A blend in one hand slides (the premise of every other blend).
    let (from, to) = (flipbook.frame("walk", 3).unwrap(), flipbook.frame("idle", 0).unwrap());
    assert!(!blend_is_a_turn(from, to));
    let mut blended = to.to_vec();
    flipbook.blend_from(from, 0.5, &mut blended);
    assert_ne!(blended, to, "walk into idle still slides");
}

/// An aura goes round the body and its clothes, and leaves the rest alone.
#[test]
fn a_track_name_says_what_the_part_is_to_the_body() {
    use TrackKind::*;
    for (name, kind) in [
        ("near_arm_u", Body),
        ("brain_jar", Body),
        ("near_arm_u__top", Body),
        ("neck_ring", Body),
        ("scarf_tail_0", Worn),
        ("overlay:crown", Worn),
        ("blade_far", Held),
        ("overlay:far_wing", Wing),
        ("arc_hand_1", Effect),
        ("overlay:ring_back", Effect),
        ("aerial_blade_trail", Effect),
        // One picture of a body and its wing is of the body.
        ("front_left_wing+front_torso", Body),
        // A name that would tell wrongly states it.
        ("body:ring", Body),
        ("held:lantern", Held),
    ] {
        assert_eq!(TrackKind::of(name), kind, "{name}");
    }
}
