//! Compose provider-authored character catalog values.
//!
//! Each experience provider registers one fragment. The registry rebuilds the
//! assembled [`CharacterCatalog`] deterministically after every registration,
//! so plugin order is not authority. Local preset names are namespaced during
//! assembly; character ids remain the cross-provider identity and therefore
//! must be globally unique within one `App`.

use std::collections::BTreeMap;
use std::fmt;

use bevy::prelude::Resource;

use super::{try_parse_catalog, validator, CharacterCatalog, CharacterCatalogData};

/// One provider's immutable character definitions. Both constructors refuse a
/// catalog with a problem, so a fragment that exists is a valid one.
#[derive(Clone, Debug)]
pub struct CharacterCatalogFragment {
    source: Option<String>,
    provider_id: String,
    default_character_id: Option<String>,
    catalog: CharacterCatalogData,
    /// What this provider answers for its characters when they are silent.
    declaration: ProviderDeclaration,
}

/// A provider's answers for the questions its characters may leave open.
///
/// Each is CONTENT: the engine holds no fallback for either, so a provider
/// that declares nothing gives a silent character nothing. Resolved into every
/// prepared character at the barrier, so no constructor or runtime road asks
/// again.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct ProviderDeclaration {
    /// The verbs an unauthored character wears as an actor body. See
    /// [`CharacterCatalogFragment::with_actor_default_abilities`].
    pub actor_abilities: Option<ambition_platformer2d_core::AbilitySet>,
    /// Every actor of this provider swims unless its file says that it drowns.
    /// See [`CharacterCatalogFragment::with_swimming_actors`].
    pub actors_swim: bool,
    /// The policy a character that names none is driven by once provoked. See
    /// [`CharacterCatalogFragment::with_default_provoked_profile`].
    pub provoked_profile: Option<crate::brain::BrainProfileRef>,
    /// The footwork of this provider's actors. See
    /// [`CharacterCatalogFragment::with_actor_footwork`].
    pub actor_footwork: ambition_platformer2d_core::ActorFootwork,
}

impl CharacterCatalogFragment {
    pub fn from_ron(
        provider_id: impl Into<String>,
        default_character_id: Option<impl Into<String>>,
        catalog_ron: &str,
    ) -> Result<Self, CharacterCatalogAssemblyError> {
        Self::build(None, provider_id, default_character_id, catalog_ron)
    }

    /// The same, plus WHERE the text came from.
    ///
    /// Milestone E asked authoring diagnostics to name "which FILE, which ID,
    /// and which FIELD". The id and the field were already there — the
    /// validator says `character 'x' has empty spritesheet path` — but nothing
    /// could name a file, because the API took an anonymous `&str` and there was
    /// no filename anywhere in it to report. A caller
    /// holding an `include_str!` knows the path; this is where it says so.
    ///
    /// ```ignore
    /// CharacterCatalogFragment::from_ron_at(
    ///     "assets/data/outlander_catalog.ron",
    ///     "outlander",
    ///     Some("outlander_wanderer"),
    ///     include_str!("../assets/data/outlander_catalog.ron"),
    /// )
    /// ```
    pub fn from_ron_at(
        source: impl Into<String>,
        provider_id: impl Into<String>,
        default_character_id: Option<impl Into<String>>,
        catalog_ron: &str,
    ) -> Result<Self, CharacterCatalogAssemblyError> {
        Self::build(
            Some(source.into()),
            provider_id,
            default_character_id,
            catalog_ron,
        )
    }

