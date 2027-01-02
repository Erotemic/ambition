//! Public facade for Ambition-derived platformer games.
//!
//! This crate is the E9 umbrella surface: a downstream game should depend on
//! `ambition_platformer2d` plus its own content crate instead of copying the app shell's wall
//! of lower `ambition_*` dependencies. The supported API is organized by game
//! concepts (`actor`, `character`, `participant`, `session`, `sim`, `world`,
//! `view`) rather than by the crates that currently implement them. Temporary
//! crate mirrors remain for first-party migration, but they are not the SDK
//! boundary and are removed as real consumers stop naming them.

pub mod app;
mod engine_preset;
#[cfg(feature = "ambition_breakables")]
mod breakable_creation;
#[cfg(feature = "ambition_breakables")]
mod object_creation;
#[cfg(all(feature = "ambition_breakables", feature = "ldtk"))]
mod object_template_creation;
pub mod autopilot;
pub mod demo_shell;
pub mod game;
/// Asset install for a game that DRAWS, and the sheet rows a content reload
/// restates. The install rides the `ambition_render` capability edge, because
/// its Startup ordering anchor is `ambition_render`'s; the sheet restaters do
/// not draw, and a provider's reload names them in every selection.
pub mod game_assets;
mod doors_in_reach;
#[cfg(feature = "ambition_render")]
pub mod world_flow;
pub mod prelude;
pub mod scripted_input;
pub mod session;

/// Sound and visual cues that a game sends from a body or a room.
pub mod effects {
    pub use ambition_sfx::{AudioContextOwner, PresentationSourceId, SfxEmissionContext};
    pub use ambition_audio::spec::{SfxRegistry, SfxSpec, SoundCueKey};
    #[cfg(feature = "audio")]
    pub use ambition_audio::{library::MusicPlaybackState, SfxPlaybackState, SfxSourceKind};
    pub use ambition_audio::{AudioBackendState, AudioOutputMode};
    pub use ambition_audio::{
        catalog::AudioCatalogRegistry, selection::{FrontendAudioProfile, FrontendAudioRegistry},
    };
    #[cfg(feature = "audio")]
    pub use ambition_audio::library::KiraAudioSource;
    #[cfg(feature = "content_pack")]
    pub use ambition_audio::content_schema::{lowered_music_registry, lowered_sfx_registry};
    pub use ambition_encounter::EncounterMusicRequest;
    pub use ambition_sfx::{
        BodyPresentationSource, BodySfxWriter, OwnedSfxMessage, SfxId, SfxMessage,
        ids as sound_ids,
    };
    pub use ambition_vfx::{
        CueAt, FireworksRequest, FxRequest, ParticleCue, ParticleKind, VfxInRoom, VfxMessage, VfxWriter,
    };
    pub use ambition_vfx::vfx::DebrisBurstMessage;
}
pub mod title_screen;

/// The platformer experience-provider protocol (authoring identity + the one
/// shared preparation/activation lifecycle). Lives in
/// `ambition_platformer2d_provider`; re-exported here so provider crates keep
/// the `crate::provider::…` path.
#[doc(hidden)]
pub use ambition_platformer2d_provider as provider;

/// The causal inspector — "why did this actor change on this tick".
///
/// Behind the `causal` feature, default-OFF, for the reason every instrument in
/// this engine is: a game that never opens one must not link one. Turning it on
/// gives a consumer the whole vocabulary — facts, domains, subjects, the log,
/// `explain` — plus the host plugin, WITHOUT importing an internal-shaped
/// module. That last clause is a stated goal of the program this belongs to: an
/// agent should be able to inspect why a body moved without reading engine
/// source or naming an engine-private path.
///
/// ```ignore
/// use crate::causal::{CausalRecording, RecordingPolicy, SubjectKey, domains};
///
/// app.add_plugins(crate::causal::CausalPlugin);
/// app.world_mut()
/// .resource_mut::<CausalRecording>()
/// .set_policy(RecordingPolicy::only([domains::MOVEMENT]));
/// // … drive the sim …
/// println!("{}", log.explain(tick, &SubjectKey::Seat(1)).render());
/// ```
#[cfg(feature = "causal")]
pub mod causal {
    /// The vocabulary: facts, domains, subjects, the log, `explain`.
    pub use ambition_causal::*;
    /// The host half: the plugin, the frame stamp, the publishers' ordering set.
    ///
    /// a game installs `CausalPlugin` and gets recording it can TURN ON. It
    /// never turns itself on: an instrument that is on by default is one
    /// somebody switches off, and then it is not there when it is needed.
    pub use ambition_platformer2d_runtime::causal::{
        CausalPlugin, RecordingSet, assert_no_offthread_loss, record_domains,
    };
}

/// The content compiler — author, validate, prepare, without a Rust rebuild.
///
/// Behind the `content_pack` feature, default-OFF, because a game that ships its
/// content embedded and never validates at runtime should not link a compiler.
/// Turning it on gives a consumer the whole pipeline — draft, schema registry,
/// diagnostics, prepared pack, fingerprint — plus [`engine_schemas`], WITHOUT
/// naming an engine-private path.
///
/// ```ignore
/// let mut registry = crate::content::engine_schemas();
/// registry.register(my_capability::my_schema())?;      // a capability's own
/// let pack = crate::content::compile_dir(path, &registry, &assets)?;
/// ```
pub mod libraries;

#[cfg(feature = "content_pack")]
pub mod content {
    pub use ambition_content_pack::*;

    /// The authored audio manifests a game registers its own tracks and cues in.
    pub use ambition_audio::spec::{MusicRegistry, SfxRegistry};
    /// Which sprite an authored entity draws as.
    pub use ambition_sprite_sheet::game_assets::EntitySprite;

    /// The schemas the ENGINE itself owns, ready for a consumer to add to.
    ///
    /// ⭐ THE LIST LIVES IN `ambition_engine_schemas` — one place, reachable by
    /// BOTH the facade and `ambition_content_cli`, which cannot link this crate.
    /// It used to be spelled here and again in the CLI, with a test holding the
    /// two equal; a rule about a list that should not have been two lists.
    ///
    /// this is the piece a consumer cannot assemble for itself without
    /// knowing which crates own which schemas — which is exactly the internal
    /// topology the SDK is supposed to hide. A capability's own schema is added
    /// on top; nobody has to know that the character catalog lives in
    /// `ambition_characters`.
    /// The content CLI, with a game's own schemas beside the engine's. A game
    /// whose pack names its own schemas has a check binary that calls this
    /// with `PACK.game_schemas()`. Without it, the CLI refuses the pack:
    /// no installed capability owns the game's schema.
    #[cfg(feature = "content_check")]
    pub use ambition_content_cli::main_with as check_pack_main;
    /// [`check_pack_main`] over given arguments, for a binary that carries the
    /// check as one of its commands.
    #[cfg(feature = "content_check")]
    pub use ambition_content_cli::main_with_args as check_pack_main_with_args;

    pub fn engine_schemas() -> ambition_content_pack::SchemaRegistry {
        ambition_engine_schemas::engine_schemas()
    }

    /// Publish this provider's prepared ignition looks for its rooms.
    pub fn publish_ignition_looks(
        world: &mut bevy::prelude::World,
        scope: crate::world::scoped_rules::RulesScope,
        pack: &PreparedContentPack,
    ) {
        use ambition_vfx::ignition::{IgnitionLooks, SCHEMA};
        use crate::world::scoped_rules::DeclaredRules;
        world.get_resource_or_init::<DeclaredRules<IgnitionLooks>>()
            .restate(scope, lowered_rules::<IgnitionLooks>(pack, SCHEMA).cloned());
    }

    /// Publish this provider's particle looks for its rooms. A pack that states
    /// none takes them back: the shared looks are in force.
    pub fn publish_particle_looks(
        world: &mut bevy::prelude::World,
        scope: crate::world::scoped_rules::RulesScope,
        pack: &PreparedContentPack,
    ) {
        use ambition_vfx::cue::{ParticleLooks, SCHEMA};
        use crate::world::scoped_rules::DeclaredRules;
        world.get_resource_or_init::<DeclaredRules<ParticleLooks>>()
            .restate(scope, lowered_rules::<ParticleLooks>(pack, SCHEMA).cloned());
    }

    /// A game's own pack, with its manifest and sources compiled into the
    /// binary.
    ///
    /// A game states its content as data and reads it back through this: one
    /// `static`, then `PACK.moveset(id)` where a character is registered. The
    /// compile, the cache and the refusal wording are here once, not in each
    /// game.
    ///
    /// Assets are not checked: art may be absent on a fresh clone, and the pack
    /// must still explain what it carries. The content CLI's strict mode is
    /// where art is a gate.
    ///
    /// ```ignore
    /// pub static PACK: EmbeddedPack = EmbeddedPack::new(
    ///     include_str!("../assets/pack.ron"),
    ///     &[("data/movesets/hero.ron", include_str!("../assets/data/movesets/hero.ron"))],
    /// );
    /// definition.with_moveset(PACK.moveset("hero"))
    /// ```
    pub use crate::libraries;

