//! Tests pinning each boss sheet's row count + frame dimensions to its published layout.

use ambition_sprite_sheet::boss::*;
use bevy::prelude::*;

use ambition_sprite_sheet::character::sheets::record_for_sheet_key;

/// The shipped layouts, read from `boss_sheets.ron` through the catalog.
fn content_sheet(key: &str) -> BossSheetSpec {
    crate::test_boss_catalog().sheet_for_key(key)
}

/// The gradient sentinel's layout, the provider's fallback sheet. Its one
/// reader is `boss_sheets.ron`.
fn sentinel_sheet() -> BossSheetSpec {
    content_sheet("gradient_sentinel")
}


/// Page-local flat atlas index via the shared frame algebra over the const's
/// grid-only synthetic record — the same path the runtime takes when no
/// published sheet RON exists.
fn const_flat(spec: &BossSheetSpec, anim: BossAnim, frame: usize) -> usize {
    spec.synth_record("x.png")
        .flat_index_in_page(BossRowBinding::positional(spec).record_row(spec, anim), frame)
}

/// Number of atlas cells the const's grid produces through the shared algebra.
fn const_atlas_len(spec: &BossSheetSpec) -> usize {
    spec.synth_record("x.png")
        .atlas_page(0, spec.frame_sample_inset)
        .rects
        .len()
}

#[test]
fn boss_sheet_render_basis_diverges_from_the_baked_sheet_dims() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    // The boss render draws at `spec.render_size(kin.size)`, where the loaded
    // spec's frame dims come from the baked sheet record; gameplay's const
    // `render_size` uses the const dims. `render_size` height is
    // collision-scale-only, so only the width (frame aspect fw/fh) can differ.
    //
    // This is why the boss stores the seed render basis and the render keeps
    // its own `spec.render_size(seed)`: the const and baked aspects differ for
    // real bosses, so a const-derived `ActorRenderSize` would resize the
    // sprite.
    let known_divergent = [
        ("boss", sentinel_sheet()),
        ("mockingbird_boss", content_sheet("mockingbird")),
    ];
    let mut any_divergent = false;
    for (target, spec) in known_divergent {
        let Some(record) = record_for_sheet_key(&sprite_content, target) else {
            continue;
        };
        if spec.frame_width as u64 * record.frame_height as u64
            != spec.frame_height as u64 * record.frame_width as u64
        {
            any_divergent = true;
        }
    }
    assert!(
        any_divergent,
        "const vs baked sheet aspects now AGREE — the AS4b seed-render-basis workaround \
         may be replaceable with a const-derived ActorRenderSize; revisit E33/AD3.",
    );
}

#[test]
fn boss_sheet_has_seven_animation_rows() {
    // The enum has 7 variants and the spec has 7 rows; if these
    // ever drift, indexing by `anim as usize` would panic at
    // runtime.
    assert_eq!(sentinel_sheet().rows.len(), 7);
}

#[test]
fn fsm_and_trex_sheets_match_their_published_layouts() {
    // FSM: 7 named rows, every BossAnim used once (pulse/dive/grasp follow,
    // pinned by name). The row mapping (not the
    // pixel dims, which the published RON overrides) is what drift would
    // break: the boss would render frames from the wrong row.
    assert_eq!(content_sheet("flying_spaghetti_monster_boss").rows.len(), 7);
    assert_eq!(content_sheet("flying_spaghetti_monster_boss").frame_width, 748);
    assert_eq!(content_sheet("flying_spaghetti_monster_boss").frame_height, 696);
    assert_eq!(
        content_sheet("flying_spaghetti_monster_boss").frame_count(BossAnim::Rest),
        6
    );
    assert_eq!(
        content_sheet("flying_spaghetti_monster_boss").frame_count(BossAnim::Death),
        8
    );
    assert!(content_sheet("flying_spaghetti_monster_boss").body_centered, "FSM floats");
    // Rest is row 0; FloorSlam (meatball_volley) is row 3 → 6+8+7 frames before.
    assert_eq!(
        const_flat(&content_sheet("flying_spaghetti_monster_boss"), BossAnim::Rest, 0),
        0
    );
    assert_eq!(
        const_flat(&content_sheet("flying_spaghetti_monster_boss"), BossAnim::FloorSlam, 0),
        6 + 8 + 7
    );

    // T-Rex: 9 PNG rows (456×300, the published frame); tail_swipe/stomp
    // reuse SideSweep/FloorSlam labels but every physical row is still listed
    // so the atlas stays aligned.
    assert_eq!(content_sheet("trex_boss").rows.len(), 9);
    assert_eq!(content_sheet("trex_boss").frame_width, 456);
    assert_eq!(content_sheet("trex_boss").frame_height, 300);
    assert!(!content_sheet("trex_boss").body_centered, "T-Rex is grounded");
    assert_eq!(content_sheet("trex_boss").frame_count(BossAnim::Rest), 6);
    // SideSweep (bite) is row 3, not the later tail_swipe dup at row 5.
    assert_eq!(
        const_flat(&content_sheet("trex_boss"), BossAnim::SideSweep, 0),
        6 + 8 + 8
    );

    // Both atlases build without panic and have one rect per frame.
    let fsm_frames: usize = content_sheet("flying_spaghetti_monster_boss")
        .rows
        .iter()
        .map(|(_, r)| r.frame_count)
        .sum();
    assert_eq!(const_atlas_len(&content_sheet("flying_spaghetti_monster_boss")), fsm_frames);
    let trex_frames: usize = content_sheet("trex_boss")
        .rows
        .iter()
        .map(|(_, r)| r.frame_count)
        .sum();
    assert_eq!(const_atlas_len(&content_sheet("trex_boss")), trex_frames);
}

