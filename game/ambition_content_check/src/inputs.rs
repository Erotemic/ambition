//! The rooms and the asset dependencies of one distribution.
use ambition_content_pack::PreparedContentPack;
use ambition_content_schemas::{hotel_lift, slice, yarn_dialogue};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use ambition_content_schemas::slice_worlds as worlds;

type Reasons = BTreeMap<String, String>;

fn argument(args: &mut Vec<String>, key: &str) -> Result<PathBuf, String> {
    let index = args
        .iter()
        .position(|a| a == key)
        .ok_or_else(|| format!("missing {key}"))?;
    args.remove(index);
    if index >= args.len() || args[index].starts_with('-') {
        return Err(format!("{key} needs a path"));
    }
    Ok(args.remove(index).into())
}

pub fn run(mut args: Vec<String>) -> Result<(), String> {
    let file = argument(&mut args, "--slice")?;
    let output = argument(&mut args, "--slice-inputs")?;
    if args.is_empty() {
        args.push(format!(
            "{}/../ambition_content/assets",
            env!("CARGO_MANIFEST_DIR")
        ));
    }
    let spec = slice::Slice::read(&file, |_| {})?;
    let mut invocation = ambition_content_cli::parse_args(args).map_err(|e| e.to_string())?;
    invocation.game_schemas = ambition_content_schemas::ambition_schemas;
    // The catalog has characters outside the selection. Audit the selected files at publication.
    invocation.asset_check = ambition_content_cli::AssetCheck::Advisory;
    let root = invocation.pack_root.as_deref().ok_or("missing pack root")?;
    let selection = worlds::select(root, &spec, |_| {})?;
    let pack = invocation.run().map_err(|e| e.render())?;
    let report = report(&pack, &spec, &selection)?;
    // Both content build scripts watch this file. Preserve its time if the selection is unchanged.
    let bytes = serde_json::to_vec_pretty(&report).unwrap();
    if std::fs::read(&output).is_ok_and(|previous| previous == bytes) {
        return Ok(());
    }
    std::fs::write(&output, bytes)
        .map_err(|e| format!("{}: {e}", output.display()))
}

#[derive(Default)]
struct Inputs {
    characters: Reasons,
    sheets: Reasons,
    portraits: Reasons,
    music: Reasons,
    dialogues: Reasons,
    scenes: Reasons,
    encounters: Reasons,
    items: Reasons,
    effects: Reasons,
    bosses: Reasons,
    backdrops: Reasons,
    assets: Reasons,
}

fn add(map: &mut Reasons, id: &str, why: &str) {
    if !id.is_empty() {
        map.entry(id.to_owned()).or_insert_with(|| why.to_owned());
    }
}