    pub struct EmbeddedPack {
        libraries: Option<&'static [&'static ambition_asset_manager::content_library::EmbeddedLibrary]>,
        texts: PackTexts,
        /// The schemas the game itself owns, which the pack compiles against
        /// with the engine's. See [`Self::with_schemas`].
        schemas: fn() -> Vec<SchemaRegistration>,
        /// The compiled source, compiled on the first read and shared by every
        /// App of the process. A live reload never replaces it: it selects a
        /// new generation in the App that watched the edit ([`PackSelections`]).
        current: std::sync::RwLock<Option<PackGeneration>>,
    }

    /// One compiled generation of a pack, held while it is read.
    ///
    /// A live reload publishes a new generation between two sessions; a
    /// reader that still holds the old one keeps reading it, and the old one
    /// is dropped when its last reader lets go.
    #[derive(Clone, Debug)]
    pub struct PackGeneration(std::sync::Arc<PreparedContentPack>);

    impl PackGeneration {
        fn new(pack: PreparedContentPack) -> Self {
            Self(std::sync::Arc::new(pack))
        }

        /// The row `project` reads, holding this generation while it is read.
        /// The row is found once, here.
        pub fn row<T: ?Sized + 'static>(self, project: fn(&PreparedContentPack) -> &T) -> PackRow<T> {
            let row = std::ptr::NonNull::from(project(&self.0));
            PackRow { generation: self, row }
        }

        /// A handle that does not keep the generation alive: what a test of
        /// release holds.
        pub fn downgrade(&self) -> std::sync::Weak<PreparedContentPack> {
            std::sync::Arc::downgrade(&self.0)
        }
    }

    impl std::ops::Deref for PackGeneration {
        type Target = PreparedContentPack;
        fn deref(&self) -> &PreparedContentPack {
            &self.0
        }
    }

    /// A row of a pack (`smash_rules()`), holding the generation it was read
    /// from. It reads as the row.
    pub struct PackRow<T: ?Sized + 'static> {
        generation: PackGeneration,
        /// Into `generation`'s pack. Valid while `generation` is held: the
        /// pack sits behind an `Arc` that nothing can borrow mutably
        /// (`PackGeneration` never hands out its `Arc`), and it has no
        /// interior mutability, so the row neither moves nor changes.
        row: std::ptr::NonNull<T>,
    }

    // SAFETY: a `PackRow` is a shared borrow of `T` that owns what it
    // borrows from; it is `Send`/`Sync` exactly when `&T` is.
    unsafe impl<T: ?Sized + Sync + 'static> Send for PackRow<T> {}
    unsafe impl<T: ?Sized + Sync + 'static> Sync for PackRow<T> {}

    impl<T: ?Sized + 'static> PackRow<T> {
        /// The generation this row was read from.
        pub fn generation(&self) -> &PackGeneration {
            &self.generation
        }
    }

    impl<T: ?Sized + 'static> Clone for PackRow<T> {
        fn clone(&self) -> Self {
            Self { generation: self.generation.clone(), row: self.row }
        }
    }

    impl<T: ?Sized + 'static> std::ops::Deref for PackRow<T> {
        type Target = T;
        fn deref(&self) -> &T {
            // SAFETY: see `row`; `self.generation` keeps the pack alive for
            // as long as the returned borrow of `self`.
            unsafe { self.row.as_ref() }
        }
    }

    /// Each embedded pack's generation as this App selected it (P5 step 4
    /// cut 2). A live reload selects a new generation in the App that
    /// watched the edit, never for the process: two Apps built from one
    /// embedded source keep their own selections, sessions and timelines. A
    /// pack this App has not reloaded plays its compiled source
    /// ([`EmbeddedPack::prepared`]).
    #[derive(bevy::prelude::Resource, Default, Clone)]
    pub struct PackSelections(Vec<(&'static EmbeddedPack, PackGeneration)>);

    impl PackSelections {
        /// `pack`'s generation in this App.
        pub fn of(&self, pack: &'static EmbeddedPack) -> PackGeneration {
            self.0
                .iter()
                .find(|(selected, _)| std::ptr::eq(*selected, pack))
                .map_or_else(|| pack.prepared(), |(_, generation)| generation.clone())
        }

        /// Select `generation` for `pack` in this App: the live reload's road,
        /// and a host's that admitted a generation itself.
        pub fn select(&mut self, pack: &'static EmbeddedPack, generation: PreparedContentPack) {
            let generation = PackGeneration::new(generation);
            match self.0.iter_mut().find(|(selected, _)| std::ptr::eq(*selected, pack)) {
                Some((_, held)) => *held = generation,
                None => self.0.push((pack, generation)),
            }
        }
    }

    /// The packs as this App selected them, bound once at a system boundary;
    /// a system passes the rows it reads down to its helpers.
    #[derive(bevy::ecs::system::SystemParam)]
    pub struct SelectedPacks<'w> {
        selections: Option<bevy::prelude::Res<'w, PackSelections>>,
    }

    impl SelectedPacks<'_> {
        /// `pack`'s generation in this App.
        pub fn of(&self, pack: &'static EmbeddedPack) -> PackGeneration {
            self.selections.as_deref().map_or_else(|| pack.prepared(), |selections| selections.of(pack))
        }
    }

    /// One `'static` copy of an id a pack states (a room, a character, a
    /// sound), for the `Copy` handles that name one (`SmashStageChoice`).
    ///
    /// It keeps one copy for each distinct id, not one for each generation:
    /// a reload that states the same ids adds nothing. Text a player reads
    /// is not an id; it is read from its [`PackRow`].
    pub fn interned_id(id: &str) -> &'static str {
        static IDS: std::sync::Mutex<std::collections::BTreeSet<&'static str>> =
            std::sync::Mutex::new(std::collections::BTreeSet::new());
        let mut ids = IDS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(kept) = ids.get(id) {
            return kept;
        }
        let kept: &'static str = Box::leak(id.to_owned().into_boxed_str());
        ids.insert(kept);
        kept
    }

    impl<T: ?Sized + std::fmt::Debug + 'static> std::fmt::Debug for PackRow<T> {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            (**self).fmt(f)
        }
    }

    /// The `script_tables` a pack states; none when it has no such source.
    pub fn script_tables(pack: &PreparedContentPack) -> Result<ambition_extension_host::tables::ProviderTables, String> {
        use ambition_extension_host::tables::{AuthoredTables, SCRIPT_TABLES_SCHEMA};
        ambition_content_pack::lowered_rules::<AuthoredTables>(pack, SCRIPT_TABLES_SCHEMA)
            .map_or_else(|| Ok(Default::default()), |tables| tables.prepare().map_err(|problems| problems.join("; ")))
    }

    /// No schemas of the game's own.
    fn no_schemas() -> Vec<SchemaRegistration> {
        Vec::new()
    }

    /// Where an [`EmbeddedPack`] gets its texts.
    enum PackTexts {
        /// Compiled into the binary: the manifest, and each source `pack.ron`
        /// declares as `(declared path, text)`.
        Embedded {
            manifest_ron: &'static str,
            sources: &'static [(&'static str, &'static str)],
        },
        /// The pack at `root` ([`crate::content_pack!`]): its `pack.ron` and
        /// each source that manifest declares, read off disk when the pack
        /// compiles, unless the build embedded them (`embedded`, the manifest
        /// and each `(declared path, text)`).
        Rooted {
            root: &'static str,
            embedded: Option<(&'static str, &'static [(&'static str, &'static str)])>,
        },
    }

    /// One authored file written with [`crate::content_text!`]: the file in
    /// the source tree, and its bytes when the build embeds them.
    #[derive(Clone, Copy, Debug)]
    pub struct PackText {
        /// The file, as an absolute path in the source tree.
        pub file: &'static str,
        /// `Some` when the crate that states the pack embeds its content (its
        /// `static_content` feature). `None` in a development build: the file is
        /// read when the pack is first compiled, so an edit costs a restart and
        /// no Rust build.
        pub embedded: Option<&'static str>,
    }

    impl PackText {
        /// The file's text: the embedded bytes when the build has them, else
        /// the file as it is on disk now. Write a [`PackText`] for one file
        /// with [`crate::content_text!`].
        ///
        /// ⚠ Read it where it is used, not once into a `static`: in a
        /// development build each read sees the file as last saved.
        pub fn text(&self) -> Result<std::borrow::Cow<'static, str>, String> {
            match self.embedded {
                Some(text) => Ok(std::borrow::Cow::Borrowed(text)),
                None => std::fs::read_to_string(self.file)
                    .map(std::borrow::Cow::Owned)
                    .map_err(|error| {
                        format!(
                            "{} is not readable: {error}; build with the crate's `static_content` \
                             feature to embed it",
                            self.file
                        )
                    }),
            }
        }

        /// Put the file's text on Bevy's `embedded://` source at
        /// `embedded://<crate_name>/<asset_path>`. Use [`crate::content_asset!`],
        /// which gives the path that `embedded_asset!` gives.
        ///
        /// The text is read now, so a development build serves the file as it
        /// was saved when the app started: a shader edit costs a restart and no
        /// Rust build. `embedded_asset!` compiles the bytes in.
        ///
        /// # Panics
        ///
        /// If the app has no `AssetPlugin`, or a development build cannot read
        /// the file: the game would draw without it and not say why.
        pub fn serve_embedded(&self, app: &bevy::prelude::App, crate_name: &str, asset_path: &str) {
            let text = self.text().unwrap_or_else(|error| panic!("{error}"));
            app.world()
                .resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
                .insert_asset(
                    std::path::PathBuf::new(),
                    &std::path::Path::new(crate_name).join(asset_path),
                    text.into_owned().into_bytes(),
                );
        }
    }

    /// The text of `file`, the pack file declared as `declared`, as it is on
    /// disk now; or a diagnostic that names the declared path.
    fn read_declared(file: &std::path::Path, declared: &str) -> Result<String, Diagnostic> {
        std::fs::read_to_string(file).map_err(|error| {
            Diagnostic::error(
                DiagnosticCode::MalformedSource,
                CompileStage::Parse,
                format!("declared source is not readable: {error}"),
            )
            .in_source(declared)
            .fix(format!(
                "create {}, or build with the crate's `static_content` feature to embed it",
                file.display()
            ))
        })
    }

    impl EmbeddedPack {
        /// A pack from its embedded manifest and sources. Nothing compiles
        /// until the pack is first read.
        pub const fn new(
            manifest_ron: &'static str,
            sources: &'static [(&'static str, &'static str)],
        ) -> Self {
            Self {
                texts: PackTexts::Embedded { manifest_ron, sources,
                },
                libraries: None,
                schemas: no_schemas,
                current: std::sync::RwLock::new(None),
            }
        }

        /// The pack at `root`, a directory that holds `pack.ron`: the
        /// manifest is the list of sources. Off disk unless the build embedded
        /// the texts (`embedded`). Write it with [`crate::content_pack!`].
        pub const fn rooted(
            root: &'static str,
            embedded: Option<(&'static str, &'static [(&'static str, &'static str)])>,
        ) -> Self {
            Self {
                texts: PackTexts::Rooted { root, embedded },
                libraries: None,
                schemas: no_schemas,
                current: std::sync::RwLock::new(None),
            }
        }

        pub const fn with_libraries(mut self, libraries: Option<&'static [&'static ambition_asset_manager::content_library::EmbeddedLibrary]>) -> Self {
            self.libraries = libraries;
            self
        }

        /// Select this pack's library sources for the host.
        /// A different selection for an existing library is refused.
        pub fn select_libraries(&self, world: &mut bevy::prelude::World) {
            let pack = self.prepared();
            libraries::install(world, &pack.root, &pack.libraries, self.libraries)
                .unwrap_or_else(|error| panic!("Content libraries for `{}`: {error}", self.prepared().id.0));
        }

        /// Import this pack's defaults. Keep each existing host selection.
        pub fn import_libraries(&self, world: &mut bevy::prelude::World) {
            let pack = self.prepared();
            libraries::import(world, &pack.root, &pack.libraries, self.libraries)
                .unwrap_or_else(|error| panic!("Content library imports for `{}`: {error}", pack.id.0));
        }

        /// The pack also compiles against `schemas`: the schemas of rules
        /// that are the game's own policy, which no engine capability can
        /// read (a game's rounds, its tuning). Each route that compiles the
        /// pack adds them to the schemas it has, so the game's file is
        /// checked, lowered and refused as an engine schema's is. A game
        /// schema with an engine schema's id is refused
        /// (`AmbiguousSchemaOwnership`). Write it with
        /// [`crate::content_pack!`]'s `schemas:`.
        pub const fn with_schemas(mut self, schemas: fn() -> Vec<SchemaRegistration>) -> Self {
            self.schemas = schemas;
            self
        }

        /// The schemas the game itself owns: the list a check binary gives
        /// the content CLI ([`check_pack_main`]), so the CLI and the game
        /// read one list.
        pub fn game_schemas(&self) -> fn() -> Vec<SchemaRegistration> {
            self.schemas
        }

        /// Compile the pack now, without the cache: the road a test takes to
        /// read a refusal.
        pub fn compile(&self) -> Result<PreparedContentPack, CompileFailure> {
            let draft = self.compile_draft()?;
            self.compile_against(draft, &engine_schemas())
        }

        /// Compile the pack against what the engine group installs for
        /// `profile`: a pack that needs a capability the profile omits, or
        /// one whose domain this build does not select, is refused
        /// (`MissingCapability`). A host that composes the engine group for a
        /// profile admits its own pack with this.
        pub fn compile_for(
            &self,
            profile: &ambition_platformer2d_runtime::profile::EngineProfile,
        ) -> Result<PreparedContentPack, CompileFailure> {
            self.compile_with(&ambition_engine_schemas::engine_schemas_without(
                &crate::engine_preset::unoffered_content_capabilities(profile.omits),
            ))
        }

        /// Compile the pack against `schemas`: the road a composition takes,
        /// with the schemas of what it installed (`PlatformerApp::profile`).
        pub fn compile_with(&self, schemas: &SchemaRegistry,
        ) -> Result<PreparedContentPack, CompileFailure> {
            let draft = self.compile_draft()?;
            self.compile_against(draft, schemas)
        }

        fn compile_against(
            &self,
            draft: ContentPackDraft,
            schemas: &SchemaRegistry,
        ) -> Result<PreparedContentPack, CompileFailure> {
            let own = (self.schemas)();
            if own.is_empty() {
                return compile(&draft, schemas, &AssetsUnchecked);
            }
            let mut schemas = schemas.clone();
            let refused: Vec<_> = own
                .into_iter()
                .filter_map(|schema| schemas.register(schema).err())
                .collect();
            if !refused.is_empty() {
                return Err(CompileFailure::new(CompileStage::SchemaResolution, refused));
            }
            compile(&draft, &schemas, &AssetsUnchecked)
        }

        /// The pack's draft, from its texts.
        fn compile_draft(&self) -> Result<ContentPackDraft, CompileFailure> {
            Ok(match &self.texts {
                PackTexts::Embedded { manifest_ron, sources,
                } => ContentPackDraft::from_manifest_ron(
                    manifest_ron,
                    sources
                        .iter()
                        .map(|(path, text)| ((*path).to_string(), (*text).to_string())),
                )?,
                PackTexts::Rooted { embedded: Some((manifest_ron, sources)), .. } => ContentPackDraft::from_manifest_ron(
                        manifest_ron,
                        sources
                            .iter()
                            .map(|(path, text)| ((*path).to_string(), (*text).to_string())),
                    )?,
                PackTexts::Rooted { root, embedded: None,
                } => {
                    let root = std::path::Path::new(root);
                    let file = |declared: &str| read_declared(&root.join(declared), declared);
                    let manifest = file("pack.ron")
                        .map_err(|unreadable| {
                        CompileFailure::new(CompileStage::Parse, vec![unreadable])
                    })?;
                    let mut read = Vec::new();
                    let mut unreadable = Vec::new();
                    for declared in ambition_content_pack::embed::declared_paths(&manifest) {
                        match file(&declared) {
                            Ok(text) => read.push((declared, text)),
                            Err(diagnostic) => unreadable.push(diagnostic),
                        }
                    }
                    // Every unreadable file in one refusal, not the first one.
                    if !unreadable.is_empty() {
                        return Err(CompileFailure::new(CompileStage::Parse, unreadable));
                    }
                    let mut draft = ContentPackDraft::from_manifest_ron(&manifest, read)?;
                    draft.root = root.to_path_buf();
                    draft
                }
            })
        }

        /// The compiled source pack, compiled once for the process: what an App
        /// plays until a live reload selects another generation in that App.
        /// A reader in a running App asks for the App's selection instead
        /// ([`SelectedPacks`], [`Self::selected_in`]).
        ///
        /// # Panics
        ///
        /// When the pack does not compile. Content a game ships and cannot
        /// load is a build fault, and the refusal says which file and why.
        pub fn prepared(&self) -> PackGeneration {
            if let Some(current) = &*self.current.read().unwrap_or_else(std::sync::PoisonError::into_inner) {
                return current.clone();
            }
            let mut current = self.current.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            current
                .get_or_insert_with(|| {
                    PackGeneration::new(self.compile().unwrap_or_else(|failure| {
                        panic!("an embedded content pack does not compile:\n{failure}")
                    }))
                })
                .clone()
        }

        /// The directory the pack is read from when the build reads it off
        /// disk, or `None` when the build embedded its texts. Only such a pack
        /// can change while the game runs.
        pub fn root_on_disk(&self) -> Option<&'static str> {
            match self.texts {
                PackTexts::Rooted { root, embedded: None,
                } => Some(root),
                _ => None,
            }
        }

        /// This pack's generation as `world`'s App selected it: the last one
        /// a live reload published there, else the compiled source.
        pub fn selected_in(&'static self, world: &bevy::prelude::World) -> PackGeneration {
            world.get_resource::<PackSelections>().map_or_else(|| self.prepared(), |selections| selections.of(self))
        }

        /// The move table this pack authors for `character`.
        ///
        /// # Panics
        ///
        /// When the pack authors none: a fighter with no moves is a
        /// composition fault, not a default. The message names the characters
        /// the pack does author.
        pub fn moveset(&self, character: &str) -> crate::entity_catalog::MovesetContract {
            let pack = self.prepared();
            let table = ambition_characters::moveset_content_schema::lowered_movesets(&pack);
            table
                .and_then(|table| table.get(character))
                .cloned()
                .unwrap_or_else(|| {
                    let authored: Vec<&str> = table
                        .map(|table| table.keys().map(String::as_str).collect())
                        .unwrap_or_default();
                    panic!(
                        "the embedded pack `{}` authors no move table for `{character}`; it \
                         authors {authored:?}. Declare the file in the pack's manifest and \
                         embed it with the other sources",
                        self.prepared().id.0
                    )
                })
        }

        /// The music and SFX this pack states, as `provider`'s audio catalog,
        /// ready to register ([`PackAudio::register`]). It reads as the
        /// fragment it registers.
        ///
        /// A pack that states no `music_registry` or no `sfx_registry` gives
        /// the fragment none of that kind.
        ///
        /// # Panics
        ///
        /// When the registries the pack states do not validate as a catalog.
        pub fn audio(&'static self, provider: &str) -> PackAudio {
            let pack = self.prepared();
            let fragment = crate::audio::catalog::AudioCatalogFragment::new(
                provider,
                crate::audio::content_schema::lowered_music_registry(&pack).cloned(),
                crate::audio::content_schema::lowered_sfx_registry(&pack).cloned(),
            )
            .unwrap_or_else(|error| panic!("the embedded pack `{}`: {error}", pack.id.0));
            PackAudio { pack: self, fragment }
        }

        /// The walk-into pickup art this pack states (`world_item_art`), as
        /// entries to register with `register_world_item_art`. A pack that
        /// states none gives none.
        pub fn world_item_art(&self) -> Vec<crate::platformer::world_item_art::WorldItemArtEntry> {
            world_item_art_entries(&self.prepared())
        }

        /// The art-to-world scale at which [`Self::cast`] builds `character`'s
        /// body, for anything else that must agree with it (a level that sizes
        /// a gap to a body, a test that measures one).
        ///
        /// # Panics
        ///
        /// When the pack states no cast, or its row for `character` states no
        /// `posed_body`: a caller that asks has assumed one.
        pub fn posed_body_world_per_pixel(&self, sprite_content: &ambition_sprite_sheet::SpriteContent, character: &str) -> f32 {
            let pack = self.prepared();
            let catalog = ambition_characters::actor::character_catalog::lowered_catalog(&pack)
                .unwrap_or_else(|| panic!("the embedded pack `{}` states no cast", pack.id.0));
            ambition_character_sprites::posed_body_world_per_pixel(&sprite_content, catalog, character)
                .unwrap_or_else(|| {
                    panic!(
                        "the embedded pack `{}` states no posed_body for `{character}`",
                        pack.id.0
                    )
                })
        }

        /// The cast this pack states: every row of its `character_catalog`
        /// source, for `provider`.
        ///
        /// Each character is built from what the pack says about it and from
        /// nothing else: its catalog row (name, sheet, ability grants, feel,
        /// health) and every character facet the pack authors for it (its
        /// move table, its platform-fighter weight), each folded by the
        /// capability that owns it (`pack_facets`). A game registers
        /// its cast with one call and writes no per-character Rust.
        ///
        /// # Panics
        ///
        /// When the pack has no `character_catalog` source, or `default_character`
        /// names no row in it.
        /// The name `character` is shown by, as this pack's cast states it
        /// (`display_name`). A game names a character's HUD label, sheet or
        /// placement by it; reading it here keeps the cast its one author.
        ///
        /// # Panics
        ///
        /// When the pack's cast has no row `character`. The message names the
        /// rows it has.
        pub fn display_name(&self, character: &str) -> String {
            use ambition_characters::actor::character_catalog::lowered_catalog;
            let pack = self.prepared();
            let catalog = lowered_catalog(&pack)
                .unwrap_or_else(|| panic!("the embedded pack `{}` states no cast", pack.id.0));
            catalog
                .characters
                .get(character)
                .map(|row| row.display_name.clone())
                .unwrap_or_else(|| {
                    panic!(
                        "the embedded pack `{}` casts no `{character}`; it casts {:?}",
                        pack.id.0,
                        catalog.characters.keys().collect::<Vec<_>>()
                    )
                })
        }

        pub fn cast(
            &'static self,
            provider: &str,
            default_character: Option<&str>) -> PackCast {
            use ambition_characters::actor::character_catalog::lowered_catalog;
            let pack = self.prepared();
            assert!(
                lowered_catalog(&pack).is_some(),
                "the embedded pack `{}` states no cast: declare a `character_catalog` \
                 source in its manifest",
                pack.id.0
            );
            let fragment = cast_fragment(&pack, provider, default_character, None)
                .unwrap_or_else(|error| panic!("the embedded pack `{}`: {error}", pack.id.0));
            PackCast {
                pack: self,
                provider: provider.to_string(),
                default_character: default_character.map(str::to_string),
                actor_default_abilities: None,
                fragment,
                carried: Vec::new(),
            }
        }
    }

    /// The catalog fragment `pack`'s cast registers as `provider`: the one
    /// road for a registration and a reload.
    fn cast_fragment(
        pack: &PreparedContentPack,
        provider: &str,
        default_character: Option<&str>,
        actor_default_abilities: Option<ambition_platformer2d_core::AbilitySet>,
    ) -> Result<ambition_characters::actor::character_catalog::CharacterCatalogFragment, String> {
        use ambition_characters::actor::character_catalog::{CharacterCatalogFragment, lowered_catalog};
        let catalog = lowered_catalog(pack).ok_or_else(|| "the pack states no cast".to_string())?;
        let fragment = CharacterCatalogFragment::from_prepared(
            format!("{}:character_catalog", pack.id.0),
            provider,
            default_character,
            catalog.clone(),
        )
        .map_err(|error| error.to_string())?;
        Ok(match actor_default_abilities {
            Some(abilities) => fragment.with_actor_default_abilities(abilities),
            None => fragment,
        })
    }

    #[cfg(all(test, feature = "rollback"))]
    mod held_item_tests;
    pub mod live_reload;
    pub mod sprite_reload;

    /// The `held_item_art` rows of `pack`, as the entries the render layer
    /// resolves: the one lowering for a registration and a reload.
    pub fn held_item_art_entries(pack: &PreparedContentPack) -> Vec<crate::platformer::held_item_art::HeldItemArtEntry> {
        use crate::platformer::held_item_art::{HeldItemArtEntry, HeldItemLight};
        ambition_items::content_schema::held_item_art::lowered_held_item_art(pack)
            .into_iter()
            .flatten()
            .map(|(id, art)| {
                let mut entry = HeldItemArtEntry::new(id.clone(), art.path.clone(), bevy::math::Vec2::new(art.size.0, art.size.1));
                entry.bubble_trail = art.bubble_trail;
                entry.flex_degrees = art.flex_degrees;
                let entry = match art.grip {
                    Some(grip) => entry.gripped_at(grip),
                    None => entry,
                };
                let entry = match art.light {
                    Some(light) => entry.lit(HeldItemLight { reach: light.reach, lens: light.lens, color: light.color }),
                    None => entry,
                };
                if art.aims { entry.aiming() } else { entry }
            })
            .collect()
    }

    /// The `world_item_art` rows of `pack`, as the entries the render layer
    /// resolves: the one lowering for a registration and a reload.
    pub fn world_item_art_entries(pack: &PreparedContentPack,
    ) -> Vec<crate::platformer::world_item_art::WorldItemArtEntry> {
        ambition_items::content_schema::world_item_art::lowered_world_item_art(pack)
            .map(|rows| {
                rows.iter()
                    .map(|(id, art)| {
                        crate::platformer::world_item_art::WorldItemArtEntry::new(
                            id.clone(),
                            art.path.clone(),
                            bevy::math::Vec2::new(art.size.0, art.size.1),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A pack's audio, ready to register. See [`EmbeddedPack::audio`].
    pub struct PackAudio {
        pack: &'static EmbeddedPack,
        fragment: crate::audio::catalog::AudioCatalogFragment,
    }

    impl PackAudio {
        /// Also play the cues of the resident SFX bank (see
        /// `AudioCatalogFragment::with_resident_sfx_bank`).
        pub fn with_resident_sfx_bank(mut self) -> Self {
            self.fragment = self.fragment.with_resident_sfx_bank();
            self
        }

        /// The fragment, for a composition that registers it some other way.
        pub fn into_fragment(self) -> crate::audio::catalog::AudioCatalogFragment {
            self.fragment
        }

        /// Register the fragment. A build that reads the pack off disk
        /// publishes an edit to its registries from the next session.
        pub fn register(self, app: &mut bevy::prelude::App) {
            use crate::audio::catalog::AudioCatalogAppExt;
            let provider = self.fragment.provider_id().to_string();
            app.register_audio_catalog_fragment(self.fragment);
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::audio(self.pack, provider));
        }
    }

    impl std::ops::Deref for PackAudio {
        type Target = crate::audio::catalog::AudioCatalogFragment;

        fn deref(&self) -> &Self::Target {
            &self.fragment
        }
    }

    /// What a provider states from its pack once at start, each with the
    /// reload that states it again when an edit to it is published between
    /// sessions ([`live_reload`]), under the same provider or scope.
    ///
    /// Each panics when the pack does not state the schema: the provider
    /// registered a product its pack does not have.
    impl EmbeddedPack {
        /// The selected generation's lowering of `schema`, or a panic that
        /// names it.
        fn stated<'a, T>(
            generation: &'a PackGeneration,
            schema: &str,
            lowered: impl FnOnce(&'a PreparedContentPack) -> Option<&'a T>,
        ) -> &'a T {
            lowered(generation).unwrap_or_else(|| panic!("the embedded pack `{}` states no `{schema}`", generation.id.0))
        }

        /// State each file of the pack that says how a game plays and looks:
        /// `room_rules`, `game_look`, `ui_theme`, `area_cards`, `portal_rules`, `looks`,
        /// `panels`, `particle_looks`, and the items of the hand with their
        /// art. A module that gives the pack to
        /// [`ModuleDraft::content_pack`](crate::app::ModuleDraft::content_pack)
        /// does not call this.
        pub fn state_for_game(
            &'static self,
            app: &mut bevy::prelude::App,
            provider: &'static str,
            scope: crate::world::scoped_rules::RulesScope,
        ) {
            use crate::items::content_schema::{held_item_art::HELD_ITEM_ART_SCHEMA, world_item_art::WORLD_ITEM_ART_SCHEMA};
            type State = fn(&'static EmbeddedPack, &mut bevy::prelude::App, &'static str, crate::world::scoped_rules::RulesScope);
            let files: [(&str, State); 11] = [
                (crate::combat::room_rules::ROOM_RULES_SCHEMA, |pack, app, _, scope| pack.declare_room_rules(app, scope)),
                (crate::world::game_look::GAME_LOOK_SCHEMA, |pack, app, _, scope| pack.state_game_look(app, scope)),
                (crate::world::ui_theme::UI_THEME_SCHEMA, |pack, app, _, scope| pack.state_ui_theme(app, scope)),
                (crate::world::area_cards::AREA_CARDS_SCHEMA, |pack, app, _, scope| pack.state_area_cards(app, scope)),
                (crate::world::portal_rules::PORTAL_RULES_SCHEMA, |pack, app, _, scope| pack.state_portal_rules(app, scope)),
                (crate::world::looks::LOOKS_SCHEMA, |pack, app, _, scope| pack.state_looks(app, scope)),
                (crate::world::panels::PANELS_SCHEMA, |pack, app, _, scope| pack.state_panels(app, scope)),
                (ambition_vfx::cue::SCHEMA, |pack, app, _, scope| pack.declare_particle_looks(app, scope)),
                (ambition_characters::held_items::content_schema::HELD_ITEMS_SCHEMA, |pack, app, provider, _| pack.state_held_items(app, provider)),
                (HELD_ITEM_ART_SCHEMA, |pack, app, provider, _| pack.state_held_item_art(app, provider)),
                (WORLD_ITEM_ART_SCHEMA, |pack, app, provider, _| pack.state_world_item_art(app, provider)),
            ];
            let generation = self.selected_in(app.world());
            for (schema, state) in files {
                if generation.states(schema) {
                    state(self, app, provider, scope);
                }
            }
        }

        /// Each row of the pack's `character_catalog`, with its tags.
        pub fn cast_rows(&self) -> Vec<(String, Vec<String>)> {
            ambition_characters::actor::character_catalog::lowered_catalog(&self.prepared())
                .map(|catalog| catalog.characters.iter().map(|(id, row)| (id.clone(), row.tags.clone())).collect())
                .unwrap_or_default()
        }

        /// Whether the pack has a `hud` file.
        pub fn states_a_hud(&self) -> bool {
            self.prepared().states(crate::platformer::gameplay_presentation::HUD_SCHEMA)
        }

        /// Declare the pack's `room_rules` in `scope`.
        pub fn declare_room_rules(&'static self, app: &mut bevy::prelude::App, scope: crate::world::scoped_rules::RulesScope) {
            use crate::combat::room_rules::{lowered_room_rules, ROOM_RULES_SCHEMA};
            let generation = self.selected_in(app.world());
            let rules = Self::stated(&generation, ROOM_RULES_SCHEMA, lowered_room_rules).clone();
            crate::combat::room_rules::declare_room_rules(app, scope, rules);
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::room_rules(self, scope));
        }

        /// The pack's `hud` as a declaration, for a game that gives it to
        /// its description.
        pub fn hud(&'static self) -> crate::platformer::gameplay_presentation::HudDeclaration {
            use crate::platformer::gameplay_presentation::{HudFile, HUD_SCHEMA};
            Self::stated(&self.prepared(), HUD_SCHEMA, |pack| ambition_content_pack::lowered_rules::<HudFile>(pack, HUD_SCHEMA)).declaration()
        }

        /// State the pack's `hud` for the gameplay route `route`, and again at
        /// each publication that changes it.
        ///
        /// # Panics
        ///
        /// When the route has a HUD from Rust.
        pub fn state_hud(&'static self, app: &mut bevy::prelude::App, route: &'static str) {
            use crate::platformer::gameplay_presentation::HudDeclarationCatalog;
            app.init_resource::<HudDeclarationCatalog>();
            app.world_mut().resource_mut::<HudDeclarationCatalog>().insert(route, self.hud());
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::hud(self, route));
        }

        /// State the pack's `panels` for the rooms of `scope`: what
        /// `panel.open` can open there.
        pub fn state_panels(&'static self, app: &mut bevy::prelude::App, scope: crate::world::scoped_rules::RulesScope) {
            use crate::world::panels::{PanelFile, PANELS_SCHEMA};
            use crate::world::scoped_rules::DeclareRulesExt;
            let generation = self.selected_in(app.world());
            let file = Self::stated(&generation, PANELS_SCHEMA, |pack| ambition_content_pack::lowered_rules::<PanelFile>(pack, PANELS_SCHEMA)).clone();
            app.declare_rules(scope, file);
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::panels(self, scope));
        }

        /// State the pack's `ui_theme` for the rooms of `scope`: the colours of
        /// the menus and boxes over them. The theme of the host's own scope is
        /// also the one of its title and launcher.
        pub fn state_ui_theme(&'static self, app: &mut bevy::prelude::App, scope: crate::world::scoped_rules::RulesScope) {
            use crate::world::ui_theme::{state_ui_theme, AuthoredUiTheme, UI_THEME_SCHEMA};
            let generation = self.selected_in(app.world());
            let theme = Self::stated(&generation, UI_THEME_SCHEMA, |pack| ambition_content_pack::lowered_rules::<AuthoredUiTheme>(pack, UI_THEME_SCHEMA));
            state_ui_theme(app.world_mut(), scope, Some(theme));
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::ui_theme(self, scope));
        }

        /// State the pack's `area_cards` for the rooms of `scope`: the card
        /// shown on entering each area.
        pub fn state_area_cards(&'static self, app: &mut bevy::prelude::App, scope: crate::world::scoped_rules::RulesScope) {
            use crate::world::area_cards::{state_area_cards, AreaCardRow, AREA_CARDS_SCHEMA};
            let generation = self.selected_in(app.world());
            let rows = Self::stated(&generation, AREA_CARDS_SCHEMA, |pack| ambition_content_pack::lowered_rules::<Vec<AreaCardRow>>(pack, AREA_CARDS_SCHEMA));
            state_area_cards(app.world_mut(), scope, Some(rows));
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::area_cards(self, scope));
        }

        /// State the pack's `portal_rules` for the rooms of `scope`.
        pub fn state_portal_rules(&'static self, app: &mut bevy::prelude::App, scope: crate::world::scoped_rules::RulesScope) {
            use crate::world::portal_rules::{state_portal_rules, PortalRules, PORTAL_RULES_SCHEMA};
            let generation = self.selected_in(app.world());
            let rules = Self::stated(&generation, PORTAL_RULES_SCHEMA, |pack| ambition_content_pack::lowered_rules::<PortalRules>(pack, PORTAL_RULES_SCHEMA));
            state_portal_rules(app.world_mut(), scope, Some(rules));
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::portal_rules(self, scope));
        }

        /// State the pack's `looks` for the rooms of `scope`: effects and
        /// shaders on characters, props and bodies that hold a status.
        pub fn state_looks(&'static self, app: &mut bevy::prelude::App, scope: crate::world::scoped_rules::RulesScope) {
            use crate::world::looks::{state_looks, LookFile, LookShaders, LOOKS_SCHEMA, LOOK_SHADER_SCHEMA};
            let generation = self.selected_in(app.world());
            let file = Self::stated(&generation, LOOKS_SCHEMA, |pack| ambition_content_pack::lowered_rules::<LookFile>(pack, LOOKS_SCHEMA));
            let shaders = ambition_content_pack::lowered_rules::<LookShaders>(&generation, LOOK_SHADER_SCHEMA);
            state_looks(app.world_mut(), scope, Some(file), shaders);
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::looks(self, scope));
        }

        /// State the pack's `game_look` for the rooms of `scope`: how the game
        /// looks and feels there. The rooms of another game keep theirs.
        pub fn state_game_look(&'static self, app: &mut bevy::prelude::App, scope: crate::world::scoped_rules::RulesScope) {
            use crate::world::game_look::{state_game_look, GameLook, GAME_LOOK_SCHEMA};
            let generation = self.selected_in(app.world());
            let look = Self::stated(&generation, GAME_LOOK_SCHEMA, |pack| ambition_content_pack::lowered_rules::<GameLook>(pack, GAME_LOOK_SCHEMA));
            state_game_look(app.world_mut(), scope, Some(look));
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::game_look(self, scope));
        }

        /// Declare the pack's `particle_looks` in `scope`.
        pub fn declare_particle_looks(&'static self, app: &mut bevy::prelude::App, scope: crate::world::scoped_rules::RulesScope) {
            let generation = self.selected_in(app.world());
            publish_particle_looks(app.world_mut(), scope, &generation);
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::particle_looks(self, scope));
        }

        /// Declare the pack's `fighter_brain_ladder` in `scope`.
        pub fn declare_fighter_ladder(&'static self, app: &mut bevy::prelude::App, scope: crate::world::scoped_rules::RulesScope) {
            use crate::combat::brain::fighter::content_schema::{lowered_fighter_brain_ladder, FIGHTER_BRAIN_LADDER_SCHEMA};
            use crate::world::scoped_rules::DeclareRulesExt;
            let generation = self.selected_in(app.world());
            let ladder = Self::stated(&generation, FIGHTER_BRAIN_LADDER_SCHEMA, lowered_fighter_brain_ladder).clone();
            app.declare_rules(scope, ladder);
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::fighter_ladder(self, scope));
        }

        /// Register the pack's `prop_sheets` as `provider`'s.
        pub fn register_prop_sheets(&'static self, app: &mut bevy::prelude::App, provider: &'static str) {
            use crate::sprite_sheet::prop_sheets::{lowered_prop_sheets, PropSheetsAppExt, PROP_SHEETS_SCHEMA};
            let generation = self.selected_in(app.world());
            app.register_prop_sheet_rows(provider, Self::stated(&generation, PROP_SHEETS_SCHEMA, lowered_prop_sheets));
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::prop_sheets(self, provider));
        }

        /// State the pack's `platform_looks` as `provider`'s.
        #[cfg(feature = "ambition_render")]
        pub fn state_platform_looks(&'static self, app: &mut bevy::prelude::App, provider: &'static str) {
            use crate::render::rendering::moving_platforms::PlatformLooksAppExt;
            use crate::sprite_sheet::prop_sheets::{lowered_platform_looks, PLATFORM_LOOKS_SCHEMA};
            let generation = self.selected_in(app.world());
            app.state_platform_looks(provider, Self::stated(&generation, PLATFORM_LOOKS_SCHEMA, lowered_platform_looks));
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::platform_looks(self, provider));
        }

        /// State the pack's `script_tables` as `provider`'s: rows that the
        /// game's modules read as `this.tables`. Use the provider id of those
        /// modules.
        pub fn state_script_tables(&'static self, app: &mut bevy::prelude::App, provider: &'static str) {
            let generation = self.selected_in(app.world());
            let tables = script_tables(&generation).unwrap_or_else(|problem| panic!("{problem}"));
            app.init_resource::<ambition_extension_host::ScriptTables>();
            app.world_mut().resource_mut::<ambition_extension_host::ScriptTables>().state(provider, tables);
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::script_tables(self, provider));
        }

        /// State the pack's `held_items` as `provider`'s: what each item does
        /// in the hand. Use the provider id of the cast, whose moves and
        /// characters name them.
        ///
        /// # Panics
        ///
        /// Also when another provider already states one of its ids.
        pub fn state_held_items(&'static self, app: &mut bevy::prelude::App, provider: &'static str) {
            use ambition_characters::held_items::content_schema::{lowered_held_items, HELD_ITEMS_SCHEMA};
            use ambition_characters::held_items::HeldItemCatalog;
            let generation = self.selected_in(app.world());
            let rows = Self::stated(&generation, HELD_ITEMS_SCHEMA, lowered_held_items).clone();
            for id in ambition_items::content_schema::held_item_art::held_items_without_art(&generation) {
                bevy::log::warn!("the held item `{id}` of `{provider}` has no `held_item_art` row; it draws as a plain bundle");
            }
            app.init_resource::<HeldItemCatalog>();
            if let Err(problem) = app.world_mut().resource_mut::<HeldItemCatalog>().state(provider, rows) {
                panic!("{problem}");
            }
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::held_items(self, provider));
        }

        /// State the pack's `held_item_art` as `provider`'s: how each held
        /// item is drawn on the ground and in the hand.
        pub fn state_held_item_art(&'static self, app: &mut bevy::prelude::App, provider: &'static str) {
            use crate::items::content_schema::held_item_art::{lowered_held_item_art, HELD_ITEM_ART_SCHEMA};
            use crate::platformer::held_item_art::HeldItemArtAppExt;
            let generation = self.selected_in(app.world());
            Self::stated(&generation, HELD_ITEM_ART_SCHEMA, lowered_held_item_art);
            app.state_held_item_art(provider, held_item_art_entries(&generation));
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::held_item_art(self, provider));
        }

        /// State the pack's `world_item_art` as `provider`'s.
        pub fn state_world_item_art(&'static self, app: &mut bevy::prelude::App, provider: &'static str) {
            use crate::items::content_schema::world_item_art::WORLD_ITEM_ART_SCHEMA;
            use crate::platformer::world_item_art::WorldItemArtAppExt;
            let generation = self.selected_in(app.world());
            let entries = world_item_art_entries(&generation);
            assert!(!entries.is_empty(), "the embedded pack `{}` states no `{WORLD_ITEM_ART_SCHEMA}`", generation.id.0);
            app.state_world_item_art(provider, entries);
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::world_item_art(self, provider));
        }

        /// State the pack's `projectile_visuals` as `provider`'s.
        pub fn state_projectile_looks(&'static self, app: &mut bevy::prelude::App, provider: &'static str) {
            use crate::projectiles::content_schema::{lowered_projectile_looks, PROJECTILE_VISUALS_SCHEMA};
            use crate::projectiles::visual::ProjectileVisualAppExt;
            let generation = self.selected_in(app.world());
            app.state_projectile_looks(provider, Self::stated(&generation, PROJECTILE_VISUALS_SCHEMA, lowered_projectile_looks));
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::projectile_looks(self, provider));
        }

        /// State the pack's `cutscene_library` as `provider`'s.
        ///
        /// # Panics
        ///
        /// Also when another provider already states one of its ids.
        pub fn state_cutscenes(&'static self, app: &mut bevy::prelude::App, provider: &'static str) {
            use crate::cutscene::content_schema::{lowered_cutscenes, CUTSCENE_LIBRARY_SCHEMA};
            use crate::cutscene::CutsceneLibrary;
            let generation = self.selected_in(app.world());
            let scripts = Self::stated(&generation, CUTSCENE_LIBRARY_SCHEMA, lowered_cutscenes);
            app.init_resource::<CutsceneLibrary>();
            if let Err(problem) = app.world_mut().resource_mut::<CutsceneLibrary>().state(provider, scripts) {
                panic!("the cutscenes of `{provider}`: {problem}");
            }
            app.add_plugins(live_reload::EmbeddedPackReloadPlugin::cutscenes(self, provider));
        }
    }

    /// A pack's cast, ready to register. See [`EmbeddedPack::cast`].
    pub struct PackCast {
        pack: &'static EmbeddedPack,
        provider: String,
        /// What the fragment was built from, so a reload builds it again.
        default_character: Option<String>,
        actor_default_abilities: Option<ambition_platformer2d_core::AbilitySet>,
        fragment: ambition_characters::actor::character_catalog::CharacterCatalogFragment,
        /// What each named character's bodies carry. See [`Self::carrying`].
        carried: Vec<(String, ambition_platformer2d_core::CarriedComponent)>,
    }

    impl PackCast {
        /// What a character of this provider that states no verbs can do as an
        /// actor. A provider fact, not a character fact.
        pub fn with_actor_default_abilities(
            mut self,
            abilities: ambition_platformer2d_core::AbilitySet,
        ) -> Self {
            self.fragment = self.fragment.with_actor_default_abilities(abilities);
            self.actor_default_abilities = Some(abilities);
            self
        }

        /// Every body of `character` carries `C` from the batch that builds
        /// it, at `C::default()`: the game's own state of that creature, which
        /// a catalog row cannot name.
        ///
        /// # Panics
        ///
        /// In [`Self::register`], when the pack states no row `character`.
        pub fn carrying<C: bevy::prelude::Component + Default>(mut self, character: &str) -> Self {
            self.carried.push((
                character.to_string(),
                ambition_platformer2d_core::CarriedComponent::of::<C>(),
            ));
            self
        }

        /// Register the catalog and every character in it.
        pub fn register(self, app: &mut bevy::prelude::App) {
            self.pack.import_libraries(app.world_mut());
    app.init_resource::<ambition_sprite_sheet::SpriteContent>();
    let sprite_content = app.world().resource::<ambition_sprite_sheet::SpriteContent>().clone();
            use ambition_characters::prepared::CharacterCatalogAppExt;
            use ambition_platformer2d_assets::materialization::CharacterDefinitionAppExt;

            let pack = self.pack.prepared();
            let catalog = self.fragment.catalog();
            // A carried component for a character the pack does not state
            // would be carried by nobody, and the game would lose its state
            // without a word.
            for (character, carried) in &self.carried {
                assert!(
                    catalog.characters.contains_key(character),
                    "the embedded pack `{}` states no character `{character}` to carry `{}`",
                    pack.id.0,
                    carried.type_name(),
                );
            }
            let rigs_admitted = ambition_characters::actor::BodyRigAdmission::of(app.world()).admit;
            let definitions = cast_definitions(&sprite_content, &pack, catalog, &self.provider, &self.carried, rigs_admitted);
            app.register_character_catalog_fragment(self.fragment);
            for definition in definitions {
                app.register_character(definition);
            }
            // A build that reads the pack off disk plays an edit to the
            // cast, a move table or a fighter facet from the next session.
            let reload = live_reload::EmbeddedPackReloadPlugin::cast(live_reload::CastReload {
                pack: self.pack,
                provider: self.provider,
                default_character: self.default_character,
                actor_default_abilities: self.actor_default_abilities,
                carried: self.carried,
            });
            // The definitions read their body scale, hurtboxes and rig from
            // the sheets, so a sheet edit states the cast again too: admitted
            // first, and kept as it was when it refuses.
            if let Some(restater) = reload.restated.first() {
                let (prepare, embedded) = (restater.prepare.clone(), self.pack);
                sprite_reload::restate_with_the_sheets(app, format!("the cast of `{}`", pack.id.0), move |world| {
                    let selected = embedded.prepared();
                    match prepare(world, &selected) {
                        Ok(commit) => commit(world, &selected),
                        Err(why) => bevy::log::error!("the sheet edit keeps the cast of `{}`: {why}", selected.id.0),
                    }
                });
            }
            app.add_plugins(reload);
        }
    }

    /// Each character `catalog` states, defined from what `pack` says about
    /// it and from nothing else: its catalog row (name, sheet, ability
    /// grants, feel, health) and every character facet the pack authors for
    /// it (its move table, its platform-fighter weight), each folded by the
    /// capability that owns it. The one definition road for a registration
    /// and a reload.
    /// `definition` of the catalog row `id`, completed from what the sheets
    /// and the pack say about it: the body at the scale its baked sheet is
    /// drawn at (asked once, here), the inset hurtboxes built on that body,
    /// the published body rig where the composition admits rigs
    /// (`BodyRigAdmission`), and every character facet the pack authors (its
    /// move table, its platform-fighter weight), each folded by the
    /// capability that owns it. A cast's registration and its reload, and a
    /// game that chooses its own rows, define a character by this one road.
    pub fn defined_from_the_sheets(
        sprite_content: &ambition_sprite_sheet::SpriteContent,
        pack: &PreparedContentPack,
        catalog: &ambition_characters::actor::character_catalog::CharacterCatalogData,
        id: &str,
        mut definition: ambition_characters::actor::definition::CharacterDefinition,
        rigs_admitted: bool,
    ) -> ambition_characters::actor::definition::CharacterDefinition {
        if let Some(world_per_pixel) = ambition_character_sprites::posed_body_world_per_pixel(sprite_content, catalog, id) {
            definition = definition.with_sprite_authored_body(world_per_pixel);
        }
        if let Some(doc) = ambition_character_sprites::posed_body_inset_hurtboxes(sprite_content, catalog, id) {
            definition = definition.with_hurtboxes(doc);
        }
        if let Some(rig) = rigs_admitted.then(|| ambition_character_sprites::published_body_rig(sprite_content, catalog, id)).flatten() {
            definition = definition.with_body_rig(rig);
        } else if ambition_characters::smash_fighter::content_schema::facet(pack, id).is_some_and(|fighter| fighter.pose_hurtboxes) {
            if let Some(rig) = ambition_character_sprites::published_body_rig(sprite_content, catalog, id) {
                definition = definition.with_fighter_rig(rig);
            }
        }
        ambition_characters::pack_facets::fold_character_facets(pack, definition)
    }

    fn cast_definitions(sprite_content: &ambition_sprite_sheet::SpriteContent,
        pack: &PreparedContentPack,
        catalog: &ambition_characters::actor::character_catalog::CharacterCatalogData,
        provider: &str,
        carried: &[(String, ambition_platformer2d_core::CarriedComponent)],
        rigs_admitted: bool,
    ) -> Vec<ambition_characters::actor::definition::CharacterDefinition> {
        use ambition_characters::actor::definition::CharacterDefinition;

        catalog
            .characters
            .iter()
            .map(|(id, row)| {
                // The sheet, the grants, the feel, the health, the gait, the
                // contact damage and the policy come from the catalog row at
                // preparation, so the definition names only what the row
                // cannot say.
                let mut definition = CharacterDefinition::new(id.clone(), row.display_name.clone(), provider.to_string(),
                );
                for (_, carried) in carried.iter().filter(|(character, _)| character == id) {
                    definition = definition.carrying(*carried);
                }
                defined_from_the_sheets(sprite_content, pack, catalog, id, definition, rigs_admitted)
            })
            .collect()
    }
}

