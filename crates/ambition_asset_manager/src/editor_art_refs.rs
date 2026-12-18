//! Editor-only image references in an LDtk world, cleared before the game loads it.
//!
//! The LDtk editor shows each room's look and each entity's art from pictures
//! under `editor_art/` (`scripts/regen/editor_pictures.sh`): a level's
//! `bgRelPath` and the `EntityPictures` tileset's `relPath`. The game draws
//! rooms itself, but `bevy_ecs_ldtk`'s loader treats every background and
//! tileset path as a dependency and decodes it: hundreds of megapixels of
//! pictures nobody shows, and a missing file in a build that does not ship
//! them. Every reader that hands an `.ldtk` to the game passes it through
//! [`without_editor_art`].
//!
//! Standalone: `game/ambition_content/build.rs` includes this file by path, to
//! clear the embedded copies the same way.

/// The world text with each `"bgRelPath"` / `"relPath"` string that names an
/// `editor_art/` picture replaced by `null`. Everything else is byte-for-byte
/// unchanged; text with no such reference is returned as is.
pub fn without_editor_art(text: &str) -> std::borrow::Cow<'_, str> {
    const KEYS: [&str; 2] = ["\"bgRelPath\"", "\"relPath\""];
    const MARK: &str = "editor_art/";
    if !text.contains(MARK) {
        return std::borrow::Cow::Borrowed(text);
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut at = 0;
    while let Some(found) = KEYS.iter().filter_map(|key| text[at..].find(key).map(|i| (at + i, key.len()))).min() {
        let (key_start, key_len) = found;
        at = key_start + key_len;
        // `:` then whitespace, then the value.
        let mut i = at;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b':' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'"' {
            continue;
        }
        // The string value: a path, so no escaped quote is expected; stop at
        // the first unescaped quote.
        let value_start = i;
        let mut j = i + 1;
        while j < bytes.len() && !(bytes[j] == b'"' && bytes[j - 1] != b'\\') {
            j += 1;
        }
        if j >= bytes.len() {
            break;
        }
        let value_end = j + 1;
        if text[value_start..value_end].contains(MARK) {
            out.push_str(&text[copied..value_start]);
            out.push_str("null");
            copied = value_end;
        }
        at = value_end;
    }
    out.push_str(&text[copied..]);
    std::borrow::Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::without_editor_art;

    #[test]
    fn editor_pictures_are_cleared_and_everything_else_is_kept() {
        let world = r#"{"levels":[{"bgRelPath": "../editor_art/rooms/w/r.png","bgPos":"Cover"},{"bgRelPath":null}],
            "tilesets":[{"relPath":"../editor_art/entity_pictures.png"},{"relPath": "../sprites/full/a.png"}]}"#;
        let cleared = without_editor_art(world);
        assert!(!cleared.contains("editor_art"));
        assert!(cleared.contains(r#""bgRelPath": null,"bgPos":"Cover""#));
        assert!(cleared.contains(r#""relPath":null}"#));
        assert!(cleared.contains(r#""relPath": "../sprites/full/a.png""#));
        assert!(serde_json::from_str::<serde_json::Value>(&cleared).is_ok());
    }

    #[test]
    fn a_world_without_editor_pictures_is_not_copied() {
        assert!(matches!(without_editor_art(r#"{"bgRelPath": "../sky.png"}"#), std::borrow::Cow::Borrowed(_)));
    }
}
