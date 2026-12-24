//! Seated characters: a sheet of posed frames, played by channels.
//!
//! A host gives each character a [`PuppetSheet`]: an atlas of frames cut to
//! what shows above the table, each with its table line (where the rail meets
//! the character) and its hands, and clips that name the frames of each pose
//! of the [`PuppetPose`] vocabulary. The way into a pose is its frames in
//! order; the way out is the same frames backward, so every pose starts and
//! ends at rest.
//!
//! A seat's [`Puppet`] plays several channels at once:
//!
//! - the body: one pose at a time, entered and left through its frames, held
//!   for as long as the table's moment lasts;
//! - the face: blinks at random, and talks (its talk frames in turn) while
//!   the seat has words in a bubble;
//! - breath and sway: a slow rise and a small rock, always;
//! - a hop and a squash for big moments;
//! - a face set the player turns on and off ([`PuppetFaceDef`]): Scout's
//!   poker face is its visor switched off. The switch is a pose of its own
//!   ([`PuppetPose::FaceSwitch`]); at it the face goes through its frames of
//!   change, and from then on every frame is drawn by its twin in the set.
//!
//! What a puppet does comes from the table's [`PokerReaction`]s; a seat that
//! hears another speak turns to listen. The chips a seat bets leave from its
//! hand ([`SeatHands`]), at the moment its push arrives.

use std::collections::HashMap;

use bevy::asset::{io::Reader, AssetLoader, LoadContext};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy_poker_core::Seat;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::Deserialize;

use crate::layout::{depth, TableLayout};
use crate::motion::PresentationClock;
use bevy::camera::visibility::RenderLayers;

use crate::scene::SeatPresenter;
use crate::viewer::{InView, TableViewer};
use crate::session::PokerSession;
use crate::{PokerReaction, ReactionKind, SeatSpeech};

/// The poses a seated character has. Each is entered from rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PuppetPose {
    Rest,
    /// A hand to the chin, eyes up: working it out.
    Think,
    /// Head down over its cards.
    Peek,
    /// A hand out over the table: chips going in.
    Push,
    /// A knuckle on the table: a check.
    Knock,
    /// The cards flicked away.
    Fold,
    Win,
    Lose,
    /// Both hands out: the cards turned over.
    Reveal,
    /// Forward, attentive: listening, sizing someone up.
    LeanIn,
    /// A hand to the face: a face set going on or off.
    FaceSwitch,
}

impl PuppetPose {
    pub const ALL: [PuppetPose; 11] = [
        PuppetPose::Rest,
        PuppetPose::Think,
        PuppetPose::Peek,
        PuppetPose::Push,
        PuppetPose::Knock,
        PuppetPose::Fold,
        PuppetPose::Win,
        PuppetPose::Lose,
        PuppetPose::Reveal,
        PuppetPose::LeanIn,
        PuppetPose::FaceSwitch,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PuppetPose::Rest => "rest",
            PuppetPose::Think => "think",
            PuppetPose::Peek => "peek",
            PuppetPose::Push => "push",
            PuppetPose::Knock => "knock",
            PuppetPose::Fold => "fold",
            PuppetPose::Win => "win",
            PuppetPose::Lose => "lose",
            PuppetPose::Reveal => "reveal",
            PuppetPose::LeanIn => "lean_in",
            PuppetPose::FaceSwitch => "face_switch",
        }
    }

    pub fn from_name(name: &str) -> Option<PuppetPose> {
        PuppetPose::ALL.into_iter().find(|p| p.name() == name)
    }
}

/// One frame of a sheet, in atlas pixels.
#[derive(Clone, Debug, Deserialize)]
pub struct PuppetFrame {
    pub rect: (u32, u32, u32, u32),
    /// The table line under the character, from the frame's top left.
    pub anchor: (f32, f32),
    pub near_hand: (f32, f32),
    pub far_hand: (f32, f32),
}

