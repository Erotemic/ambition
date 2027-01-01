//! The published sprite-part wire format. Build tools and the live reader use these types.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// How a flipbook's draws were published to land. The runtime draws both the
/// same way (at `at`, resampled); the renderer's offline oracle is what
/// differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
pub enum RigPlacement {
    /// Whole-pixel pivots and places: a rig painted at frame resolution.
    #[default]
    Snapped,
    /// Exact places between pixels: a supersampled rig, each part reduced on
    /// its own.
    Continuous,
}

/// How a clip draws between two of its frames. Published per clip; the
/// runtime never chooses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
pub enum ClipTween {
    /// Each frame whole until the next.
    #[default]
    Step,
    /// Interpolate the transform, opacity, and tint linearly.
    Linear,
    /// Use cubic easing for the transform and linear interpolation for opacity and tint.
    SmoothPose,
}

/// The road a published character is drawn by. The flipbook is published
/// either way (the capability, and the offline proof that it redraws the
/// sheet); `Baked` is a measured verdict that parts cost more than the sheet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Realize {
    #[default]
    Parts,
    Baked,
}

#[derive(Deserialize, Serialize)]
pub struct Published {
    pub schema_version: u32,
    #[serde(default = "full_resolution")]
    pub texel_scale: f32,
    pub target: String,
    pub pages: Vec<String>,
    pub frame_size: (u32, u32),
    pub feet_pixel: (f32, f32),
    /// Schema 3; snapped before it.
    #[serde(default)]
    pub placement: RigPlacement,
    pub parts: Vec<PublishedPart>,
    /// Schema 2: the track names a draw's `track` indexes.
    #[serde(default)]
    pub tracks: Vec<String>,
    /// Tracks on the head bone and its children. An empty set uses the track names.
    #[serde(default)]
    pub head_tracks: BTreeSet<String>,
    /// Schema 5: child track name to parent track name. Interpolate the
    /// rigid transform of a child in its parent's frame. Texture scale is
    /// not a joint scale. A missing table keeps the independent draw rule.
    #[serde(default)]
    pub track_parents: BTreeMap<String, String>,
    pub clips: BTreeMap<String, PublishedClip>,
    /// Named points per clip and frame, in full-resolution pixels from the
    /// feet. These points do not depend on the texture quality.
    #[serde(default)]
    pub landmarks: BTreeMap<String, Vec<BTreeMap<String, (f32, f32)>>>,
    /// Ground travel per loop in full-resolution sheet pixels.
    #[serde(default)]
    pub gait_cycle_px: BTreeMap<String, f32>,
    /// Per clip, the tracks whose place or bounds the publisher's visual
    /// optimization changed (a rigid merge renames `head` to `head+hair`; a
    /// symmetric split stores half a `shield`): each frame's place (its
    /// first draw's `at`) and bounds (`(min_x, min_y, max_x, max_y)` of its
    /// draws' quads) as recorded before that, in full-resolution pixels from
    /// the feet; `None` where the frame does not draw the track. A reader of
    /// track geometry takes these for the tracks named and reads every other
    /// track from the draws. Absent: no optimization changed a track.
    #[serde(default)]
    pub track_geometry: BTreeMap<String, BTreeMap<String, Vec<Option<TrackGeometry>>>>,
    /// Absent in a flipbook that realizes every row from parts.
    #[serde(default)]
    pub baked_clips: Vec<String>,
    /// Which road the game draws this character by, decided at publish from
    /// the measured cost (`part_flipbook.realization_by_cost`). Absent: parts.
    #[serde(default)]
    pub realize: Realize,
    /// Schema 6. Allow clips to tween these tracks when the raster changes.
    #[serde(default)]
    pub pose_tracks: Vec<String>,
    /// Schema 9. This table is a look of another table: it holds only the
    /// parts that the look adds. [`Published::over`] makes the full table.
    #[serde(default)]
    pub over: Option<LookOver>,
    /// Schema 10. This character takes pictures and movements from a table
    /// that many characters share. [`Published::dressed`] makes the full table.
    #[serde(default)]
    pub worn: Option<Worn>,
    /// Schema 11. The colours of this character's paint slots, for each track
    /// that draws a part with a mask: `(track, paint)`.
    #[serde(default)]
    pub paints: Vec<(u16, Paint)>,
    /// Schema 13. This table is another table in other colours: its parts are
    /// masks. [`Published::recoloured`] makes the full table.
    #[serde(default)]
    pub recolour: Option<Recolour>,
    /// Each part in other colours than in its picture. Only a full table of a
    /// recolour has it, and no file has it.
    #[serde(skip)]
    pub recoloured: BTreeMap<u16, PaintedPart>,
}

