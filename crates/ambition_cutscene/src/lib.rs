//! Cutscene scripting primitives.
//!
//! A cutscene is an ordered list of timed beats. The runtime owns playback
//! state; presentation consumes its derived dialogue, banner, camera, and fade state.

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Each game's cutscene skip timing. Playback keeps the value selected at its start.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CutsceneSettings {
    pub skip_hold_seconds: f32,
}

impl Default for CutsceneSettings {
    fn default() -> Self { Self { skip_hold_seconds: 0.9 } }
}

impl CutsceneSettings {
    pub fn problems(&self) -> Vec<String> {
        if self.skip_hold_seconds.is_finite() && self.skip_hold_seconds >= 0.0 {
            Vec::new()
        } else {
            vec!["skip_hold_seconds must be finite and nonnegative".into()]
        }
    }
}

pub mod callers;
#[cfg(feature = "content_pack")]
pub mod content_schema;

/// One beat in a cutscene script.
// `deny_unknown_fields`: a pack authors beats, and a misspelt field must be
// refused, not read as its default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum CutsceneBeat {
    /// Hold the current presentation state for `seconds`. Used for
    /// pacing between beats.
    Wait { seconds: f32 },
    /// Display a line of dialogue. The presentation layer is
    /// responsible for showing `text` and waiting for the dismiss
    /// button before advancing.
    Dialogue {
        /// Label for a voice with no character ID or a title for this scene.
        #[serde(default)]
        speaker: String,
        text: String,
        /// Character ID for the name, voice, and portrait.
        #[serde(default)]
        speaker_character_id: String,
        /// The role that hears this line, or "player".
        #[serde(default)]
        to: Option<String>,
    },
    /// Pan the camera to `target` (a point in the room, in the room's own
    /// pixels, as bodies are placed) over `seconds`, eased, and hold it there
    /// through the beats that follow until a [`Self::CameraRelease`] or the
    /// end of the cutscene. A pan after a pan goes from the first target.
    /// Zero seconds is a cut. With `zoom`, the view is that many times the
    /// player's own (below 1 is closer), until a pan without one or a
    /// release; the view eases to it at its own zoom rate.
    CameraPan {
        target: [f32; 2],
        seconds: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        zoom: Option<f32>,
    },
    /// Give the camera back to the view's own follow over `seconds`, eased.
    /// The end of a cutscene gives it back at once.
    CameraRelease { seconds: f32 },
    /// Ramp the screen between two AUTHORED alphas over `seconds`
    /// (`0.0` = clear, `1.0` = solid black).
    ///
    /// ⭐⭐ **BOTH ENDS ARE AUTHORED, AND THAT IS THE WHOLE POINT** (`Q143`,
    /// ruled 2026-09-19). The beat used to carry only its target, and every
    /// shipped literal targeted `0.0` — a fade UP, from black. Nothing said the
    /// screen was black: a script that opens with a fade to clear was relying
    /// on a convention that existed in the author's head and nowhere in the
    /// data. ⛔ Do not reintroduce it. A beat that means "come up from black"
    /// says `from_alpha: 1.0`.
    ///
    /// ⚠ **A FADE IS NOW A RAMP.** `presentation()` interpolates by
    /// `elapsed / seconds`, so the projection moves across the beat instead of
    /// reading its endpoint at every instant. A zero-length fade is a CUT: it
    /// reads `to_alpha` immediately.
    Fade {
        from_alpha: f32,
        to_alpha: f32,
        seconds: f32,
    },
    /// Open or close a display. Keep the final brightness until the next fade.
    DisplayPower { on: bool, seconds: f32 },
    /// Set a save-game world flag. Useful for one-shot triggers
    /// (`seen_intro_cutscene = true`) and for tying cutscenes to the
    /// quest system via `QuestStepCondition::FlagSet`.
    SetFlag { id: String, on: bool },
    /// Show a non-dialogue HUD banner (e.g. "Three years later…")
    /// for `seconds`.
    Banner { text: String, seconds: f32 },
    /// The character `character` (a catalog id) in the cutscene's room falls:
    /// a scripted death, as if its health ran out. Instant, like `SetFlag`,
    /// and like it a consequence a skip still applies.
    Fall { character: String },
    /// Run a prepared authored command (`actor.leave_through goblin_raider
    /// barn_door runs_where_sent`, `encounter.start encounter:raid`), the
    /// vocabulary a Yarn `<<command>>` and a room line use. The line is
    /// prepared against the installed commands when the library loads, and
    /// refused there.
    ///
    /// ⭐ A COMMAND IS REQUIRED (Q191, ruled 2026-12-11). It is asked with a
    /// reply, as an `Attempt` is, and the scene holds on it until its first
    /// answer, between ticks: admitted or applied, the scene goes on (the
    /// work itself runs on; a walk is not waited for); refused, it becomes a
    /// [`Self::Fail`] beat and the run fails. A refusal is never story
    /// progress. A scene that has a recovery for a command it may not get
    /// says so with an `Attempt` and its `otherwise` beats. A skip still runs
    /// it, in its place in the order, and waits for its answer.
    Command { line: String },
    /// End this run as failed: no later beat plays and the seen flag is not
    /// written; `reason` is logged as an error with the scene and its room. A
    /// scene's explicit fallback when its bounded recovery is spent, and what
    /// a refused [`Self::Command`] becomes. A failed scene does not start
    /// again in the same live room instance ([`ActiveCutscene::failed_in`]):
    /// its trigger is not retried in a loop, and the room built again (a new
    /// visit, a reload) plays it again.
    Fail { reason: String },
    /// Hold until the prepared condition line is true (`actor.gone
    /// goblin_raider`), or for `seconds_at_most`, whichever is first: a
    /// scene that waits on the world cannot wait forever on a world that
    /// did something else. Shows nothing. A skip still waits on it (SS8): it
    /// is how a scene says its next beat depends on an arrival, a spawn, a
    /// departure or an impact, which a skip cannot hurry.
    WaitFor { condition: String, seconds_at_most: f32 },
    /// Wait until a required result is true.
    WaitUntil { condition: String },
    /// Let the bound role take damage for the rest of the scene.
    AllowDamage {
        role: String,
        #[serde(default)]
        minimum_health: Option<i32>,
    },
    /// Aim at the center of the live subjects named by the bound roles.
    CameraTrack { roles: Vec<String>, seconds: f32 },
    /// Include these beats only if the flag is unset when playback starts.
    BeforeFact { flag: String, beats: Vec<CutsceneBeat> },
    /// The body bound to `role` says `text` in a bubble over its head, while
    /// the scene goes on (a bark, not a line of dialogue: nobody answers it).
    /// Instant. A skip shows nothing.
    Say {
        role: String,
        text: String,
        #[serde(default)]
        to: Option<String>,
    },
    /// Play the sound cue `cue`: everywhere, or at `at` (a point in the
    /// room, in the room's own pixels). Instant. A skip plays nothing.
    Sound {
        cue: String,
        #[serde(default)]
        at: Option<[f32; 2]>,
    },
    /// Decide here. When the scene reaches this beat, the beats of `then`
    /// play next if the prepared condition line holds, else those of
    /// `otherwise`. It is decided when it is reached, not when the scene
    /// starts ([`Self::BeforeFact`]), so a scene can follow what happened
    /// in it: a choice made in a conversation it opened, an arrival, a
    /// fall. It takes one tick and shows nothing.
    Branch {
        condition: String,
        #[serde(default)]
        then: Vec<CutsceneBeat>,
        #[serde(default)]
        otherwise: Vec<CutsceneBeat>,
    },
    /// Try a prepared command line and decide on its answer: the beats of
    /// `then` play next when the command was applied or completed, those of
    /// `otherwise` when it was refused, failed or canceled, or gave no
    /// answer within `seconds_at_most`. The line is asked for its result, as
    /// a script's `story_command` with a reply is, so a command that answers
    /// at its real outcome (`actor.walk_to` when the walk ends, `actor.draw`
    /// at the grip, `actor.throw` at the release, `actor.fetch` when the item
    /// is in hand; `agent_query.py task` marks them) holds the scene until
    /// then, and a refusal is told from slowness. A command that answers when
    /// it is accepted decides at once. A skip still tries it and waits on
    /// it. It replaces the `Command`, `WaitFor` and `Branch` that polled a
    /// stand-in condition for the same outcome. Shows nothing.
    ///
    /// Running out is not an answer: `if_late` says what the scene does with
    /// the work when it stops waiting ([`AttemptLate`]).
    Attempt {
        line: String,
        seconds_at_most: f32,
        #[serde(default)]
        then: Vec<CutsceneBeat>,
        #[serde(default)]
        otherwise: Vec<CutsceneBeat>,
        #[serde(default)]
        if_late: AttemptLate,
    },
}

/// What an `Attempt` beat does with its command's work when `seconds_at_most`
/// runs out with no answer. Either way the scene goes on with `otherwise`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttemptLate {
    /// Stop waiting, and leave the work alone: it goes on, and its owner
    /// still answers it (to no one watching). For a walk the scene does not
    /// need to see the end of.
    #[default]
    Abandon,
    /// Ask the work's native owner to stop it, as a script's `cancel_action`
    /// does, and go on once it answered: canceled, it stopped and gave back
    /// what it held; answered in the meantime, its answer decides the branch
    /// as if it came in time; refused (it committed, or cannot be taken back,
    /// as a fight cannot), it goes on, and the scene is told so in the log.
    Cancel,
}

/// Everything a cutscene is SHOWING right now, derived from where it is.
///
/// This projection is a pure function of `(script, beat_index, elapsed)`, the
/// state already carried by the rollback snapshot. Recomputing the whole
/// presentation avoids stale fields between beats and restores mid-beat state
/// without relying on `BeatEntered` firing again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CutscenePresentation {
    /// `(speaker, text)` while a dialogue beat is current.
    pub dialogue: Option<(String, String)>,
    /// Stable identity of the character whose dialogue is shown.
    pub speaker_character_id: String,
    /// `(text, seconds_remaining)` while a banner beat is current.
    ///
    /// The countdown is `authored - elapsed`; it is not separate state.
    pub banner: Option<(String, f32)>,
    /// Where the cutscene points the camera, `None` while it leaves the view
    /// to its own follow. See [`CutsceneCamera`].
    pub camera: Option<CutsceneCamera>,
    /// Where a fade beat's ramp has reached, `0.0` when no fade beat is
    /// current. Drawn by `ambition_render`'s cutscene overlay as a full-screen
    /// black sheet at this alpha. See [`CutsceneBeat::Fade`].
    pub fade_alpha: f32,
    /// Direction and elapsed fraction of the current display transition.
    pub display_power: Option<(bool, f32)>,
}

/// The camera a cutscene directs: from one point to another, `progress` of
/// the way (`0.0..=1.0`, eased by the reader). `None` at an end is the view's
/// own follow, wherever that is on the frame it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutsceneCamera {
    pub from: Option<[f32; 2]>,
    pub to: Option<[f32; 2]>,
    pub progress: f32,
    /// The view's zoom the scene asks for, `None` for the view's own.
    pub zoom: Option<f32>,
}

impl CutsceneCamera {
    /// The point to frame, given where the view's follow would put it.
    /// Smoothstep-eased.
    pub fn center(&self, follow: [f32; 2]) -> [f32; 2] {
        let from = self.from.unwrap_or(follow);
        let to = self.to.unwrap_or(follow);
        let t = self.progress.clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]
    }
}

impl CutsceneRuntime {
    /// What this cutscene is showing, from where it is. See
    /// [`CutscenePresentation`].
    ///
    /// A finished runtime or an out-of-range beat index has no presentation.
    pub fn presentation(&self) -> CutscenePresentation {
        if self.finished || self.skipping {
            return CutscenePresentation::default();
        }
        let Some(beat) = self.script.beats.get(self.beat_index) else {
            return CutscenePresentation::default();
        };
        // ⭐⛤ THE SCREEN DOES NOT UN-FADE BECAUSE THE BEAT ENDED. A fade DOWN
        // followed by a line of dialogue used to go black, advance, and snap
        // clear again — `fade_alpha` was `0.0` on every non-Fade arm, so the
        // primitive worked in exactly the direction the shipped scripts happen
        // to use and nowhere else. The standing value is the last fade's
        // TARGET, which keeps the projection a pure function of
        // `(script, beat_index, elapsed)`.
        let standing = self.standing_fade();
        let camera = self.camera_with(|_| None);
        let shown = match beat {
            CutsceneBeat::Dialogue { speaker, text, speaker_character_id, .. } => CutscenePresentation {
                dialogue: Some((speaker.clone(), text.clone())),
                speaker_character_id: speaker_character_id.clone(),
                fade_alpha: standing,
                ..Default::default()
            },
            CutsceneBeat::Banner { text, seconds } => CutscenePresentation {
                banner: Some((text.clone(), (seconds - self.elapsed).max(0.0))),
                fade_alpha: standing,
                ..Default::default()
            },
            CutsceneBeat::CameraPan { .. } | CutsceneBeat::CameraTrack { .. } | CutsceneBeat::CameraRelease { .. } => CutscenePresentation {
                fade_alpha: standing,
                ..Default::default()
            },
            CutsceneBeat::DisplayPower { on, seconds } => {
                let t = if *seconds > 0.0 { (self.elapsed / seconds).clamp(0.0, 1.0) } else { 1.0 };
                CutscenePresentation {
                    fade_alpha: if *on { 1.0 - t } else { t },
                    display_power: Some((*on, t)),
                    ..Default::default()
                }
            }
            CutsceneBeat::Fade {
                from_alpha,
                to_alpha,
                seconds,
            } => CutscenePresentation {
                // A zero-length fade is a cut, not a division by zero.
                fade_alpha: {
                    let t = if *seconds > 0.0 {
                        (self.elapsed / seconds).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    (from_alpha + (to_alpha - from_alpha) * t).clamp(0.0, 1.0)
                },
                ..Default::default()
            },
            // A wait or a flag write shows nothing — and says so, rather than
            // leaving the previous beat's picture up. The fade is not a
            // picture a beat puts up; it is the state of the screen.
            CutsceneBeat::Wait { .. }
            | CutsceneBeat::SetFlag { .. }
            | CutsceneBeat::Fall { .. }
            | CutsceneBeat::Command { .. }
            | CutsceneBeat::Fail { .. }
            | CutsceneBeat::WaitFor { .. }
            | CutsceneBeat::WaitUntil { .. }
            | CutsceneBeat::AllowDamage { .. }
            | CutsceneBeat::BeforeFact { .. }
            | CutsceneBeat::Sound { .. }
            | CutsceneBeat::Say { .. }
            | CutsceneBeat::Branch { .. }
            | CutsceneBeat::Attempt { .. } => CutscenePresentation {
                fade_alpha: standing,
                ..Default::default()
            },
        };
        CutscenePresentation { camera, ..shown }
    }

    /// Where the camera points now: the current pan or release in progress,
    /// else the target the last one before this beat left standing. Like
    /// [`Self::standing_fade`], a pure function of where the cutscene is.
    pub fn camera_with(&self, target_of: impl Fn(&[String]) -> Option<[f32; 2]>) -> Option<CutsceneCamera> {
        let standing = |before: usize| {
            self.script.beats.get(..before).unwrap_or_default().iter().rev().find_map(|beat| match beat {
                CutsceneBeat::CameraPan { target, .. } => Some(Some(*target)),
                CutsceneBeat::CameraTrack { roles, .. } => Some(target_of(roles)),
                CutsceneBeat::CameraRelease { .. } => Some(None),
                _ => None,
            })
        };
        let from = standing(self.beat_index).flatten();
        // The zoom of the camera beat that stands: the current one, else the
        // last before it.
        let zoom = self.script.beats.get(..=self.beat_index).unwrap_or_default().iter().rev().find_map(|beat| match beat {
            CutsceneBeat::CameraPan { zoom, .. } => Some(*zoom),
            CutsceneBeat::CameraTrack { .. } | CutsceneBeat::CameraRelease { .. } => Some(None),
            _ => None,
        }).flatten();
        let progress = |seconds: f32| if seconds > 0.0 { (self.elapsed / seconds).clamp(0.0, 1.0) } else { 1.0 };
        let camera = match self.script.beats.get(self.beat_index)? {
            CutsceneBeat::CameraPan { target, seconds, .. } => {
                CutsceneCamera { from, to: Some(*target), progress: progress(*seconds), zoom }
            }
            CutsceneBeat::CameraTrack { roles, seconds } => {
                CutsceneCamera { from, to: target_of(roles), progress: progress(*seconds), zoom }
            }
            CutsceneBeat::CameraRelease { seconds } => CutsceneCamera { from, to: None, progress: progress(*seconds), zoom },
            _ => CutsceneCamera { from, to: from, progress: 1.0, zoom },
        };
        (camera.from.is_some() || camera.to.is_some()).then_some(camera)
    }

    /// The alpha the screen is already holding when the current beat starts:
    /// the TARGET of the most recent fade before it, or clear if there is none.
    ///
    /// ⛔ IT STOPS AT THE END OF THE CUTSCENE, DELIBERATELY. `presentation()`
    /// answers `default()` once `finished`, so a script ending on a fade to
    /// black clears rather than leaving an opaque sheet over a game nobody can
    /// see through — there is no owner for that sheet after the runtime is
    /// gone, and a cutscene is not a way to turn the screen off. A script that
    /// wants to hand black to whatever comes next needs that thing to own it.
    fn standing_fade(&self) -> f32 {
        self.script
            .beats
            .get(..self.beat_index)
            .unwrap_or_default()
            .iter()
            .rev()
            .find_map(|beat| match beat {
                CutsceneBeat::DisplayPower { on, .. } => Some(if *on { 0.0 } else { 1.0 }),
                CutsceneBeat::Fade { to_alpha, .. } => Some(to_alpha.clamp(0.0, 1.0)),
                _ => None,
            })
            .unwrap_or(0.0)
    }
}

/// Visit every declared beat, including beats inside an admission guard.
pub fn authored_beats(beats: &[CutsceneBeat]) -> Vec<&CutsceneBeat> {
    let mut result = Vec::new();
    fn add<'a>(beats: &'a [CutsceneBeat], result: &mut Vec<&'a CutsceneBeat>) {
        for beat in beats {
            result.push(beat);
            match beat {
                CutsceneBeat::BeforeFact { beats, .. } => add(beats, result),
                CutsceneBeat::Branch { then, otherwise, .. } | CutsceneBeat::Attempt { then, otherwise, .. } => {
                    add(then, result);
                    add(otherwise, result);
                }
                _ => {}
            }
        }
    }
    add(beats, &mut result);
    result
}

