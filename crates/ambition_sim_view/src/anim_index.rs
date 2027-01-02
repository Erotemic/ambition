//! The actor and boss animation views.
//! Actor pose clocks advance each tick. Clip requests use the final pose for the frame.

use std::{fmt, sync::Arc};

use bevy::ecs::entity::EntityHashMap;
use bevy::prelude::{Entity, Query, Res, ResMut, Resource, Time, With};

use crate::live_room_rows::{LiveRoomRow, LiveRoomRows};

use ambition_character_sprites::{FighterClipFacts, GuardBreakBeat};
use ambition_characters::actor::ai::ActorStatus;
use ambition_combat::actor_tuning::ActorConfig;
use ambition_combat::components::{ActorIdentity, FeatureId};
use ambition_combat::hurtbox_resolution::{BodyReactionClock, ReactionBeat};
use ambition_combat::moveset::MovePlayback;
use ambition_entity_catalog::MoveSpec;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::BodyKinematics;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms};
use ambition_sprite_sheet::character::{ActorAnimOverride, CharacterAnim};

/// Required body components for the actor pose and appearance indexes.
pub type ActorSpriteBody = (
    With<ActorIdentity>,
    With<ActorStatus>,
    With<ambition_characters::actor::BodyHealth>,
    With<BodyKinematics>,
    With<ae::BodyGroundState>,
    With<ae::BodyMotionFacts>,
    With<ae::BodyFlightState>,
    With<ae::BodyModeState>,
    With<ae::BodyEnvironmentContact>,
    With<ae::BodyAbilities>,
    With<ae::BodyShieldState>,
);

/// Movement and action facts used to select an actor's pose.
#[derive(bevy::ecs::query::QueryData)]
pub(crate) struct ActorPoseData {
    pub body: Entity,
    pub feature_id: &'static FeatureId,
    pub kin: &'static BodyKinematics,
    pub health: &'static ambition_characters::actor::BodyHealth,
    pub combat: &'static ambition_characters::actor::BodyCombat,
    pub config: &'static ActorConfig,
    /// The body's own moveset. With `playback` it gives the swing
    /// (`melee_swing_of`).
    pub moveset: Option<&'static ambition_combat::moveset::ActorMoveset>,
    pub ground: &'static ambition_platformer2d_core::BodyGroundState,
    /// The published semantic movement facts (ADR 0024) — maneuver reads
    /// (dash/blink/wall/ledge/dodge/glide) come from here, never from policy
    /// internals.
    pub motion_facts: &'static ae::BodyMotionFacts,
    pub flight: &'static ambition_platformer2d_core::BodyFlightState,
    pub body_mode: &'static ambition_platformer2d_core::BodyModeState,
    pub env_contact: &'static ambition_platformer2d_core::BodyEnvironmentContact,
    pub abilities: &'static ambition_platformer2d_core::BodyAbilities,
    pub shield: &'static ambition_platformer2d_core::BodyShieldState,
    /// The movement policy, for the body's own top speed (the sprint row).
    pub model: Option<&'static ae::MotionModel>,
    /// Movement-driven presentation overlays (wall-jump / dash-startup / landing /
    /// shoot poses), shared with the player. `Option` so an actor spawned without
    /// the component (a legacy / bespoke path) still animates its base ladder —
    /// it just shows no overlays (fable review §A9).
    pub anim: Option<&'static ambition_characters::actor::BodyAnimFacts>,
    /// The body's own resolved reference basis, so the locomotion metric is
    /// measured along ITS run axis rather than world-x.
    ///
    /// not the global `GravityField`: that is a per-tick mirror of the PRIMARY body's frame, so
    /// every NPC in a localized-gravity zone would be animated against the player's gravity.
    pub frame: Option<&'static ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    /// Content-driven pose PIN. When present it wins over the picked pose — a
    /// content state machine (e.g. a shelled enemy's withdraw cycle) uses it to
    /// show a pose the disposition-agnostic picker can't infer. `Option`, so an
    /// ordinary actor is picked exactly as before.
    pub anim_override: Option<&'static ActorAnimOverride>,
    /// A rider sits its mount (`crate::pose_view::seated`).
    pub riding: bevy::prelude::Has<ambition_mount::RidingOn>,
    pub playback: Option<&'static ambition_combat::moveset::MovePlayback>,
    pub control: Option<&'static ambition_characters::control::ActorControl>,
    pub unmirrored: bevy::prelude::Has<ae::Unmirrored>,
}

#[derive(bevy::ecs::query::QueryData)]
pub(crate) struct ActorClipData {
    body: Entity,
    kin: &'static BodyKinematics,
    combat: &'static ambition_characters::actor::BodyCombat,
    clocks: (
        Option<&'static BodyReactionClock>,
        Option<&'static ambition_combat::hurtbox_resolution::BodyPoseClock>,
    ),
    motion_facts: &'static ae::BodyMotionFacts,
    frame: Option<&'static ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    ground: &'static ae::BodyGroundState,
    jump: Option<&'static ae::BodyJumpState>,
    shield: &'static ae::BodyShieldState,
    anim: Option<&'static ambition_characters::actor::BodyAnimFacts>,
    control_holds: Option<&'static ambition_characters::control::ControlHolds>,
    playback: Option<&'static ambition_combat::moveset::MovePlayback>,
    anim_override: Option<&'static ActorAnimOverride>,
    pinned: Option<&'static ambition_sprite_sheet::character::PinnedRow>,
    death_beat: Option<&'static ambition_combat::components::DeathBeat>,
    // The body's death styles: the row a chosen death plays.
    caps: Option<&'static ambition_combat::CombatCapabilities>,
    target: Option<&'static ambition_combat::components::ActorTarget>,
    holds_item: bevy::prelude::Has<ambition_combat::held_items::HeldItem>,
}

/// One actor's resolved animation frame for the renderer: the chosen anim plus
/// the bits the per-frame apply needs that aren't in the anim itself — world
/// position (for localized-gravity facing) and facing sign.
#[derive(Clone, Debug)]
pub struct ActorAnimFrame {
    pub room: Option<LiveRoomInstance>,
    pub anim: CharacterAnim,
    pub opacity: f32,
    pub conversation_held: bool,
    pub pos: ae::Vec2,
    /// The side the body is DRAWN toward ([`ae::mirror_side`]), not its facing:
    /// an [`ae::Unmirrored`] body reads `+1` while it faces left.
    pub facing: f32,
    /// The body's own toward-feet direction, from its resolved frame (the
    /// default down for a body with none). The facing flip reads it, so the
    /// render does not resolve gravity a second time.
    pub gravity_dir: ae::Vec2,
    /// The authored clip the body's ACTIVE MOVE asks to be drawn as, with
    /// its fallbacks, or `None` when no move is playing.
    ///
    /// sprite redirect P0. `anim` is a [`CharacterAnim`] — 56 semantic body
    /// states — and the new fighter sheets carry rows it has no variant for
    /// (`smash_forward`, `air_dodge`, `tumble`, `tech_roll`). `MoveSpec` already
    /// names its clip and its fallback chain and says its timeline is
    /// authoritative for gameplay AND presentation, so the read-model carries
    /// the request and the renderer resolves it against the sheet it is about
    /// to draw.
    ///
    /// it is a REQUEST, not a row. Whether `smash_forward` exists is a
    /// question about one sheet, so it is answered at the draw
    /// (`CharacterAnimator::request_clip`) and never here — that is the same
    /// rule `AnimRow` binding follows everywhere else.
    ///
    /// and `anim` stays populated, because it is what a sheet with none of
    /// the chain draws. A body playing a move is still semantically in a pose.
    pub clip: Option<ClipRequest>,
    /// This body's SMASH CHARGE, `None` when it is not charging.
    ///
    /// Normalized `0..=1`: it appears when the hold latches, rises to `1.0` at
    /// maximum, and goes back to `None` the instant the move releases — so
    /// latched / building / loaded / released are all readable from this one
    /// value. Resolved by simulation (`MovePlayback::smash_charge_fraction`).
    ///
    /// ⛔ presentation must not re-derive it from move names or Startup
    /// progress: a tapped smash and a fully held one share both.
    pub move_charge: Option<f32>,
    /// The state that has this body's control away and has a look of its own:
    /// the twin of `BodyPoseView::hold`, so a fighter on this road crackles,
    /// is ice and dims as a player body does.
    pub hold: crate::ReactionHold,
    /// How the body is drawn while it goes through a door or a gate: the twin
    /// of the `PassageLookView` beside a player body's `BodyPoseView`, here
    /// because a possessed body and an NPC take this road. `None` outside a
    /// passage. Set by `rebuild_passage_views`, with the passage's row.
    pub passage_look: Option<crate::PassageLookView>,
    /// The body's last stop on the ground: the player road's rule
    /// ([`crate::StopClock`]), so a fighter stops as the player does.
    pub stop: crate::StopClock,
    /// The body's last turn on the ground: the player road's rule
    /// ([`crate::TurnClock`]), so a fighter turns as the player does.
    pub turn: crate::TurnClock,
    /// The body speaks now, and is drawn so in any posture.
    pub talk: Option<crate::talking::TalkPose>,
}

/// One owner's part of a [`ClipRequest`]: its rows in preference order (a
/// row and its aliases) and the facts it carries for whichever of them the
/// sheet draws. An alias never changes the owner, so a fallback row drawn for
/// a move still runs on the move's phase.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipCandidate {
    rows: ClipRows,
    /// The clock supplied by the owner. `None` uses the sheet's clock.
    pub time: Option<ClipTime>,
    /// The row is the picture of the body above the hips, and this is the
    /// pose of its legs: what the body does under the move (it walks, runs,
    /// jumps or falls). `None`: the row is the whole body. See
    /// `WindowTag::UpperBody`.
    pub legs: Option<ambition_sprite_sheet::character::CharacterAnim>,
    /// A whole-body turn keeps this gait clock for the return to locomotion.
    pub gait: Option<ambition_sprite_sheet::character::CharacterAnim>,
    /// Which occurrence of its event the row pictures, when the event can
    /// repeat on the same row: a hit's picture names the body's count of
    /// registered strikes (`BodyCombat::struck_occurrence`), so a second hit
    /// starts the row again. `None`: the row keeps its place while asked for.
    pub occurrence: Option<u32>,
    /// The candidate ends when its row's authored end is reached on a
    /// non-looping `Seconds` clock, and the body's own pose is drawn: a
    /// picture that outlasts its gameplay hold (a landing) is asked for over
    /// a window longer than any row, and must not then hold its last frame.
    pub yields_at_end: bool,
    /// A scene holds the pose and lets the face speak.
    pub talking_face: bool,
    /// The pose whose transitions its rows take: the carriage blend into it
    /// and the follow-through it sets off ([`CharacterAnim::blends_in`],
    /// [`CharacterAnim::follow_through`]). A landing's row is the landing's
    /// beat and a recoil's the hit's, whether the sheet draws it from a pose
    /// or a named row. `None`: drawn sharp, as a strike is.
    ///
    /// [`CharacterAnim::blends_in`]: ambition_sprite_sheet::character::CharacterAnim::blends_in
    /// [`CharacterAnim::follow_through`]: ambition_sprite_sheet::character::CharacterAnim::follow_through
    pub beat: Option<ambition_sprite_sheet::character::CharacterAnim>,
}