#[doc(hidden)]
pub use ambition_asset_manager as asset_manager;
#[doc(hidden)]
pub use ambition_audio as audio;
#[doc(hidden)]
pub use ambition_boss_encounter as boss_encounter;
/// Derivations from a character sheet — the animation-row pickers, the
/// sheet-authored body geometry, the manifest attack hitbox.
#[doc(hidden)]
pub use ambition_character_sprites as character_sprites;
#[doc(hidden)]
pub use ambition_characters as characters;
#[doc(hidden)]
pub use ambition_combat as combat;
/// The gameplay TRACE: the buffer a headless run records into, its dump road
/// and the reasons a dump is taken. Named from its owning crate.
#[doc(hidden)]
pub use ambition_gameplay_trace as gameplay_trace;
/// The platformer's audio runtime and music direction: what a game with
/// audio installs (`Platformer2dAudioPlugin`).
#[cfg(feature = "audio")]
#[doc(hidden)]
pub use ambition_platformer2d_audio as platformer_audio;
/// The gameplay trace recorder (the `ambition_platformer2d_trace`
/// capability): the systems that sample each frame into that buffer, the F8
/// hotkey and the headless driver's `record_simulation_frame`.
#[cfg(feature = "ambition_platformer2d_trace")]
#[doc(hidden)]
pub use ambition_platformer2d_trace as trace_recorder;
// The conversation authority — and, under `ui`, the Yarn host glue that used to
// sit in the monolith as `actors:dialog`.
/// The body seed every construction path spawns from; a game that builds an
/// NPC by hand names it from here.
/// The WIELDED ability kit: ranged, thrown grenades, the traversal verbs a held
/// item fires, and their shared cooldown (D33, 2026-09-03). Not under [`actors`]
/// for the same reason as its siblings. ⛔ `actors::abilities` still exists and
/// is a DIFFERENT module — possession, teleport, trapdoor and flyline, which are
/// control authority sharing a directory name. Both paths resolve, so read that
/// module's header before assuming which one you want.
#[doc(hidden)]
pub use ambition_abilities as abilities;
pub use ambition_platformer2d_actor_spawn::body_seed;
#[cfg(feature = "dialogue")]
#[doc(hidden)]
pub use ambition_conversation as conversation;
#[doc(hidden)]
pub use ambition_cutscene as cutscene;
/// THE MOUNT PAIR — two linked bodies where one carries the other. Carved out
/// of `actors` (D33); a game that wires mounts names this domain, exactly as it
/// names `boss_encounter`.
/// Victim-side damage resolution — shield blocks, knockback, hitstun, the
/// safe-respawn and death-respawn roads. Carved out of the actor monolith
/// 2026-08-26, exposed as its own domain beside `mount` and `boss_encounter`.
#[doc(hidden)]
pub use ambition_damage as damage;
#[doc(hidden)]
pub use ambition_dev_tools as dev_tools;
#[cfg(feature = "dialogue")]
#[doc(hidden)]
pub use ambition_dialog as dialog;
#[doc(hidden)]
pub use ambition_encounter as encounter;
/// Cutscene playback: the player of `cutscene` scripts, its script port and
/// its input context.
#[cfg(feature = "ambition_cutscene_playback")]
#[doc(hidden)]
pub use ambition_cutscene_playback as cutscene_playback;
#[doc(hidden)]
pub use ambition_entity_catalog as entity_catalog;
#[doc(hidden)]
pub use ambition_game_shell as game_shell;
#[doc(hidden)]
pub use ambition_geometry_observation as geometry_observation;
/// The PRESSED collectible: `GroundItem`, `ItemCustody`, the held specs and
/// the pickup / use / throw / physics / residency chain it owns (D33,
/// 2026-09-03). Not under [`actors`] any more, for the same reason as
/// [`world_items`]: `actors` IS the actor monolith, and the kernel keeps only
/// checkpoint policy over these components.
#[doc(hidden)]
pub use ambition_held_items as held_items;
#[doc(hidden)]
pub use ambition_input as input;
#[doc(hidden)]
pub use ambition_interaction as interaction;
#[cfg(feature = "ambition_inventory_ui")]
#[doc(hidden)]
pub use ambition_inventory_ui as inventory_ui;
/// Stored items and inventory operations through their native owners.
pub mod items {
    pub use ambition_items::*;
    pub use ambition_platformer2d_items::costumes;
    pub mod transaction {
        pub use ambition_items::transaction::*;
        pub use ambition_platformer2d_items::inventory::apply as apply_in_world;
    }
}
#[doc(hidden)]
pub use ambition_load as load;
#[cfg(feature = "load_presentation")]
#[doc(hidden)]
pub use ambition_load_presentation as load_presentation;
/// The versus match, prepared: roster, rules, plan and receipt. The kernel
/// activates it; a game stages and reads it from here.
#[doc(hidden)]
pub use ambition_match as versus_match;
#[cfg(feature = "ambition_menu")]
#[doc(hidden)]
pub use ambition_menu as menu;
#[doc(hidden)]
pub use ambition_mount as mount;
#[doc(hidden)]
pub use ambition_persistence as persistence;
#[doc(hidden)]
pub use ambition_platformer2d_actor as actors;
/// Residents' daily lives.
#[doc(hidden)]
pub use ambition_npc_lives as lives;
/// Actor construction planning: a room's placements and staged actors lowered
/// into one checked plan.
#[doc(hidden)]
pub use ambition_platformer2d_construction as construction;
#[doc(hidden)]
pub use ambition_platformer2d_core as engine_core;
#[doc(hidden)]
pub use ambition_platformer2d_host as host;
#[cfg(any(feature = "ldtk", feature = "static_map"))]
#[doc(hidden)]
pub use ambition_platformer2d_ldtk as ldtk_map;
/// Room publication: prepare a hidden candidate room, check its receipt, and
/// publish or refuse it as one operation.
#[doc(hidden)]
pub use ambition_platformer2d_publication as publication;
#[doc(hidden)]
pub use ambition_platformer2d_runtime as runtime;
#[doc(hidden)]
pub use ambition_resource_spec as resource_spec;

