//! Tests for `sheets`: that `spec_from_record` prefers manifest-authored
//! `tuning:` over the passed-in Rust `SheetTuning` const.

use super::*;
use crate::character::animator::SIT_AFTER_IDLE_S;
use crate::character::CharacterAnimator;

/// An animator of a sheet that can sit, bark, walk and die.
fn social_animator() -> CharacterAnimator {
    let record: SheetRecord = ron::from_str(r#"(
        target: "social_fixture", image: "social.png", label_width: 0,
        frame_width: 16, frame_height: 16,
        sits_on_ground: true,
        rows: [
            (animation: "idle", row_index: 0, frame_count: 1, duration_ms: 100, duration_secs: 0.1),
            (animation: "sit_down", row_index: 1, frame_count: 2, duration_ms: 100, duration_secs: 0.1),
            (animation: "sit_idle", row_index: 2, frame_count: 2, duration_ms: 100, duration_secs: 0.1),
            (animation: "stand_up", row_index: 3, frame_count: 2, duration_ms: 100, duration_secs: 0.1),
            (animation: "bark", row_index: 4, frame_count: 2, duration_ms: 100, duration_secs: 0.1),
            (animation: "death", row_index: 5, frame_count: 2, duration_ms: 100, duration_secs: 0.1),
            (animation: "walk", row_index: 6, frame_count: 2, duration_ms: 100, duration_secs: 0.1),
            (animation: "petted", row_index: 7, frame_count: 2, duration_ms: 100, duration_secs: 0.1),
        ],
    )"#).expect("the social sheet parses");
    let asset = CharacterSpriteAsset {
        texture: Default::default(),
        layout: Default::default(),
        spec: spec_from_record(&record, &SheetTuning::new(1.0, 1)),
        pages: Vec::new(),
        requested_tier: Default::default(),
        resolved_tier: Default::default(),
        rigged: None,
    };
    CharacterAnimator::new(&asset)
}

#[test]
fn a_replacement_sheet_binds_the_live_clip_by_name() {
    let mut original = social_animator();
    original.request_loop(["walk"], CharacterAnim::Walk);
    let walk = original.showing_clip().unwrap();
    original.tick(0.125);
    assert_eq!(original.frame, 1);

    let mut record = SheetRecord::clone(&original.spec.record);
    record.rows.swap(walk, 1);
    record.rows[1].duration_secs = 0.2;
    let mut fresh = social_animator();
    fresh.spec = spec_from_record(&record, &SheetTuning::default());
    let mut replacement = original.continued_on(fresh);
    assert_eq!(replacement.showing_clip(), Some(1));
    assert_eq!(replacement.frame, 1);
    assert!((replacement.frame_phase() - 0.25).abs() < 0.0001);
    replacement.tick(0.16);
    assert_eq!(replacement.frame, 0);

    let mut semantic = social_animator();
    semantic.request(CharacterAnim::Walk);
    semantic.tick(0.125);
    let semantic = semantic.continued_on(replacement.clone());
    assert_eq!(semantic.drawn_row(), Some(1));
    assert_eq!(semantic.frame, 1);
    assert!((semantic.frame_phase() - 0.25).abs() < 0.0001);

    original.note_clip_occurrence(Some(12));
    original.slave_clip_to_action_time(0.125);
    let clocked = original.continued_on(replacement);
    assert_eq!(clocked.action_clip_time(), Some((12, 0.125)));

    record.rows.remove(1);
    let mut without_walk = social_animator();
    without_walk.spec = spec_from_record(&record, &SheetTuning::default());
    let replacement = original.continued_on(without_walk);
    assert_eq!(replacement.drawn_clip(), None);
    assert_eq!(replacement.current, CharacterAnim::Idle);
}

#[test]
fn a_sheet_with_sit_rows_enters_and_leaves_a_conversation_pose() {
    let mut animator = social_animator();
    let request = |animator: &mut CharacterAnimator, held, bark| {
        animator.request_actor_pose(CharacterAnim::Idle, None, held, bark);
    };
    request(&mut animator, true, false);
    assert_eq!(animator.current, CharacterAnim::SitDown);
    animator.tick(0.21);
    request(&mut animator, true, false);
    assert_eq!(animator.current, CharacterAnim::SitIdle);
    request(&mut animator, false, false);
    assert_eq!(animator.current, CharacterAnim::StandUp);
    animator.tick(0.21);
    request(&mut animator, false, true);
    assert_eq!(animator.current, CharacterAnim::Bark);
    request(&mut animator, true, false);
    request(&mut animator, true, false);
    request(&mut animator, false, false);
    request(&mut animator, false, false);
    animator.request_actor_pose(CharacterAnim::Death, None, true, true);
    assert_eq!(animator.current, CharacterAnim::Death);
}

/// A body that sits and is asked for a clip plays the clip at once. It does
/// not stand up first: the clip is slaved to what the body does (a dog lies
/// down to be petted as the hand comes), so a stand-up row before it takes
/// the start of the clip away. In a conversation and after one.
#[test]
fn a_body_that_sits_plays_a_clip_it_is_asked_for_at_once() {
    for conversation_held in [true, false] {
        let mut animator = social_animator();
        let petted = animator.spec.clip_slot(["petted"]).expect("the sheet has a `petted` row");
        // It sits, in a conversation.
        animator.request_actor_pose(CharacterAnim::Idle, None, true, false);
        animator.tick(0.21);
        animator.request_actor_pose(CharacterAnim::Idle, None, true, false);
        assert_eq!(animator.current, CharacterAnim::SitIdle, "premise: the body sits");
        // The pet starts.
        animator.request_actor_pose(CharacterAnim::Idle, Some(petted), conversation_held, false);
        assert_eq!(
            animator.showing_clip(),
            Some(petted),
            "a sitting body asked for its `petted` row shows {:?} first (conversation held: {conversation_held})",
            animator.current
        );
        // When the clip ends in a conversation, the body sits again.
        animator.request_actor_pose(CharacterAnim::Idle, None, true, false);
        assert_eq!(animator.current, CharacterAnim::SitDown);
    }
}

/// A sheet that can sit sits when its body has stood idle for a moment, and
/// is on its feet at once when the body moves. A body that is idle for less
/// than that stays on its feet.
#[test]
fn a_body_that_can_sit_sits_when_it_stands_idle_and_is_up_when_it_moves() {
    let mut animator = social_animator();
    let idle = |animator: &mut CharacterAnimator, dt: f32| {
        animator.note_idle(true, dt);
        animator.request_actor_pose(CharacterAnim::Idle, None, false, false);
    };
    idle(&mut animator, SIT_AFTER_IDLE_S * 0.5);
    assert_eq!(animator.current, CharacterAnim::Idle);
    idle(&mut animator, SIT_AFTER_IDLE_S);
    assert_eq!(animator.current, CharacterAnim::SitDown);
    animator.tick(0.21);
    idle(&mut animator, 0.1);
    assert_eq!(animator.current, CharacterAnim::SitIdle);
    // It moves: no stand-up row, it walks.
    animator.note_idle(false, 0.016);
    animator.request_actor_pose(CharacterAnim::Walk, None, false, false);
    assert_eq!(animator.current, CharacterAnim::Walk);
    // And the count starts again.
    idle(&mut animator, SIT_AFTER_IDLE_S * 0.5);
    assert_eq!(animator.current, CharacterAnim::Idle);
}