impl ClipCandidate {
    fn new(rows: ClipRows) -> Self {
        Self { rows, time: None, legs: None, gait: None, occurrence: None, yields_at_end: false, talking_face: false, beat: None }
    }

    /// The row names in preference order.
    pub fn rows(&self) -> impl Iterator<Item = &str> {
        self.rows.iter()
    }
}

/// Each candidate has at least one row.
#[derive(Clone)]
enum ClipRows {
    One(&'static str),
    Chain(&'static [&'static str]),
    Move(Arc<MoveSpec>),
    Owned(Box<[String]>),
}

impl ClipRows {
    fn chain(rows: &'static [&'static str]) -> Option<Self> {
        (!rows.is_empty()).then_some(Self::Chain(rows))
    }

    fn iter(&self) -> impl Iterator<Item = &str> {
        let (first, static_rows, owned_rows): (Option<&str>, &[&str], &[String]) = match self {
            Self::One(row) => (Some(row), &[], &[]),
            Self::Chain(rows) => (None, rows, &[]),
            Self::Move(spec) => (Some(&spec.clip.clip), &[], &spec.clip.fallbacks),
            Self::Owned(rows) => (None, &[], rows),
        };
        first.into_iter().chain(static_rows.iter().copied()).chain(owned_rows.iter().map(String::as_str))
    }
}

impl PartialEq for ClipRows {
    fn eq(&self, other: &Self) -> bool {
        matches!((self, other), (Self::Move(a), Self::Move(b)) if Arc::ptr_eq(a, b))
            || self.iter().eq(other.iter())
    }
}

impl fmt::Debug for ClipRows {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// The rows a body asks to be drawn in: candidates in preference order, each
/// with its own clock, legs, occurrence and end. See [`ActorAnimFrame::clip`].
///
/// The sheet draws the first row of the flattened chain it has; the facts of
/// that row's OWNER apply. A candidate placed ahead (a held charge, a content
/// pin) leaves the payload of every candidate behind it intact, so a sheet
/// without the upper row draws the lower one exactly as that owner asked.
///
/// A request keeps the prepared move or the static row names for the frame.
/// The selected sheet resolves the names against its current row index.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipRequest {
    /// Never empty.
    candidates: Vec<ClipCandidate>,
}

/// The position of a clip on its requester's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClipTime {
    Phase(f32),
    Seconds { elapsed: f32, looping: bool },
    /// The body's action age. The selected row supplies the loop rule.
    ActionSeconds(f32),
    /// The sheet's own clock, round and round: a stance held for as long as
    /// the body is in it (a guard), not a beat with an end.
    Looping,
}

impl ClipRequest {
    pub(crate) fn distance_gait(
        clock: Option<&ambition_combat::hurtbox_resolution::BodyPoseClock>,
        anim: CharacterAnim,
        free: bool,
    ) -> Option<Self> {
        if !free || !matches!(anim, CharacterAnim::Idle | CharacterAnim::Walk | CharacterAnim::Run | CharacterAnim::Sprint) {
            return None;
        }
        let (row, elapsed) = clock?.distance_gait()?;
        let beat = match row {
            "sprint" => CharacterAnim::Sprint,
            "run" => CharacterAnim::Run,
            _ => CharacterAnim::Walk,
        };
        Some(Self::only(row).timed(ClipTime::Seconds { elapsed, looping: true }).with_beat(beat))
    }

    /// Put a content pin ahead of the body's request, on the pin's clock.
    ///
    /// A `crouched` body is drawn crouched: each pinned row gives way to its
    /// crouched variant ([`ambition_sprite_sheet::character::stance_row`]), and a sheet with none
    /// draws the body's own request (its crouch). A pinned standing row would
    /// be drawn feet-first on the crouched box, at full height. The variants
    /// use the pin's clock; the base request behind them keeps its own.
    ///
    /// A pin made [`PinnedRow::pin_over_legs`](ambition_sprite_sheet::character::PinnedRow::pin_over_legs)
    /// draws only the upper body: over a body that walks, runs or falls
    /// (`legs`, when [`legs_go_on_under`]) the legs keep that pose. The mask is
    /// the pin's, so it applies only when a pinned row is drawn.
    pub fn with_pin(
        base: Option<Self>,
        pin: Option<&ambition_sprite_sheet::character::PinnedRow>,
        crouched: bool,
        legs: Option<ambition_sprite_sheet::character::CharacterAnim>,
    ) -> Option<Self> {
        let Some(pin) = pin.filter(|pin| pin.is_pinned()) else { return base; };
        let rows = pin.rows.iter().map(|row| ambition_sprite_sheet::character::stance_row(row, crouched)).collect();
        let mut pinned = ClipCandidate::new(ClipRows::Owned(rows));
        #[cfg(feature = "simulation")]
        {
            pinned.talking_face = pin.looping && pin.written_by(
                ambition_platformer2d_actor::body::direction::POSE_ROW_WRITER,
            );
        }
        pinned.time = Some(if pin.phase {
            ClipTime::Phase(pin.elapsed)
        } else {
            ClipTime::Seconds { elapsed: pin.elapsed, looping: pin.looping }
        });
        pinned.legs = legs.filter(|legs| pin.over_legs && legs_go_on_under(*legs));
        let mut candidates = base.map_or_else(Vec::new, |base| base.candidates);
        candidates.insert(0, pinned);
        Some(Self { candidates })
    }

    /// The request of a body with an item in its hand. Each candidate gets the
    /// holding variants of its rows ([`holding_row`]) in front of it, on its own
    /// clock. A `free` body that idles or walks with no request asks for the
    /// variant of its pose, so a sheet with none draws the pose as before.
    ///
    /// [`holding_row`]: ambition_sprite_sheet::character::holding_row
    pub fn with_item_in_hand(base: Option<Self>, anim: CharacterAnim, free: bool) -> Option<Self> {
        use ambition_sprite_sheet::character::holding_row;
        let Some(base) = base else {
            let row = free.then(|| holding_row(anim.row_name())).flatten()?;
            return Some(Self::only(row).timed(ClipTime::Looping).with_beat(anim));
        };
        let mut candidates = Vec::with_capacity(base.candidates.len() * 2);
        for candidate in base.candidates {
            let rows: Box<[String]> = candidate.rows().filter_map(holding_row).map(str::to_owned).collect();
            if !rows.is_empty() {
                candidates.push(ClipCandidate { rows: ClipRows::Owned(rows), ..candidate.clone() });
            }
            candidates.push(candidate);
        }
        Some(Self { candidates })
    }

    /// The candidate that owns `row`: the first whose rows name it.
    pub fn owner(&self, row: &str) -> Option<&ClipCandidate> {
        self.candidates.iter().find(|candidate| candidate.rows().any(|name| name == row))
    }

    /// The clock of the row the animator selected, before facing.
    pub fn time_for_row(&self, row: &str) -> Option<ClipTime> {
        self.owner(row).and_then(|owner| owner.time)
    }

    /// The candidates, in preference order.
    pub fn candidates(&self) -> &[ClipCandidate] {
        &self.candidates
    }

    /// Select a row and its owner together. An alias can bind a row whose
    /// name differs from the request. An expired candidate yields to the
    /// next candidate with a drawable row.
    pub fn bind_to(
        &self,
        sheet: &ambition_sprite_sheet::character::sheets::CharacterSheetSpec,
    ) -> Option<(usize, &ClipCandidate)> {
        self.candidates.iter().find_map(|candidate| {
            let slot = sheet.clip_slot(candidate.rows())?;
            let ended = candidate.yields_at_end
                && matches!(
                    candidate.time,
                    Some(ClipTime::Seconds { elapsed, looping: false })
                        if elapsed >= sheet.duration_secs_at(slot)
                );
            (!ended).then_some((slot, candidate))
        })
    }

    /// The first row asked for.
    pub fn clip(&self) -> &str {
        self.head().rows().next().expect("a candidate names at least one row")
    }

    /// The first candidate.
    pub fn head(&self) -> &ClipCandidate {
        &self.candidates[0]
    }

    fn head_mut(&mut self) -> &mut ClipCandidate {
        &mut self.candidates[0]
    }

    /// The same request with its first candidate on `time`.
    pub fn timed(mut self, time: ClipTime) -> Self {
        self.head_mut().time = Some(time);
        self
    }

    pub(super) fn with_beat(mut self, beat: CharacterAnim) -> Self {
        self.head_mut().beat = Some(beat);
        self
    }

    pub(super) fn with_gait(mut self, gait: Option<ambition_sprite_sheet::character::CharacterAnim>) -> Self {
        self.head_mut().gait = gait;
        self
    }