    /// Build a fragment from a catalog the CONTENT COMPILER already prepared.
    ///
    /// this exists so production registration and the compiler are not two
    /// authorities. `from_ron` reparses and re-validates the same bytes
    /// through the legacy path, so a pack could pass `compile()` and still be
    /// assembled by a different reader with different defaults — the exact
    /// "validated but the game loaded something else" split the compiler was
    /// built to close, surviving one layer above it.
    ///
    /// No re-parse and no second validation: the compiler already refused everything
    /// `validator::validate` would have, and running it again would only create a second place
    /// for the two to disagree.
    pub fn from_prepared(
        source: impl Into<String>,
        provider_id: impl Into<String>,
        default_character_id: Option<impl Into<String>>,
        catalog: CharacterCatalogData,
    ) -> Result<Self, CharacterCatalogAssemblyError> {
        let provider_id = provider_id.into();
        if provider_id.trim().is_empty() {
            return Err(CharacterCatalogAssemblyError::EmptyProviderId);
        }
        let source = Some(source.into());
        let default_character_id = default_character_id.map(Into::into);
        if let Some(default_id) = default_character_id.as_deref() {
            // The ONE check the compiler cannot make: which row this PROVIDER
            // treats as its default is a composition fact, not a content fact.
            if !catalog.characters.contains_key(default_id) {
                return Err(CharacterCatalogAssemblyError::MissingDefaultCharacter {
                    provider_id,
                    source,
                    character_id: default_id.to_string(),
                });
            }
        }
        Ok(Self {
            source,
            provider_id,
            default_character_id,
            catalog,
            declaration: ProviderDeclaration::default(),
        })
    }

    fn build(
        source: Option<String>,
        provider_id: impl Into<String>,
        default_character_id: Option<impl Into<String>>,
        catalog_ron: &str,
    ) -> Result<Self, CharacterCatalogAssemblyError> {
        let provider_id = provider_id.into();
        if provider_id.trim().is_empty() {
            return Err(CharacterCatalogAssemblyError::EmptyProviderId);
        }
        let mut catalog = try_parse_catalog(catalog_ron).map_err(|message| {
            CharacterCatalogAssemblyError::MalformedFragment {
                provider_id: provider_id.clone(),
                source: source.clone(),
                message,
            }
        })?;
        let mut validation = validator::validate(&catalog);
        validation.extend(catalog.resolve_heights().into_iter().map(|(id, problem)| format!("character `{id}`: {problem}")));
        if !validation.is_empty() {
            return Err(CharacterCatalogAssemblyError::InvalidFragment {
                provider_id,
                source,
                errors: validation,
            });
        }
        let default_character_id = default_character_id.map(Into::into);
        if let Some(default_id) = default_character_id.as_deref() {
            if !catalog.characters.contains_key(default_id) {
                return Err(CharacterCatalogAssemblyError::MissingDefaultCharacter {
                    provider_id,
                    source,
                    character_id: default_id.to_string(),
                });
            }
        }
        Ok(Self {
            source,
            provider_id,
            default_character_id,
            catalog,
            declaration: ProviderDeclaration::default(),
        })
    }

    /// Declare what this provider's unauthored characters can do as actors.
    ///
    /// A body's verbs are content: the definition's set, else the catalog
    /// row's grants, else THIS. The engine holds no fallback of its own, so a
    /// provider that declares nothing gives an unauthored character no verbs.
    pub fn with_actor_default_abilities(
        mut self,
        abilities: ambition_platformer2d_core::AbilitySet,
    ) -> Self {
        self.declaration.actor_abilities = Some(abilities);
        self
    }

    /// Declare that each character of this provider swims as an actor, also one
    /// that states its own ability list, unless its file states
    /// `in_water: Some(Drowns)`.
    pub fn with_swimming_actors(mut self) -> Self {
        self.declaration.actors_swim = true;
        self
    }

    /// Declare the footwork of every actor this provider builds: whether it
    /// keeps its facing in the air, and what its roll costs.
    pub fn with_actor_footwork(mut self, footwork: ambition_platformer2d_core::ActorFootwork) -> Self {
        self.declaration.actor_footwork = footwork;
        self
    }

    /// Declare the policy this provider's characters are driven by once
    /// provoked, when they name none of their own: a profile in this
    /// provider's `autonomous_profiles`, resolved like a character's own
    /// `provoked_profile_ref`. A provider that declares none leaves a silent
    /// character unprovokable: striking it does not invent a fighter.
    pub fn with_default_provoked_profile(mut self, profile: impl Into<String>) -> Self {
        self.declaration.provoked_profile = Some(crate::brain::BrainProfileRef::new(profile));
        self
    }

    pub fn provider_id(&self) -> &str {
        &self.provider_id
    }