/// A body at rest shows its side. When it turns round, a sheet with a `front`
/// row shows that row for a moment, and then the side again. A sheet with no
/// such row turns at once.
///
/// Jon, 2026-10-13: "the hall characters should probably default to the side
/// view, maybe they turn to face the player and have the animation move
/// through their front facing view (when the character has one)".
#[test]
fn a_turn_at_rest_goes_through_the_front_row_and_rest_is_the_side_row() {
    let animator_of = |rows: &str| {
        let record: SheetRecord = ron::from_str(&format!(
            r#"(target: "front_fixture", image: "front.png", label_width: 0, frame_width: 16, frame_height: 16, rows: [
                (animation: "idle", row_index: 0, frame_count: 2, duration_ms: 100, duration_secs: 0.1),
                (animation: "walk", row_index: 1, frame_count: 2, duration_ms: 100, duration_secs: 0.1),
                {rows}
            ])"#
        ))
        .expect("the fixture sheet parses");
        let asset = CharacterSpriteAsset {
            texture: Default::default(),
            layout: Default::default(),
            spec: spec_from_record(&record, &SheetTuning::new(1.0, 1)),
            pages: Vec::new(),
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: None,
        };
        CharacterAnimator::new(&asset)
    };
    let mut animator = animator_of(
        r#"(animation: "front", row_index: 2, frame_count: 2, duration_ms: 100, duration_secs: 0.1),
           (animation: "front_talk", row_index: 3, frame_count: 2, duration_ms: 100, duration_secs: 0.1),"#,
    );
    let front = animator.spec.clip_slot(["front"]).expect("the sheet keeps its `front` row");
    let shown = |animator: &CharacterAnimator| animator.showing_clip();
    // One frame of a body at rest that faces `flip`.
    let rest = |animator: &mut CharacterAnimator, flip: bool, dt: f32| {
        animator.note_idle(true, dt);
        animator.request_actor_pose(CharacterAnim::Idle, None, false, false);
        animator.face(flip);
        animator.tick(dt);
    };

    // At rest, and in a conversation: its side.
    rest(&mut animator, false, 0.016);
    assert_eq!(shown(&animator), None, "the first facing of a body is not a turn");
    assert_eq!(animator.current, CharacterAnim::Idle);
    animator.request_actor_pose(CharacterAnim::Idle, None, true, false);
    assert_eq!(shown(&animator), None, "a body in a conversation shows the viewer its front");

    // It turns round: the front row, on the frame of the turn.
    rest(&mut animator, true, 0.016);
    assert_eq!(shown(&animator), Some(front));
    rest(&mut animator, true, 0.1);
    assert_eq!(shown(&animator), Some(front), "the turn ended before its time");
    // And then its side again.
    rest(&mut animator, true, super::super::animator::TURN_THROUGH_FRONT_S);
    rest(&mut animator, true, 0.016);
    assert_eq!(shown(&animator), None, "the body is still turned to the viewer after its turn");

    // A body that walks while it turns does not wait for the turn.
    rest(&mut animator, false, 0.016);
    assert_eq!(shown(&animator), Some(front));
    animator.note_idle(false, 0.016);
    animator.request_actor_pose(CharacterAnim::Walk, None, false, false);
    assert_eq!(shown(&animator), None);
    assert_eq!(animator.current, CharacterAnim::Walk);
    // A body that turns while it walks does not show its front.
    animator.face(true);
    assert_eq!(shown(&animator), None);

    // Control: a sheet with no front row turns at once.
    let mut plain = animator_of("");
    rest(&mut plain, false, 0.016);
    rest(&mut plain, true, 0.016);
    assert_eq!(shown(&plain), None);
    assert_eq!(plain.current, CharacterAnim::Idle);
}

/// When the manifest has a `tuning:` block, `spec_from_record` uses it, not the
/// passed-in `SheetTuning` const.
#[test]
fn spec_from_record_prefers_manifest_tuning_when_present() {
    // Manifest tuning far from the const, so a mix-up is visible.
    let ron_text = r#"
            (
                target: "synthetic_test",
                image: "synthetic_test.png",
                label_width: 0,
                frame_width: 64,
                frame_height: 64,
                tuning: Some((
                    collision_scale: 3.7,
                    frame_sample_inset: 2,
                )),
                rows: [
                    (
                        animation: "idle",
                        row_index: 0,
                        frame_count: 1,
                        duration_ms: 100,
                        duration_secs: 0.1,
                    ),
                ],
            )
        "#;
    let record: SheetRecord = ron::from_str(ron_text).expect("synthetic record parses");
    // A very different const tuning. The manifest values must win.
    let legacy_tuning = SheetTuning::new(99.9, 99);
    let spec = spec_from_record(&record, &legacy_tuning);
    assert!(
        (spec.collision_scale - 3.7).abs() < 1e-5,
        "manifest tuning's collision_scale=3.7 should win over legacy 99.9; got {}",
        spec.collision_scale
    );
    assert_eq!(
        spec.frame_sample_inset, 2,
        "manifest tuning's frame_sample_inset=2 should win over legacy 99",
    );
}

/// When the manifest has no `tuning:` block, `spec_from_record` uses the
/// passed-in const.
#[test]
fn spec_from_record_falls_back_to_const_when_manifest_omits_tuning() {
    let ron_text = r#"
            (
                target: "synthetic_test",
                image: "synthetic_test.png",
                label_width: 0,
                frame_width: 64,
                frame_height: 64,
                rows: [
                    (
                        animation: "idle",
                        row_index: 0,
                        frame_count: 1,
                        duration_ms: 100,
                        duration_secs: 0.1,
                    ),
                ],
            )
        "#;
    let record: SheetRecord = ron::from_str(ron_text).expect("tuning-omitted record parses");
    assert!(record.tuning.is_none());
    let legacy_tuning = SheetTuning::new(2.1, 1);
    let spec = spec_from_record(&record, &legacy_tuning);
    assert!((spec.collision_scale - 2.1).abs() < 1e-5);
    assert_eq!(spec.frame_sample_inset, 1);
}

/// The quad is the body rectangle scaled onto the collision box.
/// `collision_scale` has no effect on it: two very different values must give
/// identical quads.
#[test]
fn a_published_body_sizes_the_quad_and_collision_scale_is_inert() {
    // A 40x80 body off-centre in a 100x120 frame, so a frame-based quad and a
    // body-based quad cannot match.
    let ron_text = r#"
            (
                target: "synthetic_body",
                image: "synthetic_body.png",
                label_width: 0,
                frame_width: 100,
                frame_height: 120,
                body_metrics: Some((
                    body_pixel_bbox: Some((x: 12, y: 30, w: 40, h: 80)),
                )),
                rows: [
                    (
                        animation: "idle",
                        row_index: 0,
                        frame_count: 1,
                        duration_ms: 100,
                        duration_secs: 0.1,
                    ),
                ],
            )
        "#;
    let record: SheetRecord = ron::from_str(ron_text).expect("synthetic body record parses");
    let collision = Vec2::new(20.0, 40.0);

    let timid = spec_from_record(&record, &SheetTuning::new(0.4, 1));
    let absurd = spec_from_record(&record, &SheetTuning::new(9.9, 1));
    let quad = sprite_render_size(&timid, collision);
    assert_eq!(
        quad,
        sprite_render_size(&absurd, collision),
        "collision_scale 0.4 and 9.9 produced different quads, so the field is \
         still sizing characters"
    );

    // The body fills the box exactly: 40x80 body at 0.5 world units per pixel.
    let drawn = Vec2::new(40.0 / 100.0 * quad.x, 80.0 / 120.0 * quad.y);
    assert!(
        (drawn - collision).length() < 1e-4,
        "the drawn body measured {drawn:?} inside a {collision:?} collision box"
    );
    // Uniform scale: the frame aspect is kept, so the art is not stretched.
    assert!(
        ((quad.x / 100.0) - (quad.y / 120.0)).abs() < 1e-4,
        "the quad {quad:?} scales the 100x120 frame by different amounts per axis"
    );
}