    /// Build a request from a static preference chain — the shape
    /// `ambition_character_sprites::body_state_clip` answers in.
    pub fn from_chain(chain: &'static [&'static str]) -> Option<Self> {
        Some(Self { candidates: vec![ClipCandidate::new(ClipRows::chain(chain)?)] })
    }

    /// Carry the clock of the body state selected for this frame.
    pub(crate) fn from_body_state(
        facts: &ae::BodyMotionFacts,
        mut fighter: FighterClipFacts,
        shield: Option<&ae::BodyShieldState>,
        struck_occurrence: u32,
        reaction_clock: Option<&BodyReactionClock>,
    ) -> Option<Self> {
        let guard_break = shield.and_then(|shield| shield.break_clock())
            .map(|clock| (GuardBreakBeat::from_phase(clock.phase()), clock));
        fighter.guard_break = guard_break.map(|(beat, _)| beat);
        fighter.parrying = shield.is_some_and(|shield| shield.parrying());
        fighter.guard_stunned = shield.is_some_and(|shield| shield.stun_timer > 0.0);
        let Some(chain) = ambition_character_sprites::body_state_clip(facts, fighter) else {
            return facts.kernel_clip.map(Self::only);
        };
        if let Some((beat, clock)) = guard_break.filter(|(beat, _)| beat.clip_chain() == chain) {
            return Self::guard_break(chain, beat, clock);
        }
        let mut request = Self::from_chain(chain)?;
        // A floor recovery's row runs on the recovery's own action time and
        // restarts for each new one (ACT3), not on the sheet clock.
        if let Some(getup) = facts.getup.filter(|getup| chain == ambition_character_sprites::recovery_clip(getup.kind)) {
            let owner = request.head_mut();
            owner.occurrence = Some(u32::from(getup.occurrence));
            owner.time = Some(ClipTime::ActionSeconds(getup.elapsed));
            // A sheet with no `getup` lay down with its death, so it stands up
            // the same way: that row from its end to its start.
            use ae::movement::knockdown::GetupKind::{Getup, GetupAttack};
            if let (Getup | GetupAttack, Some((first, rest))) = (getup.kind, chain.split_first()) {
                let standing = request.head().clone();
                let row = |rows| ClipCandidate { rows, ..standing.clone() };
                let mut rising = row(ClipRows::One("death"));
                rising.time = Some(ClipTime::Phase(1.0 - getup.phase()));
                request.candidates = vec![row(ClipRows::One(first)), rising];
                request.candidates.extend(ClipRows::chain(rest).map(row));
            }
        }
        // A ground roll's row runs on the roll's progress, travel and endlag
        // together, so the drawn roll ends when the roll does.
        if let Some(progress) = facts.dodge_roll_progress.filter(|_| chain.first().is_some_and(|row| row.starts_with("roll"))) {
            request.head_mut().time = Some(ClipTime::Phase(progress));
        }
        // A getup from a ledge runs on the getup's own progress, whatever its
        // authored time.
        if let Some(ledge) = facts.ledge.filter(|ledge| {
            ledge.climbing && chain == ambition_character_sprites::ledge_getup_clip(ledge.getup_kind)
        }) {
            request.head_mut().time = Some(ClipTime::Phase(ledge.progress));
        }
        if let Some(beat) = ambition_character_sprites::reaction_beat_for_clip(chain) {
            let owner = request.head_mut();
            if let Some(clock) = reaction_clock {
                let (occurrence, elapsed) = clock.sample(beat, struck_occurrence);
                owner.occurrence = Some(occurrence);
                owner.time = Some(ClipTime::ActionSeconds(elapsed));
            } else if beat != ReactionBeat::Tumble {
                owner.occurrence = Some(struck_occurrence);
            }
            owner.beat = (beat == ReactionBeat::Recoil).then_some(CharacterAnim::Hit);
        }
        Some(request)
    }

    fn guard_break(
        chain: &'static [&'static str],
        beat: GuardBreakBeat,
        clock: ae::body_clusters::ShieldBreakClock,
    ) -> Option<Self> {
        let timed = |rows, age| {
            let mut candidate = ClipCandidate::new(rows);
            candidate.time = Some(ClipTime::ActionSeconds(age));
            candidate.occurrence = Some(clock.occurrence);
            candidate
        };
        let (row, mut fallback) = chain.split_first()?;
        let age = (clock.elapsed_s - beat.start_phase() * clock.duration_s).max(0.0);
        let mut candidates = vec![timed(ClipRows::One(row), age)];
        if beat == GuardBreakBeat::Launch {
            // Hold the first fall pose if the sheet has no launch row.
            let (fall, rest) = fallback.split_first()?;
            candidates.push(timed(ClipRows::One(fall), 0.0));
            fallback = rest;
        }
        candidates.push(timed(ClipRows::chain(fallback)?, clock.elapsed_s));
        Some(Self { candidates })
    }

    /// The landing's picture, on the seconds since the touchdown
    /// ([`BodyAnimFacts::land_picture_secs`]), while the body is still on the
    /// ground in a landing or standing pose. Its gameplay hold (the
    /// `LandHard`/`LandRecovery` pose) is shorter than the authored row, and
    /// the row used to be cut where the hold ended. Anything the body does
    /// next (walk, crouch, jump, a move) is another pose and ends it.
    ///
    /// A soft landing asks for `land` first: `land_recovery`, which it drew
    /// before, is the settle a stop and a getup share.
    pub fn landing(
        facts: Option<&ambition_characters::actor::BodyAnimFacts>,
        anim: ambition_sprite_sheet::character::CharacterAnim,
        free: bool,
        on_ground: bool,
    ) -> Option<Self> {
        use ambition_sprite_sheet::character::CharacterAnim::{Idle, LandHard, LandRecovery};
        let (elapsed, hard) = facts?.land_picture_secs()?;
        if !(free && on_ground && matches!(anim, Idle | LandHard | LandRecovery)) {
            return None;
        }
        let mut request = Self::from_chain(if hard { &["land_hard", "land_recovery"] } else { &["land", "land_recovery"] })?
            .timed(ClipTime::Seconds { elapsed, looping: false });
        request.head_mut().yields_at_end = true;
        request.head_mut().beat = Some(if hard { LandHard } else { LandRecovery });
        Some(request)
    }

    /// Keep the prepared move and its source phase for this frame.
    pub fn for_move(playback: &MovePlayback) -> Self {
        if playback.spec.clip.clip == "blink_out" {
            let transit = playback.spec.events.iter().find(|event| {
                matches!(&event.kind, ambition_entity_catalog::MoveEventKind::Effect(effect)
                    if effect.key == ambition_entity_catalog::smash_teleport::TELEPORT)
            });
            if let Some(transit) = transit.filter(|event| playback.t >= event.at_s) {
                return Self::only("blink_in").timed(ClipTime::Seconds {
                    elapsed: playback.t - transit.at_s,
                    looping: false,
                });
            }
        }
        let candidate = ClipCandidate::new(ClipRows::Move(Arc::clone(&playback.spec)));
        Self { candidates: vec![candidate] }.timed(ClipTime::Phase(playback.phase()))
    }

    /// A catch replaces the reach and its missed recovery. A throw or a pummel
    /// still owns its own motion. New actions take priority over a release.
    pub(crate) fn combat_action(
        playback: Option<&MovePlayback>,
        facts: Option<&ambition_characters::actor::BodyAnimFacts>,
        legs: Option<CharacterAnim>,
        anim: CharacterAnim,
        free: bool,
    ) -> Option<Self> {
        use ambition_characters::actor::body::{CaptureReaction, CAPTURE_REACTION_SECS};
        if let Some(playing) = playback.filter(|p| !p.settled()) {
            if facts.is_some_and(|f| f.holding) && playing.spec.windows.iter().any(|window| {
                window.sustain_effect.as_ref().is_some_and(|effect|
                    effect.key == ambition_entity_catalog::smash_capture::CAPTURE_ATTEMPT)
            }) {
                return Self::from_chain(&["grab_hold", "grab", "idle"]);
            }
            return Some(Self::for_move(playing).over_legs(legs));
        }
        let facts = facts?;
        let (beat, elapsed) = facts.capture_reaction?;
        let released = free && !facts.held && !facts.holding && anim == CharacterAnim::Idle;
        let chain: &'static [&'static str] = match beat {
            CaptureReaction::Pummel if facts.held => &["grabbed_pummel", "grabbed", "hit"],
            CaptureReaction::Escape if released => &["grab_escape", "idle"],
            CaptureReaction::Release if released => &["grab_release", "idle"],
            _ => return None,
        };
        Some(Self::from_chain(chain)?.timed(ClipTime::Phase(elapsed / CAPTURE_REACTION_SECS)))
    }

    pub(crate) fn movement_blink(
        anim: CharacterAnim,
        facts: Option<&ambition_characters::actor::BodyAnimFacts>,
    ) -> Option<Self> {
        let facts = facts.filter(|facts| anim == CharacterAnim::BlinkIn && facts.blink_arrival_left > 0.0)?;
        Some(Self::only("blink_in").timed(ClipTime::Seconds {
            elapsed: ambition_characters::actor::body::BLINK_ARRIVAL_POSE_SECS - facts.blink_arrival_left,
            looping: false,
        }))
    }

    pub(crate) fn air_jump(
        facts: Option<&ambition_characters::actor::BodyAnimFacts>,
        anim: CharacterAnim,
        free: bool,
    ) -> Option<Self> {
        use ambition_characters::actor::body::AIR_JUMP_PICTURE_SECS;
        let facts = facts?;
        if !free || !matches!(anim, CharacterAnim::Jump | CharacterAnim::Fall) {
            return None;
        }
        let candidate = |row, left, yields_at_end| {
            let mut clip = ClipCandidate::new(ClipRows::One(row));
            clip.time = Some(ClipTime::Seconds {
                elapsed: AIR_JUMP_PICTURE_SECS - left,
                looping: false,
            });
            clip.yields_at_end = yields_at_end;
            clip
        };
        let mut candidates = Vec::new();
        if facts.air_jump_fall_picture_left > 0.0 {
            candidates.push(candidate("double_jump_fall", facts.air_jump_fall_picture_left, true));
        }
        if facts.air_jump_picture_left > 0.0 {
            candidates.push(candidate("double_jump", facts.air_jump_picture_left, anim == CharacterAnim::Fall));
        }
        (!candidates.is_empty()).then_some(Self { candidates })
    }

    /// The same request, with its rows as the picture of the upper body and
    /// `legs` as the pose of the legs under them.
    pub fn over_legs(mut self, legs: Option<ambition_sprite_sheet::character::CharacterAnim>) -> Self {
        for candidate in &mut self.candidates {
            candidate.legs = legs;
        }
        self
    }

    /// The chain in preference order, every candidate's rows in turn. Feed
    /// straight to `CharacterAnimator::request_clip`.
    pub fn chain(&self) -> impl Iterator<Item = &str> {
        self.candidates.iter().flat_map(ClipCandidate::rows)
    }

    /// The same request with `clip` tried FIRST, on the sheet's clock, and
    /// every candidate this request already had kept behind it as it was.
    ///
    /// A body state that outranks the move's own row (a held charge) says so
    /// this way rather than by replacing the chain: a sheet that does not
    /// author the new row draws what the move wanted, on the move's phase.
    pub fn ahead_of(mut self, clip: &'static str) -> Self {
        self.candidates.insert(0, ClipCandidate::new(ClipRows::One(clip)));
        self
    }

    /// Request one row from loaded content.
    pub fn named(clip: String) -> Self {
        Self { candidates: vec![ClipCandidate::new(ClipRows::Owned(Box::new([clip])))] }
    }

    /// A request for `clip` alone — the head of a chain a body state names when
    /// no move is naming one.
    pub fn only(clip: &'static str) -> Self {
        Self { candidates: vec![ClipCandidate::new(ClipRows::One(clip))] }
    }

    /// The death row of a dead body, by how much of its beat has passed: the
    /// clip of the style `beat` chose, else the plain row. The row takes the
    /// time the beat gives it (`DeathBeat::row_s`), whatever its sheet says.
    fn death(
        beat: &ambition_combat::components::DeathBeat,
        caps: Option<&ambition_combat::CombatCapabilities>,
    ) -> Option<Self> {
        use ambition_combat::components::GravePhase;
        let grave = caps.and_then(|caps| caps.digs_out).map_or(GravePhase::Lying, |digs| beat.grave_phase(&digs));
        let (rows, phase) = match grave {
            GravePhase::Sinking(phase) => (ClipRows::One("bury"), phase),
            GravePhase::Under => (ClipRows::One("buried"), 0.0),
            GravePhase::Climbing(phase) => (ClipRows::One("dig_out"), phase),
            GravePhase::Up => (ClipRows::One("dig_out"), 1.0),
            GravePhase::Lying => {
                let rows = match caps.and_then(|caps| caps.death_style(beat.style)) {
                    Some(style) => ClipRows::Owned(style.style.clip.clone().into_boxed_slice()),
                    None => ClipRows::One("death"),
                };
                (rows, (beat.since_s? / beat.row_s).min(1.0))
            }
        };
        let mut candidates = Vec::new();
        // After the plain row, a sheet that draws the body lying there does so
        // on its own loop (`death_idle`); another holds its last frame.
        if grave == GravePhase::Lying && beat.style.is_none() && beat.row_ended() {
            let mut lying = ClipCandidate::new(ClipRows::One("death_idle"));
            lying.time = Some(ClipTime::Looping);
            candidates.push(lying);
        }
        let mut candidate = ClipCandidate::new(rows);
        candidate.time = Some(ClipTime::Phase(phase));
        candidates.push(candidate);
        Some(Self { candidates })
    }
}

