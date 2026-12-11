use ambition_platformer2d_core as ae;
use bevy::prelude::*;
use ambition_boss_encounter::pattern::profile::BossBehaviorProfile;
use ambition_boss_encounter::BossBehaviorProfileExt;
use ambition_boss_encounter::BossClusterScratch;






/// A boss wearing the GIANT's sheet — the only sheet whose body geometry is
/// authored PER ANIMATION. Since the ADR-0020 split the giant is a mount
/// ACTOR, so no live boss targets it; but the boss sprite-metrics machinery
/// still has to handle such a sheet (the fused GNU-ton was exactly this
/// shape), and the head-hurtbox alignment guard below is what pins it.
fn spawn_giant_bodied_boss_runtime(sprite_content: &ambition_platformer2d::sprite_sheet::SpriteContent) -> BossClusterScratch {
    let mut behavior =
        BossBehaviorProfile::from_data(&crate::bosses::shipped_boss_catalog(&sprite_content), "gnu_ton_rider");
    behavior.sprite_target = Some("giant_gnu".to_string());
    let combat_size = ae::Vec2::new(220.0, 220.0);
    let pos = ae::Vec2::new(500.0, 400.0);
    let aabb = ae::Aabb::new(pos, combat_size * 0.5);
    let catalog = crate::bosses::shipped_boss_catalog(&sprite_content);
    let mut scratch = BossClusterScratch::new(&sprite_content,
        &catalog,
        "boss_giant_gnu",
        "Giant GNU",
        aabb,
        ambition_entity_catalog::placements::BossBrain::Dormant,
    );
    let resolved = catalog.resolve_behavior(behavior.clone(), "Giant GNU");
    scratch.config.behavior = behavior;
    scratch.resolve_sheet_body(&sprite_content, &resolved);
    scratch
}

/// This pins that the hurtbox tracks the body even though it is computed in frame space
/// (frame-center → `boss.pos`) while the body envelope carries `combat_offset`.
#[test]
fn giant_head_hurtbox_overlaps_the_body_envelope() {

    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
    use ambition_platformer2d_core::AabbExt;

    let boss = spawn_giant_bodied_boss_runtime(&sprite_content);
    assert!(
        boss.status.sprite_metrics.is_some(),
        "the giant's sprite metrics should resolve from the baked sheet registry"
    );
    let attack = ambition_characters::brain::BossAttackState::default();
    let catalog = crate::bosses::shipped_boss_catalog(&sprite_content);
    let ctx = ambition_boss_encounter::attack_geometry::BossVolumeContext::from_ref(
        &catalog,
        boss.as_ref(),
        &attack,
    );
    // Canonical regions are relative to the body's position (placement is
    // the body material's), so place them there to compare with the envelope.
    let body = boss.as_ref().aabb();
    let hurtboxes: Vec<_> = ambition_combat::body_geometry::canonical_damageable_volumes(&ctx)
        .iter()
        .map(|volume| volume.translated(body.center()))
        .collect();
    assert!(
        !hurtboxes.is_empty(),
        "the giant should expose at least one damageable hurtbox at rest"
    );
    for hb in &hurtboxes {
        assert!(
            body.strict_intersects(hb.bounds()),
            "hurtbox {hb:?} does not overlap the boss body envelope {body:?} \
             — the head hurtbox has drifted off the visible body (TODO #30)"
        );
    }
}














