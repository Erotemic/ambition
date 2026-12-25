//! Recent speech for a listener. Reading the log cannot run a dialogue command.
#[cfg(feature = "ui")]
use ambition_input::InputOwner;
use ambition_input::ParticipantId;
use bevy::prelude::*;
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Delivery {
    scene: Option<(u64, Option<u32>, String, usize)>,
    line: String,
}

#[derive(Resource, Default)]
pub struct RecentDialogue {
    listeners: HashMap<ParticipantId, VecDeque<Delivery>>,
}

impl RecentDialogue {
    pub fn lines(&self, seat: ParticipantId) -> impl Iterator<Item = &str> {
        self.listeners
            .get(&seat)
            .into_iter()
            .flatten()
            .map(|delivery| delivery.line.as_str())
    }

    pub fn clear(&mut self) {
        self.listeners.clear();
    }

    #[cfg(feature = "ui")]
    pub(crate) fn spoken(&mut self, owner: Option<InputOwner>, speaker: &str, text: &str) {
        let listener = match owner {
            Some(InputOwner::Participant(seat)) => seat,
            _ => ParticipantId::PRIMARY,
        };
        self.push(listener, speaker, text, None);
    }

    pub fn scene_line(
        &mut self,
        seat: u8,
        occurrence: (u64, Option<u32>, &str, usize),
        speaker: &str,
        text: &str,
    ) {
        let (tick, room, script, index) = occurrence;
        self.push(
            ParticipantId(seat),
            speaker,
            text,
            Some((tick, room, script.to_owned(), index)),
        );
    }

    fn push(
        &mut self,
        seat: ParticipantId,
        speaker: &str,
        text: &str,
        scene: Option<(u64, Option<u32>, String, usize)>,
    ) {
        if text.trim().is_empty() {
            return;
        }
        let lines = self.listeners.entry(seat).or_default();
        let line = if speaker.is_empty() {
            text.to_owned()
        } else {
            format!("{speaker} — {text}")
        };
        let delivery = Delivery { scene, line };
        // Replaying a simulation tick can deliver the same beat again.
        if delivery.scene.is_some() && lines.contains(&delivery) {
            return;
        }
        if lines.len() == 64 {
            lines.pop_back();
        }
        lines.push_front(delivery);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_keeps_one_copy_and_a_later_repeat_is_a_new_line() {
        let mut log = RecentDialogue::default();
        for tick in [8, 8, 14] {
            log.scene_line(2, (tick, Some(3), "arrival", 0), "Host", "Hello");
        }
        assert_eq!(log.lines(ParticipantId(2)).count(), 2);
        assert_eq!(log.lines(ParticipantId::PRIMARY).count(), 0);
        log.clear();
        assert_eq!(log.lines(ParticipantId(2)).count(), 0);
    }
}