/// A pose's frames: the way in, ending at the pose; and the frames that
/// stand in for the last while it blinks or talks.
#[derive(Clone, Debug, Deserialize)]
pub struct PuppetClip {
    pub name: String,
    pub frames: Vec<usize>,
    #[serde(default)]
    pub blink: Option<usize>,
    #[serde(default)]
    pub talk: Vec<usize>,
}

/// Another face for the whole sheet, which the player turns on and off.
#[derive(Clone, Debug, Deserialize)]
pub struct PuppetFaceDef {
    pub name: String,
    /// The pose the switch is made in (`face_switch`).
    pub switch: String,
    /// The twin of every frame of the sheet, by frame index.
    pub frames: Vec<usize>,
    /// At the switch pose: the face changing into this set, and back out.
    pub enter: Vec<usize>,
    pub leave: Vec<usize>,
}

/// A sheet as written by an art tool: see the module. A host loads one with
/// the asset server from a `*.puppet.ron` file ([`PuppetSheetLoader`]).
#[derive(Asset, TypePath, Clone, Debug, Deserialize)]
pub struct PuppetSheetDef {
    pub character: String,
    pub frame_size: (u32, u32),
    pub frames: Vec<PuppetFrame>,
    pub clips: Vec<PuppetClip>,
    #[serde(default)]
    pub faces: Vec<PuppetFaceDef>,
}

/// A character's sheet, ready to draw.
#[derive(Clone, Debug)]
pub struct PuppetSheet {
    pub image: Handle<Image>,
    pub frames: Vec<PuppetFrame>,
    pub clips: HashMap<PuppetPose, PuppetClip>,
    pub faces: Vec<PuppetFaceDef>,
    /// Canvas units per atlas pixel at a seat's scale 1.
    pub scale: f32,
    /// The art faces right (+1) or left (-1).
    pub facing: f32,
}

impl PuppetSheet {
    pub fn new(image: Handle<Image>, def: PuppetSheetDef, scale: f32) -> Self {
        let clips = def.clips.into_iter().filter_map(|c| PuppetPose::from_name(&c.name).map(|p| (p, c))).collect();
        Self { image, frames: def.frames, clips, faces: def.faces, scale, facing: 1.0 }
    }

    /// Parse a sheet from its RON text.
    pub fn from_ron(image: Handle<Image>, text: &str, scale: f32) -> Result<Self, ron::error::SpannedError> {
        Ok(Self::new(image, ron::from_str(text)?, scale))
    }

    fn clip(&self, pose: PuppetPose) -> Option<&PuppetClip> {
        self.clips.get(&pose).or_else(|| self.clips.get(&PuppetPose::Rest))
    }

    pub fn face(&self, name: &str) -> Option<&PuppetFaceDef> {
        self.faces.iter().find(|f| f.name == name)
    }
}

/// Reads a `*.puppet.ron` file as a [`PuppetSheetDef`].
#[derive(Default, TypePath)]
pub struct PuppetSheetLoader;

impl AssetLoader for PuppetSheetLoader {
    type Asset = PuppetSheetDef;
    type Settings = ();
    type Error = Box<dyn std::error::Error + Send + Sync>;

    async fn load(&self, reader: &mut dyn Reader, _: &(), _: &mut LoadContext<'_>) -> Result<PuppetSheetDef, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(ron::de::from_bytes(&bytes)?)
    }

    fn extensions(&self) -> &[&str] {
        &["puppet.ron"]
    }
}

/// Sheets by presenter key ([`crate::PresenterSpec::Host`]).
#[derive(Resource, Default, Clone, Debug)]
pub struct PuppetLibrary(pub HashMap<String, PuppetSheet>);

/// Where each seat's hands are now, and where its pushing hand will be, in
/// a viewer's canvas units: for things that should leave from a hand (on the
/// viewer's entity).
#[derive(Component, Default, Clone, Debug)]
pub struct SeatHands {
    pub near: HashMap<Seat, Vec2>,
    pub push: HashMap<Seat, Vec2>,
}

/// How long a pose's way in takes, at speed 1.
const STEP_SECONDS: f32 = 0.07;
/// How long each frame of a face's change shows.
const FACE_STEP_SECONDS: f32 = 0.075;

