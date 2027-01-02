//! Prepare room assets and report readiness for startup and transitions.

use ambition_platformer2d_core::AabbExt;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use bevy::asset::{AssetId, LoadState};
use bevy::image::TextureAtlasLayout;
use bevy::prelude::{
    AssetServer, Assets, DetectChanges, Handle, Image, Res, ResMut, Resource, Time,
};
use bevy::time::Real;

use crate::publication::construction::RoomContentStagingRegistry;
use crate::asset_manager::image_stages::{
    AppGpuPreparedImages, RenderWorldPresent,
};
use crate::asset_manager::platformer_assets::Platformer2dAssetCatalog;
use crate::encounter::EncounterWaveBook;
use crate::entity_catalog::placements::PlacementSchema;
use crate::load::{
    LoadCoordinator, LoadEvent, LoadFailure, LoadWorkState, UnitProgress,
};
use crate::platformer::lifecycle::{
    ActiveSessionScope, SessionWorldRef,
};
use crate::render::quality::ResolvedVisualQuality;
use crate::sprite_sheet::boss::BossSpriteAsset;
use crate::sprite_sheet::character::CharacterSpriteAsset;
use crate::sprite_sheet::game_assets::{
    ensure_parallax_layers_for_room, EntitySprite, GameAssets, ParallaxLayerAsset, ParallaxTheme, RoomDressingPart,
};
use crate::world::rooms::{InteractionKindSpec, LiveRoomDefinition, RoomSet, RoomSpec};
use ambition_platformer2d_shared_tangle::camera_layers::near_entry;

use crate::runtime::room_transition::{
    set_room_transition_work_state, PrefetchIdentity, PrefetchedByRoom,
    RoomConstructionPlanPrefetch, RoomTransitionLoadPhase, RoomTransitionLoadState,
};

/// An image that must be ready before the room opens. The handle keeps the
/// image loaded if a presentation owner selects a replacement during the wait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RoomAssetDependency {
    pub(crate) label: String,
    image: RoomAssetImage,
}

#[derive(Clone, Debug)]
enum RoomAssetImage {
    Held(Handle<Image>),
    Observed(AssetId<Image>),
}

impl RoomAssetImage {
    fn id(&self) -> AssetId<Image> {
        match self {
            Self::Held(handle) => handle.id(),
            Self::Observed(id) => *id,
        }
    }
}

impl PartialEq for RoomAssetImage {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl Eq for RoomAssetImage {}

/// Deterministic dependency set for one target room under the currently
/// resolved asset profile and visual-quality handles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoomAssetManifest {
    pub(crate) room_id: String,
    pub(crate) dependencies: Vec<RoomAssetDependency>,
    source_images: Vec<Option<AssetId<Image>>>,
    /// Labels of presentation the room semantically REQUIRES and that has no
    /// handle to wait on — a spec naming a page its realization does not hold.
    ///
    /// why this lives in the manifest instead of a `Result` out of the
    /// builder. The manifest is already the artifact that travels to both
    /// parties who can refuse a reveal (the transition's contribute/poll pair
    /// and startup loading), it is already the prefetch cache's equality key —
    /// so a truncated realization can never be promoted as equal to a healthy
    /// one — and the only decision site that can act on a failure is the one
    /// that already turns a `readiness.failed` row into
    /// `LoadWorkState::Failed`. A `Result` would have to be caught at build
    /// time, stashed beside the manifest, and re-joined with it at exactly that
    /// site; carrying the unresolved requirement AS a dependency-shaped row
    /// keeps one artifact, one equality contract, and one refusal.
    ///
    /// not the inverse of the sparse-pack fix. A pack page no frame
    /// samples is not a dependency and never enters here — `used_pages()` is
    /// the semantic authority for which pages a character can actually draw
    /// from, and only a page it names can become unresolved.
    pub(crate) unresolved: Vec<String>,
}

impl RoomAssetManifest {
    pub(crate) fn len(&self) -> usize {
        self.dependencies.len() + self.unresolved.len()
    }

    /// Prefetch records image identity. Only an active reveal holds the pages.
    fn release_images(&mut self) {
        for dependency in &mut self.dependencies {
            dependency.image = RoomAssetImage::Observed(dependency.image.id());
        }
    }
}

/// Accumulator for one manifest under construction: the handles a room will
/// wait on, plus the required presentation that has no handle at all.
#[derive(Debug, Default)]
struct RoomManifestDraft {
    by_label: BTreeMap<String, Handle<Image>>,
    source_images: Vec<Option<AssetId<Image>>>,
    /// Sorted and deduplicated so a manifest stays deterministic — the prefetch
    /// cache compares whole manifests for equality.
    unresolved: BTreeSet<String>,
}

#[derive(Clone, Debug)]
struct PrefetchedRoomPreparation {
    manifest: RoomAssetManifest,
    /// True once the matching construction plan has been published into the
    /// engine's [`RoomConstructionPlanPrefetch`]. The PLAN itself lives there:
    /// it is an engine artifact keyed by engine identity, and a transition
    /// promotes it without asking this host anything.
    plan_published: bool,
    requested_at: Duration,
    settled_at: Option<Duration>,
}

/// Bounded speculative construction/asset cache for the graph neighbors of
/// each live room.
///
/// Entries are valid only for the exact content-epoch/session/source-room
/// tuple. A transition promotes a cache entry only when a freshly-derived target
/// manifest compares
/// equal, so quality changes, hot reload, and asset-handle replacement become
/// safe misses rather than stale promotion.
#[derive(Resource, Default, Debug)]
pub(crate) struct RoomPreparationPrefetchState {
    /// The bounded neighbor selection, before each room's preparation runs.
    pub(super) selected_targets: Vec<String>,
    /// ⛔⛔ **THE SAME KEYS THE PLAN CACHE HAS, UNDER THE SAME RULE, NOT A
    /// SECOND SPELLING OF IT.** This used to hold `content_epoch`,
    /// `session_scope` and `source_room_id` as three fields of its own while
    /// `RoomConstructionPlanPrefetch` held the same triple as three of ITS own —
    /// and only this copy was ever set, which is how the plan cache spent the
    /// project's life at its default and threw every warm plan away on the first
    /// promotion. Then each held one `PrefetchIdentity` and its own `adopt`.
    /// The rule is in ONE type now ([`PrefetchedByRoom`]), so a term added to
    /// the identity cannot reach one cache and miss the other.
    entries: PrefetchedByRoom<PrefetchedRoomPreparation>,
    pub(crate) hits: u64,
    pub(crate) misses: u64,
    pub(crate) stale_misses: u64,
    /// How many room preparations this cache has actually performed.
    ///
    /// the other three counters describe PROMOTIONS — what a transition got out of the cache.
    /// None of them describe what putting things in it cost, which is the question asks: a
    /// prefetch that re-prepares its neighbours every frame is a cache that is pure overhead,
    /// and it would look identical from the hit rate.
    pub(crate) preparations: u64,
    /// The neighbours whose preparation is owed again since what it was built
    /// from changed (a new room, a reload, another tier): one is prepared each
    /// frame, nearest door first, and the rest wait their turn.
    stale: BTreeSet<String>,
}

/// Optional presentation-side resources consumed by the simulation-side room
/// transition starter. Bundling them keeps the Bevy system below its parameter
/// arity limit while preserving a clean headless path where every field is
/// absent.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct RoomTransitionAssetContext<'w, 's> {
    pub(crate) join_art: JoinArt<'w, 's>,
    pub(crate) props: crate::game_assets::RoomPropSheets<'w>,
    pub(crate) assets: Option<ResMut<'w, GameAssets>>,
    pub(crate) catalog: Option<Res<'w, Platformer2dAssetCatalog>>,
    pub(crate) asset_server: Option<Res<'w, AssetServer>>,
    /// Whether THIS App has a render world, so the GPU-upload readiness term
    /// asks about a GPU that exists. ⛔ Absent means no render world: the
    /// resource is inserted only by the App that installs the census's render
    /// systems, and a headless sibling in the same process must not inherit it.
    pub(crate) render_world: Option<Res<'w, RenderWorldPresent>>,
    /// What THIS App has actually uploaded. Beside `render_world` because they
    /// are one question in two halves — does this App draw, and has it drawn
    /// THIS image — and because the process ledger can answer neither.
    pub(crate) prepared_here: Option<Res<'w, AppGpuPreparedImages>>,
    /// Main-world images are the readiness authority for handles that were
    /// inserted directly instead of requested through `AssetServer`.
    pub(crate) images: Option<Res<'w, Assets<Image>>>,
    pub(crate) layouts: Option<ResMut<'w, Assets<TextureAtlasLayout>>>,
    pub(crate) quality: Option<Res<'w, ResolvedVisualQuality>>,
    /// The engine's per-character load ledger. Not optional: the engine plugin
    /// installs it unconditionally, so its absence would mean a composition with
    /// no materialization service at all — which the startup audit reports.
    pub(crate) character_load_states:
        Option<ResMut<'w, crate::assets::materialization::CharacterLoadStates>>,
    /// Registered character definitions. A character may be declared ONLY through
    /// `register_character`, in which case this is the only place its sheet is
    /// named — so the synchronous room decode has to consult it or a
    /// registered-only fighter reaches the reveal barrier as a placeholder.
    pub(crate) prepared_characters: crate::characters::prepared::SessionCast<'w>,
    /// Sheets this app's providers authored — the other place a
    /// character's sheet can be named, and the only one reachable from outside
    /// this workspace.
    /// The boss catalog, for the boss sheets a boss room demands on preparation.
    pub(crate) live_bosses: Option<Res<'w, ambition_sim_view::BossRenderIndex>>,
    pub(crate) boss_catalog: Option<Res<'w, crate::boss_encounter::BossCatalog>>,
    pub(crate) encounter_waves: Option<Res<'w, EncounterWaveBook>>,
    /// What the PLAYER population and driven bodies wear: the characters a
    /// room's placements never list but that travel with the transition. Not
    /// every body — every NPC wears its character too, and asking for all of
    /// them re-demanded the whole gallery at Full on the way out (measured).
    pub(crate) worn: bevy::prelude::Query<
        'w,
        's,
        &'static crate::characters::actor::CharacterForm,
        bevy::prelude::Or<(
            bevy::prelude::With<crate::platformer::markers::PlayerEntity>,
            bevy::prelude::With<crate::characters::control::DrivingParticipant>,
        )>,
    >,
    /// The match roster names its fighters before any body wears them; a live
    /// actor wears the character whose sprite it shows. Both are residency
    /// owners a room commit must keep (`RoomResidencyOwners`).
    pub(crate) roster: Option<Res<'w, crate::actor::MatchParticipantRoster>>,
    pub(crate) skins: bevy::prelude::Query<'w, 's, &'static crate::characters::actor::WornSkin>,
    pub(crate) actor_worn: bevy::prelude::Query<
        'w,
        's,
        &'static crate::characters::actor::CharacterForm,
        bevy::prelude::With<crate::combat::actor_tuning::ActorConfig>,
    >,
    pub(crate) authored_sheets:
        Res<'w, crate::sprite_sheet::character::sheets::AuthoredSheets>,
    pub(crate) prefetch: Option<ResMut<'w, RoomPreparationPrefetchState>>,
    pub(crate) real_time: Option<Res<'w, Time<Real>>>,
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct JoinArt<'w, 's> {
    settings: Option<Res<'w, ambition_persistence::settings::UserSettings>>,
    joiners: Option<Res<'w, crate::session::join::JoiningCharacters>>,
    members: bevy::prelude::Query<'w, 's, &'static ambition_characters::control::SessionParticipants>,
}

impl JoinArt<'_, '_> {
    /// Keep the next character ready before a local player presses Start.
    pub(crate) fn include_next_seat(&self, worn: &mut Vec<String>, initial: bool) {
        if !self.settings.as_ref().is_some_and(|s| s.gameplay.accept_local_joins) { return; }
        let Some(joiners) = &self.joiners else { return };
        let members = if initial { None } else { self.members.single().ok() };
        for index in 0..joiners.0.len() {
            let Ok(slot) = u8::try_from(index + 1) else { break };
            let seat = ambition_characters::control::PlayerSlot(slot);
            if !members.is_some_and(|m| m.contains(seat)) {
                if let Some(id) = joiners.available_for(seat, |id| members.is_some_and(|m| m.has_home(id))) {
                    worn.push(id.to_owned());
                }
                break;
            }
        }
    }
}


#[derive(Clone, Debug, Default)]
pub struct RoomAssetReadiness {
    pub settled: usize,
    pub total: usize,
    pub pending: Vec<String>,
    pub failed: Vec<String>,
}

impl RoomAssetReadiness {
    pub fn is_ready(&self) -> bool {
        self.pending.is_empty() && self.failed.is_empty()
    }

    fn is_terminal(&self) -> bool {
        self.pending.is_empty()
    }
}

