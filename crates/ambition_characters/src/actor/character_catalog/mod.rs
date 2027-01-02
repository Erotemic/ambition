//! Character catalog declarations, validation, and App-local assembly.
//!
//! Experience providers own immutable RON fragments. A host composes those
//! fragments through [`crate::prepared::CharacterCatalogAppExt`], which transactionally rebuilds
//! one deterministic [`CharacterCatalog`] resource for that Bevy `App`. Runtime
//! systems consume the resource or an explicit shared reference; provider-local
//! preset names are namespaced during assembly, while character IDs remain the
//! cross-provider identity.
//!
//! Architectural posture: Rust = behavior, RON = content, LDtk = space.
//! Brain and action variants remain typed in Rust for exhaustive behavior, while
//! provider-authored configurations and character definitions live in RON.

use bevy::prelude::*;

pub mod declarations;
#[cfg(feature = "content_pack")]
pub mod content_schema;
pub mod entry;
pub mod loader;
pub mod registry;
pub mod validator;

pub use declarations::{
    qualify_in_provider, qualify_preset_like, BossAutonomyId,
    BrainPresetId, BrainPresetRef,
};
#[allow(
    unused_imports,
    reason = "public surface; downstream phases consume these as they land"
)]
#[cfg(feature = "content_pack")]
pub use content_schema::{
    character_catalog_schema, lowered_catalog, ActionSetPresetRef, BrainPresetRefFacet, Character,
    ACTION_SET_PRESET_SCHEMA, AXIS_TUNING_PRESET_SCHEMA, BRAIN_PRESET_SCHEMA, CHARACTERS_CAPABILITY,
    CHARACTER_CATALOG_SCHEMA, CHARACTER_CATALOG_VERSION, CHARACTER_SCHEMA, LOCOMOTION_PRESET_SCHEMA,
};
mod motion;
pub use motion::{AuthoredMotion, MotionDeclarations};
pub use ambition_platformer2d_core::color_shift::{ColorShiftSpec, ColorSwapSpec, HexColor, MAX_COLOR_SWAPS};
pub use entry::{picture_path,
    InTalk, InWater,
    ActionSetPreset, AxisTuningSpec, BarkSituation, BodyInsets, PetAffectionEffect, PettingSpec, BrainPreset, CharacterBarks, CharacterCues, CharacterBodyKind,
    CastImportance, CharacterCast, CharacterCatalogData, CharacterCatalogEntry, CharacterPortraitRef,
    CharacterTier, CompositionLayer, MeleePreset, MomentumParamsSpec, PosedBodyScale,
    RangedPreset, SpriteTuningSpec,
};
#[allow(
    unused_imports,
    reason = "CHARACTER_CATALOG_ASSET used by tooling that loads off disk"
)]
pub use loader::{parse_catalog, try_parse_catalog};
#[cfg(any(test, feature = "test-support"))]
pub use loader::shipped_catalog_for_test;
pub use registry::{
    AssembledCharacterCatalog, BrainProfileRegistry,
    CharacterCatalogAssemblyError, CharacterCatalogDefaults, CharacterCatalogFragment,
    ProviderDeclaration, ProviderDeclarations,
    CharacterCatalogOwners, CharacterCatalogRegistry,
};

/// Bevy resource holding the assembled catalog: every registered fragment,
/// published by [`CharacterCatalogRegistry`] assembly.
#[derive(Resource, Clone, Debug, PartialEq, serde::Serialize)]
#[serde(transparent)]
pub struct CharacterCatalog(
    #[serde(serialize_with = "serialize_catalog_data")]
    ambition_platformer2d_core::snapshot::canonical::PreparedValue<CharacterCatalogData>,
    #[serde(skip)]
    std::sync::Arc<std::collections::BTreeMap<String, ambition_platformer2d_core::MotionModelSpec>>,
);

fn serialize_catalog_data<S: serde::Serializer>(
    data: &ambition_platformer2d_core::snapshot::canonical::PreparedValue<CharacterCatalogData>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&**data, serializer)
}