    pub fn default_character_id(&self) -> Option<&str> {
        self.default_character_id.as_deref()
    }

    pub fn catalog(&self) -> &CharacterCatalogData {
        &self.catalog
    }
}

/// All linked provider fragments for one Bevy `App`.
#[derive(Resource, Clone, Debug, Default)]
pub struct CharacterCatalogRegistry {
    pub(super) motion: super::motion::MotionReaders,
    fragments: BTreeMap<String, CharacterCatalogFragment>,
    /// The sheet of a row that names none.
    default_sheet: Option<String>,
}

impl CharacterCatalogRegistry {
    pub fn register(
        &mut self,
        fragment: CharacterCatalogFragment,
    ) -> Result<(), CharacterCatalogAssemblyError> {
        if let Some(existing) = self.fragments.get(&fragment.provider_id) {
            if existing.default_character_id == fragment.default_character_id
                && existing.catalog == fragment.catalog
                && existing.declaration == fragment.declaration
            {
                return Ok(());
            }
            return Err(CharacterCatalogAssemblyError::DuplicateProvider {
                provider_id: fragment.provider_id,
            });
        }
        self.fragments
            .insert(fragment.provider_id.clone(), fragment);
        Ok(())
    }

    /// The manifest path of the sheet that a character without one has, also
    /// one that is registered or reloaded later.
    pub fn set_default_sheet(&mut self, manifest: impl Into<String>) {
        self.default_sheet = Some(manifest.into());
    }

    pub fn providers(&self) -> impl Iterator<Item = &str> {
        self.fragments.keys().map(String::as_str)
    }

    /// Canonical provider-owned authored fragments for prepared-content
    /// fingerprinting. Provider order is the `BTreeMap` order; raw source is
    /// included because it is the exact validated definition assembled by this
    /// same-build contract. The provider's declaration is canonical RON, or
    /// `None` when it declared nothing.
    pub fn canonical_fragments(&self) -> Vec<(String, Option<String>, Option<String>, String)> {
        self.fragments
            .iter()
            .map(|(provider, fragment)| {
                let canonical_catalog = ron::ser::to_string(&fragment.catalog)
                    .expect("validated character catalog must serialize canonically");
                let declaration = (fragment.declaration != ProviderDeclaration::default()).then(|| {
                    ron::ser::to_string(&fragment.declaration).expect("a declaration serializes")
                });
                (
                    provider.clone(),
                    fragment.default_character_id.clone(),
                    declaration,
                    canonical_catalog,
                )
            })
            .collect()
    }

    pub fn deterministic_dump(&self) -> String {
        let mut out = String::new();
        for (provider, default, _, source) in self.canonical_fragments() {
            out.push_str(&format!(
                "provider\t{provider}\t{}\t{}\n",
                default.as_deref().unwrap_or("-"),
                source.len()
            ));
        }
        out
    }

    /// The registry with `fragment` in place of its provider's current one
    /// (or added), and what it assembles. For a content reload: the candidate
    /// is checked whole before anything is published.
    pub fn with_replaced(
        &self,
        fragment: CharacterCatalogFragment,
    ) -> Result<(Self, AssembledCharacterCatalog), CharacterCatalogAssemblyError> {
        let mut next = self.clone();
        next.fragments.insert(fragment.provider_id.clone(), fragment);
        let assembled = next.assemble()?;
        Ok((next, assembled))
    }