/// The sheet row a body holding a ranged charge asks for, above its hips.
pub const AIM_CLIP: &str = "aim";

/// The poses a body's legs can keep under a row that draws only its upper
/// body (a move's `WindowTag::UpperBody`, a held aim): it walks, runs, jumps,
/// falls, flies or glides. Any other pose is the whole body.
pub fn legs_go_on_under(anim: ambition_sprite_sheet::character::CharacterAnim) -> bool {
    use ambition_sprite_sheet::character::CharacterAnim::*;
    matches!(anim, Walk | Run | Sprint | Jump | Fall | Fly | FloatGlide)
}

/// A held aim over a body that moves: the aim row above the hips and the
/// body's own pose below them. The picker draws a body that stands and aims
/// as `Aim` itself; one that walks while it charges keeps walking.
pub fn aim_over_legs(aiming: bool, anim: ambition_sprite_sheet::character::CharacterAnim) -> Option<ClipRequest> {
    (aiming && legs_go_on_under(anim)).then(|| ClipRequest::only(AIM_CLIP).over_legs(Some(anim)))
}

/// The rows a body stands and walks in while it squares up to a foe: guard
/// up, weight low. Authored on the person rig; a sheet without them draws the
/// body's own idle and walk.
pub const FIGHT_IDLE_CLIP: &str = "fight_idle";
pub const FIGHT_WALK_CLIP: &str = "fight_walk";

/// How near a picked foe must be (px) for a body to square up to it. Farther
/// off it is still on its way, and walks or runs as it would.
pub const ENGAGED_RANGE: f32 = 220.0;

/// The guard a body that stands or walks near a foe is drawn in. `None` for
/// any other pose (a run, a jump, a swing), or with no foe in range: a body
/// that only HAS a target across the room is not yet fighting it, and a body
/// mid-move is drawn as its move.
pub fn engaged_clip(
    anim: ambition_sprite_sheet::character::CharacterAnim,
    free: bool,
    at: ae::Vec2,
    target: Option<&ambition_combat::components::ActorTarget>,
) -> Option<ClipRequest> {
    use ambition_sprite_sheet::character::CharacterAnim::{Idle, Walk};
    if !free {
        return None;
    }
    let row = match anim {
        Idle => FIGHT_IDLE_CLIP,
        Walk => FIGHT_WALK_CLIP,
        _ => return None,
    };
    target
        .is_some_and(|t| t.entity.is_some() && t.pos.distance(at) <= ENGAGED_RANGE)
        .then(|| ClipRequest::only(row).timed(ClipTime::Looping))
}

/// The sheet row a body holding a smash charge asks for. Authored on the
/// shipped fighter sheets; a sheet without it falls through the chain.
pub const SMASH_CHARGE_CLIP: &str = "smash_charge";

/// The request of a body that holds a charge: the charge's row ahead of the
/// move's own, so a sheet with no such row draws the move. A charged shot is
/// aimed (`AIM_CLIP`) where the sheet draws that.
pub fn held_charge_clip(
    charge: Option<f32>,
    playback: Option<&ambition_combat::moveset::MovePlayback>,
    clip: Option<ClipRequest>,
) -> Option<ClipRequest> {
    if charge.is_none() {
        return clip;
    }
    let held = match clip {
        Some(chain) => chain.ahead_of(SMASH_CHARGE_CLIP),
        None => ClipRequest::only(SMASH_CHARGE_CLIP),
    };
    Some(if playback.is_some_and(|playback| playback.charges_a_shot()) { held.ahead_of(AIM_CLIP) } else { held })
}

/// Retain pose clocks by body. Publish frames by live room and feature ID.
#[derive(Resource, Default, Clone, Debug)]
pub struct ActorAnimIndex {
    rows: Vec<ActorAnimRow>,
    bodies: EntityHashMap<usize>,
    placements: LiveRoomRows<ActorAnimSlot>,
    generation: u64,
    placements_changed: bool,
}

#[derive(Clone, Debug)]
struct ActorAnimRow {
    body: Entity,
    id: String,
    frame: ActorAnimFrame,
    move_legs: Option<CharacterAnim>,
    seen: u64,
    armed: bool,
    weapon_change: Option<(&'static str, f32)>,
    passage_clip: Option<&'static [&'static str]>,
}

#[derive(Clone, Copy, Debug)]
struct ActorAnimSlot {
    index: usize,
    room: Option<LiveRoomInstance>,
}

impl LiveRoomRow for ActorAnimSlot {
    fn room(&self) -> Option<LiveRoomInstance> {
        self.room
    }
}

impl ActorAnimIndex {
    /// Read the sole occurrence of this ID.
    pub fn get(&self, id: &str) -> Option<&ActorAnimFrame> {
        self.placements.get(id).map(|slot| &self.rows[slot.index].frame)
    }

    pub fn get_in(&self, id: &str, room: Option<LiveRoomInstance>) -> Option<&ActorAnimFrame> {
        self.placements.get_in(id, room).map(|slot| &self.rows[slot.index].frame)
    }

    /// The live body that supplied this animation in this room.
    pub fn source_in(&self, id: &str, room: Option<LiveRoomInstance>) -> Option<Entity> {
        let body = self.rows[self.placements.get_in(id, room)?.index].body;
        (body != Entity::PLACEHOLDER).then_some(body)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &ActorAnimFrame)> {
        self.rows.iter().map(|row| (row.id.as_str(), &row.frame))
    }

    /// Build an index from a list of actor poses.
    pub fn from_rows(entries: impl IntoIterator<Item = (String, ActorAnimFrame)>) -> Self {
        let mut index = Self::default();
        for (id, frame) in entries {
            let room = frame.room;
            if let Some(slot) = index.placements.get_in(&id, room) {
                index.rows[slot.index].frame = frame;
            } else {
                index.placements.insert(&id, ActorAnimSlot { index: index.rows.len(), room });
                index.rows.push(ActorAnimRow {
                    body: Entity::PLACEHOLDER,
                    id,
                    frame,
                    move_legs: None,
                    seen: index.generation,
                    armed: false,
                    weapon_change: None,
                    passage_clip: None,
                });
            }
        }
        index
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    #[cfg(feature = "simulation")]
    pub(crate) fn apply_passage(
        &mut self,
        body: Entity,
        anim: CharacterAnim,
        clip: &'static [&'static str],
        look: crate::PassageLookView,
    ) {
        if let Some(&slot) = self.bodies.get(&body) {
            let row = &mut self.rows[slot];
            row.frame.anim = anim;
            row.frame.passage_look = Some(look);
            row.passage_clip = Some(clip);
        }
    }

    /// The body is in the world and is not drawn. It keeps its own row.
    #[cfg(feature = "simulation")]
    pub(crate) fn hide(&mut self, body: Entity) {
        if let Some(&slot) = self.bodies.get(&body) {
            self.rows[slot].frame.passage_look = Some(crate::PassageLookView::UNSEEN);
        }
    }