/// The longest step of the squash spring. Its explicit step is stable only
/// well under 0.2 seconds.
const SPRING_STEP_SECONDS: f32 = 1.0 / 120.0;

/// A face changing: into `to` (or back to the character's own face).
#[derive(Clone, Debug)]
struct FaceChange {
    to: Option<String>,
    elapsed: f32,
}

/// Where a puppet is in its pose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PosePhase {
    /// At rest, nothing asked.
    Idle,
    Entering,
    Holding,
    Leaving,
}

/// A seated character's channels.
#[derive(Component, Debug)]
pub struct Puppet {
    pub seat: Seat,
    pub key: String,
    /// The pose being shown, how far into it (0 rest, 1 the pose), and
    /// whether it is on its way in, held, or on its way out.
    pub pose: PuppetPose,
    pub level: f32,
    pub phase_of_pose: PosePhase,
    /// What comes next: each pose and how long to hold it. A hold of
    /// `f32::INFINITY` stays until something else is asked.
    pub queue: Vec<(PuppetPose, f32)>,
    pub held: f32,
    pub hold: f32,
    pub blink_in: f32,
    pub blinking: f32,
    pub talking: f32,
    pub talk_clock: f32,
    pub hop: f32,
    pub squash: f32,
    pub squash_vel: f32,
    pub time: f32,
    pub phase: f32,
    pub out_of_hand: bool,
    /// The face set drawn now (`None`: the character's own face), the one
    /// asked for, and the change between them.
    pub face: Option<String>,
    pub face_wanted: Option<String>,
    face_change: Option<FaceChange>,
    rng: ChaCha8Rng,
}