/// Procedural extensions: a game's own algorithms with their own rollback
/// state, run by the engine's extension host (fast-iteration I4) and, with
/// the `wasm_modules` feature, loaded from `.wasm` files so a module edit
/// does not rebuild the engine (I6/I7); with `script_modules`, a module's
/// code can be a `.rhai` source file, which needs no build at all.
///
/// [`sdk`] is what a module is written against. The rest is what a game or a
/// tool composes with: declaring modules, naming module files to load, and
/// reading what the host admitted.
pub mod extension {
    pub use ambition_platformer2d_world::creation::ObjectBehaviorLimits;
    pub use ambition_platformer2d_construction::runtime::{ActorCreationLimits, CreatedActor,
        RuntimeActor, RuntimeLink, create_actors};
    pub use ambition_extension_host::{
        AdmittedExtensions, BodyRecords, DeclaredModule, EntryRunner, ExtensionAppExt, ExtensionFaults,
        ExtensionHostPlugin, ExtensionSet, ExtensionProfile, EntryProfile, ObservationContext,
        ModuleBackend, ModuleCode, ModuleImplementation, ModuleSelections,
        SessionRecords, ViewRecords, ViewObservations,
    };
    pub use ambition_extension_host::{inspect, reload};
    pub use ambition_extension_sdk as sdk;
    pub use ambition_world_port as world;
    pub use ambition_combat_port as combat;
#[cfg(feature = "wasm_modules")]
    pub use ambition_extension_wasm::{LoadError, WasmModules, build_module_crate};
    pub use ambition_platformer2d_runtime::extension_composition::{
        EXTENSION_MODULES_SECTION, EXTENSION_MODULES_VAR, ExtensionGeneration, ExtensionModuleFiles,
    };
    #[cfg(any(feature = "wasm_modules", feature = "script_modules"))]
    pub use ambition_platformer2d_runtime::extension_composition::load_module_file;
    /// The module files looked at with the content they use: one candidate
    /// for a script and its content (`ambition_content::content_watch`).
    #[cfg(any(feature = "wasm_modules", feature = "script_modules"))]
    pub use ambition_platformer2d_runtime::extension_composition::{
        discard_paired_modules, forget_module_pair_refusal, look_at_module_files, module_pair_was_refused,
        propose_staged_modules, publish_paired_modules, stage_module_file_changes, ModuleFileChanges,
        ModuleFilesLookedWithContent,
    };
    pub use ambition_extension_host::linked_modules;
    /// The ports a `.rhai` module may name, by alias.
    #[cfg(feature = "script_modules")]
    pub use ambition_platformer2d_runtime::extension_composition::script_ports;
    /// A module the game ships as a script.
    #[cfg(feature = "script_modules")]
    pub use ambition_platformer2d_runtime::extension_composition::{
        add_shipped_script, prepare_platformer_script, add_prepared_script,
        LibraryLimits, LibrarySource, PreparedScript, RhaiModules,
    };
}
#[doc(hidden)]
pub use ambition_platformer2d_shared_tangle as platformer;
#[doc(hidden)]
pub use ambition_authored_logic as authored_logic;
/// The camera's live presentation state; its requests and tunings are `platformer::camera_ease`.
#[doc(hidden)]
pub use ambition_camera_presentation as camera_presentation;
#[cfg(feature = "ambition_portal2d")]
#[doc(hidden)]
pub use ambition_portal2d as portal;
#[cfg(feature = "ambition_portal2d_presentation")]
#[doc(hidden)]
pub use ambition_portal2d_presentation as portal_presentation;
pub mod projectiles {
    pub use ambition_projectile_combat::step_projectiles;
    pub use ambition_projectiles::*;
    pub use ambition_combat::projectile_spawn::{PendingProjectileEmissions, ProjectileEmission, ProjectileSpawnRequest, ProjectileStart, ProjectilePresentation, ProjectileWriter, materialize_projectiles_for_this_tick, materialize_projectiles_for_next_tick};
}
    #[cfg(feature = "relativity")]
    pub use ambition_relativity as relativity;
#[cfg(feature = "relativity")]
#[doc(hidden)]
pub use ambition_relativity2d as relativity2d;
#[cfg(feature = "ambition_render")]
#[doc(hidden)]
pub use ambition_render as render;
#[cfg(feature = "ambition_settings_menu")]
#[doc(hidden)]
pub use ambition_settings_menu as settings_menu;
#[doc(hidden)]
pub use ambition_sfx as sfx;
#[doc(hidden)]
pub use ambition_sim_view as sim_view;
#[doc(hidden)]
pub use ambition_sprite_sheet as sprite_sheet;
#[doc(hidden)]
pub use ambition_time as time;
#[cfg(feature = "ambition_touch_input")]
#[doc(hidden)]
pub use ambition_touch_input as touch_input;
#[doc(hidden)]
pub use ambition_ui_nav as ui_nav;
#[doc(hidden)]
pub use ambition_vfx as vfx;
/// The physical life of a touched collectible: `WorldItem`, its motion, and the
/// touch-collect pass.
///
/// ⭐ IT IS NOT UNDER [`actors`] ANY MORE, and the path change is the point.
/// `actors` IS the actor monolith, so a game importing
/// `actors::items::WorldItem` was naming the kernel for something the kernel no
/// longer owns (D33, 2026-09-02). `actors::items::pickup` still holds the
/// PRESSED pickup — a held weapon taken with `Attack` — which is a different
/// domain that stayed.
#[doc(hidden)]
pub use ambition_world_items as world_items;
/// Participants: local seats and the device/channel topology that feeds them.
///
/// This is a curated control-authority surface. A consumer should not need to
/// know that device discovery currently lives in `ambition_input`.
pub mod participant {
    pub use ambition_input::{
        ActiveUiCues, InputParticipant, SELECT_CONTEXT, SeatInputContexts, UiCue,
        participant::{ContextClaim, ParticipantContexts, context_priority},
    };
    pub use ambition_input::{
        GAMEPLAY_CONTEXT, InstalledActions, LocalChannelPlan, LocalDeviceOrder, LocalInputSource, LocalSeatTopology,
        ParticipantId, SemanticActionId,
    };
}

