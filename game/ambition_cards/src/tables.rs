//! Who sits at Ambition's tables, how they play, and what they say.
//!
//! The player sits at the table as a character of its own: Scout by default
//! (`AMBITION_CARDS_AVATAR` picks another of [`CHARACTERS`]), and the others
//! sit across from it. Who the player is, where it sits and who controls a
//! seat are separate: the avatar is a presenter, the near corner is the
//! layout's, and the human kind is the seat's.
//!
//! Names and lines come from each character's catalog row: its display name,
//! and its table talk under `barks.occasions` (`poker.won`, `poker.all_in`,
//! ...). Personalities and lines are provisional: table talk for a game of
//! cards, not story. Scout makes sounds rather than speeches.

use ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog;
use bevy::prelude::*;
use bevy_cards::core::{Personality, Seat, Stakes};
use bevy_cards::layout::HeroCorner;
use bevy_cards::{TableReaction, CardSession, CardSessionSpec, PresenterSpec, ReactionKind, SeatKind, SeatSpec, SeatSpeech};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// A character who can sit at a table.
pub struct TableCharacter {
    /// The catalog character id.
    pub id: &'static str,
    pub color: Color,
}

pub const CHARACTERS: [TableCharacter; 4] = [
    TableCharacter { id: "npc_galwah", color: Color::srgb(0.22, 0.42, 0.32) },
    TableCharacter { id: "npc_fia", color: Color::srgb(0.7, 0.2, 0.16) },
    TableCharacter { id: "player_robot_v3", color: Color::srgb(0.56, 0.3, 0.75) },
    TableCharacter { id: "card_shark", color: Color::srgb(0.3, 0.32, 0.5) },
];

/// Characters with seated art who do not play poker.
const GUESTS: [(&str, Color); 3] = [
    ("npc_fantasy_knight", Color::srgb(0.5, 0.55, 0.62)),
    ("npc_hobford_cricket", Color::srgb(0.24, 0.24, 0.55)),
    ("npc_hobford_duckworth", Color::srgb(0.25, 0.38, 0.62)),
];

impl TableCharacter {
    /// How the character plays.
    pub fn personality(&self) -> Personality {
        ambition_tables::poker::personality(self.id).expect("each of these characters plays cards")
    }

    /// The name the catalog gives the character.
    pub fn name<'a>(&self, catalog: &'a CharacterCatalog) -> &'a str {
        catalog.display_name(self.id).unwrap_or(self.id)
    }

    /// A seat drawn as this character, under its catalog name.
    pub fn seat(&self, catalog: &CharacterCatalog, kind: SeatKind, stack: u32) -> SeatSpec {
        SeatSpec { name: self.name(catalog).to_owned(), stack, kind, presenter: PresenterSpec::Host(self.id.to_owned()), color: self.color }
    }
}

/// The seed of a new demonstration session: `AMBITION_CARDS_SEED` if set
/// (a replay), else the clock.
pub fn session_seed() -> u64 {
    std::env::var("AMBITION_CARDS_SEED").ok().and_then(|s| s.trim().parse().ok()).unwrap_or_else(|| {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64)
    })
}

/// The player's character when nothing else says: Scout.
pub const DEFAULT_AVATAR: &str = ambition_tables::poker::DEFAULT_CHARACTER;

/// The player's seat at the route's table and the showcase's. The player's
/// viewer is the one drawn from it.
pub const PLAYER_SEAT: Seat = 0;

/// A character of [`CHARACTERS`], by id.
pub fn character(id: &str) -> Option<&'static TableCharacter> {
    CHARACTERS.iter().find(|c| c.id == id)
}

/// A seat drawn as the character `id`: its seated art when it has some, else
/// its initial on a disc.
pub fn seat_of_a_character(id: &str, catalog: &CharacterCatalog, kind: SeatKind, stack: u32) -> SeatSpec {
    if let Some(known) = character(id) {
        return known.seat(catalog, kind, stack);
    }
    let (presenter, color) = match GUESTS.iter().find(|(guest, _)| *guest == id) {
        Some((_, color)) => (PresenterSpec::Host(id.to_owned()), *color),
        None => (PresenterSpec::Medallion, Color::srgb(0.45, 0.4, 0.3)),
    };
    SeatSpec { name: catalog.display_name(id).unwrap_or(id).to_owned(), stack, kind, presenter, color }
}

