//! Boss-encounter presentation sink.
//!
//! `publish_events` sends an entity-local [`BossPhaseEvent`] to the
//! presentation layer: a `PhaseChanged` sets the gameplay banner text and
//! queues the encounter's `intro_scene`, and a change into `Death` adds the
//! victory banner. Called by `systems` after every phase-machine tick.
//!
//! Music is not set here. `update_boss_encounters` owns the adaptive-music
//! request as a level-triggered lifetime (it re-derives the track from the
//! current phase every tick and clears it when no boss is fighting), so an
//! edge-triggered set here would be overwritten the same tick.

use crate::{BossEncounterPhase, BossPhaseEvent};
use ambition_cutscene::CutsceneTriggerQueue;

/// Same-frame notification that a boss phase transition was committed.
///
/// Produced by the rollback-owned phase machine and consumed later in the same
/// simulation frame (`BossAdvance` -> `BossHazards`). It must not be retained as
/// cross-frame state; resimulation reproduces it from restored phase authority.
#[derive(bevy::ecs::message::Message, Clone, Copy, Debug)]
pub struct BossPhaseChanged {
    /// The boss whose phase changed.
    pub boss: bevy::prelude::Entity,
    pub from: BossEncounterPhase,
    pub to: BossEncounterPhase,
}

/// Who the banners name: the boss's name as its placement shows it, and its
/// authored title.
pub(super) struct BossBillName<'a> {
    pub name: &'a str,
    pub title: Option<&'a str>,
}

pub(super) fn publish_events(
    intro_scene: Option<&str>,
    bill: &BossBillName<'_>,
    event: &BossPhaseEvent,
    cutscene_queue: Option<&mut CutsceneTriggerQueue>,
    banner: &mut ambition_combat::GameplayBanner,
    // The boss's live room: its players see the banner and are held by the
    // intro cutscene, no one else's.
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
) {
    // Only the exposed phase change carries banner/cutscene; the brief
    // `TransitionLockStarted` tell has no presentation of its own.
    let BossPhaseEvent::PhaseChanged { to, .. } = event else {
        return;
    };
    if let (BossEncounterPhase::Intro, Some(queue), Some(scene)) = (to, cutscene_queue, intro_scene) {
        let id = scene.to_owned();
        match room {
            Some(room) => queue.request_in(id, room.ordinal()),
            None => queue.request(id),
        }
    }
    let text = match to {
        BossEncounterPhase::Intro => match bill.title {
            Some(title) => format!("{} — {}", bill.name.to_uppercase(), title),
            None => format!("BOSS APPROACHES — {}", bill.name),
        },
        BossEncounterPhase::Phase1 => "PHASE 1".to_string(),
        BossEncounterPhase::Transition => "...".to_string(),
        BossEncounterPhase::Phase2 => "PHASE 2".to_string(),
        BossEncounterPhase::Stagger => "STAGGERED — punish".to_string(),
        BossEncounterPhase::Enrage => "ENRAGED".to_string(),
        BossEncounterPhase::Death => "DEFEATED".to_string(),
        BossEncounterPhase::Dormant => String::new(),
    };
    banner.show_in(room, text, 1.4);
    // The victory banner replaces the "DEFEATED" phase banner on a kill.
    if matches!(to, BossEncounterPhase::Death) {
        banner.show_in(room, format!("{} DEFEATED", bill.name.to_uppercase()), 3.5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A boss that enters its intro requests its `intro_scene`, and only then.
    /// A composition without cutscenes has no queue: the intro still shows its
    /// banner (`world-without-cutscenes` profile).
    #[test]
    fn an_intro_requests_its_cutscene_where_there_is_a_queue() {
        let intro = BossPhaseEvent::PhaseChanged { from: BossEncounterPhase::Dormant, to: BossEncounterPhase::Intro };
        let phase1 = BossPhaseEvent::PhaseChanged { from: BossEncounterPhase::Intro, to: BossEncounterPhase::Phase1 };
        let mut queue = CutsceneTriggerQueue::default();
        let mut banner = ambition_combat::GameplayBanner::default();
        let bill = BossBillName { name: "Warden", title: None };
        publish_events(Some("warden_intro"), &bill, &intro, Some(&mut queue), &mut banner, None);
        publish_events(Some("warden_intro"), &bill, &phase1, Some(&mut queue), &mut banner, None);
        let ids: Vec<_> = queue.0.iter().map(|trigger| trigger.id.as_str()).collect();
        assert_eq!(ids, ["warden_intro"], "the intro's request, and not phase 1's");

        let mut banner = ambition_combat::GameplayBanner::default();
        publish_events(Some("warden_intro"), &bill, &intro, None, &mut banner, None);
        assert_eq!(banner.text, "BOSS APPROACHES — Warden", "with no queue the intro still shows its banner");
    }
}
