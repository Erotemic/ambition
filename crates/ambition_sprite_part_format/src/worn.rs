//! Make the full table of a character that draws from a shared wardrobe.

use std::collections::BTreeMap;

use crate::parts::{Published, PublishedDraw, PublishedPart, Worn};

impl Published {
    /// Check the shared draws of a worn table on its own.
    pub fn validate_worn(&self) -> Result<(), String> {
        let Some(worn) = &self.worn else { return Ok(()) };
        if self.schema_version < 10 {
            return Err("a worn table requires part schema 10".into());
        }
        if self.over.is_some() || worn.base == self.target {
            return Err("a worn table needs one other table as its base".into());
        }
        let known = |track: u16| usize::from(track) < self.tracks.len();
        if !worn.tracks.iter().all(|entry| known(entry.track)) || !worn.orders.iter().flatten().all(|track| known(*track)) {
            return Err("a worn table names an unknown track".into());
        }
        if !worn.shift.0.is_finite() || !worn.shift.1.is_finite() {
            return Err("a worn table has an invalid shift".into());
        }
        for (row, clip) in &self.clips {
            let paint = worn.paint.get(row).ok_or_else(|| format!("clip `{row}` has no paint order"))?;
            if paint.len() != clip.frames.len() || paint.iter().any(|order| usize::from(*order) >= worn.orders.len()) {
                return Err(format!("the paint order of `{row}` does not match its frames"));
            }
        }
        Ok(())
    }

    /// This character with the draws it takes from `wardrobe`. The pages and
    /// the parts of the wardrobe come first, so all its characters use the same
    /// pages. The frame, feet, landmarks and clip times are the character's.
    pub fn dressed(mut self, wardrobe: &Self) -> Result<Self, String> {
        self.validate_worn()?;
        let Some(Worn { base, shift, tracks, orders, paint }) = self.worn.take() else {
            return Err(format!("`{}` draws from no wardrobe", self.target));
        };
        if wardrobe.target != base || wardrobe.over.is_some() || wardrobe.worn.is_some() {
            return Err(format!("the base must be the full table of `{base}`"));
        }
        if (self.texel_scale - wardrobe.texel_scale).abs() > 1e-6 || self.placement != wardrobe.placement {
            return Err(format!("the scale or the placement differs from `{base}`"));
        }
        let too_many = |_| "a worn table has too many pages or parts".to_owned();
        let first_page = u16::try_from(wardrobe.pages.len()).map_err(too_many)?;
        u16::try_from(wardrobe.pages.len() + self.pages.len()).map_err(too_many)?;
        u16::try_from(wardrobe.parts.len() + self.parts.len()).map_err(too_many)?;
        self.pages.splice(0..0, wardrobe.pages.iter().cloned());
        for part in &mut self.parts {
            part.page += first_page;
            if let Some((page, _)) = &mut part.mask {
                *page += first_page;
            }
        }
        self.parts.splice(0..0, wardrobe.parts.iter().map(|part| PublishedPart {
            name: part.name.clone(), page: part.page, rect: part.rect, pivot: part.pivot, mask: part.mask,
        }));

        // A quality tier has parts and pages only.
        if self.clips.is_empty() { return Ok(self); }
        let motions: BTreeMap<&str, u16> = (0u16..).zip(&wardrobe.tracks).map(|(id, name)| (name.as_str(), id)).collect();
        // For each own track: the wardrobe track, the tint and the swapped parts.
        let mut shared = BTreeMap::new();
        for entry in tracks {
            let motion = *motions.get(entry.motion.as_str()).ok_or_else(|| format!("`{base}` has no track `{}`", entry.motion))?;
            shared.insert(entry.track, (motion, entry.tint, entry.swap.into_iter().collect::<BTreeMap<u16, u16>>()));
        }
        let parts = self.parts.len();
        for (row, clip) in &mut self.clips {
            let moves = wardrobe.clips.get(row).ok_or_else(|| format!("`{base}` has no clip `{row}`"))?;
            if moves.frames.len() != clip.frames.len() {
                return Err(format!("`{row}` has another frame count than in `{base}`"));
            }
            for (index, (frame, moves)) in clip.frames.iter_mut().zip(&moves.frames).enumerate() {
                let order = &orders[usize::from(paint[row][index])];
                let mut own: BTreeMap<u16, std::collections::VecDeque<PublishedDraw>> = BTreeMap::new();
                for draw in std::mem::take(frame) {
                    let track = draw.track.ok_or_else(|| format!("`{row}` frame {index} has a draw without a track"))?;
                    own.entry(track).or_default().push_back(draw);
                }
                let mut taken: BTreeMap<u16, usize> = BTreeMap::new();
                for track in order {
                    let missing = || format!("`{row}` frame {index} has no draw for `{}`", self.tracks[usize::from(*track)]);
                    let draw = if let Some((motion, tint, swap)) = shared.get(track) {
                        let at = taken.entry(*track).or_default();
                        let draw = draw_of(moves, *motion, *at).ok_or_else(missing)?;
                        *at += 1;
                        PublishedDraw {
                            part: swap.get(&draw.part).copied().unwrap_or(draw.part),
                            at: (draw.at.0 + shift.0, draw.at.1 + shift.1),
                            rotation: draw.rotation, scale: draw.scale, track: Some(*track),
                            opacity: draw.opacity, tint: *tint, parent: None,
                        }
                    } else {
                        own.get_mut(track).and_then(|draws| draws.pop_front()).ok_or_else(missing)?
                    };
                    if usize::from(draw.part) >= parts {
                        return Err(format!("`{row}` frame {index} names an unknown part {}", draw.part));
                    }
                    frame.push(draw);
                }
                if own.values().any(|draws| !draws.is_empty()) {
                    return Err(format!("`{row}` frame {index} has a draw outside its paint order"));
                }
            }
        }
        Ok(self)
    }
}