type RoomImageVisitor<'a> =
    dyn FnMut(std::fmt::Arguments<'_>, Option<&Handle<Image>>) + 'a;

fn visit_image(
    visit: &mut RoomImageVisitor<'_>,
    label: std::fmt::Arguments<'_>,
    handle: &Handle<Image>,
) {
    if handle != &Handle::default() && handle != &crate::sprite_sheet::character::NO_BAKED_IMAGE {
        visit(label, Some(handle));
    }
}

fn visit_character_asset(
    visit: &mut RoomImageVisitor<'_>,
    label: std::fmt::Arguments<'_>,
    asset: &CharacterSpriteAsset,
) {
    if !asset.parts_only() {
        if asset.pages.is_empty() {
            visit_image(visit, format_args!("{label}:page:0"), &asset.texture);
        } else {
            for index in asset.required_baked_pages() {
                match asset.pages.get(index as usize).map(|page| &page.texture) {
                    Some(texture) if texture != &Handle::default() => {
                        visit_image(visit, format_args!("{label}:page:{index}"), texture);
                    }
                    _ => visit(format_args!("{label}:page:{index} (required, unrealized)"), None),
                }
            }
        }
    }
    if let Some(rigged) = &asset.rigged {
        for (index, page) in rigged.pages.iter().enumerate() {
            visit_image(visit, format_args!("{label}:parts:{index}"), page);
        }
    }
}

fn visit_boss_asset(
    visit: &mut RoomImageVisitor<'_>,
    label: std::fmt::Arguments<'_>,
    asset: &BossSpriteAsset,
) {
    for (index, page) in asset.pages.iter().enumerate() {
        visit_image(visit, format_args!("{label}:page:{index}"), &page.texture);
    }
}

impl RoomManifestDraft {
    fn record(&mut self, label: std::fmt::Arguments<'_>, image: Option<&Handle<Image>>) {
        self.source_images.push(image.map(Handle::id));
        if let Some(image) = image {
            self.by_label.insert(label.to_string(), image.clone());
        } else {
            bevy::log::error!(target: "crate::room_transition", "missing room art: {label}");
            self.unresolved.insert(label.to_string());
        }
    }
}

/// Get the placed characters and the additional characters that the caller
/// supplies. Use this list to load character art and check its readiness.
pub fn room_character_tokens(room: &RoomSpec, additional_characters: &[String]) -> Vec<String> {
    characters_at(room, additional_characters, &[])
}

pub fn first_room_staged_names(
    room: &RoomSpec,
    requests: Vec<ambition_platformer2d_actor_spawn::SpawnActorRequest>,
) -> Vec<String> {
    requests.into_iter()
        .filter(|request| near_entry(room.world.size.x, room.world.spawn.x, request.pos.x))
        .map(|request| request.name)
        .collect()
}

fn near_any_entry(room: &RoomSpec, entries: &[f32], x: f32) -> bool {
    if entries.is_empty() {
        near_entry(room.world.size.x, room.world.spawn.x, x)
    } else {
        entries.iter().any(|&entry| near_entry(room.world.size.x, entry, x))
    }
}

fn entrances_from(source: &LiveRoomDefinition, target: &LiveRoomDefinition) -> Vec<f32> {
    source.exits().iter()
        .filter(|exit| exit.to_room == target.id())
        .filter_map(|exit| target.arrival_at(&exit.to_zone).map(|at| at.x))
        .collect()
}

fn characters_at(room: &RoomSpec, additional_characters: &[String], entries: &[f32]) -> Vec<String> {
    let mut names = additional_characters.to_vec();
    for placement in &room.placements {
        if let PlacementSchema::Interactable(spec) = &placement.schema {
            if let InteractionKindSpec::Npc {
                character_id: Some(character_id),
                ..
            } = &spec.kind
            {
                if near_any_entry(room, entries, placement.aabb.center().x) {
                    names.push(character_id.clone());
                }
            }
        }
    }
    // Authored enemies too: a sheet that is still only DECLARED is invisible
    // to the manifest's lookup, so the enemy must be demanded here, by the
    // character it instantiates (not by its placement name).
    for enemy in &room.enemy_spawns {
        if near_any_entry(room, entries, enemy.aabb.center().x) {
            names.push(enemy.payload.character_id.to_string());
        }
    }
    names.sort();
    names.dedup();
    names
}

/// Get the characters that the room can spawn in encounter waves.
pub fn room_encounter_characters(
    room: &RoomSpec,
    waves: Option<&EncounterWaveBook>,
) -> impl Iterator<Item = String> {
    crate::engine_preset::room_wave_encounters(room, waves)
        .into_iter()
        .flat_map(|encounter| encounter.waves)
        .flat_map(|wave| wave.mobs)
        .filter_map(|mob| mob.character)
}

/// Fold the DEMANDED-BUT-NOT-REALIZED characters into a readiness answer.
///
/// ⛔⛔ THE BARRIER WAITED ON THE PAGES OF REALIZED SHEETS, AND LOADS WERE
/// RATIONED TO ONE CHARACTER PER FRAME (until 2026-10-04).
/// `materialize_character_demand` staged every token at once but REALIZED one
/// per frame, and a sheet the table only
/// DECLARES contributes no handle to the manifest — so on the transition frame
/// the manifest held one character's pages, the barrier waited 3 ms for them,
/// and the hall's other 111 arrived in the open over three seconds as nine
/// frames of 89-355 ms (`desktop-timeline-run-20260902T015909Z`). The comment
/// on that bound said the curtain would stay down because
/// `character_reveal_ready` blocks on unsettled tokens; nothing in the ROOM
/// barrier ever called it. This is that call.
///
/// A token whose load reached a terminal outcome is settled either way: art
/// that cannot load is the sprites system's placeholder, not a reveal that
/// never comes.
pub fn inspect_demanded_characters(
    tokens: &[String],
    assets: &GameAssets,
    states: Option<&crate::assets::materialization::CharacterLoadStates>,
    readiness: &mut RoomAssetReadiness,
) {
    use crate::sprite_sheet::character::CharacterSheetState;
    for token in tokens {
        match assets.characters.sheet_state(token) {
            // Its pages are in the manifest (rebuilt as sheets realize).
            CharacterSheetState::Ready(_) => {}
            CharacterSheetState::Declared { character_id } => {
                readiness.total += 1;
                let terminal = states.is_some_and(|states| {
                    states.outcome(character_id).is_some() || states.outcome(token).is_some()
                });
                if terminal {
                    readiness.settled += 1;
                } else {
                    readiness
                        .pending
                        .push(format!("character:{token} (not yet decoded)"));
                }
            }
            // Nothing declares it; nothing will ever arrive. The sprites system
            // names the typo once. Not counted, so it cannot hold a reveal.
            CharacterSheetState::Unknown => {}
        }
    }
}

/// Demand the same list of sheets that the reveal barrier checks.
#[allow(clippy::too_many_arguments)]
pub fn demand_room_character_sheets(sprite_content: &crate::sprite_sheet::SpriteContent,
    room: &RoomSpec,
    names: &[String],
    assets: &mut GameAssets,
    catalog: &Platformer2dAssetCatalog,
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
    quality: &ResolvedVisualQuality,
    states: &mut crate::assets::materialization::CharacterLoadStates,
    registry: &crate::characters::prepared::PreparedCharacterRegistry,
    // The provider-authored sheets — passed for the same reason the
    // catalog is: this host names what a room stages, and the ENGINE decodes it.
    authored_sheets: &crate::sprite_sheet::character::sheets::AuthoredSheets,
    // Characters some body WEARS right now. They go everywhere the body goes,
    // so a retire must keep them — the room's placements never list the player.
    worn: &[String],
    // `Some(owners)` for the transition INTO this room (covered): every
    // realization whose character is not in `owners` — this room's cast, the
    // worn ones, the one-hop neighbours' casts — is retired here, under the
    // cover, and leaves memory with the room it was for. `None` for a
    // neighbour PREFETCH, which runs in the open: retiring the current room's
    // sheets there would draw placeholders live.
    retire_all_but: Option<&RoomResidencyOwners>,
) {
    // Every character is realized at the user's tier; the room has no say
    // (Jon, 2026-09-02: no lower tier for gallery previews). What a commit
    // decides is OWNERSHIP: who stays resident.
    let retired = match retire_all_but {
        Some(owners) => owners.retire_unused(assets, sprite_content, registry),
        None => Default::default(),
    };
    if !retired.is_empty() {
        bevy::log::info!(
            target: "crate::room_transition",
            "room '{}': retired {} character realization(s) no room, body or neighbour \
             owns before the reveal",
            room.id,
            retired.len(),
        );
    }
    // Submit DEMAND and let the engine decode it. The host names what this room
    // stages — that is content knowledge it legitimately has — but the decode
    // itself is the engine's, so every application gets it whether or not it has
    // a room-transition step at all.
    let mut demand = crate::characters::load_demand::CharacterLoadDemand::default();
    demand.request_all(names.iter().map(String::as_str));
    // A retired sheet this room or a worn body needs comes straight back (a
    // quality change between two commits can leave one at the wrong tier);
    // everything else stays retired: their actors left with the room, and the
    // next room that places one demands it then.
    let wanted: std::collections::BTreeSet<String> =
        names.iter().chain(worn.iter()).cloned().collect();
    let retired_but_wanted: Vec<String> = retired
        .into_iter()
        .filter(|id| wanted.contains(id))
        .collect();
    demand.request_all(retired_but_wanted.iter().map(String::as_str));
    crate::assets::materialization::materialize_character_demand(&sprite_content,
        &mut demand,
        states,
        &mut assets.characters,
        &mut assets.fx,
        authored_sheets,
        registry,
        catalog,
        asset_server,
        layouts,
        Some(&quality.budget),
    );
    // Every token is loaded by this call: the materializer drains the demand
    // it is handed (no start ration). A remainder used to be forwarded to the
    // global demand from here (2026-09-02, when the ration left all but one
    // character behind); there is none now. The reveal barrier waits on every
    // demanded character (`inspect_demanded_characters`).
}

/// The character ids that stay resident across a room commit: the destination's
/// cast, whatever a body wears, the one-hop neighbours' placed casts (the
/// prefetch decodes those in the open, and retiring them would only make it
/// decode them again), and every other CLAIM the caller knows — a match roster
/// names its fighters before any body wears them, a live actor's config names
/// the sprite it swapped to. A resident character page belongs to a
/// realization and a realization belongs to one of these owners; anything
/// else leaves with the room it was for. Canonical ids, because the table is
/// retired by id.
///
/// ⛔ THE ROSTER IS AN OWNER, found the hard way (2026-09-03): the Smash arena's
/// first-room commit retired the two fighters the roster had already demanded
/// — they are neither placed nor staged nor worn until they spawn — and their
/// sheets decoded again in the open after activation, re-binding the drawn
/// quads mid-match (`zero_duration_pump` caught the anchor shift).
pub struct RoomResidencyOwners {
    characters: BTreeSet<String>,
    bosses: BTreeSet<String>,
}

impl RoomResidencyOwners {
    fn retire_unused(
        &self,
        assets: &mut GameAssets,
        sprite_content: &crate::sprite_sheet::SpriteContent,
        registry: &crate::characters::prepared::PreparedCharacterRegistry,
    ) -> BTreeSet<String> {
        assets.boss_sprites.retain(|key, _| self.bosses.contains(key));
        let retired = assets.characters.retire_realizations_except(&self.characters);
        if !retired.is_empty() {
            // Two characters can use the same effect. Keep the union.
            let mut keep: BTreeSet<_> = crate::sprite_sheet::fx::core_fx_targets(sprite_content).collect();
            for (token, _) in assets.characters.resident_sheets() {
                let id = assets.characters.declared_id(token).unwrap_or(token);
                keep.extend(ambition_platformer2d_assets::character_sprites::character_fx_targets(
                    sprite_content, registry, id,
                ));
            }
            for target in assets.fx.targets() {
                if !keep.contains(target) {
                    assets.fx.remove(target);
                }
            }
        }
        retired
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn for_room<'a>(
        room_set: &RoomSet,
        room: &crate::world::rooms::LiveRoomDefinition,
        staged_actor_names: &[String],
        worn: &[String],
        claimed: impl IntoIterator<Item = &'a str>,
        encounter_waves: Option<&EncounterWaveBook>,
        catalog: Option<&crate::boss_encounter::BossCatalog>,
        live: Option<&ambition_sim_view::BossRenderIndex>,
    ) -> Self {
        let mut bosses = live_boss_keys(live);
        let mut include_bosses = |spec: &RoomSpec| {
            if let Some(catalog) = catalog {
                bosses.extend(crate::game_assets::boss_sheet_keys_for_room(spec, catalog));
            }
        };
        include_bosses(room.spec());
        let mut tokens = staged_actor_names.to_vec();
        tokens.extend(worn.iter().cloned());
        tokens.extend(claimed.into_iter().map(str::to_string));
        for address in room_set.neighbors_of(room) {
            let Ok(neighbor) = room_set.resolve(&address) else {
                continue;
            };
            include_bosses(neighbor.spec());
            tokens.extend(characters_at(neighbor.spec(), &[], &entrances_from(room, &neighbor)));
            tokens.extend(room_encounter_characters(neighbor.spec(), encounter_waves));
        }
        Self { characters: tokens.into_iter().collect(), bosses }
    }
}

/// When the device runs out of memory, give up the prefetched sheets.
/// A live body or a seat still owns its form and its skin.
pub fn release_prefetched_art(
    assets: Option<ResMut<GameAssets>>,
    content: Option<Res<crate::sprite_sheet::SpriteContent>>,
    cast: crate::characters::prepared::SessionCast,
    roster: Option<Res<crate::actor::MatchParticipantRoster>>,
    forms: bevy::prelude::Query<&crate::characters::actor::CharacterForm>,
    skins: bevy::prelude::Query<&crate::characters::actor::WornSkin>,
    live: Option<Res<ambition_sim_view::BossRenderIndex>>,
) {
    let (Some(mut assets), Some(content), Some(registry)) = (assets, content, cast.get()) else { return };
    let mut claims = residency_claims(roster.as_deref(), forms.iter());
    claims.extend(skins.iter().map(|skin| skin.id().to_owned()));
    let owners = RoomResidencyOwners {
        characters: claims.into_iter().collect(),
        bosses: live_boss_keys(live.as_deref()),
    };
    owners.retire_unused(&mut assets, &content, registry);
}

fn live_boss_keys(live: Option<&ambition_sim_view::BossRenderIndex>) -> BTreeSet<String> {
    live.into_iter().flat_map(|index| index.iter())
        .map(|(_, boss)| boss.behavior_id.to_ascii_lowercase().replace('-', "_"))
        .collect()
}

/// The residency claims that are neither a room's placements nor a worn
/// identity: the match roster's fighters and every live actor's worn character.
pub(crate) fn residency_claims<'a>(
    roster: Option<&crate::actor::MatchParticipantRoster>,
    actor_worn: impl IntoIterator<
        Item = &'a crate::characters::actor::CharacterForm,
    >,
) -> Vec<String> {
    let mut claims: Vec<String> = roster
        .into_iter()
        .flat_map(|roster| roster.participants.iter())
        .flat_map(|participant| std::iter::once(&participant.character).chain(participant.skin.iter()))
        .map(|id| id.as_str().to_string())
        .collect();
    claims.extend(actor_worn.into_iter().map(|worn| worn.id().to_string()));
    claims
}