    fn begin_rebuild(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    fn end_rebuild(&mut self) {
        let len = self.rows.len();
        self.rows.retain(|row| row.seen == self.generation);
        if len != self.rows.len() {
            self.bodies.clear();
            self.bodies.extend(self.rows.iter().enumerate().map(|(slot, row)| (row.body, slot)));
            self.placements_changed = true;
        }
        self.refresh_placements();
    }

    fn refresh_placements(&mut self) {
        if std::mem::take(&mut self.placements_changed) {
            self.placements.begin_rebuild();
            for (index, row) in self.rows.iter().enumerate() {
                self.placements.insert(&row.id, ActorAnimSlot { index, room: row.frame.room });
            }
            self.placements.end_rebuild();
        }
    }

    fn slot_at(&self, position: usize, body: Entity) -> Option<usize> {
        if self.rows.get(position).is_some_and(|row| row.body == body) {
            Some(position)
        } else {
            self.bodies.get(&body).copied()
        }
    }

    fn publish_at(
        &mut self,
        position: usize,
        body: Entity,
        id: &str,
        room: Option<LiveRoomInstance>,
    ) -> (&mut ActorAnimRow, bool) {
        if let Some(slot) = self.slot_at(position, body) {
            let row = &mut self.rows[slot];
            row.seen = self.generation;
            row.passage_clip = None;
            if row.id != id {
                row.id.clear();
                row.id.push_str(id);
                self.placements_changed = true;
            }
            if row.frame.room != room {
                row.frame.room = room;
                self.placements_changed = true;
            }
            return (row, false);
        }
        let slot = self.rows.len();
        self.bodies.insert(body, slot);
        self.placements_changed = true;
        self.rows.push(ActorAnimRow {
            body,
            id: id.to_owned(),
            move_legs: None,
            seen: self.generation,
            armed: false,
            weapon_change: None,
            passage_clip: None,
            frame: ActorAnimFrame {
                room,
                anim: CharacterAnim::Idle,
                opacity: 1.0,
                conversation_held: false,
                pos: ae::Vec2::ZERO,
                facing: 1.0,
                gravity_dir: ae::DEFAULT_GRAVITY_DIR,
                clip: None,
                move_charge: None,
                hold: crate::ReactionHold::None,
                passage_look: None,
                stop: crate::StopClock::default(),
                turn: crate::TurnClock::default(),
                talk: None,
            },
        });
        (&mut self.rows[slot], true)
    }
}

/// Save the pose each tick to detect stops and turns between rendered frames.
pub(crate) fn advance_actor_anim_poses(
    mut index: ResMut<ActorAnimIndex>,
    actors: Query<ActorPoseData, ActorSpriteBody>,
    rooms: LiveRooms,
    time: Option<Res<Time>>,
) {
    let dt = time.as_deref().map_or(0.0, Time::delta_secs);
    index.begin_rebuild();
    for (position, a) in actors.iter().enumerate() {
        let free = free_pose(a.playback, a.anim_override);
        let swing = ambition_combat::moveset::melee_swing_of(a.playback, a.moveset);
        let anim = a.anim_override.map_or_else(|| pick_actor_pose(&a, swing.as_ref()), |pose| pose.0);
        let anim = crate::pose_view::seated(anim, a.riding);
        let (row, added) = index.publish_at(position, a.body, a.feature_id.as_str(), rooms.of(a.body));
        row.move_legs = a.playback
            .filter(|playback| playback.spec.upper_body_at(playback.t))
            .map(|_| crate::pose_view::seated(pick_actor_pose(&a, None), a.riding))
            .filter(|anim| legs_go_on_under(*anim));
        let frame = &mut row.frame;
        let facing = crate::pose_view::move_pose_facing(a.playback).unwrap_or(a.kin.facing);
        let facing = ae::mirror_side(facing, a.unmirrored);
        if !added {
            frame.stop = frame.stop.next(Some(frame.anim), anim, free, a.control, dt);
            frame.turn = frame.turn.next(
                Some((frame.anim, frame.facing)), anim, facing,
                free && !a.motion_facts.initial_dashing, dt,
            );
        }
        frame.anim = anim;
        frame.facing = facing;
        frame.passage_look = None;
    }
    index.end_rebuild();
}

fn pick_actor_pose(
    a: &ActorPoseDataItem<'_, '_>,
    swing: Option<&ambition_combat::components::MeleeSwing>,
) -> CharacterAnim {
    ambition_character_sprites::pick_actor_anim(
        a.kin,
        a.ground,
        a.motion_facts,
        a.flight,
        a.body_mode,
        a.env_contact,
        a.abilities,
        a.shield,
        swing,
        // Gravity-free FLIGHT archetype (parrot / shark): the locomotion
        // tail reads Fly/Idle and the airborne gate is suppressed.
        actor_anim_state(a.health, a.combat, a.anim, a.config.tuning.is_aerial),
        a.frame.map_or_else(
            || ae::AccelerationFrame::new(ae::DEFAULT_GRAVITY_DIR),
            |f| f.basis(),
        ),
        ambition_character_sprites::MotionSpeeds::of(a.model, a.kin.vel),
    )
}

/// The actor road's overlays on a body's pose, read off its sim state.
fn actor_anim_state(
    health: &ambition_characters::actor::BodyHealth,
    combat: &ambition_characters::actor::BodyCombat,
    anim: Option<&ambition_characters::actor::BodyAnimFacts>,
    aerial: bool,
) -> ambition_character_sprites::ActorAnimState {
    ambition_character_sprites::ActorAnimState {
        alive: health.alive(),
        hit_flash: combat.hit_flash > 0.0 || combat.shows_hit_recoil(),
        aerial,
        // Movement overlays from the shared BodyAnimFacts (None → all off).
        wall_jump: anim.is_some_and(|f| f.wall_jump_anim_timer > 0.0),
        dash_startup: anim.is_some_and(|f| f.dash_startup_timer > 0.0),
        landing: anim.filter(|f| f.land_anim_timer > 0.0).map(|f| f.land_anim_hard),
        shooting: anim.is_some_and(|f| f.shoot_anim_timer > 0.0),
        aiming: anim.is_some_and(|f| f.aim_anim_active),
        rolling: anim.is_some_and(|f| f.rolling),
        held: anim.is_some_and(|f| f.held),
    }
}

/// The body-state rungs of the actor road, in its order: the state's own
/// clip (held, the floor game, a guard break, a launch, a dodge, a recoil),
/// its landing, then its gait by distance. `pose` is the body's pose; `free`
/// is true when no move and no override draws the body.
#[allow(clippy::too_many_arguments)]
fn body_state_request(
    facts: &ae::BodyMotionFacts,
    kin: &BodyKinematics,
    ground: &ae::BodyGroundState,
    shield: &ae::BodyShieldState,
    combat: &ambition_characters::actor::BodyCombat,
    anim: Option<&ambition_characters::actor::BodyAnimFacts>,
    clocks: (Option<&BodyReactionClock>, Option<&ambition_combat::hurtbox_resolution::BodyPoseClock>),
    gravity_dir: ae::Vec2,
    pose: CharacterAnim,
    free: bool,
) -> Option<ClipRequest> {
    if free && combat.is_asleep() && !combat.shows_hit_recoil() {
        let rows: &[&str] = if ground.on_ground {
            &["sleep", "prone_face_up", "dizzy", "crouch"]
        } else {
            &["sleep", "dizzy", "fall"]
        };
        return ClipRequest::from_chain(rows);
    }
    // Hitstun can outlast the color flash.
    let recoil = (combat.shows_hit_recoil() || combat.hit_flash > 0.0).then(|| {
        ambition_character_sprites::Recoil::of(
            combat.struck_height,
            ambition_character_sprites::extent_along(kin.size(), gravity_dir),
            !ground.on_ground,
        )
    });
    ClipRequest::from_body_state(
        facts,
        FighterClipFacts {
            held: anim.is_some_and(|f| f.held),
            holding: anim.is_some_and(|f| f.holding),
            recoil,
            ..Default::default()
        }
        .with_gestures(anim),
        Some(shield),
        combat.struck_occurrence,
        clocks.0,
    )
    // Below every body state: a body knocked down, held or recoiling
    // on landing draws that, not its landing.
    .or_else(|| ClipRequest::landing(anim, pose, free, ground.on_ground))
    .or_else(|| ClipRequest::distance_gait(clocks.1, pose, free))
}

/// The writer of a pin made by [`ActorRoadBodyItem::pin_as_actor`]
/// ([`PinnedRow::pin_as`](ambition_sprite_sheet::character::PinnedRow::pin_as)).
pub const ACTOR_ROAD_WRITER: &str = "actor_road";

/// The sim state the actor road draws a body from, for a body that another
/// road draws by its [`PinnedRow`](ambition_sprite_sheet::character::PinnedRow):
/// a boss under the shared fighter brain.
#[derive(bevy::ecs::query::QueryData)]
pub struct ActorRoadBody {
    pub kin: &'static BodyKinematics,
    pub health: &'static ambition_characters::actor::BodyHealth,
    pub combat: &'static ambition_characters::actor::BodyCombat,
    pub ground: &'static ae::BodyGroundState,
    pub motion_facts: &'static ae::BodyMotionFacts,
    pub flight: &'static ae::BodyFlightState,
    pub body_mode: &'static ae::BodyModeState,
    pub env_contact: &'static ae::BodyEnvironmentContact,
    pub abilities: &'static ae::BodyAbilities,
    pub shield: &'static ae::BodyShieldState,
    pub model: Option<&'static ae::MotionModel>,
    pub anim: Option<&'static ambition_characters::actor::BodyAnimFacts>,
    pub frame: Option<&'static ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    pub reaction_clock: Option<&'static BodyReactionClock>,
    pub pose_clock: Option<&'static ambition_combat::hurtbox_resolution::BodyPoseClock>,
}

impl ActorRoadBodyItem<'_, '_> {
    /// Pin the rows the actor road draws this body in when no move draws it:
    /// its body-state rungs ([`body_state_request`]), then its pose
    /// (`pick_actor_anim`) and the less specific poses under it. The pin
    /// keeps the first rung's clock; a row with no clock of its own loops on
    /// `clock`, a clock of the tick (the pin is a function of sim state, so a
    /// rewind draws the same frame). The view's stop and turn clocks are not
    /// sim state, so a pin does not draw them.
    pub fn pin_as_actor(&self, pin: &mut ambition_sprite_sheet::character::PinnedRow, clock: f32) {
        let basis = self.frame.map_or_else(|| ae::AccelerationFrame::new(ae::DEFAULT_GRAVITY_DIR), |f| f.basis());
        let pose = ambition_character_sprites::pick_actor_anim(
            self.kin,
            self.ground,
            self.motion_facts,
            self.flight,
            self.body_mode,
            self.env_contact,
            self.abilities,
            self.shield,
            None,
            // Not the flyer archetype of an actor's tuning: a boss's tuning
            // is its own pattern's. Its flight state says whether it flies.
            actor_anim_state(self.health, self.combat, self.anim, false),
            basis,
            ambition_character_sprites::MotionSpeeds::of(self.model, self.kin.vel),
        );
        let request = body_state_request(
            self.motion_facts,
            self.kin,
            self.ground,
            self.shield,
            self.combat,
            self.anim,
            (self.reaction_clock, self.pose_clock),
            self.frame.map_or(ae::DEFAULT_GRAVITY_DIR, |f| f.down()),
            pose,
            true,
        );
        let (elapsed, looping) = match request.as_ref().and_then(|request| request.head().time) {
            Some(ClipTime::Seconds { elapsed, looping }) => (elapsed, looping),
            Some(ClipTime::ActionSeconds(elapsed)) => (elapsed, false),
            _ => (clock, true),
        };
        let mut rows: Vec<&str> = request.iter().flat_map(ClipRequest::chain).collect();
        for pose in std::iter::successors(Some(pose), |pose| pose.base_pose()) {
            rows.push(pose.row_name());
        }
        pin.pin_as(ACTOR_ROAD_WRITER, &rows, elapsed, looping);
    }
}

fn free_pose(
    playback: Option<&ambition_combat::moveset::MovePlayback>,
    pose_override: Option<&ActorAnimOverride>,
) -> bool {
    playback.is_none_or(|playback| playback.settled()) && pose_override.is_none()
}

const WEAPON_CHANGE_S: f32 = 0.28;

/// Publish the clip and drawing data for the pose at the end of the frame.
pub(crate) fn rebuild_actor_anim_index(
    time: Option<Res<Time>>,
    mut index: ResMut<ActorAnimIndex>,
    actors: Query<ActorClipData, (ActorSpriteBody, With<ActorConfig>, With<FeatureId>)>,
    rooms: LiveRooms,
    talking: Option<Res<crate::talking::TalkingBodies>>,
) {
    for (position, a) in actors.iter().enumerate() {
        let Some(slot) = index.slot_at(position, a.body) else { continue; };
        let room = rooms.of(a.body);
        index.placements_changed |= index.rows[slot].frame.room != room;
        let row = &mut index.rows[slot];
        let frame = &mut row.frame;
        frame.room = room;
        let armed = a.target.is_some_and(|t| t.entity.is_some() && t.pos.distance(a.kin.pos) <= ENGAGED_RANGE);
        if armed != row.armed {
            row.armed = armed;
            row.weapon_change = Some((if armed { "fight_draw" } else { "fight_stow" }, 0.0));
        } else if let Some((_, elapsed)) = &mut row.weapon_change {
            *elapsed += time.as_deref().map_or(0.0, Time::delta_secs);
            if *elapsed >= WEAPON_CHANGE_S {
                row.weapon_change = None;
            }
        }
        let charge = a.playback.and_then(ambition_combat::moveset::MovePlayback::smash_charge_fraction);
        frame.conversation_held = a.control_holds.is_some_and(|holds| {
            holds.holds(ambition_characters::control::ControlHold::Conversation)
        });
        frame.talk = talking.as_deref().and_then(|talking| talking.pose(a.body)).cloned();
        frame.pos = a.kin.pos;
        frame.opacity = a.death_beat.map_or(1.0, |beat| beat.opacity());
        frame.gravity_dir = a.frame.map_or(ae::DEFAULT_GRAVITY_DIR, |f| f.down());
        frame.move_charge = charge;
        frame.hold = if a.death_beat.is_some_and(|beat| beat.since_s.is_some()) {
            crate::ReactionHold::None
        } else {
            crate::ReactionHold::of_body(Some(a.combat), a.jump, a.ground.on_ground, a.playback)
        };
        // A dead body draws its death on the death's own clock.
        if let Some(beat) = a.death_beat.filter(|beat| beat.since_s.is_some()) {
            frame.clip = ClipRequest::death(beat, a.caps);
            continue;
        }
        if let Some(chain) = row.passage_clip {
            frame.clip = ClipRequest::from_chain(chain);
            continue;
        }
        let anim = frame.anim;
        let free = free_pose(a.playback, a.anim_override);
        let distance_gait = ClipRequest::distance_gait(a.clocks.1, anim, free);

        // A charge takes priority over the move and keeps its clip as a fallback.
        let action = ClipRequest::combat_action(a.playback, a.anim, row.move_legs, anim, free)
            .or_else(|| a.anim_override.and_then(|pose| pose.1).map(ClipRequest::only))
            .or_else(|| ClipRequest::movement_blink(anim, a.anim))
            .or_else(|| frame.turn.clip(anim, free))
            .or_else(|| frame.stop.clip(anim, free && distance_gait.is_none()))
            .or_else(|| body_state_request(
                a.motion_facts, a.kin, a.ground, a.shield, a.combat, a.anim, a.clocks,
                frame.gravity_dir, anim, free,
            ));
        let walking = action.is_none() || action == distance_gait;
        let clip = if walking {
            match (engaged_clip(anim, free, a.kin.pos, a.target), action) {
                (Some(mut stance), Some(gait)) => {
                    stance.candidates.extend(gait.candidates);
                    Some(stance)
                }
                (stance, gait) => stance.or(gait),
            }
        } else { action };
        let clip = held_charge_clip(charge, a.playback, clip)
            .or_else(|| aim_over_legs(a.anim.is_some_and(|f| f.aim_anim_active) && free, anim))
            .or_else(|| ClipRequest::air_jump(a.anim, anim, free));
        // A weapon transition can replace the gait, but never an action or a pose.
        let clip = match row.weapon_change {
            Some((name, elapsed)) if free && matches!(anim, CharacterAnim::Idle | CharacterAnim::Walk)
                && walking && charge.is_none() && !frame.conversation_held => {
                let mut request = clip.map_or_else(|| ClipRequest::only(name), |fallback| fallback.ahead_of(name));
                request.head_mut().yields_at_end = true;
                Some(request.timed(ClipTime::Seconds { elapsed, looping: false }))
            }
            _ => clip,
        };
        let clip = ClipRequest::with_pin(clip, a.pinned, crate::pose_view::crouched(anim), Some(anim));
        frame.clip = if a.holds_item { ClipRequest::with_item_in_hand(clip, anim, free) } else { clip };
    }
    index.refresh_placements();
}

#[cfg(test)]
pub(crate) fn spawn_pose_fixture(app: &mut bevy::prelude::App, id: &str) -> bevy::prelude::Entity {
    use ambition_characters::actor::{BodyCombat, BodyHealth, Health};

    app.world_mut().spawn((
        FeatureId::new(id),
        ActorIdentity::new("test", "Test actor"),
        ActorStatus { respawn_timer: 0.0 },
        ActorConfig {
            tuning: Default::default(),
            brain: ambition_entity_catalog::placements::CharacterBrain::Passive,
            preserves_mirror_symmetry: false,
        },
        BodyHealth::new(Health::new(10)),
        BodyCombat::default(),
        BodyKinematics { facing: 1.0, ..Default::default() },
        ae::BodyGroundState { on_ground: true, ..Default::default() },
        ae::BodyMotionFacts::default(),
        ae::BodyFlightState::default(),
        ae::BodyModeState::default(),
        ae::BodyEnvironmentContact::default(),
        ae::BodyAbilities::default(),
        ae::BodyShieldState::default(),
    )).id()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::{App, FixedUpdate, IntoScheduleConfigs, Update};

    /// A body with an item idles, walks and talks in the rows of a body that
    /// holds one, on the clock of the ordinary row; empty hands, and a sheet
    /// without those rows, draw the ordinary ones.
    #[test]
    fn an_item_in_the_hand_selects_the_holding_rows() {
        let sheet = |rows: &[&str]| {
            let rows = rows.iter().enumerate().map(|(index, row)| {
                format!("(animation: {row:?}, row_index: {index}, frame_count: 4, duration_ms: 80, duration_secs: 0.08)")
            }).collect::<Vec<_>>().join(",");
            ambition_sprite_sheet::character::sheets::spec_from_manifest_text(
                "holder", &format!("[(target: \"holder\", image: \"holder.png\", label_width: 0, frame_width: 16, frame_height: 16, rows: [{rows}])]"),
            ).unwrap()
        };
        let holder = sheet(&["idle", "walk", "talk", "item_idle", "item_walk", "item_talk"]);
        let plain = sheet(&["idle", "walk", "talk"]);
        let drawn = |request: &ClipRequest, on: &ambition_sprite_sheet::character::sheets::CharacterSheetSpec| {
            request.bind_to(on).map(|(slot, owner)| (on.row_name_at(slot).1.to_owned(), owner.time))
        };

        let at_rest = ClipRequest::with_item_in_hand(None, CharacterAnim::Idle, true).unwrap();
        assert_eq!(drawn(&at_rest, &holder), Some(("item_idle".into(), Some(ClipTime::Looping))));
        assert_eq!(drawn(&at_rest, &plain), None, "the pose is drawn as before");
        assert!(ClipRequest::with_item_in_hand(None, CharacterAnim::Jump, true).is_none());
        assert!(ClipRequest::with_item_in_hand(None, CharacterAnim::Idle, false).is_none(), "a move draws the body");

        let stride = Some(ClipTime::Seconds { elapsed: 0.3, looping: true });
        let walk = ClipRequest::only("walk").timed(stride.unwrap());
        let walk = ClipRequest::with_item_in_hand(Some(walk), CharacterAnim::Walk, true).unwrap();
        assert_eq!(drawn(&walk, &holder), Some(("item_walk".into(), stride)));
        assert_eq!(drawn(&walk, &plain), Some(("walk".into(), stride)));

        let mut pin = ambition_sprite_sheet::character::PinnedRow::default();
        pin.pin(&["talk_happy", "talk"], 0.2, true);
        let talk = ClipRequest::with_pin(None, Some(&pin), false, None);
        let talk = ClipRequest::with_item_in_hand(talk, CharacterAnim::Idle, true).unwrap();
        assert_eq!(drawn(&talk, &holder).unwrap().0, "item_talk");
        assert_eq!(drawn(&talk, &plain).unwrap().0, "talk");

        let low = ClipRequest::with_pin(None, Some(&pin), true, None);
        let low = ClipRequest::with_item_in_hand(low, CharacterAnim::Idle, true).unwrap();
        assert_eq!(drawn(&low, &holder), None);
        let seated = sheet(&["item_talk", "talk_crouch", "item_talk_crouch"]);
        assert_eq!(drawn(&low, &seated).unwrap().0, "item_talk_crouch");
    }

    #[test]
    fn the_air_jump_row_finishes_on_its_own_clock() {
        use ambition_characters::actor::body::{BodyAnimFacts, AIR_JUMP_PICTURE_SECS};
        let sheet = ambition_sprite_sheet::character::sheets::spec_from_manifest_text(
            "jumper",
            r#"[(
                target: "jumper", image: "jumper.png", label_width: 0,
                frame_width: 16, frame_height: 16,
                rows: [(animation: "double_jump", row_index: 0, frame_count: 4, duration_ms: 80, duration_secs: 0.08)],
            )]"#,
        ).unwrap();
        let mut anim = BodyAnimFacts { air_jump_picture_left: AIR_JUMP_PICTURE_SECS, ..Default::default() };
        let start = ClipRequest::air_jump(Some(&anim), CharacterAnim::Jump, true).unwrap();
        let (_, owner) = start.bind_to(&sheet).unwrap();
        assert_eq!(owner.time, Some(ClipTime::Seconds { elapsed: 0.0, looping: false }));

