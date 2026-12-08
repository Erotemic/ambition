//! Sprite quality keys and the geometry projection of part tables.

use std::path::Path;

pub const TIERS: [(&str, &str); 3] = [("sprites/half", "0_5x"), ("sprites/quarter", "0_25x"), ("sprites/potato", "potato")];

pub fn tier_marker(path: &str) -> Option<&'static str> {
    let rest = path.strip_prefix("sprites/").or_else(|| path.split_once("/sprites/").map(|(_, rest)| rest))?;
    let tier = rest.split_once('/')?.0;
    TIERS.iter().find_map(|(folder, marker)| (folder.strip_prefix("sprites/") == Some(tier)).then_some(*marker))
}

/// The key of a sheet whose file root is `root`: the root, and the tier
/// marker of a tier folder (`<root>.<marker>`).
pub fn sheet_key(root: &str, path: &Path) -> String {
    let marker = path.to_str().and_then(tier_marker);
    match marker {
        Some(marker) => format!("{root}.{marker}"),
        None => root.to_owned(),
    }
}

/// The landmark table of one published part flipbook: the place of each
/// landmark track in each frame of each clip. `None` when the flipbook tracks
/// no landmark, so that such a target has no table.
///
/// A mirror row (`<row>~mirrored`) is not read: a body that faces the other
/// way mirrors the row's points about its feet.
pub fn landmarks_of(published: &super::published::Published) -> Option<super::landmarks_published::BakedLandmarks> {
    use super::landmarks_published as lp;
    published.validate_landmarks().ok()?;
    let track_name = |track: Option<u16>| track.and_then(|track| published.tracks.get(usize::from(track)));
    // The four corners of a draw's quad, from the feet: the part turned
    // (radians, clockwise with +y down) and scaled about its pivot, its pivot
    // at `at`. A table at another texel scale states its rect in its texels.
    let corners = |draw: &super::published::PublishedDraw| -> Option<[(f32, f32); 4]> {
        let part = published.parts.get(usize::from(draw.part))?;
        let scale = published.texel_scale.max(f32::EPSILON);
        let (w, h) = (part.rect.2 as f32 / scale, part.rect.3 as f32 / scale);
        let (px, py) = (part.pivot.0 / scale, part.pivot.1 / scale);
        let (c, s) = (draw.rotation.cos(), draw.rotation.sin());
        Some([(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(|(x, y)| {
            let (lx, ly) = ((x - px) * draw.scale.0, (y - py) * draw.scale.1);
            (draw.at.0 + c * lx - s * ly, draw.at.1 + s * lx + c * ly)
        }))
    };
    let mut clips = std::collections::BTreeMap::new();
    let mut boxes = std::collections::BTreeMap::new();
    let mut any = !published.gait_cycle_px.is_empty();
    for (name, clip) in &published.clips {
        if name.contains('~') {
            continue;
        }
        // A track the visual optimization changed is read from its recorded
        // geometry, in every frame, and never from the optimized draws: a
        // frame that recorded no draw of it has none.
        let recorded = published.track_geometry.get(name);
        let replaced = |track: &str| recorded.is_some_and(|tracks| tracks.contains_key(track));
        let recorded_at = |index: usize| {
            recorded.into_iter().flatten().filter_map(move |(track, frames)| Some((track.as_str(), frames.get(index).copied().flatten()?)))
        };
        let mut frames: Vec<lp::BakedLandmarkFrame> = clip
            .frames
            .iter()
            .enumerate()
            .map(|(index, frame)| {
                lp::landmark_frame(
                    recorded_at(index).map(|(track, (at, _))| (track, at)).chain(
                        frame.iter().filter_map(|draw| track_name(draw.track).filter(|name| !replaced(name)).map(|name| (name.as_str(), draw.at))),
                    ),
                )
            })
            .collect();
        if let Some(points) = published.landmarks.get(name) {
            for (frame, points) in frames.iter_mut().zip(points) {
                for (point, at) in points {
                    if let Some(slot) = lp::LANDMARK_NAMES.iter().position(|name| *name == point) {
                        frame[slot] = Some(*at);
                    }
                }
            }
        }
        any |= frames.iter().flatten().any(Option::is_some);
        let framed: Vec<lp::BakedBoxFrame> = clip
            .frames
            .iter()
            .enumerate()
            .map(|(index, frame)| {
                lp::box_frame(
                    recorded_at(index)
                        .map(|(track, (_, (x0, y0, x1, y1)))| (track, [(x0, y0), (x1, y0), (x0, y1), (x1, y1)]))
                        .chain(frame.iter().filter_map(|draw| {
                            let name = track_name(draw.track)?;
                            (!replaced(name)).then_some((name.as_str(), corners(draw)?))
                        })),
                )
            })
            .collect();
        if framed.iter().flatten().any(Option::is_some) {
            any = true;
            boxes.insert(name.clone(), framed);
        }
        clips.insert(
            name.clone(),
            lp::BakedLandmarkClip {
                frame_duration_s: clip.frame_duration_s,
                gait_cycle_px: published.gait_cycle_px.get(name).copied(),
                looping: clip.looping,
                frames,
            },
        );
    }
    any.then_some(lp::BakedLandmarks {
        frame_height: published.frame_size.1,
        clips,
        boxes,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn named_points_keep_their_authored_pose_without_a_draw_track() {
        let text = r#"(
            schema_version: 4, target: "eyes", pages: [], frame_size: (32, 32), feet_pixel: (16.0, 32.0), parts: [],
            clips: { "crouch": (frame_duration_s: 0.1, frames: [[], []]) },
            landmarks: { "crouch": [{ "eye": (8.0, -12.0) }, { "eye": (9.0, -13.0) }] },
        )"#;
        let published = ambition_sprite_part_format::read_ron(text).unwrap();
        let projected = super::landmarks_of(&published).unwrap();
        let eye = super::super::landmarks_published::LANDMARK_NAMES.iter().position(|name| *name == "eye").unwrap();
        assert_eq!(projected.clips["crouch"].frames[0][eye], Some((8.0, -12.0)));
        assert_eq!(projected.clips["crouch"].frames[1][eye], Some((9.0, -13.0)));
        let bad = ambition_sprite_part_format::read_ron(&text.replace("[], []", "[]")).unwrap();
        assert!(super::landmarks_of(&bad).is_none(), "a missing frame cannot shift a point onto another pose");
    }

    /// A rigid merge renamed `head` to `head+hair`, and a symmetric split
    /// stored the left half of a 20 by 12 `shield` under its name: the
    /// recorded geometry keeps the head's place and the whole shield, and a
    /// frame that recorded no shield has none, though an optimized draw is
    /// named `shield` there.
    #[test]
    fn recorded_track_geometry_survives_merges_and_splits() {
        let text = r#"(
            schema_version: 4, target: "warden", pages: ["warden_parts.png"], frame_size: (64, 64), feet_pixel: (32.0, 64.0),
            parts: [(name: "head+hair", page: 0, rect: (0, 0, 8, 8), pivot: (4.0, 8.0)),
                    (name: "shield/half", page: 0, rect: (0, 8, 10, 12), pivot: (10.0, 6.0))],
            tracks: ["head+hair", "shield", "shield~mirror"],
            clips: { "block": (frame_duration_s: 0.1, frames: [
                [(part: 0, at: (0.0, -40.0), rotation: 0.0, scale: (1.0, 1.0), track: 0),
                 (part: 1, at: (10.0, -20.0), rotation: 0.0, scale: (1.0, 1.0), track: 1),
                 (part: 1, at: (10.0, -20.0), rotation: 0.0, scale: (-1.0, 1.0), track: 2)],
                [(part: 1, at: (10.0, -20.0), rotation: 0.0, scale: (1.0, 1.0), track: 1)],
            ]) },
            track_geometry: { "block": {
                "head": [Some(((0.0, -42.0), (-4.0, -50.0, 4.0, -42.0))), None],
                "shield": [Some(((10.0, -20.0), (0.0, -26.0, 20.0, -14.0))), None],
            } },
        )"#;
        let published = ambition_sprite_part_format::read_ron(text).unwrap();
        let projected = super::landmarks_of(&published).unwrap();
        let head = super::super::landmarks_published::LANDMARK_NAMES.iter().position(|name| *name == "head").unwrap();
        let shield = super::super::landmarks_published::BOX_TRACKS.iter().position(|name| *name == "shield").unwrap();
        assert_eq!(projected.clips["block"].frames[0][head], Some((0.0, -42.0)));
        assert_eq!(projected.boxes["block"][0][shield], Some((0.0, -26.0, 20.0, -14.0)));
        assert_eq!(projected.boxes["block"][1][shield], None, "a recorded absence is not read from the optimized draws");
        // Control: without the record, the split half is all the box there is.
        let record = &text[text.find("track_geometry").unwrap()..text.rfind(')').unwrap()];
        let inferred = ambition_sprite_part_format::read_ron(&text.replace(record, "")).unwrap();
        let half = super::landmarks_of(&inferred).unwrap();
        assert_eq!(half.boxes["block"][0][shield], Some((0.0, -26.0, 10.0, -14.0)));
        assert_eq!(half.clips["block"].frames[0][head], None);
    }
}