impl Inputs {
    fn command_item<'a>(&mut self, verb: &str, mut args: impl Iterator<Item = &'a str>, owner: &str) {
        if matches!(verb, "actor.give" | "actor.draw") {
            if let Some(item) = args.nth(1) {
                add(&mut self.items, item.trim_matches('"'), owner);
            }
        }
    }

    fn rooms(
        &mut self,
        pack: &PreparedContentPack,
        selected: &worlds::Selection,
        spec: &slice::Slice,
        themes: &ambition_sprite_sheet::game_assets::RoomThemes,
    ) -> Result<(), String> {
        use ambition_platformer2d_ldtk::{LdtkProject, LdtkVocabulary};
        use ambition_platformer2d_world::object_templates::{
            OBJECT_TEMPLATES_SCHEMA, ObjectTemplates,
        };
        use ambition_sprite_sheet::prop_sheets::{lowered_platform_looks, lowered_prop_sheets};
        let props = lowered_prop_sheets(pack);
        let platforms = lowered_platform_looks(pack);
        use ambition_content_schemas::break_remains::{Remains, SCHEMA};
        let contents = pack.lowered::<Remains>(&ambition_content_pack::SchemaId::new(SCHEMA));
        let mut seen = BTreeSet::new();
        let mut prop = |id: &str, room: &str| {
            let mut todo = vec![(id, room)];
            while let Some((id, source)) = todo.pop() {
                if !seen.insert(id.to_owned()) {
                    continue;
                }
                if let Some(row) = props.and_then(|p| p.get(id)) {
                    add(&mut self.sheets, row.target(id), source);
                    if let Some(cover) = &row.cover {
                        add(&mut self.sheets, &cover.sheet, source)
                    }
                } else if let Some(row) = platforms.and_then(|p| p.get(id)) {
                    add(&mut self.sheets, row.sheet.as_deref().unwrap_or(id), source);
                } else if id != "none" {
                    add(&mut self.sheets, id, source)
                }
                if let Some(packing) = contents.and_then(|c| c.remains.get(id)) {
                    for piece in &packing.pieces {
                        todo.push((piece.look.as_str(), id));
                    }
                }
            }
        };
        let objects =
            ambition_content_pack::lowered_rules::<ObjectTemplates>(pack, OBJECT_TEMPLATES_SCHEMA)
                .cloned()
                .unwrap_or_default();
        for (file, doc) in selected
            .files
            .iter()
            .filter(|(name, _)| name.ends_with(".ldtk"))
        {
            let mut project = LdtkProject::from_json_str(&doc.to_string())?;
            let cards = file.replace(".ldtk", ".scenery.json");
            if let Some(scenery) = selected.files.get(&cards) {
                project.attach_scenery(&scenery.to_string())?;
            }
            let project = project.with_objects(&objects);
            let set = project
                .to_room_set_with_entry(&spec.entry_room, &LdtkVocabulary::engine())
                .map_err(|errors| errors.join("\n"))?;
            for room in set.rooms().iter() {
                use ambition_entity_catalog::placements::{
                    BossBrain, InteractionKindSpec, PlacementSchema,
                };
                for placement in &room.placements {
                    if let PlacementSchema::Interactable(interaction) = &placement.schema {
                        if let InteractionKindSpec::Npc {
                            character_id,
                            dialogue_id,
                            ..
                        } = &interaction.kind
                        {
                            if let Some(id) = character_id {
                                add(&mut self.characters, id, &room.id)
                            }
                            if let Some(id) = dialogue_id {
                                add(&mut self.dialogues, id, &room.id)
                            }
                        }
                    }
                }
                for enemy in &room.enemy_spawns {
                    add(
                        &mut self.characters,
                        enemy.payload.character_id.as_str(),
                        &room.id,
                    );
                }
                for boss in &room.boss_spawns {
                    if let BossBrain::PhaseScript { script_id } = &boss.payload.brain {
                        add(&mut self.bosses, script_id, &room.id);
                    }
                }
                for encounter in &room.encounter_triggers {
                    add(&mut self.encounters, &encounter.id, &room.id);
                }
                for item in &room.ground_items {
                    add(&mut self.items, &item.held_item, &room.id);
                }
                for scene in &room.cutscene_triggers {
                    add(&mut self.scenes, &scene.cutscene, &room.id);
                }

                for kind in ambition_platformer2d_world::rooms::room_prop_kinds(room) {
                    prop(kind, &room.id);
                }
                for source in themes.backdrop_source_paths(&room.metadata) {
                    add(&mut self.backdrops, &source, &room.id);
                }
            }
            for level in doc["levels"].as_array().into_iter().flatten() {
                let room = worlds::room(level);
                if let Some(id) = worlds::field(level, "music_track") {
                    add(&mut self.music, id, room)
                }
                if let Some(id) = worlds::field(level, "entry_cutscene") {
                    add(&mut self.scenes, id, room)
                }
                for layer in level["layerInstances"].as_array().into_iter().flatten() {
                    for entity in layer["entityInstances"].as_array().into_iter().flatten() {
                        let field = |key| worlds::field(entity, key);
                        // A prop can start a conversation without an actor.
                        if let Some(id) = field("dialogue_id") {
                            add(&mut self.dialogues, id, room)
                        }
                        if let Some(id) = field("encounter_id") {
                            add(&mut self.encounters, id, room)
                        }
                        if let Some(id) = field("target_encounter") {
                            add(&mut self.encounters, id, room)
                        }
                        for key in ["visual", "sprite", "look", "door_skin"] {
                            if let Some(id) = field(key) {
                                prop(id, room)
                            }
                        }
                    }
                }
            }
        }
        if let Some(profiles) =
            ambition_boss_encounter::pattern::content_schema::lowered_boss_profiles(pack)
        {
            for boss in self.bosses.keys() {
                if let Some(profile) = profiles.get(boss) {
                    add(&mut self.characters, &profile.character, boss)
                }
            }
        }
        if let Some(book) =
            ambition_boss_encounter::pattern::content_schema::lowered_boss_encounters(pack)
        {
            for boss in self.bosses.keys() {
                if let Some(row) = book.get(boss) {
                    for cue in [
                        &row.music_intro,
                        &row.music_phase1,
                        &row.music_phase2,
                        &row.music_enrage,
                    ] {
                        add(&mut self.music, cue, boss);
                    }
                }
            }
        }
        if let Some(waves) = ambition_encounter::content_schema::lowered_encounter_waves(pack) {
            for id in self.encounters.keys() {
                for mob in waves.get(id).into_iter().flatten().flat_map(|w| &w.mobs) {
                    if let Some(who) = &mob.character {
                        add(&mut self.characters, who, id)
                    }
                }
            }
        }
        if let Some(lives) = ambition_content_schemas::npc_lives::lowered_npc_lives(pack) {
            for (room, seats) in &lives.seats {
                if !selected.rooms.contains(room) && !slice::Slice::matches(&spec.generated, room) {
                    continue;
                }
                for gathering in lives
                    .gatherings
                    .values()
                    .filter(|g| seats.values().any(|t| t == &g.table))
                {
                    for who in &gathering.members {
                        add(&mut self.characters, who, room)
                    }
                }
            }
        }
        Ok(())
    }

    fn scripts(
        &mut self, pack: &PreparedContentPack, selected: &worlds::Selection,
        themes: &ambition_sprite_sheet::game_assets::RoomThemes,
    ) {
        use yarn_dialogue::{YARN_DIALOGUE_SCHEMA, YarnFiles, executable_regions, yarn_nodes};
        let nodes: BTreeMap<_, _> =
            ambition_content_pack::lowered_rules::<YarnFiles>(pack, YARN_DIALOGUE_SCHEMA)
                .into_iter()
                .flatten()
                .flat_map(|file| yarn_nodes(&file.text).0)
                .collect();
        let mut speakers = BTreeMap::<_, Vec<_>>::new();
        if let Some(catalog) =
            ambition_characters::actor::character_catalog::content_schema::lowered_catalog(pack)
        {
            for (id, row) in &catalog.characters {
                speakers
                    .entry(row.display_name.as_str())
                    .or_default()
                    .push(id)
            }
        }
        let mut done = BTreeSet::new();
        while let Some(id) = self
            .dialogues
            .keys()
            .find(|id| !done.contains(*id))
            .cloned()
        {
            done.insert(id.clone());
            let Some(node) = nodes.get(&id) else { continue };
            for line in node.lines().skip_while(|line| line.trim() != "---") {
                if let Some((speaker, _)) = line.trim().split_once(':') {
                    for who in speakers.get(speaker).into_iter().flatten() {
                        add(&mut self.characters, who, &id)
                    }
                }
            }
            for (_, command) in executable_regions(node) {
                let mut words = command.split_whitespace();
                let (Some(verb), Some(arg)) = (words.next(), words.next()) else {
                    continue;
                };
                let arg = arg.trim_matches('"');
                match verb {
                    "jump" | "detour" => add(&mut self.dialogues, arg, &id),
                    "transform" => add(&mut self.characters, arg, &id),
                    "command" => self.command_item(arg, words, &id),
                    "play_cutscene" => add(&mut self.scenes, arg, &id),
                    _ => {}
                }
            }
        }
        for scene in ambition_cutscene::content_schema::lowered_cutscenes(pack)
            .into_iter()
            .flatten()
        {
            for room in &scene.starts_in {
                if selected.rooms.contains(room) {
                    add(&mut self.scenes, &scene.id, room)
                }
            }
            if !self.scenes.contains_key(&scene.id) {
                continue;
            }
            for beat in ambition_cutscene::authored_beats(&scene.beats) {
                use ambition_cutscene::CutsceneBeat;
                if let CutsceneBeat::Command { line } | CutsceneBeat::Attempt { line, .. } = beat {
                    let mut args = line.split_whitespace();
                    let Some(verb) = args.next() else { continue };
                    self.command_item(verb, args.clone(), &scene.id);
                    if let ("room.backdrop", Some(theme)) = (verb, args.next()) {
                        let mut metadata = ambition_platformer2d_world::rooms::RoomMetadata::default();
                        metadata.visual_profile.backdrop = Some(theme.to_owned());
                        for path in themes.backdrop_source_paths(&metadata) {
                            add(&mut self.backdrops, &path, &scene.id);
                        }
                    }
                }
                if let ambition_cutscene::CutsceneBeat::Dialogue {
                    speaker_character_id,
                    ..
                } = beat
                {
                    add(&mut self.characters, speaker_character_id, &scene.id);
                }
            }
        }
    }

    fn cast(&mut self, pack: &PreparedContentPack) -> Result<BTreeSet<String>, String> {
        let catalog =
            ambition_characters::actor::character_catalog::content_schema::lowered_catalog(pack)
                .ok_or("no character catalog")?;
        let moves = ambition_characters::moveset_content_schema::lowered_movesets(pack);
        let mut family = BTreeMap::<String, Vec<String>>::new();
        let mut targets = BTreeSet::new();
        for (id, row) in &catalog.characters {
            if let Some(target) = row.manifest_target() {
                targets.insert(target.to_owned());
            }
            if let Some(base) = &row.form_of {
                family.entry(base.clone()).or_default().push(id.clone())
            }
        }
        let mut done = BTreeSet::new();
        while let Some(id) = self
            .characters
            .keys()
            .find(|id| !done.contains(*id))
            .cloned()
        {
            done.insert(id.clone());
            let Some(row) = catalog.characters.get(&id) else {
                continue;
            };
            if let Some(target) = row.manifest_target() {
                add(&mut self.sheets, target, &id)
            }
            if let Some(fx) = &row.attack_vfx {
                add(&mut self.sheets, fx, &id)
            }
            if let Some(p) = &row.portrait {
                add(&mut self.portraits, &p.manifest, &id)
            }
            if let Some(item) = &row.held_item {
                add(&mut self.items, item, &id)
            }
            for look in row
                .form_of
                .iter()
                .chain(family.get(&id).into_iter().flatten())
            {
                add(&mut self.characters, look, &id);
            }
            for action in moves
                .and_then(|m| m.get(&id))
                .into_iter()
                .flat_map(|m| &m.moves)
            {
                let why = format!("{id}/{}", action.id);
                if let Some(item) = &action.equips {
                    add(&mut self.items, item, &why)
                }
                for (_, effect) in action.effect_refs() {
                    let key = match effect.key.as_str() {
                        "smash.summon_ride" => "character_id",
                        "smash.change_form" | "ambition.body.change_form" => "into",
                        _ => continue,
                    };
                    let params = json!(effect.params);
                    if let Some(who) = params[key].as_str() {
                        add(&mut self.characters, who, &why)
                    }
                }
                for effect in action.vfx_effects() {
                    add(&mut self.effects, &json!(effect).to_string(), &why)
                }
            }
        }
        Ok(targets)
    }
}