/// Items as simulation state, when the item capability is installed.
pub mod item {
    pub use ambition_entity_catalog::{PickupKind, placements::PickupSpec};
    pub use ambition_platformer2d_items::{
        construction::spawn_pickup,
        pickup::minted_horizon::{MintedItemBaseline, MintedItemDescription},
        pickups::{
            PickupCollect, PickupCollectLock, PickupFeature, PickupMagnetize,
            collect_ecs_pickups, magnetize_pickups, release_timed_pickup_locks,
        },
    };
    pub use ambition_world_items::{
        ItemMotionPlan, WorldItem, WorldItemPayload, collect_world_items, spawn_moving_world_item,
    };
    pub use ambition_platformer2d_shared_tangle::world_item_art::{WorldItemArtManifest, WorldItemSpriteRef};
    pub use ambition_characters::equipment::{
        EquipmentGrant, EquipmentRow, OnHit, ParamModifier, WornEquipment,
        apply_equipment_grants, resolved_ranged,
    };
    pub use ambition_held_items::{
        GroundItem, ItemCustody, ItemStruckBody, ItemWorldPos, SettledItem,
    };
    pub use ambition_items::{Inventory, Item, ItemGrantRequested, OwnedItems, shop};
}

/// User-facing gameplay settings, when persistence/settings support is installed.
pub mod settings {
    pub use ambition_persistence::settings::{
        ResolvedVisualQuality, VisualQualityBudget, VisualQualityProfile, video::CameraZoomPreset,
    };
    pub use ambition_persistence::settings::UserSettings;
}

/// Bodies: what a game queries, moves and transits.
///
/// A curated domain module, second of the set ADR 0031's decision 1 lists. It
/// exists because the two sentinel consumers had to reach into
/// `crate::engine_core` — an IMPLEMENTATION crate the facade mirrors — for
/// `transit_body`, `TransitVelocity` and `BodyClusterQueryData`, and into
/// `crate::platformer` for the marker and kinematics types you need to ask
/// "where is the player".
///
/// Closed list, like [`world`]. Adding a type to a mirrored crate does not
/// silently become public API.
pub mod actor {
    pub use ambition_characters::actor::BodyWalletShield;
    pub use ambition_characters::action_scheme::{ActorTechniques, derive_action_scheme, resolve_control_slots};
    pub use ambition_combat::empowerment::empowerment_of;
    pub use ambition_combat::extension::contact::ContactTouchers;
    pub use ambition_combat::moveset::MeleeSwingQuery;
    pub use ambition_platformer2d_actor::control::{
        BodyControlGate, ControlledBrainTick, possession::PossessionState,
    };
    pub use ambition_platformer2d_core::{BodyEffects, BodyRestarted, EffectSource, NumericAttribute, NumericOp};
    pub use ambition_damage::wallet_shield::WalletShieldRule;
    pub use ambition_damage::{BodyHitResolved, PlayerHitResolutionSet, WalletShieldSpent, healing::BodyHealRequested};
    pub use ambition_mount::Mountable;
    pub use ambition_platformer2d_actor::body::{
        BodyFrameOutput, BodyReset, UnstruckDefeats, apply_feature_hit_events,
        dormancy::{Dormant, wake_radius},
    };
    pub use ambition_platformer2d_actor::control::AcceptedControlReaders;
    pub use ambition_platformer2d_core::{
        AbilityGrant, BodyBaseSize, BodyForms, BodyModeState, BodyRestartLatch,
        PoseHold, PoseOwnedExternally, claim_pose_hold, claim_pose_hold_on, release_pose_hold,
    };
    pub use ambition_combat::actor_tuning::ContactThreatWithdrawn;
    pub use ambition_combat::body_landmarks::{LandmarkPose, rig_landmark, rig_point_in_world};
    pub use ambition_combat::body_rig::{BodyRig, BodyRigPose};
    pub use ambition_combat::components::{
        ActorDisposition, ActorRenderSize, ActorSpriteOffset, CenteredAabb, DamageableVolumes,
        EncounterMob, FeatureId, RangedRefire,
    };
    pub use ambition_combat::death_rules::{
        ActorDiedMessage, DeathCause, DeathInterlude, DeathRules, LevelReset, OutOfPlay,
    };
    pub use ambition_combat::dormancy_rule::DormancyRule;
    pub use ambition_combat::empowerment::{
        Empowered, EmpowermentExpiry, EmpowermentLifecyclePlugin, apply_contact_harm,
    };
    pub use ambition_combat::extension::status::BodyStatuses;
    pub use ambition_combat::hand::reconcile_effective_repertoire;
    pub use ambition_combat::hurtbox_resolution::{
        BodyPoseClock, Gait, HurtboxSelection, ResolvedHurtboxes,
    };
    pub use ambition_combat::moveset::{RANGED_VERB, build_actor_moveset};
    pub use ambition_combat::transform_beat::{
        TransformBeat, TransformBeatPolicy, TransformBeatRequested,
    };
    pub use ambition_combat::wear::wear_look_with_beat;
    pub use ambition_platformer2d_shared_tangle::markers::{ControlledSubject, PlayerEntity};
    pub use ambition_platformer2d_shared_tangle::body::{AncillaryMovementBundle, SpawnBaseline};
    pub use ambition_platformer2d_shared_tangle::body::pose::BodyPoseAdmission;
    pub use ambition_characters::actor::{
        BodyAnimFacts, Invulnerability, Landmark, RecharacterizeBody, WornSkin,
    };
    pub use ambition_characters::actor::body_rig::{HAND_FAR, HAND_NEAR, HEAD};
    pub use ambition_characters::actor::limb::Limb;
    pub use ambition_characters::actor::control::{ActorControlFrame, ActorFireRequest};
    pub use ambition_characters::control::ActorControl;
    pub use ambition_characters::action_scheme::{
        DrivenTechniques, ResolvedTechniqueEdges, declare_native_technique_route,
    };

    pub use ambition_characters::actor::BodyRigAdmission;
    /// The main game's Mana declaration — the name a reader asks a bank for.
    pub use ambition_entity_catalog::mana;
    /// What a body holds: its declared resources, read by name.
    pub use ambition_platformer2d_core::resources::{ActorResources, ResourceLevel};
    /// WHICH gameplay session owns the world right now. A resource that names an
    /// earlier scope is a leftover, and reading one is how a retired match's
    /// verdict gets applied to the match that replaced it.
    pub use ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope;
    /// The lifecycle marker every feature-spawned sim entity carries.
    pub use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
    /// Who the body is.
    pub use ambition_platformer2d_shared_tangle::markers::PrimaryPlayer;
    /// The query filter for "the body this player already has", which a game
    /// needs to re-dress it — see `CharacterForm` and the seating contract.
    pub use ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly;

    /// Which seat of the match a body is.
    ///
    /// The answer to "who is player two?", and the only correct one — the
    /// engine's own docs say every other way to identify a fighter is a guess:
    /// a brain slot misses the CPU seat, the worn character id collides in a
    /// mirror match, and entity order is not an order.
    ///
    /// `RollbackSession::participants()` reports the count a composition DECLARED; the run
    /// declared 1, 2 and 4 through the public builder and got one body every time, and no
    /// consumer could see the difference. Seats come from DEVICES — a composition with two
    /// gamepads seats two — so a consumer needs this to check that the match it asked for is
    /// the match it got.
    ///
    /// the input half is CLOSED :
    /// `crate::sim::drive_slot_frame` drives any seat, beside
    /// `drive_control_frame` naming the primary. The seam had existed in
    /// `ambition_platformer2d_runtime` since and was simply never re-exported — so
    /// the finding described the FACADE, not the engine, which is the more
    /// embarrassing of the two and the harder one to notice.
    pub use ambition_match::MatchSeat;

    /// Declaring a MATCH: who is in it, who drives them, and what it costs to
    /// lose.
    ///
    /// That is the leak `minimal-game-names-only-the-public-sdk` exists to catch, and the only
    /// reason it went uncaught is that no consumer had ever declared a match: the shipped versus
    /// stage lives in `ambition_app`, which is allowed to name anything.
    ///
    /// A second consumer is the only instrument that finds this class, which is
    /// the entire argument for keeping one.
    pub use ambition_match::{
        ControlAuthority, ControllerBinding, MatchParticipant, MatchParticipantRoster,
        MatchPreparationProblems, PreparedMatch, RosterProblem, RosterSeating,
    };

    /// What a human seat is playing ON, and the map from those sources to
    /// the dense channels a rollback session opens.
    ///
    /// Re-exported beside the roster because a composition that names
    /// `ControllerBinding::Human` cannot say who is holding what without it.
    pub use ambition_input::{LocalChannelPlan, LocalInputSource};

    /// The stocks economy: the count on a body, the fact that it is out, and
    /// the two messages a ruleset acts on.
    ///
    /// The engine owns the COUNT — spend one, decide whether it was the last,
    /// clear the meter of a fighter coming back. It refuses to place the body or
    /// to say what a match ending means, because those need a stage and a
    /// scoreboard. These are the seam between the two halves.
    pub use ambition_combat::components::FighterStocks;
    pub use ambition_combat::stocks::{
        BodyKnockedOut, FighterEliminated, FighterRespawnDue, FighterRespawnsDue,
        FighterStockSpent, MatchVerdict, PendingRespawn, RespawnGrace, RespawnGraceTicked,
        StocksMatchDecided,
    };

    /// How a body came to exist — ADR 0030's construction provenance.
    pub use ambition_platformer2d_construction::ActorConstructionRegistry;

    pub use ambition_characters::actor::{BodyCombat, BodyHealth, BodyWallet, Health};
    /// THE MOVES THE BODY WEARS, with the verbs of the game it is in. A seat
    /// on a platform-fighter stage wears its fighter's verbs; the prepared
    /// character has those of its home game. A driver that asks which move a
    /// press should become reads the body.
    pub use ambition_combat::moveset::ActorMoveset;
    /// WHICH MOVE THE BODY IS PLAYING, and where in it. Read by any driver that
    /// has to know whether the press it made became the move it asked for.
    pub use ambition_combat::moveset::MovePlayback;
    /// WHAT THE BODY IS RIDING, when it is riding something. An observer that
    /// cannot see this reports a mounted body's own locomotion as if it were
    /// driving.
    pub use ambition_mount::RidingOn;
    pub use ambition_platformer2d_core::BodyClusterQueryData;
    /// ⭐ WHETHER THE BODY IS STANDING ON SOMETHING — the companion to
    /// [`BodyFlightState`], and a question every observer of a body asks.
    ///
    /// ⛔ ADDED 2026-08-29 BECAUSE A CUSTOMER HAD TO SPELL A CRATE PATH FOR IT.
    /// `ambition_sim_harness` moved its move-exercise machinery in and the
    /// `sim-harness-names-only-the-public-sdk` contract went red on
    /// `engine_core`, `combat` and `mount` — and that contract's own reason says
    /// what to do about it: *"if it needs crate-shaped facade paths, those are
    /// SDK gaps."* These three rows are those gaps, closed rather than waived.
    pub use ambition_platformer2d_core::BodyGroundState;
    pub use ambition_platformer2d_core::BodyKinematics;
    /// Diagnostic counters beside a body (time since restart, restart count).
    pub use ambition_platformer2d_core::BodyLifeStats;
    /// Canonical fallback body size for a body not yet materialized.
    pub use ambition_platformer2d_core::default_player_body_size as default_body_size;
    /// Where the body is, and how it moves.
    pub use ambition_platformer2d_core::movement::{TransitVelocity, transit_body};
    pub use ambition_platformer2d_core::{BodyFlightState, BodyMode, BodyMotionFacts};
    /// Which way the body's gravity pulls, as a frame its accelerations are read in.
    pub use ambition_platformer2d_core::AccelerationFrame;
    /// Whether the body is guarding.
    pub use ambition_platformer2d_core::BodyShieldState;
    /// The body that holds this one in a grab or a capture.
    pub use ambition_combat::capture::CapturedBy;
    /// The body-local safe-position state used by reset/hazard observers.
    ///
    /// The implementation type still carries its historical player-centric name;
    /// the SDK does not.
    pub use ambition_platformer2d_shared_tangle::safe_position::PlayerSafetyState as BodySafetyState;
    /// WHOSE SHOT THIS IS. The other half of the same question `RidingOn`
    /// answers for a mount: a projectile is somebody's, and an observer that
    /// cannot follow the link credits a stage hazard to a fighter.
    ///
    /// ⛔ GATED, because `ambition_projectiles` is OPTIONAL. An ungated `pub
    /// use` compiles inside the workspace, where the default feature set is on,
    /// and fails for a consumer who took a narrower one — the exact shape the
    /// external-consumer fixture exists to catch.
    pub use ambition_projectiles::ProjectileOwner;
    /// ⭐⭐ WHAT THE GAME INTENDS TO DRAW FOR THIS BODY, and it needs no renderer.
    ///
    /// The semantic pose row, the requested clip, and the presentation facts
    /// derived from them — a pure function of sim state, rebuilt every tick and
    /// declared rollback-DERIVED, so a `NoWindow` composition publishes it
    /// exactly as a windowed one does.
    ///
    /// ⛔ IT IS PUBLISHED ONLY FOR A BODY THAT ASKS. See
    /// `lifecycle::PosedBody` — the marker every granted character body
    /// receives. Before 2026-08-29 the gate was `PlayerVisual`, which only the
    /// exploration player's avatar ever gets, so no match fighter had one and a
    /// headless tool had to reconstruct the frame cursor from sprite sheets.
    pub use ambition_sim_view::{BodyPoseView, ClipRequest};
    /// The 56 semantic body states a pose row can be.
    pub use ambition_sprite_sheet::character::CharacterAnim;

    /// Boss spawn policy belongs to actor construction at the SDK boundary even
    /// though its implementation is split between the catalog and encounter crates.
    pub use ambition_boss_encounter::BossOverrides;
    pub use ambition_entity_catalog::placements::BossBrain;

    pub use ambition_characters::actor::ActorFaction;
    /// What a game spawns and configures.
    pub use ambition_combat::actor_tuning::ActorConfig;
    /// The policy a spawned body's autonomous driver plays it by.
    pub use ambition_combat::actor_tuning::ActorPolicy;
    /// Who a spawned body is: its stable id and display name.
    pub use ambition_combat::components::ActorIdentity;
    pub use ambition_platformer2d_actor_spawn::{EncounterMobSeed, SpawnActorKind, SpawnActorRequest, spawn_encounter_mob_into};
    /// ⛔ NAMED FROM `_core`, NOT THROUGH THE ACTOR CRATE. `MotionModel` is the
    /// movement kernel's own type; the monolith re-exported it twice
    /// (`features` → `body::actors::motion` → `_core`), so 125 call
    /// sites read as coupling to the actor crate for a type it does not own —
    /// and `damage_apply` spelled the SAME type both ways in one file. A curated
    /// SDK alias is fine; a domain crate laundering a foundation type is not.
    pub use ambition_platformer2d_core::movement::MotionModel;

    /// What a room stages when it opens.
    pub use ambition_platformer2d_publication::construction::RoomContentStagingRegistry;

    /// What a body can reach for.
    ///
    /// A capability MASK, not a promise of combat: an actor with an empty
    /// ability set is an ordinary actor, and a game should be able to check
    /// that its cast is not secretly armed.
    pub use ambition_platformer2d_core::abilities::AbilitySet;

    /// The body's INTRINSIC kit as authored, and the EFFECTIVE set the movement
    /// kernel reads. `effective = base ∩ session_mask`, so a game checking what
    /// its cast can actually do wants the base.
    pub use ambition_platformer2d_core::body_clusters::{AbilityBase, BodyAbilities};
}

/// Characters: the cast, its art, and what it can do.
///
/// The fourth curated domain module, and the one that absorbs the largest remaining spread.
///
/// Closed list.
pub mod character {
    pub use ambition_characters::brain::ChargesProjectiles;
    pub use ambition_characters::{load_demand::CharacterLoadDemand, session_cast::session_cast};
    pub use ambition_platformer2d_assets::materialization::CharacterLoadOutcome;
    pub use ambition_sprite_sheet::character::sheets::record_for_sheet_key;
    pub use ambition_sprite_sheet::baked_sheet_rons::current as current_sprites;
    pub use ambition_character_sprites::posed_body_geometry;
    pub use ambition_platformer2d_assets::character_sprites::sheet_for_character_id_in;
    pub use ambition_entity_catalog::{action_scheme, placements::PlacementSchema};
    /// Who holds a body's control: a cutscene, a move, a status.
    pub use ambition_characters::control::{
        ControlHold, ControlHolds, claim_control_hold, release_control_hold,
    };
    pub use ambition_characters::actor::character_catalog::{
        CharacterCatalogDefaults, PosedBodyScale,
    };
    #[cfg(feature = "content_pack")]
    pub use ambition_characters::actor::character_catalog::lowered_catalog;
    pub use ambition_characters::actor::definition::BodySource;
    pub use ambition_characters::brain::action_set::IdentityKit;
    pub use ambition_characters::prepared::{
        PreparedCharacterDefinition, SessionCast, close_preparation_barrier, stage_authored_character,
    };
    pub use ambition_characters::control::brain_binding::{
        validate_brain_override, AuthoredBrainContext, AutonomousDefault, AutonomousSource,
        BrainBinding, BrainBuildContext, BrainBuildError, PresetSource,
    };
    pub use ambition_platformer2d_actor_spawn::brain_builders::catalog::{
        build_default_brain, build_brain_from_preset, brain_from_preset, resolve_initial_brain,
    };