/// G4 (ADR 0020): the reauthored arena spawns the LINKED PAIR — the
/// `gnu_ton_rider` BossSpawn welded to the `giant_gnu` EnemySpawn mount via
/// a `mounted_on` EntityRef — not the fused single `gnu_ton` boss. This
/// pins the full authoring→conversion chain (`convert_boss_spawn` emitting a
/// `mount_links` entry) end-to-end off the embedded sandbox.ldtk.
#[test]
fn arena_spawns_the_adr0020_linked_pair() {
    use ambition_entity_catalog::placements::{BossBrain, CharacterBrain};
    use ambition_platformer2d_ldtk::LdtkProject;

    // `to_room_set` reads the world manifest + resolves spawn display names
    // through stable authored ids; this test names the provider-owned manifest
    // it composes the partial project against.
    let manifest = crate::worlds::world_manifest();
    let mut project =
        LdtkProject::load_default_for_dev(&manifest).expect("sandbox LDtk should load");
    // Compose ONLY the arena area. The full sandbox composes portal rooms
    // whose entities need the `portal_ldtk` feature (off in this test build);
    // the arena itself has no portal entities, so scoping to it keeps the
    // conversion-level assertion (`convert_boss_spawn` → `mount_links`) light.
    project
        .levels
        .retain(|level| level.identifier == "gnu_ton_arena");
    let room_set = project
        .to_room_set(
            &manifest,
            &ambition_platformer2d_ldtk::LdtkVocabulary::engine(),
        )
        .expect("gnu_ton_arena composes");
    let arena = room_set
        .rooms()
        .iter()
        .find(|r| r.id == "gnu_ton_arena")
        .expect("gnu_ton_arena room exists");

    // Exactly one authored mount link: the rider BossSpawn → the giant mount.
    assert_eq!(
        arena.mount_links.len(),
        1,
        "the reauthored arena must emit exactly one mount link (rider → mount)"
    );
    let (rider_id, mount_id) = &arena.mount_links[0];

    // The mount side is the brainless `giant_gnu` EnemySpawn (the carried giant).
    let mount = arena
        .enemy_spawns
        .iter()
        .find(|e| &e.id == mount_id)
        .expect("mount-link target resolves to an authored EnemySpawn");
    assert!(
        matches!(&mount.payload.brain, CharacterBrain::Custom(id) if id == "giant_gnu"),
        "the mount is the giant_gnu archetype, got {:?}",
        mount.payload
    );

    // The rider side is the `gnu_ton_rider` BossSpawn (the encounter boss).
    let rider = arena
        .boss_spawns
        .iter()
        .find(|b| &b.id == rider_id)
        .expect("mount-link source resolves to an authored BossSpawn");
    assert!(
        matches!(
            &rider.payload,
            BossBrain::PhaseScript { script_id } if script_id == "gnu_ton_rider"
        ),
        "the rider is the gnu_ton_rider phase-script boss, got {:?}",
        rider.payload
    );

    // The fused single-boss authoring is gone: nothing spawns `gnu_ton`.
    assert!(
        !arena.boss_spawns.iter().any(|b| matches!(
            &b.payload,
            BossBrain::PhaseScript { script_id } if script_id == "gnu_ton"
        )),
        "the arena must no longer spawn the fused gnu_ton boss — it is the split pair now"
    );
}











/// The choreography's rows against the sheets the game ships: the
/// choreography is in the module crate, and the catalogs are here.
mod pinned_rows {
    use ambition_content_modules::gnu_ton::choreography::*;
    use ambition_platformer2d_core::Vec2;

    fn stage() -> Stage {
        Stage {
            hall: Hall { floor: 1248.0, left: 16.0, right: 1776.0 },
            homes: [Vec2::new(600.0, 1000.0), Vec2::new(1200.0, 1000.0)],
            scholar: Vec2::new(850.0, 970.0),
            fist: Vec2::new(130.0, 100.0),
        }
    }

    fn latch(aim_x: f32) -> Latch {
        Latch { aim: Vec2::new(aim_x, 1225.0), lead: Some(Fist::Left), from: stage().homes, curve_phase: 0.0 }
    }

    fn cue(mv: Move, striking: bool, t: f32, dur: f32) -> Cue {
        Cue { mv, striking, t, dur, tel_dur: 1.0, beat_t: if striking { 1.0 + t } else { t }, clock: 0.0 }
    }

    /// Every row a pin can name is on the sheet that body draws with, at every
    /// quality tier. A pin naming a row the sheet lacks draws the body's slot
    /// row instead — silently — so a renamed or misspelled row would put the
    /// scholar back in his resting pose with nothing red. The sheet keys come
    /// from where the game resolves them (the boss sprite table, the character
    /// catalog), not a copy here.
    #[test]
    fn every_row_a_pin_names_is_on_the_sheet_that_draws_it() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        use ambition_sprite_sheet::boss::boss_ron_target;
        use ambition_sprite_sheet::character::sheets::{available_sheet_keys, record_for_sheet_key};
        use std::collections::BTreeSet;