fn admit_beats(beats: Vec<CutsceneBeat>, flag_set: &impl Fn(&str) -> bool, admitted: &mut Vec<CutsceneBeat>) {
    for beat in beats {
        match beat {
            CutsceneBeat::BeforeFact { flag, beats } if !flag_set(&flag) => admit_beats(beats, flag_set, admitted),
            CutsceneBeat::BeforeFact { .. } => {}
            beat => admitted.push(beat),
        }
    }
}

impl CutsceneBeat {
    pub fn condition(&self) -> Option<(&str, Option<f32>)> {
        match self {
            Self::WaitFor { condition, seconds_at_most } => Some((condition, Some(*seconds_at_most))),
            Self::WaitUntil { condition } => Some((condition, None)),
            // Answered on the tick the scene reaches it, as a wait's is.
            Self::Branch { condition, .. } => Some((condition, Some(0.0))),
            _ => None,
        }
    }

    /// What this beat does to the world, apart from what it shows: the event
    /// the caller applies. `None` for a beat that only shows something.
    pub fn consequence(&self) -> Option<CutsceneEvent> {
        match self {
            Self::SetFlag { id, on } => Some(CutsceneEvent::FlagWritten { id: id.clone(), on: *on }),
            Self::Fall { character } => Some(CutsceneEvent::CharacterFell { character: character.clone() }),
            Self::Sound { cue, at } => Some(CutsceneEvent::SoundAsked { cue: cue.clone(), at: *at }),
            Self::Say { role, text, .. } => Some(CutsceneEvent::Said { role: role.clone(), text: text.clone() }),
            _ => None,
        }
    }

    /// Whether the beat self-times (the runtime auto-advances after
    /// `seconds`) or whether it waits for a player dismiss
    /// (Dialogue / Fade-to-1.0 — currently only Dialogue).
    pub fn auto_advances(&self) -> bool {
        !matches!(self, Self::Dialogue { .. })
    }
}

/// Who plays one of a script's roles (SS7). The runtime binds the role to one
/// live body when the scene starts, and the scene's calls name it `@role`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoleCast {
    /// The one live body of this character in the scene's room (in the
    /// world, for a scene of the whole world). None, or more than one, leaves
    /// the role unbound and every call naming it refused.
    Character(String),
    /// The body of this placement.
    Placement(String),
    /// The live body of this character in the scene's room with the lowest
    /// stable identity: one of a group (the first raider of three). It is
    /// bound when the scene first finds such a body, so the group can arrive
    /// after the scene starts, and it is never bound to another body after.
    FirstOf(String),
    /// The physical object the body of `role` holds, when it holds one of
    /// `item` (an item id: `bomb`). Bound when the scene first finds it in
    /// that hand, and never bound again: the role keeps naming that object
    /// after the hand throws it, until it ends. A scene names a drawn bomb
    /// this way, so the story asks about that bomb and no other.
    HeldBy { role: String, item: String },
}

impl RoleCast {
    /// The cast binds after the scene starts, when it is first found.
    pub fn binds_late(&self) -> bool {
        matches!(self, Self::FirstOf(_) | Self::HeldBy { .. })
    }
}

/// A complete cutscene: ordered beats + an id + an optional "seen"
/// flag. Sandbox systems can skip a cutscene that's already been
/// played by checking `AmbitionGameSaveData::flag(seen_flag)`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "SceneSource")]
pub struct CutsceneScript {
    pub id: String,
    pub beats: Vec<CutsceneBeat>,
    /// Optional save flag that records whether this cutscene has been
    /// seen. When set, the runtime should refuse to play if the flag
    /// is already on.
    pub seen_flag: Option<String>,
    /// A condition line (`actor.count_is npc_lab_raider 1`): the script
    /// starts on a tick the condition holds and it is unseen. With no
    /// [`starts_in`](Self::starts_in) it plays for the whole world and needs a
    /// seen flag, so it plays once. Read by the trigger, not by playback, so
    /// the rollback encoding of a playing script does not carry it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_when: Option<String>,
    /// The rooms (level ids) the script starts itself in. In each live room
    /// of these, with no scene playing there, its roles are cast in that room
    /// and `starts_when` is asked about them (`actor.beaten @brute`): when it
    /// holds, the script plays for that room. A role it names that the room
    /// cannot cast keeps it from holding. A room's script may go without a
    /// seen flag: it starts again whenever its condition holds again and the
    /// room is free. Read by the trigger only, like `starts_when`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starts_in: Vec<String>,
    /// The roles its calls name as `@role`, and who plays each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<(String, RoleCast)>,
    /// Whom the scene holds while it plays ([`SceneHold`]): every body in its
    /// room (the default), or only its cast.
    #[serde(default, skip_serializing_if = "SceneHold::is_room")]
    pub holds: SceneHold,
    /// The roles whose bound object a player may not take while the scene
    /// plays (the charge a raider draws to blow a door): only an errand
    /// takes it. The reservation lifts when the scene ends. Read from the
    /// library by the reservation, like `starts_when`, so the rollback
    /// encoding of a playing script does not carry it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reserves: Vec<String>,
}

/// Whom a playing scene holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneHold {
    /// Every body in its room waits while it plays, and a player can skip it.
    #[default]
    Room,
    /// Only its cast: the room plays on around it, nobody skips it, and it
    /// says nothing a player must answer (no `Dialogue`). A boss that flees
    /// mid-fight while the player keeps moving.
    Cast,
}

/// Expand the entrance before the game checks the roles and beats.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entrance {
    role: String,
    title: String,
    cry: String,
    #[serde(default)]
    lead_in: Vec<CutsceneBeat>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneSource {
    #[serde(default)]
    id: String,
    #[serde(default)]
    entrance: Option<Entrance>,
    /// The scenes of each visit of a series are written out from this, in place
    /// of `beats` ([`callers`]).
    #[serde(default)]
    callers: Option<callers::Callers>,
    #[serde(default)]
    beats: Vec<CutsceneBeat>,
    #[serde(default)]
    seen_flag: Option<String>,
    #[serde(default)]
    starts_when: Option<String>,
    #[serde(default)]
    starts_in: Vec<String>,
    #[serde(default)]
    roles: Vec<(String, RoleCast)>,
    #[serde(default)]
    holds: SceneHold,
    #[serde(default)]
    reserves: Vec<String>,
}

impl TryFrom<SceneSource> for CutsceneScript {
    type Error = String;

    fn try_from(source: SceneSource) -> Result<Self, String> {
        let SceneSource { id, entrance, callers, mut beats, seen_flag, starts_when, starts_in, roles, holds, reserves } = source;
        if id.trim().is_empty() {
            return Err("a scene needs an id".into());
        }
        if callers.is_some() {
            return Err(format!("{id}: `callers` is a row of a cutscene file, and not one scene"));
        }
        if let Some(Entrance { role, title, cry, mut lead_in }) = entrance {
            if !roles.iter().any(|(name, _)| name == &role) || title.trim().is_empty() || cry.trim().is_empty() {
                return Err(format!("scene {id} needs a declared role, title and cry for its entrance"));
            }
            lead_in.extend([
                CutsceneBeat::CameraTrack { roles: vec![role], seconds: 0.32 },
                CutsceneBeat::Sound { cue: cry, at: None },
                CutsceneBeat::Banner { text: title, seconds: 1.15 },
                CutsceneBeat::CameraRelease { seconds: 0.3 },
            ]);
            lead_in.append(&mut beats);
            beats = lead_in;
        }
        Ok(Self { id, beats, seen_flag, starts_when, starts_in, roles, holds, reserves })
    }
}

/// One row of a cutscene file: a scene, or a series of callers and all its scenes.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "SceneSource")]
pub struct AuthoredRow(pub Vec<CutsceneScript>);

impl TryFrom<SceneSource> for AuthoredRow {
    type Error = String;

    fn try_from(mut source: SceneSource) -> Result<Self, String> {
        let Some(series) = source.callers.take() else {
            return CutsceneScript::try_from(source).map(|scene| Self(vec![scene]));
        };
        let extra = !source.beats.is_empty() || source.entrance.is_some() || source.seen_flag.is_some()
            || source.starts_when.is_some() || !source.roles.is_empty() || !source.reserves.is_empty();
        if source.id.trim().is_empty() || extra {
            return Err(format!("{:?}: a `callers` row has an id, `starts_in` and `callers`, and no more", source.id));
        }
        series.scenes(&source.id, &source.starts_in).map(Self)
    }
}

impl CutsceneScript {
    /// Whether the script holds no one: only its cast, and it has none. As
    /// a scene of the whole world it only records and sends (two characters
    /// meet off screen and set out): it plays beside every other scene, and
    /// no scene waits for it.
    pub fn holds_no_one(&self) -> bool {
        self.holds == SceneHold::Cast && self.roles.is_empty()
    }
}

impl SceneHold {
    pub fn is_room(&self) -> bool {
        *self == Self::Room
    }
}

impl CutsceneScript {
    pub fn admit(mut self, flag_set: impl Fn(&str) -> bool) -> Self {
        admit_beats(std::mem::take(&mut self.beats), &flag_set, &mut self.beats);
        self
    }

    /// The roles a required wait names: each `@role` in a `WaitUntil`
    /// condition, at any depth. Such a wait can be answered only about a
    /// bound role, so a run that could not cast one would wait forever.
    pub fn roles_required_by_waits(&self) -> Vec<&str> {
        let mut roles: Vec<&str> = Vec::new();
        for beat in authored_beats(&self.beats) {
            if let CutsceneBeat::WaitUntil { condition } = beat {
                for role in condition.split_whitespace().filter_map(|word| word.strip_prefix('@')) {
                    if !roles.contains(&role) {
                        roles.push(role);
                    }
                }
            }
        }
        roles
    }

    /// The roles cast when a run starts ([`RoleCast::binds_late`] is false)
    /// that a required wait names and `bound` lacks. A run missing one is
    /// refused at its start: no later tick can cast it.
    pub fn uncast_required_roles<'a>(&'a self, bound: &[(String, String)]) -> Vec<&'a str> {
        let required = self.roles_required_by_waits();
        self.roles
            .iter()
            .filter(|(role, cast)| !cast.binds_late() && required.contains(&role.as_str()))
            .filter(|(role, _)| !bound.iter().any(|(name, _)| name == role))
            .map(|(role, _)| role.as_str())
            .collect()
    }

    pub fn new(id: impl Into<String>, beats: Vec<CutsceneBeat>) -> Self {
        Self {
            id: id.into(),
            beats,
            seen_flag: None,
            starts_when: None,
            starts_in: Vec::new(),
            roles: Vec::new(),
            holds: SceneHold::Room,
            reserves: Vec::new(),
        }
    }

    pub fn with_seen_flag(mut self, flag: impl Into<String>) -> Self {
        self.seen_flag = Some(flag.into());
        self
    }

    /// A scene composed at run time (a script's `play_cutscene` with a
    /// `scene`): its RON text, read as a script with the id `id`. The text
    /// gives `beats` and may give `roles` and `seen_flag`; any `id` it gives
    /// is replaced. It is refused if it does not read, if it has no beats,
    /// if a beat is malformed ([`beat_problem`]), or if it gives
    /// `starts_when` (a composed scene starts when it is asked for).
    pub fn composed(id: &str, ron_text: &str) -> Result<Self, String> {
        let mut source: SceneSource = ron::from_str(ron_text).map_err(|e| format!("the scene does not read: {e}"))?;
        source.id = id.to_owned();
        let read = Self::try_from(source)?;
        if read.starts_when.is_some() || !read.starts_in.is_empty() {
            return Err("a composed scene starts when it is asked for; it takes no starts_when or starts_in".into());
        }
        if read.beats.is_empty() {
            return Err("the scene has no beats".into());
        }
        if let Some((index, problem)) = authored_beats(&read.beats)
            .into_iter()
            .enumerate()
            .find_map(|(index, beat)| beat_problem(beat).map(|problem| (index, problem)))
        {
            return Err(format!("beat {index}: {problem}"));
        }
        Ok(read)
    }
}

/// What is wrong with one beat that its type allows, if anything.
pub fn beat_problem(beat: &CutsceneBeat) -> Option<String> {
    let duration = |seconds: f32| {
        (!seconds.is_finite() || seconds < 0.0)
            .then(|| format!("the duration {seconds} is negative or not finite"))
    };
    match beat {
        CutsceneBeat::Wait { seconds }
        | CutsceneBeat::DisplayPower { seconds, .. }
        | CutsceneBeat::Banner { seconds, .. }
        | CutsceneBeat::CameraRelease { seconds } => duration(*seconds),
        CutsceneBeat::CameraPan { seconds, zoom, .. } => duration(*seconds).or_else(|| {
            zoom.filter(|zoom| !(zoom.is_finite() && *zoom > 0.0))
                .map(|zoom| format!("the zoom {zoom} is not finite and above zero"))
        }),
        CutsceneBeat::WaitFor { condition, seconds_at_most } => duration(*seconds_at_most)
            .or_else(|| condition.trim().is_empty().then(|| "the condition line is empty".to_string())),
        CutsceneBeat::WaitUntil { condition } => condition.trim().is_empty().then(|| "the condition line is empty".to_string()),
        CutsceneBeat::AllowDamage { role, minimum_health } =>
            (role.trim().is_empty() || minimum_health.is_some_and(|health| health < 1))
                .then(|| "the damage permission needs a role and a positive health floor".to_string()),
        CutsceneBeat::CameraTrack { roles, seconds } => duration(*seconds)
            .or_else(|| roles.is_empty().then(|| "the camera has no subject".to_string())),
        CutsceneBeat::BeforeFact { flag, beats } => (flag.trim().is_empty() || beats.is_empty())
            .then(|| "the guarded section needs a flag and beats".to_string()),
        CutsceneBeat::Command { line } => line.trim().is_empty().then(|| "the command line is empty".to_string()),
        CutsceneBeat::Fail { reason } => reason.trim().is_empty().then(|| "the failure gives no reason".to_string()),
        CutsceneBeat::Say { role, text, .. } => (role.trim().is_empty() || text.trim().is_empty())
            .then(|| "a line said needs a role and words".to_string()),
        CutsceneBeat::Sound { cue, at } => (cue.trim().is_empty() || at.is_some_and(|at| at.iter().any(|v| !v.is_finite())))
            .then(|| "the sound needs a cue and a finite point".to_string()),
        CutsceneBeat::Branch { condition, .. } =>
            condition.trim().is_empty().then(|| "the branch's condition line is empty".to_string()),
        CutsceneBeat::Attempt { line, seconds_at_most, .. } => duration(*seconds_at_most)
            .or_else(|| line.trim().is_empty().then(|| "the attempt's command line is empty".to_string())),
        CutsceneBeat::Fade {
            from_alpha,
            to_alpha,
            seconds,
        } => duration(*seconds).or_else(|| {
            [from_alpha, to_alpha]
                .iter()
                .any(|alpha| !(0.0..=1.0).contains(*alpha))
                .then(|| format!("the alphas {from_alpha} -> {to_alpha} are not in 0..=1"))
        }),
        CutsceneBeat::SetFlag { id, .. } => {
            id.trim().is_empty().then(|| "the flag id is empty".to_string())
        }
        CutsceneBeat::Fall { character } => {
            character.trim().is_empty().then(|| "the character id is empty".to_string())
        }
        CutsceneBeat::Dialogue { .. } => None,
    }
}