    pub fn assemble(&self) -> Result<AssembledCharacterCatalog, CharacterCatalogAssemblyError> {
        let mut autonomous_profiles = BTreeMap::new();
        let mut axis_tuning_presets = BTreeMap::new();
        let mut locomotion_presets = BTreeMap::new();
        let mut brain_presets = BTreeMap::new();
        let mut action_set_presets = BTreeMap::new();
        let mut characters = BTreeMap::new();
        let mut defaults = BTreeMap::new();
        let mut declarations = BTreeMap::new();
        let mut owners: BTreeMap<String, String> = BTreeMap::new();
        let mut hit_tags: Vec<String> = Vec::new();
        // Each fragment is valid alone. A join can break two things: a tree of
        // a row, and a display name that two providers use.
        let mut problems: Vec<String> = Vec::new();
        let mut display_names: BTreeMap<String, String> = BTreeMap::new();

        for (provider_id, fragment) in &self.fragments {
            let brain_names: BTreeMap<String, String> = fragment
                .catalog
                .brain_presets
                .keys()
                .map(|name| (name.clone(), namespaced(provider_id, name)))
                .collect();
            let action_names: BTreeMap<String, String> = fragment
                .catalog
                .action_set_presets
                .keys()
                .map(|name| (name.clone(), namespaced(provider_id, name)))
                .collect();

            // Namespaced like every other preset map: a name is local to the
            // provider that authored it, so two games may both say "striker".
            for (local_name, profile) in &fragment.catalog.autonomous_profiles {
                autonomous_profiles.insert(namespaced(provider_id, local_name), *profile);
            }
            for (local_name, preset) in &fragment.catalog.axis_tuning_presets {
                axis_tuning_presets.insert(namespaced(provider_id, local_name), *preset);
            }
            for (local_name, preset) in &fragment.catalog.locomotion_presets {
                locomotion_presets.insert(namespaced(provider_id, local_name), *preset);
            }
            for (local_name, preset) in &fragment.catalog.brain_presets {
                brain_presets.insert(brain_names[local_name].clone(), preset.clone());
            }
            for (local_name, preset) in &fragment.catalog.action_set_presets {
                action_set_presets.insert(action_names[local_name].clone(), preset.clone());
            }

            hit_tags.extend(fragment.catalog.hit_tags.iter().cloned());

            for (character_id, entry) in &fragment.catalog.characters {
                if let Some(existing_provider) = owners.get(character_id) {
                    return Err(CharacterCatalogAssemblyError::DuplicateCharacter {
                        character_id: character_id.clone(),
                        first_provider: existing_provider.clone(),
                        second_provider: provider_id.clone(),
                    });
                }
                let mut entry = entry.clone();
                if entry.manifest.is_empty() {
                    match &self.default_sheet {
                        Some(sheet) => entry.manifest = sheet.clone(),
                        None => problems.push(format!("character '{character_id}' names no sheet: write `manifest`, or mount defaults that have one")),
                    }
                }
                let display = entry.display_name.trim();
                if let Some(first) = display_names.insert(display.to_owned(), character_id.clone()) {
                    problems.push(format!("characters '{first}' and '{character_id}' share display_name '{display}'"));
                }
                // A row's trees name fragments of its own provider; the
                // assembled catalog holds the fragments in place.
                if let Some(traits) = entry.death_traits.as_mut() {
                    if let Err(problem) = inline_death_trees(traits, &fragment.catalog) {
                        problems.push(format!("character '{character_id}': {problem}"));
                    }
                }
                // the provider, stated rather than inferred later. See
                // `CharacterCatalogEntry::provider`: this is the one moment the
                // pairing is known for certain, so it is written down here
                // instead of being recovered from a neighbouring key.
                entry.provider = provider_id.clone();
                if !entry.default_brain.is_empty() {
                    entry.default_brain = brain_names
                        .get(&entry.default_brain)
                        .expect("fragment validation guarantees the brain preset")
                        .clone();
                }
                if entry.generation.is_none() {
                    entry.default_action_set = action_names
                        .get(&entry.default_action_set)
                        .expect("fragment validation guarantees the action-set preset")
                        .clone();
                }
                entry.axis_tuning_preset = entry
                    .axis_tuning_preset
                    .as_deref()
                    .map(|name| namespaced(provider_id, name));
                entry.locomotion_preset = entry
                    .locomotion_preset
                    .as_deref()
                    .map(|name| namespaced(provider_id, name));
                entry.named_autonomous_profile = entry
                    .named_autonomous_profile
                    .as_deref()
                    .map(|name| namespaced(provider_id, name));
                entry.provoked_profile = entry
                    .provoked_profile
                    .as_deref()
                    .map(|name| namespaced(provider_id, name));
                owners.insert(character_id.clone(), provider_id.clone());
                characters.insert(character_id.clone(), entry);
            }

            if let Some(default_id) = &fragment.default_character_id {
                defaults.insert(provider_id.clone(), default_id.clone());
            }
            if fragment.declaration != ProviderDeclaration::default() {
                declarations.insert(provider_id.clone(), fragment.declaration.clone());
            }
        }

        // Same values, same keys, so the two cannot disagree.
        let autonomous_profiles_for_registry = autonomous_profiles.clone();
        let mut catalog = CharacterCatalog::from_data(CharacterCatalogData {
            autonomous_profiles,
            // Each provider has its own scale, and its heights are read by now.
            world_units_per_metre: None,
            axis_tuning_presets,
            locomotion_presets,
            brain_presets,
            action_set_presets,
            hit_tags: {
                hit_tags.sort_unstable();
                hit_tags.dedup();
                hit_tags
            },
            mortality_fragments: BTreeMap::new(),
            death_fragments: BTreeMap::new(),
            characters,
        });
        for (id, row) in &catalog.0.characters {
            let Some(motion) = &row.motion else { continue };
            let owner = &owners[id];
            let source = named(&self.fragments[owner].source);
            let walker = catalog.axis_tuning(id).map(|t| t.axis_swept_params()).unwrap_or_default();
            let spec = if row.momentum.is_some() {
                Err("choose either motion or momentum".to_owned())
            } else {
                self.motion.resolve(motion, walker)
            };
            match spec {
                Ok(spec) => { std::sync::Arc::make_mut(&mut catalog.1).insert(id.clone(), spec); }
                Err(problem) => problems.push(format!("{owner}{source} character {id}, kernel {}: {problem}", motion.kernel)),
            }
        }
        if !problems.is_empty() {
            return Err(CharacterCatalogAssemblyError::InvalidAssembly(problems));
        }
        let brain_profiles = BrainProfileRegistry {
            profiles: autonomous_profiles_for_registry,
        };
        Ok(AssembledCharacterCatalog {
            brain_profiles,
            catalog,
            defaults: CharacterCatalogDefaults(defaults),
            declarations: ProviderDeclarations(declarations),
            owners: CharacterCatalogOwners(owners),
        })
    }
}