/// Sheets with no published body (`creator_lab_props`, `weird_hermit`) keep
/// the old arithmetic. This fallback is the only use of `collision_scale`.
#[test]
fn a_sheet_with_no_published_body_still_reads_collision_scale() {
    let ron_text = r#"
            (
                target: "synthetic_bodyless",
                image: "synthetic_bodyless.png",
                label_width: 0,
                frame_width: 64,
                frame_height: 64,
                rows: [
                    (
                        animation: "idle",
                        row_index: 0,
                        frame_count: 1,
                        duration_ms: 100,
                        duration_secs: 0.1,
                    ),
                ],
            )
        "#;
    let record: SheetRecord = ron::from_str(ron_text).expect("bodyless record parses");
    let collision = Vec2::new(20.0, 40.0);
    let small = sprite_render_size(
        &spec_from_record(&record, &SheetTuning::new(1.0, 1)),
        collision,
    );
    let big = sprite_render_size(
        &spec_from_record(&record, &SheetTuning::new(2.0, 1)),
        collision,
    );
    assert!((big.y - small.y * 2.0).abs() < 1e-4);
}

/// A clip resolves to its row slot, and a missing clip resolves to `None`.
///
/// `CharacterAnim` has no variants for many fighter rows (`smash_forward`,
/// `air_dodge`, `tumble`), so the authored clip name is the key.
///
/// The `None` case is the important one. `row_index_of(name).unwrap_or(0)`
/// draws row zero (idle) for a missing row, which looks like a character that
/// does not swing. The caller must get `None` and fall back to the semantic
/// pose ladder.
#[test]
fn a_clip_chain_resolves_to_a_row_slot_or_to_nothing() {
    let ron_text = r#"
            (
                target: "synthetic_fighter",
                image: "synthetic_fighter.png",
                label_width: 0,
                frame_width: 64,
                frame_height: 64,
                rows: [
                    (
                        animation: "idle",
                        row_index: 0,
                        frame_count: 1,
                        duration_ms: 100,
                        duration_secs: 0.1,
                    ),
                    (
                        animation: "attack_side",
                        row_index: 1,
                        frame_count: 3,
                        duration_ms: 100,
                        duration_secs: 0.1,
                    ),
                    (
                        animation: "slash",
                        row_index: 2,
                        frame_count: 2,
                        duration_ms: 100,
                        duration_secs: 0.1,
                    ),
                    (
                        animation: "smash_forward",
                        row_index: 3,
                        frame_count: 5,
                        duration_ms: 100,
                        duration_secs: 0.1,
                    ),
                ],
            )
        "#;
    let record: SheetRecord = ron::from_str(ron_text).expect("synthetic record parses");
    let spec = spec_from_record(&record, &SheetTuning::new(1.0, 0));

    assert_eq!(
        spec.clip_slot(["smash_forward", "attack_side", "slash"]),
        Some(3),
        "the exact authored row must win over its fallbacks"
    );
    assert_eq!(
        spec.clip_slot(["air_back", "attack_side", "slash"]),
        Some(1),
        "a sheet without the exact row falls through the AUTHORED chain, in order"
    );
    assert_eq!(
        spec.clip_slot(["air_back", "tumble", "knockdown"]),
        None,
        "a sheet with none of the chain must answer NOTHING — row zero here is \
         idle, and drawing idle for a missing attack row looks like a character \
         that does not swing"
    );

    // The slot indexes the real row, so a resolved clip can draw.
    assert_eq!(spec.row_at(3).frame_count, 5, "slot 3 is the 5-frame smash");
    assert_eq!(spec.flat_index_at(3, 2), spec.flat_index_at(3, 0) + 2);
}

/// A playing clip on a trimmed sheet is sized and anchored by the clip's row.
///
/// Both lookups clamp row and frame, so a wrong row gives a misplaced sprite,
/// not an error. Most shipped sheets are trimmed.
///
/// The two rows have very different trims, and the clip row name is unknown to
/// `CharacterAnim::from_name`. Effect sheets (`generic_action_fx`: `hit_hard`,
/// `poof_small`, `release_ring`) are addressable only by row name.
#[test]
fn a_clip_on_a_trimmed_sheet_is_measured_by_the_clip_row() {
    // `trimmed_render`, `FrameTrim`, and `CharacterSpriteAsset` come from
    // `use super::*`.
    use crate::character::{CharacterAnimator, CharacterSpritePage};

    let ron_text = r#"
        (
            target: "synthetic_fx",
            image: "synthetic_fx.png",
            label_width: 0,
            frame_width: 128,
            frame_height: 128,
            rows: [
                (animation: "idle", row_index: 0, frame_count: 2, duration_ms: 100, duration_secs: 0.1,
                 rects: [
                    (x: 0, y: 0, w: 10, h: 10, off: (59, 59)),
                    (x: 16, y: 0, w: 10, h: 10, off: (59, 59)),
                 ]),
                (animation: "hit_hard", row_index: 1, frame_count: 2, duration_ms: 40, duration_secs: 0.04,
                 rects: [
                    (x: 0, y: 32, w: 88, h: 80, off: (20, 24)),
                    (x: 96, y: 32, w: 88, h: 80, off: (20, 24)),
                 ]),
            ],
        )
    "#;
    let record: SheetRecord = ron::from_str(ron_text).expect("synthetic record parses");
    let spec = spec_from_record(&record, &SheetTuning::new(1.0, 1));

    // Both sides of the comparison are observed, so this cannot pass vacuously.
    assert!(spec.is_trimmed(), "the fixture must actually be trimmed");
    let clip_slot = spec
        .clip_slot(["hit_hard"])
        .expect("a row the pose enum does not name must still be reachable by NAME");
    let clip_trim = spec.frame_trim_at(clip_slot, 0);
    let pose_trim = spec.frame_trim(CharacterAnim::Idle, 0);
    assert_ne!(
        clip_trim, pose_trim,
        "fixture is useless unless the two rows disagree about trim"
    );

    let asset = CharacterSpriteAsset {
        texture: Default::default(),
        layout: Default::default(),
        spec: spec.clone(),
        pages: vec![CharacterSpritePage {
            texture: Default::default(),
            layout: Default::default(),
        }],
        requested_tier: Default::default(),
        resolved_tier: Default::default(),
        rigged: None,
    };
    let mut animator = CharacterAnimator::new(&asset);
    let base_size = Vec2::new(128.0, 128.0);
    let base_anchor = Vec2::new(0.0, -0.4);
    animator.ensure_render_basis(base_size, base_anchor);

    animator.request_clip(["hit_hard"], CharacterAnim::Idle);
    assert_eq!(
        animator.current_render(),
        Some(trimmed_render(&clip_trim, base_size, base_anchor)),
        "a playing clip must be measured by its OWN row, not by `current`"
    );

    // Dropping the clip returns to the pose's trim.
    animator.request(CharacterAnim::Idle);
    assert_eq!(
        animator.current_render(),
        Some(trimmed_render(&pose_trim, base_size, base_anchor)),
        "with no clip playing the semantic pose still measures the frame"
    );
}

