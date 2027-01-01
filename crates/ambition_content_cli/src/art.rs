//! Export prepared identities, dependencies and loose sheet resolution for authoring tools.

use ambition_content_pack::PreparedContentPack;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Describe this compiled pack. Missing local pixels remain inspectable.
pub fn describe(pack: Option<&PreparedContentPack>, roots: &[PathBuf]) -> Value {
    let catalog = pack.and_then(ambition_characters::actor::character_catalog::content_schema::lowered_catalog);
    let mut requested = BTreeSet::from(["idle".to_string(), "hit".to_string(), "death".to_string(), "death_idle".to_string()]);
    let movesets = pack.and_then(ambition_characters::moveset_content_schema::lowered_movesets);
    let mut bindings = BTreeMap::<String, BTreeMap<String, Vec<String>>>::new();
    let characters: Vec<_> = catalog.into_iter().flat_map(|catalog| &catalog.characters).map(|(id, row)| {
        let mut required: Vec<String> = ambition_sprite_sheet::inspection::requirements(row).into_iter().map(String::from).collect();
        required.extend(row.rest_row.iter().cloned());
        required.sort(); required.dedup();
        requested.extend(required.iter().map(|name| name.to_string()));
        let moves: Vec<_> = movesets.and_then(|table| table.get(id)).into_iter().flat_map(|table| &table.moves).map(|action| {
            let key = format!("{id}/{}", action.id);
            let chain: Vec<_> = std::iter::once(action.clip.clip.clone()).chain(action.clip.fallbacks.clone()).collect();
            if let Some(target) = row.manifest_target() {
                bindings.entry(target.to_string()).or_default().insert(key.clone(), chain.clone());
            }
            let effects: Vec<_> = action.effect_refs().into_iter().map(|(site, effect)|
                json!({"site": format!("{site:?}"), "key": effect.key, "params": effect.params})).collect();
            json!({"key": key, "move": action.id, "chain": chain, "effects": effects,
                   "vfx": action.vfx_effects().collect::<Vec<_>>()})
        }).collect();
        json!({"id": id, "provider": pack.map(|pack| pack.namespace.to_string()), "catalog": row,
               "sheet_target": row.manifest_target(), "moves": moves,
               "required_actions": required, "capabilities_complete": row.abilities.is_some()})
    }).collect();
    let actions: Vec<_> = requested.into_iter().collect();
    let mut sheets = serde_json::Map::new();
    let mut failures = Vec::new();
    fn visit(path: &Path, actions: &[String], bindings: &BTreeMap<String, BTreeMap<String, Vec<String>>>, sheets: &mut serde_json::Map<String, Value>, failures: &mut Vec<Value>) {
        let Ok(entries) = std::fs::read_dir(path) else { return; };
        let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
        entries.sort();
        for path in entries {
            if path.is_dir() { visit(&path, actions, bindings, sheets, failures); }
            else if path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.ends_with("_spritesheet.ron")) {
                match ambition_sprite_sheet::inspection::sheet(&path, actions, bindings) {
                    Ok(rows) => { sheets.insert(path.to_string_lossy().into_owned(), rows); }
                    Err(error) => failures.push(json!({"path": path, "error": error})),
                }
            } else if path.file_name().and_then(|name| name.to_str()).is_some_and(|name|
                name.ends_with("_portraits.ron") || name.ends_with("_parts.ron") || name.ends_with("_body_rig.ron")) {
                if let Err(error) = ambition_sprite_sheet::inspection::companion(&path) {
                    failures.push(json!({"path":path,"error":error}));
                }
            }
        }
    }
    for root in roots { visit(root, &actions, &bindings, &mut sheets, &mut failures); }
    let mut warnings: Vec<_> = pack.into_iter().flat_map(|pack| &pack.diagnostics)
        .map(|diagnostic| diagnostic.render()).collect();
    if let Some(pack) = pack {
        warnings.extend(clip_warnings(pack, sheets.values().filter_map(Value::as_array).flatten()));
    }
    let mut semantics = BTreeMap::new();
    for records in sheets.values().filter_map(Value::as_array) {
        for record in records {
            if let Some(actions) = record["actions"].as_object() {
                for name in actions.keys() {
                    if let Some(key) = ambition_sprite_sheet::inspection::semantic_key(name) { semantics.insert(name.clone(), key); }
                }
            }
        }
    }
    let worlds = pack.and_then(|pack| ambition_content_pack::lowered_rules::<ambition_platformer2d_world::world_manifest::AuthoredWorldManifest>(
        pack, ambition_platformer2d_world::world_manifest::WORLD_MANIFEST_SCHEMA))
        .map(|manifest| manifest.worlds.iter().map(|world| json!({"id": world.id, "file": world.file, "required": world.required})).collect::<Vec<_>>());
    json!({"scope": pack.map(crate::asset_scope::describe), "semantics": semantics, "tool_version": env!("CARGO_PKG_VERSION"), "worlds": worlds, "schema": "ambition.art_content.v3", "provider": pack.map(|pack| pack.namespace.to_string()), "pack": pack.map(|pack| pack.id.to_string()),
        "fingerprint": pack.map(|pack| pack.fingerprint.hex()), "characters": characters, "sheets": sheets, "failures": failures,
        "warnings": warnings,
        "sources": pack.into_iter().flat_map(|pack| pack.sources.iter()).map(|source| json!({"path": source.declared_path, "schema": source.schema.to_string(),
            "fingerprint": source.content_fingerprint})).collect::<Vec<_>>(),
        "assets": pack.into_iter().flat_map(|pack| pack.assets.values()).map(|asset| json!({"path": asset.path,
            "required_by": asset.required_by.iter().map(ToString::to_string).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "references": pack.into_iter().flat_map(|pack| pack.resolved_references.iter()).map(|reference| json!({"from": reference.declared_by.to_string(),
            "field": reference.field, "to": reference.target.to_string()})).collect::<Vec<_>>()})
}

/// Check roles that have a known character. A placement can change its body at run time.
fn clip_warnings<'a>(pack: &PreparedContentPack, sheets: impl Iterator<Item = &'a Value>) -> BTreeSet<String> {
    use ambition_cutscene::{CutsceneBeat, RoleCast, authored_beats, content_schema::lowered_cutscenes};
    let mut warnings = BTreeSet::new();
    let Some(catalog) = ambition_characters::actor::character_catalog::content_schema::lowered_catalog(pack) else {
        return warnings;
    };
    let mut names = BTreeMap::<&str, BTreeSet<&str>>::new();
    for sheet in sheets {
        let Some(product) = sheet["product"].as_str() else { continue };
        for row in sheet["rows"].as_array().into_iter().flatten() {
            if let Some(name) = row["name"].as_str() {
                names.entry(product).or_default().insert(name);
            }
        }
    }
    for script in lowered_cutscenes(pack).into_iter().flatten() {
        for beat in authored_beats(&script.beats) {
            let (CutsceneBeat::Command { line } | CutsceneBeat::Attempt { line, .. }) = beat else { continue };
            let mut args = line.split_whitespace();
            let (Some("actor.pose"), Some(who), Some(clip)) = (args.next(), args.next(), args.next()) else { continue };
            let character = if let Some(role) = who.strip_prefix('@') {
                let Some((_, RoleCast::Character(id) | RoleCast::FirstOf(id))) =
                    script.roles.iter().find(|(name, _)| name == role) else { continue };
                id.as_str()
            } else {
                who
            };
            let Some(product) = catalog.characters.get(character).and_then(|row| row.manifest_target()) else { continue };
            let Some(rows) = names.get(product) else { continue };
            if rows.contains(clip) { continue; }
            let mut nearest: Vec<_> = rows.iter().copied().collect();
            nearest.sort_by_cached_key(|row| strsim::levenshtein(clip, row));
            nearest.truncate(3);
            warnings.insert(format!("{}: {character} has no pose '{clip}' on sheet '{product}'. The nearest rows are {}.",
                script.id, nearest.join(", ")));
        }
    }
    warnings
}
