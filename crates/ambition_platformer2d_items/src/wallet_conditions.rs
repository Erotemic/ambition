//! Authored WALLET conditions — "can the player pay for this?" — and the
//! command that pays a body for work ([`pay`]).
//!
//! ⛔⛔ THIS RETIRES A SECOND AUTHORITY, and the fork had more authored callers
//! than any condition the engine publishes. `can_afford(price)` was a bespoke
//! Yarn function closed over `YarnStateMirrorData::wallet_balance`, a per-frame <!-- cite-ok: records the second authority this retired; the name is gone by design -->
//! snapshot — and `kernel.yarn`'s shop menu calls it **ten** times, against
//! `inventory.holds`' seven and `boss.cleared`'s five.
//!
//! ⭐ THE MIGRATION WAS DECLARED FINISHED AND THIS SLIPPED THROUGH A REAL
//! ARGUMENT. `world-facts-observations-and-memory.md` ruled the mirror done by
//! enumerating its STRUCT FIELDS: `visit_counts` is dialogue bookkeeping and
//! `wallet_balance` is a NUMBER the boolean catalog cannot return. Both true.
//! But the fork lives in the FUNCTIONS bound over a field, and one field
//! carries two verbs of different shapes — `wallet_balance()` returns the
//! value and is genuinely exempt; `can_afford(price)` returns a BOOLEAN over
//! the same `i32` and is not. ⇒ Enumerate the authored surface, not the storage.
//!
//! ⚠ SO THE MIRROR'S `wallet_balance` FIELD STAYS, deliberately. An empty
//! mirror is not the goal; one authority per question is, and the numeric verb
//! still needs somewhere to read from.
//!
//! ⭐ A NUMBER PARAMETER, WITH A PRECEDENT: `body.fits 32` already takes a
//! `ParamKind::Number`, so no vocabulary is invented here — which was the
//! ruling's stated reason for believing the wallet inexpressible.

use ambition_characters::actor::BodyWallet;
use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, WhyNot,
};
use ambition_platformer2d_shared_tangle::{markers::PrimaryPlayer, sim_id::SimId};
use bevy::prelude::{With, World};

/// The domain segment every condition in this file is published under.
pub const DOMAIN: &str = "wallet";

const PRICE: ParamSpec = ParamSpec {
    name: "price",
    kind: ParamKind::Number,
    summary: "the cost in coins, as the authored shop line spells it",
};

/// `wallet.can_afford(price)` — does the player hold at least this much?
pub fn can_afford_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "can_afford"),
        summary: "true while the player's wallet holds at least the named price",
        params: &[PRICE],
    }
}

/// `wallet.can_afford` — see [`can_afford_descriptor`].
///
/// ⭐ AT LEAST, NOT MORE THAN: a price the player can exactly meet is
/// affordable. The shop's own `buy` spends `balance -= price` and refuses only
/// when short, so `>=` is what the simulation already does; `>` here would let
/// a menu line grey out an item the purchase would have allowed.
///
/// ⚠ NO WALLET IS `Unanswerable`, NOT `false` — the same rule the save-layer
/// arms use. A composition with no wallet has not recorded that the player is
/// broke; it has no notion of money at all, and answering "cannot afford"
/// would be a confident claim about a world with no currency.
pub fn can_afford(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let coins = match price_of(args) {
        Ok(coins) => coins,
        Err(refusal) => return refusal,
    };
    let Some(mut wallets) = world.try_query_filtered::<&BodyWallet, With<PrimaryPlayer>>() else {
        return ConditionOutcome::unanswerable(
            "no wallet is installed in this composition, so nothing has a price",
        );
    };
    // ⛔ EXACTLY ONE, because `apply_shop_transactions` takes exactly one
    // (`wallets.single_mut()`). Answering from the FIRST of several would let a
    // malformed or mid-transition world advertise affordability and then refuse
    // every purchase — the question and the action must fail on the same worlds.
    let mut found = wallets.iter(world);
    let (Some(balance), None) = (
        found.next().map(|wallet| wallet.balance),
        found.next(),
    ) else {
        return ConditionOutcome::unanswerable(
            "this composition does not have exactly one primary player's wallet, \
             so there is no single purse the shop would charge",
        );
    };
    ConditionOutcome::from_bool(balance >= coins, || {
        WhyNot::new(
            "wallet.can_afford",
            format!("{coins}"),
            format!("the player's wallet holds {balance}"),
        )
    })
}

