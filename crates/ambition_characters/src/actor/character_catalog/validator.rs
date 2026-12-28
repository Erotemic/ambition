//! The catalog's row rules, stated once.
//!
//! `findings` walks a catalog and lists what each row must not do and which
//! named presets each row refers to. Two readers show the list:
//! [`validate`], for the RON reader (`CharacterCatalogFragment::from_ron`),
//! and the content schema, which turns each preset reference into a pack
//! reference and each problem into a diagnostic. A rule added here reaches both.

use std::collections::BTreeMap;

use super::entry::CharacterCatalogData;

/// A table of named values that a row can refer to by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PresetTable {
    /// The catalog's own rows.
    Character,
    Brain,
    ActionSet,
    AxisTuning,
    Locomotion,
    AutonomousProfile,
}

impl PresetTable {
    /// The catalog field that holds this table.
    pub(crate) fn field(self) -> &'static str {
        match self {
            Self::Character => "characters",
            Self::Brain => "brain_presets",
            Self::ActionSet => "action_set_presets",
            Self::AxisTuning => "axis_tuning_presets",
            Self::Locomotion => "locomotion_presets",
            Self::AutonomousProfile => "autonomous_profiles",
        }
    }

    pub(crate) fn contains(self, catalog: &CharacterCatalogData, name: &str) -> bool {
        match self {
            Self::Character => catalog.characters.contains_key(name),
            Self::Brain => catalog.brain_presets.contains_key(name),
            Self::ActionSet => catalog.action_set_presets.contains_key(name),
            Self::AxisTuning => catalog.axis_tuning_presets.contains_key(name),
            Self::Locomotion => catalog.locomotion_presets.contains_key(name),
            Self::AutonomousProfile => catalog.autonomous_profiles.contains_key(name),
        }
    }
}