/// Live cutscene playback. Drains beats in order; `tick` advances the
/// timer for auto-advancing beats and surfaces side-effects for the
/// caller to apply (set flags, banners, dialogue lines).
#[derive(Clone, Debug, PartialEq)]
pub struct CutsceneRuntime {
    pub settings: CutsceneSettings,
    /// Shared, not owned: the rollback log of a room's cutscene
    /// ([`CutscenesInRooms`]) keeps a state for each tick it changes. A
    /// `Branch` beat replaces itself with the beats it chose, so it copies
    /// the script once (`Arc::make_mut`) and the log keeps both.
    pub script: std::sync::Arc<CutsceneScript>,
    pub beat_index: usize,
    /// Seconds elapsed within the current beat.
    pub elapsed: f32,
    /// True after the last beat finishes. Caller drops the runtime.
    pub finished: bool,
    /// The presentation was skipped (SS8): no picture, no hold on the
    /// players, and every beat passes at once except a `WaitFor`, which
    /// still waits for its answer or its longest hold. The scene's gameplay
    /// work keeps its order and its dependencies.
    pub skipping: bool,
    /// The request the current `Attempt` or `Command` beat was asked under,
    /// while it waits for its answer; `None` before it is asked. The playback
    /// asks it and reads its answer ([`Self::attempt_to_ask`],
    /// [`Self::settle_attempt`], [`Self::settle_command`]).
    pub attempt: Option<u32>,
}

impl CutsceneRuntime {
    pub fn new(mut script: CutsceneScript) -> Self {
        // The library owns the trigger and the reservations. A new run must
        // compare equal to the same script in a restored room log.
        script.starts_when = None;
        script.starts_in = Vec::new();
        script.reserves = Vec::new();
        Self {
            settings: CutsceneSettings::default(),
            script: std::sync::Arc::new(script),
            beat_index: 0,
            elapsed: 0.0,
            finished: false,
            skipping: false,
            attempt: None,
        }
    }

    /// The line of the current `Attempt` or `Command` beat, when it is not
    /// asked yet.
    pub fn attempt_to_ask(&self) -> Option<&str> {
        match self.current_beat() {
            Some(CutsceneBeat::Attempt { line, .. } | CutsceneBeat::Command { line })
                if self.attempt.is_none() && !self.finished => Some(line),
            _ => None,
        }
    }

    /// The current `Attempt` or `Command` beat was asked under `request`.
    pub fn asked(&mut self, request: u32) {
        if matches!(self.current_beat(), Some(CutsceneBeat::Attempt { .. } | CutsceneBeat::Command { .. })) {
            self.attempt = Some(request);
        }
    }

    /// Is the current beat a `Command` (asked or not)?
    pub fn at_command(&self) -> bool {
        !self.finished && matches!(self.current_beat(), Some(CutsceneBeat::Command { .. }))
    }

    /// The current `Command` beat's first answer came, between ticks.
    /// Accepted, the next tick enters the beat after it (or completes the
    /// scene, at its end). Refused, the beat becomes a [`CutsceneBeat::Fail`]
    /// naming why, and the next tick fails the run.
    pub fn settle_command(&mut self, answer: Result<(), String>) {
        let Some(CutsceneBeat::Command { line }) = self.current_beat().filter(|_| !self.finished).cloned() else {
            return;
        };
        self.elapsed = 0.0;
        self.attempt = None;
        match answer {
            Ok(()) => self.beat_index += 1,
            Err(why) => {
                let script = std::sync::Arc::make_mut(&mut self.script);
                script.beats[self.beat_index] =
                    CutsceneBeat::Fail { reason: format!("the required command `{line}` was refused: {why}") };
            }
        }
    }

    /// The request of the current `Attempt` beat when it ran out unanswered
    /// and cancels its work ([`AttemptLate::Cancel`]): the playback cancels
    /// it, then settles the beat.
    pub fn attempt_to_cancel(&self) -> Option<u32> {
        match self.current_beat() {
            Some(CutsceneBeat::Attempt { seconds_at_most, if_late: AttemptLate::Cancel, .. })
                if self.elapsed >= *seconds_at_most && !self.finished =>
            {
                self.attempt
            }
            _ => None,
        }
    }

    /// The current `Attempt` beat's answer came, between ticks: its `then`
    /// beats play next when it `succeeded`, else its `otherwise` beats. The
    /// next tick enters the first of them, or completes the scene when the
    /// choice was its last beat.
    pub fn settle_attempt(&mut self, succeeded: bool) {
        if matches!(self.current_beat(), Some(CutsceneBeat::Attempt { .. })) {
            self.splice_choice(succeeded);
        }
    }

    /// Skip the presentation (SS8). A skip ends the show, not the story: the
    /// rest of the script still runs in order on the following ticks, its
    /// `WaitFor` beats still waiting on what they wait for, so a command is
    /// never asked before the arrival, spawn or departure it depends on. The
    /// scene completes (and is marked seen) when its last beat passes.
    pub fn begin_skip(&mut self) {
        if !self.finished {
            self.skipping = true;
        }
    }

    pub fn current_beat(&self) -> Option<&CutsceneBeat> {
        self.script.beats.get(self.beat_index)
    }

    /// Drive the cutscene forward by `dt`. Returns the events the
    /// caller should react to *this tick* (newly entered beats, flag
    /// toggles, completion). A `WaitFor` beat waits out its longest hold:
    /// [`Self::tick_asking`] answers its condition.
    pub fn tick(&mut self, dt: f32, advance_dialogue: bool) -> Vec<CutsceneEvent> {
        self.tick_asking(dt, advance_dialogue, |_| false)
    }

    /// [`Self::tick`], with `holds(condition)` answering a `WaitFor` beat's
    /// condition line this tick.
    pub fn tick_asking(&mut self, dt: f32, advance_dialogue: bool, holds: impl Fn(&str) -> bool) -> Vec<CutsceneEvent> {
        let mut out = Vec::new();
        if self.finished {
            return out;
        }
        if self.script.beats.is_empty() {
            self.finished = true;
            out.push(CutsceneEvent::Completed);
            return out;
        }
        let dt = dt.max(0.0);
        if self.skipping {
            return self.tick_skipped(dt, holds);
        }
        // First-frame entry into a beat: emit `BeatEntered`.
        if self.elapsed == 0.0 {
            if let Some(beat) = self.script.beats.get(self.beat_index).cloned() {
                out.extend(beat.consequence());
                out.push(CutsceneEvent::BeatEntered {
                    index: self.beat_index,
                    beat,
                });
            }
        }
        // Past the last beat without having completed: an attempt settled
        // between ticks chose no beats at the end of the scene.
        let Some(beat) = self.script.beats.get(self.beat_index).cloned() else {
            self.finished = true;
            out.push(CutsceneEvent::Completed);
            return out;
        };
        let want_advance = match &beat {
            CutsceneBeat::Wait { seconds } => {
                self.elapsed += dt;
                self.elapsed >= *seconds
            }
            CutsceneBeat::Dialogue { .. } => {
                self.elapsed += dt;
                advance_dialogue
            },
            CutsceneBeat::CameraPan { seconds, .. }
            | CutsceneBeat::CameraTrack { seconds, .. }
            | CutsceneBeat::CameraRelease { seconds }
            | CutsceneBeat::DisplayPower { seconds, .. }
            | CutsceneBeat::Fade { seconds, .. } => {
                self.elapsed += dt;
                self.elapsed >= *seconds
            }
            // Held until its first answer, settled between ticks
            // (`settle_command`).
            CutsceneBeat::Command { .. } => {
                self.elapsed += dt;
                return out;
            }
            CutsceneBeat::Fail { reason } => {
                self.finished = true;
                out.push(CutsceneEvent::Failed { reason: reason.clone() });
                return out;
            }
            CutsceneBeat::SetFlag { .. }
            | CutsceneBeat::Fall { .. }
            | CutsceneBeat::Sound { .. }
            | CutsceneBeat::Say { .. }
            | CutsceneBeat::AllowDamage { .. }
            | CutsceneBeat::BeforeFact { .. } => true,
            CutsceneBeat::Branch { condition, .. } => {
                if self.take_branch(holds(&condition)) {
                    out.push(CutsceneEvent::Completed);
                }
                return out;
            }
            CutsceneBeat::WaitUntil { condition } => holds(condition),
            CutsceneBeat::WaitFor { condition, seconds_at_most } => {
                self.elapsed += dt;
                holds(condition) || self.elapsed >= *seconds_at_most
            }
            // Its answer is settled before the tick (`settle_attempt`); here
            // it only runs out.
            // One that cancels its work when it runs out waits for the
            // playback to cancel it (`attempt_to_cancel`).
            CutsceneBeat::Attempt { seconds_at_most, if_late, .. } => {
                self.elapsed += dt;
                if self.elapsed >= *seconds_at_most && *if_late == AttemptLate::Abandon && self.take_branch(false) {
                    out.push(CutsceneEvent::Completed);
                }
                return out;
            }
            CutsceneBeat::Banner { seconds, .. } => {
                self.elapsed += dt;
                self.elapsed >= *seconds
            }
        };
        if want_advance {
            self.beat_index += 1;
            self.elapsed = 0.0;
            if self.beat_index >= self.script.beats.len() {
                self.finished = true;
                out.push(CutsceneEvent::Completed);
            }
        }
        out
    }

    /// Use a condition answer only for the beat that had it at tick start.
    /// This lets earlier commands apply before the next condition is read.
    fn tick_skipped(&mut self, dt: f32, holds: impl Fn(&str) -> bool) -> Vec<CutsceneEvent> {
        let answered_beat = self.beat_index;
        let mut out = Vec::new();
        // The answer was asked for the beat that stood here at tick start;
        // a branch it decides puts other beats in that place.
        let mut answered = false;
        while let Some(beat) = self.script.beats.get(self.beat_index).cloned() {
            if let CutsceneBeat::Branch { condition, .. } = &beat {
                if self.beat_index != answered_beat || answered {
                    return out;
                }
                answered = true;
                if self.take_branch(holds(condition)) {
                    out.push(CutsceneEvent::Completed);
                    return out;
                }
                continue;
            }
            // A command is asked and answered between ticks: the skip waits
            // for its answer, which moves the cursor past it or fails it.
            if matches!(beat, CutsceneBeat::Command { .. }) {
                return out;
            }
            if let CutsceneBeat::Fail { reason } = beat {
                self.finished = true;
                out.push(CutsceneEvent::Failed { reason });
                return out;
            }
            // An attempt is asked between ticks: one the skip reaches waits
            // for the next tick, and one asked before runs out here.
            if let CutsceneBeat::Attempt { seconds_at_most, if_late, .. } = &beat {
                if self.beat_index != answered_beat || answered || self.attempt.is_none() {
                    return out;
                }
                answered = true;
                self.elapsed += dt;
                if self.elapsed < *seconds_at_most || *if_late == AttemptLate::Cancel {
                    return out;
                }
                if self.take_branch(false) {
                    out.push(CutsceneEvent::Completed);
                    return out;
                }
                continue;
            }
            if let Some((condition, timeout)) = beat.condition() {
                if self.beat_index != answered_beat || answered {
                    return out;
                }
                self.elapsed += dt;
                if !(holds(condition) || timeout.is_some_and(|seconds| self.elapsed >= seconds)) {
                    return out;
                }
            } else {
                // A skip shows nothing, so it plays no sound and says nothing.
                if !matches!(beat, CutsceneBeat::Sound { .. } | CutsceneBeat::Say { .. }) {
                    out.extend(beat.consequence());
                }
                out.push(CutsceneEvent::BeatEntered { index: self.beat_index, beat });
            }
            self.beat_index += 1;
            self.elapsed = 0.0;
        }
        self.finished = true;
        out.push(CutsceneEvent::Completed);
        out
    }

    /// Replace the branch at the cursor with the beats it chose. True when
    /// that ends the scene (it chose no beats and was the last).
    fn take_branch(&mut self, holds: bool) -> bool {
        self.splice_choice(holds);
        self.finished = self.beat_index >= self.script.beats.len();
        self.finished
    }

    /// Replace the branch or attempt at the cursor with the beats it chose.
    fn splice_choice(&mut self, holds: bool) {
        let script = std::sync::Arc::make_mut(&mut self.script);
        let (CutsceneBeat::Branch { then, otherwise, .. } | CutsceneBeat::Attempt { then, otherwise, .. }) =
            script.beats.remove(self.beat_index)
        else {
            unreachable!("take_branch is called at a branch or an attempt");
        };
        let chosen = if holds { then } else { otherwise };
        script.beats.splice(self.beat_index..self.beat_index, chosen);
        self.elapsed = 0.0;
        self.attempt = None;
    }
}

/// Side effects emitted while a cutscene plays.
#[derive(Clone, Debug, PartialEq)]
pub enum CutsceneEvent {
    BeatEntered { index: usize, beat: CutsceneBeat },
    FlagWritten { id: String, on: bool },
    /// A `Fall` beat: the character falls in the cutscene's room.
    CharacterFell { character: String },
    /// A `Fail` beat (or a refused `Command`): the run ends failed. Its
    /// owner logs `reason`, writes no seen flag, and remembers the failure in
    /// the scene's room instance. Never followed by `Completed`.
    Failed { reason: String },
    /// A `Sound` beat: play the cue, everywhere or at a point of the room.
    SoundAsked { cue: String, at: Option<[f32; 2]> },
    /// A `Say` beat: the body bound to `role` says `text` in a bubble.
    Said { role: String, text: String },
    Completed,
}

// ---------------------------------------------------------------------------
// Live playback state (Bevy Resources). The format + stepper above are bevy-free;
// these are the running-cutscene state the presentation player mutates each frame
// and gameplay/HUD systems read. Kept here so the cutscene runtime is one crate.

/// One playing cutscene: its playback, the room it plays for, and the skip
/// its answering seat is holding.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayingCutscene {
    /// Admission number in the room. Zero is a direct start outside the queue.
    pub run: u32,
    /// Authoritative while the cutscene plays.
    pub runtime: CutsceneRuntime,
    /// The current picture, republished each tick from `runtime`.
    pub presentation: CutscenePresentation,
    /// The live room the cutscene plays for, by its ordinal
    /// (`LiveRoomInstance::ordinal`), when a room's entry started it; `None`
    /// for a cutscene of the whole world. A room's cutscene holds the players
    /// in that room and not the others (ISL-1b).
    pub room: Option<u32>,
    /// Its roles, each bound to one identity (the `SimId` text the runtime
    /// minted): when it started, or, for a late cast ([`RoleCast::binds_late`]),
    /// when the scene first found it. Rollback state: a rewind keeps the
    /// bodies and objects the scene bound.
    pub roles: Vec<(String, String)>,
    /// How long the answering seat has held cancel over this cutscene, in
    /// SIMULATION seconds. The skip fires when it reaches
    /// [`CutsceneSettings::skip_hold_seconds`]; the overlay draws its progress.
    ///
    /// ⛔ ROLLBACK STATE. The hold is read from the seat's
    /// `ControlFrame::cancel_held` inside the timeline, so a rewind puts it
    /// back with the cutscene it belongs to; it ends with its cutscene.
    pub skip_hold: f32,
}

impl PlayingCutscene {
    /// `runtime` starting to play for `room`, its first beat's picture drawn
    /// before any tick, so a cutscene snapshotted the frame it starts is not
    /// blank.
    pub fn new(runtime: CutsceneRuntime, room: Option<u32>) -> Self {
        Self { run: 0, presentation: runtime.presentation(), runtime, room, roles: Vec::new(), skip_hold: 0.0 }
    }