/// How a look changes the colours of its base. The part number `i` of this
/// table is a mask: how much of three colours each texel of a base part has.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Recolour {
    /// The target of the base table. Its files are in the same directory.
    pub base: String,
    /// The difference from each colour of the base to that of this look, in
    /// sRGB. Number 0 is no change.
    pub change: Vec<(f32, f32, f32)>,
    /// For each mask: the base part, and the numbers in `change` of its three
    /// colours. A base part can have two masks.
    pub of: Vec<(u16, (u16, u16, u16))>,
}

/// The masks of a part and the change of each of their colours:
/// `art' = art + sum(mask * change)`, where `art` is premultiplied.
#[derive(Debug, Clone, PartialEq)]
pub struct PaintedPart {
    pub masks: [Option<(u16, (u32, u32, u32, u32))>; 2],
    pub change: [(f32, f32, f32); 6],
}

/// A colour for each of the three slots of a mask, in sRGB:
/// `art = neutral + mask.r * paint[0] + mask.g * paint[1] + mask.b * paint[2]`,
/// where `neutral` is premultiplied.
pub type Paint = [(f32, f32, f32); 3];

/// What a character takes from a shared table, its wardrobe. The draws that
/// only this character has are in its `clips`. In those draws, and in `swap`,
/// a part number is that of the joined table: the parts of the wardrobe come
/// first.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Worn {
    /// The target of the wardrobe. Its files are in the same directory.
    pub base: String,
    /// Added to the place of each shared draw. Each character has the feet of
    /// its own frame.
    #[serde(default)]
    pub shift: (f32, f32),
    /// The tracks of this character that move as a track of the wardrobe does.
    #[serde(default)]
    pub tracks: Vec<WornTrack>,
    /// The distinct paint orders, as numbers of this table's `tracks`. A track
    /// that draws twice is there twice.
    #[serde(default)]
    pub orders: Vec<Vec<u16>>,
    /// For each clip and frame: its paint order in `orders`.
    #[serde(default)]
    pub paint: BTreeMap<String, Vec<u16>>,
}

/// One track of a character with the movement of a wardrobe track.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct WornTrack {
    pub track: u16,
    /// The name of the wardrobe track.
    pub motion: String,
    /// The colour of the track in all clips. Absent: as painted.
    #[serde(default)]
    pub tint: Option<(f32, f32, f32)>,
    /// `(from, to)`: draw the part `to` where the wardrobe track draws `from`.
    #[serde(default)]
    pub swap: Vec<(u16, u16)>,
}

/// How a look changes its base table. Both tables have the same frame, feet
/// and clips.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct LookOver {
    /// The target of the base table. Its files are in the same directory.
    pub base: String,
    /// The base tracks that this look does not draw.
    #[serde(default)]
    pub without: Vec<String>,
    /// The base track names that `after` indexes.
    #[serde(default)]
    pub anchors: Vec<String>,
    /// For each clip, frame and draw of this table: the base track that the
    /// draw is painted directly after. `None` is behind all the base draws.
    /// A quality tier has no draws, so it has no entries here.
    #[serde(default)]
    pub after: BTreeMap<String, Vec<Vec<Option<u16>>>>,
}

/// A track's place and bounds in one frame ([`Published::track_geometry`]).
pub type TrackGeometry = ((f32, f32), (f32, f32, f32, f32));

#[derive(Deserialize, Serialize)]
pub struct PublishedPart {
    /// Label at this part index. A quality tier keeps the label at the same index.
    pub name: String,
    pub page: u16,
    pub rect: (u32, u32, u32, u32),
    pub pivot: (f32, f32),
    /// Schema 11. The page and the rectangle of the mask of this part: how
    /// much of each paint slot a texel has. It has the size of `rect`.
    #[serde(default)]
    pub mask: Option<(u16, (u32, u32, u32, u32))>,
}

#[derive(Deserialize, Serialize)]
pub struct PublishedClip {
    pub frame_duration_s: f32,
    #[serde(default)]
    pub looping: Option<bool>,
    #[serde(default)]
    pub tween: ClipTween,
    /// Schema 3: absent for a clip whose frames are opaque.
    #[serde(default)]
    pub frame_opacity: Vec<f32>,
    pub frames: Vec<Vec<PublishedDraw>>,
}

#[derive(Deserialize, Serialize)]
pub struct PublishedDraw {
    pub part: u16,
    pub at: (f32, f32),
    pub rotation: f32,
    pub scale: (f32, f32),
    #[serde(default)]
    pub track: Option<u16>,
    /// Schema 3: absent for an opaque draw.
    #[serde(default = "opaque")]
    pub opacity: f32,
    /// Absent for a draw as painted.
    #[serde(default)]
    pub tint: Option<(f32, f32, f32)>,
    /// Schema 8. The parent track for this pose. Omit it at a free placement.
    /// Use `track_parents` for a binding that stays the same.
    #[serde(default)]
    pub parent: Option<u16>,
}

