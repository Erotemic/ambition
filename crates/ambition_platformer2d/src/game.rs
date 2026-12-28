//! What a game says about itself: its name, and where a play of it begins.

/// A game, for [`crate::app::ModuleDraft::game`]. Only [`Self::id`] is required.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameDescription {
    /// Lower-case letters, digits and `_`. Its routes are `<id>/title` and
    /// `<id>/play`.
    pub id: String,
    /// The window title and the launcher row. Empty: the id, in words.
    pub title: String,
    /// The second line of the launcher row.
    pub summary: String,
    pub start: GameStart,
    /// The folder of the game's own files, which a path names as `game://`.
    pub assets: Option<String>,
    /// Where a window opens.
    pub opens_on: OpensOn,
}

/// What a person sees first in a window. A headless or a stepped app always
/// opens in the room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpensOn {
    #[default]
    Title,
    Room,
}

/// Where a play of the game begins.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameStart {
    /// None: the only room.
    pub room: Option<String>,
    /// None: the only character, or the only one with the tag `player`.
    pub character: Option<String>,
    /// The bag of a new session: item ids of the catalog, and how many.
    pub items: Vec<(String, u32)>,
}

impl GameDescription {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into(), ..Self::default() }
    }

    pub fn summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = summary.into();
        self
    }

    pub fn start(mut self, room: impl Into<String>, character: impl Into<String>) -> Self {
        self.start.room = Some(room.into());
        self.start.character = Some(character.into());
        self
    }

    /// One kind of item that a new session begins with.
    pub fn start_with(mut self, item: impl Into<String>, count: u32) -> Self {
        self.start.items.push((item.into(), count));
        self
    }

    /// Open a window in the first room, with no title screen before it.
    pub fn opens_in_the_room(mut self) -> Self {
        self.opens_on = OpensOn::Room;
        self
    }

    pub fn assets(mut self, folder: impl Into<String>) -> Self {
        self.assets = Some(folder.into());
        self
    }

    pub fn title_route(&self) -> String {
        format!("{}/title", self.id)
    }

    pub fn play_route(&self) -> String {
        format!("{}/play", self.id)
    }

    /// The title that a player reads.
    pub fn display_title(&self) -> String {
        if !self.title.trim().is_empty() {
            return self.title.clone();
        }
        let words = self.id.split('_').filter(|word| !word.is_empty()).map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
        });
        words.collect::<Vec<String>>().join(" ")
    }

    pub(crate) fn id_problem(&self) -> Option<String> {
        let fits = !self.id.is_empty()
            && self.id.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_');
        (!fits).then(|| format!("the game id `{}` must have only a-z, 0-9 and `_`", self.id))
    }
}

/// The character that a game starts as, from the rows of its cast as
/// `(id, tags)`. The error lists the choices.
pub(crate) fn starting_character<'a>(
    game: &str,
    stated: Option<&str>,
    cast: impl Iterator<Item = (&'a str, &'a [String])>,
) -> Result<String, String> {
    let cast: Vec<_> = cast.collect();
    let names = |rows: &[(&str, &[String])]| {
        if rows.is_empty() {
            return "none: the declared roster is empty".to_string();
        }
        rows.iter().map(|(id, _)| *id).collect::<Vec<_>>().join(", ")
    };
    if let Some(stated) = stated {
        return if cast.iter().any(|(id, _)| *id == stated) {
            Ok(stated.to_string())
        } else {
            Err(format!(
                "`{game}` starts as character `{stated}`, which no declared roster contains. Characters available: {}",
                names(&cast)
            ))
        };
    }
    let players: Vec<_> = cast.iter().copied().filter(|(_, tags)| tags.iter().any(|tag| tag == "player")).collect();
    match (cast.as_slice(), players.as_slice()) {
        ([(only, _)], _) | (_, [(only, _)]) => Ok((*only).to_string()),
        _ => Err(format!(
            "`{game}` does not say who starts: name `start.character`, or give one character the tag `player`. \
             Characters available: {}",
            names(&cast)
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_reads_its_title_from_its_id_and_finds_the_only_player() {
        assert_eq!(GameDescription::new("coin_cave", "").display_title(), "Coin Cave");
        assert!(GameDescription::new("Coin Cave", "").id_problem().is_some());

        let (player, none) = (vec!["player".to_string()], Vec::new());
        let two = || [("bat", none.as_slice()), ("hero", player.as_slice())].into_iter();
        assert_eq!(starting_character("g", None, two()).as_deref(), Ok("hero"));
        assert_eq!(starting_character("g", Some("bat"), two()).as_deref(), Ok("bat"));
        assert_eq!(starting_character("g", None, two().take(1)).as_deref(), Ok("bat"));
        let unknown = starting_character("g", Some("cat"), two()).unwrap_err();
        assert!(unknown.contains("cat") && unknown.contains("bat, hero"), "{unknown}");
        let unclear = [("bat", none.as_slice()), ("cat", none.as_slice())].into_iter();
        assert!(starting_character("g", None, unclear).unwrap_err().contains("start.character"));
    }
}