/// A packed target keeps the facing its artwork was drawn in, and the pack
/// cannot know it: the record a pack synthesizes takes it from the target's
/// base manifest. The shipped pack holds only the groups a runtime reader
/// loads, so the pack here is a catalog of one frame of a left-drawn sheet.
#[test]
fn a_packed_target_keeps_the_facing_its_artwork_was_drawn_in() {
    let content = &crate::test_support::shared_sprites();
    let target = "patent_clerk";
    let base = record_for_sheet_key(&content, target)
        .unwrap_or_else(|| panic!("{target}'s sheet is baked into the sheet table"));
    // Premise: without it the check below passes vacuously.
    assert!(base.authored_faces_left, "{target}'s base manifest must declare its left-drawn artwork");
    let catalog = crate::SpritePackCatalog::parse(&format!(
        r#"{{"page_size": 256, "scale": 1.0, "pages": ["ultrapack_0.png"], "targets": {{"{target}": {{"idle": [
            {{"index": 0, "page": 0, "x": 0, "y": 0, "w": 40, "h": 60, "off": [0, 0], "src": [64, 64], "duration_ms": 100}}
        ]}}}}}}"#
    ))
    .expect("the fixture catalog parses");
    let spec = super::pack_spec_in(&content, &catalog, target, &DEFAULT_TUNING).expect("the packed target has an idle row");
    assert!(spec.authored_faces_left(), "the pack dropped {target}'s drawn facing");
    // Control: a target drawn facing right packs facing right.
    let right = catalog_with(&catalog, "news_board");
    let spec = super::pack_spec_in(&content, &right, "news_board", &DEFAULT_TUNING).expect("the packed target has an idle row");
    assert!(!spec.authored_faces_left(), "a right-drawn sheet was packed as left-drawn");
}

fn catalog_with(catalog: &crate::SpritePackCatalog, target: &str) -> crate::SpritePackCatalog {
    let mut renamed = catalog.clone();
    let entry = renamed.targets.values().next().cloned().expect("the fixture packs one target");
    renamed.targets.clear();
    renamed.targets.insert(target.to_string(), entry);
    renamed
}

/// A character's gameplay body must not depend on the graphics setting.
///
/// Each sheet is published at four tiers (full, `0_5x`, `0_25x`, `potato`),
/// each with its own `body_metrics`. `authored_body` says `body_pixel_bbox` is
/// a gameplay body, and `authored_body_pixel_size` needs it. If tiers disagree,
/// the collision box changes size with the graphics setting.
///
/// This reads the baked index, the same table the runtime reads, not the files.
#[test]
fn a_sheets_gameplay_body_does_not_depend_on_the_graphics_setting() {
    let content = &crate::test_support::shared_sprites();
    const TIERS: [&str; 3] = ["0_5x", "0_25x", "potato"];

    let index = record_index(&content);
    let mut compared = 0usize;
    let mut disagreements: Vec<String> = Vec::new();

    for (target, full) in index.iter() {
        // Full-resolution targets only; tier keys have a suffix.
        if TIERS
            .iter()
            .any(|tier| target.ends_with(&format!(".{tier}")))
        {
            continue;
        }
        for tier in TIERS {
            let Some(reduced) = index.get(&format!("{target}.{tier}")) else {
                continue;
            };
            compared += 1;
            let claim = |record: &SheetRecord| {
                record
                    .body_metrics
                    .as_ref()
                    .is_some_and(|metrics| metrics.authored_body)
            };
            if claim(full) != claim(reduced) {
                disagreements.push(format!(
                    "{target}: full-res authored_body={} but .{tier} says {}",
                    claim(full),
                    claim(reduced),
                ));
            }
        }
    }

    // Zero floor: with no tier variants, or tier keys without suffixes, nothing
    // is compared and the test would pass.
    assert!(
        compared > 100,
        "only {compared} sheet/tier pairs were compared, so this proved almost \
         nothing: either the quality variants are missing from the baked index \
         or their target keys stopped carrying a tier suffix"
    );
    assert!(
        disagreements.is_empty(),
        "a character's gameplay body depends on the graphics setting — one road \
         was regenerated and the other was not. Re-render the full-resolution \
         sheets (`./scripts/regen/sprites.sh --target <name>`), then the tiers:\n{}",
        disagreements.join("\n")
    );
}

/// The art is drawn on its own box, not on the middle of its packed cell.
///
/// A frame is a cell sized by the widest pose, and the art sits where the crop
/// left it. An anchor `x` of zero centres the quad on the cell, so the art is
/// drawn off the collision box by the packing offset.
///
/// `FrameToBody::planting_feet` maps hitbox polygons by `(px - feet.x)`, so
/// hitboxes are measured from the body centre. The art must be measured the
/// same way, or art, hitboxes, and collision box are in different places.
///
/// A body packed near the centre passes with any anchor, so the test needs
/// sheets that are far off-centre.
#[test]
fn a_body_packed_off_centre_is_drawn_on_its_box_and_not_on_its_frame() {
    let content = &crate::test_support::shared_sprites();
    // Far off-centre and near-centre rows together. The near-centre row shows
    // the fix is a correction, not a constant shift for all bodies.
    for (target, min_offset) in [
        ("projectile_polygon", 0.10_f32),
        ("officer", 0.10),
        ("pointed_polygon", 0.0),
    ] {
        // Panic on a missing key; do not skip. A skipped row passes with the
        // defect present.
        let record = record_for_sheet_key(&content, target).unwrap_or_else(|| {
            panic!(
                "`{target}` is not a baked sheet key, so this row asserted \
                 nothing (keys are bare names -- `projectile_polygon`, not \
                 `projectile_polygon_spritesheet`)"
            )
        });
        let metrics = record
            .body_metrics
            .as_ref()
            .unwrap_or_else(|| panic!("{target} publishes body metrics"));
        let feet = metrics
            .feet_pixel
            .unwrap_or_else(|| panic!("{target} publishes a feet pixel"));
        let frame_w = record.frame_width.max(1) as f32;
        // The body centre as a fraction of the frame. This is the value in
        // `feet_anchor_norm.x`, recomputed from the feet pixel so the test does
        // not read back the field under test.
        let want = feet.x / frame_w - 0.5;
        assert!(
            want.abs() >= min_offset,
            "{target} is only {:.1}% off its frame centre, so it cannot tell a \
             body-centred anchor from a frame-centred one — this row was chosen \
             to be the case that can fail",
            want.abs() * 100.0,
        );

        let spec = spec_from_record(record, &SheetTuning::default());
        let collision = Vec2::new(40.0, 80.0);
        let anchor =
            feet_anchor_for_render_size(&spec, collision, sprite_render_size(&spec, collision));
        // The tolerance admits only authoring rounding. Some sheets store a
        // `feet_anchor_norm.x` that differs from the feet pixel in the third
        // decimal (the officer: -0.250000 against -0.248466). `0.01` is well
        // above that drift and well below the defect.
        assert!(
            (anchor.0.x - want).abs() < 0.01,
            "{target}: the sprite anchors at x={:.6} but its body sits at x={:.6} \
             of the frame — the quad is centred on the packed cell, so the art is \
             drawn {:.1}% of a {frame_w}px frame away from the box that represents it",
            anchor.0.x,
            want,
            (anchor.0.x - want).abs() * 100.0,
        );
    }
}

/// Split baked sheet keys by the tier marker that
/// `build.rs::baked_key_for_path` appends. Return the bare roots under each
/// marker (`""` for the base tier).
///
/// Split on the last dot, and only for the three known markers. A root can
/// contain dots, and a key that only looks like it has a marker is a base-tier
/// sheet.
fn tier_partition<'a>(
    keys: impl Iterator<Item = &'a str>,
) -> std::collections::BTreeMap<&'a str, std::collections::BTreeSet<&'a str>> {
    let mut out: std::collections::BTreeMap<&str, std::collections::BTreeSet<&str>> =
        std::collections::BTreeMap::new();
    for key in keys {
        let (root, marker) = ["0_5x", "0_25x", "potato"]
            .into_iter()
            .find_map(|marker| {
                key.strip_suffix(marker)
                    .and_then(|head| head.strip_suffix('.').map(|root| (root, marker)))
            })
            .unwrap_or((key, ""));
        out.entry(marker).or_default().insert(root);
    }
    out
}

