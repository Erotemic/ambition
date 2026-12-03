//! Release a native pickup from the damage an object accepts.

use super::{StrikeOrigin, ae::AabbExt};
use ambition_entity_catalog::PickupKind;
use ambition_entity_catalog::placements::{
    BreakableReward, BreakableSpec, BreakableStateSpec, BreakableTriggerSpec, BreakRewardTrigger,
    HazardRespawn,
};
use ambition_interaction::AcceptedBreakableDamage;
use ambition_items::{ItemCatalog, ItemCategory};
use ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_vfx::vfx::BreakCause;
use bevy::prelude::*;

const MAX_QUANTITY: i32 = 999;

/// Check that the pickup and the return policy can use the same incarnation.
pub fn validate_reward(
    spec: &BreakableSpec, items: Option<&ItemCatalog>, runtime: bool,
) -> Result<(), String> {
    match &spec.reward {
        BreakableReward::None => Ok(()),
        BreakableReward::OnBreak { pickup, trigger } => {
            let hit = spec.trigger != BreakableTriggerSpec::OnStand && !spec.pogo_refresh;
            let stand = spec.trigger != BreakableTriggerSpec::OnHit
                && spec.collision != ambition_entity_catalog::placements::BreakableCollisionSpec::None;
            let eligible = match trigger {
                BreakRewardTrigger::Hit => hit,
                BreakRewardTrigger::Stand => stand,
                BreakRewardTrigger::Either => hit && stand,
            };
            if !eligible {
                return Err("The reward trigger requires a matching breakable trigger.".into());
            }
            match pickup {
                PickupKind::Health { amount } | PickupKind::Currency { amount } => {
                    validate_quantity(*amount)
                }
                PickupKind::Item { item_id } => {
                    let meta = items.and_then(|items| items.meta(items.item_by_dialog_id(item_id)?));
                    if meta.is_some_and(|meta| meta.category == ItemCategory::Consumable && meta.stack > 1) {
                        Ok(())
                    } else {
                        Err(format!("Reward item '{item_id}' requires a stackable consumable."))
                    }
                }
                _ => Err("A breakable reward requires currency, health, or a stackable consumable.".into()),
            }
        }
        BreakableReward::ByDamage { currency } => {
            validate_quantity(i32::from(*currency))?;
            if runtime || spec.respawn != HazardRespawn::OnRoomReload {
                return Err("A progressive reward requires an authored OnRoomReload placement.".into());
            }
            if spec.trigger != BreakableTriggerSpec::OnHit || spec.pogo_refresh {
                return Err("A progressive reward requires a breakable that accepts ordinary hits.".into());
            }
            if spec.state != BreakableStateSpec::Intact || spec.health_max < 1 || spec.health_current != spec.health_max {
                return Err("A new progressive reward requires full health.".into());
            }
            Ok(())
        }
    }
}

fn validate_quantity(amount: i32) -> Result<(), String> {
    if (1..=MAX_QUANTITY).contains(&amount) {
        Ok(())
    } else {
        Err(format!("A breakable reward quantity must be between 1 and {MAX_QUANTITY}."))
    }
}

fn released(reward: &BreakableReward, damage: AcceptedBreakableDamage, cause: BreakCause) -> Option<PickupKind> {
    match reward {
        BreakableReward::OnBreak { pickup, trigger } if damage.broke() => match (trigger, cause) {
            (BreakRewardTrigger::Hit | BreakRewardTrigger::Either, BreakCause::Hit)
            | (BreakRewardTrigger::Stand | BreakRewardTrigger::Either, BreakCause::Stand) => Some(pickup.clone()),
            _ => None,
        },
        BreakableReward::ByDamage { currency } if cause == BreakCause::Hit && damage.max_hp > 0 => {
            let paid = |hp: i32| {
                let taken = damage.max_hp - hp.clamp(0, damage.max_hp);
                i64::from(*currency) * i64::from(taken) / i64::from(damage.max_hp)
            };
            let amount = (paid(damage.new_hp) - paid(damage.old_hp)) as i32;
            (amount > 0).then_some(PickupKind::Currency { amount })
        }
        _ => None,
    }
}

