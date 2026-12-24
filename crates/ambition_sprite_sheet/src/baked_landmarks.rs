//! The landmark table of every published part flipbook that tracks a
//! landmark, `(target, bincode)` sorted by target, and the one digest that
//! covers them all. Each full-resolution `<target>_parts.ron` is projected to
//! its hands, head and feet (`sprite_tree::landmarks_of`), so a headless build
//! reads a hand's place with no image and no draw table loaded.
//!
//! Where there is no source tree (`static_content`, wasm, Android), `build.rs`
//! projects the tables and embeds them. A development build projects them
//! from the published tree the first time one is asked for. The tables are a
//! part of the current sheet generation
//! ([`crate::baked_part_flipbooks::PartTables`]), so a development build
//! projects them again when it publishes an edited flipbook.
//!
//! ⚠ A landmark is a SIMULATION input (a pet mark, a muzzle), and no world
//! resource holds this table. Its identity reaches the content fingerprint as
//! [`landmarks_digest`]; see `MechanicalRegistries::baked_landmarks` in the
//! platformer provider.

use std::sync::Arc;

use ambition_characters::actor::landmarks::{BodyLandmarkTable, Landmark, LandmarkClip, LandmarkFrame, PartBox, PartBoxFrame};
use bevy::math::{Rect, Vec2};

use crate::character::landmarks_published::{BakedLandmarks, BOX_TRACKS, LANDMARK_TRACKS};