/// Copy the provider's fragments in place of every `Use` in a row's trees.
pub(crate) fn inline_death_trees(
    traits: &mut crate::actor::CharacterDeathTraits,
    catalog: &CharacterCatalogData,
) -> Result<(), String> {
    use crate::actor::mortality::Inline;
    if let Some(tree) = traits.mortality.as_ref() {
        traits.mortality = Some(tree.inline(&catalog.mortality_fragments).map_err(|e| format!("mortality: {e}"))?);
    }
    if let Some(tree) = traits.death.as_ref() {
        traits.death = Some(tree.inline(&catalog.death_fragments).map_err(|e| format!("death: {e}"))?);
    }
    Ok(())
}

fn namespaced(provider_id: &str, local_name: &str) -> String {
    format!("{provider_id}::{local_name}")
}

/// Provider-specific default character ids.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct CharacterCatalogDefaults(pub BTreeMap<String, String>);

impl CharacterCatalogDefaults {
    pub fn for_provider(&self, provider_id: &str) -> Option<&str> {
        self.0.get(provider_id).map(String::as_str)
    }
}

/// Each provider's [`ProviderDeclaration`], keyed by provider id.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct ProviderDeclarations(pub BTreeMap<String, ProviderDeclaration>);

impl ProviderDeclarations {
    /// The footwork `provider_id` declared for its actors.
    pub fn actor_footwork(&self, provider_id: &str) -> ambition_platformer2d_core::ActorFootwork {
        self.0.get(provider_id).map(|declared| declared.actor_footwork).unwrap_or_default()
    }

    pub fn actor_abilities(&self, provider_id: &str) -> Option<ambition_platformer2d_core::AbilitySet> {
        self.0.get(provider_id)?.actor_abilities
    }

    pub fn actors_swim(&self, provider_id: &str) -> bool {
        self.0.get(provider_id).is_some_and(|declared| declared.actors_swim)
    }