    /// This cutscene with its roles bound.
    /// The identity `role` is bound to, if it is bound.
    pub fn role(&self, role: &str) -> Option<&str> {
        self.roles.iter().find(|(name, _)| name == role).map(|(_, id)| id.as_str())
    }

    pub fn with_roles(mut self, roles: Vec<(String, String)>) -> Self {
        self.roles = roles;
        self
    }

    /// Does this cutscene hold a body in the live room `room` (by its
    /// ordinal)? A cutscene of the whole world holds every body; a room's
    /// holds the bodies in its room, and a body whose room cannot be told.
    /// A scene of the whole world that holds no one
    /// ([`CutsceneScript::holds_no_one`]): it plays beside the others.
    pub fn plays_beside(&self) -> bool {
        self.room.is_none() && self.runtime.script.holds_no_one()
    }

    pub fn holds(&self, room: Option<u32>) -> bool {
        self.runtime.script.holds.is_room()
            && !self.runtime.skipping
            && (self.room.is_none() || room.is_none() || self.room == room)
    }

    /// The seat that answers this cutscene, out of `seats` (each seat with
    /// the live room of the body it drives): for a room's cutscene, the
    /// lowest seat in that room, so a seat in another room neither dismisses
    /// nor skips it (ISL-1b); otherwise, and when no seat is in the room,
    /// `primary`. The tick reads this seat's input and the dialogue box names
    /// this seat's controls, so the two agree on whose line it is.
    pub fn answering_seat<S: Ord>(&self, seats: impl IntoIterator<Item = (S, Option<u32>)>, primary: S) -> S {
        let Some(room) = self.room else {
            return primary;
        };
        seats
            .into_iter()
            .filter(|(_, at)| *at == Some(room))
            .map(|(seat, _)| seat)
            .min()
            .unwrap_or(primary)
    }

    /// The line this cutscene shows and waits on, with its speaker.
    pub fn line(&self) -> Option<(&str, &str)> {
        self.presentation.dialogue.as_ref().map(|(speaker, text)| (speaker.as_str(), text.as_str()))
    }

    /// The script's id.
    pub fn script_id(&self) -> &str {
        self.runtime.script.id.as_str()
    }

    /// Fraction of the way through the skip-hold window, for the overlay's
    /// bar; clamped to `[0, 1]`.
    pub fn skip_progress(&self) -> f32 {
        let window = self.runtime.settings.skip_hold_seconds;
        if window <= 0.0 {
            return if self.skip_hold > 0.0 { 1.0 } else { 0.0 };
        }
        (self.skip_hold / window).clamp(0.0, 1.0)
    }
}

/// The playing cutscenes (SIMULATION-ISLANDS N4): at most one per live room,
/// or one of the whole world, which plays alone. Each holds only its own
/// room's players, answers its own room's seat and ticks at its room's pace.
/// In room order, a cutscene of the whole world first.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct ActiveCutscene {
    playing: Vec<PlayingCutscene>,
    /// The runs that failed ([`CutsceneBeat::Fail`]), each in its live room
    /// instance (`None`: the whole world), with the tick it failed on. A
    /// scene does not start again where it failed: its trigger would retry it
    /// every tick its condition holds. Room ordinals are never reused, so a
    /// room built again is a new instance and plays it again. Rollback state
    /// with the playback, and a room's rewind takes back the failures dated
    /// after its save ([`Self::restore_room`]).
    failed: Vec<FailedRun>,
}

/// One failed run: its script, its live room (by ordinal; `None`: the whole
/// world) and the tick it failed on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedRun {
    pub script: String,
    pub room: Option<u32>,
    pub tick: u64,
}

impl ActiveCutscene {
    /// One cutscene playing: `runtime`, for `room`.
    pub fn playing(runtime: CutsceneRuntime, room: Option<u32>) -> Self {
        Self { playing: vec![PlayingCutscene::new(runtime, room)], failed: Vec::new() }
    }

    /// The run of `script` in `room` failed on `tick`.
    pub fn record_failure(&mut self, script: &str, room: Option<u32>, tick: u64) {
        if !self.failed_in(script, room) {
            self.failed.push(FailedRun { script: script.to_owned(), room, tick });
        }
    }

    /// Did a run of `script` fail in this live room instance (`None`: the
    /// whole world, this session)? Such a scene does not start there again.
    pub fn failed_in(&self, script: &str, room: Option<u32>) -> bool {
        self.failed.iter().any(|run| run.script == script && run.room == room)
    }

    /// The failed runs, oldest first.
    pub fn failures(&self) -> &[FailedRun] {
        &self.failed
    }

    /// Forget the failures of rooms that are no longer live (`live`: the
    /// ordinals of those that are). Such a room is never live again.
    pub fn forget_failures_outside(&mut self, live: &[u32]) {
        if self.failed.iter().any(|run| run.room.is_some_and(|room| !live.contains(&room))) {
            self.failed.retain(|run| run.room.is_none_or(|room| live.contains(&room)));
        }
    }

    /// Is a cutscene running?
    ///
    /// ⚠ THIS IS A STATE QUESTION, NOT A POLICY ONE. Input during a cutscene
    /// is decided where every other input claim is decided: the participant
    /// declares `CUTSCENE_CONTEXT` at `context_priority::CUTSCENE` on the
    /// shared `ParticipantContexts` seam, the same way dialogue declares
    /// `DIALOGUE_CONTEXT`. A cutscene answers whether it is playing; it does
    /// not get an opinion about the pad.
    pub fn is_playing(&self) -> bool {
        !self.playing.is_empty()
    }

    /// Does a playing cutscene hold a body in the live room `room` (by its
    /// ordinal)? See [`PlayingCutscene::holds`].
    pub fn holds(&self, room: Option<u32>) -> bool {
        self.playing.iter().any(|cutscene| cutscene.holds(room))
    }

    /// The cutscene that holds a body in `room`: the world's, or that room's.
    pub fn of_room(&self, room: Option<u32>) -> Option<&PlayingCutscene> {
        self.playing.iter().find(|cutscene| cutscene.holds(room))
    }

    /// Each playing cutscene, in room order.
    pub fn iter(&self) -> impl Iterator<Item = &PlayingCutscene> + '_ {
        self.playing.iter()
    }

    /// Each playing cutscene, mutably.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut PlayingCutscene> + '_ {
        self.playing.iter_mut()
    }

    /// Is the script `id` playing anywhere?
    pub fn plays(&self, id: &str) -> bool {
        self.playing.iter().any(|cutscene| cutscene.script_id() == id)
    }

    /// Is the script `id` playing for `room` (SS7)? The same script may play
    /// in two live rooms at once: each run binds its own roles and answers its
    /// own waits, so one room's run does not hold back the other's.
    pub fn plays_in(&self, id: &str, room: Option<u32>) -> bool {
        self.playing.iter().any(|cutscene| cutscene.script_id() == id && cutscene.room == room)
    }

    /// May a cutscene for `room` start now? A room's waits while its room or
    /// the whole world has one; the world's waits while any plays.
    /// A scene that plays beside the others ([`PlayingCutscene::plays_beside`])
    /// keeps no room from starting one.
    pub fn can_start(&self, room: Option<u32>) -> bool {
        let others = || self.playing.iter().filter(|cutscene| !cutscene.plays_beside());
        match room {
            None => others().next().is_none(),
            Some(_) => !others().any(|cutscene| cutscene.room.is_none() || cutscene.room == room),
        }
    }

    /// Start `cutscene`, in its place in room order.
    pub fn start(&mut self, cutscene: PlayingCutscene) {
        let at = self.playing.partition_point(|playing| playing.room <= cutscene.room);
        self.playing.insert(at, cutscene);
    }

    /// Keep only the cutscenes `keep` returns true for.
    pub fn retain(&mut self, keep: impl FnMut(&PlayingCutscene) -> bool) {
        self.playing.retain(keep);
    }

    /// Take every playing cutscene out, to tick them; [`Self::put`] puts the
    /// ones that go on back.
    pub fn take_all(&mut self) -> Vec<PlayingCutscene> {
        std::mem::take(&mut self.playing)
    }

    /// Put cutscenes back, in room order.
    pub fn put(&mut self, cutscenes: impl IntoIterator<Item = PlayingCutscene>) {
        for cutscene in cutscenes {
            self.start(cutscene);
        }
    }

    /// Put back the cutscene `room` (ordinal) had at `saved_at`: `state`, or
    /// none, and take back the room's failures dated after it.
    pub fn restore_room(&mut self, room: u32, state: Option<CutsceneState>, saved_at: u64) {
        self.failed.retain(|run| run.room != Some(room) || run.tick <= saved_at);
        self.playing.retain(|cutscene| cutscene.room != Some(room));
        if let Some(state) = state {
            self.start(state.playing());
        }
    }
}

/// What a room's rewind puts back of the room's playing cutscene: its
/// playback and its skip hold (ISL-1b).
#[derive(Clone, Debug, PartialEq)]
pub struct CutsceneState {
    /// Admission number in the room. Zero is a direct start outside the queue.
    pub run: u32,
    pub runtime: CutsceneRuntime,
    pub room: u32,
    pub roles: Vec<(String, String)>,
    pub skip_hold: f32,
}

impl CutsceneState {
    /// The state of a room's playing cutscene; `None` for the world's.
    pub fn of(cutscene: &PlayingCutscene) -> Option<Self> {
        Some(Self {
            run: cutscene.run, runtime: cutscene.runtime.clone(),
            room: cutscene.room?,
            roles: cutscene.roles.clone(),
            skip_hold: cutscene.skip_hold,
        })
    }

    /// The cutscene this state plays again, its picture with it.
    pub fn playing(self) -> PlayingCutscene {
        PlayingCutscene { run: self.run, skip_hold: self.skip_hold, roles: self.roles, ..PlayingCutscene::new(self.runtime, Some(self.room)) }
    }
}

/// Keep only this room's rows. Other rooms can change during its replay.
#[derive(Clone, Debug, PartialEq)]
struct QueueChange {
    room: u32,
    tick: u64,
    serial: Option<u32>,
    rows: Vec<(usize, CutsceneTrigger)>,
}

/// Each room's cutscene changes within the rewind horizon, oldest first: the
/// room (ordinal) and tick of each, and the room's cutscene it replaced
/// (SIMULATION-ISLANDS ISL-1b, N4). A room rewinds alone, so its rewind puts
/// back the cutscene it had at the save and leaves every other room's. A
/// cutscene of the whole world is not logged.
///
/// Rollback state with a real value: a playing cutscene changes it each tick.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct CutscenesInRooms {
    waiting: CutsceneTriggerQueue,
    queue_changes: Vec<QueueChange>,
    /// Each room's cutscene as last seen, in room order.
    seen: Vec<CutsceneState>,
    changes: Vec<(u32, u64, Option<CutsceneState>)>,
}

impl CutscenesInRooms {
    /// Save the old positions of a room's triggers when that room changes.
    pub fn observe_queue(&mut self, queue: &CutsceneTriggerQueue, tick: u64, horizon: u64) {
        if &self.waiting == queue { return; }
        let mut rooms = std::collections::BTreeSet::new();
        for t in self.waiting.0.iter().chain(&queue.0) {
            rooms.extend(t.room);
        }
        for (&room, serial) in &queue.1 {
            if self.waiting.1.get(&room) != Some(serial) { rooms.extend(room); }
        }
        for room in rooms {
            let key = Some(room);
            if self.waiting.1.get(&key) == queue.1.get(&key)
                && self.waiting.0.iter().filter(|t| t.room == key).eq(queue.0.iter().filter(|t| t.room == key)) {
                continue;
            }
            let rows = self.waiting.0.iter().cloned().enumerate()
                .filter(|(_, t)| t.room == key).collect();
            self.queue_changes.push(QueueChange {
                room, tick, serial: self.waiting.1.get(&key).copied(), rows,
            });
        }
        self.waiting.clone_from(queue);
        self.queue_changes.retain(|change| change.tick.saturating_add(horizon) >= tick);
    }

    pub fn retract_queue(&mut self, queue: &mut CutsceneTriggerQueue, room: u32, tick: u64) {
        for index in (0..self.queue_changes.len()).rev() {
            let change = &self.queue_changes[index];
            if change.room == room && change.tick > tick {
                queue.restore(self.queue_changes.remove(index));
            }
        }
        self.waiting.clone_from(queue);
    }

    /// The cutscenes are `now` on tick `tick`: log each room's change, and
    /// drop the changes older than `horizon` ticks.
    pub fn observe(&mut self, now: &ActiveCutscene, tick: u64, horizon: u64) {
        let now: Vec<CutsceneState> = now.iter().filter_map(CutsceneState::of).collect();
        if self.seen == now {
            return;
        }
        let mut rooms: Vec<u32> = self.seen.iter().chain(&now).map(|state| state.room).collect();
        rooms.sort_unstable();
        rooms.dedup();
        for room in rooms {
            let before = self.seen.iter().find(|state| state.room == room);
            if before != now.iter().find(|state| state.room == room) {
                self.changes.push((room, tick, before.cloned()));
            }
        }
        self.seen = now;
        self.changes.retain(|(_, at, _)| at.saturating_add(horizon) >= tick);
    }

    /// The room `room` rewinds to `saved_at`: take out its changes after that
    /// tick and return the cutscene to put back (`Some(None)`: none plays).
    /// `None` when the room's cutscene did not change.
    pub fn retract_room(&mut self, room: u32, saved_at: u64) -> Option<Option<CutsceneState>> {
        let mut put_back = None;
        for at in (0..self.changes.len()).rev() {
            let (by, tick, _) = &self.changes[at];
            if *by == room && *tick > saved_at {
                put_back = Some(self.changes.remove(at).2);
            }
        }
        if let Some(state) = &put_back {
            self.seen.retain(|seen| seen.room != room);
            if let Some(state) = state {
                let at = self.seen.partition_point(|seen| seen.room < room);
                self.seen.insert(at, state.clone());
            }
        }
        put_back
    }
}

// ---------------------------------------------------------------------------
// Runtime registries (content-free). The authored scripts/bindings live in a
// game's content crate; these are the reusable resources that hold them and the
// runtime systems look up. No named content here.

/// Registry of cutscene scripts keyed by id. A game's content installs scripts
/// here at startup; the trigger/playback systems look one up by id when a
/// trigger fires.
///
/// Several providers share it, so it records who wrote each id. A provider
/// [states](Self::state) its scripts; [`insert`](Self::insert) writes a script
/// no provider owns (a test, a host's own row), taking the id from whoever held
/// it. A provider's restatement replaces and withdraws only the ids it still
/// owns, and refuses an id somebody else holds.
#[derive(Resource, Default, Clone)]
pub struct CutsceneLibrary {
    scripts: BTreeMap<String, CutsceneScript>,
    /// The provider that owns each stated script id. An inserted id has none.
    owners: BTreeMap<String, String>,
    /// Every provider that has stated scripts here, even none.
    providers: std::collections::BTreeSet<String>,
}

impl CutsceneLibrary {
    /// Write `script` under its id, owned by no provider.
    pub fn insert(&mut self, script: CutsceneScript) {
        self.owners.remove(&script.id);
        self.scripts.insert(script.id.clone(), script);
    }

    pub fn get(&self, id: &str) -> Option<&CutsceneScript> {
        self.scripts.get(id)
    }

    /// Every script, by id.
    pub fn scripts(&self) -> &BTreeMap<String, CutsceneScript> {
        &self.scripts
    }

    /// Whether `provider` has stated scripts here.
    pub fn states(&self, provider: &str) -> bool {
        self.providers.contains(provider)
    }

    /// Would [`Self::state`] accept these scripts from `provider`? It refuses
    /// an id that another provider, or an insertion, holds. Changes nothing.
    pub fn admits(&self, provider: &str, scripts: &[CutsceneScript]) -> Result<(), String> {
        let mut taken: Vec<&str> = scripts
            .iter()
            .map(|script| script.id.as_str())
            .filter(|id| self.scripts.contains_key(*id) && self.owners.get(*id).map(String::as_str) != Some(provider))
            .collect();
        if taken.is_empty() {
            return Ok(());
        }
        taken.sort_unstable();
        Err(format!("cutscene id(s) {taken:?} belong to another provider"))
    }

