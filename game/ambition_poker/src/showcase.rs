//! The showcase: the table's characters and motions, the same every time.
//!
//! `AMBITION_BOOT_ROUTE=poker_showcase` opens it. It plays in three parts:
//!
//! 1. a gallery: every character takes each pose of the vocabulary at once,
//!    named in a caption, after a moment of sitting idle; then Scout, the
//!    player's character, switches its visor off for a poker face and on
//!    again;
//! 2. a conversation: four lines, the others turning to listen;
//! 3. scripted hands from Scout's seat, on autopilot: a raise, calls, a
//!    check-raise behind a dark visor and a river showdown; then an all-in
//!    with a side pot; then a hand the computer players play as they like.
//!
//! The deal, the actions and the lines are authored, so a recording shows
//! the same table each time (`AMBITION_POKER_STEP` fixes the clock).

use std::sync::Arc;

use bevy::prelude::*;
use bevy_poker::core::{AuthoredDeal, Personality, PersonalityStrategy, PlayerAction, ScriptStep, Scripted, Stakes};
use bevy_poker::{
    InView, PokerCommand, PokerSession, PokerSessionSpec, PokerSkin, Puppet, PuppetLibrary, PuppetPose, SeatKind, SeatSpeech, TableLayout,
    TableOwned, TableView, TableViewer,
};

use crate::tables::{character, opponents, DEFAULT_AVATAR};

pub const SHOWCASE_ROUTE: &str = "poker_showcase";
pub const SHOWCASE_EXPERIENCE: &str = "saloon_poker_showcase";

fn step(action: PlayerAction, deliberation: f32) -> ScriptStep {
    ScriptStep { action, deliberation }
}

fn scripted(steps: Vec<ScriptStep>, then: Personality) -> bevy_poker::session::StrategyFactory {
    Arc::new(move || Box::new(Scripted::new(steps.clone(), Box::new(PersonalityStrategy::new(then.clone())))))
}

/// The showcase table: Scout on autopilot in the player's seat, and the
/// three others, each with its script for the first two hands.
pub fn showcase_table(catalog: &ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog) -> PokerSessionSpec {
    use PlayerAction as A;
    // Seats: 0 Scout, 1 Galwah, 2 Fia, 3 the card shark. The card shark has
    // the first button, so Scout posts the small blind.
    let scripts: [Vec<ScriptStep>; 4] = [
        // Scout: calls with fives, checks the flop and raises the bet with its
        // set, checks the turn, bets the river; moves all in with ace-seven.
        vec![step(A::Call, 0.2), step(A::Check, 0.3), step(A::RaiseTo(260), 0.5), step(A::Check, 0.2), step(A::RaiseTo(300), 0.4), step(A::AllIn, 0.4)],
        // Galwah: defends his blind, checks, folds after a long think; folds hand 2.
        vec![step(A::Call, 0.8), step(A::Check, 0.6), step(A::Fold, 1.0), step(A::Fold, 0.6)],
        // Fia: raises with ace-king, bets the flop, calls the raise, checks,
        // calls the river; calls the all-in with queens.
        vec![step(A::RaiseTo(60), 0.5), step(A::RaiseTo(100), 0.4), step(A::Call, 0.9), step(A::Check, 0.3), step(A::Call, 1.0), step(A::Call, 1.0)],
        // The card shark: folds; then limps with kings and calls the all-in.
        vec![step(A::Fold, 0.3), step(A::Call, 0.4), step(A::Call, 0.9)],
    ];
    let scout = character(DEFAULT_AVATAR).expect("Scout plays cards");
    let mut seats = vec![scout.seat(catalog, SeatKind::Autopilot(scripted(scripts[0].clone(), Personality::analytical())), 1000)];
    for (i, c) in opponents(DEFAULT_AVATAR).enumerate() {
        seats.push(c.seat(catalog, SeatKind::Custom(scripted(scripts[i + 1].clone(), (c.personality)())), 1000));
    }
    let mut spec = PokerSessionSpec::new(seats, Stakes { small_blind: 10, big_blind: 20 }, 2026);
    spec.first_button = Some(3);
    spec.deals = vec![
        AuthoredDeal::parse(&["5s 5h", "9h 8h", "Ah Kd", "Qc 3d"], "Kh 5c Td 2s 9c").expect("the first showcase deal parses"),
        AuthoredDeal::parse(&["Ac 7s", "Jc 4h", "Qs Qh", "Kc Ks"], "Kd 9s 2h 6c Qd").expect("the second showcase deal parses"),
    ];
    spec.limits.max_hands = Some(3);
    spec.limits.end_when_heroes_bust = false;
    // The gallery and the conversation come first; the showcase deals.
    spec.auto_deal = false;
    spec
}