    /// The cast, as authored content.
    pub use ambition_characters::actor::character_catalog::{
        CharacterCatalog, CharacterCatalogFragment, parse_catalog,
    };
    pub use ambition_characters::prepared::CharacterCatalogAppExt;
    /// What providers have authored, for a game that wants to inspect its own
    /// content before a session exists.
    pub use ambition_platformer2d_provider::PlatformerAuthoredCatalogRegistry;

    /// Declaring a character in Rust, for the cases ADR 0032 keeps in Rust:
    /// tests, procedural generation, unrepresentable schemas, and a cast whose
    /// behavior is supplied by host code as a deliberate authoring choice.
    pub use ambition_characters::actor::definition::{CharacterDefinition, Lineage, Vitals};
    pub use ambition_characters::actor::{CharacterLocomotion, ContactDamage, Empowerment, CharacterForm};
    /// Controller policy and locomotion vocabulary used by Rust-authored characters.
    ///
    /// These are CHARACTER-AUTHORING values, not runtime implementation types: a
    /// third-party game must be able to state how its own autonomous character
    /// moves and decides without importing the engine's internal crates.
    pub use ambition_characters::brain::{BrainProfile, CharacterBrainTemplate, MoveStyleSpec};
    pub use ambition_platformer2d_assets::materialization::CharacterDefinitionAppExt;

    /// What a character can do, and how it decides.
    pub use ambition_characters::brain::ActionSet;
    /// The pieces a match needs to author a fighter's kit — see
    /// `MatchParticipant::action_set`.
    pub use ambition_characters::brain::action_set::{
        MeleeActionSpec, RangedActionSpec, SwipeSpec,
    };
    /// The held items of the process, which a ground item, a character's row
    /// and a move's `equips` name.
    pub use ambition_characters::held_items::{held_items, HeldItemCatalog, HeldItems};
    pub use ambition_entity_catalog::placements::CharacterBrain;

    /// WHICH character a placement is, and it is authoring vocabulary rather than a mirror
    /// of our crate list.
    pub use ambition_entity_catalog::CharacterId;

    pub use ambition_characters::actor::character_catalog::CharacterPortraitRef;
    /// What a provider REGISTERED, so a screen can ask what a character
    /// declared rather than only what a catalog derived.
    pub use ambition_characters::prepared::PreparedCharacterRegistry;
    /// The sheet tier every character is realized at: the user's setting, and
    /// nothing else — no room, view or distance may lower it (Jon, 2026-09-02).
    pub use ambition_platformer2d_assets::character_sprites::character_sprite_tier;
    pub use ambition_platformer2d_assets::character_sprites::portrait_for_declared_character;
    pub use ambition_platformer2d_assets::character_sprites::sheet_for_prepared_character;
    /// What a character looks like, and whether its art has arrived.
    pub use ambition_platformer2d_assets::materialization::CharacterLoadStates;
    pub use ambition_platformer2d_assets::materialization::registered_portrait_target;
    pub use ambition_sprite_sheet::AuthoredSheetAppExt;
    pub use ambition_sprite_sheet::character::{
        CharacterAnimator, CharacterSheetState, PinnedRow, SheetTuning, SpritePosedBody,
        try_load_spec_for_target,
    };
    pub use ambition_sprite_sheet::character::catalog_join::sheet_for_character_id_from_data;
    pub use ambition_sprite_sheet::character::rigged::{
        ComposedBodyDemand, ComposedBodyDemandSet, FrameInSprite,
    };
    pub use ambition_sprite_sheet::shared_baked_sheet_registry;
    #[cfg(feature = "test-support")]
    pub use ambition_sprite_sheet::test_support::shared_sprites;
    pub use ambition_sprite_sheet::character::sheets::AuthoredSheets;
    /// The admitted sprite metadata for this App.
    pub use ambition_sprite_sheet::SpriteContent;
    pub use ambition_sprite_sheet::PortraitSheetRegistry;
}

/// The simulation schedule a game joins its own systems to.
pub mod sim {
    pub use ambition_input::MenuControlFrame;
    pub use ambition_platformer2d_runtime::{despawn_departed_mode_entities, in_mode, install_mode_owner};
    pub use ambition_platformer2d_runtime::{
        gravity::GravitySet, ModeOwnersSpawned, RulesScopeSet, ScopedSystemsAppExt,
        in_rules_scope, install_mode_owner_with,
    };
    pub use ambition_input::{DeclareGameControls, GameControls, InputSet, verbs};
    pub use ambition_platformer2d_core::{ControlFrameLatch, a_message_waits};
    pub use ambition_platformer2d_core::snapshot::PortableHasher;
    pub use ambition_combat::{
        ActorStimulus, AdmittedReplays, GameplayBanner, HitMode, HitSource, HitTarget,
        RestoreConsequenceSet, RestoreConsequences, RoomReplayAdmitted, RoomResetReason,
        SetFlagsRequested,
    };
    pub use ambition_combat::impact_hitstop::ImpactHitstop;
    pub use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
    pub use ambition_platformer2d_shared_tangle::sim_selection::in_deterministic_order;
    pub use ambition_platformer2d_shared_tangle::world_log::world_event;
    pub use ambition_combat::events::HitEvent;
    pub use ambition_platformer2d_shared_tangle::schedule::{CombatSet, PlayerInputSet, WorldPrepSet};
    /// The numbers of the game's feel, as the rules of a room give them.
    pub use ambition_combat::feel::{FeelTuning, Feels};
    /// The dev-only physics overrides a sandbox host may install.
    pub use ambition_platformer2d_shared_tangle::physics::PhysicsSandboxSettings;
    pub use ambition_platformer2d_shared_tangle::schedule::{
        BossSteerSlot, FeatureWorldOverlayContributions, GameMode, GameplayGated,
        Platformer2dSimulationPhase, PresentationSetupSet, SimSchedule, SimScheduleExt,
        SimulationSetupSet, WorldItemSet,
    };

    /// How device/screen/body axes are interpreted by scripted or participant input.
    pub use ambition_platformer2d_core::InputFrameMode;
    /// The deterministic per-tick input artifact used by replay and harnesses.
    pub use ambition_platformer2d_core::InputStream;
    /// WHICH TICK IT IS. The absolute fixed-step counter every recorded artifact
    /// names itself by — a screenshot, a take, a trace row.
    ///
    /// ⛔ ADDED 2026-08-29 for the same reason as the `actor` rows above: a
    /// supported customer had to spell `runtime::SimTick`, and a crate-shaped
    /// path in the SDK's own customers is an SDK gap rather than a waiver.
    pub use ambition_platformer2d_runtime::SimTick;
    /// Simulation time. Not wall time — a game reads the clock the sim advances.
    pub use ambition_time::{PresentationTime, WorldTime};

    /// One frame of input, and the one seam that delivers it.
    pub use ambition_input::AttackStrengthHint;
    pub use ambition_platformer2d_core::{ActivityPress, ControlButton, ControlButtons, ControlFrame};
    pub use ambition_platformer2d_core::party_controls::{PartyControlPreference, PartyTravelMode};
    #[cfg(feature = "rollback")]
    pub use ambition_platformer2d_rollback_ggrs::drive_control_frame;
    #[cfg(not(feature = "rollback"))]
    pub use ambition_platformer2d_runtime::input_drive::drive_control_frame;

    /// Who owns the clock — the companion to driving input, and on this surface
    /// for the same reason.
    ///
    /// ⭐⭐ A DRIVER THAT WRITES INPUT ALSO DECIDES WHEN TIME PASSES. These lived
    /// on `app` and `ambition_sim_harness` reached across to them, which the
    /// `sim-harness-names-only-the-public-sdk` contract caught — and its own note
    /// says why that is the right answer rather than a nuisance: *"If it needs
    /// crate-shaped facade paths, those are SDK gaps."* Stepping a simulation is
    /// not app-assembly trivia; it is the other half of the seam beside
    /// `drive_control_frame`.
    pub use crate::app::{enable_manual_stepping, manual_step_period};

    /// Drive input to ANY seat, and the half blind run 7's finding (g)
    /// recorded as missing.
    ///
    /// That is a worse shape than a missing feature: the capability was built, tested, and
    /// unreachable, and the finding it produced described the facade rather than the code.
    ///
    /// A driver that needs two independent streams — couch versus, a character
    /// select where four people press their own buttons, a two-peer replay —
    /// writes every seat through this. [`drive_control_frame`] is the same road
    /// with the primary slot filled in, kept because naming the primary seat is
    /// the common case.
    ///
    /// Under a latching host it folds into that seat's latch, so a sub-tick press
    /// survives exactly as the primary seat's does; without one it writes the
    /// pending seat input directly, which is what a headless or replay driver
    /// wants.
    pub use ambition_characters::control::PlayerSlot;

    /// EACH SEAT'S CONTROL-FRAME INTERPRETATION POLICY, resolved at input capture.
    ///
    /// Exported beside [`PlayerSlot`] for the reason its own doc gives: this is
    /// what deterministic simulation reads instead of `UserSettings`, so a
    /// headless or replay driver that stands in for input capture has to be able
    /// to publish into it. `ambition_sim_harness` is exactly that driver.
    pub use ambition_characters::control::SeatControlFrameModes;
    /// The pair of frame-mode policies a seat's row holds — exported with the
    /// table, because a caller that can publish a row needs the value type.
    pub use ambition_platformer2d_core::ControlFrameModes;

    /// WHO DRIVES THIS BODY. A body wearing one is steered by that seat's
    /// `SlotControls` frame; a body without one is left to its own `Brain`.
    ///
    /// Exported beside [`PlayerSlot`] because a composition that seats a second
    /// local participant has to say which body that seat holds, and the seat
    /// number alone cannot say it. Possession is the only thing that MOVES one
    /// at runtime; a spawn site authoring one is stating a seat, not competing
    /// with that reconcile.
    pub use ambition_characters::control::DrivingParticipant;

    /// EVERY SEAT'S RAW FRAME, before any shaping stage has run — the table
    /// a stage that refines input writes into.
    ///
    /// ⛔ **the global `ControlFrame` is NOT that table any more.** It was, and
    /// because it was one resource it could only ever be one seat's: a gesture,
    /// a portal warp or a scripted substitution applied to the primary and to
    /// nobody else, which is why player two could not fast-fall (D175). A stage
    /// that shapes input names the seat it shapes now.
    pub use ambition_characters::control::SeatRawFrames;

    /// WHAT EACH SEAT ACTUALLY RECEIVED — the committed frame every body
    /// reads through its `DrivingParticipant(slot)`.
    ///
    /// the read side of [`SeatRawFrames`]: that table is what the local device
    /// proposed and this is what the simulation agreed to, which under a
    /// rollback host are different frames on a resimulated tick.
    pub use ambition_characters::control::SlotControls;

    /// THE FRAME→TICK LATCH, one row per seat. A tap that opens and closes
    /// between two ticks folds in here and drains on the tick, so a fixed-tick
    /// or rollback host never swallows it.
    pub use ambition_characters::control::SlotControlLatches;
    #[cfg(feature = "rollback")]
    pub use ambition_platformer2d_rollback_ggrs::drive_slot_frame;
    #[cfg(not(feature = "rollback"))]
    pub use ambition_platformer2d_runtime::input_drive::drive_slot_frame;
}

/// What is drawn, as a game observes it.
///
/// Deliberately thin. A consumer reads the presented world; it does not own the
/// render path.
/// OFFSCREEN CAPTURE — photograph what the renderer drew, with no window.
///
/// ⭐ A SUPPORTED SURFACE, NOT AN INTERNAL ONE. Developer tools (the moveset
/// renderer, room capture, visual regression) are real customers, and they were
/// reaching `render::capture::…` — a crate-shaped path. `VisibleRenderMode::
/// OffscreenGpu` creates no window and disables winit, so this needs an adapter
/// that can render to a texture and neither a physical GPU nor an X server.
///
/// ⛔ BEHIND `capture`, DEFAULT-OFF, for the reason every instrument here is:
/// a game that never takes a screenshot must not link the machinery.
#[cfg(feature = "capture")]
pub mod capture {
    pub use ambition_render::capture::{
        CaptureAdopted, CaptureProgress, CaptureSettings, CaptureTarget,
        install_capture_cameras, CaptureCameraSet, finish_after_capture, request_capture,
        setup_capture_target, name_capture_quality_profile,
    };
}

pub mod view {
    #[cfg(feature = "ambition_render")]
    pub use ambition_render::rendering::painted_tiles::PaintedMesh;
    pub use ambition_platformer2d_shared_tangle::gameplay_presentation::{HudFigure, HudReadouts};
    #[cfg(feature = "ambition_portal2d_presentation")]
    pub use ambition_portal2d_presentation::{PortalViewConeConfig, PortalViewConeMode};
    #[cfg(feature = "ambition_render")]
    pub use ambition_render::rendering::{PlayerSpriteCharacter, control_legend::ControlLegend};
    #[cfg(feature = "ambition_menu")]
    pub use ambition_menu::{
        MenuActionActivated, MenuInteraction, MenuColor, MenuControlKind, MenuFocusKey,
        MenuPageModel, MenuRect, MenuTextAlign, render::bevy_ui::{
            BevyUiMenuInteractionSet, BevyUiMenuPageBodies, BevyUiMenuView, MenuFont, MenuWindow,
            install_bevy_ui_menu_actions, spawn_bevy_ui_menu_with_font,
        },
    };
    pub use ambition_camera_presentation::CameraEaseState;
    pub use ambition_sim_view::{camera_policy::CameraPolicyState, camera_snapshot::CameraSnapshot2d};
    pub use ambition_platformer2d_core::config::{WORLD_Z_BLOCK, WORLD_Z_PLAYER};
    pub use ambition_platformer2d_core::config::world_to_bevy;
    pub use ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot;
    pub use ambition_platformer2d_shared_tangle::camera_layers::{MainCamera, MainCameraEntity};
    pub use ambition_sprite_sheet::game_assets::{GameAssetConfig, ParallaxTheme};
    #[cfg(feature = "ambition_render")]
    pub use ambition_render::{
        fx::ParticleVisual,
        hud::OVERLAY_ANCHOR,
        rendering::{
            ActorOverlaySet, BlockVisual, BodyFrameGeometry, BodyImage, BodyImageReader,
            BodyOwnedDrawableSync, BodySpritesPlaced, BodySurfaceOverlay, EntityArt, FeatureVisual,
            PlayerVisual, PreparedSpriteFrame, PropClip, PropVisual, SpriteVisualSync,
            StaticWorldLabel, WorldLabel, WorldLabelFamily, WorldLabelLayoutInstalled,
            WorldLabelStyle, BODY_DEPTH_BAND,
            actors::rigged::{
                PartSetDraws, PartSetRequest, PlacedPart, RiggedDriveSet, RiggedPresentedBy,
                ask_for_parts, forget_parts,
            },
            planar_mesh::{PlanarUnitQuad, PreparedPlanarMesh, install_planar_material},
            projectile_visuals::ProjectileVisual,
            room_transition_cover::RoomTransitionCover,
            terrain_skin::RoomTerrain,
        },
        void_field::{VoidAura, VoidFieldPlugin, VoidWard},
    };
    #[cfg(feature = "card_view")]
    pub use ambition_render::rendering::card_view::{CardMaterialSource, install_card_mesh_material};
    pub use ambition_sim_view::{
        ControlPrompt, FrameViewSync, PlayerHudFacts, PoseGeometry, the_only_view,
        camera_snapshot::{CameraScreenFraming, CameraViewport, local_view_facts},
        local_view::{LocalView, LocalViewId, ViewSubject},
    };

    pub use ambition_platformer2d_shared_tangle::lifecycle::RoomVisual;

    /// The decoded art the presentation draws from.
    pub use ambition_sprite_sheet::game_assets::GameAssets;

    /// Which sprite an authored entity draws as.
    ///
    /// ⭐ HERE AS WELL AS IN `content`, because the two answer different
    /// questions and only one of them is gated. `content::EntitySprite` is the
    /// CONTENT-PACK surface and lives behind `feature = "content_pack"`; a
    /// consumer that merely wants to read what an entity draws as should not
    /// have to enable a content COMPILER to do it. Found when
    /// `cargo check -p ambition_demo_mary_o_app --features capture --all-targets`
    /// failed on `unresolved import ambition_platformer2d::content` — the
    /// `capture` feature does not imply `content_pack`, and the test only wanted
    /// this one type.
    pub use ambition_sprite_sheet::game_assets::EntitySprite;

    /// Where the art comes from: every asset path/source policy the
    /// presentation reads.
    pub use ambition_asset_manager::platformer_assets::{Platformer2dAssetCatalog, ids};

    /// The marker on a generated background layer.
    ///
    /// Exported so a consumer can ask whether its backdrop is DRAWN and whether
    /// it MOVES — two questions `fixtures/external_consumer` now asks, and could
    /// not ask at all while the component sat behind a private module. Its first
    /// facade path was a raw renderer-crate mirror; `outlander-names-only-the-public-sdk`
    /// caught that immediately: a third
    /// party reaching through the facade into an implementation module is the
    /// leak ADR 0031 exists to close, and "the test needed it" is how those get
    /// made.
    #[cfg(feature = "ambition_render")]
    pub use ambition_render::rendering::{ParallaxLayerVisual, ParallaxPanel};
}

/// Rollback, as a supported session mode.
///
/// The six properties ADR 0031 required before this could be a promise, and a
/// test for each — see the module docs.
#[cfg(feature = "rollback")]
pub mod rollback;