    /// State `provider`'s scripts: they replace the ids it owns, and an id it
    /// owns but no longer states is withdrawn. A refusal ([`Self::admits`])
    /// changes nothing.
    pub fn state(&mut self, provider: &str, scripts: &[CutsceneScript]) -> Result<(), String> {
        self.admits(provider, scripts)?;
        let owned: Vec<String> =
            self.owners.iter().filter(|(_, owner)| *owner == provider).map(|(id, _)| id.clone()).collect();
        for id in owned {
            self.owners.remove(&id);
            self.scripts.remove(&id);
        }
        for script in scripts {
            self.owners.insert(script.id.clone(), provider.to_string());
            self.scripts.insert(script.id.clone(), script.clone());
        }
        self.providers.insert(provider.to_string());
        Ok(())
    }
}

/// The cutscene TRIGGER channel — a presentation-neutral request queue.
///
/// Gameplay systems (a boss dying, a room entry, a dialogue node) decide *that*
/// a cutscene should play by pushing its id here; the PLAYBACK runtime drains
/// the queue and starts the matching [`CutsceneScript`], while the overlay
/// presentation lives in `ambition_render::cutscene`. Splitting the trigger out
/// lets sim code request a cutscene without depending on the renderer — the
/// same request-channel seam used for VFX/SFX.
///
/// It lives here, beside the script format and the playback resources, so that
/// any gameplay domain can REQUEST a cutscene without reaching up into whatever
/// crate happens to host the playback systems. That is what it is for: the boss
/// domain asks for an encounter's `intro_scene` and knows nothing else about cutscenes.
///
/// ⛔⛔ **EVERY PRODUCER MUST RUN INSIDE THE REWINDING SIMULATION SCHEDULE.**
/// The queue HOLDS ACROSS FRAMES (`drain_cutscene_triggers` returns without
/// draining while a cutscene plays), so it is rollback state and rewinds with
/// `ActiveCutscene` (`cutscene.trigger_queue`). A
/// producer outside that schedule therefore loses its trigger on every rewind:
/// the restore puts back the queue from before it, and nothing re-produces it.
/// A cutscene dismiss raised on the host side had exactly that defect
/// (`Q136`); it now rides the seat's `ControlFrame`, which a replay
/// re-delivers. The shipped producers are `auto_trigger_room_cutscenes` in the
/// monolith's `Cutscene` phase and `update_boss_encounters` in
/// `ProgressionSet::BossAdvance`, and
/// `scripts/checks/check_sim_consumed_request_writers.py` ratchets the WRITER
/// SET: a new writer fails the maintenance lane until somebody reads its body
/// and records which schedule it runs in.
///
/// ⚠ The ratchet is not an attribution. A schedule's per-system access set is
/// `pub(crate)` in Bevy 0.19 and `System::name()` is the debug placeholder in
/// this build, so no mechanical answer to *"which schedule writes this"* is
/// available; the guard makes the question unavoidable instead of answering it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct CutsceneTriggerQueue(pub Vec<CutsceneTrigger>, std::collections::BTreeMap<Option<u32>, u32>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    Created(u32),
    Joined(u32),
    Refused,
}

/// A queued cutscene: its id, and the live room it plays for (by ordinal;
/// `None` for the whole world).
#[derive(Clone, Debug, PartialEq)]
pub struct CutsceneTrigger {
    /// Admission number in the room. Zero is a direct start outside the queue.
    pub run: u32,
    pub id: String,
    pub room: Option<u32>,
    /// A scene composed at run time, which plays in place of the library's
    /// script `id`. It goes with the trigger, so a rewind keeps it.
    pub scene: Option<std::sync::Arc<CutsceneScript>>,
}

impl CutsceneTriggerQueue {
    pub fn request(&mut self, id: impl Into<String>) {
        self.admit(id.into(), None, None);
    }

    pub fn request_in(&mut self, id: impl Into<String>, room: u32) {
        self.admit(id.into(), Some(room), None);
    }

    pub fn request_scene_in(&mut self, scene: CutsceneScript, room: u32) {
        self.admit(scene.id.clone(), Some(room), Some(scene));
    }

    /// Only an equal request that still waits can share this run.
    pub fn admit(&mut self, id: String, room: Option<u32>, scene: Option<CutsceneScript>) -> Admission {
        if let Some(other) = self.0.iter().find(|t| t.room == room && t.id == id && t.scene.as_deref() == scene.as_ref()) {
            return Admission::Joined(other.run);
        }
        let previous = self.1.entry(room).or_default();
        let Some(run) = previous.checked_add(1) else { return Admission::Refused };
        *previous = run;
        self.0.push(CutsceneTrigger { run, id, room, scene: scene.map(std::sync::Arc::new) });
        Admission::Created(run)
    }