/// Every landmark table, as `(target, bincode)` sorted by target.
pub fn landmarks(content: &crate::SpriteContent) -> &[(&'static str, Vec<u8>)] {
    &crate::baked_sheet_rons::current(&content).part_tables().landmarks().0
}

/// The identity of [`landmarks`]: `landmark_tables_digest` over the tables
/// in order.
pub fn landmarks_digest(content: &crate::SpriteContent) -> &str {
    &crate::baked_sheet_rons::current(&content).part_tables().landmarks().1
}

/// The landmark tables of the flipbooks `rows` and their digest: in an
/// embedded build the tables `build.rs` projected (its rows cannot change).


/// The landmark tables of the flipbooks `rows` and their digest.
///
/// The projection parses every full-resolution flipbook, so it is kept in the
/// development cache (`published_cache`) under the key of all those files: a
/// run after the first reads one small file.
pub(crate) fn project_rows(rows: &[crate::baked_part_flipbooks::PartFlipbookRow]) -> crate::baked_part_flipbooks::Landmarks {
    {
        use crate::baked_part_flipbooks::BakedPartFlipbook;
        use std::path::{Path, PathBuf};
        // The full-resolution files the flipbook table names.
        let full: Vec<(String, PathBuf)> = rows
            .iter()
            .filter(|(key, _, _)| crate::quality_variant_marker(key).is_none())
            .filter_map(|(key, table, _)| match table {
                BakedPartFlipbook::File(path) => Some(((*key).to_owned(), PathBuf::from(path))),
                BakedPartFlipbook::Ron(_) | BakedPartFlipbook::Encoded(_) => None,
            })
            .collect();
        let sources: Vec<&Path> = full.iter().map(|(_, path)| path.as_path()).collect();
        let names = full.iter().map(|(key, _)| key.as_str()).collect::<Vec<_>>().join("\n");
        type Kept = (Vec<(String, Vec<u8>)>, Vec<(String, String)>);
        let kept: Option<Kept> = crate::published_cache::derived(
            "landmarks",
            &[
                crate::baked_part_flipbooks::PUBLISHED_SCHEMA_SOURCE,
                include_str!("character/landmarks_published.rs"),
                include_str!("sprite_tree.rs"),
                &names,
            ],
            &sources,
            |bytes| bincode::deserialize(bytes).ok(),
            || {
                let kept: Kept = project(crate::published_tree::texts(full.clone()));
                bincode::serialize(&kept).ok()
            },
        );
        let (mut tables, mut looks) = kept.unwrap_or_default();
        project_into(rows, |(_, table, _)| !matches!(table, BakedPartFlipbook::File(_)), &mut tables, &mut looks);
        finished(tables, looks)
    }
}

/// [`project_rows`] of `rows`, where `previous` holds the tables of every row
/// but the `changed` ones. Only those are read: one published character does
/// not read the whole cast again while a game runs.
pub(crate) fn project_changed(
    rows: &[crate::baked_part_flipbooks::PartFlipbookRow],
    changed: &std::collections::BTreeSet<&'static str>,
    previous: &crate::baked_part_flipbooks::Landmarks,
) -> crate::baked_part_flipbooks::Landmarks {
    let kept = |key: &str| !changed.contains(key) && rows.binary_search_by(|(row, ..)| (*row).cmp(key)).is_ok();
    let mut tables: Vec<_> = previous.0.iter().filter(|(key, _)| kept(key)).map(|(key, bytes)| ((*key).to_owned(), bytes.clone())).collect();
    let mut looks = Vec::new();
    project_into(rows, |(key, ..)| changed.contains(key), &mut tables, &mut looks);
    finished(tables, looks)
}

/// Project each full-resolution row that `wanted` takes.
fn project_into(
    rows: &[crate::baked_part_flipbooks::PartFlipbookRow],
    wanted: impl Fn(&crate::baked_part_flipbooks::PartFlipbookRow) -> bool,
    tables: &mut Vec<(String, Vec<u8>)>,
    looks: &mut Vec<(String, String)>,
) {
    for row in rows.iter().filter(|(key, ..)| crate::quality_variant_marker(key).is_none()).filter(|row| wanted(row)) {
        let (key, table, _) = row;
        match table.published().ok().and_then(|published| projected(key, published)) {
            Some(Projected::Table(bytes)) => tables.push(((*key).to_owned(), bytes)),
            Some(Projected::Look { base }) => looks.push(((*key).to_owned(), base)),
            Some(Projected::Worn { base, published }) => {
                let wardrobe = rows.binary_search_by(|(row, ..)| (*row).cmp(base.as_str())).ok()
                    .and_then(|index| rows[index].1.published().ok());
                tables.extend(wardrobe.and_then(|wardrobe| dressed_landmarks(*published, &wardrobe)).map(|bytes| ((*key).to_owned(), bytes)));
            }
            None => {}
        }
    }
}

/// The landmark tables with those of the looks, sorted, and their digest.
fn finished(mut tables: Vec<(String, Vec<u8>)>, looks: Vec<(String, String)>) -> crate::baked_part_flipbooks::Landmarks {
    // A look moves as its base does: it has the landmarks of the base.
    let of_looks: Vec<_> = looks.into_iter()
        .filter_map(|(look, base)| tables.iter().find(|(key, _)| *key == base).map(|(_, bytes)| (look, bytes.clone())))
        .collect();
    tables.extend(of_looks);
    tables.sort_by(|left, right| left.0.cmp(&right.0));
    let digest = crate::character::landmarks_published::landmark_tables_digest(tables.iter().map(|(key, bytes)| (key.as_str(), bytes.as_slice())));
    let tables = tables
        .into_iter()
        .map(|(key, bytes)| (crate::published_tree::kept(key), bytes))
        .collect();
    (tables, digest)
}

/// What one full-resolution flipbook gives to the landmark tables.
enum Projected {
    Table(Vec<u8>),
    /// A look, with the key of its base.
    Look { base: String },
    /// A character that draws from the wardrobe with this key.
    Worn { base: String, published: Box<ambition_sprite_part_format::parts::Published> },
}

fn projected(key: &str, published: ambition_sprite_part_format::parts::Published) -> Option<Projected> {
    if let Some(worn) = &published.worn {
        let base = crate::baked_part_flipbooks::base_key(key, &worn.base);
        return Some(Projected::Worn { base, published: Box::new(published) });
    }
    if let Some(over) = &published.over {
        return Some(Projected::Look { base: crate::baked_part_flipbooks::base_key(key, &over.base) });
    }
    let table = crate::sprite_tree::landmarks_of(&published)?;
    bincode::serialize(&table).ok().map(Projected::Table)
}

/// The landmark table of a character that draws from `wardrobe`. The shared
/// tracks hold its hands and feet, so the two tables are joined first.
fn dressed_landmarks(published: ambition_sprite_part_format::parts::Published, wardrobe: &ambition_sprite_part_format::parts::Published) -> Option<Vec<u8>> {
    let whole = published.dressed(wardrobe).ok()?;
    bincode::serialize(&crate::sprite_tree::landmarks_of(&whole)?).ok()
}

/// The landmark tables of the published full-resolution flipbooks `full`
/// (`(target, ron_text)`), and each look with the key of its base.
///
/// It parses every flipbook (about 1.5 s of RON on one thread, measured
/// 2026-10-11), so the texts are parsed on up to six threads.
fn project(full: Vec<(&'static str, String)>) -> (Vec<(String, Vec<u8>)>, Vec<(String, String)>) {
    let threads = crate::parallel_workers().clamp(1, 6);
    let chunk = full.len().div_ceil(threads).max(1);
    let texts: std::collections::HashMap<&str, &str> = full.iter().map(|(key, text)| (*key, text.as_str())).collect();
    let found: Vec<(String, Projected)> = std::thread::scope(|scope| {
        let workers: Vec<_> = full
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .filter_map(|(key, text)| {
                            // A table that does not read is refused where a
                            // sheet realizes it; it has no landmarks here.
                            let published = ambition_sprite_part_format::read_ron(text).ok()?;
                            Some(((*key).to_owned(), projected(key, published)?))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().expect("a landmark projection thread")).collect()
    });
    let (mut tables, mut looks) = (Vec::new(), Vec::new());
    // Each wardrobe is read once for all the characters that draw from it.
    let mut wardrobes = std::collections::BTreeMap::new();
    for (key, found) in found {
        match found {
            Projected::Worn { base, published } => {
                let wardrobe = wardrobes.entry(base).or_insert_with_key(|base| {
                    texts.get(base.as_str()).and_then(|text| ambition_sprite_part_format::read_ron(text).ok())
                });
                let table = wardrobe.as_ref().and_then(|wardrobe| dressed_landmarks(*published, wardrobe));
                tables.extend(table.map(|bytes| (key, bytes)));
            }
            Projected::Table(bytes) => tables.push((key, bytes)),
            Projected::Look { base } => looks.push((key, base)),
        }
    }
    (tables, looks)
}

// A slot of the embedded frame is a slot of the semantic frame.
const _: () = assert!(LANDMARK_TRACKS.len() == Landmark::ALL.len());
const _: () = assert!(BOX_TRACKS.len() == PartBox::ALL.len());

/// The flipbook tracks that publish `landmark`: one name for each rig family.
pub fn landmark_tracks(landmark: Landmark) -> &'static [&'static str] {
    LANDMARK_TRACKS[landmark.slot()]
}

/// The semantic table of one embedded table. `loops` says whether a row goes
/// round, the animator's rule for it, so the table and the art keep one time.
pub fn landmark_table(baked: BakedLandmarks, loops: impl Fn(&str) -> bool) -> BodyLandmarkTable {
    let boxes = baked
        .boxes
        .into_iter()
        .map(|(name, frames)| {
            let frames = frames
                .into_iter()
                .map(|frame| -> PartBoxFrame {
                    frame.map(|bounds| bounds.map(|(x0, y0, x1, y1)| Rect::new(x0, y0, x1, y1)))
                })
                .collect();
            (name, frames)
        })
        .collect();
    BodyLandmarkTable {
        frame_height: baked.frame_height as f32,
        boxes,
        clips: baked
            .clips
            .into_iter()
            .map(|(name, clip)| {
                let frames = clip
                    .frames
                    .into_iter()
                    .map(|frame| -> LandmarkFrame { frame.map(|point| point.map(|(x, y)| Vec2::new(x, y))) })
                    .collect();
                let looping = clip.looping.unwrap_or_else(|| loops(&name));
                (
                    name,
                    LandmarkClip {
                        looping,
                        frame_duration_s: clip.frame_duration_s,
                        gait_cycle_px: clip.gait_cycle_px,
                        frames,
                    },
                )
            })
            .collect(),
    }
}

/// The landmarks the art of sheet `target` publishes, or `None` when its part
/// flipbook tracks none (or it publishes no flipbook).
///
/// Decoded on first use and shared after: an immutable cache of a
/// compile-time table, as the baked sheet index is.
///
/// # Panics
///
/// When an embedded table does not decode. `build.rs` wrote it with the same
/// schema, so that is a build defect and not a content error.
pub fn body_landmarks(content: &crate::SpriteContent, target: &str) -> Option<Arc<BodyLandmarkTable>> {
    // The tables and their decode slots of one generation.
    let parts = crate::baked_sheet_rons::current(&content).part_tables();
    let target = parts.canonical_key(target);
    let tables = &parts.landmarks().0;
    let Ok(index) = tables.binary_search_by(|(name, _)| (*name).cmp(target)) else {
        return sheet_points(content, target).map(Arc::new);
    };
    let decoded = parts.decoded_landmarks();
    Some(
        decoded[index]
            .get_or_init(|| {
                let baked: BakedLandmarks = bincode::deserialize(&tables[index].1)
                    .unwrap_or_else(|error| panic!("the embedded landmark table `{target}`: {error}"));
                let rig = crate::baked_body_rigs::admitted_body_rig(content, target);
                let loops = |name: &str| {
                    rig.as_deref()
                        .and_then(|rig| crate::baked_body_rigs::authored_clip_loop(rig, name))
                        .unwrap_or_else(|| crate::character::row_loops(name))
                };
                Arc::new(landmark_table(baked, loops))
            })
            .clone(),
    )
}

/// The landmark table of a sheet that is drawn whole and has no part flipbook:
/// the named points of its rows ([`crate::AnimationMetrics::points`]). `None`
/// when no row names a landmark. The points are in the sheet's own content
/// identity (`sheet_mechanics`), so they need no digest here.
fn sheet_points(content: &crate::SpriteContent, target: &str) -> Option<BodyLandmarkTable> {
    let record = crate::character::sheets::record_for_sheet_key(content, target)?;
    let metrics = record.body_metrics.as_ref()?;
    let feet = metrics.feet_pixel.as_ref()?;
    let clips: std::collections::BTreeMap<_, _> = record
        .rows
        .iter()
        .filter_map(|row| {
            let points = &metrics.animations.rows.get(&row.animation)?.points;
            let mut frames = vec![LandmarkFrame::default(); row.frame_count as usize];
            let mut any = false;
            for landmark in Landmark::ALL {
                let Some(point) = points.get(landmark.attachment()) else { continue };
                for (frame, (x, y)) in frames.iter_mut().zip(&point.frames) {
                    frame[landmark.slot()] = Some(Vec2::new(x - feet.x, y - feet.y));
                    any = true;
                }
            }
            any.then(|| {
                let looping = row.looping.unwrap_or_else(|| crate::character::row_loops(&row.animation));
                (row.animation.clone(), LandmarkClip { looping, frame_duration_s: row.duration_secs, gait_cycle_px: None, frames })
            })
        })
        .collect();
    (!clips.is_empty()).then(|| BodyLandmarkTable { frame_height: record.frame_height as f32, boxes: Default::default(), clips })
}

/// Every target that publishes a landmark table.
pub fn baked_landmark_targets(content: &crate::SpriteContent) -> impl Iterator<Item = &'static str> + '_ {
    landmarks(&content).iter().map(|(name, _)| *name)
}

#[cfg(test)]
mod tests {
    /// A build with no source tree embeds the tables `build.rs` projected; a
    /// development build projects them at startup. The content fingerprint
    /// carries the digest, so the two roads must give the same tables and the
    /// same digest for one tree. Runs where the build embeds
    /// (`--features static_content`); in a development build both are the
    /// same road.


    use super::*;
    use crate::character::landmarks_published::{landmark_frame, landmark_tables_digest, BakedLandmarkClip};
    use crate::character::rigged::RiggedSpriteAsset;

    #[test]
    fn each_landmark_is_published_by_the_tracks_of_its_name() {
        assert_eq!(landmark_tracks(Landmark::HandNear), ["near_hand", "front_hand", "right_hand"]);
        assert_eq!(landmark_tracks(Landmark::HandFar), ["far_hand", "back_hand", "left_hand"]);
        assert_eq!(landmark_tracks(Landmark::Head), ["head"]);
        assert_eq!(landmark_tracks(Landmark::FootNear), ["near_foot", "front_foot"]);
        assert_eq!(landmark_tracks(Landmark::FootFar), ["far_foot", "back_foot"]);
    }

    /// The frame the visual animator shows for pose `anim` of `target`,
    /// `lengths` clip lengths after the pose starts, and the frame this
    /// target's landmark table gives for the same row at the same time.
    fn animator_and_table_frames(content: &crate::SpriteContent, target: &str, anim: crate::character::CharacterAnim, row: &str, lengths: f32) -> (usize, usize) {
        use crate::character::sheets::{try_load_spec_for_target, SheetTuning};
        use crate::character::{CharacterAnimator, CharacterSpriteAsset};
        let asset = CharacterSpriteAsset {
            texture: Default::default(),
            layout: Default::default(),
            spec: try_load_spec_for_target(&content, target, &SheetTuning::new(1.0, 1)).expect("a published sheet"),
            pages: Vec::new(),
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: None,
        };
        let mut animator = CharacterAnimator::new(&asset);
        // Start from another pose, so the request below starts the row.
        animator.request(crate::character::CharacterAnim::Walk);
        animator.request(anim);
        assert_eq!(animator.current, anim, "{target} has its own `{row}` row");
        let sheet_row = animator.spec.row(anim).clone();
        let table = body_landmarks(&content, target).expect("a landmark table");
        let clip = table.clip(row).unwrap_or_else(|| panic!("{target} publishes no `{row}` clip"));
        // The premise: the two keep one clock for this row.
        assert_eq!(sheet_row.frame_count, clip.frames.len(), "{target}/{row}: frame counts");
        assert!(
            (sheet_row.duration_secs - clip.frame_duration_s).abs() < 1e-6,
            "{target}/{row}: the sheet shows a frame for {} s and the table for {} s",
            sheet_row.duration_secs,
            clip.frame_duration_s,
        );
        // Eight steps a frame, to the middle of a frame: no step is on a
        // frame edge.
        let steps = (lengths * clip.frames.len() as f32 * 8.0).floor() as usize + 4;
        let dt = clip.frame_duration_s / 8.0;
        for _ in 0..steps {
            animator.tick(dt);
        }
        (animator.frame, clip.frame_at_time(steps as f32 * dt))
    }

    /// A package landmark clip keeps the time of the row it describes. A row
    /// the animator loops wraps, and a row the animator holds on its last
    /// frame holds: more than two clip lengths in, the two show one frame.
    ///
    /// The table always wrapped. After a one-shot row ended, the sprite held
    /// its last frame and the hand of the landmark table went back to the
    /// first.
    #[test]
    fn a_landmark_clip_loops_or_holds_as_the_animator_shows_its_row() {
    let content = &crate::test_support::shared_sprites();
        use crate::character::CharacterAnim;
        if landmarks(&content).is_empty() {
            eprintln!("no published part flipbook on this checkout: no clip to compare");
            return;
        }
        const TARGET: &str = "player_robot_v3";
        let (shown, table) = animator_and_table_frames(&content, TARGET, CharacterAnim::Idle, "idle", 2.3);
        assert_eq!(table, shown, "the looping `idle` row, 2.3 lengths in");
        let (shown, table) = animator_and_table_frames(&content, TARGET, CharacterAnim::Shoot, "shoot", 2.3);
        let last = body_landmarks(&content, TARGET).expect("a table").clip("shoot").expect("the clip").frames.len() - 1;
        assert_eq!(shown, last, "control: the animator holds the one-shot `shoot` row on its last frame");
        assert_eq!(table, shown, "the one-shot `shoot` row, 2.3 lengths in");
    }

    #[test]
    fn a_frame_takes_the_first_draw_of_each_landmark_track_and_no_other_track() {
        let frame = landmark_frame([
            ("torso", (9.0, 9.0)),
            ("near_hand", (1.0, -2.0)),
            ("near_hand", (5.0, -6.0)),
            ("head", (3.0, -40.0)),
        ]);
        assert_eq!(frame[Landmark::HandNear.slot()], Some((1.0, -2.0)));
        assert_eq!(frame[Landmark::Head.slot()], Some((3.0, -40.0)));
        assert_eq!(frame[Landmark::HandFar.slot()], None);
        // Another family's names fill the same slots.
        let frame = landmark_frame([("back_hand", (7.0, -8.0)), ("front_hand", (9.0, -10.0)), ("left_hand", (0.0, 0.0))]);
        assert_eq!(frame[Landmark::HandNear.slot()], Some((9.0, -10.0)));
        assert_eq!(frame[Landmark::HandFar.slot()], Some((7.0, -8.0)));
    }

    /// Compare the landmark positions with the published pose and draw tracks.
    #[test]
    fn every_embedded_table_holds_the_tracked_points_of_its_flipbook() {
        use crate::baked_part_flipbooks::baked_part_flipbook;

        let content = &crate::test_support::shared_sprites();
        let mut points = 0;
        for target in baked_landmark_targets(&content) {
            let table = body_landmarks(&content, target).expect("a listed target decodes");
            let flipbook = RiggedSpriteAsset::baked(&content, target).expect("a landmark table has a flipbook");
            let mut source = baked_part_flipbook(content, target).unwrap().published().unwrap();
            if let Some(worn) = &source.worn {
                let base = crate::baked_part_flipbooks::base_key(target, &worn.base);
                source = source.dressed(&baked_part_flipbook(content, &base).unwrap().published().unwrap()).unwrap();
            }
            if let Some(over) = &source.over {
                // A look has the landmarks of its base.
                let base = crate::baked_part_flipbooks::base_key(target, &over.base);
                source = baked_part_flipbook(content, &base).unwrap().published().unwrap();
            }
            assert_eq!(table.frame_height, flipbook.frame_size.y as f32, "{target}");
            for (name, clip) in &table.clips {
                assert!(!name.contains('~'), "{target}: mirror row `{name}` was embedded");
                let drawn = flipbook.clip(name).unwrap_or_else(|| panic!("{target}: no clip `{name}`"));
                assert_eq!(clip.frames.len(), drawn.frame_count(), "{target}/{name}");
                assert_eq!(clip.frame_duration_s, drawn.frame_duration_s, "{target}/{name}");
                if let Some(looping) = source.clips[name].looping {
                    assert_eq!(clip.looping, looping, "{target}/{name}");
                }
                for (index, frame) in clip.frames.iter().enumerate() {
                    let draws = flipbook.frame(name, index).expect("a frame of the clip");
                    for landmark in Landmark::ALL {
                        let tracks = landmark_tracks(landmark);
                        let authored = source.landmarks.get(name).and_then(|frames| {
                            frames[index].get(crate::character::landmarks_published::LANDMARK_NAMES[landmark.slot()])
                        });
                        let recorded = source.track_geometry.get(name);
                        let expected = authored.copied().or_else(|| {
                            recorded?.iter()
                                .filter(|(track, _)| tracks.contains(&track.as_str()))
                                .find_map(|(_, frames)| frames[index].map(|(at, _)| at))
                        }).map(Vec2::from).or_else(|| {
                            draws.iter().find_map(|draw| {
                                let track = flipbook.tracks()[usize::from(draw.track?)].as_str();
                                let replaced = recorded.is_some_and(|recorded| recorded.contains_key(track));
                                (tracks.contains(&track) && !replaced).then_some(draw.at)
                            })
                        });
                        assert_eq!(frame[landmark.slot()], expected, "{target}/{name}/{index}/{landmark:?}");
                        points += usize::from(expected.is_some());
                    }
                }
            }
        }
        // A checkout with no published flipbook embeds nothing, and then this
        // arm compared nothing. Say so; do not pass in silence.
        if landmarks(&content).is_empty() {
            eprintln!("no published part flipbook on this checkout: no embedded landmark table to compare");
        } else {
            assert!(points > 1000, "only {points} landmark points in {} tables", landmarks(&content).len());
        }
    }

    #[test]
    fn the_digest_is_of_the_embedded_tables_and_moves_with_one_point() {
        let table = |hand_x: f32| {
            let mut frame = crate::character::landmarks_published::BakedLandmarkFrame::default();
            frame[Landmark::HandNear.slot()] = Some((hand_x, -30.0));
            bincode::serialize(&BakedLandmarks {
                frame_height: 64,
                clips: [(
                    "pet".to_string(),
                    BakedLandmarkClip {
                        frame_duration_s: 0.125,
                        gait_cycle_px: None,
                        looping: None,
                        frames: vec![frame],
                    },
                )]
                .into(),
                boxes: Default::default(),
            })
            .expect("the table encodes")
        };
        let (here, there) = (table(8.0), table(8.25));
        let digest = |bytes: &Vec<u8>, key: &'static str| landmark_tables_digest([(key, bytes.as_slice())]);
        assert_eq!(digest(&here, "dog"), digest(&here.clone(), "dog"));
        assert_ne!(digest(&here, "dog"), digest(&there, "dog"), "one hand moved a quarter pixel");
        assert_ne!(digest(&here, "dog"), digest(&here, "cat"), "the same table under another target");
    }

    /// The Shock Trooper's flipbook publishes his riot shield as a box, frame
    /// by frame: about the size of the shield part (61 x 167 sheet pixels), in
    /// front of his feet, as his art faces +x. His guard is placed from it
    /// (`ambition_combat::guard`).
    #[test]
    fn the_shock_wardens_shield_is_published_as_a_box() {
    let content = &crate::test_support::shared_sprites();
        let table = body_landmarks(&content, "shock_warden").expect("his flipbook publishes landmarks");
        let shield = table.part_box(PartBox::Shield, "idle", 0).expect("his idle draws his shield");
        let size = shield.size();
        assert!((55.0..100.0).contains(&size.x) && (150.0..200.0).contains(&size.y), "{shield:?}");
        assert!(shield.center().x > 20.0, "the shield is in front of his feet: {shield:?}");
        assert!(table.boxes.contains_key("walk") && table.boxes.contains_key("baton_attack"));
    }
}
