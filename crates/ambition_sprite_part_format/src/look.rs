//! Make the full table of a look from its base table and the parts it adds.

use std::collections::{BTreeMap, BTreeSet};

use crate::parts::{LookOver, Published, PublishedDraw};

impl Published {
    /// Check the paint order entries of a look on its own.
    pub fn validate_look(&self) -> Result<(), String> {
        let Some(over) = &self.over else { return Ok(()) };
        if self.schema_version < 9 {
            return Err("a look requires part schema 9".into());
        }
        if over.base == self.target {
            return Err("a look cannot be its own base".into());
        }
        for (row, clip) in &self.clips {
            let after = over.after.get(row).ok_or_else(|| format!("clip `{row}` has no paint order"))?;
            if after.len() != clip.frames.len()
                || after.iter().zip(&clip.frames).any(|(after, frame)| after.len() != frame.len())
            {
                return Err(format!("the paint order of `{row}` does not match its draws"));
            }
            if after.iter().flatten().flatten().any(|anchor| usize::from(*anchor) >= over.anchors.len()) {
                return Err(format!("the paint order of `{row}` names an unknown anchor"));
            }
        }
        Ok(())
    }

    /// This look drawn over `base`: the base draws without the removed tracks,
    /// with each added draw after its anchor. Pages and parts of the base come
    /// first, so the two looks use the same base pages. The landmarks and the
    /// motion data are those of the base.
    pub fn over(self, mut base: Self) -> Result<Self, String> {
        self.validate_look()?;
        let Some(LookOver { base: expected, without, anchors, after }) = self.over else {
            return Err(format!("`{}` is not a look", self.target));
        };
        if base.target != expected || base.over.is_some() {
            return Err(format!("the base must be the full table of `{expected}`"));
        }
        if self.frame_size != base.frame_size || self.feet_pixel != base.feet_pixel
            || self.placement != base.placement || (self.texel_scale - base.texel_scale).abs() > 1e-6
        {
            return Err(format!("the frame, feet or scale differs from `{expected}`"));
        }
        if !self.clips.keys().eq(base.clips.keys()) {
            return Err(format!("the clips differ from `{expected}`"));
        }
        let without: BTreeSet<&str> = without.iter().map(String::as_str).collect();
        // A quality tier publishes no tracks.
        if !base.tracks.is_empty() {
            if let Some(track) = without.iter().find(|track| !base.tracks.iter().any(|name| name == *track)) {
                return Err(format!("`{expected}` has no track `{track}` to remove"));
            }
        }

        let too_many = |_| "a look has too many pages, parts or tracks".to_owned();
        let first_page = u16::try_from(base.pages.len()).map_err(too_many)?;
        let first_part = u16::try_from(base.parts.len()).map_err(too_many)?;
        u16::try_from(base.pages.len() + self.pages.len()).map_err(too_many)?;
        u16::try_from(base.parts.len() + self.parts.len()).map_err(too_many)?;
        u16::try_from(base.tracks.len() + self.tracks.len()).map_err(too_many)?;
        base.pages.extend(self.pages);
        base.parts.extend(self.parts.into_iter().map(|mut part| {
            part.page += first_page;
            part
        }));

        let removed: BTreeSet<u16> = (0u16..).zip(&base.tracks)
            .filter(|(_, name)| without.contains(name.as_str())).map(|(id, _)| id).collect();
        let anchor_ids = if base.clips.is_empty() { Vec::new() } else {
            anchors.iter().map(|anchor| {
                (0u16..).zip(&base.tracks).find(|(_, name)| *name == anchor).map(|(id, _)| id)
                    .filter(|id| !removed.contains(id))
                    .ok_or_else(|| format!("`{expected}` does not draw the anchor `{anchor}`"))
            }).collect::<Result<Vec<u16>, String>>()?
        };
        base.track_parents.retain(|child, parent| !without.contains(child.as_str()) && !without.contains(parent.as_str()));
        base.head_tracks.retain(|track| !without.contains(track.as_str()));
        base.head_tracks.extend(self.head_tracks);
        base.pose_tracks.retain(|track| !without.contains(track.as_str()));
        for tracks in base.track_geometry.values_mut() {
            tracks.retain(|track, _| !without.contains(track.as_str()));
        }
        // A look can draw a removed track again with other art.
        let track_ids: Vec<u16> = self.tracks.into_iter().map(|name| {
            let id = base.tracks.iter().position(|track| *track == name).unwrap_or_else(|| {
                base.tracks.push(name);
                base.tracks.len() - 1
            });
            id as u16
        }).collect();
        let track_id = |id: u16| track_ids.get(usize::from(id)).copied()
            .ok_or_else(|| format!("a look draw names an unknown track {id}"));

        for ((row, clip), added) in base.clips.iter_mut().zip(self.clips.into_values()) {
            if clip.frames.len() != added.frames.len() {
                return Err(format!("`{row}` has another frame count than `{expected}`"));
            }
            for ((index, frame), (draws, after)) in clip.frames.iter_mut().enumerate().zip(added.frames.into_iter().zip(&after[row])) {
                let mut behind = Vec::new();
                let mut following: BTreeMap<u16, Vec<PublishedDraw>> = BTreeMap::new();
                for (mut draw, anchor) in draws.into_iter().zip(after) {
                    draw.part = draw.part.checked_add(first_part).ok_or("a look draw names an unknown part")?;
                    draw.track = draw.track.map(track_id).transpose()?;
                    draw.parent = draw.parent.map(track_id).transpose()?;
                    match anchor {
                        None => behind.push(draw),
                        Some(anchor) => following.entry(anchor_ids[usize::from(*anchor)]).or_default().push(draw),
                    }
                }
                let mut merged = behind;
                let kept: Vec<_> = std::mem::take(frame).into_iter()
                    .filter(|draw| draw.track.is_none_or(|track| !removed.contains(&track))).collect();
                let last: BTreeMap<u16, usize> = kept.iter().enumerate()
                    .filter_map(|(at, draw)| draw.track.map(|track| (track, at))).collect();
                for (at, draw) in kept.into_iter().enumerate() {
                    let track = draw.track.filter(|track| last[track] == at);
                    merged.push(draw);
                    if let Some(draws) = track.and_then(|track| following.remove(&track)) {
                        merged.extend(draws);
                    }
                }
                if let Some(track) = following.keys().next() {
                    return Err(format!("`{row}` frame {index} does not draw the anchor `{}`", base.tracks[usize::from(*track)]));
                }
                *frame = merged;
            }
        }
        base.schema_version = base.schema_version.max(self.schema_version);
        base.target = self.target;
        Ok(base)
    }
}