fn fsm_record(frame_w: u32, frame_h: u32, label_w: u32) -> ambition_sprite_sheet::SheetRecord {
    use ambition_sprite_sheet::{FrameRect, SheetRow};
    // Mirror the FSM const's PNG-order rows + frame counts, laid out as the
    // generator emits: a uniform grid `label + col*fw, row*fh` (border 0).
    let counts = [
        ("idle", 6u32),
        ("drift", 8),
        ("noodle_whip", 7),
        ("meatball_volley", 7),
        ("eye_beam", 7),
        ("hurt", 4),
        ("death", 8),
    ];
    let rows = counts
        .iter()
        .enumerate()
        .map(|(row_idx, (name, n))| SheetRow {
            animation: (*name).to_string(),
            row_index: row_idx as u32,
            frame_count: *n,
            duration_ms: 100,
            duration_secs: 0.1,
            looping: None,
            page: 0,
            mirror_of: None,
            rects: (0..*n)
                .map(|col| FrameRect {
                    x: (label_w + col * frame_w) as i32,
                    y: (row_idx as u32 * frame_h) as i32,
                    w: frame_w as i32,
                    h: frame_h as i32,
                    page: 0,
                    off: (0, 0),
                    anchors: Default::default(),
                })
                .collect(),
        })
        .collect();
    ambition_sprite_sheet::SheetRecord {
        key: "flying_spaghetti_monster_boss".to_string(),
        target: "flying_spaghetti_monster_boss".to_string(),
        image: "flying_spaghetti_monster_boss_spritesheet.png".to_string(),
        images: Vec::new(),
        label_width: label_w,
        frame_width: frame_w,
        frame_height: frame_h,
        y_offset: 0,
        body_metrics: None,
        tuning: None,
        authored_faces_left: false,
        column_tile: None,
        drawn_from_parts: false,
        sits_on_ground: false,
        fx: None,
        rows,
    }
}

#[test]
fn boss_ron_target_strips_the_sheet_suffix() {
    assert_eq!(
        boss_ron_target("sprites/full/flying_spaghetti_monster_boss_spritesheet.png"),
        Some("flying_spaghetti_monster_boss")
    );
    // The GNU-ton generator installs into a `gnu_ton_boss/` subdir; the target
    // is the file stem, so a sheet in a subdir resolves to its own record.
    assert_eq!(
        boss_ron_target("sprites/full/gnu_ton_boss/giant_gnu_spritesheet.png"),
        Some("giant_gnu")
    );
    assert_eq!(
        boss_ron_target("sprites/full/gnu_ton_boss/gnu_ton_rider_spritesheet.png"),
        Some("gnu_ton_rider")
    );
    // A part sheet is its own record. No Rust rule folds a `_body` or `_hands`
    // file into another sheet's record.
    assert_eq!(
        boss_ron_target("sprites/full/gnu_ton_boss/gnu_ton_boss_body_spritesheet.png"),
        Some("gnu_ton_boss_body")
    );
}

#[test]
fn giant_gnu_baked_record_drives_the_drawn_parts() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    // End-to-end convergence guard: the regenerated `giant_gnu` mount is
    // published page-less, drawn from its parts (PART-FIRST, 2026-11-18). The
    // published record must (a) line up with the const so its frame boxes
    // place the parts, (b) say it is drawn from parts (it has no packed page
    // to trim), and (c) stay single-page (a multi-page sibling would resolve
    // the wrong page's filename).
    let record = record_for_sheet_key(&sprite_content, "giant_gnu")
        .expect("baked giant_gnu record present (run scripts/regen/sprites.sh)");
    assert!(
        record_aligns_with_const(record, &content_sheet("giant_gnu")),
        "the giant_gnu record lines up with the const → its frames place the parts"
    );
    assert!(
        record.drawn_from_parts,
        "the giant_gnu mount is drawn from its parts, with no baked page"
    );
    assert_eq!(
        record.page_count(),
        1,
        "split-layer lockstep record must stay on one page"
    );
}

