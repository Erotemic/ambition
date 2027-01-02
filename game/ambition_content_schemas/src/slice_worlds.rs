//! Read the same room selection for the build and for the asset report.
use super::slice::Slice;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(serde::Deserialize)]
struct Worlds {
    worlds: Vec<World>,
}
#[derive(serde::Deserialize)]
struct World {
    #[serde(default)]
    id: String,
    file: String,
    map_place: Option<MapPlace>,
}

#[derive(serde::Deserialize)]
enum MapPlace {
    Under(String),
    In(String),
}

pub struct Selection {
    pub files: BTreeMap<String, Value>,
    pub rooms: BTreeSet<String>,
    pub zones: BTreeSet<String>,
    pub closed: BTreeSet<String>,
    pub primary: String,
}

pub fn field<'a>(entity: &'a Value, key: &str) -> Option<&'a str> {
    entity["fieldInstances"]
        .as_array()?
        .iter()
        .find(|f| f["__identifier"] == key)?["__value"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub fn room(level: &Value) -> &str {
    field(level, "activeArea").unwrap_or_else(|| level["identifier"].as_str().unwrap())
}

fn read(path: &Path, watch: &mut impl FnMut(&Path)) -> Result<String, String> {
    watch(path);
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn select(
    root: &Path,
    slice: &Slice,
    mut watch: impl FnMut(&Path),
) -> Result<Selection, String> {
    let worlds: Worlds = ron::from_str(&read(&root.join("data/worlds.ron"), &mut watch)?)
        .map_err(|e| e.to_string())?;
    let mut files = BTreeMap::new();
    let mut rooms = BTreeSet::new();
    let mut zones = BTreeSet::new();
    let mut closed = BTreeSet::new();
    let mut primary = None;
    // A child can precede its parent in the manifest.
    let mut omitted = BTreeSet::new();
    if !slice.without_groups.is_empty() {
        loop {
            let count = omitted.len();
            for world in &worlds.worlds {
                let skip = match &world.map_place {
                    Some(MapPlace::Under(group)) => slice.without_groups.contains(group),
                    Some(MapPlace::In(parent)) => omitted.contains(parent),
                    None => false,
                };
                if skip { omitted.insert(world.id.clone()); }
            }
            if omitted.len() == count { break; }
        }
    }
    for world in worlds.worlds {
        if omitted.contains(&world.id) { continue; }
        let whole = slice.worlds.contains(&world.file);
        if !whole && slice.rooms.is_empty() {
            continue;
        }
        let path = root.join("worlds").join(&world.file);
        let mut doc: Value = serde_json::from_str(&read(&path, &mut watch)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let levels = doc["levels"]
            .as_array_mut()
            .ok_or_else(|| format!("{}: missing levels", world.file))?;
        levels.retain(|l| whole || Slice::matches(&slice.rooms, room(l)));
        if levels.is_empty() {
            continue;
        }
        let mut keys = BTreeSet::new();
        for level in levels {
            let id = room(level);
            if id == slice.entry_room {
                primary = Some(world.file.clone())
            }
            rooms.insert(id.to_owned());
            keys.insert(id);
            keys.insert(level["identifier"].as_str().unwrap());
        }
        let cards = path
            .canonicalize()
            .map_err(|e| e.to_string())?
            .with_extension("scenery.json");
        watch(cards.parent().unwrap());
        if cards.is_file() {
            let mut scenery: Value = serde_json::from_str(&read(&cards, &mut watch)?)
                .map_err(|e| format!("{}: {e}", cards.display()))?;
            let rows = scenery["rooms"]
                .as_object_mut()
                .ok_or("missing scenery rooms")?;
            rows.retain(|id, _| keys.contains(id.as_str()));
            if !rows.is_empty() {
                files.insert(
                    cards.file_name().unwrap().to_string_lossy().into_owned(),
                    scenery,
                );
            }
        }
        files.insert(world.file, doc);
    }
    let primary = primary.ok_or_else(|| {
        format!(
            "entry room {} is absent from the selection",
            slice.entry_room
        )
    })?;
    for doc in files.values_mut() {
        for level in doc
            .get_mut("levels")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            for layer in level["layerInstances"].as_array_mut().into_iter().flatten() {
                for entity in layer["entityInstances"]
                    .as_array_mut()
                    .into_iter()
                    .flatten()
                {
                    if entity["__identifier"] != "LoadingZone" {
                        continue;
                    }
                    let id = field(entity, "id")
                        .ok_or("loading zone without id")?
                        .to_owned();
                    zones.insert(id.clone());
                    let Some(target) = field(entity, "target_room") else {
                        continue;
                    };
                    if rooms.contains(target) || Slice::matches(&slice.generated, target) {
                        continue;
                    }
                    closed.insert(id);
                    // Keep the geometry for the bars. No link can point outside the graph.
                    for f in entity["fieldInstances"].as_array_mut().unwrap() {
                        match f["__identifier"].as_str() {
                            Some("target_room" | "target_zone") => f["__value"] = Value::Null,
                            Some("name") => f["__value"] = Value::String(slice.closed_says.clone()),
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    Ok(Selection {
        files,
        rooms,
        zones,
        closed,
        primary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keep_the_whole_area_and_close_only_external_links() {
        let root = std::env::temp_dir().join(format!("ambition-slice-{}", std::process::id()));
        std::fs::create_dir_all(root.join("worlds")).unwrap();
        std::fs::create_dir_all(root.join("data")).unwrap();
        std::fs::write(
            root.join("data/worlds.ron"),
            r#"(worlds: [(file:"a.ldtk"), (file:"b.ldtk")])"#,
        )
        .unwrap();
        let zone = |id: &str, target: &str| {
            json!({"__identifier":"LoadingZone","fieldInstances":[
                {"__identifier":"id","__value":id},
                {"__identifier":"target_room","__value":target},
                {"__identifier":"target_zone","__value":"in"},
                {"__identifier":"name","__value":"exit"}
            ]})
        };
        let a = json!({"levels":[
            {"identifier":"start","layerInstances":[{"entityInstances":[zone("east","other"),zone("up","tower/1"),zone("west","outside")]}]},
            {"identifier":"second","fieldInstances":[{"__identifier":"activeArea","__value":"start"}]},
            {"identifier":"outside"}
        ]});
        std::fs::write(root.join("worlds/a.ldtk"), a.to_string()).unwrap();
        std::fs::write(
            root.join("worlds/a.scenery.json"),
            r#"{"rooms":{"second":[],"outside":[]}}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("worlds/b.ldtk"),
            r#"{"levels":[{"identifier":"other"}]}"#,
        )
        .unwrap();
        let spec: Slice = ron::from_str(r#"(schema:"ambition.slice.v1",title:"test",entry_room:"other",rooms:["start","other"],generated:["tower/*"],closed_says:"closed")"#).unwrap();
        let result = select(&root, &spec, |_| {}).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(result.primary, "b.ldtk");
        assert_eq!(result.closed, BTreeSet::from(["west".to_owned()]));
        let levels = &result.files["a.ldtk"]["levels"];
        assert_eq!(levels.as_array().unwrap().len(), 2);
        let exits = &levels[0]["layerInstances"][0]["entityInstances"];
        assert_eq!(field(&exits[0], "target_room"), Some("other"));
        assert_eq!(field(&exits[1], "target_room"), Some("tower/1"));
        assert_eq!(field(&exits[2], "target_room"), None);
        assert_eq!(field(&exits[2], "target_zone"), None);
        assert_eq!(field(&exits[2], "name"), Some("closed"));
        assert_eq!(
            result.files["a.scenery.json"]["rooms"],
            json!({"second":[]})
        );
    }
}