const GALLERY: [(PuppetPose, &str); 11] = [
    (PuppetPose::Think, "Think: working the hand out"),
    (PuppetPose::Peek, "Inspect: a look at the cards"),
    (PuppetPose::Knock, "Check: a knock on the table"),
    (PuppetPose::Push, "Call and raise: chips pushed in"),
    (PuppetPose::Fold, "Fold: the cards thrown away"),
    (PuppetPose::LeanIn, "Listen: leaning in"),
    (PuppetPose::Reveal, "Reveal: the cards shown"),
    (PuppetPose::Win, "Win"),
    (PuppetPose::Lose, "Lose"),
    (PuppetPose::FaceSwitch, "Poker face: Scout's visor off"),
    (PuppetPose::FaceSwitch, "And on again"),
];

const IDLE: f32 = 2.5;
const POSE: f32 = 2.2;
const LINE: f32 = 2.8;

/// The conversation before the deal: who speaks, and what.
const CONVERSATION: [(usize, &str); 4] = [
    (1, "Galwah has computed the odds. Shall we begin?"),
    (2, "You computed them last week too. You lost."),
    (0, "*eager beeping*"),
    (3, "Cards, friends. Let's see some cards."),
];

/// Where the showcase is.
#[derive(Resource, Default)]
pub(crate) struct Showcase {
    pub active: bool,
    pub time: f32,
    pub shown: Option<usize>,
    pub dealt: bool,
    /// Scout's visor in the hands: 0 on, 1 switched off for hand 1, 2 on again.
    pub face_step: u8,
}

#[derive(Component)]
pub(crate) struct Caption;