/// The Bevy resource's index and [`record_index`] are the same map, built twice
/// over the same baked table.
///
/// `attack_hitbox::warm_file_root_registry` says the two are different
/// registries. [`record_index`] says it calls [`crate::index_baked_table`] so
/// they agree. This test checks it: if the indices diverge, it fails.
///
/// Records are compared through `{:?}` because [`crate::SheetRecord`] does not
/// derive `PartialEq`. `BodyMetrics::animations` and `FrameRect::anchors` are
/// `BTreeMap`s so `Debug` output has a stable order; a `HashMap` gives false
/// differences.
///
/// NaN: `{:?}` prints `NaN`, so two NaNs compare equal as strings. This is
/// more lenient than `PartialEq`, which is safe: both indices parsed the same
/// RON, and agreement is what the test checks.
#[test]
fn the_registry_and_the_record_index_are_one_map_built_twice() {
    let content = &crate::test_support::shared_sprites();
    let index = record_index(&content);
    let registry =
        crate::SheetRegistry::from_baked_table(crate::baked_sheet_rons::sheet_rons(&content));

    // Anti-vacuity check first: two empty maps are equal.
    //
    // `build.rs` bakes four sibling directories into one key space and tags
    // three with `.0_5x` / `.0_25x` / `.potato`. A correctly globbed tree has
    // the same names in all four tiers. A glob that lost a directory, matched
    // a different tree, or caught a tier mid-publish fails this. The check
    // follows the roster, not a fixed count.
    let tiers = tier_partition(index.keys().map(String::as_str));
    let base = tiers.get("").cloned().unwrap_or_default();
    for marker in ["0_5x", "0_25x", "potato"] {
        let variant = tiers.get(marker).cloned().unwrap_or_default();
        let unpublished: Vec<&str> = base.difference(&variant).copied().collect();
        let orphaned: Vec<&str> = variant.difference(&base).copied().collect();
        assert!(
            unpublished.is_empty() && orphaned.is_empty(),
            "the `{marker}` tier does not publish the same sheets as the base tier: \
             {} in the base tier with no `{marker}` variant (e.g. {:?}), {} `{marker}` \
             variants with no base sheet (e.g. {:?}). `build.rs` globs four sibling \
             directories into one key space, so four tiers holding the same names is \
             how a correctly-globbed tree states itself -- a glob that matched a \
             different tree, lost a directory, or caught a tier mid-publish breaks \
             here.",
            unpublished.len(),
            &unpublished[..unpublished.len().min(5)],
            orphaned.len(),
            &orphaned[..orphaned.len().min(5)],
        );
    }

    // A uniform halving keeps the tiers in agreement, so also check a size.
    // 150 is below the roster's sheet count and well above half of it. Derive
    // the value from the roster (`scripts/regen/sprites.sh`), not this machine.
    assert!(
        base.len() > 150,
        "the base tier holds {} sheet(s), below the floor of 150 -- the publish \
         roster claims 175, so either the baked table did not compile in (every \
         comparison below would pass vacuously) or the glob matched a truncated \
         tree. `find game/ambition_content_library/generated/runtime/sprites \
         -name '*_spritesheet.ron' | wc -l` is the one-line check.",
        base.len(),
    );
    assert_eq!(
        registry.len(),
        index.len(),
        "the registry and the record index disagree about how many sheets exist \
         before a single key is compared -- same vacuity, other side",
    );

    // Check both directions. A subset test passes when one side drops keys.
    let missing: Vec<&str> = index
        .keys()
        .filter(|key| registry.get(key).is_none())
        .map(String::as_str)
        .collect();
    let extra: Vec<&str> = registry
        .iter()
        .map(|(key, _)| key)
        .filter(|key| !index.contains_key(*key))
        .collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "the two indices over one baked table disagree on WHICH sheets exist.\n  \
         {} key(s) only in record_index: {:?}\n  \
         {} key(s) only in the registry: {:?}\n  \
         ⇒ they are not the same map, and whichever caller holds the smaller one \
         is answering lookups it should not.",
        missing.len(),
        missing.iter().take(8).collect::<Vec<_>>(),
        extra.len(),
        extra.iter().take(8).collect::<Vec<_>>(),
    );

    // Compare records, not only keys: the same key can answer a different
    // record (one index once gave `tech_bro_disruptor`'s page for `robot`).
    let mut differing: Vec<String> = Vec::new();
    for (key, mine) in index.iter() {
        let theirs = registry.get(key).expect("key sets agreed above");
        if format!("{mine:?}") != format!("{theirs:?}") {
            differing.push(key.clone());
        }
    }
    assert!(
        differing.is_empty(),
        "{} key(s) resolve to DIFFERENT records in the two indices (first {:?}) \
         — same keys, different answers, which is worse than a missing key \
         because every caller believes it looked the sheet up correctly",
        differing.len(),
        differing.iter().take(8).collect::<Vec<_>>(),
    );
}

/// A control for the comparison in
/// `the_registry_and_the_record_index_are_one_map_built_twice`.
///
/// On a checkout with no published sheets, that test fails its floor before
/// the comparisons run. This synthetic two-record table exercises them.
#[test]
fn the_index_comparison_can_tell_two_tables_apart() {
    // The record has a populated `animations` map with keys in unsorted
    // order. Empty maps print the same under any order, so they could not
    // catch a map with unstable iteration order.
    fn one(target: &str, image: &str) -> String {
        format!(
            "[(target: \"{target}\", image: \"{image}\", label_width: 0, \
              frame_width: 64, frame_height: 64, rows: [], \
              body_metrics: Some((animations: {{ \
                \"side_sweep\": (), \"rest\": (), \"floor_slam\": (), \"idle\": (), \
                \"hit\": () }})))]"
        )
    }
    let a_text = one("alpha", "alpha.png");
    let b_text = one("beta", "beta.png");
    let same = crate::SheetRegistry::from_baked_table(&[
        ("alpha", a_text.as_str()),
        ("beta", b_text.as_str()),
    ]);
    let twin = crate::SheetRegistry::from_baked_table(&[
        ("alpha", a_text.as_str()),
        ("beta", b_text.as_str()),
    ]);
    assert_eq!(same.len(), 2, "premise: the synthetic table indexes");
    // Floor on the fixture: if the parser dropped `body_metrics`, the maps
    // would be empty and this control would check nothing.
    assert!(
        same.get("alpha")
            .and_then(|r| r.body_metrics.as_ref())
            .is_some_and(|m| m.animations().len() >= 5),
        "the synthetic record did not parse its `animations` map, so this \
         control is back to comparing empty maps — which is what it exists to \
         stop doing"
    );

    // Same inputs agree: no false differences.
    for (key, record) in same.iter() {
        assert_eq!(
            format!("{record:?}"),
            format!("{:?}", twin.get(key).expect("the twin holds every key")),
            "{key}: identical tables must produce identical records"
        );
    }

    // Different inputs disagree: the comparison can fail.
    let changed = one("alpha", "DIFFERENT.png");
    let other = crate::SheetRegistry::from_baked_table(&[("alpha", changed.as_str())]);
    assert_ne!(
        format!("{:?}", same.get("alpha").expect("premise")),
        format!("{:?}", other.get("alpha").expect("premise")),
        "a record whose image differs must compare UNEQUAL, or the {{:?}} proxy \
         is blind and the sibling test proves nothing"
    );
    let missing: Vec<&str> = same
        .iter()
        .map(|(key, _)| key)
        .filter(|k| other.get(k).is_none())
        .collect();
    assert_eq!(
        missing,
        ["beta"],
        "the key-set comparison must notice a key the other side lacks"
    );
}