#[test]
fn boss_atlas_tracks_the_published_rects_not_the_const_grid() {
    // The data-driven path must lay cells out at the published rect stride. Use a deliberately
    // different frame width (300) from the const so a grid-from-const would land cells
    // elsewhere.
    let record = fsm_record(300, 280, 100);
    assert!(
        record_aligns_with_const(&record, &content_sheet("flying_spaghetti_monster_boss")),
        "aligned record drives the pixels"
    );
    let page = record.atlas_page(0, content_sheet("flying_spaghetti_monster_boss").frame_sample_inset);
    // One rect per frame (47 total for the FSM row set).
    assert_eq!(page.rects.len(), 6 + 8 + 7 + 7 + 7 + 4 + 8);
    // drift (row 1) frame 0 starts at label(100) + 0*300 = 100 on x and
    // 1*280 = 280 on y — proving the layout follows the record's 300/280 stride,
    // not the const's 393/344 grid.
    let drift_frame0 = page.rects[6]; // first frame after idle's 6
    assert_eq!(
        drift_frame0.min.y,
        280 + content_sheet("flying_spaghetti_monster_boss").frame_sample_inset
    );
}

#[test]
fn boss_atlas_falls_back_when_record_rows_dont_line_up() {
    // A record with fewer rows than the const can't be addressed in the const's
    // flat_index order, so the helper declines (caller uses the const grid).
    use ambition_sprite_sheet::SheetRow;
    let mut record = fsm_record(393, 344, 100);
    record.rows.truncate(3);
    assert!(!record_aligns_with_const(
        &record,
        &content_sheet("flying_spaghetti_monster_boss")
    ));
    // A row with too few frames also declines.
    let mut record = fsm_record(393, 344, 100);
    record.rows[0] = SheetRow {
        frame_count: 1,
        rects: record.rows[0].rects[..1].to_vec(),
        ..record.rows[0].clone()
    };
    assert!(!record_aligns_with_const(
        &record,
        &content_sheet("flying_spaghetti_monster_boss")
    ));
}

#[test]
fn a_left_drawn_sheet_flips_to_face_the_player_unlike_right_facing_sheets() {
    // Every shipped sheet is drawn facing right since the Mockingbird's
    // redesign (2026-10-06; its first design faced left), so the left-drawn
    // case is a spec that says so.
    assert!(!content_sheet("mockingbird").authored_faces_left);
    assert!(!sentinel_sheet().authored_faces_left);
    assert!(!content_sheet("giant_gnu").authored_faces_left);
    assert!(!content_sheet("smirking_behemoth_boss").authored_faces_left);
    let left_drawn = BossSheetSpec {
        authored_faces_left: true,
        ..sentinel_sheet()
    };

    // Right-facing sheet: face right (no flip) when the player is right,
    // flip when the player is left — the unchanged default.
    assert!(!sentinel_sheet().flip_x(1.0));
    assert!(sentinel_sheet().flip_x(-1.0));
    assert!(!content_sheet("mockingbird").flip_x(1.0));

    // Left-authored: inverted, so it still faces the player.
    assert!(
        left_drawn.flip_x(1.0),
        "player on the right ⇒ flip so a left-drawn sheet faces right"
    );
    assert!(
        !left_drawn.flip_x(-1.0),
        "player on the left ⇒ no flip, a left-drawn sheet faces left toward them"
    );
}

#[test]
fn mockingbird_anchor_keeps_body_inside_aabb() {
    // Mockingbird is body_centered, so collision_anchor must return the
    // spec's feet_anchor_y as-is (no half_collision_y offset); otherwise the
    // bird hangs about half its render height below the AABB.
    let aabb = Vec2::new(150.0, 185.0);
    let anchor = content_sheet("mockingbird").collision_anchor(aabb);
    assert!(content_sheet("mockingbird").body_centered);
    // feet_anchor_y is small (slight downward offset), nowhere
    // near +0.5 (which is what the feet-delta term would push it
    // to for this AABB / scale combo).
    assert!(anchor.0.y.abs() < 0.20, "anchor.y = {}", anchor.0.y);
}

