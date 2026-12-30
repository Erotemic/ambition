//! A heavy hit looks like the fighter who lands it.
//!
//! The room's line between light and heavy is `StrikeWeightRules`. A hit over
//! it shows the row that `smash_rules.ron` (`strong_hits`) gives the attacker,
//! where the two bodies meet, and larger with the damage. The engine's own
//! spray and sound of the hit stay. Presentation only: nothing reads it back.

use std::collections::BTreeMap;
use std::sync::Arc;

use bevy::prelude::*;

use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::combat::{hitbox::ResolvedBodyHit, strike_weight::StrikeWeightRules};
use ambition_platformer2d::engine_core::{replay_messages::ReplayMessageReader, BodyKinematics};
use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
use ambition_platformer2d::vfx::{fx::FxId, vfx::VfxMessage, FxPose};
use ambition_platformer2d::world::governing_rules::RulesOf;

/// The effect of each fighter's heavy hit, by fighter id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StrongHits(pub Arc<BTreeMap<String, String>>);

impl StrongHits {
    /// The effect for a body that wears `form`: the fighter, one of its forms or one of its looks.
    pub fn effect_of(&self, form: &str) -> Option<&str> {
        let mut name = form;
        loop {
            if let Some(effect) = self.0.get(name) {
                return Some(effect);
            }
            name = &name[..name.rfind('_')?];
        }
    }
}

/// The size of the effect for a hit of `damage` where `line` is the lightest heavy hit. At 1.0 a
/// picture is as wide as a small body, and the things in it fly far from the middle.
fn scale_of(damage: i32, line: i32) -> f32 {
    let over = damage as f32 / line.max(1) as f32;
    (1.7 + 1.1 * (over - 1.0)).clamp(1.7, 3.4)
}

pub fn show_strong_hits(
    looks: RulesOf<StrongHits>,
    weight: RulesOf<StrikeWeightRules>,
    mut hits: ReplayMessageReader<ResolvedBodyHit>,
    bodies: Query<(&BodyKinematics, Option<&CharacterForm>, Option<&InRoomInstance>)>,
    mut vfx: ambition_platformer2d::vfx::vfx::VfxWriter,
) {
    for hit in hits.read() {
        let Some(line) = weight.of(hit.victim).filter(|line| hit.damage >= line.heavy_at_damage) else { continue };
        let Some(Ok((from, Some(form), _))) = hit.attacker.map(|attacker| bodies.get(attacker)) else { continue };
        let (Some(looks), Ok((to, _, room))) = (looks.of(hit.victim), bodies.get(hit.victim)) else { continue };
        let Some(effect) = looks.effect_of(form.id()) else { continue };
        let toward = (from.pos - to.pos).clamp_length_max(0.3 * to.size().min_element());
        vfx.for_room(room.map(|room| room.0)).write(VfxMessage::Effect {
            pos: to.pos + toward,
            fx: FxId::new(effect),
            scale: scale_of(hit.damage, line.heavy_at_damage),
            pose: FxPose::UPRIGHT,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_or_a_look_of_a_fighter_hits_as_the_fighter() {
        let looks = StrongHits(Arc::new([("npc_mallory", "red"), ("goblin", "claws")].map(|(who, fx)| (who.to_owned(), fx.to_owned())).into()));
        assert_eq!(looks.effect_of("npc_mallory_heart_of_gold_jade"), Some("red"));
        assert_eq!(looks.effect_of("goblin"), Some("claws"));
        assert_eq!(looks.effect_of("npc_malloryish"), None);
    }

    #[test]
    fn a_harder_hit_is_larger_up_to_a_limit() {
        assert!(scale_of(24, 12) > scale_of(12, 12) && scale_of(400, 12) <= 3.4);
    }

    /// The demo's own two duelists have no art of their own, and hit as the engine shows it.
    #[test]
    fn every_fighter_of_the_roster_has_a_heavy_hit() {
        let pack = crate::smash_pack::PACK.prepared();
        let rules = crate::rules::smash_rules_in(&pack);
        for fighter in rules.roster.iter().filter(|id| !id.starts_with("smash_duelist_")) {
            assert!(StrongHits(Arc::new(rules.strong_hits.clone())).effect_of(fighter).is_some(), "`{fighter}` has no row in `strong_hits`");
        }
    }
}