pub struct HierarchyLayout {
    pub order: Vec<(u16, Option<u16>)>,
    pub has_pose_parents: bool,
}

/// Get the order for transform evaluation. All parent IDs must come before
/// their children. Paint order stays independent.
pub fn parent_first(mut pending: BTreeMap<u16, Option<u16>>) -> Result<Vec<(u16, Option<u16>)>, String> {
    let mut order = Vec::with_capacity(pending.len());
    while !pending.is_empty() {
        let ready: Vec<_> = pending.iter().filter_map(|(&track, &parent)| {
            if parent.is_none_or(|p| !pending.contains_key(&p)) {
                Some((track, parent))
            } else { None }
        }).collect();
        if ready.is_empty() {
            return Err("cycle in the part hierarchy".into());
        }
        for entry in ready {
            pending.remove(&entry.0);
            order.push(entry);
        }
    }
    Ok(order)
}

impl PublishedDraw {
    fn valid_pose(&self) -> bool {
        [self.at.0, self.at.1, self.rotation, self.scale.0, self.scale.1]
            .iter().all(|value| value.is_finite()) && self.scale.0 != 0.0 && self.scale.1 != 0.0
    }
}

fn full_resolution() -> f32 {
    1.0
}

fn opaque() -> f32 {
    1.0
}

impl Published {
    /// Check the masks and the paints.
    pub fn validate_paint(&self) -> Result<(), String> {
        if self.schema_version < 11 && (!self.paints.is_empty() || self.parts.iter().any(|part| part.mask.is_some())) {
            return Err("a mask or a paint requires part schema 11".into());
        }
        for part in &self.parts {
            let Some((page, rect)) = part.mask else { continue };
            if usize::from(page) >= self.pages.len() || (rect.2, rect.3) != (part.rect.2, part.rect.3) {
                return Err(format!("the mask of `{}` does not match its picture", part.name));
            }
        }
        for (track, paint) in &self.paints {
            let shown = |value: &f32| (0.0..=1.0).contains(value);
            if usize::from(*track) >= self.tracks.len() || !paint.iter().all(|(r, g, b)| [r, g, b].into_iter().all(shown)) {
                return Err(format!("the paint of track {track} is not valid"));
            }
        }
        Ok(())
    }

    /// Check that the schema supports each clip's tween mode.
    pub fn validate_tweens(&self) -> Result<(), String> {
        if self.schema_version >= 7 {
            return Ok(());
        }
        if let Some((row, _)) = self.clips.iter().find(|(_, clip)| clip.tween == ClipTween::SmoothPose) {
            return Err(format!("clip `{row}` uses SmoothPose, which requires part schema 7"));
        }
        Ok(())
    }

    /// Get the track IDs for which motion is independent of the raster.
    pub fn pose_track_ids(&self) -> Result<BTreeSet<u16>, String> {
        let mut ids = BTreeSet::new();
        if self.pose_tracks.is_empty() {
            return Ok(ids);
        }
        if self.schema_version < 6 {
            return Err("pose_tracks requires part schema 6".into());
        }
        for name in &self.pose_tracks {
            let mut matches = self.tracks.iter().enumerate().filter(|(_, track)| *track == name);
            let id = matches.next().and_then(|(id, _)| u16::try_from(id).ok())
                .filter(|id| *id != u16::MAX)
                .ok_or_else(|| format!("unknown pose track `{name}`"))?;
            if matches.next().is_some() || !ids.insert(id) {
                return Err(format!("duplicate pose track `{name}`"));
            }
        }
        for (row, clip) in &self.clips {
            for (index, frame) in clip.frames.iter().enumerate() {
                let mut seen = BTreeSet::new();
                for draw in frame {
                    if let Some(id) = draw.track.filter(|id| ids.contains(id)) {
                        if !seen.insert(id) {
                            return Err(format!("`{row}` frame {index} draws pose track {id} twice"));
                        }
                        if !draw.valid_pose() {
                            return Err(format!("`{row}` frame {index} has an invalid pose transform"));
                        }
                    }
                }
            }
        }
        Ok(ids)
    }