/// A move's row is drawn at the MOVE's progress, not the sheet's frame clock.
///
/// The case that caused it: the player's forward tilt is a 3-frame 60 ms row
/// (180 ms) on a 310 ms move. On the sheet's clock the row reached its last
/// frame at 120 ms and froze there for the rest of the move; slaved, each frame
/// owns a third of the move. The unslaved run is asserted too, so the test
/// cannot pass on a row that happens to agree with both.
#[test]
fn a_clip_slaved_to_a_move_is_drawn_at_the_moves_progress() {
    use crate::character::{CharacterAnimator, CharacterSpritePage};

    let ron_text = r#"
        (
            target: "synthetic_fighter",
            image: "synthetic_fighter.png",
            label_width: 0,
            frame_width: 64,
            frame_height: 64,
            rows: [
                (animation: "idle", row_index: 0, frame_count: 1, duration_ms: 100, duration_secs: 0.1,
                 rects: [(x: 0, y: 0, w: 64, h: 64)]),
                (animation: "attack_side", row_index: 1, frame_count: 3, duration_ms: 60, duration_secs: 0.06,
                 rects: [
                    (x: 0, y: 64, w: 64, h: 64),
                    (x: 64, y: 64, w: 64, h: 64),
                    (x: 128, y: 64, w: 64, h: 64),
                 ]),
            ],
        )
    "#;
    let record: SheetRecord = ron::from_str(ron_text).expect("synthetic record parses");
    let spec = spec_from_record(&record, &SheetTuning::new(1.0, 1));
    let asset = CharacterSpriteAsset {
        texture: Default::default(),
        layout: Default::default(),
        spec: spec.clone(),
        pages: vec![CharacterSpritePage {
            texture: Default::default(),
            layout: Default::default(),
        }],
        requested_tier: Default::default(),
        resolved_tier: Default::default(),
        rigged: None,
    };
    let slot = spec.clip_slot(["attack_side"]).expect("the row resolves by name");
    let mut clocked = CharacterAnimator::new(&asset);
    for (elapsed, looping, frame) in [(0.07, false, 1), (0.14, false, 2), (0.02, false, 0), (0.25, true, 1), (1.0, false, 2)] {
        clocked.request_clip(["attack_side"], CharacterAnim::Idle);
        clocked.slave_clip_to_seconds(elapsed, looping);
        assert_eq!(clocked.tick(0.5), spec.flat_index_at(slot, frame), "external clock at {elapsed}, looping={looping}");
    }
    clocked.slave_clip_to_seconds(0.15, true);
    assert_eq!(clocked.tick(0.0), spec.flat_index_at(slot, 2));
    assert!((clocked.frame_phase() - 0.5).abs() < 0.0001, "the last frame interpolates to the first");
    assert!(!clocked.clip_finished());
    clocked.slave_clip_to_seconds(0.15, false);
    assert_eq!(clocked.tick(0.0), spec.flat_index_at(slot, 2));
    assert_eq!(clocked.frame_phase(), 0.0, "a one-shot holds its last frame");
    let move_s = 0.31_f32;
    let dt = 0.01_f32;

    // Played on the sheet's own clock: frozen on the last frame by 120 ms.
    let mut free = CharacterAnimator::new(&asset);
    // Slaved to the move.
    let mut slaved = CharacterAnimator::new(&asset);
    let mut free_at_150 = None;
    let mut slaved_frames = Vec::new();
    let mut t = 0.0_f32;
    while t < move_s {
        free.request_clip(["attack_side"], CharacterAnim::Idle);
        free.slave_clip_to(None);
        let free_index = free.tick(dt);
        slaved.request_clip(["attack_side"], CharacterAnim::Idle);
        slaved.slave_clip_to(Some(t / move_s));
        let slaved_index = slaved.tick(dt);
        if (t - 0.15).abs() < dt * 0.5 {
            free_at_150 = Some(free_index);
        }
        slaved_frames.push(slaved_index - spec.flat_index_at(slot, 0));
        t += dt;
    }
    assert_eq!(
        free_at_150,
        Some(spec.flat_index_at(slot, 2)),
        "premise: on its own clock the 180 ms row is already on its last frame at 150 ms"
    );
    let at = |seconds: f32| slaved_frames[(seconds / dt).round() as usize];
    assert_eq!(at(0.05), 0, "the first third of the move draws frame 0");
    assert_eq!(at(0.15), 1, "the middle third draws frame 1");
    assert_eq!(at(0.25), 2, "the last third draws frame 2");

    let mut looping_asset = asset.clone();
    let looping_record = ron::from_str(&ron_text.replace("duration_secs: 0.06,", "duration_secs: 0.06, looping: Some(true),"))
        .expect("the published loop rule parses");
    looping_asset.spec = spec_from_record(&looping_record, &SheetTuning::new(1.0, 1));
    let mut named = CharacterAnimator::new(&looping_asset);
    named.request_clip(["attack_side"], CharacterAnim::Idle);
    let mut semantic = CharacterAnimator::new(&looping_asset);
    semantic.request(CharacterAnim::AttackSide);
    for cursor in [&mut named, &mut semantic] {
        assert_eq!(cursor.tick(0.241), spec.flat_index_at(slot, 1));
    }
    named.slave_clip_to(Some(1.0));
    assert_eq!(named.tick(0.5), spec.flat_index_at(slot, 2));
    named.request_clip(["attack_side"], CharacterAnim::Idle);
    named.slave_clip_to(None);
    assert_eq!(named.tick(0.061), spec.flat_index_at(slot, 0), "the row's loop resumes after release");

    // Action time uses the selected row's loop rule, including the tween
    // from the last cell back to the first.
    named.note_clip_occurrence(Some(1));
    named.slave_clip_to_action_time(0.15);
    assert_eq!(named.tick(0.5), spec.flat_index_at(slot, 2));
    assert!((named.frame_phase() - 0.5).abs() < 0.0001);
    named.slave_clip_to_action_time(0.241);
    assert_eq!(named.tick(0.5), spec.flat_index_at(slot, 1));
    assert_eq!(named.action_clip_time(), Some((1, 0.241)));
    clocked.slave_clip_to_action_time(0.241);
    assert_eq!(clocked.tick(0.5), spec.flat_index_at(slot, 2));
    assert_eq!(clocked.frame_phase(), 0.0);

    // A phase is ignored when no clip row is showing: the semantic pose keeps
    // its own clock rather than being indexed by a move it is not drawing.
    let mut posed = CharacterAnimator::new(&asset);
    posed.request(CharacterAnim::Idle);
    posed.slave_clip_to(Some(0.9));
    assert_eq!(posed.tick(dt), spec.flat_index(CharacterAnim::Idle, 0));
}