/// Every character but the player's.
pub fn opponents(avatar: &str) -> impl Iterator<Item = &'static TableCharacter> + '_ {
    CHARACTERS.iter().filter(move |c| c.id != avatar)
}

/// The player's character for a demonstration table: `AMBITION_CARDS_AVATAR`
/// (a character's id or name, any case) if it names one, else Scout.
pub fn avatar(catalog: &CharacterCatalog) -> &'static TableCharacter {
    let wanted = std::env::var("AMBITION_CARDS_AVATAR").unwrap_or_default();
    let wanted = wanted.trim();
    if wanted.is_empty() {
        return character(DEFAULT_AVATAR).expect("Scout plays cards");
    }
    CHARACTERS.iter().find(|c| c.id.eq_ignore_ascii_case(wanted) || c.name(catalog).eq_ignore_ascii_case(wanted)).unwrap_or_else(|| {
        let known: Vec<&str> = CHARACTERS.iter().map(|c| c.id).collect();
        warn!("poker: AMBITION_CARDS_AVATAR={wanted} is none of {known:?}; the player is Scout");
        character(DEFAULT_AVATAR).expect("Scout plays cards")
    })
}

/// The player as `avatar` and the other characters, 1,000 chips each at 10/20.
pub fn demo_table(seed: u64, avatar: &TableCharacter, catalog: &CharacterCatalog) -> CardSessionSpec {
    let mut seats = vec![avatar.seat(catalog, SeatKind::Human, 1000)];
    for c in opponents(avatar.id) {
        seats.push(c.seat(catalog, SeatKind::Computer(c.personality()), 1000));
    }
    // `AMBITION_CARDS_OPPONENTS=n` (1 to 5) sets how many sit across, for
    // looking at the table with each count; strangers without art fill seats
    // past the characters.
    if let Some(n) = std::env::var("AMBITION_CARDS_OPPONENTS").ok().and_then(|n| n.trim().parse::<usize>().ok()) {
        let n = n.clamp(1, 5);
        seats.truncate(n + 1);
        for (name, personality) in [("Drifter", Personality::loose()), ("Prospector", Personality::conservative())] {
            if seats.len() <= n {
                seats.push(SeatSpec::computer(name, 1000, personality).tinted(Color::srgb(0.45, 0.4, 0.3)));
            }
        }
    }
    // `AMBITION_CARDS_PLAYERS=n` (1 to 4) seats n people: the first n seats
    // are human, each with its own view of the table, side by side. The
    // player's devices play the first; a click plays any.
    if let Some(n) = std::env::var("AMBITION_CARDS_PLAYERS").ok().and_then(|n| n.trim().parse::<usize>().ok()) {
        for seat in seats.iter_mut().take(n.clamp(1, 4)) {
            seat.kind = SeatKind::Human;
        }
    }
    let count = seats.len();
    let mut spec = CardSessionSpec::new(seats, Stakes { small_blind: 10, big_blind: 20 }, seed);
    spec.first_button = Some((seed % count as u64) as Seat);
    // `AMBITION_CARDS_CORNER=right` seats the player at the near right.
    if std::env::var("AMBITION_CARDS_CORNER").is_ok_and(|c| c.trim().eq_ignore_ascii_case("right")) {
        for view in &mut spec.viewers {
            view.corner = HeroCorner::NearRight;
        }
    }
    spec.rules = crate::rules::poker(&spec);
    spec
}

/// The occasions a reaction speaks for, most particular first: a big win
/// speaks a character's big-win lines, or else its lines for any win.
fn occasions(kind: &ReactionKind) -> Vec<&'static str> {
    use ReactionKind as R;
    match *kind {
        R::Bet { all_in, big, .. } => [(all_in, "poker.all_in"), (big, "poker.big_bet")].into_iter().filter(|(on, _)| *on).map(|(_, name)| name).collect(),
        R::Won { big, .. } => if big { vec!["poker.big_win", "poker.won"] } else { vec!["poker.won"] },
        R::Folded => vec!["poker.folded"],
        R::Lost => vec!["poker.lost"],
        R::FacedBet { big: true, .. } => vec!["poker.faced_big_bet"],
        R::Considering { .. } => vec!["poker.considering"],
        R::Revealed { strong: true } => vec!["poker.strong_reveal"],
        R::Eliminated => vec!["poker.eliminated"],
        _ => Vec::new(),
    }
}