    pub fn provoked_profile(&self, provider_id: &str) -> Option<&crate::brain::BrainProfileRef> {
        self.0.get(provider_id)?.provoked_profile.as_ref()
    }
}

/// Which provider authored each globally visible character id.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct CharacterCatalogOwners(pub BTreeMap<String, String>);

impl CharacterCatalogOwners {
    pub fn provider_for(&self, character_id: &str) -> Option<&str> {
        self.0.get(character_id).map(String::as_str)
    }
}

#[derive(Clone, Debug)]
pub struct AssembledCharacterCatalog {
    pub catalog: CharacterCatalog,
    pub defaults: CharacterCatalogDefaults,
    pub declarations: ProviderDeclarations,
    pub owners: CharacterCatalogOwners,
    /// Controller policy, as its own authority. See [`BrainProfileRegistry`].
    pub brain_profiles: BrainProfileRegistry,
}

/// The reusable autonomous-controller policies a composition published,
/// keyed by canonical [`BrainProfileId`](crate::brain::BrainProfileId).
///
/// The profiles arrive in the same RON document during the migration — a provider ships one
/// catalog fragment — but sharing a file is not the same as sharing an owner. A character
/// catalog answers *who exists and what are they*; this answers *what decision policies may
/// drive a body*, and a controller policy is not a property of any character.
///
/// it is deliberately NOT a second `CharacterRosterFragment`-shaped hierarchy.
/// One flat registry, assembled where the catalog is assembled, published beside
/// it: a provider registers both, and the reader that wants a policy asks the
/// policy authority.
#[derive(bevy::prelude::Resource, Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct BrainProfileRegistry {
    profiles: BTreeMap<String, crate::brain::BrainProfile>,
}

impl BrainProfileRegistry {
    /// The policy under this canonical id, or `None` for a name nobody authored.
    ///
    /// callers hold a [`BrainProfileId`](crate::brain::BrainProfileId) by the
    /// time they get here: a provider-relative reference that skipped resolution
    /// misses silently, which is the whole reason the two are different types.
    pub fn get(&self, id: &crate::brain::BrainProfileId) -> Option<&crate::brain::BrainProfile> {
        self.profiles.get(id.as_str())
    }

    /// Every published policy, in canonical-id order — for diagnostics that have
    /// to say what WAS available when a lookup missed.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.profiles.keys().map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    /// The registry a catalog implies, for fixtures that build a catalog
    /// directly instead of going through assembly.
    ///
    /// not a production seam. Assembly publishes both from one pass; this
    /// exists so a test that hands preparation a hand-written catalog is still
    /// modelling a composition where the two agree, rather than one where the
    /// policy authority is silently absent.
    ///
    /// IT TAKES A PROVIDER BECAUSE ASSEMBLY DOES. This copied the catalog's map VERBATIM, so
    /// fixture registries were keyed by BARE name and production ones by `provider::name` — and a
    /// lookup that works on one shape silently misses on the other. A fixture that cannot reproduce
    /// the production key is not a fixture.
    pub fn from_catalog_for_test(provider_id: &str, catalog: &CharacterCatalog) -> Self {
        Self {
            profiles: catalog
                .data()
                .autonomous_profiles
                .iter()
                // a fixture that already authored a QUALIFIED name means it,
                // the same rule `BrainProfileRef::resolve_in` follows — some
                // fixtures hand over catalog data that assembly already keyed.
                .map(|(name, profile)| {
                    let key = if name.contains("::") {
                        name.clone()
                    } else {
                        namespaced(provider_id, name)
                    };
                    (key, *profile)
                })
                .collect(),
        }
    }

