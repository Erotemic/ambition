//! The values that her HUD file (`assets/data/hud.ron`) names beside the
//! engine's: her score, her clock, her lives, the cards and the boss.

use ambition_platformer2d::content::hole;
use ambition_platformer2d::platformer::gameplay_presentation::{HudSourceAppExt, HudSubject, HudValue, HudWhose};
use ambition_platformer2d::platformer::lifecycle::{object_scope_room, LiveRoomInstance};
use bevy::prelude::*;

type Value = Option<HudValue>;

pub fn install(app: &mut App) {
    app.hud_source("mary_o.score", HudWhose::Shared, "her score", |world, _, _| level(world).map(|level| number(level.score)))
        .hud_source("mary_o.lives", HudWhose::Shared, "her lives", |world, _, _| level(world).map(|level| number(level.lives)))
        .hud_source("mary_o.time", HudWhose::Shared, "the seconds that the level has left", |world, _, _| {
            level(world).map(|level| number(level.time_remaining.max(0.0).ceil()))
        })
        .hud_source("mary_o.card", HudWhose::Body, "the card of the level, while it is up", card)
        .hud_source("mary_o.boss", HudWhose::Body, "the name of the boss that she is near", |world, her, _| {
            let boss = boss(world, her)?;
            let identity = world.get::<ambition_platformer2d::actor::ActorIdentity>(boss)?;
            Some(HudValue::Text(identity.name.to_uppercase()))
        })
        .hud_source("mary_o.boss_health", HudWhose::Body, "its health", |world, her, _| {
            Some(health(world, boss(world, her)?)?.current().into())
        })
        .hud_source("mary_o.boss_max", HudWhose::Body, "its full health", |world, her, _| {
            Some(health(world, boss(world, her)?)?.max().into())
        });
}

fn number(value: impl Into<f64>) -> HudValue {
    HudValue::Number(value.into())
}

fn level(world: &World) -> Option<&crate::MaryOLevelState> {
    world.try_query::<&crate::MaryOLevelState>()?.single(world).ok()
}

fn health(world: &World, body: Entity) -> Option<&ambition_platformer2d::characters::actor::BodyHealth> {
    world.get(body)
}

/// The boss that she is near, while it is alive.
fn boss(world: &World, her: HudSubject) -> Option<Entity> {
    use ambition_platformer2d::{combat::actor_tuning::ActorConfig, engine_core::BodyKinematics};
    let her = her.body?;
    let (at, room) = (world.get::<BodyKinematics>(her)?.pos.x, object_scope_room(world, her));
    let mut bodies = world.try_query::<(Entity, &ActorConfig, &BodyKinematics)>()?;
    bodies
        .iter(world)
        .find(|(body, config, kin)| {
            crate::void_lizard::is_void_lizard_brain(&config.brain)
                && object_scope_room(world, *body) == room
                && health(world, *body).is_some_and(|health| health.alive())
                && (kin.pos.x - at).abs() <= crate::void_lizard::SIGHT
        })
        .map(|(body, ..)| body)
}

fn card(world: &World, her: HudSubject, _: &str) -> Value {
    let her = her.body?;
    let room = object_scope_room(world, her);
    let flag = world.try_query::<(&LiveRoomInstance, &crate::flag::FlagSequence)>().and_then(|mut sequences| {
        sequences.iter(world).find(|(live, _)| Some(**live) == room).map(|(_, sequence)| sequence)
    });
    let title = ambition_platformer2d::world::rooms::live_room_spec_of(world, her).and_then(|spec| spec.metadata.title.as_deref());
    card_text(crate::pack::PACK.selected_in(world), level(world)?, flag, title).map(HudValue::Text)
}

/// The tally at the flag comes before the title of the level: she can take the
/// flag while the title is up. A room with no title shows her lives.
fn card_text(
    pack: ambition_platformer2d::content::PackGeneration,
    level: &crate::MaryOLevelState,
    flag: Option<&crate::flag::FlagSequence>,
    title: Option<&str>,
) -> Option<String> {
    let text = crate::text::mary_o_text(&pack);
    if let Some(score) = flag.and_then(|flag| flag.score()) {
        let total = format!("{:06}", level.score.saturating_add(score));
        return Some(text.fill("card.course_clear", &[("score", &total)]));
    }
    (level.intro_card > 0.0).then(|| match title {
        Some(title) => text.fill("card.intro", &[hole("title", &title), hole("lives", &level.lives)]),
        None => text.fill("card.intro_untitled", &[("lives", &level.lives)]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of a card are her text file's, with the title and her lives.
    #[test]
    fn her_cards_say_what_her_text_file_states() {
        let pack = || crate::pack::PACK.prepared();
        let generation = pack();
        let text = crate::text::mary_o_text(&generation);
        let level = crate::MaryOLevelState { intro_card: 1.0, lives: 3, ..crate::MaryOLevelState::starting(&crate::rules::shipped_rules()) };
        let named = card_text(pack(), &level, None, Some("WORLD 1-2")).unwrap();
        assert_eq!(named, text.fill("card.intro", &[hole("title", &"WORLD 1-2"), hole("lives", &3)]));
        assert!(named.contains("WORLD 1-2"), "the card names the level");
        assert_eq!(card_text(pack(), &level, None, None), Some(text.fill("card.intro_untitled", &[("lives", &3)])));
        let gone = crate::MaryOLevelState { intro_card: 0.0, ..level };
        assert_eq!(card_text(pack(), &gone, None, Some("WORLD 1-2")), None, "the card goes after its time");
    }
}