/// The price a `wallet.can_afford` asks about, read the way `<<buy_item>>`
/// reads it (`ambition_items::shop::authored_price`), so a price this
/// refuses is a price the transaction refuses.
fn price_of(args: &[AuthoredArg]) -> Result<i32, ConditionOutcome> {
    let Some(price) = args[0].as_number() else {
        return Err(ConditionOutcome::unanswerable("`price` must be a number"));
    };
    ambition_items::shop::authored_price(price).map_err(|problem| {
        ConditionOutcome::unanswerable(format!("`{price}` is not a price: {}", problem.observed()))
    })
}

/// `wallet.can_afford` asked of one payer: that body's own purse. The
/// conversation selects the payer with [`crate::narrative::shop_payer`], the
/// rule the shop charges by, so the offer and the purchase ask one purse.
pub fn can_afford_for(world: &World, payer: bevy::prelude::Entity, args: &[AuthoredArg]) -> ConditionOutcome {
    let coins = match price_of(args) {
        Ok(coins) => coins,
        Err(refusal) => return refusal,
    };
    let Some(balance) = world.get::<BodyWallet>(payer).map(|wallet| wallet.balance) else {
        return ConditionOutcome::unanswerable("the payer has no wallet");
    };
    ConditionOutcome::from_bool(balance >= coins, || {
        WhyNot::new("wallet.can_afford", format!("{coins}"), format!("the payer's wallet holds {balance}"))
    })
}

const WHO: ParamSpec = ParamSpec {
    name: "who",
    kind: ParamKind::Individual,
    summary: "the body that is paid, such as `@initiator`",
};
const COINS: ParamSpec = ParamSpec {
    name: "coins",
    kind: ParamKind::Number,
    summary: "how many coins, a whole number of at least 1",
};

/// `wallet.pay(who, coins)`: a reward, a wage or a bounty. The author keeps it
/// to once with a flag.
pub fn pay(world: &mut World, args: &[AuthoredArg], _: &CommandContext) -> CommandOutcome {
    let (Some(who), Some(coins)) = (args[0].as_reference().cloned(), args[1].as_number()) else {
        return CommandOutcome::refused("a body, and how many coins it is paid");
    };
    let coins = match ambition_items::shop::authored_price(coins) {
        Ok(coins) if coins > 0 => coins,
        _ => return CommandOutcome::refused(format!("`{coins}` is not a whole number of coins")),
    };
    let mut bodies = world.query::<(&SimId, &mut BodyWallet)>();
    let Some((_, mut wallet)) = bodies.iter_mut(world).find(|(id, _)| **id == who) else {
        return CommandOutcome::refused(format!("{} has no purse here", who.as_str()));
    };
    wallet.balance = wallet.balance.saturating_add(coins);
    CommandOutcome::Done
}

/// Publishes the wallet domain's conditions and its command.
///
/// One plugin for one registration line, matching the inventory's and the
/// body's: composition adds it, and nothing else in the engine learns that the
/// purse can be asked about.
pub struct WalletConditionsPlugin;

impl bevy::prelude::Plugin for WalletConditionsPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use ambition_authored_logic::{PublishCommand, PublishCondition};
        crate::item_commands::publish(app);
        app.publish_command(
            CommandDescriptor {
                id: CommandId::new(DOMAIN, "pay"),
                summary: "put coins in a body's purse",
                params: &[WHO, COINS],
            },
            pay,
        );
        app.publish_subject_condition(can_afford_descriptor(), can_afford, can_afford_for);
    }
}

#[cfg(test)]
mod tests;