/// One fact about one row: a problem, or a reference to check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Finding<'a> {
    pub character: &'a str,
    /// The authored field the finding is about, as a path (`portrait.image`).
    pub field: &'static str,
    pub kind: FindingKind<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FindingKind<'a> {
    /// A name or path that the row must fill is empty.
    Empty,
    /// An earlier row owns the same display name.
    SharedDisplayName { first: &'a str, display: &'a str },
    /// The row names a preset in `field` and also states its own value in
    /// `inline_field`. `what` is the fact both state ("feel", "policy", "gait").
    BothStated {
        inline_field: &'static str,
        what: &'static str,
    },
    /// The row refers to `name` in `table`. This is not a problem until the
    /// name is absent from the table; the reader decides how to resolve it.
    Reference { table: PresetTable, name: &'a str },
    /// The row states `field`, which has a meaning only beside `needed`.
    /// `why` says what `field` takes from `needed`.
    Needs {
        needed: &'static str,
        why: &'static str,
    },
    /// The value in `field` cannot become what it describes. `rule` says what
    /// the value must be.
    OutOfRange { rule: &'static str },
    /// The row's `mortality` or `death` tree cannot be evaluated as written.
    Tree { problem: String },
}

/// Every problem and preset reference of `catalog`, row by row in id order.
pub(crate) fn findings<'a>(catalog: &'a CharacterCatalogData) -> Vec<Finding<'a>> {
    let mut out = Vec::new();
    let mut display_name_owners: BTreeMap<&str, &str> = BTreeMap::new();

    for (id, entry) in &catalog.characters {
        let mut push = |field: &'static str, kind: FindingKind<'a>| {
            out.push(Finding {
                character: id.as_str(),
                field,
                kind,
            });
        };
        if entry.display_name.trim().is_empty() {
            push("display_name", FindingKind::Empty);
        } else if let Some(first) =
            display_name_owners.insert(entry.display_name.trim(), id.as_str())
        {
            push(
                "display_name",
                FindingKind::SharedDisplayName {
                    first,
                    display: entry.display_name.trim(),
                },
            );
        }
        // A row with no sheet can have the default one of its game. Assembly
        // refuses it when there is none.
        if !entry.manifest.is_empty() && !entry.manifest.ends_with(".ron") && !entry.manifest.ends_with(".png") {
            // The sheet image path is the manifest path with `.png` in place
            // of `.ron`; another suffix gives no image path.
            push(
                "manifest",
                FindingKind::OutOfRange {
                    rule: "a sheet manifest path ends in `.ron`; the sheet image is the \
                           same path with `.png`",
                },
            );
        }
        // A portrait is optional, and a PARTIAL one is not: a half-authored
        // portrait shows as a missing texture.
        if let Some(portrait) = &entry.portrait {
            for (field, value) in [
                ("portrait.image", &portrait.image),
                ("portrait.manifest", &portrait.manifest),
                ("portrait.default_clip", &portrait.default_clip),
            ] {
                if value.trim().is_empty() {
                    push(field, FindingKind::Empty);
                }
            }
        }

        // An EMPTY `default_brain` names no preset on purpose (see the field's doc).
        if !entry.default_brain.is_empty() {
            push(
                "default_brain",
                FindingKind::Reference {
                    table: PresetTable::Brain,
                    name: &entry.default_brain,
                },
            );
        }
        if let Some(generation) = &entry.generation {
            if entry.form_of.is_none() {
                push("generation", FindingKind::Needs { needed: "form_of", why: "a skin belongs to a character" });
            }
            if generation.lineage.trim().is_empty() || generation.era.trim().is_empty() {
                push("generation", FindingKind::OutOfRange { rule: "name the reviewed lineage and era" });
            }
            if entry.has_generation_mechanics() {
                push("generation", FindingKind::OutOfRange { rule: "a generation sets only presentation fields" });
            }
        } else {
            push(
                "default_action_set",
                FindingKind::Reference {
                    table: PresetTable::ActionSet,
                    name: &entry.default_action_set,
                },
            );
        }
        // A brain preset beside an authored policy decides nothing: the policy
        // is in charge. The row states one.
        if !entry.default_brain.is_empty() {
            let policy = if entry.autonomous_profile.is_some() {
                Some("autonomous_profile")
            } else if entry.named_autonomous_profile.is_some() {
                Some("named_autonomous_profile")
            } else {
                None
            };
            if let Some(inline_field) = policy {
                push(
                    "default_brain",
                    FindingKind::BothStated {
                        inline_field,
                        what: "policy (empty `default_brain` beside an authored one)",
                    },
                );
            }
        }
        // A named preset and the row's own value for the same fact: the row
        // must state one of them.
        for (field, table, name, inline_field, inline_stated, what) in [
            (
                "axis_tuning_preset",
                PresetTable::AxisTuning,
                entry.axis_tuning_preset.as_deref(),
                "axis_tuning",
                entry.axis_tuning.is_some(),
                "feel",
            ),
            (
                "named_autonomous_profile",
                PresetTable::AutonomousProfile,
                entry.named_autonomous_profile.as_deref(),
                "autonomous_profile",
                entry.autonomous_profile.is_some(),
                "policy",
            ),
            (
                "locomotion_preset",
                PresetTable::Locomotion,
                entry.locomotion_preset.as_deref(),
                "locomotion",
                entry.locomotion.is_some(),
                "gait",
            ),
        ] {
            let Some(name) = name else { continue };
            push(field, FindingKind::Reference { table, name });
            if inline_stated {
                push(field, FindingKind::BothStated { inline_field, what });
            }
        }
        // One file cannot say both that the character swims and that it drowns.
        if entry.in_water == Some(super::InWater::Drowns)
            && [entry.abilities.as_deref(), Some(&entry.actor_default_grants)]
                .into_iter()
                .flatten()
                .any(|grants| ambition_platformer2d_core::AbilitySet::compose(grants).swim)
        {
            push(
                "in_water",
                FindingKind::BothStated { inline_field: "abilities", what: "answer to water" },
            );
        }
        if let Some(insets) = entry.hurtbox_insets {
            if entry.hurtboxes.is_some() {
                push(
                    "hurtbox_insets",
                    FindingKind::BothStated {
                        inline_field: "hurtboxes",
                        what: "hurtbox",
                    },
                );
            }
            if entry.posed_body.is_none() {
                push(
                    "hurtbox_insets",
                    FindingKind::Needs {
                        needed: "posed_body",
                        why: "the insets are fractions of the body box its sheet authors at that scale",
                    },
                );
            }
            // The registration builds a box of (1 - left - right) by
            // (1 - top - bottom) of the body, and a hurtbox must have a finite,
            // positive size.
            let edges = [insets.left, insets.right, insets.top, insets.bottom];
            let leaves_a_box = edges.iter().all(|e| e.is_finite() && *e >= 0.0)
                && insets.left + insets.right < 1.0
                && insets.top + insets.bottom < 1.0;
            if !leaves_a_box {
                push(
                    "hurtbox_insets",
                    FindingKind::OutOfRange {
                        rule: "each inset is a finite fraction of at least 0, and left + right and top + bottom are each less than 1",
                    },
                );
            }
        }
        if let Some(name) = entry.form_of.as_deref() {
            push(
                "form_of",
                FindingKind::Reference {
                    table: PresetTable::Character,
                    name,
                },
            );
            // A look is seen at its character's place in the Hall, by that
            // character's conversation.
            if entry.hall_dialogue_id.is_some() {
                push(
                    "form_of",
                    FindingKind::BothStated {
                        inline_field: "hall_dialogue_id",
                        what: "Hall conversation (a look uses its character's)",
                    },
                );
            }
        }
        if let Some(name) = entry.part_of.as_deref() {
            push(
                "part_of",
                FindingKind::Reference {
                    table: PresetTable::Character,
                    name,
                },
            );
            // A part is seen as a part of its character, at that character's
            // place in the Hall.
            if entry.hall_dialogue_id.is_some() {
                push(
                    "part_of",
                    FindingKind::BothStated {
                        inline_field: "hall_dialogue_id",
                        what: "Hall conversation (a part has no stand)",
                    },
                );
            }
        }
        if let Some(name) = entry.derived_from.as_deref() {
            push(
                "derived_from",
                FindingKind::Reference {
                    table: PresetTable::Character,
                    name,
                },
            );
        }
        if let Some(name) = entry.provoked_profile.as_deref() {
            push(
                "provoked_profile",
                FindingKind::Reference {
                    table: PresetTable::AutonomousProfile,
                    name,
                },
            );
        }
        if let Some(traits) = entry.death_traits.as_ref() {
            for problem in tree_problems(traits, catalog) {
                push("death_traits", FindingKind::Tree { problem });
            }
        }
    }
    out
}