    fn restore(&mut self, change: QueueChange) {
        let key = Some(change.room);
        self.0.retain(|t| t.room != key);
        for (index, trigger) in change.rows {
            self.0.insert(index.min(self.0.len()), trigger);
        }
        if let Some(serial) = change.serial {
            self.1.insert(key, serial);
        } else {
            self.1.remove(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn intro() -> CutsceneScript {
        CutsceneScript::new(
            "intro",
            vec![
                CutsceneBeat::Banner {
                    text: "Long ago...".into(),
                    seconds: 1.0,
                },
                CutsceneBeat::Dialogue {
                    to: None,
                    speaker_character_id: String::new(),
                    speaker: "Warden".into(),
                    text: "You are an instance.".into(),
                },
                CutsceneBeat::SetFlag {
                    id: "intro_seen".into(),
                    on: true,
                },
            ],
        )
        .with_seen_flag("intro_seen")
    }

    /// **A FADE MOVES ACROSS ITS BEAT, AND IT STARTS WHERE THE AUTHOR SAID.**
    ///
    /// ⛔⛤ This arm replaces the one that CHARACTERIZED the defect, and the
    /// defect was not the missing consumer. `presentation()` returned
    /// `to_alpha` ignoring `elapsed`, and every shipped literal targeted `0.0`,
    /// so an 0.8 s fade projected 0.0 at every instant — the number a clear
    /// screen reads. A consumer built against that would have drawn nothing and
    /// closed the row while the player still waited. ⇒ The ramp is the subject;
    /// the consumer is downstream of it.
    #[test]
    fn a_fade_ramps_from_its_authored_start_to_its_authored_target() {
        // Up from black over 0.8 s, sampled every 0.2 s.
        let fade_up = CutsceneScript::new(
            "fade_up",
            vec![CutsceneBeat::Fade {
                from_alpha: 1.0,
                to_alpha: 0.0,
                seconds: 0.8,
            }],
        );
        let mut runtime = CutsceneRuntime::new(fade_up);
        let mut readings = Vec::new();
        for _ in 0..4 {
            readings.push(runtime.presentation().fade_alpha);
            let _ = runtime.tick(0.2, false);
        }
        assert_eq!(readings, vec![1.0, 0.75, 0.5, 0.25]);

        // ⭐ THE CONTROL IS THE OTHER DIRECTION, not another instance of this
        // one: a projection that simply counted down would satisfy the readings
        // above forever.
        let fade_down = CutsceneScript::new(
            "fade_down",
            vec![CutsceneBeat::Fade {
                from_alpha: 0.0,
                to_alpha: 1.0,
                seconds: 0.8,
            }],
        );
        let mut runtime = CutsceneRuntime::new(fade_down);
        assert_eq!(
            runtime.presentation().fade_alpha,
            0.0,
            "a fade DOWN starts clear, which is what its authored start says"
        );
        let _ = runtime.tick(0.4, false);
        assert_eq!(runtime.presentation().fade_alpha, 0.5);

        // ⭐ AND THE TARGET STANDS AFTER THE BEAT ENDS. A fade down followed by
        // a line used to snap clear the instant the beat advanced, which is the
        // primitive working in one direction only.
        let hold = CutsceneScript::new(
            "hold",
            vec![
                CutsceneBeat::Fade {
                    from_alpha: 0.0,
                    to_alpha: 1.0,
                    seconds: 0.4,
                },
                CutsceneBeat::Dialogue {
                    to: None,
                    speaker_character_id: String::new(),
                    speaker: "V".into(),
                    text: "in the dark".into(),
                },
            ],
        );
        let mut runtime = CutsceneRuntime::new(hold);
        let _ = runtime.tick(0.4, false);
        assert_eq!(runtime.beat_index, 1, "the fade did not advance");
        assert_eq!(
            runtime.presentation().fade_alpha,
            1.0,
            "the screen un-faded because the beat ended"
        );
        // ⛔ AND IT ENDS WITH THE CUTSCENE, which is the other half: nothing
        // owns an opaque sheet once the runtime is gone.
        let _ = runtime.tick(0.0, true);
        assert!(runtime.finished);
        assert_eq!(runtime.presentation().fade_alpha, 0.0);

        // ⚠ AND A ZERO-LENGTH FADE IS A CUT. The ramp divides by `seconds`;
        // this is the arm that says what happens when an author writes 0.
        let cut = CutsceneScript::new(
            "cut",
            vec![CutsceneBeat::Fade {
                from_alpha: 0.0,
                to_alpha: 1.0,
                seconds: 0.0,
            }],
        );
        assert_eq!(
            CutsceneRuntime::new(cut).presentation().fade_alpha,
            1.0,
            "a fade with no duration reads its target, not its start"
        );
    }

    #[test]
    fn auto_beats_advance_with_dt() {
        let mut runtime = CutsceneRuntime::new(intro());
        // First tick enters Banner, no advance yet.
        let events = runtime.tick(0.5, false);
        assert!(events
            .iter()
            .any(|e| matches!(e, CutsceneEvent::BeatEntered { index: 0, .. })));
        assert_eq!(runtime.beat_index, 0);
        // Push past the banner duration.
        let _ = runtime.tick(0.7, false);
        assert_eq!(runtime.beat_index, 1);
    }

    #[test]
    fn dialogue_waits_for_input() {
        let mut runtime = CutsceneRuntime::new(intro());
        // Skip past banner.
        let _ = runtime.tick(0.0, false);
        let _ = runtime.tick(2.0, false);
        assert!(matches!(
            runtime.current_beat(),
            Some(CutsceneBeat::Dialogue { .. })
        ));
        // Time alone doesn't advance dialogue.
        let _ = runtime.tick(10.0, false);
        assert!(matches!(
            runtime.current_beat(),
            Some(CutsceneBeat::Dialogue { .. })
        ));
        // Dismiss = advance.
        let _ = runtime.tick(0.0, true);
        assert!(matches!(
            runtime.current_beat(),
            Some(CutsceneBeat::SetFlag { .. })
        ));
    }

    #[test]
    fn set_flag_emits_flag_written() {
        let mut runtime = CutsceneRuntime::new(intro());
        // Walk to the SetFlag beat.
        let _ = runtime.tick(0.0, false);
        let _ = runtime.tick(2.0, false); // out of banner
        let _ = runtime.tick(0.0, true); // out of dialogue
        let events = runtime.tick(0.0, false); // enter SetFlag
        assert!(events.iter().any(
            |e| matches!(e, CutsceneEvent::FlagWritten { id, on: true } if id == "intro_seen")
        ));
        // SetFlag self-advances and the runtime completes.
        assert!(runtime.finished);
    }

    /// A skip passes over the show and keeps the story: the flags and falls
    /// of the beats it skipped are still emitted, in order; the beats
    /// already played are not emitted again.
    #[test]
    fn a_skip_keeps_the_flags_and_falls_it_skipped() {
        let script = CutsceneScript::new(
            "last_words",
            vec![
                CutsceneBeat::SetFlag { id: "before".into(), on: true },
                CutsceneBeat::Dialogue { to: None, speaker_character_id: String::new(), speaker: "A".into(), text: "B".into() },
                CutsceneBeat::Fall { character: "npc_creator".into() },
                CutsceneBeat::SetFlag { id: "after".into(), on: true },
            ],
        );
        let mut runtime = CutsceneRuntime::new(script);
        let played = runtime.tick(0.0, false);
        assert!(played.contains(&CutsceneEvent::FlagWritten { id: "before".into(), on: true }));
        let _ = runtime.tick(0.0, false);
        assert!(matches!(runtime.current_beat(), Some(CutsceneBeat::Dialogue { .. })));
        runtime.begin_skip();
        let consequences: Vec<CutsceneEvent> = runtime
            .tick(0.1, false)
            .into_iter()
            .filter(|event| !matches!(event, CutsceneEvent::BeatEntered { .. }))
            .collect();
        assert_eq!(
            consequences,
            vec![
                CutsceneEvent::CharacterFell { character: "npc_creator".into() },
                CutsceneEvent::FlagWritten { id: "after".into(), on: true },
                CutsceneEvent::Completed,
            ]
        );
        assert!(runtime.finished);
        assert!(runtime.tick(1.0, true).is_empty(), "a finished runtime is a no-op");
    }

    /// What the playback does for a `Command` beat between ticks
    /// (`try_cutscene_attempts`): an asked one is answered, accepted, and an
    /// unasked one is asked, its line heard.
    fn answer_commands(runtime: &mut CutsceneRuntime, heard: &mut Vec<String>) {
        if runtime.at_command() && runtime.attempt.is_some() {
            runtime.settle_command(Ok(()));
        }
        if runtime.at_command() {
            if let Some(line) = runtime.attempt_to_ask().map(str::to_owned) {
                heard.push(line);
                runtime.asked(heard.len() as u32);
            }
        }
    }

    /// A REFUSED COMMAND IS NOT PROGRESS (Q191). The scene holds on a
    /// command until its first answer; accepted, it goes on; refused, the
    /// command becomes a `Fail` and the run ends failed, never completed,
    /// played or skipped. An authored `Fail` ends it the same way. The
    /// failure survives a snapshot, and a room's rewind takes back only the
    /// failures after its save.
    #[test]
    fn a_refused_command_fails_the_run_instead_of_completing_it() {
        use ambition_platformer2d_core::snapshot::{Reader, SnapshotState};
        let scene = || CutsceneRuntime::new(CutsceneScript::composed("errand", r#"(beats: [
            Command(line: "actor.fetch @brute case"),
            SetFlag(id: "case_taken", on: true),
        ])"#).expect("reads"));
        for skip in [false, true] {
            let mut runtime = scene();
            if skip {
                runtime.begin_skip();
            }
            let mut heard = Vec::new();
            answer_commands(&mut runtime, &mut heard);
            for _ in 0..5 {
                let events = runtime.tick_asking(1.0, false, |_| true);
                assert!(events.iter().all(|event| matches!(event, CutsceneEvent::BeatEntered { index: 0, .. })),
                    "skip {skip}: it holds for the answer: {events:?}");
            }
            assert_eq!(runtime.attempt_to_ask(), None, "skip {skip}: asked once");
            runtime.settle_command(Err("no route".into()));
            assert!(matches!(runtime.current_beat(), Some(CutsceneBeat::Fail { reason }) if reason.contains("no route")));
            let events = runtime.tick_asking(0.1, false, |_| true);
            assert!(runtime.finished, "skip {skip}");
            assert!(matches!(events.as_slice(), [.., CutsceneEvent::Failed { .. }]), "skip {skip}: {events:?}");
            assert!(!events.iter().any(|event| matches!(event, CutsceneEvent::Completed | CutsceneEvent::FlagWritten { .. })),
                "skip {skip}: no later beat and no completion: {events:?}");

            let mut runtime = scene();
            if skip {
                runtime.begin_skip();
            }
            let mut events = Vec::new();
            for _ in 0..4 {
                answer_commands(&mut runtime, &mut heard);
                events.extend(runtime.tick_asking(0.1, false, |_| true));
            }
            assert!(events.contains(&CutsceneEvent::Completed), "skip {skip}: accepted, it goes on: {events:?}");
        }
        let mut failing = CutsceneRuntime::new(CutsceneScript::composed("gives_up", r#"(beats: [
            Fail(reason: "the brute cannot reach the case"), SetFlag(id: "later", on: true),
        ])"#).expect("reads"));
        assert_eq!(failing.tick(0.1, false).last(), Some(&CutsceneEvent::Failed { reason: "the brute cannot reach the case".into() }));
        assert!(failing.finished && failing.tick(0.1, false).is_empty(), "nothing after the failure");
        assert!(CutsceneScript::composed("x", r#"(beats: [Fail(reason: " ")])"#).is_err(), "a failure names its reason");

        let mut active = ActiveCutscene::default();
        active.record_failure("errand", Some(3), 40);
        active.record_failure("errand", Some(4), 60);
        let mut bytes = Vec::new();
        active.encode(&mut bytes);
        let restored = ActiveCutscene::decode(&mut Reader::new(&bytes)).expect("decodes");
        assert_eq!(restored, active, "the failures survive a rewind");
        assert!(active.failed_in("errand", Some(3)) && !active.failed_in("errand", Some(5)) && !active.failed_in("other", Some(3)));
        active.restore_room(4, None, 50);
        assert!(active.failed_in("errand", Some(3)) && !active.failed_in("errand", Some(4)), "only the room's later failure is taken back");
        active.forget_failures_outside(&[4]);
        assert!(active.failures().is_empty(), "a room no longer live keeps no failure");
    }

    /// A skipped presentation still runs the story in order (SS8): the
    /// commands before a `WaitFor` are asked in turn, the `WaitFor` still
    /// waits for its answer, and nothing after it is asked early.
    #[test]
    fn a_skipped_scene_still_waits_for_what_it_waits_for() {
        let script = CutsceneScript::new(
            "doorway",
            vec![
                CutsceneBeat::Dialogue { to: None, speaker_character_id: String::new(), speaker: "A".into(), text: "B".into() },
                CutsceneBeat::Command { line: "walk".into() },
                CutsceneBeat::WaitFor { condition: "arrived".into(), seconds_at_most: 8.0 },
                CutsceneBeat::Dialogue { to: None, speaker_character_id: String::new(), speaker: "C".into(), text: "D".into() },
                CutsceneBeat::Command { line: "release".into() },
                CutsceneBeat::WaitUntil { condition: "settled".into() },
            ],
        );
        let mut heard = Vec::new();
        let mut runtime = CutsceneRuntime::new(script);
        let _ = runtime.tick(0.0, false);
        runtime.begin_skip();
        assert_eq!(runtime.presentation(), CutscenePresentation::default(), "a skipped scene shows nothing");
        let step = |runtime: &mut CutsceneRuntime, heard: &mut Vec<String>, dt: f32, answer: &str| {
            answer_commands(runtime, heard);
            runtime.tick_asking(dt, false, |condition| condition == answer)
        };
        step(&mut runtime, &mut heard, 0.1, "");
        step(&mut runtime, &mut heard, 0.1, "");
        assert_eq!(heard, ["walk"]);
        assert!(!runtime.finished, "the skip waits for the arrival");
        step(&mut runtime, &mut heard, 0.1, "");
        step(&mut runtime, &mut heard, 0.1, "");
        assert_eq!(heard, ["walk"], "nothing after the wait is asked before it is answered");
        step(&mut runtime, &mut heard, 0.1, "arrived");
        step(&mut runtime, &mut heard, 0.1, "arrived");
        assert_eq!(heard, ["walk", "release"]);
        assert!(!runtime.finished, "the arrival answer does not also settle the release");
        let events = step(&mut runtime, &mut heard, 60.0, "");
        assert!(!runtime.finished, "required waits do not expire");
        assert!(events.is_empty());
        assert!(step(&mut runtime, &mut heard, 0.1, "settled").contains(&CutsceneEvent::Completed));
        assert!(runtime.finished);
    }

    /// A branch is decided on the tick the scene reaches it, from the answer
    /// for that tick, and the beats it chose play in its place: played, and
    /// skipped. A skip plays no sound.
    #[test]
    fn a_branch_decides_when_it_is_reached() {
        let scene = || CutsceneRuntime::new(CutsceneScript::composed("reveal", r#"(beats: [
            Command(line: "open"),
            Branch(condition: "won", then: [Sound(cue: "fanfare"), Command(line: "wake")],
                otherwise: [Sound(cue: "trombone", at: Some((10.0, 20.0))), Command(line: "console")]),
            Command(line: "after"),
        ])"#).expect("the composed scene reads"));
        let asked = |events: &[CutsceneEvent]| -> Vec<String> {
            events.iter().filter_map(|event| match event {
                CutsceneEvent::SoundAsked { cue, .. } => Some(format!("sound {cue}")),
                CutsceneEvent::Said { role, .. } => Some(format!("say {role}")),
                _ => None,
            }).collect()
        };
        for won in [true, false] {
            let mut runtime = scene();
            let mut heard = Vec::new();
            while !runtime.finished {
                answer_commands(&mut runtime, &mut heard);
                let events = runtime.tick_asking(0.1, false, |condition| condition == "won" && won);
                heard.extend(asked(&events));
            }
            let expected: &[&str] = if won { &["open", "sound fanfare", "wake", "after"] } else { &["open", "sound trombone", "console", "after"] };
            assert_eq!(heard, expected, "won = {won}");

            let mut runtime = scene();
            runtime.begin_skip();
            let mut heard = Vec::new();
            for _ in 0..8 {
                answer_commands(&mut runtime, &mut heard);
                let events = runtime.tick_asking(0.1, false, |condition| condition == "won" && won);
                heard.extend(asked(&events));
            }
            assert!(runtime.finished);
            let expected: &[&str] = if won { &["open", "wake", "after"] } else { &["open", "console", "after"] };
            assert_eq!(heard, expected, "skipped, won = {won}");
        }
        assert!(CutsceneScript::composed("x", "(beats: [])").is_err(), "a scene with no beats is refused");
        assert!(CutsceneScript::composed("x", r#"(beats: [Wait(seconds: 1.0)], starts_when: Some("a"))"#).is_err());
        assert!(CutsceneScript::composed("x", r#"(beats: [Branch(condition: " ")])"#).is_err());
    }

    /// AN ATTEMPT WAITS FOR ITS ANSWER, NOT A STAND-IN CONDITION. It is asked
    /// between ticks; the answer chooses `then` or `otherwise`, and no answer
    /// within its hold is `otherwise`. A skip waits for it too, and a choice
    /// of no beats at the end completes the scene. It survives a snapshot.
    #[test]
    fn an_attempt_that_cancels_its_work_waits_for_the_cancellation_and_survives_a_rewind() {
        use ambition_platformer2d_core::snapshot::{Reader, SnapshotState};
        for skip in [false, true] {
            let mut runtime = CutsceneRuntime::new(CutsceneScript::composed("walk", r#"(beats: [
                Attempt(line: "actor.walk_to @a b c", seconds_at_most: 0.3, if_late: Cancel,
                    otherwise: [Command(line: "gave_up")]),
            ])"#).expect("reads"));
            if skip {
                runtime.begin_skip();
            }
            runtime.tick_asking(0.1, false, |_| false);
            runtime.asked(3);
            for _ in 0..10 {
                runtime.tick_asking(0.1, false, |_| false);
            }
            assert_eq!(runtime.attempt_to_cancel(), Some(3), "skip {skip}: it ran out and holds for the cancellation");
            assert!(!runtime.finished, "skip {skip}: running out alone does not choose a branch");
            let mut bytes = Vec::new();
            ActiveCutscene::playing(runtime.clone(), Some(1)).encode(&mut bytes);
            let restored = ActiveCutscene::decode(&mut Reader::new(&bytes)).expect("decodes");
            assert_eq!(
                restored.iter().next().map(|playing| playing.runtime.attempt_to_cancel()),
                Some(Some(3)),
                "the choice to cancel survives a rewind"
            );
            runtime.settle_attempt(false);
            assert_eq!(runtime.attempt_to_ask(), Some("gave_up"), "skip {skip}: the fallback is asked next");
        }
    }

    /// A SCENE CAN HOLD ONLY ITS CAST. It does not hold its room, and its
    /// `Say` beat is a bubble the playback shows while the scene goes on; a
    /// skip says nothing. Whom it holds, and what it says, survive a rewind.
    #[test]
    fn a_scene_that_holds_its_cast_lets_the_room_play_and_says_its_lines() {
        use ambition_platformer2d_core::snapshot::{Reader, SnapshotState};
        let script = CutsceneScript::composed("flees", r#"(holds: Cast, roles: [("him", Character("npc"))],
            beats: [Say(role: "him", text: "Enough!"), Wait(seconds: 1.0)])"#).expect("reads");
        assert_eq!(script.holds, SceneHold::Cast);
        let playing = ActiveCutscene::playing(CutsceneRuntime::new(script.clone()), Some(1));
        assert!(!playing.holds(Some(1)), "a scene of its cast holds its room");
        let mut bytes = Vec::new();
        playing.encode(&mut bytes);
        let restored = ActiveCutscene::decode(&mut Reader::new(&bytes)).expect("decodes");
        assert_eq!(restored.iter().next().map(|scene| scene.runtime.script.as_ref()), Some(&script), "the scene survives a rewind");

        let said = CutsceneRuntime::new(script.clone()).tick(0.1, false);
        assert!(said.iter().any(|event| matches!(event, CutsceneEvent::Said { role, text } if role == "him" && text == "Enough!")));
        let mut skipped = CutsceneRuntime::new(script);
        skipped.begin_skip();
        assert!(!skipped.tick(0.1, false).iter().any(|event| matches!(event, CutsceneEvent::Said { .. })), "a skip says nothing");
    }

    #[test]
    fn an_attempt_plays_then_on_success_and_otherwise_on_refusal_or_silence() {
        use ambition_platformer2d_core::snapshot::{Reader, SnapshotState};
        let scene = || CutsceneRuntime::new(CutsceneScript::composed("draw", r#"(beats: [
            Attempt(line: "actor.draw @brute bomb", seconds_at_most: 1.0,
                then: [Command(line: "throw")], otherwise: [Command(line: "stow")]),
        ])"#).expect("the composed scene reads"));
        let asked = |events: &[CutsceneEvent]| -> Vec<String> {
            events.iter().filter_map(|event| match event {
                CutsceneEvent::Completed => Some("completed".into()),
                _ => None,
            }).collect()
        };
        for (answer, skip, expected) in [
            (Some(true), false, ["throw", "completed"]),
            (Some(false), false, ["stow", "completed"]),
            (None, false, ["stow", "completed"]),
            (Some(true), true, ["throw", "completed"]),
            (None, true, ["stow", "completed"]),
        ] {
            let mut runtime = scene();
            if skip {
                runtime.begin_skip();
            }
            let mut heard = asked(&runtime.tick_asking(0.1, false, |_| false));
            assert_eq!(runtime.attempt_to_ask(), Some("actor.draw @brute bomb"), "asked between ticks");
            runtime.asked(7);
            let mut bytes = Vec::new();
            ActiveCutscene::playing(runtime.clone(), Some(1)).encode(&mut bytes);
            let restored = ActiveCutscene::decode(&mut Reader::new(&bytes)).expect("decodes");
            assert_eq!(restored.iter().next().map(|playing| playing.runtime.attempt), Some(Some(7)));
            for _ in 0..30 {
                if let Some(succeeded) = answer {
                    runtime.settle_attempt(succeeded);
                }
                answer_commands(&mut runtime, &mut heard);
                let events = runtime.tick_asking(0.1, false, |_| false);
                heard.extend(asked(&events));
                if runtime.finished {
                    break;
                }
            }
            assert_eq!(heard, expected, "answer {answer:?}, skip {skip}");
        }
        let lone = || CutsceneRuntime::new(CutsceneScript::composed("lone", r#"(beats: [
            Attempt(line: "actor.walk_to @a b c", seconds_at_most: 1.0),
        ])"#).expect("reads"));
        let mut runtime = lone();
        runtime.tick_asking(0.1, false, |_| false);
        runtime.asked(1);
        runtime.settle_attempt(true);
        assert_eq!(asked(&runtime.tick_asking(0.1, false, |_| false)), ["completed"], "no beats chosen at the end");
        assert!(CutsceneScript::composed("x", r#"(beats: [Attempt(line: " ", seconds_at_most: 1.0)])"#).is_err());
    }

    #[test]
    fn auto_advances_predicate_distinguishes_dialogue_from_others() {
        // Dialogue waits for player input.
        let dialogue = CutsceneBeat::Dialogue {
            to: None,
            speaker_character_id: String::new(),
            speaker: "X".into(),
            text: "Y".into(),
        };
        assert!(!dialogue.auto_advances());
        // All other beat kinds auto-advance.
        assert!(CutsceneBeat::Wait { seconds: 1.0 }.auto_advances());
        assert!(CutsceneBeat::Banner {
            text: "T".into(),
            seconds: 0.5,
        }
        .auto_advances());
        assert!(CutsceneBeat::Fade {
            from_alpha: 1.0,
            to_alpha: 0.0,
            seconds: 1.0,
        }
        .auto_advances());
        assert!(CutsceneBeat::CameraPan {
            target: [0.0, 0.0],
            seconds: 1.0,
            zoom: None,
        }
        .auto_advances());
        assert!(CutsceneBeat::SetFlag {
            id: "flag".into(),
            on: true,
        }
        .auto_advances());
    }

    #[test]
    fn cutscene_script_with_seen_flag_round_trips() {
        let script = CutsceneScript::new("test", vec![]).with_seen_flag("test_seen");
        assert_eq!(script.seen_flag.as_deref(), Some("test_seen"));
    }
}

/// Rollback wire format for playback state.
///
/// Playback state affects input suppression, so it is rollback state. The script is
/// encoded directly because decoding has no `CutsceneLibrary` or world lookup.
mod snapshot {
    use super::*;
    use ambition_platformer2d_core::snapshot::{
        put_bool, put_f32, put_str, put_u32, put_u64, Reader, SnapshotState,
    };

    const WAIT: u32 = 0;
    const DIALOGUE: u32 = 1;
    const CAMERA_PAN: u32 = 2;
    const FADE: u32 = 3;
    const SET_FLAG: u32 = 4;
    const BANNER: u32 = 5;
    const FALL: u32 = 6;
    const COMMAND: u32 = 7;
    const WAIT_FOR: u32 = 8;
    const CAMERA_RELEASE: u32 = 9;
    const WAIT_UNTIL: u32 = 10;
    const ALLOW_DAMAGE: u32 = 11;
    const CAMERA_TRACK: u32 = 12;
    const BEFORE_FACT: u32 = 13;
    const SOUND: u32 = 14;
    const BRANCH: u32 = 15;
    const ATTEMPT: u32 = 16;
    const SAY: u32 = 17;
    const FAIL: u32 = 18;
    const DISPLAY_POWER: u32 = 19;

    impl SnapshotState for CutsceneBeat {
        fn encode(&self, out: &mut Vec<u8>) {
            match self {
                Self::Wait { seconds } => {
                    put_u32(out, WAIT);
                    put_f32(out, *seconds);
                }
                Self::Dialogue { speaker, text, speaker_character_id, to } => {
                    put_u32(out, DIALOGUE);
                    put_str(out, speaker);
                    put_str(out, text);
                    put_str(out, speaker_character_id);
                    put_bool(out, to.is_some());
                    if let Some(to) = to {
                        put_str(out, to);
                    }
                }
                Self::CameraPan { target, seconds, zoom } => {
                    put_u32(out, CAMERA_PAN);
                    put_f32(out, target[0]);
                    put_f32(out, target[1]);
                    put_f32(out, *seconds);
                    put_bool(out, zoom.is_some());
                    if let Some(zoom) = zoom {
                        put_f32(out, *zoom);
                    }
                }
                Self::DisplayPower { on, seconds } => {
                    put_u32(out, DISPLAY_POWER);
                    put_bool(out, *on);
                    put_f32(out, *seconds);
                }
                Self::Fade {
                    from_alpha,
                    to_alpha,
                    seconds,
                } => {
                    put_u32(out, FADE);
                    put_f32(out, *from_alpha);
                    put_f32(out, *to_alpha);
                    put_f32(out, *seconds);
                }
                Self::SetFlag { id, on } => {
                    put_u32(out, SET_FLAG);
                    put_str(out, id);
                    put_bool(out, *on);
                }
                Self::Banner { text, seconds } => {
                    put_u32(out, BANNER);
                    put_str(out, text);
                    put_f32(out, *seconds);
                }
                Self::Fall { character } => {
                    put_u32(out, FALL);
                    put_str(out, character);
                }
                Self::Command { line } => {
                    put_u32(out, COMMAND);
                    put_str(out, line);
                }
                Self::Fail { reason } => {
                    put_u32(out, FAIL);
                    put_str(out, reason);
                }
                Self::WaitFor { condition, seconds_at_most } => {
                    put_u32(out, WAIT_FOR);
                    put_str(out, condition);
                    put_f32(out, *seconds_at_most);
                }
                Self::WaitUntil { condition } => {
                    put_u32(out, WAIT_UNTIL);
                    put_str(out, condition);
                }
                Self::AllowDamage { role, minimum_health } => {
                    put_u32(out, ALLOW_DAMAGE);
                    put_str(out, role);
                    put_bool(out, minimum_health.is_some());
                    if let Some(floor) = minimum_health {
                        put_u32(out, *floor as u32);
                    }
                }
                Self::CameraTrack { roles, seconds } => {
                    put_u32(out, CAMERA_TRACK);
                    put_f32(out, *seconds);
                    put_u32(out, roles.len() as u32);
                    for role in roles { put_str(out, role); }
                }
                Self::BeforeFact { flag, beats } => {
                    put_u32(out, BEFORE_FACT);
                    put_str(out, flag);
                    put_u32(out, beats.len() as u32);
                    for beat in beats { beat.encode(out); }
                }
                Self::CameraRelease { seconds } => {
                    put_u32(out, CAMERA_RELEASE);
                    put_f32(out, *seconds);
                }
                Self::Sound { cue, at } => {
                    put_u32(out, SOUND);
                    put_str(out, cue);
                    put_bool(out, at.is_some());
                    if let Some([x, y]) = at {
                        put_f32(out, *x);
                        put_f32(out, *y);
                    }
                }
                Self::Say { role, text, to } => {
                    put_u32(out, SAY);
                    put_str(out, role);
                    put_str(out, text);
                    put_bool(out, to.is_some());
                    if let Some(to) = to {
                        put_str(out, to);
                    }
                }
                Self::Branch { condition, then, otherwise } => {
                    put_u32(out, BRANCH);
                    put_str(out, condition);
                    for beats in [then, otherwise] {
                        put_u32(out, beats.len() as u32);
                        for beat in beats { beat.encode(out); }
                    }
                }
                Self::Attempt { line, seconds_at_most, then, otherwise, if_late } => {
                    put_u32(out, ATTEMPT);
                    put_str(out, line);
                    put_f32(out, *seconds_at_most);
                    put_bool(out, *if_late == AttemptLate::Cancel);
                    for beats in [then, otherwise] {
                        put_u32(out, beats.len() as u32);
                        for beat in beats { beat.encode(out); }
                    }
                }
            }
        }

        fn decode(reader: &mut Reader<'_>) -> Option<Self> {
            Some(match reader.u32()? {
                WAIT => Self::Wait {
                    seconds: reader.f32()?,
                },
                DIALOGUE => Self::Dialogue {
                    speaker: reader.str()?.to_owned(),
                    text: reader.str()?.to_owned(),
                    speaker_character_id: reader.str()?.to_owned(),
                    to: if reader.bool()? { Some(reader.str()?.to_owned()) } else { None },
                },
                CAMERA_PAN => Self::CameraPan {
                    target: [reader.f32()?, reader.f32()?],
                    seconds: reader.f32()?,
                    zoom: if reader.bool()? { Some(reader.f32()?) } else { None },
                },
                DISPLAY_POWER => Self::DisplayPower { on: reader.bool()?, seconds: reader.f32()? },
                FADE => Self::Fade {
                    from_alpha: reader.f32()?,
                    to_alpha: reader.f32()?,
                    seconds: reader.f32()?,
                },
                SET_FLAG => Self::SetFlag {
                    id: reader.str()?.to_owned(),
                    on: reader.bool()?,
                },
                BANNER => Self::Banner {
                    text: reader.str()?.to_owned(),
                    seconds: reader.f32()?,
                },
                FALL => Self::Fall {
                    character: reader.str()?.to_owned(),
                },
                COMMAND => Self::Command {
                    line: reader.str()?.to_owned(),
                },
                FAIL => Self::Fail { reason: reader.str()?.to_owned() },
                WAIT_FOR => Self::WaitFor {
                    condition: reader.str()?.to_owned(),
                    seconds_at_most: reader.f32()?,
                },
                WAIT_UNTIL => Self::WaitUntil { condition: reader.str()?.to_owned() },
                ALLOW_DAMAGE => Self::AllowDamage {
                    role: reader.str()?.to_owned(),
                    minimum_health: if reader.bool()? { Some(reader.u32()? as i32) } else { None },
                },
                CAMERA_TRACK => Self::CameraTrack {
                    seconds: reader.f32()?,
                    roles: (0..reader.u32()?).map(|_| reader.str().map(str::to_owned)).collect::<Option<_>>()?,
                },
                BEFORE_FACT => Self::BeforeFact {
                    flag: reader.str()?.to_owned(),
                    beats: (0..reader.u32()?).map(|_| Self::decode(reader)).collect::<Option<_>>()?,
                },
                CAMERA_RELEASE => Self::CameraRelease {
                    seconds: reader.f32()?,
                },
                SOUND => Self::Sound {
                    cue: reader.str()?.to_owned(),
                    at: if reader.bool()? { Some([reader.f32()?, reader.f32()?]) } else { None },
                },
                SAY => Self::Say {
                    role: reader.str()?.to_owned(),
                    text: reader.str()?.to_owned(),
                    to: if reader.bool()? { Some(reader.str()?.to_owned()) } else { None },
                },
                BRANCH => Self::Branch {
                    condition: reader.str()?.to_owned(),
                    then: (0..reader.u32()?).map(|_| Self::decode(reader)).collect::<Option<_>>()?,
                    otherwise: (0..reader.u32()?).map(|_| Self::decode(reader)).collect::<Option<_>>()?,
                },
                ATTEMPT => Self::Attempt {
                    line: reader.str()?.to_owned(),
                    seconds_at_most: reader.f32()?,
                    if_late: if reader.bool()? { AttemptLate::Cancel } else { AttemptLate::Abandon },
                    then: (0..reader.u32()?).map(|_| Self::decode(reader)).collect::<Option<_>>()?,
                    otherwise: (0..reader.u32()?).map(|_| Self::decode(reader)).collect::<Option<_>>()?,
                },
                // Refuse unknown tags rather than decoding a different beat.
                _ => return None,
            })
        }
    }

    impl SnapshotState for CutsceneScript {
        fn encode(&self, out: &mut Vec<u8>) {
            put_str(out, &self.id);
            match &self.seen_flag {
                Some(flag) => {
                    put_bool(out, true);
                    put_str(out, flag);
                }
                None => put_bool(out, false),
            }
            put_u32(out, self.beats.len() as u32);
            for beat in &self.beats {
                beat.encode(out);
            }
            put_u32(out, self.roles.len() as u32);
            for (role, cast) in &self.roles {
                put_str(out, role);
                match cast {
                    RoleCast::Character(character) => {
                        put_u32(out, 0);
                        put_str(out, character);
                    }
                    RoleCast::Placement(placement) => {
                        put_u32(out, 1);
                        put_str(out, placement);
                    }
                    RoleCast::FirstOf(character) => {
                        put_u32(out, 2);
                        put_str(out, character);
                    }
                    RoleCast::HeldBy { role, item } => {
                        put_u32(out, 3);
                        put_str(out, role);
                        put_str(out, item);
                    }
                }
            }
            put_bool(out, self.holds == SceneHold::Cast);
        }

        fn decode(reader: &mut Reader<'_>) -> Option<Self> {
            let id = reader.str()?.to_owned();
            // Decode absence as `None`; it is valid for a script to have no seen flag.
            let seen_flag = if reader.bool()? {
                Some(reader.str()?.to_owned())
            } else {
                None
            };
            let count = reader.u32()?;
            let mut beats = Vec::with_capacity(count as usize);
            for _ in 0..count {
                beats.push(CutsceneBeat::decode(reader)?);
            }
            let count = reader.u32()?;
            let mut roles = Vec::with_capacity((count as usize).min(16));
            for _ in 0..count {
                let role = reader.str()?.to_owned();
                let cast = match reader.u32()? {
                    0 => RoleCast::Character(reader.str()?.to_owned()),
                    1 => RoleCast::Placement(reader.str()?.to_owned()),
                    2 => RoleCast::FirstOf(reader.str()?.to_owned()),
                    3 => RoleCast::HeldBy { role: reader.str()?.to_owned(), item: reader.str()?.to_owned() },
                    _ => return None,
                };
                roles.push((role, cast));
            }
            Some(Self {
                id,
                beats,
                seen_flag,
                starts_when: None,
                starts_in: Vec::new(),
                roles,
                holds: if reader.bool()? { SceneHold::Cast } else { SceneHold::Room },
                reserves: Vec::new(),
            })
        }
    }

    impl SnapshotState for CutsceneTrigger {
        fn encode(&self, out: &mut Vec<u8>) {
            put_u32(out, self.run);
            put_str(out, &self.id);
            match self.room {
                Some(room) => {
                    put_bool(out, true);
                    put_u32(out, room);
                }
                None => put_bool(out, false),
            }
            put_bool(out, self.scene.is_some());
            if let Some(scene) = &self.scene {
                scene.encode(out);
            }
        }

        fn decode(reader: &mut Reader<'_>) -> Option<Self> {
            let run = reader.u32()?;
            let id = reader.str()?.to_owned();
            let room = if reader.bool()? { Some(reader.u32()?) } else { None };
            let scene = if reader.bool()? { Some(std::sync::Arc::new(CutsceneScript::decode(reader)?)) } else { None };
            Some(Self { run, id, room, scene })
        }
    }

    impl SnapshotState for CutsceneTriggerQueue {
        fn encode(&self, out: &mut Vec<u8>) {
            put_u32(out, self.0.len() as u32);
            for trigger in &self.0 { trigger.encode(out); }
            put_u32(out, self.1.len() as u32);
            for (room, serial) in &self.1 {
                put_bool(out, room.is_some());
                if let Some(id) = room { put_u32(out, *id); }
                put_u32(out, *serial);
            }
        }

        fn decode(reader: &mut Reader<'_>) -> Option<Self> {
            let count = reader.u32()? as usize;
            let mut triggers = Vec::with_capacity(count.min(64));
            for _ in 0..count {
                triggers.push(CutsceneTrigger::decode(reader)?);
            }
            let mut counters = std::collections::BTreeMap::new();
            for _ in 0..reader.u32()? {
                let key = if reader.bool()? { Some(reader.u32()?) } else { None };
                counters.insert(key, reader.u32()?);
            }
            Some(Self(triggers, counters))
        }
    }

    fn put_roles(roles: &[(String, String)], out: &mut Vec<u8>) {
        put_u32(out, roles.len() as u32);
        for (role, id) in roles {
            put_str(out, role);
            put_str(out, id);
        }
    }

    fn roles(reader: &mut Reader<'_>) -> Option<Vec<(String, String)>> {
        let count = reader.u32()? as usize;
        let mut roles = Vec::with_capacity(count.min(16));
        for _ in 0..count {
            roles.push((reader.str()?.to_owned(), reader.str()?.to_owned()));
        }
        Some(roles)
    }

    fn put_runtime_state(runtime: &CutsceneRuntime, out: &mut Vec<u8>) {
        put_u32(out, runtime.beat_index as u32);
        put_f32(out, runtime.elapsed);
        put_bool(out, runtime.finished);
        put_bool(out, runtime.skipping);
        put_f32(out, runtime.settings.skip_hold_seconds);
        put_bool(out, runtime.attempt.is_some());
        put_u32(out, runtime.attempt.unwrap_or(0));
    }

    fn runtime_state(reader: &mut Reader<'_>, script: std::sync::Arc<CutsceneScript>) -> Option<CutsceneRuntime> {
        Some(CutsceneRuntime {
            script,
            beat_index: reader.u32()? as usize,
            elapsed: reader.f32()?,
            finished: reader.bool()?,
            skipping: reader.bool()?,
            settings: CutsceneSettings { skip_hold_seconds: reader.f32()? },
            attempt: match (reader.bool()?, reader.u32()?) {
                (true, request) => Some(request),
                (false, _) => None,
            },
        })
    }

    impl SnapshotState for ActiveCutscene {
        fn encode(&self, out: &mut Vec<u8>) {
            put_u32(out, self.playing.len() as u32);
            for cutscene in &self.playing {
                cutscene.runtime.script.encode(out);
                put_runtime_state(&cutscene.runtime, out);
                match cutscene.room {
                    Some(room) => {
                        put_bool(out, true);
                        put_u32(out, room);
                    }
                    None => put_bool(out, false),
                }
                put_roles(&cutscene.roles, out);
                put_u32(out, cutscene.run); put_f32(out, cutscene.skip_hold);
            }
            put_u32(out, self.failed.len() as u32);
            for run in &self.failed {
                put_str(out, &run.script);
                put_bool(out, run.room.is_some());
                put_u32(out, run.room.unwrap_or(0));
                put_u64(out, run.tick);
            }
        }

        fn decode(reader: &mut Reader<'_>) -> Option<Self> {
            // Presentation is derived from the restored runtime and is not encoded.
            let count = reader.u32()? as usize;
            let mut playing = Vec::with_capacity(count.min(64));
            for _ in 0..count {
                let script = std::sync::Arc::new(CutsceneScript::decode(reader)?);
                let runtime = runtime_state(reader, script)?;
                let room = if reader.bool()? { Some(reader.u32()?) } else { None };
                let roles = roles(reader)?;
                playing.push(PlayingCutscene { roles, run: reader.u32()?, skip_hold: reader.f32()?, ..PlayingCutscene::new(runtime, room) });
            }
            let count = reader.u32()? as usize;
            let mut failed = Vec::with_capacity(count.min(64));
            for _ in 0..count {
                let script = reader.str()?.to_owned();
                let room = match (reader.bool()?, reader.u32()?) {
                    (true, room) => Some(room),
                    (false, _) => None,
                };
                failed.push(FailedRun { script, room, tick: reader.u64()? });
            }
            Some(Self { playing, failed })
        }
    }

    impl CutsceneState {
        /// The playback by its script's place in the log's table, its room
        /// and the skip hold.
        fn encode(state: Option<&Self>, script: Option<u32>, out: &mut Vec<u8>) {
            match (state, script) {
                (Some(state), Some(script)) => {
                    put_bool(out, true);
                    put_u32(out, script);
                    put_runtime_state(&state.runtime, out);
                    put_u32(out, state.room);
                    put_roles(&state.roles, out);
                    put_u32(out, state.run); put_f32(out, state.skip_hold);
                }
                _ => put_bool(out, false),
            }
        }

        fn decode(reader: &mut Reader<'_>, scripts: &[std::sync::Arc<CutsceneScript>]) -> Option<Option<Self>> {
            if !reader.bool()? {
                return Some(None);
            }
            let script = scripts.get(reader.u32()? as usize)?.clone();
            let runtime = runtime_state(reader, script)?;
            let room = reader.u32()?;
            let roles = roles(reader)?;
            Some(Some(Self { runtime, room, roles, run: reader.u32()?, skip_hold: reader.f32()? }))
        }
    }

    /// Each script the log holds, once: a playing cutscene's state changes
    /// each tick and its script does not, so the log names it by its place in
    /// this table.
    fn script_table(log: &CutscenesInRooms) -> Vec<&std::sync::Arc<CutsceneScript>> {
        let mut scripts: Vec<&std::sync::Arc<CutsceneScript>> = Vec::new();
        let states = log.seen.iter().chain(log.changes.iter().filter_map(|(_, _, state)| state.as_ref()));
        for runtime in states.map(|state| &state.runtime) {
            if !scripts.iter().any(|known| std::sync::Arc::ptr_eq(known, &runtime.script) || ***known == *runtime.script) {
                scripts.push(&runtime.script);
            }
        }
        scripts
    }

    impl SnapshotState for CutscenesInRooms {
        fn encode(&self, out: &mut Vec<u8>) {
            self.waiting.encode(out);
            put_u32(out, self.queue_changes.len() as u32);
            for change in &self.queue_changes {
                put_u32(out, change.room);
                ambition_platformer2d_core::snapshot::put_u64(out, change.tick);
                put_u32(out, change.serial.unwrap_or(0));
                put_u32(out, change.rows.len() as u32);
                for (at, entry) in &change.rows {
                    put_u32(out, *at as u32);
                    entry.encode(out);
                }
            }
            let scripts = script_table(self);
            let index_of = |state: Option<&CutsceneState>| {
                state.and_then(|state| {
                    scripts
                        .iter()
                        .position(|known| std::sync::Arc::ptr_eq(known, &state.runtime.script) || ***known == *state.runtime.script)
                        .map(|at| at as u32)
                })
            };
            put_u32(out, scripts.len() as u32);
            for script in &scripts {
                script.encode(out);
            }
            put_u32(out, self.seen.len() as u32);
            for state in &self.seen {
                CutsceneState::encode(Some(state), index_of(Some(state)), out);
            }
            put_u32(out, self.changes.len() as u32);
            for (room, tick, replaced) in &self.changes {
                put_u32(out, *room);
                ambition_platformer2d_core::snapshot::put_u64(out, *tick);
                CutsceneState::encode(replaced.as_ref(), index_of(replaced.as_ref()), out);
            }
        }

        fn decode(reader: &mut Reader<'_>) -> Option<Self> {
            let waiting = CutsceneTriggerQueue::decode(reader)?;
            let mut queue_changes = Vec::new();
            for _ in 0..reader.u32()? {
                let room = reader.u32()?;
                let tick = reader.u64()?;
                let serial = Some(reader.u32()?).filter(|n| *n != 0);
                let mut rows = Vec::new();
                for _ in 0..reader.u32()? {
                    rows.push((reader.u32()? as usize, CutsceneTrigger::decode(reader)?));
                }
                queue_changes.push(QueueChange { room, tick, serial, rows });
            }
            let count = reader.u32()? as usize;
            let mut scripts = Vec::with_capacity(count.min(64));
            for _ in 0..count {
                scripts.push(std::sync::Arc::new(CutsceneScript::decode(reader)?));
            }
            let count = reader.u32()? as usize;
            let mut seen = Vec::with_capacity(count.min(64));
            for _ in 0..count {
                seen.push(CutsceneState::decode(reader, &scripts)??);
            }
            let count = reader.u32()? as usize;
            let mut changes = Vec::with_capacity(count.min(1024));
            for _ in 0..count {
                changes.push((reader.u32()?, reader.u64()?, CutsceneState::decode(reader, &scripts)?));
            }
            Some(Self { seen, changes, waiting, queue_changes })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn round_trip(before: &ActiveCutscene) -> ActiveCutscene {
            let mut bytes = Vec::new();
            before.encode(&mut bytes);
            let mut reader = Reader::new(&bytes);
            ActiveCutscene::decode(&mut reader).expect("a snapshot this crate wrote decodes")
        }

        /// A queued composed scene is rollback state: a rewind across its
        /// request keeps the scene, not only its id.
        #[test]
        fn a_queued_composed_scene_survives_the_wire() {
            let mut before = CutsceneTriggerQueue::default();
            before.request_in("library_scene", 2);
            before.request_scene_in(CutsceneScript::composed("composed", r#"(beats: [
                Sound(cue: "drumroll"),
                Branch(condition: "flag", then: [Wait(seconds: 1.0)], otherwise: [Sound(cue: "goat", at: Some((1.0, 2.0)))]),
            ])"#).unwrap(), 3);
            let mut bytes = Vec::new();
            before.encode(&mut bytes);
            let after = CutsceneTriggerQueue::decode(&mut Reader::new(&bytes)).expect("a snapshot this crate wrote decodes");
            assert_eq!(after, before);
        }

        /// A missing `seen_flag` is valid and must survive decoding.
        #[test]
        fn a_script_without_a_seen_flag_still_decodes() {
            let script = CutsceneScript::new("no_flag", vec![CutsceneBeat::Wait { seconds: 0.25 }]);
            assert!(
                script.seen_flag.is_none(),
                "the fixture must have NO seen flag or it tests the branch that worked"
            );
            let before = ActiveCutscene::playing(CutsceneRuntime::new(script), None);
            let after = round_trip(&before);
            assert_eq!(
                after, before,
                "a flagless script did not survive the wire, so every cutscene \
                 that does not write a save flag is dropped by any rollback"
            );
        }

        /// The room a cutscene plays for survives the wire: a rewind that lost
        /// it would hold every room's players for one room's cutscene. And two
        /// rooms' cutscenes, each with its own skip hold (N4).
        #[test]
        fn the_room_a_cutscene_plays_for_survives_the_wire() {
            let scene = |id: &str| CutsceneRuntime::new(CutsceneScript::new(id, vec![CutsceneBeat::Wait { seconds: 1.0 }]));
            for room in [None, Some(3)] {
                let before = ActiveCutscene::playing(scene("room_scene"), room);
                assert_eq!(round_trip(&before).iter().next().unwrap().room, room, "the cutscene's room did not survive the wire");
            }
            let mut two = ActiveCutscene::playing(scene("alices"), Some(1));
            two.start(PlayingCutscene { skip_hold: 0.25, ..PlayingCutscene::new(scene("bobs"), Some(2)) });
            assert_eq!(round_trip(&two), two, "two rooms' cutscenes did not survive the wire");
            assert_eq!(round_trip(&ActiveCutscene::default()), ActiveCutscene::default());
        }

        /// The log of a room's cutscene changes survives the wire.
        #[test]
        fn the_room_cutscene_log_survives_the_wire() {
            let mut script = CutsceneScript::new("logged", vec![CutsceneBeat::Wait { seconds: 2.0 }]);
            script.starts_when = Some("world.flag_set boarded".into());
            script.starts_in.push("deck".into());
            script.roles.push(("cargo".into(), RoleCast::Placement("chest".into())));
            script.reserves.push("cargo".into());
            let scene = CutsceneRuntime::new(script);
            let mut active = ActiveCutscene::playing(scene.clone(), Some(4));
            let mut log = CutscenesInRooms::default();
            log.observe(&active, 10, 600);
            active.iter_mut().next().unwrap().skip_hold = 0.75;
            log.observe(&active, 11, 600);
            active.retain(|_| false);
            log.observe(&active, 12, 600);
            let mut bytes = Vec::new();
            log.encode(&mut bytes);
            let mut after = CutscenesInRooms::decode(&mut Reader::new(&bytes)).expect("the log decodes");
            assert_eq!(after, log, "the cutscene log did not survive the wire");
            let again = ActiveCutscene::playing(scene, Some(4));
            after.observe(&again, 13, 600);
            assert_eq!(script_table(&after).len(), 1, "a second run after a rewind must reuse the script");
        }

        /// N4: two rooms' cutscenes play at once, and a rewind of one room puts
        /// back only its own: Bob's room rewinds to before his scene started
        /// and Alice's scene, which moved on meanwhile, keeps its place.
        #[test]
        fn a_rooms_rewind_puts_back_only_its_own_cutscene() {
            let scene = |id: &str| CutsceneRuntime::new(CutsceneScript::new(id, vec![CutsceneBeat::Wait { seconds: 9.0 }]));
            let mut active = ActiveCutscene::playing(scene("alices"), Some(1));
            let mut log = CutscenesInRooms::default();
            log.observe(&active, 10, 600);
            assert!(!active.can_start(Some(1)) && active.can_start(Some(2)) && !active.can_start(None));
            active.start(PlayingCutscene::new(scene("bobs"), Some(2)));
            log.observe(&active, 11, 600);
            for cutscene in active.iter_mut() {
                cutscene.runtime.elapsed = 0.5;
            }
            log.observe(&active, 12, 600);
            let put_back = log.retract_room(2, 10).expect("Bob's room changed after the save");
            assert_eq!(put_back, None, "Bob's room had no cutscene at the save");
            active.restore_room(2, put_back, 10);
            let left: Vec<_> = active.iter().map(|cutscene| (cutscene.script_id().to_owned(), cutscene.runtime.elapsed)).collect();
            assert_eq!(left, vec![("alices".to_owned(), 0.5)], "Alice's scene went back with Bob's room");
            assert_eq!(log.retract_room(2, 10), None, "the retracted changes are gone");
            assert_eq!(log.retract_room(1, 11).flatten().map(|state| state.runtime.elapsed), Some(0.0));
        }

        /// Review 2026-11-11 (P2): a playing cutscene changes each tick and
        /// its script does not, so the log holds and writes each script
        /// once, and a second script keeps its own place.
        #[test]
        fn the_room_cutscene_log_keeps_one_copy_of_each_script() {
            let long = CutsceneRuntime::new(CutsceneScript::new(
                "long_scene_with_a_distinct_name",
                vec![CutsceneBeat::Wait { seconds: 9.0 }],
            ));
            let other = CutsceneRuntime::new(CutsceneScript::new("other", vec![CutsceneBeat::Wait { seconds: 1.0 }]));
            let mut log = CutscenesInRooms::default();
            for tick in 0..20u64 {
                let runtime = CutsceneRuntime { elapsed: tick as f32 / 60.0, ..long.clone() };
                log.observe(&ActiveCutscene::playing(runtime, Some(1)), tick, 600);
            }
            log.observe(&ActiveCutscene::playing(other, Some(2)), 20, 600);
            assert!(
                log.changes.iter().filter_map(|(_, _, state)| state.as_ref().map(|state| &state.runtime)).skip(1).all(|runtime| {
                    runtime.script.id != long.script.id || std::sync::Arc::ptr_eq(&runtime.script, &long.script)
                }),
                "a logged tick copied its script"
            );
            let mut bytes = Vec::new();
            log.encode(&mut bytes);
            let name = b"long_scene_with_a_distinct_name";
            let copies = bytes.windows(name.len()).filter(|window| *window == name).count();
            assert_eq!(copies, 1, "the log wrote its script once per tick");
            let after = CutscenesInRooms::decode(&mut Reader::new(&bytes)).expect("the log decodes");
            assert_eq!(after, log, "the log with two scripts did not survive the wire");
        }

        /// A rollback into the MIDDLE of a beat restores its picture.
        ///
        /// Rebuild presentation from decoded runtime state and require it to
        /// match mid-beat, where no `BeatEntered` event will fire again.
        #[test]
        fn a_restore_mid_beat_restores_the_picture_it_was_showing() {
            let script = CutsceneScript::new(
                "banner_scene",
                vec![
                    CutsceneBeat::Banner {
                        text: "CHAPTER ONE".into(),
                        seconds: 4.0,
                    },
                    CutsceneBeat::CameraPan {
                        target: [120.0, 340.0],
                        seconds: 2.0,
                        zoom: None,
                    },
                ],
            );
            let mut runtime = CutsceneRuntime::new(script);
            // Two ticks in: PAST the entry frame, which is the whole point.
            runtime.tick(1.0, false);
            runtime.tick(0.5, false);
            assert!(
                runtime.elapsed > 0.0,
                "the fixture must be mid-beat or it tests the case that already worked"
            );

            let before = ActiveCutscene::playing(runtime, None);
            let before = before.iter().next().unwrap();
            assert!(
                before.presentation.banner.is_some(),
                "the fixture is not showing anything, so restoring it proves nothing"
            );

            let after = round_trip(&ActiveCutscene::playing(before.runtime.clone(), None));
            let restored = after
                .iter()
                .next()
                .expect("the runtime round-trips")
                .runtime
                .presentation();
            assert_eq!(
                restored, before.presentation,
                "the picture did not survive a mid-beat restore. This is the \
                 failure the old snapshot could not see: `runtime` round-tripped \
                 and the banner did not come back, because `BeatEntered` only \
                 fires on the tick a beat begins"
            );
            // Countdown is derived from authored duration minus restored elapsed time.
            let (_, remaining) = restored.banner.expect("a banner beat is current");
            assert!(
                (remaining - 2.5).abs() < 1e-4,
                "the restored banner has {remaining}s left, not the 2.5 its \
                 authored duration minus its elapsed time says"
            );
        }

        /// Advancing to a beat with no dialogue clears the previous dialogue presentation.
        #[test]
        fn advancing_off_a_dialogue_takes_the_dialogue_with_it() {
            let script = CutsceneScript::new(
                "talk_then_pan",
                vec![
                    CutsceneBeat::Dialogue {
                        to: None,
                        speaker_character_id: String::new(),
                        speaker: "Alice".into(),
                        text: "Look at that.".into(),
                    },
                    CutsceneBeat::CameraPan {
                        target: [10.0, 20.0],
                        seconds: 1.0,
                        zoom: None,
                    },
                ],
            );
            let mut runtime = CutsceneRuntime::new(script);
            runtime.tick(0.0, false);
            assert!(
                runtime.presentation().dialogue.is_some(),
                "the dialogue beat is not current, so the advance proves nothing"
            );
            // Dismiss it: dialogue does not auto-advance.
            runtime.tick(0.016, true);
            let after = runtime.presentation();
            assert!(
                after.dialogue.is_none(),
                "the dialogue survived into the camera beat — the overlay would \
                 keep showing a line nobody is saying"
            );
            assert_eq!(after.camera.and_then(|camera| camera.to), Some([10.0, 20.0]));
        }

        /// A pan holds through the beats after it, a second pan goes from the
        /// first target, and a release eases back to the follow.
        #[test]
        fn a_pan_holds_until_it_is_released() {
            let script = CutsceneScript::new(
                "look_over_there",
                vec![
                    CutsceneBeat::CameraPan { target: [100.0, 50.0], seconds: 1.0, zoom: None },
                    CutsceneBeat::Dialogue { to: None, speaker_character_id: "npc_creator".into(), speaker: "Creator".into(), text: "There.".into() },
                    CutsceneBeat::CameraPan { target: [300.0, 50.0], seconds: 0.0, zoom: None },
                    CutsceneBeat::CameraRelease { seconds: 1.0 },
                ],
            );
            let mut runtime = CutsceneRuntime::new(script);
            runtime.tick(0.5, false);
            let halfway = runtime.presentation().camera.expect("the pan directs the camera");
            assert_eq!((halfway.from, halfway.to, halfway.progress), (None, Some([100.0, 50.0]), 0.5));
            assert_eq!(halfway.center([0.0, 50.0]), [50.0, 50.0], "eased halfway from the follow");
            runtime.tick(0.6, false);
            let held = runtime.presentation();
            assert!(held.dialogue.is_some(), "the dialogue beat is current");
            assert_eq!(held.camera.map(|camera| camera.center([0.0, 0.0])), Some([100.0, 50.0]), "the pan holds");
            runtime.tick(0.016, true);
            // A zero-second pan is a cut: it passes on the tick it starts, and
            // the release starts from where it cut to.
            runtime.tick(0.0, false);
            let release = runtime.presentation().camera.expect("the release directs the camera");
            assert_eq!((release.from, release.to, release.progress), (Some([300.0, 50.0]), None, 0.0));
            runtime.tick(0.5, false);
            assert_eq!(runtime.presentation().camera.map(|camera| camera.center([100.0, 50.0])), Some([200.0, 50.0]));
            runtime.tick(0.6, false);
            assert_eq!(runtime.presentation().camera, None, "released, and the cutscene is over");
        }

        /// Every beat variant survives, because a codec that silently loses
        /// one plays a different cutscene after a rewind.
        #[test]
        fn a_playing_cutscene_survives_the_wire() {
            let script = CutsceneScript::new(
                "intro",
                vec![
                    CutsceneBeat::Wait { seconds: 0.5 },
                    CutsceneBeat::Dialogue {
                        to: None,
                        speaker_character_id: "npc_creator".into(),
                        speaker: "Creator".into(),
                        text: "Wait.".into(),
                    },
                    CutsceneBeat::CameraPan {
                        target: [12.0, -3.5],
                        seconds: 1.25,
                        zoom: None,
                    },
                    CutsceneBeat::Fade {
                        from_alpha: 0.0,
                        to_alpha: 1.0,
                        seconds: 0.4,
                    },
                    CutsceneBeat::SetFlag {
                        id: "seen_intro".into(),
                        on: true,
                    },
                    CutsceneBeat::Banner {
                        text: "Three years later…".into(),
                        seconds: 2.0,
                    },
                    CutsceneBeat::Fall { character: "npc_creator".into() },
                    CutsceneBeat::Command { line: "actor.release npc_lab_raider".into() },
                    CutsceneBeat::WaitFor { condition: "actor.gone npc_lab_raider".into(), seconds_at_most: 6.0 },
                    CutsceneBeat::CameraRelease { seconds: 0.75 },
                ],
            )
            .with_seen_flag("seen_intro");
            let mut runtime = CutsceneRuntime::new(script);
            runtime.settings.skip_hold_seconds = 0.37;
            runtime.beat_index = 3;
            runtime.elapsed = 0.125;
            let before = ActiveCutscene::playing(runtime, None);
            let after = round_trip(&before);
            assert_eq!(after, before);
        }

        /// The absent case, which is what most frames encode.
        #[test]
        fn no_cutscene_survives_the_wire() {
            let before = ActiveCutscene::default();
            assert!(!round_trip(&before).is_playing());
        }

        /// Unknown beat tags are refused rather than defaulted.
        #[test]
        fn an_unknown_beat_tag_is_refused_rather_than_defaulted() {
            let mut bytes = Vec::new();
            put_u32(&mut bytes, 1);
            put_str(&mut bytes, "intro");
            put_bool(&mut bytes, false);
            put_u32(&mut bytes, 1);
            put_u32(&mut bytes, 99);
            let mut reader = Reader::new(&bytes);
            assert!(ActiveCutscene::decode(&mut reader).is_none());
        }
    }
}

// Domain-owned rollback declaration; the host supplies the backend registrar.
mod rollback_registration;
pub use rollback_registration::register_rollback_state;
