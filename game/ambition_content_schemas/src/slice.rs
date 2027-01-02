//! Selection of places for a distribution of the game.
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Slice {
    pub schema: String,
    pub title: String,
    pub entry_room: String,
    /// Use a complete game profile instead of a demo kit.
    pub start_profile: Option<String>,
    /// Omit a map group and all the worlds below it.
    #[serde(default)]
    pub without_groups: Vec<String>,
    #[serde(default)]
    pub worlds: Vec<String>,
    #[serde(default)]
    pub rooms: Vec<String>,
    #[serde(default)]
    pub generated: Vec<String>,
    #[serde(default)]
    pub includes: Vec<String>,
    pub starting_items: Option<Vec<(String, u32)>>,
    pub closed_says: String,
    #[serde(default)]
    pub also: Also,
    pub end_card: Option<EndCard>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Also {
    pub characters: Vec<String>,
    pub sheets: Vec<String>,
    pub music: Vec<String>,
    pub quests: Vec<String>,
    pub expeditions: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EndCard {
    pub exit: Option<String>,
    pub quest: Option<String>,
    pub text: String,
}

pub fn named(dir: &Path, name: &str) -> Result<std::path::PathBuf, String> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(format!("invalid slice name {name:?}"));
    }
    Ok(dir.join(format!("{name}.ron")))
}

impl Slice {
    /// The outer file sets the start and the end. Each include adds places and assets.
    pub fn read(path: &Path, mut watch: impl FnMut(&Path)) -> Result<Self, String> {
        fn visit(
            path: &Path,
            watch: &mut dyn FnMut(&Path),
            stack: &mut Vec<std::path::PathBuf>,
        ) -> Result<Slice, String> {
            if stack.iter().any(|p| p == path) {
                return Err(format!("slice include cycle at {}", path.display()));
            }
            stack.push(path.to_owned());
            watch(path);
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut s: Slice =
                ron::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            if s.schema != "ambition.slice.v1"
                || s.rooms
                    .iter()
                    .chain(&s.generated)
                    .any(|p| p.is_empty() || p.strip_suffix('*').unwrap_or(p).contains('*'))
            {
                return Err(format!(
                    "{}: expected ambition.slice.v1 and exact names or trailing *",
                    path.display()
                ));
            }
            if let Some(card) = &s.end_card {
                if card.exit.is_some() == card.quest.is_some() {
                    return Err(format!(
                        "{}: select one exit or quest for the end card",
                        path.display()
                    ));
                }
            }
            for name in std::mem::take(&mut s.includes) {
                let child = visit(&named(path.parent().unwrap(), &name)?, watch, stack)?;
                s.rooms.extend(child.rooms);
                s.worlds.extend(child.worlds);
                s.generated.extend(child.generated);
                s.also.characters.extend(child.also.characters);
                s.also.sheets.extend(child.also.sheets);
                s.also.music.extend(child.also.music);
                s.also.quests.extend(child.also.quests);
                s.also.expeditions.extend(child.also.expeditions);
            }
            stack.pop();
            Ok(s)
        }
        visit(path, &mut watch, &mut Vec::new())
    }

    pub fn matches(patterns: &[String], room: &str) -> bool {
        patterns.iter().any(|p| {
            p.strip_suffix('*')
                .map_or(room == p, |prefix| room.starts_with(prefix))
        })
    }
}

/// The small part of the selection that the game reads.
#[derive(Serialize, Deserialize)]
pub struct Distribution {
    pub spec: Slice,
    pub entry_track: Option<String>,
    pub items: Option<std::collections::BTreeSet<String>>,
    pub primary: String,
    pub rooms: std::collections::BTreeSet<String>,
    pub zones: std::collections::BTreeSet<String>,
    pub closed: std::collections::BTreeSet<String>,
}