#[cfg(test)]
mod tests {
    use crate::{compile_metadata, read_ron};

    const BASE: &str = r#"(schema_version: 4, target: "bird", pages: ["bird_parts.png"], frame_size: (8, 8), feet_pixel: (4.0, 8.0),
        parts: [(name: "body", page: 0, rect: (0, 0, 2, 2), pivot: (0.0, 0.0)), (name: "crest", page: 0, rect: (2, 0, 2, 2), pivot: (0.0, 0.0))],
        tracks: ["body", "crest", "hand"],
        clips: {"idle": (frame_duration_s: 0.1, frames: [[
            (part: 0, at: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 0),
            (part: 1, at: (0.0, 1.0), rotation: 0.0, scale: (1.0, 1.0), track: 1),
            (part: 0, at: (0.0, 2.0), rotation: 0.0, scale: (1.0, 1.0), track: 2)]])})"#;
    const LOOK: &str = r#"(schema_version: 9, target: "bird_hooded", pages: ["bird_hooded_parts.png"], frame_size: (8, 8), feet_pixel: (4.0, 8.0),
        parts: [(name: "hood", page: 0, rect: (0, 0, 3, 3), pivot: (0.0, 0.0))],
        tracks: ["nape", "hood"],
        over: (base: "bird", without: ["crest"], anchors: ["body"], after: {"idle": [[None, 0]]}),
        clips: {"idle": (frame_duration_s: 0.1, frames: [[
            (part: 0, at: (1.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 0),
            (part: 0, at: (1.0, 1.0), rotation: 0.0, scale: (1.0, 1.0), track: 1)]])})"#;

    #[test]
    fn a_look_draws_its_base_with_the_changed_parts_in_their_place() {
        let whole = read_ron(LOOK).unwrap().over(read_ron(BASE).unwrap()).unwrap();
        assert_eq!((whole.target.as_str(), whole.over.is_none()), ("bird_hooded", true));
        assert_eq!(whole.pages, ["bird_parts.png", "bird_hooded_parts.png"]);
        let drawn: Vec<_> = whole.clips["idle"].frames[0].iter()
            .map(|draw| (whole.tracks[usize::from(draw.track.unwrap())].as_str(), whole.parts[usize::from(draw.part)].name.as_str(), whole.parts[usize::from(draw.part)].page))
            .collect();
        assert_eq!(drawn, [("nape", "hood", 1), ("body", "body", 0), ("hood", "hood", 1), ("hand", "body", 0)]);
    }

    #[test]
    fn a_quality_tier_of_a_look_joins_parts_and_pages_only() {
        let tier = |text: &str| {
            let mut table = read_ron(text).unwrap();
            table.clips.clear();
            table.tracks.clear();
            if let Some(over) = &mut table.over { over.after.clear(); }
            table
        };
        let whole = tier(LOOK).over(tier(BASE)).unwrap();
        assert_eq!(whole.parts.iter().map(|part| part.name.as_str()).collect::<Vec<_>>(), ["body", "crest", "hood"]);
        assert_eq!(whole.pages.len(), 2);
    }

    #[test]
    fn a_look_that_does_not_fit_its_base_is_refused() {
        for (from, to) in [("[\"crest\"]", "[\"tail\"]"), ("[\"body\"]", "[\"crest\"]"), ("(8, 8)", "(9, 8)"), ("\"idle\"", "\"walk\""), ("base: \"bird\"", "base: \"fish\"")] {
            let look = read_ron(&LOOK.replace(from, to)).unwrap();
            assert!(look.over(read_ron(BASE).unwrap()).is_err(), "{to}");
        }
        for (from, to) in [("[None, 0]", "[None]"), ("[None, 0]", "[None, 1]"), ("schema_version: 9", "schema_version: 8")] {
            assert!(compile_metadata("bird_hooded_parts.ron", LOOK.replace(from, to).as_bytes()).is_err(), "{to}");
        }
        assert!(compile_metadata("bird_hooded_parts.ron", LOOK.as_bytes()).is_ok());
    }
}
