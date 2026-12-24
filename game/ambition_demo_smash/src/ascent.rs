//! A fighter who changes form as a match goes: Mallory starts as herself,
//! turns to Malice on the first hit she lands or takes, and turns to Heart of Gold when her
//! Limit fills.
//!
//! The rule holds no state of its own. Which stage a fighter is at is the form
//! the body wears (`CharacterForm`, rollback state already), and how long Heart
//! of Gold has left is the Limit meter itself, which runs down while she wears
//! it. A rewind restores both, so it restores the ascent.
//!
//! - **First hit:** the tick a fighter's strike reaches the starting form, or
//!   the starting form's strike reaches a fighter, the body puts on
//!   `on_first_hit` with no arrival beat, so its move or its stagger plays on.
//!   A swing that meets nothing, or a shield, changes nobody.
//! - **Full Limit:** a full meter in any other form of the character puts on
//!   `on_full_limit` with the look's arrival beat. The meter then stops filling
//!   and drains over `full_limit_seconds`; when it is empty the body goes back
//!   to `on_first_hit`, with the meter at zero.
//! - **Lost stock:** a respawn puts the starting form back on. `restart_body`
//!   already empties the meter.

use std::sync::Arc;

use ambition_platformer2d::characters::actor::{CharacterForm, WornSkin};
use ambition_platformer2d::engine_core::resources::ActorResources;
use ambition_platformer2d::entity_catalog::smash_limit::LIMIT;
use ambition_platformer2d::entity_catalog::CharacterId;
use ambition_platformer2d::engine_core::replay_messages::ReplayMessageReader;
use bevy::prelude::*;
use serde::Deserialize;

/// One fighter's ascent, as `ascents` in the pack's `smash_rules.ron` states it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormAscent {
    /// The form a seat starts in, and goes back to after a lost stock.
    pub fighter: String,
    /// The form the first hit it lands or takes turns the fighter into. Also where the timed
    /// form ends.
    pub on_first_hit: String,
    /// The form a full Limit turns the fighter into, for a while.
    pub on_full_limit: String,
    /// How long `on_full_limit` lasts, in seconds of match time.
    pub full_limit_seconds: f32,
}

/// The match's ascents. A room whose game declares none changes nobody.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SmashAscents(pub Arc<[FormAscent]>);

impl SmashAscents {
    /// The ascent whose stages include `form`.
    pub fn of_form(&self, form: &str) -> Option<&FormAscent> {
        self.0
            .iter()
            .find(|ascent| [&ascent.fighter, &ascent.on_first_hit, &ascent.on_full_limit].iter().any(|id| id.as_str() == form))
    }

    /// Whether `form` is a timed form, whose meter is its clock and must not
    /// fill.
    pub fn is_timed(&self, form: &str) -> bool {
        self.0.iter().any(|ascent| ascent.on_full_limit == form)
    }
}

type Wardrobe<'w, 's> = (
    Commands<'w, 's>,
    ambition_platformer2d::characters::prepared::SessionCast<'w>,
);

fn put_on_in_stride(
    (commands, cast): &mut Wardrobe,
    body: Entity,
    look: &str,
    form: &mut CharacterForm,
    skin: Option<&WornSkin>,
) {
    if let Err(refusal) = ambition_platformer2d::combat::wear::wear_look_in_stride(
        commands,
        body,
        &CharacterId::new(look),
        cast.get(),
        form,
        skin,
    ) {
        warn!("an ascent asked {body:?} to wear `{look}`: {refusal}");
    }
}

/// The first hit landed or taken in the starting form turns the fighter.
///
/// In `CombatSet::ContentFlavor`, after `Resolve`, as `fill_limit_meters` is:
/// it reads this tick's hits.
pub fn ascend_on_the_first_hit(
    rule: ambition_platformer2d::world::governing_rules::RulesOf<SmashAscents>,
    mut wardrobe: Wardrobe,
    mut hits: ReplayMessageReader<ambition_platformer2d::combat::hitbox::ResolvedBodyHit>,
    mut fighters: Query<(&mut CharacterForm, Option<&WornSkin>)>,
) {
    for hit in hits.read() {
        // Between two fighters: a blast zone and a fighter's own blow name no
        // rival.
        let Some(attacker) = hit.attacker.filter(|attacker| *attacker != hit.victim) else {
            continue;
        };
        for body in [attacker, hit.victim] {
            let Ok((mut form, skin)) = fighters.get_mut(body) else {
                continue;
            };
            let Some(ascent) = rule.of(body).and_then(|ascents| ascents.of_form(form.id())) else {
                continue;
            };
            if form.id() == ascent.fighter {
                let look = ascent.on_first_hit.clone();
                put_on_in_stride(&mut wardrobe, body, &look, &mut form, skin);
            }
        }
    }
}