impl Puppet {
    pub fn new(seat: Seat, key: String, seed: u64) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed ^ (seat as u64).wrapping_mul(0x9e37_79b9));
        Self {
            seat,
            key,
            pose: PuppetPose::Rest,
            level: 0.0,
            phase_of_pose: PosePhase::Idle,
            queue: Vec::new(),
            held: 0.0,
            hold: 0.0,
            blink_in: rng.gen_range(0.8..3.0),
            blinking: 0.0,
            talking: 0.0,
            talk_clock: 0.0,
            hop: 0.0,
            squash: 0.0,
            squash_vel: 0.0,
            time: 0.0,
            phase: rng.gen_range(0.0..std::f32::consts::TAU),
            out_of_hand: false,
            face: None,
            face_wanted: None,
            face_change: None,
            rng,
        }
    }

    /// Show `pose` for `hold` seconds after it arrives, replacing what was
    /// waiting.
    pub fn act(&mut self, pose: PuppetPose, hold: f32) {
        if self.pose == pose && matches!(self.phase_of_pose, PosePhase::Entering | PosePhase::Holding) {
            // Already there or on its way: hold anew.
            self.queue.clear();
            self.held = 0.0;
            self.hold = hold;
            return;
        }
        self.queue = vec![(pose, hold)];
    }

    /// Poses one after another, each held for its time.
    pub fn act_sequence(&mut self, steps: &[(PuppetPose, f32)]) {
        self.queue = steps.to_vec();
    }

    /// Ask for face set `face` (`None`: the character's own face). The
    /// puppet makes the switch in its own pose, after what it is doing.
    pub fn set_face(&mut self, face: Option<String>, sheet: &PuppetSheet) {
        if face == self.face_wanted {
            return;
        }
        if face.as_deref().is_some_and(|f| sheet.face(f).is_none()) {
            return;
        }
        self.face_wanted = face;
        let frames = self.change_frames(sheet).map_or(0, |f| f.len());
        let hold = frames as f32 * FACE_STEP_SECONDS + 0.15;
        self.queue.retain(|(p, _)| *p != PuppetPose::FaceSwitch);
        self.queue.push((PuppetPose::FaceSwitch, hold));
    }

    /// The frames of the change asked for now: into the wanted set, or out
    /// of the shown one.
    fn change_frames<'s>(&self, sheet: &'s PuppetSheet) -> Option<&'s [usize]> {
        match (&self.face_wanted, &self.face) {
            (Some(to), _) => sheet.face(to).map(|f| f.enter.as_slice()),
            (None, Some(from)) => sheet.face(from).map(|f| f.leave.as_slice()),
            (None, None) => None,
        }
    }

    /// A squash and a stretch, `strength` 0 to 1.
    pub fn bounce(&mut self, strength: f32) {
        self.squash_vel += 9.0 * strength;
    }

    pub fn jump(&mut self) {
        self.hop = 1.0;
    }

    /// Advance by `dt` seconds of presentation time; `steps` is how many
    /// frames the current pose's way in has.
    fn advance(&mut self, dt: f32, steps: usize, changes: usize) {
        self.time += dt;
        // The face changes once the hand is at the face.
        let at_switch = self.pose == PuppetPose::FaceSwitch && self.phase_of_pose == PosePhase::Holding;
        if self.face != self.face_wanted && self.face_change.is_none() && at_switch {
            self.face_change = Some(FaceChange { to: self.face_wanted.clone(), elapsed: 0.0 });
        }
        if let Some(change) = &mut self.face_change {
            change.elapsed += dt;
            // Done, or cut short by another pose: the face is the new one.
            if change.elapsed >= changes as f32 * FACE_STEP_SECONDS || !at_switch {
                self.face = change.to.clone();
                self.face_change = None;
            }
        } else if self.face != self.face_wanted && self.pose != PuppetPose::FaceSwitch && !self.queue.iter().any(|(p, _)| *p == PuppetPose::FaceSwitch) {
            // Something else took the switch's place in the queue: ask again.
            self.queue.push((PuppetPose::FaceSwitch, changes as f32 * FACE_STEP_SECONDS + 0.15));
        }
        let rate = 1.0 / (STEP_SECONDS * steps.max(1) as f32);
        if self.phase_of_pose == PosePhase::Idle && !self.queue.is_empty() {
            let (pose, hold) = self.queue.remove(0);
            self.pose = pose;
            self.hold = hold;
            self.held = 0.0;
            // Rest needs no way in: it is held at once.
            self.phase_of_pose = if pose == PuppetPose::Rest { PosePhase::Holding } else { PosePhase::Entering };
            self.level = if pose == PuppetPose::Rest { 1.0 } else { 0.0 };
        }
        match self.phase_of_pose {
            PosePhase::Idle => {}
            PosePhase::Entering => {
                if !self.queue.is_empty() {
                    self.phase_of_pose = PosePhase::Leaving;
                } else {
                    self.level += dt * rate;
                    if self.level >= 1.0 {
                        self.level = 1.0;
                        self.phase_of_pose = PosePhase::Holding;
                    }
                }
            }
            PosePhase::Holding => {
                self.held += dt;
                if !self.queue.is_empty() || self.held >= self.hold {
                    self.phase_of_pose = PosePhase::Leaving;
                }
            }
            PosePhase::Leaving => {
                self.level -= dt * rate * if self.pose == PuppetPose::Rest { 100.0 } else { 1.1 };
                if self.level <= 0.0 {
                    self.level = 0.0;
                    self.pose = PuppetPose::Rest;
                    self.phase_of_pose = PosePhase::Idle;
                }
            }
        }
        // Blinks, at random, quick.
        self.blink_in -= dt;
        if self.blink_in <= 0.0 {
            self.blinking = 0.12;
            self.blink_in = self.rng.gen_range(2.2..5.5);
            if self.rng.gen_bool(0.2) {
                // Sometimes twice.
                self.blink_in = 0.3;
            }
        }
        self.blinking = (self.blinking - dt).max(0.0);
        self.talking = (self.talking - dt).max(0.0);
        self.talk_clock += dt;
        self.hop = (self.hop - dt * 2.4).max(0.0);
        // A spring for the squash, in short steps: one long step (a skip
        // gives a whole second, a fast speed a fifth) throws it to infinity,
        // and the puppet's scale with it.
        let mut left = dt;
        while left > 0.0 {
            let step = left.min(SPRING_STEP_SECONDS);
            let accel = -90.0 * self.squash - 9.0 * self.squash_vel;
            self.squash_vel += accel * step;
            self.squash += self.squash_vel * step;
            left -= step;
        }
    }

    /// The frame to draw now, in the face shown.
    fn frame(&self, sheet: &PuppetSheet) -> usize {
        if let Some(change) = &self.face_change {
            if let Some(frames) = self.change_frames(sheet).filter(|f| !f.is_empty()) {
                let i = (change.elapsed / FACE_STEP_SECONDS) as usize;
                return frames[i.min(frames.len() - 1)];
            }
        }
        let own = self.own_frame(sheet);
        match self.face.as_deref().and_then(|f| sheet.face(f)) {
            Some(face) => face.frames.get(own).copied().unwrap_or(own),
            None => own,
        }
    }

    /// The frame to draw now in the character's own face.
    fn own_frame(&self, sheet: &PuppetSheet) -> usize {
        let resting = self.pose == PuppetPose::Rest || self.level <= 0.0;
        let clip = if resting { sheet.clip(PuppetPose::Rest) } else { sheet.clip(self.pose) };
        let Some(clip) = clip else { return 0 };
        if resting || self.level >= 1.0 {
            if self.talking > 0.0 && !clip.talk.is_empty() {
                let i = (self.talk_clock / 0.11) as usize;
                // Every other beat the mouth closes.
                if i % 2 == 1 {
                    return clip.talk[(i / 2) % clip.talk.len()];
                }
            }
            if self.blinking > 0.0 {
                if let Some(b) = clip.blink {
                    return b;
                }
            }
            return *clip.frames.last().unwrap_or(&0);
        }
        let n = clip.frames.len();
        let i = ((self.level * n as f32).ceil() as usize).clamp(1, n) - 1;
        clip.frames[i]
    }
}