fn visit_room_sprites(
    room: &RoomSpec,
    characters: &[String],
    assets: &GameAssets,
    visit: &mut RoomImageVisitor<'_>,
    boss_catalog: Option<&crate::boss_encounter::BossCatalog>,
) {
    // The static entity sheet set is small, shared by most rooms, and loaded as
    // the sandbox core. Including every present handle makes room reveal wait
    // for the common tiles/features it may instantiate without duplicating the
    // renderer's state-aware sprite-selection policy here.
    for &sprite in EntitySprite::ALL {
        if let Some(handle) = assets.entities.get(sprite) {
            visit_image(visit, format_args!("entity:{sprite:?}"), handle);
        }
    }

    for kind in crate::game_assets::room_prop_kinds(room).collect::<BTreeSet<_>>() {
        if let Some(asset) = assets.characters.prop_asset_for_kind(kind) {
            visit_character_asset(visit, format_args!("prop:{kind}"), asset);
        }
    }

    // Every vfx sheet the process has DEMANDED so far: the core set at boot,
    // plus the sheets a realized character owns (demanded the frame its sprite
    // realized, `character_sprites::demand_character_fx_sheets`). A fighter
    // revealed before its own effects decoded draws its first hit blank; the
    // manifest is rebuilt whenever a realization lands, so a late-realizing
    // cast member's sheet joins the barrier too.
    for target in assets.fx.targets() {
        if let Some(asset) = assets.fx.get(target) {
            visit_character_asset(visit, format_args!("fx:{target}"), asset);
        }
    }

    for character in characters {
        if let Some(asset) = assets.characters.sheet(character) {
            visit_character_asset(visit, format_args!("character:{character}"), asset);
        }
    }

    // No fallback-sheet row: §4.10 deleted the borrowed goblin sheet, so there is
    // no shared handle for the reveal barrier to wait on. An actor with no art of
    // its own draws the marked placeholder and says so.

    if !room.boss_spawns.is_empty() {
        if let Some(asset) = assets.boss.as_ref() {
            visit_boss_asset(visit, format_args!("boss:fallback"), asset);
        }
        let boss_keys = boss_catalog
            .map(|catalog| crate::game_assets::boss_sheet_keys_for_room(room, catalog))
            .unwrap_or_default();
        for key in boss_keys {
            if let Some(asset) = assets.boss_sprites.get(&key) {
                visit_boss_asset(visit, format_args!("boss:{key}"), asset);
            }
        }
    }
}

/// Request and describe all currently-known presentation handles needed before
/// revealing `room`.
///
/// Optional catalog entries that resolve to no handle remain legitimate
/// placeholder fallbacks and therefore do not enter the manifest. Once a
/// concrete handle exists, it is activation-critical: it must load successfully
/// before reveal, and a failed load fails the room transaction while the source
/// room remains authoritative.
pub(crate) fn build_room_asset_manifest(sprite_content: &crate::sprite_sheet::SpriteContent,
    room: &RoomSpec,
    props: &crate::game_assets::RoomPropSheets<'_>,
    staged_actor_names: &[String],
    assets: &mut GameAssets,
    catalog: &Platformer2dAssetCatalog,
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
    quality: &ResolvedVisualQuality,
    states: &mut crate::assets::materialization::CharacterLoadStates,
    registry: &crate::characters::prepared::PreparedCharacterRegistry,
    authored_sheets: &crate::sprite_sheet::character::sheets::AuthoredSheets,
    boss_catalog: Option<&crate::boss_encounter::BossCatalog>,
    worn: &[String],
    retire_all_but: Option<&RoomResidencyOwners>,
) -> (RoomAssetManifest, Vec<String>) {
    props.prepare(room, sprite_content, assets, catalog, asset_server, layouts, &quality.budget);
    ensure_parallax_layers_for_room(&sprite_content,
        assets,
        catalog,
        asset_server,
        &room.metadata,
        Some(&quality.budget),
    );
    crate::sprite_sheet::game_assets::ensure_room_liquid_motion(assets, catalog, asset_server, &room.metadata, &room.world.water_regions);
    for skin in room.door_skins().chain(room.look_zone_terrains()).filter_map(ParallaxTheme::from_key)
    {
        assets.room_dressing.ensure_theme_loaded(catalog, asset_server, skin);
    }
    // A room that authors a boss demands the dedicated boss sheets HERE, the
    // first time such a room is prepared — not at boot for every room (asset
    // open work 2: 30 MP resident in the hall for bosses it does not have).
    // The manifest below then lists them and the reveal waits on them.
    // The characters the room's bosses are drawn from (`BossSheetSpec::parts`)
    // are demanded and waited on with the room's own: a boss sheet drawn from
    // parts has no page of its own to wait on.
    let mut characters: Vec<String> = staged_actor_names.to_vec();
    if !room.boss_spawns.is_empty() {
        if let Some(boss_catalog) = boss_catalog {
            let keys = crate::game_assets::boss_sheet_keys_for_room(
                room,
                boss_catalog,
            );
            crate::game_assets::ensure_boss_sheets_loaded(&sprite_content,
                assets,
                boss_catalog,
                Some(&keys),
                catalog,
                asset_server,
                layouts,
                Some(&quality.budget),
            );
            for key in &keys {
                if let Some(id) = assets.boss_sprites.get(key).and_then(|boss| boss.spec.parts.clone()) {
                    if !characters.contains(&id) {
                        characters.push(id);
                    }
                }
            }
        }
    }
    demand_room_character_sheets(sprite_content,
        room,
        &characters,
        assets,
        catalog,
        asset_server,
        layouts,
        quality,
        states,
        registry,
        authored_sheets,
        worn,
        retire_all_but,
    );
    (describe_room_assets(room, &characters, assets, boss_catalog), characters)
}

/// Describe the handles already selected for an active room without mutating
/// the cache. Direct startup uses this after `load_game_assets` has loaded the
/// active room's parallax theme; room transitions use
/// [`build_room_asset_manifest`] because a target room may need lazy handle
/// creation first.
pub fn build_loaded_room_asset_manifest(
    room: &RoomSpec,
    staged_actor_names: &[String],
    assets: &GameAssets,
    boss_catalog: Option<&crate::boss_encounter::BossCatalog>,
) -> RoomAssetManifest {
    let characters = room_character_tokens(room, staged_actor_names);
    describe_room_assets(room, &characters, assets, boss_catalog)
}

fn visit_room_assets(
    room: &RoomSpec,
    characters: &[String],
    assets: &GameAssets,
    boss_catalog: Option<&crate::boss_encounter::BossCatalog>,
    visit: &mut RoomImageVisitor<'_>,
) {
    visit_room_sprites(room, characters, assets, visit, boss_catalog);
    // A theme with a corrupted state draws both (`ensure_parallax_layers_for_room`
    // loads both): a corrupted or balanced room waits for the second too.
    for (theme, composition) in assets.room_themes.backdrops_for_room(&room.metadata) {
        if let Some(layers) = assets.parallax_layers.loaded_composition(composition) {
            for &layer in ParallaxLayerAsset::ALL {
                if let Some(handle) = layers.get(layer) {
                    visit_image(visit, format_args!("parallax:{}:{}", theme.key(), layer.key()), handle);
                }
            }
        }
    }
    // The dressing of the room's theme is as much of the picture as the sky:
    // a room that shows before its skin is there shows flat blocks first.
    // So is the ground of each part with its own look.
    let looks = room.look_zone_terrains().into_iter().filter_map(ParallaxTheme::from_key);
    for named in ParallaxTheme::named_by_room_metadata(&room.metadata).into_iter().chain(looks) {
        for named in std::iter::once(named).chain(assets.room_themes.alternate(named)) {
            for &part in RoomDressingPart::ALL {
                // Optional motion has a static fallback. It must not turn a
                // failed decorative atlas load into a room-transition failure.
                if part.liquid_motion_kind().is_some() {
                    continue;
                }
                if let Some(handle) = assets.room_dressing.get(named, part) {
                    visit_image(
                        visit,
                        format_args!("room-dressing:{}:{}", named.key(), part.key()),
                        handle,
                    );
                }
            }
        }
    }
    for skin in room.door_skins().filter_map(ParallaxTheme::from_key) {
        for part in [RoomDressingPart::Door, RoomDressingPart::DoorOpening] {
            if let Some(handle) = assets.room_dressing.get(skin, part) {
                visit_image(visit, format_args!("door-skin:{}:{}", skin.key(), part.key()), handle);
            }
        }
    }

}

fn describe_room_assets(
    room: &RoomSpec,
    characters: &[String],
    assets: &GameAssets,
    boss_catalog: Option<&crate::boss_encounter::BossCatalog>,
) -> RoomAssetManifest {
    let mut draft = RoomManifestDraft::default();
    visit_room_assets(room, characters, assets, boss_catalog, &mut |label, image| draft.record(label, image));

    // Multiple authored names can intentionally resolve to the same handle.
    // Keep one deterministic label per runtime asset id so progress totals are
    // about actual loads rather than aliases.
    let mut seen = BTreeSet::<AssetId<Image>>::new();
    let dependencies = draft
        .by_label
        .into_iter()
        .filter_map(|(label, handle)| seen.insert(handle.id()).then_some(RoomAssetDependency {
            label,
            image: RoomAssetImage::Held(handle),
        }))
        .collect();

    RoomAssetManifest {
        room_id: room.id.clone(),
        dependencies,
        source_images: draft.source_images,
        unresolved: draft.unresolved.into_iter().collect(),
    }
}

impl RoomAssetManifest {
    /// Keep the proof if it still names the selected images in each slot.
    /// Check image identities without making labels or taking new handles.
    pub fn refresh_selection(
        &mut self,
        room: &RoomSpec,
        characters: &[String],
        assets: &GameAssets,
        boss_catalog: Option<&crate::boss_encounter::BossCatalog>,
    ) -> bool {
        let mut expected = self.source_images.iter();
        let mut matches = self.room_id == room.id;
        visit_room_assets(room, characters, assets, boss_catalog, &mut |_, image| {
            matches &= expected.next().copied() == Some(image.map(Handle::id));
        });
        if matches && expected.next().is_none() {
            return false;
        }
        *self = describe_room_assets(room, characters, assets, boss_catalog);
        true
    }
}

pub fn inspect_room_asset_manifest(
    asset_server: &AssetServer,
    images: Option<&Assets<Image>>,
    // ⛔ THIS App's fact, not the process's. The ledger is a `static` shared by
    // every App in the process; only the caller knows whether ITS App has a
    // render world that will ever stamp stage 3.
    render_world: RenderWorldPresent,
    // ⛔ AND THIS App's PREPARED SET, for the same reason one step further in.
    // `RenderWorldPresent` says whether this App draws; this says what it has
    // actually uploaded. The process ledger cannot answer the second question
    // either — asset ids are App-local and collide across Apps, so a sibling
    // App's upload was able to satisfy this App's reveal.
    prepared_here: Option<&AppGpuPreparedImages>,
    manifest: &RoomAssetManifest,
) -> RoomAssetReadiness {
    let mut readiness = RoomAssetReadiness {
        total: manifest.len(),
        ..Default::default()
    };
    // A required page with no realization can never settle, so it is terminal
    // the moment the manifest is built: counted as settled (nothing will ever
    // arrive for it) AND failed (the reveal must be refused). Waiting on it
    // instead would resurrect the permanent spinner this file was repaired for.
    for label in &manifest.unresolved {
        readiness.settled += 1;
        readiness.failed.push(label.clone());
    }
    for dependency in &manifest.dependencies {
        let asset_id = dependency.image.id();
        // `AssetServer` is authoritative only for handles it owns. A directly
        // inserted/procedural image has no server load state; for that case the main-world
        // `Assets<Image>` collection is the readiness authority.
        let inserted = match asset_server.get_load_state(asset_id) {
            Some(_) if asset_server.is_loaded_with_dependencies(asset_id) => true,
            Some(LoadState::Failed(_)) => {
                readiness.settled += 1;
                readiness.failed.push(dependency.label.clone());
                continue;
            }
            Some(LoadState::NotLoaded | LoadState::Loading | LoadState::Loaded) => false,
            None => images.is_some_and(|images| images.contains(asset_id)),
        };
        if !inserted {
            readiness.pending.push(dependency.label.clone());
            continue;
        }
        // Decoded and inserted. ⭐ AND UPLOADED, when a render world is there
        // to upload: a page whose GPU copy is still owed would otherwise be
        // prepared on the first frame AFTER the cover lifts — measured as every
        // sheet of the hall's reveal in one render frame. Waiting here turns
        // that frame into cover time. Headless (no render world) the term is
        // always false; see `AppGpuPreparedImages::is_awaiting_gpu`.
        //
        // ⛔ THE APP-LOCAL SET DECIDES; THE LEDGER ONLY MIRRORS. A missing set
        // beside a present render world is a composition the census plugin does
        // not build — it inserts both together — so the fallback exists to keep
        // today's behaviour rather than to be relied on, and it is the global
        // answer with the global flaw.
        let awaiting = match prepared_here {
            Some(prepared) => prepared.is_awaiting_gpu(asset_id.untyped(), render_world),
            None => crate::asset_manager::image_stages::ledger()
                .is_awaiting_gpu(asset_id.untyped(), render_world),
        };
        if awaiting {
            readiness
                .pending
                .push(format!("{} (gpu upload)", dependency.label));
        } else {
            readiness.settled += 1;
        }
    }
    readiness
}

impl RoomPreparationPrefetchState {
    pub(crate) fn classify_promotion(
        &mut self,
        identity: &PrefetchIdentity,
        manifest: &RoomAssetManifest,
        now: Option<Duration>,
    ) -> bool {
        match self.entries.get(identity, &manifest.room_id) {
            Some(entry) if entry.manifest == *manifest => {
                self.hits = self.hits.saturating_add(1);
                match (now, entry.settled_at) {
                    (Some(now), Some(settled_at)) => {
                        let lead = now.saturating_sub(settled_at);
                        bevy::log::debug!(
                            target: "crate::room_transition",
                            "promoted settled room asset prefetch for '{}' with {:.1} ms lead",
                            manifest.room_id,
                            lead.as_secs_f64() * 1000.0,
                        );
                    }
                    (Some(now), None) => {
                        let elapsed = now.saturating_sub(entry.requested_at);
                        bevy::log::debug!(
                            target: "crate::room_transition",
                            "promoted in-flight room asset prefetch for '{}' after {:.1} ms",
                            manifest.room_id,
                            elapsed.as_secs_f64() * 1000.0,
                        );
                    }
                    (None, _) => {
                        bevy::log::debug!(
                            target: "crate::room_transition",
                            "promoted room asset prefetch for '{}'",
                            manifest.room_id,
                        );
                    }
                }
                true
            }
            Some(_) => {
                self.stale_misses = self.stale_misses.saturating_add(1);
                self.misses = self.misses.saturating_add(1);
                bevy::log::debug!(
                    target: "crate::room_transition",
                    "discarded stale room asset prefetch for '{}'",
                    manifest.room_id,
                );
                false
            }
            None => {
                self.misses = self.misses.saturating_add(1);
                bevy::log::debug!(
                    target: "crate::room_transition",
                    "room asset prefetch miss for '{}'",
                    manifest.room_id,
                );
                false
            }
        }
    }
}

