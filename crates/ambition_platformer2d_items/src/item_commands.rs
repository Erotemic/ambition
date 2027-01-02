//! Shop and grant commands use the seat that made the request.
use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ParamKind,
    ParamSpec, PublishCommand,
};
use ambition_characters::control::PlayerSlot;
use ambition_items::{
    OwnedItems, item_catalog,
    shop::{ShopSide, ShopTransactionRequested, authored_price},
};
use bevy::prelude::{App, World};

const ITEM: ParamSpec = ParamSpec {
    name: "item",
    kind: ParamKind::Name,
    summary: "an item name or alias",
};
const PRICE: ParamSpec = ParamSpec {
    name: "price",
    kind: ParamKind::Number,
    summary: "a whole number of coins",
};
const COUNT: ParamSpec = ParamSpec {
    name: "count",
    kind: ParamKind::Number,
    summary: "how many items to grant",
};

pub(super) fn publish(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("item", "give"),
            summary: "give items to the caller",
            params: &[ITEM, COUNT],
        },
        give,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("item", "buy"),
            summary: "buy one item",
            params: &[ITEM, PRICE],
        },
        |w, a, c| trade(w, a, c, ShopSide::Buy),
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("item", "sell"),
            summary: "sell one item",
            params: &[ITEM, PRICE],
        },
        |w, a, c| trade(w, a, c, ShopSide::Sell),
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("item", "sell_valuables"),
            summary: "sell all valuables at their catalog prices",
            params: &[],
        },
        sell_valuables,
    );
}

fn give(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let [AuthoredArg::Name(name), AuthoredArg::Number(count)] = args else {
        return CommandOutcome::refused("expected an item and a count");
    };
    let Some(mut request) = item_grant(item_catalog(world), name, *count) else {
        return CommandOutcome::refused(format!("unknown item or invalid count: {name} {count}"));
    };
    request.participant = context.seat.map(PlayerSlot);
    if world.write_message(request).is_none() {
        return CommandOutcome::refused("no item grants in this composition");
    }
    CommandOutcome::Done
}
fn trade(
    world: &mut World,
    args: &[AuthoredArg],
    context: &CommandContext,
    side: ShopSide,
) -> CommandOutcome {
    let [AuthoredArg::Name(name), AuthoredArg::Number(price)] = args else {
        return CommandOutcome::refused("expected an item and a price");
    };
    let Some(item) = item_catalog(world).item_by_dialog_id(name) else {
        return CommandOutcome::refused(format!("unknown item {name}"));
    };
    let price = match authored_price(*price) {
        Ok(coins) => coins,
        Err(problem) => return CommandOutcome::refused(problem.observed().to_string()),
    };
    if world
        .write_message(ShopTransactionRequested {
            participant: context.seat.map(PlayerSlot),
            item,
            price,
            side,
        })
        .is_none()
    {
        return CommandOutcome::refused("no shop in this composition");
    }
    CommandOutcome::Done
}
fn sell_valuables(
    world: &mut World,
    _: &[AuthoredArg],
    context: &CommandContext,
) -> CommandOutcome {
    let Some(owned) = world.get_resource::<OwnedItems>() else {
        return CommandOutcome::refused("no inventory");
    };
    let offers: Vec<_> = item_catalog(world)
        .rows()
        .filter(|(_, meta)| meta.value > 0)
        .map(|(item, meta)| (item, owned.count(item), meta.value))
        .filter(|(_, count, _)| *count > 0)
        .collect();
    for (item, count, value) in offers {
        let price = i32::try_from(value).unwrap_or(i32::MAX);
        for _ in 0..count {
            if world
                .write_message(ShopTransactionRequested {
                    participant: context.seat.map(PlayerSlot),
                    item,
                    price,
                    side: ShopSide::Sell,
                })
                .is_none()
            {
                return CommandOutcome::refused("no shop in this composition");
            }
        }
    }
    CommandOutcome::Done
}
fn item_grant(
    items: &ambition_items::ItemCatalog,
    kind: &str,
    count: f64,
) -> Option<ambition_items::ItemGrantRequested> {
    if !count.is_finite() || count < 1.0 || count > u32::MAX as f64 {
        return None;
    }
    let item = items.item_by_dialog_id(kind)?;
    Some(ambition_items::ItemGrantRequested {
        participant: None,
        item,
        count: count as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Loose item spelling is tested in the item domain's own condition.

    #[test]
    fn item_grant_resolves_known_kinds_and_ignores_bad_input() {
        // The legacy "health_potion" / "healthpotion" alias resolves to HealthCell.
        assert_eq!(
            item_grant(ambition_items::test_item_catalog(), "health_potion", 2.0),
            Some(ambition_items::ItemGrantRequested {
                participant: None,
                item: ambition_items::test_item("healthcell"),
                count: 2
            })
        );
        // Loose spelling resolves, and the count is floored: Yarn arithmetic is
        // f32, so "1.9 potions" is valid input.
        assert_eq!(
            item_grant(ambition_items::test_item_catalog(), "HealthPotion", 1.9),
            Some(ambition_items::ItemGrantRequested {
                participant: None,
                item: ambition_items::test_item("healthcell"),
                count: 1
            })
        );

        // Unknown kind asks for nothing.
        assert_eq!(
            item_grant(
                ambition_items::test_item_catalog(),
                "definitely_not_an_item",
                5.0
            ),
            None
        );
        // Non-positive count asks for nothing.
        assert_eq!(
            item_grant(ambition_items::test_item_catalog(), "DataChip", 0.0),
            None
        );
        assert_eq!(
            item_grant(ambition_items::test_item_catalog(), "DataChip", -3.0),
            None
        );
    }
}