/// The sprite child that draws a puppet.
#[derive(Component)]
pub(crate) struct PuppetBody;

/// Give each hosted seat with a sheet its puppet, in each view. The seed is
/// the session's, so a character blinks and breathes alike in every view.
pub(crate) fn attach_puppets(
    mut commands: Commands,
    library: Option<Res<PuppetLibrary>>,
    session: Option<Res<PokerSession>>,
    presenters: Query<(Entity, &SeatPresenter, &RenderLayers), Without<Puppet>>,
) {
    let (Some(library), Some(session)) = (library, session) else { return };
    for (entity, presenter, layer) in &presenters {
        let Some(sheet) = library.0.get(&presenter.key) else { continue };
        commands.entity(entity).insert(Puppet::new(presenter.seat, presenter.key.clone(), session.spec.seed)).with_children(|p| {
            p.spawn((
                PuppetBody,
                layer.clone(),
                Sprite { image: sheet.image.clone(), ..default() },
                Anchor::BOTTOM_CENTER,
                Transform::default(),
            ));
        });
    }
}

/// Turn the table's reactions and speech into poses.
pub(crate) fn direct_puppets(
    mut reactions: MessageReader<PokerReaction>,
    mut speech: MessageReader<SeatSpeech>,
    mut puppets: Query<&mut Puppet>,
) {
    for reaction in reactions.read() {
        for mut puppet in &mut puppets {
            if puppet.seat != reaction.seat {
                continue;
            }
            use PuppetPose as P;
            match reaction.kind {
                ReactionKind::ReceivedCards => {
                    puppet.out_of_hand = false;
                    // A look once the cards are down (a deal of five seats
                    // lands in about a second), not all at once.
                    let wait = 0.9 + 0.13 * (puppet.seat % 5) as f32;
                    puppet.act_sequence(&[(P::Rest, wait), (P::Peek, 1.3)]);
                }
                ReactionKind::PlayedCard => puppet.act(P::Push, 0.12),
                ReactionKind::Considering { deliberation } => {
                    if deliberation > 0.45 {
                        puppet.act(P::Think, 0.4 + 1.1 * deliberation);
                    } else {
                        puppet.act(P::LeanIn, 0.3 + 0.6 * deliberation);
                    }
                }
                ReactionKind::Checked => {
                    puppet.act_sequence(&[(P::Knock, 0.06), (P::Rest, 0.02), (P::Knock, 0.1)]);
                    puppet.bounce(0.15);
                }
                ReactionKind::Called { all_in, .. } => {
                    puppet.act(P::Push, 0.35);
                    if all_in {
                        puppet.bounce(0.6);
                    }
                }
                ReactionKind::Bet { all_in, big, .. } => {
                    puppet.act_sequence(&[(P::LeanIn, 0.08), (P::Push, if big { 0.55 } else { 0.35 })]);
                    puppet.bounce(if all_in { 1.0 } else if big { 0.5 } else { 0.2 });
                }
                ReactionKind::FacedBet { big, .. } => {
                    if big && !puppet.out_of_hand {
                        puppet.act(P::LeanIn, 0.7);
                        puppet.bounce(0.25);
                    }
                }
                ReactionKind::Folded => {
                    puppet.out_of_hand = true;
                    puppet.act(P::Fold, 0.45);
                }
                ReactionKind::Revealed { strong } => {
                    puppet.act(P::Reveal, if strong { 1.3 } else { 0.9 });
                    if strong {
                        puppet.bounce(0.4);
                    }
                }
                ReactionKind::Won { big, .. } => {
                    puppet.act(P::Win, if big { 2.2 } else { 1.4 });
                    puppet.jump();
                    puppet.bounce(if big { 0.9 } else { 0.5 });
                }
                ReactionKind::Lost => puppet.act(P::Lose, 1.5),
                ReactionKind::Eliminated => puppet.act(P::Lose, f32::INFINITY),
            }
        }
    }
    for line in speech.read() {
        for mut puppet in &mut puppets {
            if puppet.seat == line.seat {
                puppet.talking = line.seconds * 0.85;
                puppet.talk_clock = 0.0;
            } else if puppet.pose == PuppetPose::Rest && puppet.queue.is_empty() {
                // The others turn to listen.
                puppet.act(PuppetPose::LeanIn, line.seconds * 0.6);
            }
        }
    }
}