/// The manifest for the transition currently in flight, keyed by the engine's
/// transition `sequence`.
///
/// It lives here rather than on `ActiveRoomTransitionLoad` because a
/// `RoomAssetManifest` is a bag of Bevy asset ids under a resolved visual
/// quality — a fact about THIS host's presentation pipeline, which the engine
/// cannot name and has no use for. The engine owns the transaction and its
/// identity; the contributor owns its own evidence.
#[derive(Resource, Default, Debug)]
pub(crate) struct ContributedRoomAssets {
    sequence: Option<u64>,
    manifest: Option<RoomAssetManifest>,
    /// The destination whose selected images the poll verifies.
    room: Option<Arc<RoomSpec>>,
    /// Every character token the transition demanded; see `inspect_demanded_characters`.
    demanded_characters: Vec<String>,
    failed: bool,
    /// The quality the manifest's images were demanded under. Its answer covers
    /// only that selection: a change before authorization demands again and
    /// reopens the same work item (A7).
    selected_under: Option<ResolvedVisualQuality>,
    /// What the readiness gate is still waiting on, as the last poll found it:
    /// the read-only projection a loading screen names when it appears
    /// (`room_transition_presentation`).
    pending: Vec<String>,
}

impl ContributedRoomAssets {
    /// The activation-critical work the gate last found unsettled.
    pub(crate) fn pending(&self) -> &[String] {
        &self.pending
    }
}

/// Build the destination room's dependency set the first time the engine hands
/// this host a transition, and report the contributor's opening state.
///
/// This is the half of the old in-`begin_room_transition_load_system` block that
/// only a host can do. The engine declares the asset work item and leaves it
/// `Running` whenever `RoomTransitionAssetContributor` is installed; this system
/// is what installs that marker's promise.
#[allow(clippy::too_many_arguments)]
/// Run condition of [`contribute_room_transition_assets_system`]: a transition
/// is active, or the record of the last one still holds something to clear.
pub(crate) fn a_transition_is_active_or_contributed(
    transitions: Res<RoomTransitionLoadState>,
    contributed: Res<ContributedRoomAssets>,
) -> bool {
    transitions.active.is_some()
        || contributed.sequence.is_some()
        || contributed.manifest.is_some()
        || contributed.room.is_some()
        || !contributed.demanded_characters.is_empty()
}

/// Run condition of [`poll_room_transition_asset_readiness_system`]: a
/// transition is active.
pub(crate) fn a_transition_is_active(transitions: Res<RoomTransitionLoadState>) -> bool {
    transitions.active.is_some()
}

/// Whether two qualities select the same images: the sprite and background
/// tiers and which parallax layers draw. Other budget fields change how the
/// images are drawn, not which ones the room must load.
pub(crate) fn selects_the_same_images(a: &ResolvedVisualQuality, b: &ResolvedVisualQuality) -> bool {
    a.budget.sprites == b.budget.sprites
        && a.budget.backgrounds == b.budget.backgrounds
        && a.budget.parallax == b.budget.parallax
}

pub(crate) fn contribute_room_transition_assets_system(sprite_content: bevy::prelude::Res<crate::sprite_sheet::SpriteContent>,
    room_set: SessionWorldRef<RoomSet>,
    mut transitions: ResMut<RoomTransitionLoadState>,
    mut contributed: ResMut<ContributedRoomAssets>,
    mut context: RoomTransitionAssetContext,
    mut loads: ResMut<LoadCoordinator>,
    mut load_events: bevy::prelude::MessageWriter<LoadEvent>,
) {
    let Some(active) = transitions.active.as_mut() else {
        contributed.sequence = None;
        contributed.manifest = None;
        contributed.room = None;
        contributed.demanded_characters.clear();
        contributed.selected_under = None;
        contributed.failed = false;
        contributed.pending.clear();
        return;
    };
    let reselected = contributed.sequence == Some(active.sequence)
        && active.phase == RoomTransitionLoadPhase::AwaitingReadiness
        && match (&contributed.selected_under, context.quality.as_deref()) {
            (Some(before), Some(now)) => !selects_the_same_images(before, now),
            _ => false,
        }
        // A failed answer stays failed; only a pending or settled one reopens.
        && loads
            .snapshot(&active.barrier.load_id, &active.barrier.barrier_id)
            .is_some_and(|snapshot| {
                matches!(
                    snapshot.readiness,
                    crate::load::BarrierReadiness::Preparing | crate::load::BarrierReadiness::Ready
                )
            });
    if !reselected
        && (contributed.sequence == Some(active.sequence) || active.asset_readiness_complete)
    {
        return;
    }
    // A completed answer proved the old selection's images; the cover may still
    // be pending, so the new selection must be demanded and proved before
    // authorization. Same transaction, same work item: no construction restart.
    active.asset_readiness_complete = false;
    active.asset_ready_at = None;
    active.last_asset_progress = None;
    contributed.sequence = Some(active.sequence);
    contributed.selected_under = context.quality.as_deref().cloned();
    contributed.manifest = None;
    contributed.failed = false;
    contributed.pending.clear();

    let mut worn: Vec<String> = context
        .worn
        .iter()
        .map(|worn| worn.0.as_str().to_string())
        .collect();
    context.join_art.include_next_seat(&mut worn, false);
    let (
        Some(assets),
        Some(catalog),
        Some(asset_server),
        Some(layouts),
        Some(quality),
        Some(character_load_states),
    ) = (
        context.assets.as_deref_mut(),
        context.catalog.as_deref(),
        context.asset_server.as_deref(),
        context.layouts.as_deref_mut(),
        context.quality.as_deref(),
        context.character_load_states.as_deref_mut(),
    )
    else {
        // The marker promised an answer this host cannot give. Say so instead of
        // stalling the barrier forever.
        active.asset_readiness_complete = true;
        set_room_transition_work_state(
            &mut loads,
            &mut load_events,
            &active.barrier.load_id,
            active.asset_work_id.clone(),
            LoadWorkState::Skipped,
        );
        return;
    };

    let prepared_characters = context
        .prepared_characters
        .get()
        .cloned()
        .unwrap_or_default();

    let Some(target) = active.target_room.as_ref() else {
        return;
    };
    let target_spec = target.spec();

    // the browser recorded NOTHING here, and this is the burst that most
    // needed measuring: `build_room_asset_manifest` STAGES the whole cast
    // synchronously (Hall of Characters stages 129 distinct ones) and realizes
    // them one per frame from then on.
    // `bevy::platform::time::Instant` is sub-frame on wasm and native alike.
    let manifest_started = bevy::platform::time::Instant::now();
    let mut claimed: Vec<String> =
        residency_claims(context.roster.as_deref(), context.actor_worn.iter());
    let waves = context.encounter_waves.as_deref();
    let entries: Vec<_> = active.intent.transfers().map(|transfer| {
        let arrival = &transfer.arrival;
        arrival.point().or_else(|| target.arrival_at(arrival.through_zone()?))
            .unwrap_or(target_spec.world.spawn).x
    }).collect();
    let staged = active.construction_plan.as_ref().map(|plan| {
        plan.content_staged_names(|x| near_any_entry(target_spec, &entries, x))
    }).unwrap_or_default();
    let mut additional_characters = characters_at(target_spec, &staged, &entries);
    additional_characters.extend(room_encounter_characters(target_spec, waves));
    claimed.extend(context.skins.iter().map(|skin| skin.id().to_owned()));
    let owners = RoomResidencyOwners::for_room(
        &room_set,
        target,
        &additional_characters,
        &worn,
        claimed.iter().map(String::as_str),
        waves,
        context.boss_catalog.as_deref(),
        context.live_bosses.as_deref(),
    );
    let (manifest, demanded) = build_room_asset_manifest(&sprite_content,
        target_spec,
        &context.props,
        &additional_characters,
        assets,
        catalog,
        asset_server,
        layouts,
        quality,
        character_load_states,
        &prepared_characters,
        &context.authored_sheets,
        context.boss_catalog.as_deref(),
        &worn,
        Some(&owners),
    );
    active.asset_manifest_duration = Some(manifest_started.elapsed());
    let now = context.real_time.as_deref().map(|time| time.elapsed());
    // The prefetch was promoted or missed at the opening build; a reselection
    // is not a second promotion.
    if let Some(cache) = context.prefetch.as_deref_mut().filter(|_| !reselected) {
        let assets_promoted = cache.classify_promotion(
            &PrefetchIdentity::new(
                active.content_epoch,
                active.session_scope,
                &active.source_room_id,
            ),
            &manifest,
            now,
        );
        active.prefetch_hit &= assets_promoted;
    }
    contributed.room = Some(Arc::new(target_spec.clone()));
    contributed.demanded_characters = demanded;
    contributed.manifest = Some(manifest);
}

/// Poll the active transition's concrete room dependency set and publish real
/// unit progress into its required load work.
pub(crate) fn poll_room_transition_asset_readiness_system(
    asset_server: Res<AssetServer>,
    images: Option<Res<Assets<Image>>>,
    render_world: Option<Res<RenderWorldPresent>>,
    prepared_here: Option<Res<AppGpuPreparedImages>>,
    assets: Option<Res<GameAssets>>,
    boss_catalog: Option<Res<crate::boss_encounter::BossCatalog>>,
    character_load_states: Option<
        Res<crate::assets::materialization::CharacterLoadStates>,
    >,
    time: Res<Time<Real>>,
    mut transitions: ResMut<RoomTransitionLoadState>,
    mut contributed: ResMut<ContributedRoomAssets>,
    mut loads: ResMut<LoadCoordinator>,
    mut load_events: bevy::prelude::MessageWriter<LoadEvent>,
) {
    let Some(active) = transitions.active.as_mut() else {
        return;
    };
    if active.phase != RoomTransitionLoadPhase::AwaitingReadiness
        || contributed.sequence != Some(active.sequence)
        || contributed.failed
    {
        return;
    }
    let selection_may_change = assets.as_ref().is_some_and(|assets| assets.is_changed())
        || boss_catalog.as_ref().is_some_and(|catalog| catalog.is_changed());
    let ContributedRoomAssets { manifest, room, demanded_characters, .. } = &mut *contributed;
    let (Some(manifest), Some(room), Some(assets)) = (manifest, room, assets.as_deref()) else {
        return;
    };
    if selection_may_change && manifest.refresh_selection(room, demanded_characters, assets, boss_catalog.as_deref()) {
        active.asset_readiness_complete = false;
        active.asset_ready_at = None;
        active.last_asset_progress = None;
    }
    let mut readiness = inspect_room_asset_manifest(
        &asset_server,
        images.as_deref(),
        RenderWorldPresent::from_option(render_world.as_deref()),
        prepared_here.as_deref(),
        manifest,
    );
    inspect_demanded_characters(demanded_characters, assets, character_load_states.as_deref(), &mut readiness);
    if !readiness.failed.is_empty() {
        let detail = format!(
            "room '{}' failed to load {} activation-critical asset(s): {}",
            active.target_room_id(),
            readiness.failed.len(),
            readiness.failed.join(", "),
        );
        set_room_transition_work_state(
            &mut loads,
            &mut load_events,
            &active.barrier.load_id,
            active.asset_work_id.clone(),
            LoadWorkState::Failed(
                LoadFailure::new(
                    "The destination room's visuals could not be loaded.",
                    detail.clone(),
                )
                .retryable(true),
            ),
        );
        active.observe_asset_progress(readiness.settled, readiness.total, time.elapsed());
        active.asset_readiness_complete = true;
        contributed.failed = true;
        bevy::log::error!(target: "crate::room_transition", "{detail}");
        return;
    }

    if contributed.pending != readiness.pending {
        contributed.pending.clone_from(&readiness.pending);
    }
    if !readiness.is_ready() {
        active.asset_readiness_complete = false;
        active.asset_ready_at = None;
    }
    if active.observe_asset_progress(readiness.settled, readiness.total, time.elapsed()) {
        let state = if readiness.is_ready() {
            LoadWorkState::Complete
        } else {
            LoadWorkState::Running {
                progress: Some(UnitProgress::new(
                    readiness.settled as f32,
                    readiness.total.max(1) as f32,
                )),
            }
        };
        set_room_transition_work_state(
            &mut loads,
            &mut load_events,
            &active.barrier.load_id,
            active.asset_work_id.clone(),
            state,
        );
    }

    if readiness.is_ready() {
        active.asset_readiness_complete = true;
        active.asset_ready_at.get_or_insert_with(|| time.elapsed());
        return;
    }

    // SAY WHAT IT IS WAITING FOR. `readiness.pending` names every activation-critical asset
    // that has not settled, and this poll computed it and threw it away every frame while the
    // foreground showed 99% — a number that means only *"not Ready"*, because
    // `LoadPresentationModel` clamps an un-Ready barrier to `0.999`.
    //
    // once per stall, not once per frame. The names are stable while the
    // barrier is stuck, so repeating them is the log spam this file has been
    // burned by before; a barrier that starts moving again clears the flag above
    // and earns a fresh report if it stalls again.
    let stalled_for = active
        .asset_progress_since
        .map(|since| time.elapsed().saturating_sub(since))
        .unwrap_or_default();
    if active.asset_stall_report.is_none() && stalled_for >= ASSET_READINESS_STALL_REPORT {
        let report = asset_stall_report(
            active.target_room_id(),
            stalled_for,
            &readiness.pending,
            readiness.total,
        );
        bevy::log::warn!(target: "crate::room_transition", "{report}");
        active.asset_stall_report = Some(report);
    }
}

/// The explanation a stalled barrier owes: the room, how long, and the NAMES
/// of what is outstanding — a stall report that says only "still waiting" is
/// the 99% problem with more words. Pure, so the naming contract is tested
/// without a composition whose loads never finish (there is none: images
/// decode in every host now that the no-window builder finishes its plugins).
pub(crate) fn asset_stall_report(
    target_room_id: &str,
    stalled_for: Duration,
    pending: &[String],
    total: usize,
) -> String {
    const NAMED: usize = 12;
    let named = pending
        .iter()
        .take(NAMED)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let and_more = pending.len().saturating_sub(NAMED);
    format!(
        "room '{target_room_id}' has been waiting {:.1}s for {} of {total} activation-critical \
         asset(s) and has not settled one in that time. Still pending: {named}{}",
        stalled_for.as_secs_f32(),
        pending.len(),
        if and_more > 0 {
            format!(" (+{and_more} more)")
        } else {
            String::new()
        },
    )
}

/// How long a room's asset barrier may sit at the SAME settled count before it
/// owes an explanation.
///
/// not a timeout — nothing is cancelled and no transition fails. A slow
/// connection legitimately spends this long on a large room, and the report is
/// how a maintainer tells that apart from a barrier that will never move. Chosen
/// well above an ordinary covered transition (sub-second on a warm desktop) so a
/// healthy load never files one.
const ASSET_READINESS_STALL_REPORT: Duration = Duration::from_secs(5);