/// Play the gallery and the conversation, then deal; keep the caption.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_showcase(
    mut commands: Commands,
    mut showcase: ResMut<Showcase>,
    session: Option<Res<PokerSession>>,
    clock: Res<bevy_poker::motion::PresentationClock>,
    skin: Option<Res<PokerSkin>>,
    viewers: Query<(Entity, &TableViewer, &TableView, &TableLayout)>,
    mut puppets: Query<&mut Puppet>,
    mut captions: Query<(&mut Text2d, &mut Transform, &InView), With<Caption>>,
    mut speech: MessageWriter<SeatSpeech>,
    mut orders: MessageWriter<PokerCommand>,
    library: Option<Res<PuppetLibrary>>,
) {
    if !showcase.active {
        return;
    }
    let (Some(_session), Some(skin), Some((_, _, view, _))) = (session, skin, viewers.iter().find(|(_, viewer, ..)| viewer.voice)) else {
        showcase.time = 0.0;
        showcase.shown = None;
        showcase.dealt = false;
        showcase.face_step = 0;
        return;
    };
    if captions.is_empty() {
        // A caption over each view.
        for (viewer, seen_by, ..) in &viewers {
            commands.spawn((
                TableOwned,
                InView(viewer),
                seen_by.layer.clone(),
                Caption,
                Text2d::new(""),
                TextFont { font: skin.display_font.clone(), font_size: 32.0.into(), ..default() },
                TextColor(skin.palette.gold),
                TextLayout::justify(Justify::Center),
                Transform::from_xyz(0.0, 0.0, bevy_poker::layout::depth::BUBBLES + 5.0),
            ));
        }
        return;
    }
    showcase.time += clock.delta;
    let t = showcase.time;
    let gallery_end = IDLE + POSE * GALLERY.len() as f32;
    let talk_end = gallery_end + LINE * CONVERSATION.len() as f32;
    // Which moment this is: 0 idle, 1.. a pose, then the lines.
    let moment = if t < IDLE {
        0
    } else if t < gallery_end {
        1 + ((t - IDLE) / POSE) as usize
    } else if t < talk_end {
        1 + GALLERY.len() + ((t - gallery_end) / LINE) as usize
    } else {
        usize::MAX
    };
    let text = if moment == 0 {
        "Idle: breathing, blinking".to_owned()
    } else if moment <= GALLERY.len() {
        GALLERY[moment - 1].1.to_owned()
    } else if moment != usize::MAX {
        "Talk and listen".to_owned()
    } else {
        match view.hand {
            0 | 1 => "Hand 1: a check-raise, a showdown".to_owned(),
            2 => "Hand 2: all in, a side pot".to_owned(),
            _ => "Hand 3: free play".to_owned(),
        }
    };
    if showcase.shown != Some(moment) {
        showcase.shown = Some(moment);
        if (1..=GALLERY.len()).contains(&moment) {
            let pose = GALLERY[moment - 1].0;
            if pose == PuppetPose::FaceSwitch {
                // Only the player's character: the others have no face set.
                let on = GALLERY[..moment - 1].iter().filter(|(p, _)| *p == PuppetPose::FaceSwitch).count() % 2 == 0;
                set_hero_face(&mut puppets, library.as_deref(), view.hero, on);
            }
            for mut puppet in &mut puppets {
                if pose == PuppetPose::FaceSwitch {
                    continue;
                }
                // A beat apart, so the gallery shows the poses, not a drill.
                let after = 0.08 * puppet.seat as f32;
                puppet.act_sequence(&[(PuppetPose::Rest, after), (pose, POSE - 0.9 - after)]);
                if matches!(pose, PuppetPose::Win) {
                    puppet.jump();
                    puppet.bounce(0.8);
                }
            }
        } else if moment > GALLERY.len() && moment != usize::MAX {
            let (seat, line) = CONVERSATION[moment - 1 - GALLERY.len()];
            speech.write(SeatSpeech { seat, text: line.to_owned(), seconds: LINE - 0.4 });
        } else if moment == usize::MAX && !showcase.dealt {
            showcase.dealt = true;
            orders.write(PokerCommand::DealNext);
        }
    }
    // In hand 1 Scout hides its face for the check-raise; it shows it again
    // when hand 2 is dealt.
    let want = match view.hand {
        1 if showcase.dealt && view.board.len() >= 3 => 1,
        h if h >= 2 => 2,
        _ => showcase.face_step,
    };
    if want > showcase.face_step {
        showcase.face_step = want;
        set_hero_face(&mut puppets, library.as_deref(), view.hero, want == 1);
    }
    for (mut caption, mut transform, in_view) in &mut captions {
        if caption.0 != text {
            caption.0 = text.clone();
        }
        // Along the top of its view's frame.
        let Ok((.., layout)) = viewers.get(in_view.0) else { continue };
        let y = layout.frame.y * 0.5 - 40.0;
        if transform.translation.y != y {
            transform.translation.y = y;
        }
    }
}

fn set_hero_face(puppets: &mut Query<&mut Puppet>, library: Option<&PuppetLibrary>, hero: Option<usize>, on: bool) {
    let Some(library) = library else { return };
    for mut puppet in puppets.iter_mut() {
        if Some(puppet.seat) != hero {
            continue;
        }
        let Some(sheet) = library.0.get(&puppet.key) else { continue };
        let face = on.then(|| sheet.faces.first().map(|f| f.name.clone())).flatten();
        puppet.set_face(face, sheet);
    }
}

/// After the first deal the showcase deals each hand by itself.
pub(crate) fn keep_dealing(showcase: Res<Showcase>, session: Option<ResMut<PokerSession>>) {
    if let (true, true, Some(mut session)) = (showcase.active, showcase.dealt, session) {
        if !session.spec.auto_deal {
            session.spec.auto_deal = true;
        }
    }
}