    /// Check the bindings in each frame and get the constant parent order.
    pub fn validate_hierarchy(&self) -> Result<HierarchyLayout, String> {
        if !self.head_tracks.is_empty() {
            if self.schema_version < 12 {
                return Err("head_tracks requires part schema 12".into());
            }
            if let Some(name) = self.head_tracks.iter().find(|name| !self.tracks.contains(name)) {
                return Err(format!("unknown head track {name:?}"));
            }
        }
        let mut pose_tracks = BTreeSet::new();
        for draw in self.clips.values().flat_map(|clip| clip.frames.iter().flatten()) {
            let Some(parent) = draw.parent else { continue };
            if self.schema_version < 8 {
                return Err("a draw parent requires part schema 8".into());
            }
            let track = draw.track.ok_or("a draw parent requires a child track")?;
            for id in [track, parent] {
                if id == u16::MAX || usize::from(id) >= self.tracks.len() {
                    return Err(format!("unknown hierarchy track {id}"));
                }
                pose_tracks.insert(id);
            }
        }
        let has_pose_parents = !pose_tracks.is_empty();
        if self.track_parents.is_empty() && !has_pose_parents {
            return Ok(HierarchyLayout { order: Vec::new(), has_pose_parents });
        }
        if self.schema_version < 5 {
            return Err("track_parents requires part schema 5".into());
        }
        let ids: BTreeMap<&str, usize> = self.tracks.iter().enumerate()
            .map(|(i, name)| (name.as_str(), i)).collect();
        if ids.len() != self.tracks.len() {
            return Err("duplicate track name in hierarchy table".into());
        }
        let id = |name: &str| -> Result<u16, String> {
            ids.get(name).and_then(|i| u16::try_from(*i).ok())
                .filter(|i| *i != u16::MAX)
                .ok_or_else(|| format!("unknown hierarchy track `{name}`"))
        };
        let mut parents = BTreeMap::new();
        for (child, parent) in &self.track_parents {
            let (child, parent) = (id(child)?, id(parent)?);
            parents.entry(parent).or_insert(None);
            parents.insert(child, Some(parent));
        }
        let order = parent_first(parents.clone())?;
        for (row, clip) in &self.clips {
            for (index, frame) in clip.frames.iter().enumerate() {
                let mut present = BTreeMap::new();
                let mut has_binding = false;
                for draw in frame {
                    if let Some(track) = draw.track.filter(|track| parents.contains_key(track) || pose_tracks.contains(track)) {
                        let fixed = parents.get(&track).copied().flatten();
                        if draw.parent.is_some() && fixed.is_some() {
                            return Err(format!("track {track} has a pose parent and a fixed parent"));
                        }
                        has_binding |= draw.parent.is_some();
                        if present.insert(track, draw.parent.or(fixed)).is_some() {
                            return Err(format!("`{row}` frame {index} draws hierarchy track {track} twice"));
                        }
                        if !draw.valid_pose() {
                            return Err(format!("`{row}` frame {index} has an invalid hierarchy transform"));
                        }
                    }
                }
                for (&track, &parent) in &present {
                    if let Some(parent) = parent {
                        if !present.contains_key(&parent) {
                            return Err(format!("`{row}` frame {index} draws track {track} without parent {parent}"));
                        }
                    }
                }
                if has_binding {
                    parent_first(present).map_err(|error| format!("`{row}` frame {index}: {error}"))?;
                }
            }
        }
        Ok(HierarchyLayout { order, has_pose_parents })
    }

    /// Check that every named point has one finite position in its clip
    /// frame, and every recorded track geometry one entry per clip frame.
    pub fn validate_landmarks(&self) -> Result<(), String> {
        for (row, tracks) in &self.track_geometry {
            let clip = self.clips.get(row).ok_or_else(|| format!("track geometry names an absent clip `{row}`"))?;
            for (track, frames) in tracks {
                if frames.len() != clip.frames.len() {
                    return Err(format!("`{row}` track `{track}` has {} geometry frames for {} clip frames", frames.len(), clip.frames.len()));
                }
                let finite = |values: &[f32]| values.iter().all(|v| v.is_finite());
                if frames.iter().flatten().any(|((x, y), (x0, y0, x1, y1))| !finite(&[*x, *y, *x0, *y0, *x1, *y1]) || x0 > x1 || y0 > y1) {
                    return Err(format!("`{row}` track `{track}` has a geometry that is not finite or not ordered"));
                }
            }
        }
        for (row, frames) in &self.landmarks {
            let clip = self.clips.get(row).ok_or_else(|| format!("landmarks name an absent clip `{row}`"))?;
            if frames.len() != clip.frames.len() {
                return Err(format!("`{row}` has {} landmark frames for {} clip frames", frames.len(), clip.frames.len()));
            }
            for (frame, points) in frames.iter().enumerate() {
                for (name, (x, y)) in points {
                    if !x.is_finite() || !y.is_finite() {
                        return Err(format!("`{row}` frame {frame} landmark `{name}` is not finite"));
                    }
                }
            }
        }
        Ok(())
    }
}