/// The authored world: rooms, geometry, placements, collision.
///
/// A CURATED MODULE, not a crate mirror — and the difference is the whole
/// point of ADR 0031. `pub use ambition_platformer2d_world as world` made the compatibility
/// surface change whenever the crate did: a new submodule became public API by
/// existing. This list is CLOSED, so adding one to `ambition_platformer2d_world` is an
/// internal change until somebody adds it here on purpose.
///
/// `ron_room` is deliberately absent. It is an authoring backend, nothing
/// outside the engine reaches for it, and the mirror was publishing it anyway.
///
/// TODO(compat-remove): replace the remaining implementation-shaped crate mirrors
/// with intentional domain API surfaces, then remove the mirrors.
pub mod world {
    pub use ambition_entity_catalog::{
        placements::{ChestSpec, InteractableSpec, InteractionKindSpec, PickupSpec, PlacementSchema},
        PickupKind,
    };
    pub use ambition_platformer2d_core::Aabb;
    pub use ambition_platformer2d_runtime::panels::open_panel;
    #[cfg(feature = "ambition_portal2d")]
    pub use ambition_portal2d::{
        PlacedPortal, PortalBodyTransited, PortalChannel, PortalChannelColor, PortalHost,
    };
    pub use ambition_cutscene::{ActiveCutscene, CutsceneBeat, CutsceneScript, CutsceneTriggerQueue};
    #[cfg(feature = "content_pack")]
    pub use ambition_cutscene::content_schema::lowered_cutscenes;
    pub use ambition_platformer2d_provider::{WorldRefusal, WorldReloadSource, declare_world_reload_source};
    #[cfg(any(feature = "ldtk", feature = "static_map"))]
    pub use ambition_platformer2d_ldtk::{
        LdtkEntityConverter, LdtkEntityCtx, LdtkProject, LdtkVocabulary, RoomEmission, field_string,
    };
    #[cfg(feature = "content_pack")]
    pub use ambition_combat::room_rules::{RoomRules, lowered_room_rules};
    pub use ambition_platformer2d_shared_tangle::frame_env::CarriedAcceleration;
    pub use ambition_platformer2d_shared_tangle::block_nudge::BlockStruck;
    pub use ambition_platformer2d_core::RoomGeometry;
    pub use ambition_platformer2d_world::rooms::RoomSet;
    pub use ambition_platformer2d_world::{area_cards, cabins, game_look, governing_rules, looks, panels, portal_rules, scoped_rules, ui_theme};
    /// A room's damaging volumes, as simulation state.
    pub use ambition_combat::hazard_runtime::HazardFeature;
    /// Cosmetic debris (the `secondary_motion` and `physics_debris`
    /// capabilities).
    #[cfg(feature = "secondary_motion")]
    pub use ambition_platformer2d_physics_debris as physics;
    pub use ambition_platformer2d_runtime::world_facts as facts;
    /// The derived solids/hazards a room contributes on top of its authored base.
    /// Named here for the same reason `ResolvedMotionFrame` is: it is a world
    /// fact, and reaching it through the actor crate is how a census mistakes it
    /// for that crate's coupling.
    pub use ambition_platformer2d_shared_tangle::feature_overlay::{
        FeatureEcsWorldOverlay, GatePass, RoomOverlays,
    };
    /// The per-tick motion environment a body is stepped in. Named here rather
    /// than through the actor crate: it is a world-physics fact, and routing it
    /// through a domain crate's re-export is how a census mistakes it for that
    /// domain's coupling.
    pub use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
    /// The authored/base gravity and its resolved live field.
    pub use ambition_platformer2d_shared_tangle::gravity::{
        AmbientGravityRequest, BaseGravity, GravityField, GravityZone,
        TemporaryZone,
        gravity_dir_or_default,
    };
    /// Everything needed to author a room, in one import.
    pub use ambition_platformer2d_world::prelude;

    pub use ambition_platformer2d_world::{
        authored_room_commands, collision, debug_label, gated_lock_walls, mechanism_doors, navigation, placements, platforms,
        object_templates, rest_points, rooms, world_manifest,
    };
}
// Re-exported so a game can name bevy TYPES through `crate::bevy::…`. NOTE:
// this does NOT let a crate `#[derive(Component)]`/`#[derive(Resource)]` through
// the umbrella alone — bevy's derive macros resolve `::bevy_ecs` via the
// CONSUMER's own Cargo.toml (`BevyManifest`), which a re-export does not satisfy.
// A content crate that defines its own components/resources must ALSO list `bevy`
// in its manifest (one line, version pinned by the workspace). See
// docs/planning/demos/README.md.
pub use bevy;

/// Check that the host omits only capabilities that its rooms do not use.
#[cfg(feature = "test-support")]
pub fn assert_host_omits_only_unused(app: bevy::app::App, profile: runtime::profile::EngineProfile, mode: &str) {
    use platformer::capability::UsedCapabilities;
    use runtime::profile::CapabilityComposition as _;
    use world::scoped_rules::{ActiveRoom, DeclaredRules};

    assert!(!profile.omits.is_empty(), "the {} profile omits nothing", profile.name);
    let used = app.world().resource::<DeclaredRules<UsedCapabilities>>()
        .governing(ActiveRoom::live(Some(mode)))
        .expect("the mode declares its capabilities");
    for capability in profile.omits {
        assert!(!used.uses(*capability), "{} omits {} which {mode} uses", profile.name, capability.name());
        assert!(!capability.is_installed(&app), "the host installed the omitted {}", capability.name());
    }
}


/// What an OBSERVER reads: authoritative combat geometry, stable identity, and
/// the geometric vocabulary both are expressed in.
///
/// ⭐⭐ THE SAME REASON `causal` IS HERE. An agent should be able to inspect what
/// combat did — where a body can be struck, where a strike is, what has
/// connected — without reading engine source or naming an engine-private path.
/// A tool that had to say `sim_view::` or `engine_core::` to ask those questions
/// was naming implementation topology to reach a supported capability, which is
/// the definition of an SDK gap.
///
/// Observers sample the geometry with `CombatGeometryView::capture`.
pub mod observation {
    pub use ambition_platformer2d_shared_tangle::sim_id::SimIdCounter;
    /// The vocabulary an observation is expressed in. A consumer that can read a
    /// volume must be able to name its shape and its bounds.
    pub use ambition_platformer2d_core::{Aabb, AabbExt, CombatVolume, Vec2};
    /// Whether a block of a room is a full collision surface.
    pub use ambition_platformer2d_core::collision_semantics::is_full_collision_surface;
    /// The engine's own stable identity for a simulated entity.
    ///
    /// ⛔ A RAW ENTITY ID IS NOT AN IDENTITY: an entity index depends on every
    /// spawn and despawn the app made first, so two runs of one binary label the
    /// same body differently and a byte-diff of two recordings reports physics
    /// that did not change.
    pub use ambition_platformer2d_shared_tangle::sim_id::SimId;
    /// The runtime's combat geometry, as the production debug overlay draws it:
    /// effective hurtboxes with the rule that produced them, exact live strike
    /// volumes in world space, and each strike's hit-once memory.
    pub use ambition_sim_view::{
        CombatBodyGeometryView, CombatGeometryView, CombatStrikeGeometryView, HurtboxSource,
    };
}

/// Engine assembly helpers most games need first.
pub mod engine {
    pub use crate::engine_preset::{declare_domain_rows, unoffered_content_capabilities, PlatformerEnginePlugins};
    pub use ambition_platformer2d_runtime::{
        Platformer2dSimulationFoundationPlugin,
        SIM_TICK_HZ, SimCoreResourcesPlugin, SimulationHost, SimulationHostAppExt, add_headless_foundation, init_engine_states,
    };
}

/// Windowed host plugin groups and host-facing seams.
pub mod windowed_host {
    pub use ambition_dev_tools::{DeveloperRuntimeState, runtime_census::RuntimeCensus};
    pub use ambition_gameplay_trace::GameplayTraceBuffer;
    #[cfg(feature = "load_presentation")]
    pub use ambition_load_presentation::MinimalShellLoadPresentationPlugins;
    #[cfg(feature = "ambition_render")]
    pub use ambition_platformer2d_host::vsync::VsyncPlugin;
    #[cfg(feature = "mobile_touch")]
    pub use ambition_touch_input::TouchControlsPlugin;

    /// Windowed / fullscreen, as persisted host state.
    ///
    /// ⛔ GATED, because `ambition_persistence` is an OPTIONAL dependency that
    /// only `all_capabilities` turns on. An ungated `pub use` of it compiles
    /// fine inside the workspace — where the default feature set is on — and
    /// fails for a consumer who took `visible + basic_shell_presentation +
    /// input`, which is the exact shape the external-consumer fixture exists to
    /// catch. The two other `ambition_persistence` re-exports in this file
    /// carry the same gate.
    pub use ambition_persistence::host::windowing::DisplayModeState;
    /// The camera follow/shake cluster. Gated with the renderer it wires: the
    /// host installs it only under its own `render` feature, so a composition
    /// that selected no presentation has nothing here to name.
    #[cfg(feature = "ambition_render")]
    pub use ambition_platformer2d_host::HostCameraPlugin;
    #[cfg(feature = "input")]
    pub use ambition_platformer2d_host::HostInputBindingsPlugin;
    pub use ambition_platformer2d_host::PlatformerHostPlugins;
}

/// The generic platformer PRESENTATION face: a camera, the room's static visuals,
/// and the sprite/animation chain. A demo adds this beside the engine and host
/// groups; a game layers its own HUD/menus/dev stack on top (oracle-violation OV1).
#[cfg(feature = "ambition_render")]
pub mod presentation {
    pub use ambition_render::dialog_ui::{
        DefaultDialogUiPlugin, DialogOverlayRoot, DialogPresentationSet,
    };
    pub use ambition_render::platformer_presentation::{
        PlatformerPresentationPlugin, PlatformerPresentationSetupSet,
    };

    /// How gameplay is framed on the physical display: the four presentation
    /// policy axes, the pure layout resolver, and the tested author presets a
    /// provider declares with
    /// [`with_presentation_profiles`](ambition_platformer2d_provider::PlatformerExperienceAuthoring::with_presentation_profiles).
    pub use ambition_platformer2d_shared_tangle::gameplay_presentation;
    pub use ambition_platformer2d_shared_tangle::gameplay_presentation::profiles;
    pub use ambition_platformer2d_shared_tangle::gameplay_presentation::ActorEntrance;

    /// The DECLARED-HUD seam: a game declares its readout slots with
    /// [`with_hud`](ambition_platformer2d_provider::PlatformerExperienceAuthoring::with_hud)
    /// and publishes their live values into [`HudReadouts`] each frame. The
    /// engine holds no readout vocabulary — every label is a string the game
    /// writes.
    pub use ambition_platformer2d_shared_tangle::gameplay_presentation::{
        ActiveDefensePresentationPolicy, ActiveHudDeclaration, DefenseCueCauses,
        DefensePresentationCues, DefensePresentationPolicy, HudDeclaration, HudFace, HudFigure, HudReadout,
        HudReadouts, HudResults, HudResultsRow, HudResultsWinner, HudSlotId, HudSlotSpec, HudStanding, SurroundRegion,
    };
    pub use ambition_render::hud::declared::{
        DeclaredHudPlugin, DeclaredHudRoot, DeclaredHudSlot, declared_hud_owns,
    };

    /// A light about an actor: put an [`ActorGlow`] on a body's visual, or
    /// declare the glow on the bodies the players drive with
    /// [`with_player_glow`](ambition_platformer2d_provider::PlatformerExperienceAuthoring::with_player_glow).
    pub use ambition_platformer2d_shared_tangle::gameplay_presentation::{
        ActivePlayerGlow, ActorGlow, GlowLayer, GlowLook, GlowPulse, PlayerGlowCatalog,
    };

    /// A light cast into a dark room's light map: put a [`CastsLight`] on
    /// anything that should light the dark (a fire, a lamp a game draws
    /// itself). Actor glows cast theirs already.
    pub use ambition_platformer2d_shared_tangle::gameplay_presentation::CastsLight;

    /// The light each player gives in a dark room: set a [`PlayerLight`] to
    /// widen or tint it (a lantern).
    pub use ambition_platformer2d_shared_tangle::gameplay_presentation::PlayerLight;
}

/// The SDK claim about the inspector, tested.
///
/// The program this belongs to says an agent should be able to *"inspect why the
/// resulting actor moved, attacked, took damage, or changed lifecycle state …
/// without importing internal-shaped engine modules or reading engine source"*.
///
/// So this module uses ONLY `crate::causal::…` — no `ambition_causal`, no
/// `ambition_platformer2d_runtime`, no `ambition_platformer2d_actor`. If a consumer would have to reach
/// past the facade to do this, that shows up here as a compile error rather
/// than as a paragraph somebody has to believe.
#[cfg(all(test, feature = "causal"))]
mod causal_sdk_tests {
    use crate::causal::{
        CausalFact, CausalPlugin, CausalRecording, FactDetail,
        RecordingPolicy, RecordingSet, SubjectKey, domains, record_domains,
    };
    use bevy::prelude::*;

    /// A game's own publisher, written the way a consumer would write one.
    fn a_game_publishes_something(mut log: ResMut<CausalRecording>) {
        log.record(
            CausalFact::new(
                domains::MOVEMENT,
                0,
                FactDetail::new("my_game_fact", "the game said something"),
            )
            .about(SubjectKey::Seat(0))
            .field("value", 7_i64),
        );
    }

    #[test]
    fn a_consumer_inspects_a_tick_through_the_facade_alone() {
        let mut app = App::new();
        app.add_plugins(CausalPlugin);
        app.insert_resource(crate::time::SimTick(11));
        record_domains(&mut app, RecordingPolicy::All);
        app.add_systems(
            Update,
            a_game_publishes_something.in_set(RecordingSet::Publish),
        );
        app.update();

        let why = app
            .world()
            .resource::<CausalRecording>()
            .explain(11, &SubjectKey::Seat(0));
        assert_eq!(
            why.first("my_game_fact").and_then(|f| f.get("value")),
            Some(&crate::causal::FactValue::Int(7)),
            "a game's own fact comes back out of the facade's own explainer"
        );
        assert!(
            why.render().contains("seat:0"),
            "and renders for a human: {}",
            why.render()
        );
    }

    /// the tick is the HOST's, even for a consumer's own fact. A game that
    /// had to stamp its own would be a second clock nothing could join against.
    #[test]
    fn a_consumers_fact_carries_the_hosts_tick_without_being_told_it() {
        let mut app = App::new();
        app.add_plugins(CausalPlugin);
        app.insert_resource(crate::time::SimTick(0));
        record_domains(&mut app, RecordingPolicy::All);
        app.add_systems(
            Update,
            a_game_publishes_something.in_set(RecordingSet::Publish),
        );

        app.world_mut().resource_mut::<crate::time::SimTick>().0 = 40;
        app.update();
        app.world_mut().resource_mut::<crate::time::SimTick>().0 = 41;
        app.update();

        let log = app.world().resource::<CausalRecording>();
        assert_eq!(log.explain(40, &SubjectKey::Seat(0)).facts().len(), 1);
        assert_eq!(log.explain(41, &SubjectKey::Seat(0)).facts().len(), 1);
        assert!(
            log.explain(42, &SubjectKey::Seat(0)).is_empty(),
            "and nothing lands on a tick that never ran"
        );
    }
}

/// The SDK claim about authoring, tested.
///
/// The program says an agent should *"add or modify a character and validate it
/// without rebuilding Rust"* and do so *"without importing internal-shaped
/// engine modules"*. This module uses ONLY `crate::content::…` — no
/// `ambition_content_pack`, no `ambition_characters`. A consumer forced past the
/// facade shows up here as a compile error.
#[cfg(all(test, feature = "content_pack"))]
mod content_sdk_tests {
    use crate::content::{
        AssetsUnchecked, CompileStage, ContentPackDraft,
        ContentPackManifest, DiagnosticCode, ModuleNamespace, PackId, PackVersion, SchemaId,
        SchemaVersion, SourceDeclaration, compile, engine_schemas,
    };