#[test]
fn boss_sheet_anchor_adds_feet_delta_when_not_body_centered() {
    // The gradient sentinel keeps feet-on-floor anchoring: collision_anchor
    // adds half_collision_y / render_height to feet_anchor_y. If
    // body_centered became true here, the sprite would slide half its render
    // height down.
    assert!(!sentinel_sheet().body_centered);
    let aabb = Vec2::new(60.0, 80.0);
    let anchor = sentinel_sheet().collision_anchor(aabb);
    let render_h = aabb.x.max(aabb.y).max(8.0) * sentinel_sheet().collision_scale;
    let expected = sentinel_sheet().feet_anchor_y + (aabb.y * 0.5) / render_h;
    assert!(
        (anchor.0.y - expected).abs() < 1e-4,
        "expected {} got {}",
        expected,
        anchor.0.y
    );
    // And the additive term must be non-trivial (not a no-op).
    assert!((anchor.0.y - sentinel_sheet().feet_anchor_y).abs() > 0.05);
}

#[test]
fn mockingbird_sheet_maps_six_rows_with_passthrough_for_missing() {
    // The mockingbird sheet ships hover/thrust/bite/slash/hit/death, mapped
    // onto the BossAnim vocabulary. SideSweep is absent on purpose:
    // `resolve_anim` must fall back to Rest so a schedule that asks for
    // SideSweep does not panic the indexer.
    assert_eq!(content_sheet("mockingbird").rows.len(), 6);
    assert_eq!(
        content_sheet("mockingbird").resolve_anim(BossAnim::SideSweep),
        BossAnim::Rest
    );
    // The mapped rows resolve to themselves.
    for anim in [
        BossAnim::Rest,
        BossAnim::DashEcho,
        BossAnim::FloorSlam,
        BossAnim::SpikeHalo,
        BossAnim::Hit,
        BossAnim::Death,
    ] {
        assert_eq!(content_sheet("mockingbird").resolve_anim(anim), anim);
    }
}

#[test]
fn frame_count_matches_spec_rows() {
    assert_eq!(sentinel_sheet().frame_count(BossAnim::Rest), 8);
    assert_eq!(sentinel_sheet().frame_count(BossAnim::FloorSlam), 7);
    assert_eq!(sentinel_sheet().frame_count(BossAnim::Death), 8);
}

#[test]
fn flat_index_lays_rows_end_to_end() {
    // First frame of each row sits at the cumulative sum of prior
    // frame counts. The first row starts at 0.
    assert_eq!(const_flat(&sentinel_sheet(), BossAnim::Rest, 0), 0);
    assert_eq!(const_flat(&sentinel_sheet(), BossAnim::FloorSlam, 0), 8);
    assert_eq!(const_flat(&sentinel_sheet(), BossAnim::SideSweep, 0), 8 + 7);
    assert_eq!(const_flat(&sentinel_sheet(), BossAnim::SpikeHalo, 0), 8 + 7 + 7);
}

#[test]
fn flat_index_clamps_to_last_frame_of_row() {
    // Asking for frame index past the end of a row clamps to the
    // last valid frame; this avoids out-of-bounds atlas reads when
    // an animation cursor overshoots due to a long delta-t.
    let last_rest = const_flat(&sentinel_sheet(), BossAnim::Rest, 999);
    assert_eq!(last_rest, sentinel_sheet().frame_count(BossAnim::Rest) - 1);
}

#[test]
fn render_size_preserves_frame_aspect_ratio() {
    // The quad keeps the frame's own proportions (the gradient sentinel's
    // frame is 255 x 272).
    let sheet = sentinel_sheet();
    let size = sheet.render_size(Vec2::new(50.0, 50.0));
    let frame = sheet.frame_width as f32 / sheet.frame_height as f32;
    assert!((size.x / size.y - frame).abs() < 1e-3, "{size:?} for a {frame} frame");
}

#[test]
fn render_size_floors_at_minimum_extent() {
    // collision_scale * max(min_extent, 8.0): collision smaller
    // than 8 should still produce a visible quad.
    let size = sentinel_sheet().render_size(Vec2::new(2.0, 2.0));
    assert!(size.y >= 8.0 * sentinel_sheet().collision_scale - 1e-3);
}

#[test]
fn giant_gnu_sheet_has_six_rows() {
    assert_eq!(content_sheet("giant_gnu").rows.len(), 6);
}

#[test]
fn giant_gnu_sheet_is_body_centered() {
    // body_centered:true is required so the man (at top of frame)
    // is placed at the entity transform origin rather than the
    // GNU's hooves (at the bottom of frame).
    assert!(content_sheet("giant_gnu").body_centered);
}