/// Resolve the same track overrides and adaptive descriptions as the game.
fn music_products(pack: &PreparedContentPack, selected: &worlds::Selection, input: &mut Inputs) -> Reasons {
    let mut products = Reasons::new();
    if let Some(cues) = ambition_audio::content_schema::lowered_music_cues(pack) {
        for row in cues.room_bindings() {
            if selected.rooms.contains(&row.room_id) {
                add(&mut input.music, &row.cue_id, &row.room_id);
            }
        }
        for row in cues.encounter_bindings() {
            if input.encounters.contains_key(&row.encounter_id) {
                add(&mut input.music, &row.cue_id, &row.encounter_id);
            }
        }
        for row in cues.boss_bindings() {
            if input.bosses.contains_key(&row.boss_id) {
                add(&mut input.music, &row.cue_id, &row.boss_id);
            }
        }
        for (cue, path) in cues.ungenerated() {
            if let Some(why) = input.music.get(cue) {
                add(&mut products, path, why);
            }
        }
        for cue in cues.cues() {
            let Some(why) = input.music.get(&cue.id) else { continue };
            if let Some(identity) = &cue.media_identity {
                add(&mut products, &identity.description_path, why);
            }
            for source in cue.sections.iter().flat_map(|s| &s.sources) {
                add(&mut products, &source.path, why);
            }
        }
    }
    if let Some(registry) = ambition_audio::content_schema::lowered_music_registry(pack) {
        for track in &registry.tracks {
            if let Some(why) = input.music.get(&track.id) {
                add(&mut products, &track.resolved_asset_path(), why);
            }
        }
    }
    products
}