/// The `nth` draw of `track` in one frame.
fn draw_of(frame: &[PublishedDraw], track: u16, nth: usize) -> Option<&PublishedDraw> {
    frame.iter().filter(|draw| draw.track == Some(track)).nth(nth)
}

#[cfg(test)]
mod tests {
    use crate::{compile_metadata, read_ron};

    const WARDROBE: &str = r#"(schema_version: 4, target: "wardrobe", pages: ["wardrobe_parts.png"], frame_size: (8, 8), feet_pixel: (4.0, 8.0),
        parts: [(name: "shirt", page: 0, rect: (0, 0, 2, 2), pivot: (0.0, 0.0)), (name: "leg", page: 0, rect: (2, 0, 2, 2), pivot: (0.0, 0.0))],
        tracks: ["torso", "leg"],
        clips: {"idle": (frame_duration_s: 0.1, frames: [[
            (part: 0, at: (0.0, -4.0), rotation: 0.5, scale: (1.0, 1.0), track: 0),
            (part: 1, at: (1.0, -2.0), rotation: 0.0, scale: (1.0, 1.0), track: 1)]])})"#;
    const PERSON: &str = r#"(schema_version: 10, target: "clerk", pages: ["clerk_parts.png"], frame_size: (10, 9), feet_pixel: (5.0, 9.0),
        parts: [(name: "coat", page: 0, rect: (0, 0, 3, 3), pivot: (0.0, 0.0)), (name: "face", page: 0, rect: (3, 0, 1, 1), pivot: (0.0, 0.0))],
        tracks: ["face", "torso", "coat", "leg"],
        worn: (base: "wardrobe", shift: (0.5, 0.0), tracks: [
            (track: 1, motion: "torso", tint: (1.0, 0.5, 0.0)), (track: 2, motion: "torso", swap: [(0, 2)]), (track: 3, motion: "leg")],
            orders: [[3, 1, 0, 2]], paint: {"idle": [0]}),
        clips: {"idle": (frame_duration_s: 0.2, frames: [[(part: 3, at: (0.0, -7.0), rotation: 0.0, scale: (1.0, 1.0), track: 0)]])})"#;

    #[test]
    fn a_character_draws_the_shared_pictures_and_movements_in_its_own_order_and_colours() {
        let whole = read_ron(PERSON).unwrap().dressed(&read_ron(WARDROBE).unwrap()).unwrap();
        assert_eq!((whole.target.as_str(), whole.frame_size, whole.worn.is_none()), ("clerk", (10, 9), true));
        assert_eq!(whole.pages, ["wardrobe_parts.png", "clerk_parts.png"]);
        let clip = &whole.clips["idle"];
        assert_eq!(clip.frame_duration_s, 0.2);
        let drawn: Vec<_> = clip.frames[0].iter().map(|draw| {
            let part = &whole.parts[usize::from(draw.part)];
            (whole.tracks[usize::from(draw.track.unwrap())].as_str(), part.name.as_str(), part.page, draw.at, draw.tint)
        }).collect();
        assert_eq!(drawn, [
            ("leg", "leg", 0, (1.5, -2.0), None),
            ("torso", "shirt", 0, (0.5, -4.0), Some((1.0, 0.5, 0.0))),
            ("face", "face", 1, (0.0, -7.0), None),
            ("coat", "coat", 1, (0.5, -4.0), None),
        ]);
        assert_eq!(clip.frames[0][3].rotation, 0.5, "a swapped picture keeps the shared movement");
    }

    #[test]
    fn a_quality_tier_joins_parts_and_pages_only() {
        let tier = |text: &str| {
            let mut table = read_ron(text).unwrap();
            table.clips.clear();
            table.tracks.clear();
            if let Some(worn) = &mut table.worn { worn.tracks.clear(); worn.orders.clear(); worn.paint.clear(); }
            table
        };
        let whole = tier(PERSON).dressed(&tier(WARDROBE)).unwrap();
        assert_eq!(whole.parts.iter().map(|part| (part.name.as_str(), part.page)).collect::<Vec<_>>(), [("shirt", 0), ("leg", 0), ("coat", 1), ("face", 1)]);
    }

    #[test]
    fn a_character_that_does_not_fit_its_wardrobe_is_refused() {
        for (from, to) in [("motion: \"leg\"", "motion: \"tail\""), ("\"idle\"", "\"walk\""), ("base: \"wardrobe\"", "base: \"attic\""),
            ("swap: [(0, 2)]", "swap: [(0, 9)]"), ("[[3, 1, 0, 2]]", "[[3, 1, 2]]"), ("[[3, 1, 0, 2]]", "[[3, 3, 1, 0, 2]]")] {
            let person = read_ron(&PERSON.replace(from, to)).unwrap();
            assert!(person.dressed(&read_ron(WARDROBE).unwrap()).is_err(), "{to}");
        }
        for (from, to) in [("[[3, 1, 0, 2]]", "[[9]]"), ("\"idle\": [0]", "\"idle\": [1]"), ("schema_version: 10", "schema_version: 9")] {
            assert!(compile_metadata("clerk_parts.ron", PERSON.replace(from, to).as_bytes()).is_err(), "{to}");
        }
        assert!(compile_metadata("clerk_parts.ron", PERSON.as_bytes()).is_ok());
    }
}