        let mut scholar = BTreeSet::new();
        let mut gnu = BTreeSet::new();
        let mut fist = BTreeSet::new();
        let s = stage();
        let l = latch(900.0);
        for mv in Move::ALL {
            for striking in [false, true] {
                let dur = 3.4;
                for step in 0..=68 {
                    let c = cue(mv, striking, dur * step as f32 / 68.0, dur);
                    scholar.extend(rows::scholar(Some(&c)).into_iter().flat_map(|p| p.0.iter().copied()));
                    gnu.extend(rows::gnu(Some(&c)).into_iter().flat_map(|p| p.0.iter().copied()));
                    for f in [Fist::Left, Fist::Right] {
                        fist.extend(rows::fist(&perform(&s, &l, f, &c), 0.0).0.iter().copied());
                    }
                }
            }
        }
        // The sample reaches every pose each body is choreographed into.
        for (body, named, expected) in [
            ("scholar", &scholar, &["point", "conduct", "invoke", "brace", "boss_tumble", "dazed"][..]),
            ("gnu", &gnu, &["buck", "stomp"][..]),
            ("fist", &fist, &["rest", "fall", "stuck"][..]),
        ] {
            assert_eq!(named, &expected.iter().copied().collect::<BTreeSet<_>>(), "{body}");
        }

        let catalog = crate::character_catalog::shipped_catalog();
        let sheet_of_character = |id: &str| {
            boss_ron_target(&catalog.get(id).expect(id).spritesheet()).expect(id).to_string()
        };
        let rider = crate::bosses::shipped_boss_catalog(&sprite_content)
            .sprite_filenames()
            .find(|(sheet, _)| *sheet == crate::bosses::gnu_ton::conductor::GNU_TON_ID)
            .map(|(_, file)| file.to_owned())
            .expect("the rider's sheet has a file");
        let bodies = [
            (boss_ron_target(&rider).expect("rider sheet").to_string(), &scholar),
            (sheet_of_character("npc_giant_gnu"), &gnu),
            (sheet_of_character("npc_giant_gnu_hands"), &fist),
        ];
        for (key, named) in bodies {
            let tiers: Vec<&str> = available_sheet_keys(&sprite_content)
                .into_iter()
                .filter(|k| *k == key || k.strip_prefix(key.as_str()).is_some_and(|rest| rest.starts_with('.')))
                .collect();
            assert!(tiers.len() >= 2, "`{key}` should ship with its quality tiers: {tiers:?}");
            for tier in tiers {
                let record = record_for_sheet_key(&sprite_content, tier).expect("a listed key has a record");
                for row in named.iter() {
                    assert!(
                        record.first_bound_row([*row]).is_some(),
                        "`{tier}` has no `{row}` row; the pin would silently draw the slot row"
                    );
                }
            }
        }
    }
}

/// ⭐ THE LOOK LINES ARE WHERE THE ARMS ARE CUT. The giant's sheet publishes
/// the cut of each arm in its line (anchors `seam:<slot>:a` / `:b`, measured
/// on the drawn arm by the renderer), and the lone fist's sheet the cut of
/// its fore arm (`seam:self`). The presentation lays the conductor's lines
/// on those cuts; where the conductor puts them (`ch::arms::SHOULDER_LINES`,
/// `WRIST_LINE`) is where they are while no cut is published, so the two
/// must agree at rest or a line slides when the cut comes. Each cut is as
/// wide as the arm (about 55 world units: the arm is 57 wide in the drawing
/// with its ink).
#[test]
fn the_conductors_look_lines_are_on_the_published_cuts_at_rest() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
    use ambition_content_modules::gnu_ton::choreography as ch;
    use ambition_sprite_sheet::character::sheets::record_for_sheet_key;
    let world_per_pixel = ch::blows::DESIGN * 2.0;
    // Each cut of the row `rest`'s first frame: its name, its middle from the
    // middle of the body (world units), its length, and its way.
    let cuts = |key: &str| {
        let record = record_for_sheet_key(&sprite_content, key).unwrap_or_else(|| panic!("the sheet `{key}` is published"));
        let body = record.body_metrics.as_ref().and_then(|m| m.body_pixel_bbox).expect("an authored body");
        let (cx, cy) = body.center();
        let row = record.rows.iter().find(|row| row.animation == "rest").expect("a row `rest`");
        let anchors = &row.rects[0].anchors;
        let world = |p: &ambition_sprite_sheet::NormPoint| {
            ae::Vec2::new(p.x * record.frame_width as f32 - cx, p.y * record.frame_height as f32 - cy) * world_per_pixel
        };
        anchors
            .iter()
            .filter_map(|(key, a)| {
                let name = key.strip_prefix("seam:")?.strip_suffix(":a")?;
                let b = anchors.get(&format!("seam:{name}:b"))?;
                let (a, b) = (world(a), world(b));
                Some((name.to_owned(), (a + b) * 0.5, a.distance(b), (b - a).normalize()))
            })
            .collect::<Vec<_>>()
    };
    let giant = cuts("giant_gnu");
    for (shoulder, limb) in ["hand_left", "hand_right"].into_iter().enumerate() {
        let (_, middle, length, along) =
            giant.iter().find(|cut| cut.0 == limb).unwrap_or_else(|| panic!("no cut of {limb}: {giant:?}"));
        let line = ch::arms::SHOULDER_LINES[shoulder];
        assert!(middle.distance(line) <= 3.0, "{limb}: cut at {middle:?}, line at {line:?}");
        assert!((length - 55.0).abs() <= 6.0, "{limb}: the cut is {length} wide");
        assert!(along.x.abs() < 0.05, "{limb}: the arm is cut on an upright line: {along:?}");
    }
    // The right fist, as drawn: its wrist to the left of its middle.
    let fist = cuts("giant_gnu_fist");
    let (_, middle, ..) = fist.iter().find(|cut| cut.0 == "self").expect("the fist publishes its own cut");
    assert!(
        middle.distance(ae::Vec2::new(-ch::arms::WRIST_LINE, 0.0)) <= 4.0,
        "the fist's cut is at {middle:?}, its wrist line at {}",
        -ch::arms::WRIST_LINE
    );
}