fn report(
    pack: &PreparedContentPack,
    spec: &slice::Slice,
    selected: &worlds::Selection,
) -> Result<Value, String> {
    let mut input = Inputs::default();
    let themes = ambition_sprite_sheet::game_assets::RoomThemes::from_snapshot(
            pack.selected_libraries.as_ref().ok_or("no art library")?,
        )?;
    input.rooms(pack, selected, spec, &themes)?;
    add(&mut input.music, "something_worth_building", "launcher");
    // The loader prepares the fallback body before it asks for a room's bosses.
    add(&mut input.characters, "npc_boss", "fallback boss art");
    if let Some(cues) = ambition_audio::content_schema::lowered_music_cues(pack) {
        for row in cues.room_phase_tracks() {
            if selected.rooms.contains(&row.room_id) {
                add(&mut input.music, &row.track, &row.room_id);
            }
        }
    }
    let rules =
        ambition_content_schemas::rules::lowered_ambition_rules(pack).ok_or("no game rules")?;
    add(
        &mut input.characters,
        &rules.starting_character,
        "starting body",
    );
    for (id, _) in spec.starting_items.iter().flatten() {
        add(&mut input.items, id, "starting bag")
    }
    for id in &spec.also.characters {
        add(&mut input.characters, id, "also.characters")
    }
    for id in &spec.also.sheets {
        add(&mut input.sheets, id, "also.sheets")
    }
    for id in &spec.also.music {
        add(&mut input.music, id, "also.music")
    }
    input.scripts(pack, selected, &themes);
    let mut local = input.cast(pack)?;
    // A bag names the inventory item. The picture uses the id of the item in hand.
    if let Some(catalog) = ambition_items::content_schema::lowered_item_catalog(pack) {
        let pictures: Vec<_> = catalog.rows().filter_map(|(_, item)| {
            let held = item.held_item_id.as_ref()?;
            (held != &item.id && input.items.contains_key(&item.id)).then_some((held, &item.id))
        }).collect();
        for (held, item) in pictures {
            add(&mut input.items, held, item);
        }
    }
    let required_music = music_products(pack, selected, &mut input);
    for (kind, row) in ambition_sprite_sheet::prop_sheets::lowered_prop_sheets(pack)
        .into_iter()
        .flatten()
    {
        if row.resident {
            add(&mut input.sheets, row.target(kind), "resident prop");
        }
        local.insert(row.target(kind).to_owned());
        if let Some(cover) = &row.cover {
            local.insert(cover.sheet.clone());
        }
    }
    for (id, row) in ambition_items::content_schema::held_item_art::lowered_held_item_art(pack)
        .into_iter()
        .flatten()
    {
        if input.items.contains_key(id) {
            add(&mut input.assets, &row.path, id)
        }
    }
    for asset in pack.assets.values() {
        for owner in &asset.required_by {
            if owner.schema.0 == "character" && input.characters.contains_key(&owner.name) {
                add(&mut input.assets, &asset.path, &owner.name);
            }
        }
    }
    let snapshot = pack
        .selected_libraries
        .as_ref()
        .ok_or("pack has no selected libraries")?;
    let mut files = BTreeSet::new();
    let mut sounds = Reasons::new();
    let mut required_sounds = Reasons::new();
    if selected.rooms.contains(hotel_lift::LIFT) {
        for cue in hotel_lift::CUES {
            add(&mut required_sounds, cue, hotel_lift::LIFT);
        }
    }
    for library in snapshot.libraries.iter() {
        let selection = library
            .selection()?
            .ok_or("the slice needs a published library")?;
        // A track with a custom path can use a product from another cue.
        let music_units: BTreeSet<_> = required_music.keys()
            .filter_map(|path| selection.files.get(path))
            .map(|file| file.unit.as_str())
            .collect();
        let mut keep: BTreeSet<_> = input.sheets.keys().cloned().collect();
        for path in input
            .portraits
            .keys()
            .chain(input.assets.keys())
            .chain(library.manifest.embedded.iter())
        {
            if let Some(unit) = selection
                .files
                .get(path)
                .and_then(|f| f.unit.strip_prefix("target:"))
            {
                keep.insert(unit.to_owned());
            }
        }
        for file in snapshot
            .files
            .values()
            .filter(|f| f.library == library.manifest.id && f.generation.is_none())
        {
            files.insert(file.logical.clone());
        }
        // Other providers share the publication. Their actor tables have no row in this catalog.
        for (path, file) in &selection.files {
            if path.ends_with("_parts.ron") || path.ends_with("_portraits.ron") {
                if let Some(target) = file.unit.strip_prefix("target:") {
                    local.insert(target.to_owned());
                }
            }
        }
        for (path, file) in &selection.files {
            if let Some(cue) = file.unit.strip_prefix("producer:music:cue:") {
                if !input.music.contains_key(cue) && !music_units.contains(file.unit.as_str()) {
                    continue;
                }
            }
            // A wardrobe unit publishes many separate characters.
            if file.unit.starts_with("wardrobe:") {
                let name = path.rsplit('/').next().unwrap();
                if !name.starts_with("wardrobe_")
                    && !keep.iter().any(|id| {
                        name.strip_prefix(id)
                            .is_some_and(|rest| rest.starts_with('_'))
                    })
                {
                    continue;
                }
            }
            if path.starts_with("profiles/")
                || path.ends_with("_actor.ron")
                || path.ends_with(".yaml")
            {
                continue;
            }
            if let Some(relative) = path.strip_prefix("backgrounds/parallax_layers/") {
                if let Some((_, name)) = relative.split_once('/') {
                    let source = format!("backgrounds/parallax_layers/full/{name}");
                    if name.starts_with("hub_") || name.starts_with("cove_") {
                        add(&mut input.backdrops, &source, "title screen")
                    }
                    if !input.backdrops.contains_key(&source) {
                        continue;
                    }
                }
            }
            if let Some(target) = file.unit.strip_prefix("target:") {
                if local.contains(target) && !keep.contains(target) {
                    continue;
                }
                add(&mut input.sheets, target, "shared art");
            }
            if path == "audio/sfx.bank" {
                let bank =
                    ambition_sfx_bank::SfxBank::from_path(&selection.root().join(&file.path))
                        .map_err(|e| e.to_string())?;
                for entry in bank.iter() {
                    let id = entry.name.ok_or("sound bank has an unnamed entry")?;
                    if hotel_lift::CUES.contains(&id) {
                        if let Some(room) = required_sounds.get(id) {
                            add(&mut sounds, id, room);
                        }
                        continue;
                    }
                    let mut parts = id.split('.');
                    let family = parts.next().unwrap();
                    let owner = parts.next().unwrap_or_default();
                    if family == "mary_o" {
                        continue;
                    }
                    if family == "boss" && owner != "generic" {
                        let Some(why) = input
                            .bosses
                            .get(owner)
                            .or_else(|| input.bosses.get(&format!("{owner}_boss")))
                        else {
                            continue;
                        };
                        add(&mut sounds, id, why);
                    } else {
                        add(&mut sounds, id, "shared cue");
                    }
                }
            }
            files.insert(path.clone());
        }
    }
    // The package can contain a picture that the runtime cannot address.
    let catalog = snapshot.libraries.asset_manifest()?;
    let registered_backdrops: BTreeSet<_> = catalog.iter()
        .filter(|(id, _)| id.as_str().starts_with("background.parallax."))
        .filter_map(|(_, entry)| entry.logical_path.strip_prefix("content://")?.split_once('/').map(|(_, path)| path))
        .filter(|path| files.contains(*path))
        .collect();
    let rooms: Reasons = selected
        .files
        .iter()
        .flat_map(|(file, doc)| {
            doc["levels"]
                .as_array()
                .into_iter()
                .flatten()
                .map(move |l| (worlds::room(l).to_owned(), file.clone()))
        })
        .collect();
    Ok(
        json!({"schema":"ambition.slice.inputs.v1","title":spec.title,"entry_room":spec.entry_room,
        "rooms":rooms,"primary":selected.primary,"zones":selected.zones,"closed":selected.closed,
        "characters":input.characters,"sheets":input.sheets,"portraits":input.portraits,"music":input.music,
        "required_music":required_music,"required_sounds":required_sounds,"sounds":sounds,"bosses":input.bosses,"dialogues":input.dialogues,"cutscenes":input.scenes,"encounters":input.encounters,
        "items":input.items,"effects":input.effects,"backdrops":input.backdrops,"registered_backdrops":registered_backdrops,"assets":input.assets,"files":files}),
    )
}