/// A sheet drawn from both sides answers a flip with its MIRROR row.
///
/// The player robot's antenna rises from one ear, so flipping the authored row
/// moved it to the other; the sheet publishes each row a second time drawn
/// from the robot's other side (`mirror_of`). Facing the non-authored way must
/// draw that row, unflipped, with the feet anchor mirrored — and a sheet with
/// no mirror rows must keep flipping exactly as before.
#[test]
fn a_mirror_row_is_drawn_instead_of_flipping_its_original() {
    use crate::character::{CharacterAnimator, CharacterSpritePage};

    let ron_text = r#"
        (
            target: "synthetic_asymmetric",
            image: "synthetic_asymmetric.png",
            label_width: 0,
            frame_width: 64,
            frame_height: 64,
            rows: [
                (animation: "idle", row_index: 0, frame_count: 2, duration_ms: 100, duration_secs: 0.1,
                 looping: Some(false),
                 rects: [
                    (x: 0, y: 0, w: 20, h: 40, off: (10, 20)),
                    (x: 32, y: 0, w: 20, h: 40, off: (10, 20)),
                 ]),
                (animation: "idle~mirrored", row_index: 1, frame_count: 2, duration_ms: 100,
                 duration_secs: 0.1, mirror_of: Some("idle"),
                 rects: [
                    (x: 0, y: 64, w: 20, h: 40, off: (34, 20)),
                    (x: 32, y: 64, w: 20, h: 40, off: (34, 20)),
                 ]),
            ],
        )
    "#;
    let record: SheetRecord = ron::from_str(ron_text).expect("synthetic record parses");
    let spec = spec_from_record(&record, &SheetTuning::new(1.0, 1));
    let asset = CharacterSpriteAsset {
        texture: Default::default(),
        layout: Default::default(),
        spec: spec.clone(),
        pages: vec![CharacterSpritePage {
            texture: Default::default(),
            layout: Default::default(),
        }],
        requested_tier: Default::default(),
        resolved_tier: Default::default(),
        rigged: None,
    };
    let base_size = Vec2::new(64.0, 64.0);
    let base_anchor = Vec2::new(0.1, -0.4);

    // Facing the authored way: the authored row, no flip.
    let mut right = CharacterAnimator::new(&asset);
    right.ensure_render_basis(base_size, base_anchor);
    right.request(CharacterAnim::Idle);
    assert!(!right.face(false));
    assert_eq!(right.tick(0.0), spec.flat_index_at(0, 0));

    // Facing the other way: the MIRROR row, and no texture flip.
    let mut left = CharacterAnimator::new(&asset);
    left.ensure_render_basis(base_size, base_anchor);
    left.request(CharacterAnim::Idle);
    assert!(!left.face(true), "a mirrored row must not also be flipped");
    assert_eq!(left.tick(0.0), spec.flat_index_at(1, 0), "draws the mirror row");
    assert_eq!(left.drawn_row(), Some(1));

    // The mirrored frame lands where a flip of the authored frame would: the
    // authored render's anchor, x negated.
    let (size_r, anchor_r) = right.current_render().expect("trimmed");
    let (size_l, anchor_l) = left.current_render().expect("trimmed");
    assert_eq!(size_r, size_l);
    assert!((anchor_l.x + anchor_r.x).abs() < 1e-5, "{anchor_l:?} vs {anchor_r:?}");
    assert!((anchor_l.y - anchor_r.y).abs() < 1e-5);
    assert_eq!(right.tick(0.31), spec.flat_index_at(0, 1));
    assert_eq!(left.tick(0.31), spec.flat_index_at(1, 1));

    // A clip row with no mirror still flips.
    let symmetric = spec_from_record(
        &ron::from_str::<SheetRecord>(
            &ron_text.replace("mirror_of: Some(\"idle\"),", ""),
        )
        .expect("parses"),
        &SheetTuning::new(1.0, 1),
    );
    assert!(!symmetric.has_mirror_rows());
    let mut plain = CharacterAnimator::new(&CharacterSpriteAsset { spec: symmetric, ..asset.clone() });
    plain.request(CharacterAnim::Idle);
    assert!(plain.face(true), "a sheet without mirror rows keeps flipping");
}

#[test]
fn preparing_a_sheet_refuses_invalid_facing_pairs() {
    let prepare = |rows: &str| {
        spec_from_manifest_text("paired", &format!(
            r#"[(target: "paired", image: "paired.png", label_width: 0, frame_width: 32, frame_height: 32,
                 rows: [(animation: "idle", row_index: 0, frame_count: 2, duration_ms: 80, duration_secs: 0.08), {rows}])]"#
        ))
    };
    let left = r#"(animation: "idle~left", row_index: 1, frame_count: 2, duration_ms: 80,
        duration_secs: 0.08, mirror_of: Some("idle"))"#;
    assert!(prepare(left).unwrap().has_mirror_rows());
    for (rows, reason) in [
        (left.replace("Some(\"idle\")", "Some(\"missing\")"), "missing row"),
        (left.replace("Some(\"idle\")", "Some(\"idle~left\")"), "canonical row"),
        (left.replace("frame_count: 2", "frame_count: 1"), "same frame count and duration"),
        (left.replace("duration_ms: 80", "duration_ms: 81"), "same frame count and duration"),
        (format!("{left}, {}", left.replace("idle~left", "idle~other")), "More than one mirror"),
        (format!("{left}, {}", left.replace("Some(\"idle\")", "Some(\"idle~left\")").replace("animation: \"idle~left\"", "animation: \"chained\"")), "canonical row"),
    ] {
        let error = prepare(&rows).err().expect("invalid mirror pair");
        assert!(error.contains("paired") && error.contains(reason), "{error}");
    }
}

/// `fitted_render_size` is the renderer's rule for a baked sheet that
/// publishes an idle body, whatever tuning the catalog gives the sheet; a
/// sheet with no record has no answer.
#[test]
fn the_fitted_quad_of_a_sheet_is_the_renderers_fit_under_any_tuning() {
    let content = &crate::test_support::shared_sprites();
    let standing = Vec2::new(30.0, 48.0);
    for target in ["kernel_guide", "companion_dog", "pirate_raider"] {
        let fitted = fitted_render_size(&content, target, standing)
            .unwrap_or_else(|| panic!("the baked `{target}` sheet publishes an idle body"));
        for tuning in [SheetTuning::default(), SheetTuning::new(2.1, 1)] {
            let spec = try_load_spec_for_target(&content, target, &tuning).expect("the sheet loads");
            assert_eq!(fitted, sprite_render_size(&spec, standing), "`{target}`");
        }
    }
    assert_eq!(fitted_render_size(&content, "no_such_sheet", standing), None);
}

/// The animator keeps the pose a body asked for apart from the pose its sheet
/// has for it, and for how long the body has asked. A sheet with no blink row
/// draws its idle for a blink, and the body performs a blink all the same.
#[test]
fn the_animator_keeps_the_pose_a_body_asked_for_and_for_how_long() {
    use crate::character::CharacterAnim;
    let mut animator = social_animator();
    animator.request(CharacterAnim::BlinkOut);
    assert_eq!(animator.current, CharacterAnim::Idle, "premise: the fixture has no blink row");
    assert_eq!(animator.asked(), (CharacterAnim::BlinkOut, 0.0));
    animator.tick(0.2);
    // The same request again is the same request: its clock goes on.
    animator.request(CharacterAnim::BlinkOut);
    animator.tick(0.1);
    let (asked, asked_for) = animator.asked();
    assert_eq!(asked, CharacterAnim::BlinkOut);
    assert!((asked_for - 0.3).abs() < 1e-5, "{asked_for}");
    animator.request(CharacterAnim::Walk);
    assert_eq!(animator.asked(), (CharacterAnim::Walk, 0.0));
    // A clip is played for the pose behind it.
    animator.request_clip(["sit_down"], CharacterAnim::BlinkIn);
    assert_eq!(animator.asked().0, CharacterAnim::BlinkIn);
}