#[test]
fn giant_gnu_anchor_is_above_sprite_center() {
    // feet_anchor_y > 0 means the entity position is above the
    // sprite center — placing the man (upper frame) at entity pos.
    assert!(
        content_sheet("giant_gnu").feet_anchor_y > 0.0,
        "feet_anchor_y should be positive for GNU-ton (man at top), got {}",
        content_sheet("giant_gnu").feet_anchor_y
    );
    // Should not be so large that the man falls outside the frame.
    assert!(
        content_sheet("giant_gnu").feet_anchor_y < 0.5,
        "feet_anchor_y too large, would place entity at sprite top edge"
    );
}

#[test]
fn giant_gnu_side_sweep_resolves_to_itself() {
    assert_eq!(
        content_sheet("giant_gnu").resolve_anim(BossAnim::SideSweep),
        BossAnim::SideSweep
    );
}

/// C6: a content-authored sheet replaces the built-in for that key — the whole
/// point of the override seam. Uses the registry directly (not the process-global
/// install) so the test carries no global state.
#[test]
fn an_authored_sheet_overrides_the_built_in_layout() {
    let ron = r#"{
        "mockingbird": (
            label_width: 0,
            frame_width: 999,
            frame_height: 111,
            rows: [(Rest, (frame_count: 3, duration_secs: 0.1))],
            collision_scale: 2.0,
            feet_anchor_y: 0.0,
            frame_sample_inset: 1,
            body_centered: false,
            authored_faces_left: false,
        ),
    }"#;
    let registry = BossSheetRegistry::from_ron(ron);
    let over = registry
        .get("mockingbird")
        .expect("authored mockingbird override");
    assert_eq!(over.frame_width, 999, "override frame_width takes effect");
    assert_ne!(
        over.frame_width, content_sheet("mockingbird").frame_width,
        "the override differs from the built-in default"
    );
    assert_eq!(over.rows.len(), 1, "override authors its own row set");
}

/// THE BOSS PLACEMENT LAW (`BossSheetSpec::drawn_anchor`), for every boss of
/// the catalog whose sheet publishes its body: the renderer draws the
/// published frame centred on the boss, and the simulation measures the body
/// (its collision box at `combat_offset`, every hurtbox) in that frame, at the
/// size the renderer draws it. So what the player sees is what the player hits.
///
/// ⛔ Both halves broke apart for the T-rex: drawn by a feet rule 56 wu above
/// the body the simulation measured, and measured in a 398 x 320 frame his
/// sheet no longer had (it draws 456 x 300), 18% too narrow.
#[test]
fn every_boss_is_drawn_where_the_simulation_measures_its_body() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let catalog = crate::test_boss_catalog();
    let mut checked = 0;
    for spec in catalog.encounter_specs() {
        let Some(behavior) = catalog.behavior(&spec.id) else {
            continue;
        };
        let target = crate::ecs::sprite_target_for_boss(catalog, behavior);
        let Some(record) = record_for_sheet_key(&sprite_content, target) else {
            continue;
        };
        if record.body_metrics.as_ref().and_then(|metrics| metrics.body_pixel_bbox).is_none() {
            continue;
        }
        let boss = crate::BossClusterScratch::new(&sprite_content,
            catalog,
            spec.id.clone(),
            spec.id.clone(),
            ambition_platformer2d_core::Aabb::new(
                ambition_platformer2d_core::Vec2::new(600.0, 400.0),
                ambition_platformer2d_core::Vec2::new(70.0, 56.0),
            ),
            ambition_entity_catalog::placements::BossBrain::PhaseScript { script_id: spec.id.clone() },
        );
        // What the renderer draws: the authored sheet with the record's frame
        // (`load_boss_sprite`), at its anchor.
        let mut drawn = catalog.sheet_for_behavior(behavior);
        drawn.frame_width = record.frame_width;
        drawn.frame_height = record.frame_height;
        let basis = boss.status.render_size;
        let collision = Vec2::new(basis.x, basis.y);
        assert_eq!(
            drawn.drawn_anchor(record, collision).0,
            Vec2::ZERO,
            "{}: a sheet with a published body is drawn centred on the boss",
            spec.id
        );
        let render = drawn.render_size(collision);
        let measured = boss.status.sprite_metrics.as_ref().expect("the record publishes metrics").sprite_render_size;
        assert!(
            (measured.x - render.x).abs() < 0.01 && (measured.y - render.y).abs() < 0.01,
            "{}: the simulation measures the body in a {measured:?} frame; it is drawn {render:?}",
            spec.id
        );
        checked += 1;
    }
    assert!(checked >= 5, "the premise: the catalog's sheet bosses were checked ({checked})");
}