#[allow(
    dead_code,
    reason = "Public catalog API for future spawn-site consumers (EnemySpawn / BossSpawn migrations, custom spawn paths). Tested but not yet wired into a runtime call site."
)]
impl CharacterCatalog {
    /// Construct an assembled or fixture catalog from validated data. Provider
    /// registration should normally use [`CharacterCatalogFragment`]; this
    /// constructor exists for focused tests and tools that already own the data.
    pub fn from_data(data: CharacterCatalogData) -> Self {
        Self(data.into(), Default::default())
    }

    /// Read-only access to the complete catalog data. The field is private so
    /// callers cannot invalidate an assembled App resource after registration.
    pub fn data(&self) -> &CharacterCatalogData {
        &self.0
    }

    /// Identity of this immutable catalog, computed once and shared by its copies.
    pub fn mechanics_digest(&self) -> Result<u64, ambition_platformer2d_core::snapshot::canonical::Error> {
        self.0.digest()
    }

    /// An empty catalog (no characters/presets) for explicitly content-free
    /// fixtures. Production systems that consume authored characters should
    /// require the App-local resource instead of silently substituting this.
    /// Every lookup returns `None`.
    pub fn empty() -> Self {
        Self::from_data(CharacterCatalogData {
            autonomous_profiles: Default::default(),
            world_units_per_metre: None,
            axis_tuning_presets: Default::default(),
            locomotion_presets: Default::default(),
            brain_presets: Default::default(),
            action_set_presets: Default::default(),
            hit_tags: Default::default(),
            mortality_fragments: Default::default(),
            death_fragments: Default::default(),
            characters: Default::default(),
        })
    }

    /// Look up a character by id. Returns `None` if the id is not
    /// in the catalog — callers fall back to a placeholder spawn.
    pub fn get(&self, id: &str) -> Option<&CharacterCatalogEntry> {
        self.0.characters.get(id)
    }

    /// Resolve the independently published portrait product for a stable
    /// character id. Explicit catalog metadata may override the conventional
    /// sibling paths, but ordinary characters derive them from
    /// `<stem>_spritesheet.ron` without a second hand-maintained registry.
    pub fn portrait_ref(&self, id: &str) -> Option<CharacterPortraitRef> {
        let entry = self.get(id)?;
        if let Some(portrait) = &entry.portrait {
            return Some(portrait.clone());
        }
        let stem = entry.manifest.strip_suffix("_spritesheet.ron")?;
        Some(CharacterPortraitRef {
            image: format!("{stem}_portraits.png"),
            manifest: format!("{stem}_portraits.ron"),
            default_clip: "default".to_string(),
            still_clip: String::new(),
        })
    }