/// A seat's character puts its face set on or takes it off
/// ([`crate::PokerCommand::ToggleFace`]): the first set its sheet has.
pub(crate) fn toggle_faces(
    mut commands: MessageReader<crate::PokerCommand>,
    library: Option<Res<PuppetLibrary>>,
    mut puppets: Query<&mut Puppet>,
) {
    let Some(library) = library else {
        commands.clear();
        return;
    };
    for command in commands.read() {
        let crate::PokerCommand::ToggleFace { seat } = *command else { continue };
        for mut puppet in &mut puppets {
            if puppet.seat != seat {
                continue;
            }
            let Some(sheet) = library.0.get(&puppet.key) else { continue };
            let Some(set) = sheet.faces.first() else { continue };
            let next = if puppet.face_wanted.is_some() { None } else { Some(set.name.clone()) };
            puppet.set_face(next, sheet);
        }
    }
}

/// Advance every puppet and draw its frame, in its viewer's layout.
#[allow(clippy::type_complexity)]
pub(crate) fn play_puppets(
    clock: Res<PresentationClock>,
    library: Option<Res<PuppetLibrary>>,
    mut viewers: Query<(&TableLayout, &mut SeatHands)>,
    mut puppets: Query<(&mut Puppet, &SeatPresenter, &Children, &mut Transform, &InView), Without<PuppetBody>>,
    mut bodies: Query<(&mut Sprite, &mut Anchor, &mut Transform), With<PuppetBody>>,
) {
    let Some(library) = library else { return };
    let dt = if clock.finish_all { 1.0 } else { clock.delta };
    for (mut puppet, presenter, children, mut root, in_view) in &mut puppets {
        let Some(sheet) = library.0.get(&puppet.key) else { continue };
        let Ok((layout, mut hands)) = viewers.get_mut(in_view.0) else { continue };
        let steps = sheet.clip(puppet.pose).map_or(1, |c| c.frames.len());
        let changes = puppet.change_frames(sheet).map_or(0, |f| f.len());
        puppet.advance(dt, steps, changes);
        let index = puppet.frame(sheet);
        let Some(frame) = sheet.frames.get(index) else { continue };
        let seat = &layout.seats[presenter.seat];
        let scale = sheet.scale * presenter.scale;
        let flip = presenter.facing * sheet.facing < 0.0;
        let (x, y, w, h) = frame.rect;
        // The anchor as Bevy's (-0.5..0.5, +y up) from the table line.
        let ax = frame.anchor.0 / w as f32 - 0.5;
        let ay = 0.5 - frame.anchor.1 / h as f32;
        let t = puppet.time + puppet.phase;
        let breath = (t * std::f32::consts::TAU / 3.4).sin();
        let sway = (t * std::f32::consts::TAU / 5.7).sin();
        let hop = {
            let u = puppet.hop;
            // A hop up and down over its second, twice for a big win.
            (u * std::f32::consts::PI * 2.0).sin().abs() * u * 26.0
        };
        let sq = puppet.squash.clamp(-0.6, 0.6);
        root.translation = Vec3::new(seat.anchor.x, seat.anchor.y + hop, seat.depth);
        root.rotation = Quat::from_rotation_z(sway * 0.008 * presenter.facing);
        root.scale = Vec3::new(1.0 - 0.06 * sq, 1.0 + 0.012 * breath + 0.08 * sq, 1.0);
        for child in children.iter() {
            if let Ok((mut sprite, mut anchor, mut transform)) = bodies.get_mut(child) {
                sprite.rect = Some(Rect::new(x as f32, y as f32, (x + w) as f32, (y + h) as f32));
                sprite.custom_size = Some(Vec2::new(w as f32, h as f32) * scale);
                sprite.flip_x = flip;
                *anchor = Anchor(Vec2::new(if flip { -ax } else { ax }, ay));
                transform.translation.z = 0.0;
            }
        }
        let to_canvas = |p: (f32, f32), anchor: (f32, f32)| {
            let dx = (p.0 - anchor.0) * scale * if flip { -1.0 } else { 1.0 };
            let dy = -(p.1 - anchor.1) * scale;
            Vec2::new(seat.anchor.x + dx, seat.anchor.y + dy)
        };
        hands.near.insert(presenter.seat, to_canvas(frame.near_hand, frame.anchor));
        if let Some(push) = sheet.clips.get(&PuppetPose::Push).and_then(|c| c.frames.last()).and_then(|i| sheet.frames.get(*i)) {
            hands.push.insert(presenter.seat, to_canvas(push.near_hand, push.anchor));
        }
    }
}