/// Maximum number of one-hop rooms prefetched, for all the live rooms together.
///
/// Excess neighbors are skipped as complete rooms rather than partially
/// prefetched because cached manifests are promoted only when complete. Four
/// covers ordinary corridor/lab branching while bounding uncovered decode work
/// at high-degree hubs.
///
/// It is the TOTAL, not a number for each live room: the bound is on the
/// decode work that has no cover, and a second live room does not make more
/// of that work acceptable. [`neighbour_prefetch_set`] divides it.
const NEIGHBOR_PREFETCH_ROOM_BUDGET: usize = 4;

/// The rooms the neighbour prefetch prepares, in the order it prepares them.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct NeighbourPrefetchSet {
    /// A room to prepare, and the live rooms it is a neighbour of, by
    /// address.
    pub(crate) rooms: Vec<(String, Vec<String>)>,
    /// The neighbours that the budget left out.
    pub(crate) skipped: usize,
}

/// Divide `budget` rooms between the live rooms, in turn: the first neighbour of each live room, then the second
/// of each, until the budget is used. A live room's neighbours are taken
/// nearest door first from where its players stand (`standing`, by live room:
/// `RoomSet::neighbors_nearest_first`), so the room a player walks toward is
/// prepared before they reach its door.
///
/// One live room gets the first `budget` of its neighbours. A room that is a
/// neighbour of two live rooms is one room of the budget, and it names the two.
///
/// `first` are the pairs `(source, target)` that a player goes at through an
/// open boundary: they come before all the others.
///
/// ⛔ A NEIGHBOUR THAT IS LIVE IS NOT IN THE SET. A crossing into a live room
/// joins it and builds no room, so its plan is work that nothing uses. Two
/// live rooms that are neighbours of each other each had the other as a
/// first neighbour, and two of the four rooms of the budget were live rooms
/// (`a_live_neighbour_gets_no_prefetched_plan`).
pub(crate) fn neighbour_prefetch_set(
    rooms: &RoomSet,
    live: &[crate::world::rooms::LiveRoomDefinition],
    budget: usize,
    standing: &BTreeMap<String, Vec<crate::engine_core::Vec2>>,
    first: &BTreeSet<(String, String)>,
) -> NeighbourPrefetchSet {
    let neighbours = live
        .iter()
        .map(|room| {
            let at = standing.get(room.id()).map_or(&[][..], Vec::as_slice);
            let mut neighbours = rooms.neighbors_nearest_first(room, at);
            neighbours.retain(|neighbour| !live.iter().any(|live| live.id() == neighbour));
            neighbours
        })
        .collect::<Vec<_>>();
    let deepest = neighbours.iter().map(Vec::len).max().unwrap_or(0);
    let mut set = NeighbourPrefetchSet {
        rooms: Vec::new(),
        skipped: 0,
    };
    let mut left_out = BTreeSet::new();
    // The rooms that a walk leads to first. The sky over a room is a
    // neighbour of every outdoor room, and takes only what they leave.
    // A body that goes at it now comes before them all.
    for (pass, rank) in (0..3).flat_map(|pass| (0..deepest).map(move |rank| (pass, rank))) {
        for (source, neighbours) in live.iter().zip(&neighbours) {
            let Some(target) = neighbours.get(rank).filter(|target| {
                let gone_at = first.contains(&(source.id().to_string(), (*target).clone()));
                pass == if gone_at { 0 } else if rooms.only_across_a_boundary(source, target) { 2 } else { 1 }
            }) else {
                continue;
            };
            let source = source.id().to_string();
            if let Some((_, sources)) = set.rooms.iter_mut().find(|(room, _)| room == target) {
                if !sources.contains(&source) {
                    sources.push(source);
                }
            } else if set.rooms.len() < budget {
                set.rooms.push((target.clone(), vec![source]));
            } else {
                left_out.insert(target.clone());
            }
        }
    }
    set.skipped = left_out.len();
    set
}