        let dt = sheet.duration_secs_at(sheet.clip_slot(["double_jump"]).unwrap()) + 0.01;
        ambition_characters::actor::advance_body_anim_overlays(false, &mut anim, dt);
        let rise = ClipRequest::air_jump(Some(&anim), CharacterAnim::Jump, true).unwrap();
        assert!(rise.bind_to(&sheet).is_some());
        let fall = ClipRequest::air_jump(Some(&anim), CharacterAnim::Fall, true).unwrap();
        assert!(fall.bind_to(&sheet).is_none());
        assert!(ClipRequest::air_jump(Some(&anim), CharacterAnim::Hit, true).is_none());
    }

    #[test]
    fn a_sheet_can_draw_a_flip_only_on_the_air_jump_fall_entry() {
        use ambition_characters::actor::body::{BodyAnimFacts, AIR_JUMP_PICTURE_SECS};
        let sheet = ambition_sprite_sheet::character::sheets::spec_from_manifest_text(
            "jumper",
            r#"[(target: "jumper", image: "jumper.png", label_width: 0,
                frame_width: 16, frame_height: 16,
                rows: [(animation: "double_jump_fall", row_index: 0, frame_count: 4,
                    duration_ms: 80, duration_secs: 0.08)])]"#,
        ).unwrap();
        let mut facts = BodyAnimFacts { air_jump_picture_left: 0.8, ..Default::default() };
        let ascent = ClipRequest::air_jump(Some(&facts), CharacterAnim::Jump, true).unwrap();
        assert!(ascent.bind_to(&sheet).is_none());
        facts.air_jump_fall_picture_left = AIR_JUMP_PICTURE_SECS;
        let descent = ClipRequest::air_jump(Some(&facts), CharacterAnim::Fall, true).unwrap();
        let (row, owner) = descent.bind_to(&sheet).unwrap();
        assert_eq!(sheet.clip_slot(["double_jump_fall"]), Some(row));
        assert_eq!(owner.time, Some(ClipTime::Seconds { elapsed: 0.0, looping: false }));
        ambition_characters::actor::advance_body_anim_overlays(false, &mut facts, 0.4);
        let fall = ClipRequest::air_jump(Some(&facts), CharacterAnim::Fall, true).unwrap();
        assert!(fall.bind_to(&sheet).is_none());
        assert!(ClipRequest::air_jump(Some(&facts), CharacterAnim::Fall, false).is_none());
    }

    #[test]
    fn a_shield_break_keeps_the_clocks_of_its_beats_and_fallbacks() {
        let sheet = |rows: &[&str]| {
            let rows = rows.iter().enumerate().map(|(index, row)| {
                format!("(animation: {row:?}, row_index: {index}, frame_count: 4, duration_ms: 80, duration_secs: 0.08)")
            }).collect::<Vec<_>>().join(",");
            ambition_sprite_sheet::character::sheets::spec_from_manifest_text(
                "broken_guard", &format!("[(target: \"broken_guard\", image: \"broken_guard.png\", label_width: 0, frame_width: 16, frame_height: 16, rows: [{rows}])]"),
            ).unwrap()
        };
        let all = sheet(&["idle", "shield_break_launch", "shield_break_fall", "shield_break_collapse", "shield_break_recover", "dizzy"]);
        let fall_only = sheet(&["idle", "shield_break_fall", "dizzy"]);
        let dizzy_only = sheet(&["idle", "dizzy"]);
        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<ActorAnimIndex>()
            .add_systems(FixedUpdate, advance_actor_anim_poses)
            .add_systems(Update, rebuild_actor_anim_index);
        let body = spawn_pose_fixture(&mut app, "guard");
        let world = app.world_mut();
        ae::body_clusters::break_shield(
            &mut world.get_mut::<ae::BodyShieldState>(body).unwrap(),
            ae::ShieldTuning::PLATFORM_FIGHTER,
        );
        let check = |request: &ClipRequest, spec: &ambition_sprite_sheet::character::sheets::CharacterSheetSpec, row: &str, seconds: f32| {
            let (slot, owner) = request.bind_to(spec).unwrap();
            assert_eq!(spec.row_name(slot), Some(row));
            assert_eq!(owner.occurrence, Some(1));
            let Some(ClipTime::ActionSeconds(age)) = owner.time else {
                panic!("{row} needs its guard-break clock, got {:?}", owner.time);
            };
            assert!((age - seconds).abs() < 1e-5, "{row}: expected {seconds}, got {age}");
        };
        for (elapsed, row, local) in [
            (0.125, "shield_break_launch", 0.125),
            (0.375, "shield_break_fall", 0.135),
            (0.875, "shield_break_collapse", 0.275),
            (1.875, "shield_break_recover", 0.175),
        ] {
            {
                let mut shield = world.get_mut::<ae::BodyShieldState>(body).unwrap();
                shield.break_timer = 2.0 - elapsed;
            }
            world.run_schedule(FixedUpdate);
            world.run_schedule(Update);
            let request = world.resource::<ActorAnimIndex>().get("guard").unwrap().clip.as_ref().unwrap();
            check(request, &all, row, local);
            check(request, &dizzy_only, "dizzy", elapsed);
            if elapsed <= 0.375_f32 {
                check(request, &fall_only, "shield_break_fall", (elapsed - 0.24).max(0.0));
            }
        }
        world.entity_mut(body).insert(ambition_characters::actor::BodyAnimFacts { held: true, ..Default::default() });
        world.run_schedule(FixedUpdate);
        world.run_schedule(Update);
        let index = world.resource::<ActorAnimIndex>();
        let held = index.get("guard").unwrap().clip.as_ref().unwrap();
        assert_eq!(held.clip(), "grabbed");
        assert_eq!(held.head().time, None);
    }

    #[test]
    fn a_recoil_request_spends_only_the_released_body_time() {
        use ambition_characters::actor::{BodyActionStep, BodyCombat};
        use ambition_combat::hurtbox_resolution::{advance_body_pose_clocks, BodyReactionClock};
        use ambition_time::{ProperTimeScale, WorldTime};

        let mut app = App::new();
        app.init_resource::<Time>()
            .insert_resource(WorldTime::new(0.02, 0.02))
            .init_resource::<ActorAnimIndex>()
            .add_systems(FixedUpdate, (advance_body_pose_clocks, advance_actor_anim_poses).chain())
            .add_systems(Update, rebuild_actor_anim_index);
        let actor = spawn_pose_fixture(&mut app, "reeling");
        let world = app.world_mut();
        world.entity_mut(actor).insert((BodyReactionClock::default(), ProperTimeScale(0.5), BodyActionStep { released: 0.0 }));
        {
            let mut combat = world.get_mut::<BodyCombat>(actor).unwrap();
            combat.struck_occurrence = 1;
            combat.hit_flash = 0.2;
            combat.hitstun_timer = 0.2;
        }
        let sample = |world: &mut bevy::prelude::World, row| {
            world.run_schedule(Update);
            let clip = world.resource::<ActorAnimIndex>().get("reeling").unwrap().clip.as_ref().unwrap();
            assert_eq!(clip.clip(), row);
            (clip.head().occurrence.unwrap(), clip.head().time.expect("recoil uses the body clock"))
        };
        world.run_schedule(FixedUpdate);
        let impact = sample(world, "hit_mid");
        assert_eq!(impact, (1, ClipTime::ActionSeconds(0.0)));
        world.run_schedule(FixedUpdate);
        assert_eq!(sample(world, "hit_mid"), impact);
        world.get_mut::<BodyActionStep>(actor).unwrap().released = 0.5;
        world.run_schedule(FixedUpdate);
        let after = sample(world, "hit_mid");
        assert_eq!(after, (1, ClipTime::ActionSeconds(0.005)));
        assert_eq!(sample(world, "hit_mid"), after);

        world.get_mut::<BodyCombat>(actor).unwrap().struck_occurrence = 2;
        assert_eq!(sample(world, "hit_mid"), (2, impact.1));

        {
            let mut facts = world.get_mut::<ae::BodyMotionFacts>(actor).unwrap();
            facts.tumbling = true;
            facts.launched = Some(ae::movement::knockdown::LaunchDirection::Up);
        }
        world.run_schedule(FixedUpdate);
        assert_eq!(sample(world, "launch_up"), (2, impact.1));
        world.run_schedule(FixedUpdate);
        assert_eq!(sample(world, "launch_up"), (2, after.1));
        world.get_mut::<ae::BodyMotionFacts>(actor).unwrap().launched = None;
        world.run_schedule(FixedUpdate);
        assert_eq!(sample(world, "tumble"), (2, impact.1));
        world.get_mut::<BodyCombat>(actor).unwrap().struck_occurrence = 3;
        world.run_schedule(FixedUpdate);
        assert_eq!(sample(world, "tumble"), (2, after.1));
    }

    #[test]
    fn an_actor_keeps_its_walk_under_an_upper_body_swing() {
        use ambition_characters::brain::action_set::{MeleeActionSpec, SwipeSpec};
        use ambition_combat::moveset::ActorMoveset;
        use ambition_entity_catalog::{MoveWindow, WindowTag, ATTACK_VERB};

        let mut app = App::new();
        app.init_resource::<ActorAnimIndex>()
            .add_systems(FixedUpdate, advance_actor_anim_poses)
            .add_systems(Update, rebuild_actor_anim_index);
        let actor = spawn_pose_fixture(&mut app, "walker");
        let mut moveset = ambition_characters::moveset_prefabs::build_actor_moveset(
            None, Some(&MeleeActionSpec::Swipe(SwipeSpec::STRIKER_DEFAULT)), None, None,
        ).unwrap();
        let attack = &moveset.verbs[ATTACK_VERB];
        let spec = moveset.moves.iter_mut().find(|spec| spec.id == *attack).unwrap();
        spec.windows.push(MoveWindow {
            start_s: 0.0,
            end_s: 0.2,
            tag: WindowTag::UpperBody,
            volumes: Vec::new(),
            motion_scale: 1.0,
            sustain_effect: None,
        });
        let mut playback = MovePlayback::new(spec.clone(), 1.0);
        playback.t = 0.1;
        let world = app.world_mut();
        world.entity_mut(actor).insert((ActorMoveset(moveset), playback));
        world.get_mut::<BodyKinematics>(actor).unwrap().vel.x = 100.0;
        world.run_schedule(FixedUpdate);
        world.run_schedule(Update);
        let frame = world.resource::<ActorAnimIndex>().get("walker").unwrap();
        assert_eq!(frame.clip.as_ref().unwrap().head().legs, Some(CharacterAnim::Walk));

        world.get_mut::<MovePlayback>(actor).unwrap().t = 0.3;
        world.run_schedule(FixedUpdate);
        world.run_schedule(Update);
        let frame = world.resource::<ActorAnimIndex>().get("walker").unwrap();
        assert_eq!(frame.clip.as_ref().unwrap().head().legs, None);
    }

    #[test]
    fn a_live_attack_clip_keeps_the_strike_direction_when_the_body_turns() {
        use ambition_characters::brain::action_set::{MeleeActionSpec, SwipeSpec};
        use ambition_entity_catalog::ATTACK_VERB;

        let mut app = App::new();
        app.init_resource::<ActorAnimIndex>()
            .add_systems(FixedUpdate, advance_actor_anim_poses)
            .add_systems(Update, rebuild_actor_anim_index);
        let actor = spawn_pose_fixture(&mut app, "attacker");
        let moveset = ambition_characters::moveset_prefabs::build_actor_moveset(
            None, Some(&MeleeActionSpec::Swipe(SwipeSpec::STRIKER_DEFAULT)), None, None,
        ).unwrap();
        let spec = moveset.moves.iter().find(|spec| spec.id == moveset.verbs[ATTACK_VERB]).unwrap();
        let world = app.world_mut();
        world.entity_mut(actor).insert(MovePlayback::new(spec.clone(), 1.0));
        world.run_schedule(FixedUpdate);
        world.get_mut::<BodyKinematics>(actor).unwrap().facing = -1.0;
        world.run_schedule(FixedUpdate);
        world.run_schedule(Update);
        let frame = world.resource::<ActorAnimIndex>().get("attacker").unwrap();
        assert_eq!(frame.clip.as_ref().unwrap().clip(), spec.clip.clip);
        assert_eq!(frame.facing, 1.0);

        {
            use bevy::ecs::system::RunSystemOnce as _;
            world
                .run_system_once(move |mut commands: bevy::prelude::Commands, mut playbacks: Query<&mut MovePlayback>| {
                    let mut playback = playbacks.get_mut(actor).unwrap();
                    ambition_combat::moveset::cancel_move_playback(
                        &mut commands,
                        actor,
                        &mut playback,
                        ambition_combat::moveset::MoveEnd::Interrupted,
                    );
                })
                .unwrap();
        }
        world.run_schedule(FixedUpdate);
        world.run_schedule(Update);
        let frame = world.resource::<ActorAnimIndex>().get("attacker").unwrap();
        assert_eq!(frame.facing, -1.0);
    }

    #[test]
    fn a_stop_between_rendered_frames_uses_its_tick_clock() {
        use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;

        let mut app = App::new();
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_millis(20));
        app.insert_resource(time)
            .init_resource::<ActorAnimIndex>()
            .add_systems(FixedUpdate, advance_actor_anim_poses)
            .add_systems(Update, rebuild_actor_anim_index);
        let actor = spawn_pose_fixture(&mut app, "walker");
        let world = app.world_mut();
        world.get_mut::<BodyKinematics>(actor).unwrap().vel.x = 100.0;
        world.run_schedule(FixedUpdate);
        assert_eq!(world.resource::<ActorAnimIndex>().get("walker").unwrap().anim, CharacterAnim::Walk);

        world.get_mut::<BodyKinematics>(actor).unwrap().vel.x = 0.0;
        world.run_schedule(FixedUpdate);
        world.get_mut::<BodyKinematics>(actor).unwrap().pos.x = 20.0;
        world.run_schedule(FixedUpdate);
        assert!(world.resource::<ActorAnimIndex>().get("walker").unwrap().clip.is_none());

        world.run_schedule(Update);
        let frame = world.resource::<ActorAnimIndex>().get("walker").unwrap();
        assert_eq!(frame.anim, CharacterAnim::Idle);
        assert_eq!(frame.pos.x, 20.0);
        let stop = frame.clip.clone().unwrap();
        assert_eq!(stop.clip(), "walk_stop");
        assert_eq!(frame.stop.secs, 0.02);
        assert!(matches!(stop.head().time, Some(ClipTime::Phase(phase)) if phase > 0.0 && phase < 1.0));

        world.run_schedule(Update);
        assert_eq!(world.resource::<ActorAnimIndex>().get("walker").unwrap().clip.as_ref(), Some(&stop));

        world.get_mut::<BodyKinematics>(actor).unwrap().facing = -1.0;
        world.run_schedule(FixedUpdate);
        world.run_schedule(Update);
        let frame = world.resource::<ActorAnimIndex>().get("walker").unwrap();
        assert_eq!(frame.facing, -1.0);
        assert_eq!(frame.clip.as_ref().unwrap().clip(), "turnaround");

        let room = LiveRoomInstance::ACTIVATION.next();
        world.entity_mut(actor).insert(InRoomInstance(room));
        world.run_schedule(FixedUpdate);
        world.run_schedule(Update);
        let index = world.resource::<ActorAnimIndex>();
        assert!(index.get_in("walker", None).is_none());
        let frame = index.get_in("walker", Some(room)).unwrap();
        assert_eq!(frame.clip.as_ref().unwrap().clip(), "turnaround");
        assert_eq!(frame.turn.secs, 0.02);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HazardLaneFact {
    /// `true` during the strike window; `false` during telegraph.
    pub striking: bool,
    /// How much of the telegraph has run, 0 to 1.
    pub progress: f32,
    pub center: ae::Vec2,
    pub size: ae::Vec2,
}

