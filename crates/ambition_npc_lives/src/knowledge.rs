//! What each resident learns in play, and the news that passes between
//! residents who meet: the per-character knowledge of the story mechanics
//! plan (SM5, `docs/planning/game/story-mechanics.md`).
//!
//! A learned fact is a durable world flag, `knows.<resident>.<fact>`, so it
//! saves, loads and rewinds with the other world facts and needs no state of
//! its own. `resident.knows` reads it beside the authored knowledge of the
//! resident's profile. A fact whose name starts with `news.` passes on: two
//! residents with a relationship (friend, family, colleague or protector) who
//! stand near each other in one room both know it after they meet. A rival
//! keeps news to itself. Nothing passes through a body that is not there, so
//! a resident knows a fact only from a witness, a telling or a meeting.

use bevy::prelude::*;

use ambition_characters::actor::CharacterForm;
use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ParamKind, ParamSpec,
    PublishCommand,
};

use crate::social::{Relationship, SocialBook};

/// The prefix of a fact that residents pass on when they meet.
pub const NEWS: &str = "news.";

/// How near two residents stand to share news, world units.
pub const SHARE_REACH: f32 = 220.0;

/// How often residents who stand together share news, in ticks.
const SHARE_EVERY: u64 = 30;

/// The world flag that records that `resident` learned `fact`.
pub fn learned_flag(resident: &str, fact: &str) -> String {
    format!("knows.{resident}.{fact}")
}

/// Whether `resident` learned `fact` in play.
pub fn learned(save: &ambition_persistence::save_data::AmbitionGameSaveData, resident: &str, fact: &str) -> bool {
    save.flag(&learned_flag(resident, fact))
}

/// Whether two residents pass news to each other: a relationship other than
/// rivalry, stated by either of them.
fn confide(book: &SocialBook, a: &str, b: &str) -> bool {
    let close = |from: &str, to: &str| {
        book.0
            .get(from)
            .and_then(|profile| profile.relationships.get(to))
            .is_some_and(|kind| !matches!(kind, Relationship::Rival))
    };
    close(a, b) || close(b, a)
}

/// The news facts `resident` has learned.
fn news_of(save: &ambition_persistence::save_data::AmbitionGameSaveData, resident: &str) -> Vec<String> {
    let prefix = format!("knows.{resident}.{NEWS}");
    save.flags()
        .iter()
        .filter(|flag| flag.on)
        .filter_map(|flag| flag.id.strip_prefix(&prefix).map(|rest| format!("{NEWS}{rest}")))
        .collect()
}

/// Residents who stand together pass on the news each of them learned.
pub fn share_news(
    tick: Option<Res<ambition_time::SimTick>>,
    book: Option<Res<SocialBook>>,
    save: Option<ResMut<ambition_persistence::save::AmbitionGameSave>>,
    mut hold: ambition_platformer2d_shared_tangle::lifecycle::SaveWriteHold,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    residents: Query<(Entity, &CharacterForm, &ambition_platformer2d_core::BodyKinematics)>,
) {
    let (Some(book), Some(mut save)) = (book, save) else { return };
    let now = tick.map(|tick| tick.0);
    if now.is_some_and(|now| now % SHARE_EVERY != 0) {
        return;
    }
    let present: Vec<(Entity, &str, ambition_platformer2d_core::Vec2)> = residents
        .iter()
        .filter(|(_, form, _)| book.0.contains_key(form.id()))
        .map(|(body, form, kinematics)| (body, form.id(), kinematics.pos))
        .collect();
    let mut learned_now = Vec::new();
    for (index, (a_body, a, a_at)) in present.iter().enumerate() {
        for (b_body, b, b_at) in &present[index + 1..] {
            if a == b
                || rooms.of(*a_body) != rooms.of(*b_body)
                || a_at.distance(*b_at) > SHARE_REACH
                || !confide(&book, a, b)
            {
                continue;
            }
            for (from, to) in [(*a, *b), (*b, *a)] {
                for fact in news_of(save.data(), from) {
                    if !learned(save.data(), to, &fact) {
                        learned_now.push((rooms.of(*a_body), learned_flag(to, &fact)));
                    }
                }
            }
        }
    }
    if learned_now.is_empty() {
        return;
    }
    for (room, flag) in learned_now {
        // Held where rooms rewind alone: a rewind can take the meeting back.
        let written = room.zip(now).map(|(room, tick)| ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick });
        let bit = ambition_platformer2d_shared_tangle::lifecycle::SaveBit::Flag(flag.clone());
        if hold.hold_or_apply(bit, true, written).is_some() {
            save.data_mut().set_flag(flag, true);
        }
    }
}