/// Speculatively prepare construction plans and poll exact asset manifests for graph-neighbor
/// rooms. The cache is bounded to the outgoing neighbors of the live rooms.
/// Promotion is an equality check against a freshly-derived manifest, so stale
/// content or quality variants are never trusted.
///
/// ⭐ IT READS EACH LIVE ROOM. It read the sole live room, so with two live
/// rooms it did not run, and each crossing took the covered path with no
/// prepared plan (`each_live_room_keeps_the_plans_of_its_own_neighbours`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn prefetch_neighbor_room_preparation_system(
    room_set: crate::world::rooms::LiveRoomSpecs,
    content_epoch: Res<crate::runtime::room_transition::RoomTransitionContentEpoch>,
    placement_lowering: Res<
        crate::construction::placements::PlacementLoweringRegistry,
    >,
    content_staging: Res<RoomContentStagingRegistry>,
    character_catalog: Res<
        crate::characters::actor::character_catalog::CharacterCatalog,
    >,
    // PAIRED with the recipes because a Bevy system stops at sixteen
    // params, the same reason the covered transition path groups them. The
    // authorities travel together anyway: a placement names a character and may
    // name the policy that drives it.
    (
        construction_recipes,
        active_binding,
        brain_profiles,
        mut plan_prefetch,
    ): (
        Res<crate::construction::ActorConstructionRegistry>,
        // ⛔ ON THE SESSION ROOT — see `ActiveContentBinding`.
        Option<
            crate::platformer::lifecycle::SessionWorldRef<
                crate::publication::ActiveContentBinding,
            >,
        >,
        Option<
            Res<crate::characters::actor::character_catalog::BrainProfileRegistry>,
        >,
        // ⛔⛤ THE DEVELOPER KNOBS USED TO RIDE HERE, so a plan built without
        // the override and a transition built with it could not disagree about
        // the cast. They come from the GENERATION now and there is nowhere
        // else to read them, so the two cannot disagree by construction — see
        // `GenerationMechanics`.
        ResMut<RoomConstructionPlanPrefetch>,
    ),
    mut assets: ResMut<GameAssets>,
    catalog: Res<Platformer2dAssetCatalog>,
    // Grouped because they are one question — is this dependency ready, and for
    // an App with which render world — and because a Bevy system stops at
    // sixteen params.
    (asset_server, images, render_world, prepared_here): (
        Res<AssetServer>,
        Option<Res<Assets<Image>>>,
        Option<Res<RenderWorldPresent>>,
        // Grouped with the render-world fact because they are one question:
        // does this App draw, and has it uploaded THIS image.
        Option<Res<AppGpuPreparedImages>>,
    ),
    (
        mut layouts,
        mut character_load_states,
        frozen_cast,
        authored_sheets,
        (generation, frozen_bosses),
        encounter_waves,
    ): (
        ResMut<Assets<TextureAtlasLayout>>,
        // Grouped with `layouts` to stay under Bevy's SystemParam arity limit.
        ResMut<crate::assets::materialization::CharacterLoadStates>,
        // The cast the running session was frozen with: the door builds the
        // room from it, so the prefetch demands that cast's sheets.
        Option<Res<crate::characters::prepared::ActiveSessionCast>>,
        Res<crate::sprite_sheet::character::sheets::AuthoredSheets>,
        // ⛔⛤ **THE PREFETCH MUST READ THE SAME GENERATION THE REAL TRANSITION
        // DOES.** A plan is promoted only if it was prepared against what the
        // world holds at the door; a prefetch built from the App's registries
        // while the door builds from the session's frozen ones is a cache whose
        // entries can never be right — a silent, permanent miss at best, and a
        // promoted plan built from the wrong cast at worst.
        (
            Option<Res<crate::construction::mechanics::SessionMechanics>>,
            // And the boss catalog frozen with them, for the same reason.
            Option<Res<ambition_boss_encounter::ActiveSessionBosses>>,
        ),
        Option<Res<EncounterWaveBook>>,
    ),
    // Grouped to stay under Bevy's SystemParam arity limit: where the players
    // stand ranks the neighbours (`neighbour_prefetch_set`).
    (quality, props, drivers): (
        Res<ResolvedVisualQuality>,
        crate::game_assets::RoomPropSheets,
        crate::doors_in_reach::Goers,
    ),
    time: Res<Time<Real>>,
    active_session: Option<Res<ActiveSessionScope>>,
    mut cache: ResMut<RoomPreparationPrefetchState>,
) {
    let empty_registry =
        crate::characters::prepared::PreparedCharacterRegistry::default();
    // ⛔ THE SAME READ THE DOOR MAKES. See the param's own note.
    // ⛔⛤ **A PREFETCH IS PROMOTED INTO A LIVE DOOR, SO IT REFUSES ON THE SAME
    // TERMS.** The transition accepts a cached plan without re-checking the
    // generation — the plan was prepared while one WAS live — so a prefetch that
    // built from the App's registries in a shell composition would reintroduce
    // the very fallback the door now refuses, laundered through the cache.
    let frozen_bosses_changed = frozen_bosses.as_ref().is_some_and(|bosses| bosses.is_changed());
    let Some(mechanics) =
        crate::construction::mechanics::GenerationMechanics::for_live_session(
            generation.as_deref(),
            frozen_cast.as_deref(),
            frozen_bosses.as_deref().map(|bosses| bosses as &dyn crate::construction::RoleRowPlanner),
        )
    else {
        // No prefetch this frame. The door prepares its own plan, and refuses for
        // the same reason if the generation is still missing when it gets there.
        cache.entries.clear();
        cache.selected_targets.clear();
        return;
    };
    let sprite_content = mechanics.sprite_content();
    let rooms = room_set.rooms();
    // Sorted, and each definition one time: the order divides the budget, so
    // it must not come from the order of a query.
    let mut live_rooms = room_set.live_definitions().cloned().collect::<Vec<_>>();
    live_rooms.sort_by(|a, b| a.id().cmp(b.id()));
    live_rooms.dedup();
    let Some(first_live_room) = live_rooms.first() else {
        cache.selected_targets.clear();
        // No live room: nothing to be a neighbour of. The entries stay, as
        // they did while this system did not run without a live room.
        return;
    };
    let session_scope = active_session.as_deref().and_then(|scope| scope.current());
    let Some(spawn_scope) =
        crate::platformer::lifecycle::SessionSpawnScope::for_optional_active_session(
            active_session.as_deref(),
        )
    else {
        cache.entries.clear();
        cache.selected_targets.clear();
        return;
    };
    // ⛔⛔ ONE IDENTITY, STATED ONCE, AND BOTH CACHES TAKE IT. The asset-side
    // state and the engine's plan cache are keyed by the SAME triple, and while
    // each kept its own copy only this one was ever set: the plan cache sat at
    // its default for the life of a session and the first transition's `promote`
    // cleared every plan in it. See `prefetch.rs`'s module note.
    //
    // One identity for each live room: the world is the same in all of them,
    // and the source room is the key of the entries of that room.
    let identity_of = |source: &str| PrefetchIdentity::new(content_epoch.get(), session_scope, source);
    let world_changed = cache.entries.adopt(&identity_of(first_live_room.id()));
    let refresh_manifests = world_changed
        || room_set.is_changed()
        || placement_lowering.is_changed()
        || content_staging.is_changed()
        || character_catalog.is_changed()
        || frozen_bosses_changed
        || encounter_waves.as_ref().is_some_and(|waves| waves.is_changed())
        || catalog.is_changed()
        || quality.is_changed();

    // THE NEIGHBOURHOOD IS BOUNDED, and the reason is the shape of this
    // world rather than a general principle about prefetching. See
    // [`NEIGHBOR_PREFETCH_ROOM_BUDGET`].
    let mut standing: BTreeMap<String, Vec<crate::engine_core::Vec2>> = BTreeMap::new();
    let mut players: BTreeMap<&str, Vec<crate::doors_in_reach::Goer>> = BTreeMap::new();
    for (body, goer) in drivers.iter() {
        if let Some(definition) = room_set.definition_of(body) {
            standing.entry(definition.id().to_string()).or_default().push(goer.at);
            players.entry(definition.id()).or_default().push(goer);
        }
    }
    let first = live_rooms.iter()
        .filter_map(|source| Some((source, players.get(source.id())?)))
        .flat_map(|(source, goers)| {
            rooms.neighbors_of(source).into_iter()
                .filter(|target| crate::doors_in_reach::goes_at_a_boundary(source, target, goers))
                .map(|target| (source.id().to_string(), target))
        })
        .collect();
    let prefetch = neighbour_prefetch_set(rooms, &live_rooms, NEIGHBOR_PREFETCH_ROOM_BUDGET, &standing, &first);
    // What is prepared already stays while its room has a share of the budget, so
    // a player who turns back finds it ready.
    let approached = |target: &str, sources: &[String]| {
        live_rooms.iter().filter(|source| sources.iter().any(|id| id == source.id())).any(|source| {
            crate::doors_in_reach::door_is_approached(source, target, players.get(source.id()).map_or(&[][..], Vec::as_slice))
        })
    };
    cache.selected_targets = prefetch.rooms.iter()
        .filter(|(target, sources)| {
            approached(target, sources) || sources.iter().any(|source| cache.entries.peek(source, target).is_some())
        })
        .map(|(target, _)| target.clone()).collect();
    if prefetch.skipped > 0 {
        // NOT silent. A cap that quietly drops work reads as "everything is
        // prefetched" to the next person measuring a transition. Information,
        // not a warning: the budget doing its job is not a problem.
        bevy::log::info_once!(
            target: "crate::room_transition",
            "the live room(s) [{}] have more neighbours than the prefetch budget; prefetching \
             preparation for {} and skipping {}. Those rooms take the ordinary covered \
             transition path instead (correct, just not preloaded). A hub with a large \
             fan-out is the case this budget exists for — see NEIGHBOR_PREFETCH_ROOM_BUDGET.",
            live_rooms
                .iter()
                .map(|room| room.id())
                .collect::<Vec<_>>()
                .join(", "),
            prefetch.rooms.len(),
            prefetch.skipped,
        );
    }
    // ⛔ THE RETIREMENT. An entry stays only while its source room is live and
    // its target is in that room's share of the budget. A crossing does not
    // clear the entries of a room, so this is where the plans of a room that
    // is no longer live go.
    let wanted = prefetch
        .rooms
        .iter()
        .flat_map(|(target, sources)| {
            sources.iter().map(|source| (source.as_str(), target.as_str()))
        })
        .collect::<BTreeSet<_>>();
    cache
        .entries
        .retain(|source, target| wanted.contains(&(source, target)));
    plan_prefetch.retain(|source, target| wanted.contains(&(source, target)));

    if refresh_manifests {
        cache.stale = prefetch.rooms.iter().map(|(target, _)| target.clone()).collect();
    }
    // ⭐ ONE NEIGHBOUR A FRAME. A plan and a manifest are 10 ms and more for a
    // room with a cast, and a room with four neighbours prepared them all in
    // the frame the player came in: the 44 ms hitch of
    // `prefetch_neighbor_room_preparation_system` (Tracy, 2026-10-18). The
    // neighbours are taken nearest door first, so the room a player walks
    // toward is ready first; a door taken before its room's turn takes the
    // ordinary covered transition, as a door with no prefetch does.
    let mut prepared_this_frame = false;
    for (target, sources) in &prefetch.rooms {
        let stale = cache.stale.contains(target);
        if !stale
            && sources.iter().all(|source| {
                cache
                    .entries
                    .peek(source, target)
                    .is_some_and(|entry| entry.plan_published)
            })
        {
            continue;
        }
        if !approached(target, sources) {
            continue;
        }
        if prepared_this_frame {
            break;
        }
        prepared_this_frame = true;
        cache.stale.remove(target);
        // The one room this frame prepares is the one this frame resolves.
        let Ok(definition) = rooms.resolve(target) else {
            continue;
        };
        let room = definition.spec();
        cache.preparations = cache.preparations.saturating_add(1);
        let construction_plan =
            match crate::publication::RoomConstructionPlan::prepare_definition(
                definition.clone(),
                &placement_lowering,
                &content_staging,
                mechanics.bosses(),
                spawn_scope,
                // Prefetched plans state the LIVE binding too: if a hot reload
                // moves the session to a new generation before this plan
                // commits, the boundary refuses the stale prefetch — which is
                // exactly the invalidation the cache needs.
                //
                // An absent prepared registry is an EMPTY cast, not an exemption, so every
                // neighbour containing a character-built body failed preflight, was forgotten, and
                // was re-prepared from scratch on the next frame — a whole `RoomConstructionPlan`
                // per neighbour per frame, thrown away, for as long as you stood there. It also
                // meant the prefetch never covered exactly the rooms that cost the most to prepare.
                crate::publication::construction::ActorConstructionContext::for_live_room_construction(
                    &construction_recipes,
                    &character_catalog,
                    &mechanics,
                    // ⛔ THE ACTIVE GENERATION, for the same reason the transition
                    // road states it — a prefetched neighbour is built from the
                    // content already running, so that content is its provenance.
                    // See `room_transition/loading.rs`: "publishes no content" is
                    // a fact about the boundary, not about the stamp.
                    crate::publication::ActiveContentBinding::live_or(
                        active_binding.as_deref().map(|binding| &**binding),
                        crate::platformer::construction::ContentBinding::content_unstated(
                            crate::engine_core::ContentEpoch(content_epoch.get()),
                        ),
                    ),
                    brain_profiles.as_deref(),
                    // THE PREFETCH DELIBERATELY REMEMBERS NOTHING, and
                    // the promotion check is what makes that safe: a plan
                    // states the dispositions it was prepared against, and the
                    // transition refuses to promote one prepared against
                    // anything but what the world remembers at the door. So
                    // while a body is carrying an authored object, every
                    // neighbour plan is a MISS and the transition prepares a
                    // fresh one — correct, one preparation, and no cache
                    // keyed on a value that changes when somebody bends down.
                    //
                    // AND THAT MISS IS NO LONGER TRANSIENT. Cross-room reinstatement made a
                    // `Placed` row visible to EVERY room's outlook — `Reinstated` where the
                    // object lies, `Suppressed` everywhere else, because those are one decision
                    // — so an object put down anywhere disables this cache for the whole world
                    // for the rest of the session, not just for the room holding it.
                    // Correctness is unaffected; what is lost is the preloading.
                    // ⛔⛔ AND A CHECKPOINT RESTORE'S SAFETY RESTS ON THIS `None`.
                    // Every cached plan therefore carries the DEFAULT outlook,
                    // and `promote` refuses a plan whose outlook differs from
                    // the one it is handed — which since A1c/3a is the outlook of
                    // the operation's PINNED continuity, not the live ledger. So
                    // a cached plan can only be promoted for a reconstruction
                    // that is ALSO about nothing, which is what an empty-outlook
                    // plan is correct for. Filling this in to raise the hit rate
                    // dissolves that argument: see
                    // `every_prefetched_plan_carries_an_empty_occurrence_outlook`,
                    // and the acceptance row it closes in
                    // `docs/systems/checkpoint-restoration.md`.
                    None,
                ),
            ) {
                Ok(plan) => plan,
                Err(error) => {
                    for source in sources {
                        cache.entries.remove(source, &room.id);
                        plan_prefetch.forget(source, &room.id);
                    }
                    bevy::log::warn!(
                        target: "crate::room_transition",
                        "could not prefetch construction for neighbor room '{}': {error}",
                        room.id,
                    );
                    continue;
                }
            };
        let entries: Vec<_> = live_rooms.iter()
            .filter(|source| sources.iter().any(|id| id == source.id()))
            .flat_map(|source| entrances_from(source, &definition))
            .collect();
        let staged = construction_plan.content_staged_names(|x| near_any_entry(room, &entries, x));
        let mut staged_names = characters_at(room, &staged, &entries);
        staged_names.extend(room_encounter_characters(room, encounter_waves.as_deref()));
        let (mut manifest, _) = build_room_asset_manifest(&sprite_content,
            room,
            &props,
            &staged_names,
            &mut assets,
            &catalog,
            &asset_server,
            &mut layouts,
            &quality,
            &mut character_load_states,
            mechanics.characters().unwrap_or(&empty_registry),
            &authored_sheets,
            frozen_bosses.as_deref().map(|bosses| &bosses.0),
            &[],
            None,
        );
        manifest.release_images();
        // ONE plan and ONE manifest for the room, published for each live room
        // it is a neighbour of.
        let construction_plan = Arc::new(construction_plan);
        for source in sources {
            let identity = identity_of(source);
            let replace = stale
                || cache
                    .entries
                    .peek(identity.source_room_id(), &room.id)
                    .map_or(true, |entry| {
                        entry.manifest != manifest || !entry.plan_published
                    });
            if replace {
                plan_prefetch.publish(&identity, &room.id, Arc::clone(&construction_plan));
                cache.entries.insert(
                    &identity,
                    &room.id,
                    PrefetchedRoomPreparation {
                        manifest: manifest.clone(),
                        plan_published: true,
                        requested_at: time.elapsed(),
                        settled_at: None,
                    },
                );
            }
        }
    }

    for entry in cache.entries.values_mut() {
        if entry.settled_at.is_some() {
            continue;
        }
        if inspect_room_asset_manifest(
            &asset_server,
            images.as_deref(),
            RenderWorldPresent::from_option(render_world.as_deref()),
            prepared_here.as_deref(),
            &entry.manifest,
        )
        .is_terminal()
        {
            entry.settled_at = Some(time.elapsed());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `init_asset` is a trait method, and this module imports Bevy by name
    // rather than by prelude glob — so the trait has to be named too.
    use bevy::asset::AssetApp;
    use bevy::prelude::App;

    #[test]
    fn room_preparation_demands_each_placed_and_staged_character() {
        use bevy::ecs::system::SystemState;
        use crate::entity_catalog::placements::InteractableSpec;
        use ambition_platformer2d_world::placements::PlacementRecord;
        use crate::engine_core::Aabb;
        use crate::world::prelude::{AuthoredWorld, Vec2};

        let mut app = App::new();
        app.add_plugins(bevy::app::TaskPoolPlugin::default());
        app.add_plugins(bevy::asset::AssetPlugin::default());
        let sprite_content = crate::sprite_sheet::test_support::shared_sprites();
        let catalog = Platformer2dAssetCatalog::new(
            crate::asset_manager::AmbitionAssetCatalog::new(Default::default()),
            crate::asset_manager::profile::AssetProfile::AndroidBundle,
        );
        let world = AuthoredWorld::new("Demand", Vec2::splat(320.0), Vec2::splat(64.0), vec![]);
        let mut room = RoomSpec::new("demand", world);
        for id in ["placed_a", "placed_b"] {
            room.placements.push(PlacementRecord::new(
                id,
                PlacementSchema::Interactable(InteractableSpec::new("Talk", InteractionKindSpec::Npc {
                    character_id: Some(id.to_owned()),
                    dialogue_id: None,
                    patrol_radius: 0.0,
                    patrol_path_id: None,
                    brain_override: None,
                })),
                Aabb::new(Vec2::splat(64.0), Vec2::splat(8.0)),
            ));
        }
        room.world.size.x = 20_000.0;
        room.placements[1].aabb = Aabb::new(Vec2::new(19_000.0, 64.0), Vec2::splat(8.0));
        assert_eq!(room_character_tokens(&room, &[]), ["placed_a"]);
        assert_eq!(characters_at(&room, &[], &[19_500.0]), ["placed_b"]);
        let names = characters_at(&room, &["staged".to_owned()], &[100.0, 19_500.0]);
        let mut props = SystemState::<crate::game_assets::RoomPropSheets>::new(app.world_mut());
        let props = props.get(app.world()).unwrap();
        let mut states = crate::assets::materialization::CharacterLoadStates::default();
        let (_, demanded) = build_room_asset_manifest(
            &sprite_content, &room, &props, &names, &mut GameAssets::default(),
            &catalog, app.world().resource::<AssetServer>(), &mut Assets::default(),
            &ResolvedVisualQuality::default(), &mut states, &Default::default(), &Default::default(),
            None, &[], None,
        );
        assert_eq!(demanded, ["placed_a", "placed_b", "staged"]);
        for id in demanded {
            assert!(states.outcome(&id).is_some(), "preparation did not request {id}");
        }
    }

    /// A room commit keeps what the ROSTER and a live actor's swapped sprite
    /// name, not only what the room places and a body wears: the Smash arena
    /// places nobody, and its two fighters are demanded by the roster before
    /// any body wears them. Retiring them at the first-room commit decoded
    /// them again in the open after activation and re-bound the drawn quads
    /// mid-match (`zero_duration_pump`, 2026-09-03). Poison: drop `claimed`
    /// from `for_room` and the fighter leaves the owner set.
    #[test]
    fn the_roster_and_a_live_actors_swapped_sprite_are_residency_owners() {
        use crate::world::prelude::{AuthoredWorld, Vec2};
        let world = AuthoredWorld::new(
            "Arena",
            Vec2::new(640.0, 360.0),
            Vec2::new(64.0, 256.0),
            Vec::new(),
        );
        let room_set =
            RoomSet::from_parts_or_panic("arena", vec![RoomSpec::new("arena", world)], Vec::new());
        let mut roster = crate::actor::MatchParticipantRoster::default();
        roster
            .participants
            .push(crate::actor::MatchParticipant::new(
                crate::entity_catalog::CharacterId::new("npc_pirate_admiral"),
            ));
        let claims = residency_claims(Some(&roster), []);
        assert_eq!(claims, vec!["npc_pirate_admiral".to_string()]);
        claimed.extend(context.skins.iter().map(|skin| skin.id().to_owned()));
        let owners = RoomResidencyOwners::for_room(
            &room_set,
            &room_set.definition(0).unwrap(),
            &[],
            &["worn_one".to_string()],
            claims.iter().map(String::as_str),
            None, None, None,
        );
        for id in ["npc_pirate_admiral", "worn_one"] {
            assert!(
                owners.characters.contains(id),
                "{id} must survive the commit: {:?}",
                owners.characters
            );
        }
        assert!(!owners.characters.contains("somebody_else"));
    }

    /// A character the room DEMANDED but the ration has not yet realized holds
    /// the reveal; one nothing declares does not (nothing will ever arrive for
    /// it, and the sprites system names the typo). Ready ones are answered by
    /// their pages in the manifest, not counted twice here.
    #[test]
    fn a_declared_but_unrealized_character_is_pending_and_an_unknown_one_is_not() {
        let mut assets = GameAssets::default();
        assets.characters.declare("npc_busy_beaver");
        let tokens = vec![
            "npc_busy_beaver".to_string(),
            "nobody_declares_this".to_string(),
        ];
        let mut readiness = RoomAssetReadiness::default();
        inspect_demanded_characters(&tokens, &assets, None, &mut readiness);
        assert_eq!(readiness.total, 1, "the declared character counts");
        assert_eq!(readiness.settled, 0);
        assert_eq!(
            readiness.pending,
            vec!["character:npc_busy_beaver (not yet decoded)".to_string()]
        );
        assert!(
            !readiness.is_ready(),
            "a declared, unrealized character holds the reveal"
        );
    }

    #[test]
    fn placeholder_image_handles_never_enter_room_manifests() {
        let mut images = Assets::<Image>::default();
        let real = images.add(Image::default());

        let mut draft = RoomManifestDraft::default();
        let mut record = |label: std::fmt::Arguments<'_>, image: Option<&Handle<Image>>| draft.record(label, image);
        visit_image(&mut record, format_args!("character:packed:unused-page"), &Handle::<Image>::default());
        visit_image(&mut record, format_args!("character:packed:used-page"), &real);

        assert_eq!(draft.by_label.len(), 1);
        assert_eq!(
            draft.by_label.get("character:packed:used-page"),
            Some(&real),
            "a sparse packed sheet's placeholder page is not a load dependency",
        );
    }

    /// One synthetic authored sheet, built through the public authoring seam so
    /// the fixture is a real `CharacterSheetSpec` rather than a hand-poked one.
    ///
    /// `pages_named` is how many page images the sheet declares; `frame_pages`
    /// is which pages its frame rects actually sample. The two differ for a
    /// sparse pack — the whole reason `used_pages()` exists.
    fn a_synthetic_spec(sprite_content: &crate::sprite_sheet::SpriteContent,
        pages_named: usize,
        frame_pages: &[u32],
    ) -> crate::sprite_sheet::character::sheets::CharacterSheetSpec {
        use crate::sprite_sheet::character::sheets::{
            try_load_spec_for_target_authored, AuthoredSheets, SheetTuning,
        };

        // A target the baked index cannot hold, because the authored lookup
        // FALLS BACK to it — a name collision would silently test a real sheet.
        let target = "d153_synthetic_sheet";
        let images = (0..pages_named)
            .map(|page| format!("\"page_{page}.png\""))
            .collect::<Vec<_>>()
            .join(", ");
        let rows = frame_pages
            .iter()
            .enumerate()
            .map(|(index, page)| {
                // Every sheet needs an Idle row or the loader refuses it.
                let animation = if index == 0 { "idle" } else { "run" };
                format!(
                    "(animation: \"{animation}\", row_index: {index}, frame_count: 1, \
                     duration_ms: 100, duration_secs: 0.1, \
                     rects: [(x: 0, y: 0, w: 64, h: 64, page: {page})])"
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let ron = format!(
            "[(target: \"{target}\", image: \"page_0.png\", images: [{images}], \
              label_width: 0, frame_width: 64, frame_height: 64, rows: [{rows}])]"
        );

        let mut authored = AuthoredSheets::default();
        authored
            .insert_ron(target, &ron)
            .expect("the synthetic sheet parses");
        try_load_spec_for_target_authored(&sprite_content, &authored, target, &SheetTuning::new(1.0, 1))
            .expect("the synthetic sheet resolves to a spec")
    }

    /// A room staging one character whose realization is `pages`, built through
    /// the real manifest builder.
    fn a_room_manifest_staging(sprite_content: &crate::sprite_sheet::SpriteContent,
        pages: Vec<crate::sprite_sheet::character::CharacterSpritePage>,
        spec: crate::sprite_sheet::character::sheets::CharacterSheetSpec,
    ) -> RoomAssetManifest {
        use crate::world::prelude::{AuthoredWorld, Vec2};

        let representative = pages
            .first()
            .map(|page| page.texture.clone())
            .unwrap_or_default();
        let asset = crate::sprite_sheet::character::CharacterSpriteAsset {
            texture: representative,
            layout: Handle::default(),
            spec,
            pages,
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: None,
        };
        let mut assets = GameAssets::default();
        assets.characters.declare("d153_fighter");
        assets.characters.publish(&sprite_content, "d153_fighter", asset);

        let world = AuthoredWorld::new(
            "D153 Room",
            Vec2::new(640.0, 360.0),
            Vec2::new(64.0, 256.0),
            Vec::new(),
        );
        let room = RoomSpec::new("d153_room", world);
        build_loaded_room_asset_manifest(&room, &["d153_fighter".to_owned()], &assets, None)
    }

    /// A mixed part/baked character waits on its part image and only the
    /// baked row's image. The part row's baked page stays unloaded.
    #[test]
    fn hybrid_manifest_waits_only_on_images_it_can_draw() {
        use std::sync::Arc;
        use crate::sprite_sheet::character::{
            CharacterSpriteAsset, CharacterSpritePage,
        };
        use crate::sprite_sheet::character::rigged::{RiggedSpriteAsset, RiggedSpritePages};

        let sprite_content = crate::sprite_sheet::test_support::shared_sprites();
        let spec = a_synthetic_spec(&sprite_content, 2, &[0, 1]);
        let flipbook = RiggedSpriteAsset::from_published_ron(r#"(
            schema_version: 1,
            target: "d153_synthetic_sheet",
            pages: ["parts.png"],
            frame_size: (20, 30),
            feet_pixel: (10.0, 29.0),
            parts: [
                (name: "body", page: 0, rect: (0, 0, 4, 5), pivot: (2.0, 2.5)),
            ],
            clips: {
                "idle": (frame_duration_s: 0.1, frames: [
                    [(part: 0, at: (0.0, 0.0), rotation: 0.0, scale: (1.0, 1.0))],
                ]),
            },
            baked_clips: ["run"],
        )"#).expect("a mixed flipbook parses");
        flipbook.check_rows(spec.row_names()).expect("the flipbook covers both rows");

        let mut images = Assets::<Image>::default();
        let baked = images.add(Image::default());
        let part = images.add(Image::default());
        let asset = CharacterSpriteAsset {
            texture: baked.clone(),
            layout: Handle::default(),
            spec,
            pages: vec![
                CharacterSpritePage { texture: Handle::default(), layout: Handle::default() },
                CharacterSpritePage { texture: baked.clone(), layout: Handle::default() },
            ],
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: Some(RiggedSpritePages {
                flipbook: Arc::new(flipbook),
                pages: vec![part.clone()],
            }),
        };
        assert_eq!(asset.required_baked_pages().into_iter().collect::<Vec<_>>(), vec![1]);
        let images = asset.presentation_images();
        assert_eq!(images.len(), 2);
        assert!(images.contains(&&baked));
        assert!(images.contains(&&part));

        let mut draft = RoomManifestDraft::default();
        visit_character_asset(&mut |label, image| draft.record(label, image), format_args!("character:hybrid"), &asset);
        assert!(draft.unresolved.is_empty());
        assert_eq!(draft.by_label.len(), 2);
        assert_eq!(draft.by_label["character:hybrid:page:1"], baked);
        assert_eq!(draft.by_label["character:hybrid:parts:0"], part);
        assert!(!draft.by_label.contains_key("character:hybrid:page:0"));

        let mut missing = asset.clone();
        missing.pages[1].texture = Handle::default();
        let mut broken = RoomManifestDraft::default();
        visit_character_asset(&mut |label, image| broken.record(label, image), format_args!("character:hybrid"), &missing);
        assert_eq!(broken.unresolved.len(), 1);
    }

    /// A page the SPEC requires and the REALIZATION does not have must refuse the reveal.
    #[test]
    fn a_required_page_the_realization_lacks_refuses_the_room() {
    let sprite_content = crate::sprite_sheet::test_support::shared_sprites();
        let mut app = App::new();
        app.add_plugins(bevy::app::TaskPoolPlugin::default());
        app.add_plugins(bevy::asset::AssetPlugin::default());
        app.init_asset::<Image>();
        let asset_server = app.world().resource::<AssetServer>().clone();
        let realized = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(Image::default());

        // The spec draws from pages 0 and 1; the realization holds one slot.
        let spec = a_synthetic_spec(&sprite_content, 2, &[0, 1]);
        assert_eq!(
            spec.used_pages().into_iter().collect::<Vec<_>>(),
            vec![0, 1],
            "the fixture is useless unless the spec actually names two pages",
        );
        let manifest = a_room_manifest_staging(&sprite_content,
            vec![
                crate::sprite_sheet::character::CharacterSpritePage {
                    texture: realized,
                    layout: Handle::default(),
                },
            ],
            spec,
        );

        assert_eq!(
            manifest.unresolved,
            vec!["character:d153_fighter:page:1 (required, unrealized)".to_owned()],
            "the page the realization lacks must be recorded, not skipped",
        );
        let readiness = inspect_room_asset_manifest(
            &asset_server,
            Some(app.world().resource::<Assets<Image>>()),
            // This App builds no render world, so nothing is ever owed a GPU.
            RenderWorldPresent(false),
            // No render world in this fixture, so no App-local prepared set
            // either — the GPU term is off and nothing may wait on it.
            None,
            &manifest,
        );
        assert!(
            !readiness.is_ready(),
            "a room missing required art must never report Ready",
        );
        assert!(
            readiness.is_terminal(),
            "an unrealizable page can never settle, so the barrier must not WAIT \
             on it — that is the permanent spinner this file was repaired for",
        );
        assert_eq!(readiness.failed.len(), 1, "{:?}", readiness.failed);
    }

    /// The regression this could have caused. An ordinary sparse pack names
    /// more pages than its frames sample; those slots are legitimately
    /// placeholders and must stay out of the manifest entirely — neither waited
    /// on (the permanent spinner) nor failed (this change's own hazard).
    #[test]
    fn an_unsampled_pack_page_is_neither_waited_on_nor_failed() {
    let sprite_content = crate::sprite_sheet::test_support::shared_sprites();
        let mut app = App::new();
        app.add_plugins(bevy::app::TaskPoolPlugin::default());
        app.add_plugins(bevy::asset::AssetPlugin::default());
        app.init_asset::<Image>();
        let asset_server = app.world().resource::<AssetServer>().clone();
        let realized = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(Image::default());

        // Three pack pages declared, every frame on page 0.
        let spec = a_synthetic_spec(&sprite_content, 3, &[0, 0]);
        assert_eq!(
            spec.page_count(),
            3,
            "the fixture must actually be a sparse pack",
        );
        assert_eq!(
            spec.used_pages().into_iter().collect::<Vec<_>>(),
            vec![0],
            "the fixture must actually leave pages unsampled",
        );
        let placeholder = || crate::sprite_sheet::character::CharacterSpritePage {
            texture: Handle::default(),
            layout: Handle::default(),
        };
        let manifest = a_room_manifest_staging(&sprite_content,
            vec![
                crate::sprite_sheet::character::CharacterSpritePage {
                    texture: realized,
                    layout: Handle::default(),
                },
                placeholder(),
                placeholder(),
            ],
            spec,
        );

        assert!(
            manifest.unresolved.is_empty(),
            "an unsampled pack page is not a requirement: {:?}",
            manifest.unresolved,
        );
        assert_eq!(
            manifest.dependencies.len(),
            1,
            "only the sampled page is a load dependency: {:?}",
            manifest.dependencies,
        );
        let readiness = inspect_room_asset_manifest(
            &asset_server,
            Some(app.world().resource::<Assets<Image>>()),
            // This App builds no render world, so nothing is ever owed a GPU.
            RenderWorldPresent(false),
            // No render world in this fixture, so no App-local prepared set
            // either — the GPU term is off and nothing may wait on it.
            None,
            &manifest,
        );
        assert!(readiness.failed.is_empty(), "{:?}", readiness.failed);
        assert!(readiness.is_ready(), "{:?}", readiness.pending);
    }

    /// A decoded page whose GPU copy is still owed holds the reveal — when a
    /// render world exists to owe it — and releases it the frame the upload
    /// lands. Without a render world the same page is simply ready.
    ///
    /// ⭐ THE RENDER-WORLD FACT IS NOW AN ARGUMENT, so this test states it per
    /// arm instead of setting a process-global for its span and clearing it
    /// before returning. The stamps it makes are still on the shared ledger; the
    /// id is a fresh handle nobody else awaits.
    #[test]
    fn room_readiness_waits_for_the_gpu_copy_only_while_a_render_world_owes_it() {
    let sprite_content = crate::sprite_sheet::test_support::shared_sprites();
        use crate::asset_manager::image_stages;
        let mut app = App::new();
        app.add_plugins(bevy::app::TaskPoolPlugin::default());
        app.add_plugins(bevy::asset::AssetPlugin::default());
        app.init_asset::<Image>();
        let asset_server = app.world().resource::<AssetServer>().clone();
        let page = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(Image::default());
        let manifest = a_room_manifest_staging(&sprite_content,
            vec![
                crate::sprite_sheet::character::CharacterSpritePage {
                    texture: page.clone(),
                    layout: Handle::default(),
                },
            ],
            a_synthetic_spec(&sprite_content, 1, &[0]),
        );
        let inspect = |app: &App, render_world: RenderWorldPresent| {
            inspect_room_asset_manifest(
                &asset_server,
                Some(app.world().resource::<Assets<Image>>()),
                render_world,
                // This fixture parameterises the render-world fact and never
                // stamps a GPU copy, so there is no App-local set to consult.
                None,
                &manifest,
            )
        };
        let headless = RenderWorldPresent(false);
        let rendering = RenderWorldPresent(true);

        // ⭐ THE RACE ARM: the page is in `Assets<Image>` but the ledger has not
        // stamped it inserted yet — which is every image on the frame it lands,
        // because the insertion stamp runs in `Last` and this poll in `Update`.
        // With a render world present that is OWED, not ready: the old reading
        // of the awaiting list called it ready here, latched the reveal, and
        // let a paced upload land after the cover lifted.
        let unstamped = inspect(&app, rendering);
        assert!(
            !unstamped.is_ready()
                && unstamped
                    .pending
                    .iter()
                    .any(|label| label.ends_with("(gpu upload)")),
            "loaded but not yet proven on the GPU must hold the reveal: {:?}",
            unstamped.pending
        );

        // Inserted, no render world: ready (a headless run never waits on a GPU).
        image_stages::ledger().inserted(
            page.id().untyped(),
            1.0,
            None,
            None,
            std::time::Instant::now(),
        );
        assert!(
            inspect(&app, headless).is_ready(),
            "no render world: {:?}",
            inspect(&app, headless).pending
        );

        // Inserted, render world present, upload owed: the page holds the reveal
        // under its own label.
        let held = inspect(&app, rendering);
        assert!(!held.is_ready());
        assert!(
            held.pending
                .iter()
                .any(|label| label.ends_with("(gpu upload)")),
            "the pending label names the stage: {:?}",
            held.pending
        );
        assert_eq!(held.settled, 0);

        // The render world stamps it prepared: ready on the next inspection.
        image_stages::ledger().gpu_prepared(page.id().untyped(), Some(std::time::Instant::now()));
        let ready = inspect(&app, rendering);
        assert!(ready.is_ready(), "{:?}", ready.pending);
        assert_eq!(ready.settled, 1);
        // ⛔⛔ AND THE POINT OF THE ARGUMENT: the SAME ledger, the SAME id, in
        // the SAME breath, answers a headless App differently. While this was a
        // field on the process-global ledger these two could not disagree, so
        // one rendering App in the process made every headless sibling wait for
        // an upload nothing would ever stamp.
        assert!(
            inspect(&app, headless).is_ready(),
            "a headless App must not inherit a rendering sibling's GPU debt"
        );
    }

    #[test]
    fn room_readiness_asks_the_owner_of_an_image_handle() {
        let mut app = App::new();
        app.add_plugins(bevy::app::TaskPoolPlugin::default());
        app.add_plugins(bevy::asset::AssetPlugin::default());
        app.init_asset::<Image>();
        let asset_server = app.world().resource::<AssetServer>().clone();

        let reserved = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .reserve_handle();
        let present = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(Image::default());
        let present_id = present.id();

        let manifest = RoomAssetManifest {
            room_id: "direct-image-room".to_owned(),
            dependencies: vec![
                RoomAssetDependency {
                    label: "reserved".to_owned(),
                    image: RoomAssetImage::Held(reserved),
                },
                RoomAssetDependency {
                    label: "present".to_owned(),
                    image: RoomAssetImage::Held(present),
                },
            ],
            ..Default::default()
        };
        app.update();
        app.update();
        let readiness = inspect_room_asset_manifest(
            &asset_server,
            Some(app.world().resource::<Assets<Image>>()),
            // This App builds no render world, so nothing is ever owed a GPU.
            RenderWorldPresent(false),
            // No render world in this fixture, so no App-local prepared set
            // either — the GPU term is off and nothing may wait on it.
            None,
            &manifest,
        );

        assert_eq!(readiness.settled, 1);
        assert_eq!(readiness.pending, vec!["reserved".to_owned()]);
        assert!(readiness.failed.is_empty());

        let mut prefetched = manifest.clone();
        prefetched.release_images();
        assert_eq!(manifest, prefetched);
        drop(manifest);
        app.update();
        app.update();
        assert!(!app.world().resource::<Assets<Image>>().contains(present_id));
    }

    /// The dressing of the theme a room names is in the manifest of the room,
    /// so the cover stays until the skin is there. The control is a room that
    /// names no theme: it takes no skin, so it waits for none.
    #[test]
    fn a_room_that_names_a_theme_waits_for_the_dressing_of_that_theme() {
        use crate::world::prelude::{AuthoredWorld, Vec2};
        let mut images = Assets::<Image>::default();
        let mut assets = GameAssets::default();
        for theme in [ParallaxTheme::new("cave"), ParallaxTheme::new("hub")] {
            assets.room_dressing.insert(theme, RoomDressingPart::Fill, images.add(Image::default()));
        }
        let room = |theme: Option<&str>| {
            let world = AuthoredWorld::new("D Dressing", Vec2::new(320.0, 180.0), Vec2::new(64.0, 96.0), Vec::new());
            let mut room = RoomSpec::new("d_dressing", world);
            room.metadata.visual_profile.parallax_theme = theme.map(str::to_string);
            room
        };
        let labels = |room: &RoomSpec| -> Vec<String> {
            build_loaded_room_asset_manifest(room, &[], &assets, None)
                .dependencies
                .into_iter()
                .map(|dependency| dependency.label)
                .filter(|label| label.starts_with("room-dressing:"))
                .collect()
        };
        assert_eq!(labels(&room(Some("cave"))), vec!["room-dressing:cave:fill".to_string()]);
        assert!(labels(&room(None)).is_empty());
    }

    #[test]
    fn manifest_equality_is_the_prefetch_promotion_contract() {
        let empty = RoomAssetManifest {
            room_id: "hall".to_string(),
            ..Default::default()
        };
        let mut cache = RoomPreparationPrefetchState::default();
        cache.entries.insert(
            &PrefetchIdentity::new(1, None, "hub"),
            "hall",
            PrefetchedRoomPreparation {
                manifest: empty.clone(),
                plan_published: false,
                requested_at: Duration::ZERO,
                settled_at: Some(Duration::ZERO),
            },
        );
        let hub_v1 = PrefetchIdentity::new(1, None, "hub");
        assert!(cache.classify_promotion(&hub_v1, &empty, Some(Duration::ZERO)));
        assert!(
            !cache.classify_promotion(
                &PrefetchIdentity::new(2, None, "hub"),
                &empty,
                Some(Duration::ZERO)
            ),
            "a new content epoch must invalidate otherwise identical prefetched work",
        );

        let different_room = RoomAssetManifest {
            room_id: "basement".to_string(),
            ..Default::default()
        };
        assert!(!cache.classify_promotion(&hub_v1, &different_room, Some(Duration::ZERO)));
    }

    /// ⭐ THE BUDGET IS DEALT TO THE LIVE ROOMS IN TURN.
    ///
    /// `hub` has six doors (`a` to `f`), `side` has three (`g`, `h`, `a`), and
    /// the budget is four rooms.
    ///
    /// - Control, one live room: its first four neighbours, as before there
    ///   could be two live rooms.
    /// - Two live rooms: the first neighbour of each, then the second of each.
    /// - A room that is a neighbour of the two live rooms (`a`) is one room of
    ///   the budget and names the two.
    /// - A neighbour that is live (`a`, when `hub` and `a` are live) is not in
    ///   the set and uses no budget.
    #[test]
    fn the_prefetch_budget_is_dealt_to_the_live_rooms_in_turn() {
        use crate::world::rooms::{LoadingZone, LoadingZoneActivation, RoomLink};

        fn room(id: &str, doors: &[&str]) -> RoomSpec {
            let mut spec = RoomSpec::new(
                id,
                crate::engine_core::World::new(
                    id,
                    crate::engine_core::Vec2::new(400.0, 300.0),
                    crate::engine_core::Vec2::ZERO,
                    Vec::new(),
                ),
            );
            // Each door 100 units right of the last.
            spec.loading_zones = doors
                .iter()
                .enumerate()
                .map(|(at, other)| LoadingZone { presentation: Default::default(),
                    id: format!("to_{other}"),
                    name: format!("to_{other}"),
                    activation: LoadingZoneActivation::Door,
                    aabb: crate::engine_core::Aabb::new(
                        crate::engine_core::Vec2::new(10.0 + 100.0 * at as f32, 10.0),
                        crate::engine_core::Vec2::splat(8.0),
                    ),
                })
                .collect();
            spec
        }
        fn link(from: &str, to: &str) -> RoomLink {
            RoomLink {
                from_room: from.into(),
                from_zone: format!("to_{to}"),
                to_room: to.into(),
                to_zone: format!("to_{from}"),
                bidirectional: false,
            }
        }

        // The neighbours of a room come back in the order of the room list,
        // so the names below are in that order.
        let hub_doors = ["a", "b", "c", "d", "e", "f"];
        let side_doors = ["a", "g", "h"];
        let mut rooms = vec![room("hub", &hub_doors), room("side", &side_doors)];
        rooms.extend(["a", "b", "c", "d", "e", "f", "g", "h"].map(|id| room(id, &[])));
        let links = hub_doors
            .iter()
            .map(|to| link("hub", to))
            .chain(side_doors.iter().map(|to| link("side", to)))
            .collect();
        let rooms = RoomSet::from_parts_or_panic("hub", rooms, links);
        let index = |id: &str| rooms.definition_by_id(id).expect("the fixture has the room");
        let named = |set: &NeighbourPrefetchSet| -> Vec<(String, Vec<String>)> { set.rooms.clone() };
        let of = |pairs: &[(&str, &[&str])]| -> Vec<(String, Vec<String>)> {
            pairs
                .iter()
                .map(|(target, sources)| {
                    (target.to_string(), sources.iter().map(|source| source.to_string()).collect())
                })
                .collect()
        };

        let alone = neighbour_prefetch_set(&rooms, &[index("hub")], 4, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(
            named(&alone),
            of(&[("a", &["hub"]), ("b", &["hub"]), ("c", &["hub"]), ("d", &["hub"])]),
            "control: one live room does not get the first four of its neighbours"
        );
        assert_eq!(alone.skipped, 2, "control: `e` and `f` are the two rooms left out");

        let both = neighbour_prefetch_set(&rooms, &[index("hub"), index("side")], 4, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(
            named(&both),
            of(&[("a", &["hub", "side"]), ("b", &["hub"]), ("g", &["side"]), ("c", &["hub"])]),
            "two live rooms did not get neighbours in turn, with the shared room one time"
        );
        // `d`, `e`, `f` of the hub and `h` of the side room.
        assert_eq!(both.skipped, 4);

        // `a` is the first door of the hub, and it is live: the budget goes to
        // the four doors after it.
        let beside = neighbour_prefetch_set(&rooms, &[index("hub"), index("a")], 4, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(
            named(&beside),
            of(&[("b", &["hub"]), ("c", &["hub"]), ("d", &["hub"]), ("e", &["hub"])]),
            "a neighbour that is live is in the set, or it used a room of the budget"
        );
        assert_eq!(beside.skipped, 1, "`f` is the one room left out");

        // A budget of zero prepares nothing and says so.
        let none = neighbour_prefetch_set(&rooms, &[index("side")], 0, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((none.rooms.len(), none.skipped), (0, 3));

        // ⭐ NEAREST DOOR FIRST. A player beside the hub's last door (`f`,
        // the sixth: outside a budget of four by index) gets `f` prepared
        // first, then the doors nearest it. Without the ranking `f` is never
        // prepared from the hub, as the hall of characters was not (the 15th
        // of the central hub's 21 doors).
        let beside_f = BTreeMap::from([("hub".to_string(), vec![crate::engine_core::Vec2::new(510.0, 10.0)])]);
        let walking = neighbour_prefetch_set(&rooms, &[index("hub")], 4, &beside_f, &BTreeSet::new());
        assert_eq!(
            named(&walking),
            of(&[("f", &["hub"]), ("e", &["hub"]), ("d", &["hub"]), ("c", &["hub"])]),
            "the door a player stands at is not prepared first"
        );
    }

    /// In a wide room only the door a player goes to has its room prepared.
    #[test]
    fn a_door_that_a_player_only_passes_prepares_nothing_in_a_wide_room() {
        use crate::engine_core::Vec2;
        use crate::world::rooms::{LoadingZone, LoadingZoneActivation, RoomLink, RoomSet, RoomSpec};
        let empty = |id: &str, size: Vec2| RoomSpec::new(id, crate::engine_core::World::new(id, size, Vec2::ZERO, Vec::new()));
        let set = |width: f32| {
            let mut wide = empty("belt", Vec2::new(width, 600.0));
            wide.loading_zones.push(LoadingZone {
                presentation: Default::default(),
                id: "to_town".into(),
                name: "to_town".into(),
                activation: LoadingZoneActivation::Door,
                aabb: crate::engine_core::Aabb::new(Vec2::new(5000.0, 500.0), Vec2::splat(32.0)),
            });
            let link = RoomLink {
                from_room: "belt".into(), from_zone: "to_town".into(),
                to_room: "town".into(), to_zone: "door".into(), bidirectional: false,
            };
            RoomSet::from_parts_or_panic("belt", vec![wide, empty("town", Vec2::splat(600.0))], vec![link])
        };
        let ask = |width: f32, x: f32, speed: f32| {
            let rooms = set(width);
            let belt = rooms.definition_by_id("belt").unwrap();
            crate::doors_in_reach::door_is_approached(&belt, "town", &[crate::doors_in_reach::Goer {
                at: Vec2::new(x, 500.0), velocity: Vec2::new(speed, 0.0), flies: false,
            }])
        };
        assert!(ask(20_000.0, 4500.0, 270.0), "a walk toward the door");
        assert!(!ask(20_000.0, 4500.0, 900.0), "a train past it");
        assert!(!ask(20_000.0, 12_000.0, 0.0), "far from it");
        assert!(ask(6000.0, 500.0, 900.0), "control: each door of an ordinary room");

        // A passenger stands still in a train that carries them 10 px a tick.
        let passenger = crate::actor::BodyKinematics { pos: Vec2::new(4500.0, 500.0), ..Default::default() };
        let mut step = crate::engine_core::SweepSample::at_rest(passenger, Vec2::Y);
        assert_eq!(crate::doors_in_reach::velocity_through_the_room(&passenger, Some(&step)).length(), 0.0);
        step.prev.x -= 10.0;
        assert_eq!(crate::doors_in_reach::velocity_through_the_room(&passenger, Some(&step)).length(), 600.0);
    }

    /// A flight straight up prepares the sky over a wide room, before the
    /// rooms that its doors lead to. A level flight and a jump do not.
    #[test]
    fn a_flight_at_an_open_boundary_prepares_the_room_past_it_first() {
        use crate::doors_in_reach::{door_is_approached, goes_at_a_boundary, Goer};
        use crate::engine_core::{Aabb, Vec2};
        use crate::world::rooms::{LoadingZone, LoadingZoneActivation, LoadingZonePresentation, RoomLink, RoomSpec};
        let empty = |id: &str, size: Vec2| RoomSpec::new(id, crate::engine_core::World::new(id, size, Vec2::ZERO, Vec::new()));
        let mut belt = empty("belt", Vec2::new(20_000.0, 1536.0));
        let mut zone = |id: &str, activation, presentation, center: Vec2, half: Vec2| belt.loading_zones.push(LoadingZone {
            presentation, id: id.into(), name: id.into(), activation, aabb: Aabb::new(center, half),
        });
        zone("to_town", LoadingZoneActivation::Door, Default::default(), Vec2::new(5000.0, 1400.0), Vec2::splat(32.0));
        zone("sky", LoadingZoneActivation::Walk, LoadingZonePresentation::Boundary, Vec2::new(10_000.0, 8.0), Vec2::new(10_000.0, 8.0));
        let link = |zone: &str, to: &str| RoomLink {
            from_room: "belt".into(), from_zone: zone.into(), to_room: to.into(), to_zone: "in".into(), bidirectional: false,
        };
        let rooms = RoomSet::from_parts_or_panic(
            "belt", vec![belt, empty("town", Vec2::splat(600.0)), empty("sky", Vec2::splat(600.0))],
            vec![link("to_town", "town"), link("sky", "sky")],
        );
        let belt = rooms.definition_by_id("belt").unwrap();
        let goer = |velocity: Vec2, flies: bool| [Goer { at: Vec2::new(5000.0, 1400.0), velocity, flies }];
        let up = goer(Vec2::new(0.0, -820.0), true);
        assert!(goes_at_a_boundary(&belt, "sky", &up) && door_is_approached(&belt, "sky", &up));
        assert!(!goes_at_a_boundary(&belt, "sky", &goer(Vec2::new(820.0, 0.0), true)), "a level flight");
        assert!(!goes_at_a_boundary(&belt, "sky", &goer(Vec2::new(0.0, -820.0), false)), "a jump");
        assert!(!goes_at_a_boundary(&belt, "town", &up), "a door is not a boundary");

        let first = |pairs: &[(&str, &str)]| pairs.iter().map(|(from, to)| (from.to_string(), to.to_string())).collect();
        let order = |first: &BTreeSet<(String, String)>| -> Vec<String> {
            neighbour_prefetch_set(&rooms, &[rooms.definition_by_id("belt").unwrap()], 4, &BTreeMap::new(), first)
                .rooms.into_iter().map(|(room, _)| room).collect()
        };
        assert_eq!(order(&first(&[])), ["town", "sky"], "control: the sky takes what the doors leave");
        assert_eq!(order(&first(&[("belt", "sky")])), ["sky", "town"]);
    }

    /// The stall report names the room and the outstanding assets, and caps the
    /// list so a 129-character hall does not print 129 names per stall.
    #[test]
    fn a_stall_report_names_the_room_and_what_is_outstanding() {
        let pending: Vec<String> = (0..15).map(|i| format!("page_{i}.png")).collect();
        let report =
            asset_stall_report("hall_of_characters", Duration::from_secs(5), &pending, 141);
        assert!(report.contains("room 'hall_of_characters'"), "{report}");
        assert!(report.contains("15 of 141"), "{report}");
        assert!(report.contains("Still pending: page_0.png"), "{report}");
        assert!(report.contains("page_11.png (+3 more)"), "{report}");
        assert!(!report.contains("page_12.png"), "{report}");
    }
}