    const CATALOG: &str = r#"(
        brain_presets: { "stand_still": StandStill },
        action_set_presets: { "peaceful": (move_style: Walk) },
        characters: {
            "newcomer": (
                display_name: "Newcomer",
                manifest: "newcomer.ron",
                tier: MainHall,
                body_kind: Standard,
                composition: None,
                default_brain: "stand_still",
                default_action_set: "peaceful",
                tags: [],
            ),
        },
    )"#;

    fn pack(name: &str, catalog: &str) -> ContentPackDraft {
        let root = std::env::temp_dir().join(format!("ambition_content_sdk/{name}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temp pack");
        std::fs::write(root.join("cast.ron"), catalog).expect("write");
        ContentPackDraft::read_manifest(
            root,
            ContentPackManifest {
            libraries: Vec::new(),
                id: PackId("my_game".into()),
                version: PackVersion("1.0.0".into()),
                namespace: ModuleNamespace("my_game".into()),
                requires: Vec::new(),
                sources: vec![SourceDeclaration {
                    library: None, path: "cast.ron".into(),
                    schema: SchemaId::new("character_catalog"),
                    version: SchemaVersion(2),
                }],
            },
        )
        .expect("draft reads")
    }

    /// A consumer composes the engine's schemas and validates its own cast.
    #[test]
    fn a_consumer_validates_its_own_content_through_the_facade_alone() {
        let compiled = compile(&pack("valid", CATALOG), &engine_schemas(), &AssetsUnchecked)
            .expect("a well-formed cast compiles");
        assert_eq!(compiled.namespace.0, "my_game");
        assert!(
            compiled
                .get(&SchemaId::new("character"), "newcomer")
                .is_some(),
            "the consumer's own character is a prepared identity in its OWN namespace"
        );
    }

    /// and the refusals are the facade's too — a consumer does not have to
    /// reach into the compiler crate to learn WHY its content was rejected.
    #[test]
    fn a_typo_is_refused_through_the_facade_with_a_code_a_tool_can_branch_on() {
        let failure = compile(
            &pack(
                "typo",
                &CATALOG.replace(
                    r#"default_brain: "stand_still""#,
                    r#"default_brain: "stand_stil""#,
                ),
            ),
            &engine_schemas(),
            &AssetsUnchecked,
        )
        .expect_err("a preset typo must refuse");
        assert_eq!(failure.stage, CompileStage::ReferenceResolution);
        assert!(failure.has(DiagnosticCode::UnknownPreset));
        assert!(
            failure.render().contains("did you mean `stand_still`?"),
            "and it answers the typo: {}",
            failure.render()
        );
    }

    /// A pack read off disk (`content_pack!` without `static_content`): it
    /// plays each file as it is now, the manifest is the list of sources (a
    /// source line added to `pack.ron` is compiled with no Rust list), and a
    /// file it cannot read is a refusal that names each one, not only the
    /// first.
    #[test]
    fn a_rooted_pack_reads_its_manifests_sources_and_names_every_one_it_cannot() {
        use crate::content::EmbeddedPack;
        let dir = std::env::temp_dir().join(format!("ambition_rooted_pack_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("moves")).unwrap();
        let manifest = |sources: &[&str]| {
            let lines: String = sources
                .iter()
                .map(|path| format!(r#"(path: "{path}", schema: "moveset", version: 1),"#))
                .collect();
            format!(
                r#"(
                    id: "rooted_probe",
                    version: "0.1.0",
                    namespace: "probe",
                    requires: [],
                    sources: [{lines}],
                )"#
            )
        };
        let mover = |id: &str, duration: f32| {
            format!(
                r#"(
                    schema_version: 1,
                    entities: [(
                        id: "{id}",
                        contracts: (moveset: Some((
                            verbs: {{ "attack": "{id}_jab" }},
                            moves: [(
                                id: "{id}_jab",
                                clip: (clip: "jab"),
                                duration_s: {duration},
                                windows: [(start_s: 0.0, end_s: {duration}, tag: Recovery, volumes: [])],
                            )],
                        ))),
                    )],
                )"#
            )
        };
        let root: &'static str = Box::leak(dir.display().to_string().into_boxed_str());
        let jab = |pack: &EmbeddedPack, id: &str| {
            pack.compile()
                .ok()
                .and_then(|_| {
                pack.moveset(id).move_by_id(&format!("{id}_jab")).map(|jab| jab.duration_s)
            })
        };

        // The file as it is when the pack compiles, not when the crate did.
        std::fs::write(dir.join("pack.ron"), manifest(&["moves/hero.ron"])).unwrap();
        for duration in [0.25, 0.5] {
            std::fs::write(dir.join("moves/hero.ron"), mover("hero", duration)).unwrap();
            assert_eq!(jab(&EmbeddedPack::rooted(root, None), "hero"), Some(duration));
        }

        // A source line added to the manifest is a source: no Rust names it.
        std::fs::write(dir.join("moves/rival.ron"), mover("rival", 0.75)).unwrap();
        std::fs::write(dir.join("pack.ron"), manifest(&["moves/hero.ron", "moves/rival.ron"]),
        ).unwrap();
        assert_eq!(jab(&EmbeddedPack::rooted(root, None), "rival"), Some(0.75));

        std::fs::write(
            dir.join("pack.ron"),
            manifest(&["moves/hero.ron", "moves/absent.ron", "moves/gone.ron"]),
        )
        .unwrap();
        let failure = EmbeddedPack::rooted(root, None)
            .compile()
            .expect_err("a source that cannot be read must refuse the pack");
        let named: Vec<_> = failure
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == DiagnosticCode::MalformedSource)
            .collect();
        assert_eq!(named.len(), 2, "each unreadable file is named: {}", failure.render());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A game's pack, embedded: the table a character is registered with is
    /// the one its file carries, and a character the pack does not author is
    /// a refusal that names what the pack does author.
    #[test]
    fn an_embedded_pack_answers_with_the_table_its_file_carries() {
        use crate::content::EmbeddedPack;
        static PACK: EmbeddedPack = EmbeddedPack::new(
            r#"(
                id: "embedded_probe",
                version: "0.1.0",
                namespace: "probe",
                requires: [],
                sources: [(path: "moves/hero.ron", schema: "moveset", version: 1)],
            )"#,
            &[(
                "moves/hero.ron",
                r#"(
                    schema_version: 1,
                    entities: [(
                        id: "hero",
                        contracts: (moveset: Some((
                            verbs: { "attack": "hero_jab" },
                            moves: [(
                                id: "hero_jab",
                                clip: (clip: "jab"),
                                duration_s: 0.25,
                                windows: [(start_s: 0.0, end_s: 0.25, tag: Recovery, volumes: [])],
                            )],
                        ))),
                    )],
                )"#,
            )],
        );
        let table = PACK.moveset("hero");
        assert_eq!(table.verbs.get("attack").map(String::as_str), Some("hero_jab"));
        assert_eq!(table.move_by_id("hero_jab").map(|jab| jab.duration_s), Some(0.25));

        let refusal = std::panic::catch_unwind(|| PACK.moveset("stranger"))
            .expect_err("a character the pack does not author must be refused");
        let text = refusal
            .downcast_ref::<String>()
            .cloned()
            .unwrap_or_default();
        assert!(
            text.contains("stranger") && text.contains("\"hero\""),
            "the refusal does not name the character and what the pack authors: {text}"
        );

        // A pack with no catalog states no cast, and asking it for one is a
        // refusal that says what to declare, not an empty roster.
        let refusal = std::panic::catch_unwind(|| {
            let _ = PACK.cast("probe", None::<&str>);
        })
        .expect_err("a pack with no `character_catalog` source must refuse to state a cast");
        let text = refusal
            .downcast_ref::<String>()
            .cloned()
            .unwrap_or_default();
        assert!(
            text.contains("embedded_probe") && text.contains("character_catalog"),
            "the refusal does not name the pack and the source it lacks: {text}"
        );
    }

    /// A game's own schema: a pack source whose rules no engine capability
    /// reads is checked and lowered when the pack names the game's schema
    /// (`content_pack! { schemas: [..] }`), on each route that compiles it.
    #[test]
    fn a_pack_compiles_against_the_schemas_its_game_owns() {
        use crate::content::{
            CapabilityId, ContentSchemaHandler, EmbeddedPack,
            FacetOutcome, FacetSource, RuntimeDisposition, SchemaRegistration,
        };

        struct Rounds;
        impl ContentSchemaHandler for Rounds {
            fn check(&self, facet: &FacetSource<'_>, out: &mut FacetOutcome) {
                match facet.text.trim().parse::<u8>() {
                    Ok(rounds) => {
                        out.define(facet.content_id_in("probe_rounds", "rounds"), rounds.to_string(),
                        );
                        out.lower(rounds);
                    }
                    Err(error) => out.report(facet.diagnostic(DiagnosticCode::MalformedSource, error.to_string()),
                    ),
                }
            }
        }
        fn registration(id: &str) -> SchemaRegistration {
            SchemaRegistration {
                id: SchemaId::new(id),
                version: SchemaVersion(1),
                capability: CapabilityId::new("probe_game"),
                disposition: RuntimeDisposition::Runtime,
                doc: "a probe game's rounds",
                handler: std::sync::Arc::new(Rounds),
            }
        }
        fn rounds() -> SchemaRegistration {
            registration("probe_rounds")
        }
        fn claims_an_engine_schema() -> SchemaRegistration {
            registration("room_rules")
        }
        const MANIFEST: &str = r#"(
            id: "game_schema_probe",
            version: "0.1.0",
            namespace: "probe",
            requires: [],
            sources: [(path: "rounds.txt", schema: "probe_rounds", version: 1)],
        )"#;
        const SOURCES: &[(&str, &str)] = &[("rounds.txt", "3")];

        static OWNS: EmbeddedPack = EmbeddedPack::new(MANIFEST, SOURCES).with_schemas(|| vec![rounds()]);
        let lowered = |pack: &crate::content::PreparedContentPack| {
            pack.lowered::<u8>(&SchemaId::new("probe_rounds")).copied()
        };
        assert_eq!(lowered(&OWNS.prepared()), Some(3), "the game's schema lowers its file");
        // A check binary gives the content CLI this list, so the CLI checks
        // the pack against the schemas the game compiles it with.
        let ids = |schemas: fn() -> Vec<SchemaRegistration>| {
            schemas().into_iter().map(|s| s.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(OWNS.game_schemas()), vec![SchemaId::new("probe_rounds")]);
        assert!(ids(EmbeddedPack::new(MANIFEST, SOURCES).game_schemas()).is_empty());
        // The composition's road: a profile's schemas, plus the game's own.
        let admitted = OWNS
            .compile_with(&engine_schemas())
            .unwrap_or_else(|failure| panic!("{}", failure.render()));
        assert_eq!(lowered(&admitted), Some(3), "the composition's compile drops the game's schema");

        // Control: the same pack without the game's schema is refused, and
        // the refusal names the schema.
        let failure = EmbeddedPack::new(MANIFEST, SOURCES)
            .compile()
            .expect_err("no capability owns `probe_rounds` without the game's schema");
        assert!(failure.has(DiagnosticCode::UnknownSchema), "{}", failure.render());

        // A game cannot take an engine schema's id: two owners for one file
        // kind is refused, not settled by registration order.
        let failure = EmbeddedPack::new(MANIFEST, SOURCES)
            .with_schemas(|| vec![rounds(), claims_an_engine_schema()])
            .compile()
            .expect_err("a game schema with an engine schema's id must be refused");
        assert!(failure.has(DiagnosticCode::AmbiguousSchemaOwnership), "{}", failure.render());
    }

}

/// A game's [`content::EmbeddedPack`], read off disk in a development build and
/// embedded in a build that turns on the CALLING crate's `static_content`
/// feature.
///
/// An `include_str!` is a compilation input: with every text embedded, a
/// tuning edit to a move table compiles the game crate and links the binary
/// again. Off disk, the edit costs a restart. Turn `static_content` on where
/// there is no source tree to read (web, Android, a bundled build); the game
/// crate declares the feature, and the app that hosts it forwards its own.
///
/// `root` is relative to the calling crate's directory and holds `pack.ron`.
/// The manifest is the one list of the pack's sources: each is the path
/// `pack.ron` declares, relative to `root` (`..` included). A source line added
/// to `pack.ron` is played at the next start with no Rust build.
///
/// To embed, the calling crate has a `build.rs` that calls
/// `ambition_content_pack::embed::embed_pack` with the same `root`; it writes
/// the `include_str!` of each declared source under `static_content`.
///
/// ```ignore
/// pub static PACK: EmbeddedPack = ambition_platformer2d::content_pack! { root: "assets" };
/// ```
///
/// A rule that is the game's own policy (its rounds, its tuning) has a schema
/// the game owns. Name it with `schemas:`, and the pack compiles against it
/// with the engine's schemas, so the game's file is checked at admission and
/// read as data. `content::rules_schema` makes such a schema from a struct and
/// its range check:
///
/// ```ignore
/// pub static PACK: EmbeddedPack = ambition_platformer2d::content_pack! {
///     root: "assets",
///     schemas: [crate::rules::my_rules_schema],
/// };
/// ```
#[cfg(feature = "content_pack")]
#[macro_export]
macro_rules! content_pack {
    (root: $root:literal, schemas: [$($schema:path),* $(,)?] $(,)?) => {
        $crate::content_pack! { root: $root }.with_schemas({
            fn schemas() -> Vec<$crate::content::SchemaRegistration> {
                vec![$($schema()),*]
            }
            schemas
        })
    };
    (root: $root:literal $(,)?) => {
        $crate::content::EmbeddedPack::rooted(concat!(env!("CARGO_MANIFEST_DIR"), "/", $root), {
            #[cfg(feature = "static_content")]
            const TEXTS: Option<(&str, &[(&str, &str)])> =
                Some(include!(concat!(env!("OUT_DIR"), "/content_pack/", $root, "/embedded.rs")));
            #[cfg(not(feature = "static_content"))]
            const TEXTS: Option<(&str, &[(&str, &str)])> = None;
            TEXTS
        }).with_libraries({
            #[cfg(feature = "static_content")]
            const LIBRARIES: Option<&[&$crate::asset_manager::content_library::EmbeddedLibrary]> = Some(include!(concat!(env!("OUT_DIR"), "/content_pack/", $root, "/libraries.rs")));
            #[cfg(not(feature = "static_content"))]
            const LIBRARIES: Option<&[&$crate::asset_manager::content_library::EmbeddedLibrary]> = None;
            LIBRARIES
        })
    };
}

/// One authored file of a game that is not a pack source, such as a world
/// file: a [`content::PackText`], read off disk in a development build and
/// embedded under the CALLING crate's `static_content` feature, as each
/// source of [`content_pack!`] is. Read it with [`content::PackText::text`].
///
/// `$file` is relative to the calling crate's directory.
///
/// ```ignore
/// pub static WORLD: PackText = ambition_platformer2d::content_text!("assets/worlds/hero.ldtk");
/// let project = LdtkProject::from_json_str(&WORLD.text()?)?;
/// ```
#[cfg(feature = "content_pack")]
#[macro_export]
macro_rules! content_text {
    ($file:literal $(,)?) => {
        $crate::__content_pack_text!($file)
    };
}

/// One authored text file of a game, such as a shader, served on Bevy's
/// `embedded://` source at the path `embedded_asset!` gives it:
/// `embedded://<crate>/<path after src/>`. A material names it as before.
///
/// It is a [`content::PackText`]: read off disk in a development build and
/// embedded under the calling crate's `static_content` feature. So an edit to
/// a game's shader costs a restart, not a build of the game's crate.
///
/// `$file` is relative to the calling crate's directory, and is under `src/`.
///
/// ```ignore
/// ambition_platformer2d::content_asset!(app, "src/shaders/glow.wgsl");
/// // "embedded://my_game/shaders/glow.wgsl"
/// ```
#[cfg(feature = "content_pack")]
#[macro_export]
macro_rules! content_asset {
    ($app:expr, $file:literal $(,)?) => {{
        const ASSET_PATH: &str = match $file.as_bytes() {
            [b's', b'r', b'c', b'/', ..] => $file.split_at(4).1,
            _ => panic!(concat!("content_asset!: ", $file, " is not under src/")),
        };
        $crate::__content_pack_text!($file).serve_embedded($app, env!("CARGO_CRATE_NAME"), ASSET_PATH,
        )
    }};
}

/// One [`content::PackText`] for [`content_text!`]. The `cfg` is read in the
/// crate that calls `content_text!`, so each game embeds by its own feature.
#[cfg(feature = "content_pack")]
#[doc(hidden)]
#[macro_export]
macro_rules! __content_pack_text {
    ($file:expr) => {
        $crate::content::PackText {
            file: concat!(env!("CARGO_MANIFEST_DIR"), "/", $file),
            embedded: {
                #[cfg(feature = "static_content")]
                const TEXT: Option<&str> = Some(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", $file)));
                #[cfg(not(feature = "static_content"))]
                const TEXT: Option<&str> = None;
                TEXT
            },
        }
    };
}

/// Item simulation and checkpoint integration.
#[doc(hidden)]
pub use ambition_platformer2d_items as item_runtime;

/// Asset catalog assembly and character materialization.
#[doc(hidden)]
pub use ambition_platformer2d_assets as assets;

/// Destructible transitions and collision state (the `ambition_breakables`
/// feature).
#[cfg(feature = "ambition_breakables")]
#[doc(hidden)]
pub use ambition_breakables as breakables;
/// Live-room interaction reach and gestures.
#[doc(hidden)]
pub use ambition_platformer2d_interaction as interaction_runtime;
/// Authored occurrence return times.
#[doc(hidden)]
pub use ambition_world_returns as world_returns;

/// Author a movement controller and test it in the simulation.
pub mod movement {
    pub use ambition_platformer2d_core::{
        ActionEdges, LoopResolution, MomentumParams, MovementOp, SurfaceChain, SurfaceMotion,
        SurfacePort, SurfaceRef, try_resize_feet_planted,
        movement::{SurfaceMomentumMotion, sweep_ball},
    };
    pub use ambition_platformer2d_core::{
        AxisHorizontalLaw, AxisJumpLaw, BlockKind, GeoId, GeoSource,
        GroundContactTransition, LocalAxes, PlacementId, SweepSample,
        DEFAULT_GRAVITY_DIR, DEFAULT_PLAYER_BODY_HEIGHT, DEFAULT_PLAYER_BODY_WIDTH,
    };
    pub use ambition_platformer2d_core::movement::BodyContact;
    pub use ambition_platformer2d_core::frame::thread::Refusal;
    pub use ambition_platformer2d_core::collision_semantics::{
        Contact, ContactKind, ContactSource, is_full_collision_surface, is_support_surface,
    };
    pub use serde;
    pub use ambition_platformer2d_core::{
        AbilitySet, AxisSweptParams, Block, BodyClusterScratch, BodyMotionFacts, MotionFrame,
        MotionModel, MotionModelSpec, Vec2, World,
    };
    pub use ambition_platformer2d_core::movement::{
        BodyContactField, Edge, InputState, KernelBody, KernelEntry, KernelTraits, KernelTurn,
        MotionKernel, MotionKernels, MotionStepContext, MovementAction, step_motion,
    };
    pub use ambition_platformer2d_core::frame::{MapConvention, PortalAperture, PortalFrame};
    pub use ambition_platformer2d_core::frame::thread::{MotionAdmission, PieceBudget, PortalLink, Reroot, StepSpan};
    pub use ambition_platformer2d_core::snapshot::{checksum_bytes, decode_state, encode_state};
}
