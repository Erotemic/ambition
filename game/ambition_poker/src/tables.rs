//! Who sits at Ambition's tables, how they play, and what they say.
//!
//! The demonstration table seats the player with Scout, Fia, Galwah and the
//! card shark. Their personalities and lines are provisional: table talk for
//! a game of cards, not story. Scout makes sounds rather than speeches.

use bevy::prelude::*;
use bevy_poker::core::{Personality, Seat, Stakes};
use bevy_poker::{PokerReaction, PokerSession, PokerSessionSpec, PresenterSpec, ReactionKind, SeatSpec, SeatSpeech};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// A character who can sit at a table.
pub struct TableCharacter {
    /// The catalog character id.
    pub id: &'static str,
    pub name: &'static str,
    pub personality: fn() -> Personality,
    pub color: Color,
}

pub const CHARACTERS: [TableCharacter; 4] = [
    TableCharacter { id: "npc_galwah", name: "Galwah", personality: Personality::analytical, color: Color::srgb(0.22, 0.42, 0.32) },
    TableCharacter { id: "npc_fia", name: "Fia", personality: Personality::conservative, color: Color::srgb(0.7, 0.2, 0.16) },
    TableCharacter { id: "player_robot_v3", name: "Scout", personality: Personality::loose, color: Color::srgb(0.56, 0.3, 0.75) },
    TableCharacter { id: "card_shark", name: "Card Shark", personality: Personality::aggressive, color: Color::srgb(0.3, 0.32, 0.5) },
];

/// The seed of a new demonstration session: `AMBITION_POKER_SEED` if set
/// (a replay), else the clock.
pub fn session_seed() -> u64 {
    std::env::var("AMBITION_POKER_SEED").ok().and_then(|s| s.trim().parse().ok()).unwrap_or_else(|| {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64)
    })
}

/// The player and the four characters, 1,000 chips each at 10/20.
pub fn demo_table(seed: u64) -> PokerSessionSpec {
    let mut seats = vec![SeatSpec::human("You", 1000)];
    for c in &CHARACTERS {
        seats.push(
            SeatSpec::computer(c.name, 1000, (c.personality)())
                .presented_by(PresenterSpec::Host(c.id.to_owned()))
                .tinted(c.color),
        );
    }
    let mut spec = PokerSessionSpec::new(seats, Stakes { small_blind: 10, big_blind: 20 }, seed);
    spec.first_button = Some((seed % 5) as Seat);
    spec
}

/// Lines a character may say when it reacts, by reaction.
fn lines(id: &str, kind: &ReactionKind) -> &'static [&'static str] {
    use ReactionKind as R;
    match (id, kind) {
        ("player_robot_v3", R::Bet { all_in: true, .. }) => &["*whirrs loudly*", "*beep beep BEEP*"],
        ("player_robot_v3", R::Bet { big: true, .. }) => &["*eager whirring*", "*beeps, very sure of itself*"],
        ("player_robot_v3", R::Won { .. }) => &["*triumphant chiming*", "*does a little spin*"],
        ("player_robot_v3", R::Folded) => &["*sad descending beep*"],
        ("player_robot_v3", R::Lost) => &["*bwomp*"],
        ("player_robot_v3", R::FacedBet { big: true, .. }) => &["*nervous clicking*"],
        ("player_robot_v3", R::Revealed { strong: true }) => &["*proud beep*"],
        ("player_robot_v3", R::Eliminated) => &["*powers down dramatically*"],

        ("npc_fia", R::Bet { all_in: true, .. }) => &["Everything. I measured twice.", "All of it. Don't make me regret this."],
        ("npc_fia", R::Bet { big: true, .. }) => &["Let me tighten this up.", "That's a solid build. Raise."],
        ("npc_fia", R::Won { big: true, .. }) => &["Now that's how you put a pot together.", "Good. I needed new tools."],
        ("npc_fia", R::Won { .. }) => &["I'll take that.", "Small jobs add up."],
        ("npc_fia", R::Folded) => &["Loose bolt. I'm out.", "Not worth the parts."],
        ("npc_fia", R::FacedBet { big: true, .. }) => &["Hm. That's a lot of pressure on one joint.", "You sure about that?"],
        ("npc_fia", R::Revealed { strong: true }) => &["Built it myself."],
        ("npc_fia", R::Eliminated) => &["Well. Back to the workshop."],
        ("npc_fia", R::Lost) => &["Should have checked my work."],

        ("npc_galwah", R::Bet { all_in: true, .. }) => &["No time for half measures. All in!", "Galwah stakes everything. As always."],
        ("npc_galwah", R::Bet { big: true, .. }) => &["The odds favor Galwah.", "I have proved this hand. Raise."],
        ("npc_galwah", R::Won { big: true, .. }) => &["As the equations foretold.", "Elegant. Galwah approves."],
        ("npc_galwah", R::Won { .. }) => &["A small proof, but a proof.", "Q.E.D."],
        ("npc_galwah", R::Folded) => &["Some hands no formula can save.", "Galwah declines this problem."],
        ("npc_galwah", R::FacedBet { big: true, .. }) => &["Interesting. Galwah recalculates.", "Bold. Perhaps foolish."],
        ("npc_galwah", R::Considering { .. }) => &["Let Galwah think.", "Five unknowns..."],
        ("npc_galwah", R::Revealed { strong: true }) => &["Behold the structure of it."],
        ("npc_galwah", R::Eliminated) => &["Galwah has run out of time. Again."],
        ("npc_galwah", R::Lost) => &["An error in the third line."],

        ("card_shark", R::Bet { all_in: true, .. }) => &["Let's see what you're made of.", "All of it. Pay up or go home."],
        ("card_shark", R::Bet { big: true, .. }) => &["You're bluffing. I can smell it.", "Raise. Keep up."],
        ("card_shark", R::Won { big: true, .. }) => &["Read 'em and weep.", "Cards always come home to me."],
        ("card_shark", R::Won { .. }) => &["Thank you kindly.", "Easy money."],
        ("card_shark", R::Folded) => &["Not this time.", "I'll get you next hand."],
        ("card_shark", R::FacedBet { big: true, .. }) => &["Oh, now we're playing.", "Cute."],
        ("card_shark", R::Revealed { strong: true }) => &["Don't look so surprised."],
        ("card_shark", R::Eliminated) => &["This deck is cold. I'm done."],
        ("card_shark", R::Lost) => &["Lucky river."],
        _ => &[],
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

/// Turn some reactions into speech, never two at once.
pub(crate) fn speak_reactions(
    mut reactions: MessageReader<PokerReaction>,
    session: Option<Res<PokerSession>>,
    mut speech: MessageWriter<SeatSpeech>,
    clock: Res<bevy_poker::motion::PresentationClock>,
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
        let options = lines(id, &reaction.kind);
        if options.is_empty() || rng.gen::<f32>() >= chance(&reaction.kind) {
            continue;
        }
        let text = options[rng.gen_range(0..options.len())];
        speech.write(SeatSpeech { seat: reaction.seat, text: text.to_owned(), seconds: 2.4 });
        *quiet_until = now + 3.0;
    }
}