    /// Iterate every (id, entry) pair. Stable order — `BTreeMap`.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &CharacterCatalogEntry)> {
        self.0.characters.iter()
    }

    /// Count of registered characters.
    pub fn len(&self) -> usize {
        self.0.characters.len()
    }

    /// True iff the catalog has no characters. Pretty much never
    /// the case in a real build; included so `clippy::len_without_is_empty`
    /// stays quiet without `allow(missing_is_empty)`.
    pub fn is_empty(&self) -> bool {
        self.0.characters.is_empty()
    }

    /// Whether a named (already-qualified) brain preset exists in this catalog.
    pub fn has_brain_preset(&self, preset_name: &str) -> bool {
        self.0.brain_presets.contains_key(preset_name)
    }

    pub fn display_name(&self, character_id: &str) -> Option<&str> {
        self.get(character_id)
            .map(|entry| entry.display_name.as_str())
    }

    /// Behind-the-scenes design context for authoring tools. Legacy rows with
    /// an empty description return `None` rather than an unhelpful empty string.
    pub fn authoring_description(&self, character_id: &str) -> Option<&str> {
        let description = self.get(character_id)?.authoring_description.as_str();
        (!description.is_empty()).then_some(description)
    }

    /// Suggested gameplay identity for authoring tools. This is guidance, not
    /// a replacement for the live action-set and brain authorities.
    pub fn gameplay_description(&self, character_id: &str) -> Option<&str> {
        let description = self.get(character_id)?.gameplay_description.as_str();
        (!description.is_empty()).then_some(description)
    }

    /// Generic conversation lines available when no bespoke scene dialogue is
    /// authored. The returned slice may be empty for legacy characters.
    ///
    /// Unlike the two description accessors, an unwritten pool stays `Some(&[])`
    /// rather than collapsing to `None`: an authoring tool asking "does this
    /// character exist, and has anyone given it lines yet" needs those two
    /// answers apart. To simply GET a line, call [`Self::bark_line`] — it
    /// already consults this pool.
    pub fn fallback_dialogue(&self, character_id: &str) -> Option<&[String]> {
        Some(self.get(character_id)?.fallback_dialogue.as_slice())
    }

    /// THE bark authority: what this character says in `situation`. Resolves
    /// through [`CharacterCatalogEntry::bark`], so a character with no pool for
    /// this situation still speaks its own `fallback_dialogue` rather than the
    /// engine-generic line. Every bark consumer goes through here.
    pub fn bark_line(
        &self,
        character_id: &str,
        situation: BarkSituation,
        rotation: u32,
    ) -> Option<&str> {
        self.voices(character_id).find_map(|row| row.bark(situation, rotation))
    }

    /// What this character says on an occasion a game names
    /// ([`CharacterBarks::occasions`]), from its own row or the rows it speaks
    /// with. `None` when none of them has lines for it.
    pub fn occasion_line(&self, character_id: &str, occasion: &str, rotation: u32) -> Option<&str> {
        self.voices(character_id).find_map(|row| row.barks.occasion(occasion, rotation))
    }

    /// The rows whose lines this character speaks, in the order they answer:
    /// its own, then the character it is a generation of, then the one it is
    /// a form of. A generation is an earlier look of its lineage's character
    /// and may set only presentation fields, so it speaks with that
    /// character's voice; so does a form (`form_of`), another look of one
    /// character.
    fn voices(&self, character_id: &str) -> impl Iterator<Item = &CharacterCatalogEntry> {
        let entry = self.get(character_id);
        let other = |other: Option<&str>| other.filter(|other| *other != character_id).and_then(|other| self.get(other));
        let lineage = entry.and_then(|entry| other(entry.generation.as_ref().map(|generation| generation.lineage.as_str())));
        let form = entry.and_then(|entry| other(entry.form_of.as_deref()));
        [entry, lineage, form].into_iter().flatten()
    }

    /// What this character says, as a value a prepared cast keeps: the same
    /// lines [`Self::bark_line`] answers, with no catalog needed to read them.
    pub fn voice(&self, character_id: &str) -> CharacterVoice {
        CharacterVoice(
            self.voices(character_id)
                .map(|row| (row.barks.clone(), row.fallback_dialogue.clone()))
                .collect(),
        )
    }

    /// The sheet this character's melee draws from: its own, or the one of the
    /// kit it fights with.
    ///
    /// `None` covers both "no such character" and "authored no attack VFX", and
    /// the caller treats them the same: draw the hit volume rather than
    /// borrowing somebody else's blade.
    pub fn attack_vfx(&self, character_id: &str) -> Option<&str> {
        let entry = self.get(character_id)?;
        entry.attack_vfx.as_deref().or_else(|| {
            self.data()
                .action_set_presets
                .get(&entry.default_action_set)?
                .attack_vfx
                .as_deref()
        })
    }

    /// Does this catalog know `character_id`?
    pub fn knows(&self, character_id: &str) -> bool {
        self.get(character_id).is_some()
    }

    pub fn momentum_params(
        &self,
        character_id: &str,
    ) -> Option<ambition_platformer2d_core::MomentumParams> {
        self.get(character_id)?
            .momentum
            .as_ref()
            .map(|spec| spec.to_kernel())
    }

    /// The authored axis-swept movement tuning for `character_id`'s playable
    /// body. `Some` means the row authors its own feel (its live axis parameters
    /// come from here, not the global F3 dev tuning); `None` keeps the body on
    /// the shared editable tuning. The axis analogue of [`momentum_params`].
    ///
    /// [`momentum_params`]: Self::momentum_params
    /// A named autonomous profile, or `None` for a key nobody authored.
    ///
    /// The reusable-policy half of the three authorities: several characters
    /// name one profile, and the profile says nothing about what any of their
    /// bodies can do. See [`CharacterCatalogData::autonomous_profiles`].
    pub fn autonomous_profile(&self, key: &str) -> Option<&crate::brain::BrainProfile> {
        self.data().autonomous_profiles.get(key)
    }

    /// How `character_id`'s body moves, as its row states it: its own
    /// `locomotion`, else the `locomotion_presets` entry it names.
    pub fn locomotion(&self, character_id: &str) -> Option<crate::actor::CharacterLocomotion> {
        let entry = self.get(character_id)?;
        match &entry.locomotion_preset {
            Some(name) => self.0.locomotion_presets.get(name).copied(),
            None => entry.locomotion,
        }
    }

    pub fn axis_tuning(
        &self,
        character_id: &str,
    ) -> Option<ambition_platformer2d_core::MovementTuning> {
        let entry = self.get(character_id)?;
        let spec = match &entry.axis_tuning_preset {
            Some(name) => self.0.axis_tuning_presets.get(name),
            None => entry.axis_tuning.as_ref(),
        };
        spec.map(|spec| spec.to_kernel())
    }

    /// The authored capability set for `character_id`'s playable body: the
    /// `union` of the grants the row lists. `None` means the row declared no
    /// grants, so "use the session's shared `EditableAbilitySet`".
    pub fn ability_set(
        &self,
        character_id: &str,
    ) -> Option<ambition_platformer2d_core::AbilitySet> {
        let grants = self.get(character_id)?.abilities.as_deref()?;
        Some(ambition_platformer2d_core::AbilitySet::compose(grants))
    }

    /// The authored health pool for `character_id`'s playable body. `None` means
    /// the row declared none, so the host's standard pool stands.
    pub fn max_health(&self, character_id: &str) -> Option<i32> {
        self.get(character_id)?.max_health
    }

    pub(crate) fn custom_motion(&self, id: &str) -> Option<ambition_platformer2d_core::MotionModelSpec> {
        self.1.get(id).copied()
    }

    /// Choose the authored controller, momentum, or the axis walker in this order.
    pub fn motion_model_spec(
        &self,
        character_id: &str,
    ) -> ambition_platformer2d_core::MotionModelSpec {
        if let Some(spec) = self.custom_motion(character_id) { return spec; }
        match self.momentum_params(character_id) {
            Some(params) => ambition_platformer2d_core::MotionModelSpec::SurfaceMomentum(params),
            None => ambition_platformer2d_core::MotionModelSpec::AxisSwept(
                self.axis_tuning(character_id)
                    .map(|tuning| tuning.axis_swept_params())
                    .unwrap_or_default(),
            ),
        }
    }

    pub fn body_kind(&self, character_id: &str) -> Option<CharacterBodyKind> {
        self.get(character_id).map(|entry| entry.body_kind)
    }

    pub fn hall_dialogue_id(&self, character_id: &str) -> Option<&str> {
        self.get(character_id)?.hall_dialogue_id.as_deref()
    }

    /// The character `character_id` is a look of, when its row is a
    /// transform state (`form_of`).
    pub fn form_of(&self, character_id: &str) -> Option<&str> {
        self.get(character_id)?.form_of.as_deref()
    }

    /// The row of its sheet a body of `character_id` draws at rest in place
    /// of its idle row (`rest_row`), when the row states one.
    pub fn rest_row(&self, character_id: &str) -> Option<&str> {
        self.get(character_id)?.rest_row.as_deref()
    }

    /// The looks of `character_id`: each row that names it in `form_of`, in
    /// id order.
    pub fn forms_of<'a>(&'a self, character_id: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.0
            .characters
            .iter()
            .filter(move |(_, entry)| entry.form_of.as_deref() == Some(character_id))
            .map(|(id, _)| id.as_str())
    }
}