/// The animation, bounds, and hazard lane of each boss occurrence.
#[derive(Resource, Default, Clone, Debug)]
pub struct BossFrameIndex {
    frames: crate::live_room_rows::LiveRoomRows<BossFrameView>,
}

#[derive(Clone, Debug)]
pub struct BossFrameView {
    pub room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    pub anim: ambition_sprite_sheet::boss::BossAnimState,
    pub opacity: f32,
    /// A NAMED row content pinned this boss to (`PinnedRow`): drawn ahead of
    /// the slot cursor when the sheet has it. Presentation only — the cursor
    /// and the geometry it drives carry on underneath.
    pub pinned: Option<ambition_sprite_sheet::character::PinnedRow>,
    /// The SIM-owned draw cursor (`BossAnimFrame`), published by id so the
    /// render's draw-only [`BossAnimator`] can mirror the advancing frame WITHOUT
    /// borrowing the sim entity's component. The render's `FeatureVisual` entity
    /// is a separate by-id mirror (it never carries the sim `BossAnimFrame`), so
    /// the frame — like every other sim→render fact — has to cross the boundary
    /// through this read-model. `drive_boss_animators` advances the cursor earlier
    /// in the sim tick; this captures its current value.
    pub cursor_anim: ambition_sprite_sheet::boss::BossAnim,
    pub cursor_frame: usize,
    pub cursor_frame_phase: f32,
    /// Seconds of damage flash left on a live boss (`0.0` when dead). The
    /// renderer draws the `Hit` row over the cursor while it runs, for a boss
    /// that is not [`Self::posed_by_rig`]; the sim cursor itself never enters
    /// `Hit`.
    pub hit_flash_secs: f32,
    /// This boss is hit through parts that are posed from the row it is drawn
    /// with (it has a `BodyRig`). Its drawn row is then a fact of the sim:
    /// the renderer draws no presentation-only row over it, because the
    /// visible parts would be in one pose and the hurt parts in another.
    pub posed_by_rig: bool,
    /// The boss's combat AABB (debug health bars anchor here).
    pub aabb: ae::Aabb,
    pub hazard_lane: Option<HazardLaneFact>,
    /// The boss's own toward-feet direction, from its resolved frame (the
    /// default down for a boss with none). The facing flip reads it.
    pub gravity_dir: ae::Vec2,
}