/// The two cards in a seated character's near hand while it peeks at them.
#[derive(Component, Clone, Copy, Debug)]
pub struct HeldCards(pub Seat);

/// A peeking character lifts its cards off the felt into its hand: the felt
/// cards hide and two backs show at the hand. Only cards at rest are lifted,
/// so a card still in flight from the deck lands first.
#[allow(clippy::type_complexity)]
pub(crate) fn hold_cards(
    mut commands: Commands,
    skin: Option<Res<crate::PokerSkin>>,
    viewers: Query<(&TableViewer, &TableLayout, &crate::TableView, &SeatHands)>,
    puppets: Query<(&Puppet, &InView)>,
    mut held: Query<(&HeldCards, &mut Transform, &mut Visibility, &InView)>,
    mut felt: Query<(&crate::scene::TableCard, &mut Visibility, Has<crate::motion::Motion>, &InView), Without<HeldCards>>,
) {
    let Some(skin) = skin else { return };
    for (puppet, in_view) in &puppets {
        let viewer = in_view.0;
        let Ok((seen_by, layout, view, hands)) = viewers.get(viewer) else { continue };
        let layer = &seen_by.layer;
        let seat = puppet.seat;
        // The human's cards stay face up in front of it, large: it looks
        // down at them where they lie.
        if layout.seats.get(seat).is_some_and(|s| s.hero) {
            continue;
        }
        let Some(state) = view.seats.get(seat) else { continue };
        let Some(hand) = hands.near.get(&seat).copied() else { continue };
        let mine = |card: &crate::scene::TableCard| matches!(card.slot, crate::scene::CardSlot::Hole { seat: s, .. } if s == seat);
        let peeking = puppet.pose == PuppetPose::Peek && puppet.level > 0.6 && puppet.phase_of_pose != PosePhase::Leaving;
        let settled = felt.iter().filter(|(card, .., v)| v.0 == viewer && mine(card)).all(|(card, _, moving, _)| !moving && !card.face_up);
        let holding = peeking && settled && state.cards.is_some() && !state.folded && state.revealed.is_none();

        let scale = layout.seats.get(seat).map_or(0.6, |s| s.card_scale) * 0.9;
        let at = Vec3::new(hand.x, hand.y + CARD_SIZE_Y * scale * 0.25, depth::CHARACTER_HANDS);
        let mut found = false;
        for (cards, mut transform, mut visibility, v) in &mut held {
            if v.0 != viewer || cards.0 != seat {
                continue;
            }
            found = true;
            transform.translation = at;
            transform.scale = Vec3::splat(scale);
            let want = if holding { Visibility::Inherited } else { Visibility::Hidden };
            if *visibility != want {
                *visibility = want;
            }
        }
        if !found {
            // Two backs fanned in the hand; the near one in front.
            commands
                .spawn((
                    crate::TableOwned,
                    InView(viewer),
                    layer.clone(),
                    HeldCards(seat),
                    Transform::from_translation(at).with_scale(Vec3::splat(scale)),
                    Visibility::Hidden,
                ))
                .with_children(|hand| {
                    for (i, (dx, turn)) in [(-14.0, 0.14), (14.0, -0.1)].into_iter().enumerate() {
                        hand.spawn((
                            layer.clone(),
                            skin.back_sprite(),
                            Transform::from_xyz(dx, 0.0, i as f32 * 0.1).with_rotation(Quat::from_rotation_z(turn * puppet_facing(layout, seat))),
                        ));
                    }
                });
        }
        for (card, mut visibility, _, v) in &mut felt {
            if v.0 != viewer || !mine(card) {
                continue;
            }
            let want = if holding { Visibility::Hidden } else { Visibility::Inherited };
            if *visibility != want {
                *visibility = want;
            }
        }
    }
}