/// A full Limit turns the fighter into the timed form; the timed form runs its
/// meter down and ends when the meter is empty.
///
/// After `fill_limit_meters`, which does not fill a timed form's meter.
pub fn ascend_on_a_full_limit(
    rule: ambition_platformer2d::world::governing_rules::RulesOf<SmashAscents>,
    time: Res<ambition_platformer2d::time::WorldTime>,
    mut wardrobe: Wardrobe,
    sprite_content: Res<ambition_platformer2d::sprite_sheet::SpriteContent>,
    authored: Option<Res<ambition_platformer2d::character::AuthoredSheets>>,
    mut fighters: Query<(Entity, &mut CharacterForm, Option<&WornSkin>, &mut ActorResources)>,
) {
    let dt = time.sim_dt();
    for (body, mut form, skin, mut bank) in &mut fighters {
        let Some(ascent) = rule.of(body).and_then(|ascents| ascents.of_form(form.id())).cloned() else {
            continue;
        };
        let Some(limit) = bank.level_of_mut(&LIMIT) else {
            continue;
        };
        if form.id() == ascent.on_full_limit {
            if ascent.full_limit_seconds > 0.0 {
                limit.drain(limit.max / ascent.full_limit_seconds * dt);
            } else {
                limit.drain(limit.max);
            }
            if limit.current <= 0.0 {
                // The way back down is a beat, as the way up is.
                let (commands, cast) = &mut wardrobe;
                if let Err(refusal) = ambition_platformer2d::combat::wear::wear_look(
                    commands,
                    body,
                    &CharacterId::new(ascent.on_first_hit.as_str()),
                    cast.get(),
                    &sprite_content,
                    authored.as_deref(),
                    &mut form,
                    skin,
                ) {
                    warn!("an ascent asked {body:?} to wear `{}`: {refusal}", ascent.on_first_hit);
                }
            }
        } else if limit.max > 0.0 && limit.current >= limit.max {
            let (commands, cast) = &mut wardrobe;
            if let Err(refusal) = ambition_platformer2d::combat::wear::wear_look(
                commands,
                body,
                &CharacterId::new(ascent.on_full_limit.as_str()),
                cast.get(),
                &sprite_content,
                authored.as_deref(),
                &mut form,
                skin,
            ) {
                warn!("an ascent asked {body:?} to wear `{}`: {refusal}", ascent.on_full_limit);
            }
        }
    }
}

/// A fighter that lost a stock comes back in its starting form, with that
/// form's arrival beat (its way back from the forms it had).
pub fn a_lost_stock_starts_over(
    rule: ambition_platformer2d::world::governing_rules::RulesOf<SmashAscents>,
    mut due: ambition_platformer2d::engine_core::replay_messages::ReplayMessageReader<ambition_platformer2d::actor::FighterRespawnDue>,
    mut wardrobe: Wardrobe,
    sprite_content: Res<ambition_platformer2d::sprite_sheet::SpriteContent>,
    authored: Option<Res<ambition_platformer2d::character::AuthoredSheets>>,
    mut fighters: Query<(&mut CharacterForm, Option<&WornSkin>)>,
) {
    for event in due.read() {
        let Ok((mut form, skin)) = fighters.get_mut(event.body) else {
            continue;
        };
        let Some(ascent) = rule.of(event.body).and_then(|ascents| ascents.of_form(form.id())).cloned() else {
            continue;
        };
        if form.id() != ascent.fighter {
            let (commands, cast) = &mut wardrobe;
            if let Err(refusal) = ambition_platformer2d::combat::wear::wear_look(
                commands,
                event.body,
                &CharacterId::new(ascent.fighter.as_str()),
                cast.get(),
                &sprite_content,
                authored.as_deref(),
                &mut form,
                skin,
            ) {
                warn!("an ascent asked {:?} to wear `{}`: {refusal}", event.body, ascent.fighter);
            }
        }
    }
}