impl crate::live_room_rows::LiveRoomRow for BossFrameView {
    fn room(&self) -> Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance> {
        self.room
    }
}

impl crate::RowView for BossFrameIndex {
    fn has_rows(&self) -> bool {
        !self.is_empty()
    }
}

impl BossFrameIndex {
    /// Read the sole occurrence of this ID.
    pub fn get(&self, id: &str) -> Option<&BossFrameView> {
        self.frames.get(id)
    }

    /// Read the occurrence in this exact live room.
    pub fn get_in(
        &self,
        id: &str,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> Option<&BossFrameView> {
        self.frames.get_in(id, room)
    }

    /// Read every boss occurrence.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &BossFrameView)> {
        self.frames.iter()
    }

    /// Begin a rebuild: a row not written before [`Self::end_rebuild`] goes.
    pub fn begin_rebuild(&mut self) {
        self.frames.begin_rebuild();
    }

    /// Write this occurrence's row for the frame.
    pub fn insert(&mut self, id: &str, view: BossFrameView) {
        self.frames.insert(id, view);
    }

    /// End a rebuild: the rows of the bosses that are gone go.
    pub fn end_rebuild(&mut self) {
        self.frames.end_rebuild();
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
}

#[cfg(test)]
mod pin_tests {
    use super::*;
    use ambition_sprite_sheet::character::PinnedRow;

    fn rows(request: &ClipRequest) -> Vec<&str> {
        request.chain().collect()
    }

    /// A ground roll is one picture across its travel and its endlag, timed
    /// by the roll, and a back roll draws its own row.
    #[test]
    fn a_ground_roll_draws_its_row_on_the_rolls_progress() {
        let request = |back| {
            ClipRequest::from_body_state(
                &ae::BodyMotionFacts {
                    dodge_rolling: true,
                    dodge_roll_progress: Some(0.4),
                    dodge_roll_back: back,
                    ..Default::default()
                },
                FighterClipFacts::default(),
                None,
                0,
                None,
            )
            .expect("a roll draws a row")
        };
        let forward = request(false);
        assert_eq!(rows(&forward)[0], "roll");
        assert_eq!(forward.head().time, Some(ClipTime::Phase(0.4)));
        let back = request(true);
        assert_eq!(rows(&back)[0], "roll_back");
        assert_eq!(back.head().time, Some(ClipTime::Phase(0.4)));
    }

    #[test]
    fn an_expired_candidate_leaves_an_aliased_clip_on_its_own_clock() {
        let sheet = ambition_sprite_sheet::character::sheets::spec_from_manifest_text(
            "clip_fixture",
            r#"[(
                target: "clip_fixture", image: "clip_fixture.png", label_width: 0,
                frame_width: 16, frame_height: 16,
                rows: [
                    (animation: "idle", row_index: 0, frame_count: 1, duration_ms: 100, duration_secs: 0.1),
                    (animation: "land", row_index: 1, frame_count: 2, duration_ms: 250, duration_secs: 0.25),
                    (animation: "hit", row_index: 2, frame_count: 4, duration_ms: 125, duration_secs: 0.125),
                ],
            )]"#,
        ).unwrap();
        let mut request = ClipRequest::only("hurt")
            .timed(ClipTime::Phase(0.75))
            .ahead_of("land")
            .timed(ClipTime::Seconds { elapsed: 0.5, looping: false });
        request.head_mut().yields_at_end = true;

        let (slot, owner) = request.bind_to(&sheet).expect("the second candidate binds to hit");
        assert_eq!(sheet.row_name_at(slot).1, "hit");
        assert_eq!(owner.time, Some(ClipTime::Phase(0.75)));

        request.head_mut().time = Some(ClipTime::Seconds { elapsed: 0.25, looping: false });
        let (slot, owner) = request.bind_to(&sheet).expect("the landing is still playing");
        assert_eq!(sheet.row_name_at(slot).1, "land");
        assert_eq!(owner.time, Some(ClipTime::Seconds { elapsed: 0.25, looping: false }));
    }

    /// The firing row uses the content clock in either stance. A missing
    /// variant keeps the fallback crouch on its base clock.
    #[test]
    fn a_crouched_body_draws_a_pin_crouched_or_not_at_all() {
        let mut pin = PinnedRow::default();
        pin.pin(&["eye_laser", "shoot"], 0.4, true);
        let crouch = ClipRequest::only("crouch").timed(ClipTime::Phase(0.75));

        let crouched = ClipRequest::with_pin(Some(crouch.clone()), Some(&pin), true, None).expect("a request");
        assert_eq!(rows(&crouched), ["eye_laser_crouch", "shoot_crouch", "crouch"]);
        assert_eq!(crouched.time_for_row("eye_laser_crouch"), Some(ClipTime::Seconds { elapsed: 0.4, looping: true }));
        assert_eq!(crouched.time_for_row("crouch"), Some(ClipTime::Phase(0.75)), "a missing variant keeps the crouch clock");

        let standing = ClipRequest::with_pin(Some(crouch), Some(&pin), false, None).expect("a request");
        assert_eq!(rows(&standing), ["eye_laser", "shoot", "crouch"]);
        assert_eq!(standing.time_for_row("eye_laser"), Some(ClipTime::Seconds { elapsed: 0.4, looping: true }));
    }

    /// An upper-body pin keeps a walking body's legs; a whole-body pin and a
    /// standing body draw the pinned row alone.
    #[test]
    fn an_upper_body_pin_keeps_the_legs_that_move() {
        use ambition_sprite_sheet::character::CharacterAnim;
        let mut pin = PinnedRow::default();
        pin.pin_over_legs(&["eye_laser"], 0.2, true);
        let walk = ClipRequest::only("walk");
        let over = ClipRequest::with_pin(Some(walk.clone()), Some(&pin), false, Some(CharacterAnim::Walk)).expect("a request");
        assert_eq!((over.clip(), over.head().legs), ("eye_laser", Some(CharacterAnim::Walk)));
        let still = ClipRequest::with_pin(Some(walk.clone()), Some(&pin), false, Some(CharacterAnim::Idle)).expect("a request");
        assert_eq!(still.head().legs, None, "a body that stands is drawn in the pinned row whole");
        pin.pin(&["eye_laser"], 0.2, true);
        let whole = ClipRequest::with_pin(Some(walk), Some(&pin), false, Some(CharacterAnim::Walk)).expect("a request");
        assert_eq!(whole.head().legs, None, "a whole-body pin covers the legs");
    }
}
