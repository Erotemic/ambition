//! Make the full table of a look that is its base in other colours.

use crate::parts::{PaintedPart, Published, Recolour};

impl Published {
    /// The target of the table that this one needs for its full table.
    pub fn base(&self) -> Option<&str> {
        self.worn.as_ref().map(|worn| worn.base.as_str())
            .or(self.over.as_ref().map(|over| over.base.as_str()))
            .or(self.recolour.as_ref().map(|recolour| recolour.base.as_str()))
    }

    /// True if this table moves as its base does, with the landmarks of the base.
    pub fn moves_as_its_base(&self) -> bool {
        self.worn.is_none() && (self.over.is_some() || self.recolour.is_some())
    }

    /// The full table of a character whose [`Self::base`] is `base`.
    pub fn joined(self, base: Self) -> Result<Self, String> {
        if self.worn.is_some() {
            self.dressed(&base)
        } else if self.over.is_some() {
            self.over(base)
        } else {
            self.recoloured(base)
        }
    }

    /// Check the colours of a recolour on its own.
    pub fn validate_recolour(&self) -> Result<(), String> {
        let Some(recolour) = &self.recolour else { return Ok(()) };
        if self.schema_version < 13 {
            return Err("a recolour requires part schema 13".into());
        }
        if self.over.is_some() || self.worn.is_some() || recolour.base == self.target || !self.clips.is_empty() {
            return Err("a recolour needs one other table as its base, and has no draws".into());
        }
        if recolour.of.len() != self.parts.len() || self.parts.iter().any(|mask| usize::from(mask.page) >= self.pages.len()) {
            return Err("a recolour needs a page and a base part for each mask".into());
        }
        if recolour.of.iter().any(|(_, (a, b, c))| [a, b, c].into_iter().any(|slot| usize::from(*slot) >= recolour.change.len())) {
            return Err("a mask names an unknown colour".into());
        }
        if !recolour.change.iter().flat_map(|(r, g, b)| [r, g, b]).all(|value| (-1.0..=1.0).contains(value)) {
            return Err("a recolour has an invalid colour".into());
        }
        Ok(())
    }

    /// `base` in the colours of this look. The pages of the base come first,
    /// so all the looks use the same pictures.
    pub fn recoloured(self, mut base: Self) -> Result<Self, String> {
        self.validate_recolour()?;
        let Some(Recolour { base: expected, change, of }) = self.recolour else {
            return Err(format!("`{}` is not a recolour", self.target));
        };
        if base.target != expected || base.base().is_some() {
            return Err(format!("the base must be the full table of `{expected}`"));
        }
        if (self.texel_scale - base.texel_scale).abs() > 1e-6 {
            return Err(format!("the scale differs from `{expected}`"));
        }
        let first = u16::try_from(base.pages.len()).ok()
            .filter(|first| usize::from(*first) + self.pages.len() <= usize::from(u16::MAX))
            .ok_or("a recolour has too many pages")?;
        base.pages.extend(self.pages);
        for (mask, (part, (a, b, c))) in self.parts.into_iter().zip(of) {
            if base.parts.get(usize::from(part)).is_none_or(|part| part.mask.is_some()) {
                return Err(format!("`{expected}` has no part {part} to recolour"));
            }
            let painted = base.recoloured.entry(part).or_insert(PaintedPart { masks: [None; 2], change: [(0.0, 0.0, 0.0); 6] });
            let at = painted.masks.iter().position(Option::is_none).ok_or("a part has more than two masks")?;
            painted.masks[at] = Some((mask.page + first, mask.rect));
            for (slot, colour) in [a, b, c].into_iter().enumerate() {
                painted.change[at * 3 + slot] = change[usize::from(colour)];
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
        tracks: ["body"],
        clips: {"idle": (frame_duration_s: 0.1, frames: [[(part: 0, at: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0), track: 0)]])})"#;
    const LOOK: &str = r#"(schema_version: 13, target: "bird_red", pages: ["bird_masks.png"], frame_size: (8, 8), feet_pixel: (4.0, 8.0),
        parts: [(name: "crest", page: 0, rect: (0, 0, 2, 2), pivot: (0.0, 0.0)), (name: "crest", page: 0, rect: (4, 0, 2, 2), pivot: (0.0, 0.0))],
        recolour: (base: "bird", change: [(0.0, 0.0, 0.0), (0.5, -0.5, 0.0), (0.0, 0.0, -1.0)], of: [(1, (1, 2, 0)), (1, (2, 0, 0))]), clips: {})"#;

    #[test]
    fn a_recolour_is_its_base_with_masks_on_the_parts_that_change() {
        let whole = read_ron(LOOK).unwrap().joined(read_ron(BASE).unwrap()).unwrap();
        assert_eq!((whole.target.as_str(), whole.base(), whole.clips.len()), ("bird_red", None, 1));
        assert_eq!(whole.pages, ["bird_parts.png", "bird_masks.png"]);
        assert_eq!(whole.recoloured.keys().collect::<Vec<_>>(), [&1]);
        let crest = &whole.recoloured[&1];
        assert_eq!(crest.masks, [Some((1, (0, 0, 2, 2))), Some((1, (4, 0, 2, 2)))]);
        assert_eq!(crest.change, [(0.5, -0.5, 0.0), (0.0, 0.0, -1.0), (0.0, 0.0, 0.0), (0.0, 0.0, -1.0), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)]);
    }

    #[test]
    fn a_recolour_that_does_not_fit_its_base_is_refused() {
        for (from, to) in [("base: \"bird\"", "base: \"fish\""), ("(1, (1, 2, 0))", "(7, (1, 2, 0))")] {
            assert!(read_ron(&LOOK.replace(from, to)).unwrap().joined(read_ron(BASE).unwrap()).is_err(), "{to}");
        }
        for (from, to) in [("(1, (1, 2, 0))", "(1, (1, 9, 0))"), ("-1.0)]", "-2.0)]"), ("schema_version: 13", "schema_version: 12")] {
            assert!(compile_metadata("bird_red_parts.ron", LOOK.replace(from, to).as_bytes()).is_err(), "{to}");
        }
        assert!(compile_metadata("bird_red_parts.ron", LOOK.as_bytes()).is_ok());
    }
}