/// A sheet with no `sprint` row draws a sprint as its run, and the run goes
/// on through the change without a restart: a body that comes up to its top
/// speed looks the same as before the row existed. A sheet that draws the
/// row shows it.
#[test]
fn a_sprint_draws_the_run_on_a_sheet_without_a_sprint_row() {
    let animator_of = |rows: &str| {
        let record: SheetRecord = ron::from_str(&format!(
            r#"(target: "sprint_fixture", image: "sprint.png", label_width: 0, frame_width: 16, frame_height: 16, rows: [
                (animation: "idle", row_index: 0, frame_count: 1, duration_ms: 100, duration_secs: 0.1),
                (animation: "walk", row_index: 1, frame_count: 4, duration_ms: 100, duration_secs: 0.1),
                {rows}
            ])"#
        ))
        .expect("the fixture sheet parses");
        let asset = CharacterSpriteAsset {
            texture: Default::default(),
            layout: Default::default(),
            spec: spec_from_record(&record, &SheetTuning::new(1.0, 1)),
            pages: Vec::new(),
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: None,
        };
        CharacterAnimator::new(&asset)
    };
    let run = r#"(animation: "run", row_index: 2, frame_count: 4, duration_ms: 100, duration_secs: 0.1),"#;

    let mut plain = animator_of(run);
    assert_eq!(plain.spec.resolve_anim(CharacterAnim::Sprint), CharacterAnim::Run);
    plain.request(CharacterAnim::Run);
    plain.tick(0.25);
    let before = (plain.frame, plain.elapsed);
    plain.request(CharacterAnim::Sprint);
    assert_eq!(plain.current, CharacterAnim::Run);
    assert_eq!((plain.frame, plain.elapsed), before, "the run started again when the body sprinted");

    // With neither row, a sprint goes down the same ladder as a run.
    let walker = animator_of("");
    assert_eq!(walker.spec.resolve_anim(CharacterAnim::Sprint), CharacterAnim::Walk);

    let drawn = animator_of(&format!(
        r#"{run}
           (animation: "sprint", row_index: 3, frame_count: 4, duration_ms: 50, duration_secs: 0.05),"#
    ));
    assert_eq!(drawn.spec.resolve_anim(CharacterAnim::Sprint), CharacterAnim::Sprint);
    assert_eq!(drawn.spec.resolve_anim(CharacterAnim::Run), CharacterAnim::Run);
}

/// The hot combat path must not change the quad's dimensions when it stops
/// cloning every `SheetRow` just to calculate a render size.
#[test]
fn borrowed_render_size_matches_owned_spec_across_baked_sheets() {
    let content = crate::test_support::shared_sprites();
    let sample_keys = ["player_robot_v3", "robot", "solid_snake"];
    let mut checked = 0;
    for key in sample_keys {
        let Some(record) = record_for_sheet_key(&content, key) else { continue; };
        for tuning in [SheetTuning::default(), SheetTuning::new(2.1, 1)] {
            let owned = spec_from_record(record, &tuning);
            for collision in [Vec2::new(30.0, 48.0), Vec2::new(12.0, 18.0)] {
                let expected = sprite_render_size(&owned, collision);
                let actual = sprite_render_size_for_record(record, &tuning, collision);
                assert_eq!(actual, expected, "{key} tuning={tuning:?} collision={collision:?}");
                checked += 1;
            }
        }
    }
    assert!(checked >= 8, "expected to compare at least two shipped sheets");
}

/// A manifest with no measured body uses catalog tuning, and a manifest with
/// authored tuning takes precedence over the catalog, including in the fast path.
#[test]
fn borrowed_render_size_respects_fallback_and_authored_tuning() {
    for override_tuning in [false, true] {
        let tuning_text = if override_tuning {
            "tuning: Some((collision_scale: 3.7, frame_sample_inset: 2)),"
        } else {
            ""
        };
        let record: SheetRecord = ron::from_str(&format!(r#"(
            target: "test", image: "test.png", label_width: 0,
            frame_width: 64, frame_height: 72,
            {tuning_text}
            rows: [(animation: "idle", row_index: 0, frame_count: 1,
                duration_ms: 100, duration_secs: 0.1)],
        )"#)).expect("fallback sheet parses");
        let tuning = SheetTuning::new(2.1, 1);
        let collision = Vec2::new(22.0, 48.0);
        let owned = spec_from_record(&record, &tuning);
        assert_eq!(sprite_render_size_for_record(&record, &tuning, collision),
            sprite_render_size(&owned, collision));
    }
}

/// The published frame pages decide residency. A baked row can cross pages;
/// a part row must not cause a baked image request.
#[test]
fn named_baked_rows_keep_all_their_pages_without_loading_part_rows() {
    let record: SheetRecord = ron::from_str(r#"(
        target: "mixed_pages", image: "page_0.png",
        images: ["page_0.png", "page_1.png", "page_2.png"],
        label_width: 0, frame_width: 32, frame_height: 32,
        rows: [
            (animation: "idle", row_index: 0, frame_count: 1,
             duration_ms: 100, duration_secs: 0.1,
             rects: [(x: 0, y: 0, w: 32, h: 32, page: 0)]),
            (animation: "slash", row_index: 1, frame_count: 2,
             duration_ms: 100, duration_secs: 0.1,
             rects: [(x: 0, y: 0, w: 32, h: 32, page: 2),
                     (x: 0, y: 0, w: 32, h: 32, page: 1)]),
        ],
    )"#).expect("a multi-page sheet parses");
    let spec = spec_from_record(&record, &SheetTuning::default());
    assert_eq!(spec.used_pages().into_iter().collect::<Vec<_>>(), vec![0, 1, 2]);
    assert_eq!(spec.pages_for_rows(["slash"]).into_iter().collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!(spec.pages_for_rows(["idle"]).into_iter().collect::<Vec<_>>(), vec![0]);
    assert!(spec.pages_for_rows(["absent"]).is_empty());
    assert_eq!(spec.pages_for_rows(["idle", "slash"]), spec.used_pages());
}

/// A body that speaks draws the talk row of its posture, or else the face of the
/// standing one on its own row, or else its own row. An action keeps its picture.
#[test]
fn a_speaker_is_drawn_for_its_posture() {
    use crate::character::SocialDraw::{self, FaceOf, Rest, Row};
    let speaks = |rows: &[&str], asked: Option<&str>, anim: CharacterAnim, act: &str| -> Option<SocialDraw> {
        let mut animator = social_animator();
        let mut record = SheetRecord::clone(&animator.spec.record);
        record.sits_on_ground = false;
        let like = record.rows[0].clone();
        record.rows = rows.iter().map(|row| crate::SheetRow { animation: (*row).into(), ..like.clone() }).collect();
        animator.spec = spec_from_record(&record, &SheetTuning::default());
        let slot = asked.map(|row| rows.iter().position(|name| *name == row).unwrap());
        if asked == Some("slash") {
            assert_eq!(animator.social_draw(anim, slot, act, true), Some(FaceOf(1)));
        }
        animator.social_draw(anim, slot, act, false)
    };
    const IDLE: CharacterAnim = CharacterAnim::Idle;
    assert_eq!(speaks(&["idle", "talk"], None, IDLE, "talk"), Some(Row(1)));
    assert_eq!(speaks(&["idle", "talk", "shrug"], None, IDLE, "shrug"), Some(Row(2)));
    assert_eq!(speaks(&["idle", "talk"], None, IDLE, "shrug"), Some(Row(1)), "a gesture it does not have");
    assert_eq!(speaks(&["idle"], None, IDLE, "talk"), Some(Rest));
    let seat = Some("chair_sit_idle");
    assert_eq!(speaks(&["idle", "talk", "chair_sit_idle", "chair_talk"], seat, IDLE, "talk"), Some(Row(3)));
    assert_eq!(speaks(&["idle", "talk", "chair_sit_idle"], seat, IDLE, "talk"), Some(FaceOf(1)));
    assert_eq!(speaks(&["idle", "chair_sit_idle"], seat, IDLE, "talk"), Some(Rest));
    assert_eq!(speaks(&["idle", "talk", "lie_awake", "lie_talk"], Some("lie_awake"), IDLE, "talk"), Some(Row(3)));
    assert_eq!(speaks(&["idle", "talk", "sleep"], Some("sleep"), IDLE, "talk"), Some(Rest));
    assert_eq!(speaks(&["idle", "talk", "walk"], None, CharacterAnim::Walk, "talk"), Some(FaceOf(1)), "its gait stays");
    assert_eq!(speaks(&["idle", "talk", "slash"], Some("slash"), IDLE, "talk"), None);
    assert_eq!(speaks(&["idle", "talk", "death"], None, CharacterAnim::Death, "talk"), None);
}