/// The problems of a row's mortality and death trees, with its provider's
/// fragments in place.
fn tree_problems(traits: &crate::actor::CharacterDeathTraits, catalog: &CharacterCatalogData) -> Vec<String> {
    let mut traits = traits.clone();
    if let Err(problem) = super::registry::inline_death_trees(&mut traits, catalog) {
        return vec![problem];
    }
    crate::actor::mortality::problems(
        traits.mortality.as_ref(),
        traits.death.as_ref(),
        &traits.deaths,
        &|tag| catalog.hit_tags.iter().any(|known| known == tag),
    )
}

/// Every problem in `catalog`, as one line each. An empty list means the
/// catalog is internally consistent.
pub fn validate(catalog: &CharacterCatalogData) -> Vec<String> {
    findings(catalog)
        .into_iter()
        .filter_map(|Finding { character, field, kind }| match kind {
            FindingKind::Empty => Some(format!("character '{character}' has an empty {field}")),
            FindingKind::SharedDisplayName { first, display } => Some(format!(
                "characters '{first}' and '{character}' share display_name '{display}'"
            )),
            FindingKind::BothStated { inline_field, what } => Some(format!(
                "character '{character}' states both {inline_field} and {field}; state one {what}"
            )),
            FindingKind::Reference { table, name } => (!table.contains(catalog, name)).then(|| {
                format!(
                    "character '{character}' {field} '{name}' not found in {}",
                    table.field()
                )
            }),
            FindingKind::Needs { needed, why } => Some(format!(
                "character '{character}' states {field} without {needed}: {why}"
            )),
            FindingKind::OutOfRange { rule } => {
                Some(format!("character '{character}' {field} is out of range: {rule}"))
            }
            FindingKind::Tree { problem } => Some(format!("character '{character}' {field}: {problem}")),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor::character_catalog::parse_catalog;

    #[test]
    fn incomplete_portrait_references_are_rejected() {
        let catalog = parse_catalog(
            r#"(
                brain_presets: { "idle": StandStill },
                action_set_presets: { "peaceful": (move_style: Walk) },
                characters: {
                    "alpha": (
                        display_name: "Alpha",
                        manifest: "alpha.ron",
                        portrait: Some((
                            image: "",
                            manifest: "alpha_portraits.ron",
                            default_clip: "default",
                        )),
                        tier: MainHall,
                        body_kind: Standard,
                        composition: None,
                        default_brain: "idle",
                        default_action_set: "peaceful",
                        tags: [],
                    ),
                },
            )"#,
        );
        assert_eq!(
            validate(&catalog),
            vec!["character 'alpha' has an empty portrait.image".to_string()]
        );
    }

    #[test]
    fn duplicate_display_names_are_rejected_deterministically() {
        let catalog = parse_catalog(
            r#"(
                brain_presets: { "idle": StandStill },
                action_set_presets: { "peaceful": (move_style: Walk) },
                characters: {
                    "alpha": (
                        display_name: "Shared", manifest: "alpha.ron",
                        tier: MainHall, body_kind: Standard, composition: None,
                        default_brain: "idle", default_action_set: "peaceful", tags: [],
                    ),
                    "beta": (
                        display_name: "Shared", manifest: "beta.ron",
                        tier: MainHall, body_kind: Standard, composition: None,
                        default_brain: "idle", default_action_set: "peaceful", tags: [],
                    ),
                },
            )"#,
        );
        assert_eq!(
            validate(&catalog),
            vec!["characters 'alpha' and 'beta' share display_name 'Shared'".to_string()]
        );
    }
}