pub(super) struct PreparedReward {
    pickup: PickupKind,
    name: String,
    parent: SimId,
    scope: SessionSpawnScope,
    pos: Vec2,
}

pub(super) fn prepare(
    source: &StrikeOrigin<'_>,
    feature_id: &str,
    reward: &BreakableReward,
    damage: AcceptedBreakableDamage,
    cause: BreakCause,
) -> Result<Option<PreparedReward>, &'static str> {
    let Some(pickup) = released(reward, damage, cause) else { return Ok(None); };
    let name = match &pickup {
        PickupKind::Health { .. } => "Health".to_owned(),
        PickupKind::Currency { .. } => "Coin".to_owned(),
        PickupKind::Item { item_id } => item_id.clone(),
        _ => return Err("This pickup kind is not a breakable reward."),
    };
    Ok(Some(PreparedReward {
        pickup,
        name,
        parent: source.object.cloned().unwrap_or_else(|| SimId::placement(feature_id)),
        scope: source.scope,
        pos: source.bounds.center(),
    }))
}

impl PreparedReward {
    pub(super) fn queue(self, commands: &mut Commands, ordinal: u64) {
        commands.queue(move |world: &mut World| {
            let mut name = self.name;
            if let PickupKind::Item { item_id } = &self.pickup {
                if let Some(item) = world.get_resource::<ItemCatalog>()
                    .and_then(|items| items.meta(items.item_by_dialog_id(item_id)?))
                {
                    name.clone_from(&item.display_name);
                }
            }
            ambition_platformer2d_items::loot::drop_room_pickup(
                &mut world.commands(), self.scope, &self.parent, ordinal, self.pos, name, self.pickup,
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn damage(max_hp: i32, old_hp: i32, new_hp: i32) -> AcceptedBreakableDamage {
        AcceptedBreakableDamage { old_hp, new_hp, max_hp }
    }

    #[test]
    fn staged_damage_and_overkill_release_the_same_total() {
        for (hp, total, cuts, expected) in [
            (9, 5, &[9, 8, 5, 0][..], &[0, 2, 3][..]),
            (7, 11, &[7, 6, 5, 4, 3, 2, 1, 0], &[1, 2, 1, 2, 1, 2, 2]),
            (7, 11, &[7, 5, 2, 0], &[3, 4, 4]),
            (7, 11, &[7, 0], &[11]),
            (7, 999, &[7, 5, 2, 0], &[285, 428, 286]),
        ] {
            let reward = BreakableReward::ByDamage { currency: total };
            let amounts: Vec<_> = cuts.windows(2).map(|cut| {
                match released(&reward, damage(hp, cut[0], cut[1]), BreakCause::Hit) {
                    Some(PickupKind::Currency { amount }) => amount,
                    None => 0,
                    _ => panic!("a deposit yielded a different pickup"),
                }
            }).collect();
            assert_eq!(amounts, expected);
            assert_eq!(amounts.iter().sum::<i32>(), i32::from(total));
            assert!(released(&reward, damage(hp, hp, 0), BreakCause::Consumption).is_none());
            assert!(released(&reward, damage(hp, hp, 0), BreakCause::Stand).is_none());
        }
    }

    #[test]
    fn progressive_rewards_require_a_fresh_room_incarnation() {
        let mut spec = BreakableSpec::new(9);
        spec.reward = BreakableReward::ByDamage { currency: 5 };
        for respawn in [HazardRespawn::Never, HazardRespawn::Persistent, HazardRespawn::AfterSeconds(1.0)] {
            spec.respawn = respawn;
            assert!(validate_reward(&spec, None, false).is_err());
        }
        spec.respawn = HazardRespawn::OnRoomReload;
        assert!(validate_reward(&spec, None, false).is_ok());
        assert!(validate_reward(&spec, None, true).is_err());
        spec.health_current -= 1;
        assert!(validate_reward(&spec, None, false).is_err());
    }
}