/// ⭐ Every blow through a pair in his pattern holds its pair fully open for
/// at least `blows::OPEN_AT_LEAST` seconds (Jon, 2026-12-09: three seconds
/// of useful time to see it, read the threat, and use it), whatever limb
/// throws it. A telegraph and the strike after it are one blow.
#[test]
fn every_blow_pair_of_his_pattern_stands_open_three_seconds() {
    use ambition_characters::brain::{BossAttackPattern, BossAttackProfile, BossPatternStep};
    use ambition_content_modules::gnu_ton::choreography::blows::{self, Blow};
    let pack = crate::pack::compile_pack().unwrap_or_else(|failure| panic!("{}", failure.render()));
    let profiles = ambition_boss_encounter::pattern::content_schema::lowered_boss_profiles(&pack).expect("the pack has boss profiles");
    let BossAttackPattern::Scripted { phase1, phase2, enrage } = &profiles[super::GNU_TON_ID].attack_pattern else {
        panic!("his pattern is scripted");
    };
    let punches = [Blow::Hammer, Blow::Jab, Blow::Upper, Blow::LeftHammer, Blow::LeftHook, Blow::LeftUpper];
    let mut checked = 0;
    let mut check = |steps: &[BossPatternStep]| {
        let mut flat: Vec<&BossPatternStep> = Vec::new();
        let mut stack: Vec<&BossPatternStep> = steps.iter().rev().collect();
        while let Some(step) = stack.pop() {
            match step {
                BossPatternStep::Select { table } => {
                    for arm in table {
                        stack.extend(arm.steps.iter().rev());
                    }
                }
                other => flat.push(other),
            }
        }
        for pair in flat.windows(2) {
            let (BossPatternStep::Telegraph { profile: BossAttackProfile::Special(tell_id), duration: tell, .. },
                BossPatternStep::Strike { profile: BossAttackProfile::Special(id), duration: strike }) = (pair[0], pair[1])
            else { continue };
            let limbs: &[Blow] = match id.as_str() {
                "portal_punch" => &punches,
                "portal_kick" => &[Blow::Kick],
                _ => continue,
            };
            assert_eq!(tell_id, id, "a blow's telegraph and strike are one move");
            for &blow in limbs {
                let open = blows::open_span(&blows::limb(blow), *tell, *strike);
                assert!(open >= blows::OPEN_AT_LEAST - 1e-3, "{id} ({blow:?}) {tell}+{strike} s is open {open:.2} s");
            }
            checked += 1;
        }
    };
    for pattern in [phase1, phase2, enrage] {
        check(&pattern.steps);
        for stance in pattern.stances.values() {
            check(stance);
        }
    }
    assert!(checked >= 6, "only {checked} blows found: the walk does not reach the pattern's blows");
}