/// How likely a reaction is to bring out a line.
fn chance(kind: &ReactionKind) -> f32 {
    match kind {
        ReactionKind::Bet { all_in: true, .. } | ReactionKind::Eliminated => 0.9,
        ReactionKind::Won { big: true, .. } | ReactionKind::Revealed { strong: true } => 0.75,
        ReactionKind::Bet { big: true, .. } => 0.35,
        ReactionKind::Won { .. } => 0.3,
        ReactionKind::FacedBet { big: true, .. } => 0.15,
        ReactionKind::Folded | ReactionKind::Lost => 0.12,
        ReactionKind::Considering { deliberation } if *deliberation > 0.8 => 0.12,
        _ => 0.0,
    }
}

/// Now and then a character across the table remarks that a player on a shared
/// screen looks at its cards.
pub(crate) fn remark_on_a_peek(
    mut peeks: MessageReader<bevy_cards::TablePeek>,
    session: Option<Res<CardSession>>,
    catalog: Res<CharacterCatalog>,
    mut speech: MessageWriter<SeatSpeech>,
    time: Res<Time<Real>>,
    mut quiet_until: Local<f32>,
    mut rng: Local<Option<ChaCha8Rng>>,
) {
    let Some(session) = session else {
        peeks.clear();
        return;
    };
    let rng = rng.get_or_insert_with(|| ChaCha8Rng::seed_from_u64(session.spec.seed ^ 0x9ee_c));
    for peek in peeks.read().filter(|peek| peek.started) {
        if session.spec.viewers.len() < 2 || time.elapsed_secs() < *quiet_until || rng.gen::<f32>() >= 0.2 {
            continue;
        }
        let first = rng.gen_range(0..session.spec.seats.len());
        let rotation = rng.gen::<u32>();
        let line = (0..session.spec.seats.len()).map(|i| (first + i) % session.spec.seats.len()).find_map(|seat| {
            let spec = &session.spec.seats[seat];
            let PresenterSpec::Host(id) = &spec.presenter else { return None };
            let across = seat != peek.seat && matches!(spec.kind, SeatKind::Computer(_));
            across.then(|| catalog.occasion_line(id, "poker.seat_peeked", rotation)).flatten().map(|text| (seat, text.to_owned()))
        });
        if let Some((seat, text)) = line {
            speech.write(SeatSpeech { seat, text, seconds: 2.4 });
            *quiet_until = time.elapsed_secs() + 45.0;
        }
    }
}

/// Turn some reactions into speech, never two at once.
pub(crate) fn speak_reactions(
    mut reactions: MessageReader<TableReaction>,
    session: Option<Res<CardSession>>,
    catalog: Res<CharacterCatalog>,
    mut speech: MessageWriter<SeatSpeech>,
    clock: Res<bevy_cards::motion::PresentationClock>,
    mut quiet_until: Local<f32>,
    mut rng: Local<Option<ChaCha8Rng>>,
) {
    let Some(session) = session else {
        reactions.clear();
        return;
    };
    let rng = rng.get_or_insert_with(|| ChaCha8Rng::seed_from_u64(session.spec.seed ^ 0x5a1_00));
    let now = clock.elapsed;
    for reaction in reactions.read() {
        if now < *quiet_until {
            continue;
        }
        let PresenterSpec::Host(id) = &session.spec.seats[reaction.seat].presenter else { continue };
        let rotation = rng.gen::<u32>();
        let Some(text) = occasions(&reaction.kind).into_iter().find_map(|occasion| catalog.occasion_line(id, occasion, rotation)) else {
            continue;
        };
        if rng.gen::<f32>() >= chance(&reaction.kind) {
            continue;
        }
        speech.write(SeatSpeech { seat: reaction.seat, text: text.to_owned(), seconds: 2.4 });
        *quiet_until = now + 3.0;
    }
}
