//! The verbs a body's worn equipment withholds, as a ceiling on its abilities
//! (ABILITY-VARIANTS 3), and the verbs it lends.
//!
//! A row can stand for a lower level of an ability the body's own kit has
//! whole: Precision Blink's level 1 is the quick blink without the aimed one.
//! The row names those verbs (`EquipmentRow::withholds`). This source writes
//! the worn set's withheld and lent verbs into the body's
//! `AbilityContributions` each tick as one application of up to two terms,
//! and withdraws it when no worn row withholds or lends anything, so the kit
//! itself is never edited and a row taken off gives its verbs back.

use bevy::prelude::*;

use ambition_characters::equipment::WornEquipment;
use ambition_platformer2d_core::{AbilityContribution, AbilityContributions, AbilitySet};

/// The worn equipment's key in a body's `AbilityContributions`: its
/// withheld verbs (an access ceiling) and its lent verbs, one application.
pub const EQUIPMENT_VERBS: &str = "equipment.verbs";

/// The ceiling the rows of `worn` put on a body: every verb but the ones some
/// row withholds, or `None` when no row withholds a verb. A verb name the
/// ability set does not know withholds nothing; the item schema refuses it at
/// admission, so it reaches here only from a row built in code.
pub fn worn_ceiling(worn: &WornEquipment) -> Option<AbilitySet> {
    let mut ceiling = AbilitySet::ALL;
    let mut withholds = false;
    for verb in worn.rows.iter().flat_map(|row| &row.withholds) {
        if let Some(allowed) = ceiling.verb_mut(verb) {
            *allowed = false;
            withholds = true;
        }
    }
    withholds.then_some(ceiling)
}

/// The verbs the rows of `worn` lend a body (a style of an ability its kit
/// has: Dash II's `surge_dash`), or `None` when no row lends one. As with
/// [`worn_ceiling`], a word that is no verb lends nothing.
pub fn worn_lends(worn: &WornEquipment) -> Option<AbilitySet> {
    // Not `NONE` as it is: that keeps the permissions every kit has, and a
    // row lends only what it names.
    let mut lent = AbilitySet { ranged: false, blink_slow: false, ..AbilitySet::NONE };
    let mut lends = false;
    for verb in worn.rows.iter().flat_map(|row| &row.lends) {
        if let Some(granted) = lent.verb_mut(verb) {
            *granted = true;
            lends = true;
        }
    }
    lends.then_some(lent)
}

/// Each wearer's body takes the ceiling of what it wears, and the verbs it
/// lends.
pub fn withhold_the_worn_verbs(mut bodies: Query<(&WornEquipment, &mut AbilityContributions)>) {
    for (worn, mut contributions) in &mut bodies {
        let mut terms = [AbilityContribution::Lend(AbilitySet::NONE); 2];
        let mut count = 0;
        for term in [worn_ceiling(worn).map(AbilityContribution::AccessCeiling), worn_lends(worn).map(AbilityContribution::Lend)]
            .into_iter()
            .flatten()
        {
            terms[count] = term;
            count += 1;
        }
        // Read through the shared borrow, so a stable worn set writes nothing.
        if contributions.terms(EQUIPMENT_VERBS).eq(terms[..count].iter().copied()) {
            continue;
        }
        contributions.set_terms(EQUIPMENT_VERBS, &terms[..count]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_characters::equipment::EquipmentRow;

    /// A worn row that withholds the aimed blink takes it from a kit that has
    /// it and leaves the quick blink; taking the row off gives it back.
    #[test]
    fn a_worn_row_withholds_its_verbs_until_it_is_taken_off() {
        let mut kit = AbilitySet::default();
        kit.blink = true;
        kit.precision_blink = true;
        let mut app = App::new();
        app.add_systems(Update, withhold_the_worn_verbs);
        let level_one = EquipmentRow {
            id: "blink_1".into(),
            exclusive_slot: Some("blink".into()),
            withholds: vec!["precision_blink".into()],
            ..Default::default()
        };
        let body = app.world_mut().spawn((WornEquipment::new(vec![level_one]), AbilityContributions::default())).id();
        let verbs = |app: &App| app.world().get::<AbilityContributions>(body).unwrap().apply(kit);

        app.update();
        assert!(verbs(&app).blink && !verbs(&app).precision_blink, "level 1 blinks, without the aimed blink");

        app.world_mut().get_mut::<WornEquipment>(body).unwrap().unequip("blink_1");
        app.update();
        assert_eq!(verbs(&app), kit, "the row off, the kit is whole again");
    }
}