/// Record that `resident` learned `fact`, from a line in `room`.
fn record_learned(world: &mut World, room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, resident: &str, fact: &str) {
    let flag = learned_flag(resident, fact);
    if !ambition_platformer2d_shared_tangle::lifecycle::hold_flag_write(world, room, &flag, true) {
        if let Some(mut save) = world.get_resource_mut::<ambition_persistence::save::AmbitionGameSave>() {
            save.data_mut().set_flag(flag, true);
        }
    }
}

const RESIDENT: ParamSpec = ParamSpec { name: "resident", kind: ParamKind::Name, summary: "the resident who learns" };
const TELLER: ParamSpec = ParamSpec { name: "teller", kind: ParamKind::Name, summary: "the resident who tells" };
const FACT: ParamSpec = ParamSpec {
    name: "fact",
    kind: ParamKind::Name,
    summary: "the fact; a name that starts with `news.` passes on when residents meet",
};

fn learn(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(resident), Some(fact)) = (args[0].as_name(), args[1].as_name()) else {
        return CommandOutcome::refused("`resident.learn` takes a resident and a fact");
    };
    if !world.contains_resource::<ambition_persistence::save::AmbitionGameSave>() {
        return CommandOutcome::refused("no save layer is installed");
    }
    record_learned(world, context.room, resident, fact);
    CommandOutcome::Done
}

fn tell(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(teller), Some(resident), Some(fact)) = (args[0].as_name(), args[1].as_name(), args[2].as_name()) else {
        return CommandOutcome::refused("`resident.tell` takes a teller, a listener and a fact");
    };
    let authored = world.get_resource::<SocialBook>().is_some_and(|book| book.knows(teller, fact));
    let Some(save) = world.get_resource::<ambition_persistence::save::AmbitionGameSave>() else {
        return CommandOutcome::refused("no save layer is installed");
    };
    // A fact learned a tick ago can still be held.
    let held = world.get_resource::<ambition_platformer2d_shared_tangle::lifecycle::HeldSaveWrites>().and_then(|held| {
        held.latest(&ambition_platformer2d_shared_tangle::lifecycle::SaveBit::Flag(learned_flag(teller, fact)))
    });
    if !authored && !held.unwrap_or_else(|| learned(save.data(), teller, fact)) {
        return CommandOutcome::refused(format!("`{teller}` does not know `{fact}`"));
    }
    record_learned(world, context.room, resident, fact);
    CommandOutcome::Done
}

/// Publish `resident.learn` and `resident.tell`.
pub(crate) fn publish(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("resident", "learn"),
            summary: "the resident learns a fact (it saves; `news.` facts pass on when residents meet)",
            params: &[RESIDENT, FACT],
        },
        learn,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("resident", "tell"),
            summary: "a resident who knows a fact tells it to another",
            params: &[TELLER, RESIDENT, FACT],
        },
        tell,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_persistence::save_data::AmbitionGameSaveData;

    #[test]
    fn news_is_the_learned_facts_under_the_news_prefix() {
        let mut save = AmbitionGameSaveData::default();
        save.set_flag(learned_flag("npc_alice", "news.garrett_died"), true);
        save.set_flag(learned_flag("npc_alice", "private_matter"), true);
        save.set_flag(learned_flag("npc_bob", "news.other"), true);
        assert_eq!(news_of(&save, "npc_alice"), vec!["news.garrett_died".to_string()]);
        assert!(learned(&save, "npc_alice", "private_matter"));
        assert!(!learned(&save, "npc_bob", "news.garrett_died"));
    }

    /// Two friends who stand together pass on the news; a stranger nearby
    /// learns nothing.
    #[test]
    fn friends_who_meet_share_the_news() {
        use crate::social::ResidentProfile;
        let mut app = App::new();
        let mut book = SocialBook::default();
        book.0.insert(
            "npc_alice".into(),
            ResidentProfile { relationships: [("npc_bob".to_string(), Relationship::Friend)].into(), ..Default::default() },
        );
        book.0.insert("npc_bob".into(), ResidentProfile::default());
        book.0.insert("npc_stranger".into(), ResidentProfile::default());
        app.insert_resource(book);
        let mut save = ambition_persistence::save::AmbitionGameSave::default();
        save.data_mut().set_flag(learned_flag("npc_alice", "news.garrett_died"), true);
        app.insert_resource(save);
        for (id, x) in [("npc_alice", 0.0), ("npc_bob", 60.0), ("npc_stranger", 120.0)] {
            let mut kinematics = ambition_platformer2d_core::BodyKinematics::default();
            kinematics.pos = ambition_platformer2d_core::Vec2::new(x, 0.0);
            app.world_mut().spawn((CharacterForm::new(id), kinematics));
        }
        app.add_systems(Update, share_news);
        app.update();
        let save = app.world().resource::<ambition_persistence::save::AmbitionGameSave>();
        assert!(learned(save.data(), "npc_bob", "news.garrett_died"), "the friend learned it");
        assert!(!learned(save.data(), "npc_stranger", "news.garrett_died"), "a stranger did not");
    }
}