const CARD_SIZE_Y: f32 = crate::layout::CARD_SIZE.y;

fn puppet_facing(layout: &TableLayout, seat: Seat) -> f32 {
    layout.seats.get(seat).map_or(1.0, |s| s.facing)
}

/// A seat out of the hand sits back in shadow: folded, or out of chips.
pub(crate) fn shade_out_of_hand(
    clock: Res<PresentationClock>,
    views: Query<&crate::TableView>,
    puppets: Query<(&Puppet, &Children, &InView)>,
    mut bodies: Query<&mut Sprite, With<PuppetBody>>,
    cards: Query<(&crate::scene::TableCard, &InView)>,
) {
    let rate = if clock.finish_all { 1.0 } else { (clock.delta * 4.0).min(1.0) };
    for (puppet, children, in_view) in &puppets {
        let Ok(view) = views.get(in_view.0) else { continue };
        let Some(state) = view.seats.get(puppet.seat) else { continue };
        // A fold darkens once its cards have left the table, not as the arm
        // goes out.
        let cards_gone = !cards
            .iter()
            .any(|(c, v)| v == in_view && matches!(c.slot, crate::scene::CardSlot::Hole { seat, .. } if seat == puppet.seat));
        let out = (state.folded && cards_gone) || (state.busted && !state.in_hand);
        let target = if out { 0.6 } else { 1.0 };
        for child in children.iter() {
            let Ok(mut sprite) = bodies.get_mut(child) else { continue };
            let now = sprite.color.to_srgba().red;
            let next = now + (target - now) * rate;
            if (next - now).abs() > 1e-4 {
                sprite.color = Color::srgb(next, next, next);
            }
        }
    }
}