// The roster-data tests (catalog parses, validator passes over the real
// roster, every entry's presets resolve, renderer coverage, display
// names, plugin install) live in `ambition_platformer2d_actor::character_roster` —
// they pin the GAME's data, which lives there. This crate keeps only
// the synthetic resolver-math tests below.
#[cfg(test)]
mod tests {
    use super::*;

    fn portrait_catalog_fixture(portrait: &str) -> CharacterCatalog {
        let data = parse_catalog(&format!(
            r#"(
                brain_presets: {{ "idle": StandStill }},
                action_set_presets: {{ "peaceful": (move_style: Walk) }},
                characters: {{
                    "npc_sample": (
                        display_name: "Sample",
                        manifest: "sprites/full/sample_spritesheet.ron",
                        portrait: {portrait},
                        tier: MainHall,
                        body_kind: Standard,
                        composition: None,
                        default_brain: "idle",
                        default_action_set: "peaceful",
                        tags: [],
                    ),
                }},
            )"#
        ));
        CharacterCatalog::from_data(data)
    }

    /// Two providers may each name a feel "classic", and each row reads the
    /// feel its own provider stated. The feel is also refused when a row names
    /// one nobody stated or states a feel twice.
    #[test]
    fn a_shared_feel_is_the_providers_own_and_is_stated_once() {
        let catalog = |jump: f32, rows: &str| {
            format!(
                r#"(
                    axis_tuning_presets: {{ "classic": (jump_speed: {jump:?}) }},
                    brain_presets: {{ "idle": StandStill }},
                    action_set_presets: {{ "peaceful": (move_style: Walk) }},
                    characters: {{ {rows} }},
                )"#
            )
        };
        let row = |id: &str, feel: &str| {
            format!(
                r#""{id}": (
                    display_name: "{id}", manifest: "{id}.ron",
                    tier: MainHall, body_kind: Standard, composition: None,
                    default_brain: "idle", default_action_set: "peaceful", tags: [],
                    {feel}
                ),"#
            )
        };
        let preset = r#"axis_tuning_preset: Some("classic"),"#;
        let fragment = |provider: &str, default_id: &str, ron: &str| {
            registry::CharacterCatalogFragment::from_ron(provider, Some(default_id), ron).unwrap()
        };
        let mut registry = registry::CharacterCatalogRegistry::default();
        registry
            .register(fragment("a", "alpha", &catalog(400.0, &row("alpha", preset))))
            .unwrap();
        registry
            .register(fragment("b", "beta", &catalog(700.0, &row("beta", preset))))
            .unwrap();
        let assembled = registry.assemble().unwrap();
        let jump = |id: &str| {
            assembled
                .catalog
                .axis_tuning(id)
                .expect("the row names a feel")
                .jump_speed
        };
        assert_eq!(jump("alpha"), 400.0);
        assert_eq!(jump("beta"), 700.0);

        let unknown = r#"axis_tuning_preset: Some("modern"),"#;
        let error = registry::CharacterCatalogFragment::from_ron(
            "a",
            Some("alpha"),
            &catalog(400.0, &row("alpha", unknown)),
        )
        .expect_err("a feel nobody stated is refused");
        assert!(format!("{error:?}").contains("'modern' not found"), "{error:?}");

        let both = format!("{preset} axis_tuning: Some(()),");
        let error = registry::CharacterCatalogFragment::from_ron(
            "a",
            Some("alpha"),
            &catalog(400.0, &row("alpha", &both)),
        )
        .expect_err("a row that states two feels is refused");
        assert!(format!("{error:?}").contains("state one feel"), "{error:?}");
    }

    /// A row names a shared gait or states its own, never both, and a gait
    /// nobody stated is refused.
    #[test]
    fn a_shared_gait_is_refused_when_unknown_or_stated_twice() {
        let catalog = |gait: &str| {
            format!(
                r#"(
                    locomotion_presets: {{ "hall_walk": (run_speed: 210.0, move_style: Walk) }},
                    brain_presets: {{ "idle": StandStill }},
                    action_set_presets: {{ "peaceful": (move_style: Walk) }},
                    characters: {{
                        "alpha": (
                            display_name: "Alpha", manifest: "a.ron",
                            tier: MainHall, body_kind: Standard, composition: None,
                            default_brain: "idle", default_action_set: "peaceful", tags: [],
                            {gait}
                        ),
                    }},
                )"#
            )
        };
        let fragment = |gait: &str| {
            registry::CharacterCatalogFragment::from_ron("a", Some("alpha"), &catalog(gait))
        };
        let named = fragment(r#"locomotion_preset: Some("hall_walk"),"#).expect("a known gait");
        assert_eq!(
            CharacterCatalog::from_data(named.catalog().clone())
                .locomotion("alpha")
                .map(|walk| walk.run_speed),
            Some(210.0)
        );
        let error = fragment(r#"locomotion_preset: Some("run"),"#).expect_err("unknown");
        assert!(format!("{error:?}").contains("'run' not found"), "{error:?}");
        let error = fragment(
            r#"locomotion_preset: Some("hall_walk"), locomotion: Some((run_speed: 1.0, move_style: Walk)),"#,
        )
        .expect_err("two gaits");
        assert!(format!("{error:?}").contains("state one gait"), "{error:?}");
    }

    /// A row that names a shared policy must name one the catalog states, and
    /// states either the name or its own profile.
    #[test]
    fn a_named_policy_is_refused_when_unknown_or_stated_beside_its_own() {
        let catalog = |policy: &str| {
            format!(
                r#"(
                    autonomous_profiles: {{ "striker": (template: Smash) }},
                    brain_presets: {{ "idle": StandStill }},
                    action_set_presets: {{ "peaceful": (move_style: Walk) }},
                    characters: {{
                        "alpha": (
                            display_name: "Alpha", manifest: "a.ron",
                            tier: MainHall, body_kind: Standard, composition: None,
                            default_brain: "", default_action_set: "peaceful", tags: [],
                            {policy}
                        ),
                    }},
                )"#
            )
        };
        let fragment = |policy: &str| {
            registry::CharacterCatalogFragment::from_ron("a", Some("alpha"), &catalog(policy))
        };
        fragment(r#"named_autonomous_profile: Some("striker"),"#).expect("a known policy");
        let error = fragment(r#"named_autonomous_profile: Some("brute"),"#).expect_err("unknown");
        assert!(format!("{error:?}").contains("'brute' not found"), "{error:?}");
        let error = fragment(
            r#"named_autonomous_profile: Some("striker"), autonomous_profile: Some((template: Smash)),"#,
        )
        .expect_err("two policies");
        assert!(format!("{error:?}").contains("state one policy"), "{error:?}");
    }

    /// A row's provoked policy is a name the catalog states, and it is
    /// namespaced by its provider like every other shared name.
    #[test]
    fn a_provoked_policy_is_refused_when_unknown_and_namespaced_when_known() {
        let catalog = |policy: &str| {
            format!(
                r#"(
                    autonomous_profiles: {{ "boarder": (template: Smash) }},
                    brain_presets: {{ "idle": StandStill }},
                    action_set_presets: {{ "peaceful": (move_style: Walk) }},
                    characters: {{
                        "alpha": (
                            display_name: "Alpha", manifest: "a.ron",
                            tier: MainHall, body_kind: Standard, composition: None,
                            default_brain: "idle", default_action_set: "peaceful", tags: [],
                            provoked_profile: Some("{policy}"),
                        ),
                    }},
                )"#
            )
        };
        let fragment =
            |policy: &str| registry::CharacterCatalogFragment::from_ron("a", Some("alpha"), &catalog(policy));
        let error = fragment("brute").expect_err("unknown");
        assert!(format!("{error:?}").contains("provoked_profile 'brute' not found"), "{error:?}");
        let mut registry = registry::CharacterCatalogRegistry::default();
        registry
            .register(fragment("boarder").expect("a known policy"))
            .expect("one fragment registers");
        let assembled = registry.assemble().expect("one fragment assembles");
        assert_eq!(
            assembled.catalog.get("alpha").and_then(|row| row.provoked_profile.as_deref()),
            Some("a::boarder"),
            "the name is the provider's, as a named autonomous profile is"
        );
    }

    #[test]
    fn portrait_paths_derive_from_the_gameplay_sheet() {
        let catalog = portrait_catalog_fixture("None");
        assert_eq!(
            catalog.portrait_ref("npc_sample"),
            Some(CharacterPortraitRef {
                image: "sprites/full/sample_portraits.png".to_string(),
                manifest: "sprites/full/sample_portraits.ron".to_string(),
                default_clip: "default".to_string(),
                still_clip: String::new(),
            })
        );
    }

    #[test]
    fn explicit_portrait_metadata_overrides_the_convention() {
        let catalog = portrait_catalog_fixture(
            r#"Some((
                image: "sprites/full/custom.png",
                manifest: "sprites/full/custom.ron",
                default_clip: "calm",
                still_clip: "portrait",
            ))"#,
        );
        assert_eq!(
            catalog.portrait_ref("npc_sample"),
            Some(CharacterPortraitRef {
                image: "sprites/full/custom.png".to_string(),
                manifest: "sprites/full/custom.ron".to_string(),
                default_clip: "calm".to_string(),
                still_clip: "portrait".to_string(),
            })
        );
    }

    #[test]
    fn character_barks_pick_rotates_and_empty_is_none() {
        let barks = CharacterBarks {
            on_hit: vec!["a".into(), "b".into()],
            ..Default::default()
        };
        // Rotation cycles the pool.
        assert_eq!(barks.pick(BarkSituation::OnHit, 0), Some("a"));
        assert_eq!(barks.pick(BarkSituation::OnHit, 1), Some("b"));
        assert_eq!(barks.pick(BarkSituation::OnHit, 2), Some("a"));
        // An empty pool yields no line (caller falls back).
        assert_eq!(barks.pick(BarkSituation::Hall, 0), None);
        assert_eq!(barks.pick(BarkSituation::Idle, 7), None);
        // A named occasion rotates its own pool and is silent without one.
        let barks = CharacterBarks {
            occasions: [("cards.won".to_owned(), vec!["x".into(), "y".into()])].into(),
            ..Default::default()
        };
        assert_eq!(barks.occasion("cards.won", 3), Some("y"));
        assert_eq!(barks.occasion("cards.lost", 0), None);
    }

    #[test]
    fn character_authoring_guidance_defaults_and_round_trips() {
        let legacy = portrait_catalog_fixture("None");
        assert_eq!(legacy.authoring_description("npc_sample"), None);
        assert_eq!(legacy.gameplay_description("npc_sample"), None);
        assert!(legacy
            .fallback_dialogue("npc_sample")
            .expect("fixture row")
            .is_empty());

        let data = parse_catalog(
            r#"(
                brain_presets: { "idle": StandStill },
                action_set_presets: { "peaceful": (move_style: Walk) },
                characters: {
                    "npc_authored": (
                        display_name: "Authored",
                        manifest: "sprites/full/authored_spritesheet.ron",
                        tier: MainHall,
                        body_kind: Standard,
                        composition: None,
                        default_brain: "idle",
                        default_action_set: "peaceful",
                        tags: [],
                        authoring_description: "Behind the scenes.",
                        gameplay_description: "Precision fighter.",
                        fallback_dialogue: ["A reusable line."],
                    ),
                },
            )"#,
        );
        let catalog = CharacterCatalog::from_data(data);
        assert_eq!(
            catalog.authoring_description("npc_authored"),
            Some("Behind the scenes.")
        );
        assert_eq!(
            catalog.gameplay_description("npc_authored"),
            Some("Precision fighter.")
        );
        let fallback = catalog
            .fallback_dialogue("npc_authored")
            .expect("authored row");
        assert_eq!(fallback.len(), 1);
        assert_eq!(fallback[0], "A reusable line.");
    }

    #[test]
    fn cast_metadata_accepts_custom_roles_and_defaults_to_unclassified() {
        let legacy = portrait_catalog_fixture("None");
        assert_eq!(
            legacy.get("npc_sample").unwrap().cast,
            CharacterCast::default()
        );

        let data = parse_catalog(
            r#"(
                brain_presets: {},
                action_set_presets: { "peaceful": (move_style: Walk) },
                characters: {
                    "npc_guide": (
                        display_name: "Guide",
                        manifest: "sprites/full/guide_spritesheet.ron",
                        tier: MainHall,
                        body_kind: Standard,
                        default_action_set: "peaceful",
                        cast: (
                            importance: Secondary,
                            roles: {
                                "story": ["ally", "mentor"],
                                "settlement": ["keeper-of-the-gate"],
                            },
                        ),
                    ),
                },
            )"#,
        );
        let cast = &data.characters["npc_guide"].cast;
        assert_eq!(cast.importance, CastImportance::Secondary);
        assert_eq!(cast.roles["story"].len(), 2);
        assert!(cast.roles["settlement"].contains("keeper-of-the-gate"));
        let encoded = ron::to_string(&data).unwrap();
        assert_eq!(parse_catalog(&encoded).characters["npc_guide"].cast, *cast);
    }

    /// The point of shipping suggested lines with the art: a character authored
    /// with `fallback_dialogue` and no situation pools still speaks in its own
    /// voice everywhere, and an authored pool takes that situation back.
    #[test]
    fn fallback_dialogue_answers_every_situation_a_pool_does_not() {
        let data = parse_catalog(
            r#"(
                brain_presets: { "idle": StandStill },
                action_set_presets: { "peaceful": (move_style: Walk) },
                characters: {
                    "npc_only_fallback": (
                        display_name: "Only Fallback",
                        manifest: "sprites/full/of_spritesheet.ron",
                        tier: MainHall, body_kind: Standard, composition: None,
                        default_brain: "idle", default_action_set: "peaceful", tags: [],
                        fallback_dialogue: ["Measured.", "Reactive."],
                        barks: (),
                    ),
                    "npc_pool_wins": (
                        display_name: "Pool Wins",
                        manifest: "sprites/full/pw_spritesheet.ron",
                        tier: MainHall, body_kind: Standard, composition: None,
                        default_brain: "idle", default_action_set: "peaceful", tags: [],
                        fallback_dialogue: ["Generic."],
                        barks: ( on_hit: ["Ow, specifically."] ),
                    ),
                    "npc_mute": (
                        display_name: "Mute",
                        manifest: "sprites/full/m_spritesheet.ron",
                        tier: MainHall, body_kind: Standard, composition: None,
                        default_brain: "idle", default_action_set: "peaceful", tags: [],
                        barks: (),
                    ),
                },
            )"#,
        );
        let catalog = CharacterCatalog::from_data(data);

        for situation in [
            BarkSituation::OnHit,
            BarkSituation::Provoked,
            BarkSituation::Idle,
            BarkSituation::Hall,
        ] {
            assert_eq!(
                catalog.bark_line("npc_only_fallback", situation, 0),
                Some("Measured."),
                "{situation:?} should reach the fallback pool"
            );
        }
        // Rotation cycles the fallback pool the same way a situation pool cycles.
        assert_eq!(
            catalog.bark_line("npc_only_fallback", BarkSituation::Idle, 1),
            Some("Reactive.")
        );
        // An authored pool takes back its own situation, and only its own.
        assert_eq!(
            catalog.bark_line("npc_pool_wins", BarkSituation::OnHit, 0),
            Some("Ow, specifically.")
        );
        assert_eq!(
            catalog.bark_line("npc_pool_wins", BarkSituation::Hall, 0),
            Some("Generic.")
        );
        // Nothing authored at all stays `None`, so callers keep their generic.
        assert_eq!(catalog.bark_line("npc_mute", BarkSituation::Idle, 0), None);
        // Fallback dialogue must not make a body an interaction target.
        assert_eq!(catalog.bark_line("npc_only_fallback", BarkSituation::OnInteract, 0), None);
        assert_eq!(catalog.voice("npc_only_fallback").line(BarkSituation::OnInteract, 0), None);
        assert_eq!(catalog.voice("npc_only_fallback").authored_line(BarkSituation::OnHit, 0), None);
        assert_eq!(catalog.voice("npc_pool_wins").authored_line(BarkSituation::OnHit, 0), Some("Ow, specifically."));
    }

}

#[cfg(test)]
pub(crate) mod test_fragments;

/// A character's lines with the voices it falls back to
/// ([`CharacterCatalog::voice`]): each voice's pools and its
/// `fallback_dialogue`, in the order they answer.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct CharacterVoice(Vec<(CharacterBarks, Vec<String>)>);

impl CharacterVoice {
    /// Read an occasion from the worn form or an inherited voice.
    pub fn occasion_line(&self, occasion: &str, rotation: u32) -> Option<&str> {
        self.0.iter().find_map(|(barks, _)| barks.occasion(occasion, rotation))
    }

    /// What this character says in `situation`, as
    /// [`CharacterCatalog::bark_line`] answers it.
    pub fn line(&self, situation: BarkSituation, rotation: u32) -> Option<&str> {
        self.0.iter().find_map(|(barks, fallback)| entry::pick_line(barks, fallback, situation, rotation))
    }

    /// A line from a situation-specific pool, with no generic fallback.
    /// A response can require explicit authoring, even when the character
    /// has other dialogue. Inheritance follows the same voice order.
    pub fn authored_line(&self, situation: BarkSituation, rotation: u32) -> Option<&str> {
        self.0.iter().find_map(|(barks, _)| barks.pick(situation, rotation))
    }
}