    /// The registry a catalog implies, keyed under each of `providers`.
    ///
    /// For a fixture that hands preparation a whole cast: its characters can
    /// name different providers, and each resolves a relative name under its own.
    pub fn from_catalog_under_for_test<'a>(
        providers: impl IntoIterator<Item = &'a str>,
        catalog: &CharacterCatalog,
    ) -> Self {
        Self {
            profiles: providers
                .into_iter()
                .flat_map(|provider| Self::from_catalog_for_test(provider, catalog).profiles)
                .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CharacterCatalogAssemblyError {
    EmptyProviderId,
    DuplicateProvider {
        provider_id: String,
    },
    MalformedFragment {
        provider_id: String,
        source: Option<String>,
        message: String,
    },
    InvalidFragment {
        provider_id: String,
        source: Option<String>,
        errors: Vec<String>,
    },
    MissingDefaultCharacter {
        provider_id: String,
        source: Option<String>,
        character_id: String,
    },
    DuplicateCharacter {
        character_id: String,
        first_provider: String,
        second_provider: String,
    },
    InvalidAssembly(Vec<String>),
}

/// `" (assets/data/x.ron)"`, or nothing when the fragment was built from a
/// literal and there is no file to name. Never invents a location.
fn named(source: &Option<String>) -> String {
    source
        .as_deref()
        .map(|source| format!(" ({source})"))
        .unwrap_or_default()
}

impl fmt::Display for CharacterCatalogAssemblyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProviderId => write!(f, "character catalog provider id must not be empty"),
            Self::DuplicateProvider { provider_id } => {
                write!(f, "character catalog provider '{provider_id}' registered twice")
            }
            Self::MalformedFragment {
                provider_id,
                source,
                message,
            } => write!(
                f,
                "character catalog fragment '{provider_id}'{} is malformed RON: {message}",
                named(source)
            ),
            Self::InvalidFragment {
                provider_id,
                source,
                errors,
            } => write!(
                f,
                "character catalog fragment '{provider_id}'{} is invalid:\n  - {}",
                named(source),
                errors.join("\n  - ")
            ),
            Self::MissingDefaultCharacter {
                provider_id,
                source,
                character_id,
            } => write!(
                f,
                "character catalog fragment '{provider_id}'{} names missing default character '{character_id}'",
                named(source)
            ),
            Self::DuplicateCharacter {
                character_id,
                first_provider,
                second_provider,
            } => write!(
                f,
                "character id '{character_id}' is authored by both '{first_provider}' and '{second_provider}'"
            ),
            Self::InvalidAssembly(errors) => write!(
                f,
                "assembled character catalog is invalid:\n  - {}",
                errors.join("\n  - ")
            ),
        }
    }
}

impl std::error::Error for CharacterCatalogAssemblyError {}


#[cfg(test)]
mod tests {
    use super::*;
    use super::super::test_fragments::{fragment, A, B};




    #[test]
    fn malformed_ron_is_a_structured_error() {
        let error = CharacterCatalogFragment::from_ron("broken", None::<String>, "not ron")
            .expect_err("malformed provider data must not panic");
        assert!(matches!(
            error,
            CharacterCatalogAssemblyError::MalformedFragment { provider_id, .. }
                if provider_id == "broken"
        ));
    }

    #[test]
    fn provider_order_does_not_change_the_assembly() {
        let mut first = CharacterCatalogRegistry::default();
        first.register(fragment("a", "alpha", A)).unwrap();
        first.register(fragment("b", "beta", B)).unwrap();
        let first = first.assemble().unwrap();

        let mut second = CharacterCatalogRegistry::default();
        second.register(fragment("b", "beta", B)).unwrap();
        second.register(fragment("a", "alpha", A)).unwrap();
        let second = second.assemble().unwrap();

        assert_eq!(first.catalog, second.catalog);
        assert_eq!(first.defaults, second.defaults);
        assert_eq!(first.owners, second.owners);
        assert!(first.catalog.data().brain_presets.contains_key("a::idle"));
        assert!(first.catalog.data().brain_presets.contains_key("b::idle"));
    }

    #[test]
    fn duplicate_character_ids_fail_with_stable_provider_names() {
        let mut registry = CharacterCatalogRegistry::default();
        registry.register(fragment("a", "alpha", A)).unwrap();
        registry.register(fragment("b", "alpha", A)).unwrap();
        assert_eq!(
            registry.assemble().unwrap_err(),
            CharacterCatalogAssemblyError::DuplicateCharacter {
                character_id: "alpha".to_string(),
                first_provider: "a".to_string(),
                second_provider: "b".to_string(),
            }
        );
    }



}
