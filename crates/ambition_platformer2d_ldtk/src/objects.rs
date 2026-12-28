//! The `Object` entity of a map: a use of an [`ObjectTemplates`] row.
//!
//! [`LdtkProject::place_objects`] puts the parts of each one in its place, as
//! entities of the same layer. So conversion, validation and each reader of
//! the map see what the author would place by hand.

use std::collections::BTreeMap;

use ambition_platformer2d_world::object_templates::{read_params, FieldValue, ExpandedPart, NamedThing, ObjectScript, ObjectTemplates, ObjectUse};
use serde_json::Value;

use super::conversion::{LdtkEntityCtx, LdtkVocabulary, RoomEmission};
use super::fields::{field_bool, field_string, field_text};
use super::project::{field_value, LdtkEntityInstance, LdtkFieldInstance, LdtkProject};

/// The entity that places a template.
pub const OBJECT_ENTITY: &str = "Object";

/// The objects of a map that their parts took the place of.
#[derive(Clone, Debug, Default)]
pub struct PlacedObjects {
    /// Why an `Object` is still in the map.
    pub problems: Vec<String>,
    /// The scripts of the objects, each with the area it is in.
    pub scripts: Vec<(String, ObjectScript)>,
}

/// The id that the game knows an entity by, when it states one.
fn stated_id(entity: &LdtkEntityInstance) -> String {
    field_text(entity, "id").unwrap_or_else(|| entity.iid.clone())
}

/// What the `slots` field names, in its order.
fn slots(entity: &LdtkEntityInstance, ids: &BTreeMap<String, String>) -> Result<Vec<Option<NamedThing>>, String> {
    let Some(Value::Array(rows)) = field_value(&entity.field_instances, "slots") else {
        return Ok(Vec::new());
    };
    rows.iter()
        .map(|row| {
            let Some(iid) = row.get("entityIid").and_then(Value::as_str).or_else(|| row.as_str()) else {
                return Ok(None);
            };
            let id = ids.get(iid).ok_or_else(|| format!("`slots` names the entity `{iid}`, which is not in the map"))?;
            Ok(Some(NamedThing { id: id.clone(), reference: iid.to_owned() }))
        })
        .collect()
}

impl LdtkProject {
    /// [`Self::place_objects`], by value.
    pub fn with_objects(mut self, templates: &ObjectTemplates) -> Self {
        self.place_objects(templates);
        self
    }

    /// Replace each `Object` with the parts of its template. One that cannot be
    /// placed stays, and [`Self::validate`] says why.
    pub fn place_objects(&mut self, templates: &ObjectTemplates) {
        self.objects = PlacedObjects::default();
        let entities = || self.levels.iter().flat_map(|level| level.all_entity_instances());
        if !entities().any(|entity| entity.identifier == OBJECT_ENTITY) {
            return;
        }
        let ids: BTreeMap<String, String> = entities().map(|entity| (entity.iid.clone(), stated_id(entity))).collect();
        for level in &mut self.levels {
            let area = level.active_area();
            for layer in level.layer_instances.iter_mut().filter(|layer| layer.layer_type == "Entities") {
                let mut placed = Vec::with_capacity(layer.entity_instances.len());
                for entity in std::mem::take(&mut layer.entity_instances) {
                    if entity.identifier != OBJECT_ENTITY {
                        placed.push(entity);
                        continue;
                    }
                    match parts_of(&entity, templates, &ids) {
                        Ok((parts, scripts)) => {
                            placed.extend(parts);
                            self.objects.scripts.extend(scripts.into_iter().map(|script| (area.clone(), script)));
                        }
                        Err(why) => {
                            let named = format!("level '{}' Object {}", level.identifier, stated_id(&entity));
                            self.objects.problems.extend(why.into_iter().map(|why| format!("{named}: {why}")));
                            placed.push(entity);
                        }
                    }
                }
                layer.entity_instances = placed;
            }
        }
    }
}

fn parts_of(
    entity: &LdtkEntityInstance,
    templates: &ObjectTemplates,
    ids: &BTreeMap<String, String>,
) -> Result<(Vec<LdtkEntityInstance>, Vec<ObjectScript>), Vec<String>> {
    let name = field_text(entity, "template").ok_or_else(|| vec!["it names no `template`".to_owned()])?;
    let template = templates.0.get(&name).ok_or_else(|| {
        let known: Vec<&str> = templates.0.keys().map(String::as_str).collect();
        let known = if known.is_empty() { "none".to_owned() } else { known.join(", ") };
        vec![format!("there is no template `{name}`; the game has {known}")]
    })?;
    let id = stated_id(entity);
    let params = read_params(&field_string(entity, "params").unwrap_or_default()).map_err(|why| vec![why])?;
    let placed = template
        .expand(&ObjectUse {
            id: &id,
            at: (entity.px[0], entity.px[1]),
            flip_x: field_bool(entity, "flip_x").unwrap_or(false),
            params,
            slots: slots(entity, ids).map_err(|why| vec![why])?,
        })
        .map_err(|problems| problems.into_iter().map(|why| format!("template `{name}`: {why}")).collect::<Vec<_>>())?;
    let parts = placed.parts.into_iter().map(entity_of).collect();
    Ok((parts, placed.scripts))
}

/// What one part gives a room, for an owner that makes it while the room runs.
/// A part that refers to another thing of a map is refused.
pub fn emission_of(part: ExpandedPart) -> Result<RoomEmission, String> {
    super::conversion::entity_to_runtime(&entity_of(part), ambition_platformer2d_core::Vec2::ZERO, &LdtkVocabulary::engine(), &BTreeMap::new())
}

fn entity_of(part: ExpandedPart) -> LdtkEntityInstance {
    let value = |value| match value {
        FieldValue::Bool(value) => value.into(),
        FieldValue::Int(value) => value.into(),
        FieldValue::Float(value) => value.into(),
        FieldValue::Text(value) => value.into(),
    };
    LdtkEntityInstance {
        iid: part.id,
        identifier: part.noun,
        pivot: vec![0.0, 0.0],
        px: [part.at.0, part.at.1],
        width: part.size.0,
        height: part.size.1,
        field_instances: part.fields.into_iter().map(|(identifier, own)| LdtkFieldInstance { identifier, value: value(own) }).collect(),
    }
}

/// An `Object` has no conversion of its own: its parts are converted. One that
/// is still in the map is refused by [`LdtkProject::validate`].
pub(super) fn convert_object(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    field_text(ctx.entity, "template").ok_or("it names no `template`")?;
    Ok(RoomEmission::ignored())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_world::rooms::RoomSpec;

    const TEMPLATES: &str = r#"{ "toll_gate": (
        params: { "price": Int(default: 3) },
        size: (64, 96),
        slots: ["horse"],
        parts: {
            "gate": (noun: "LockWall", at: (40, 0), size: (16, 96), fields: { "gated_by": "{id}.paid" }),
            "lever": (noun: "Switch", at: (0, 64), size: (16, 32), fields: {
                "name": "Pay {price}", "action": "Activate", "on_activate": "flag.set {id}.paid", "requires": "wallet.coins >= {price}",
            }),
            "rider": (noun: "EnemySpawn", at: (16, 48), size: (16, 32), fields: { "name": "Rider", "character_id": "rider", "mounted_on": "{horse.ref}" }),
        },
    ) }"#;

    fn entity(iid: &str, noun: &str, at: [i32; 2], size: [i32; 2], fields: serde_json::Value) -> serde_json::Value {
        let fields: Vec<_> = fields.as_object().unwrap().iter()
            .map(|(name, value)| serde_json::json!({"__identifier": name, "__value": value})).collect();
        serde_json::json!({
            "iid": iid, "__identifier": noun, "__pivot": [0, 0], "px": at, "width": size[0], "height": size[1], "fieldInstances": fields,
        })
    }

    fn map(mut entities: Vec<serde_json::Value>) -> LdtkProject {
        entities.push(entity("start", "PlayerStart", [16, 16], [16, 16], serde_json::json!({})));
        entities.push(entity("horse-1", "EnemySpawn", [300, 48], [32, 32], serde_json::json!({"name": "Horse", "character_id": "horse"})));
        serde_json::from_value(serde_json::json!({
            "jsonVersion": "1.5.3",
            "levels": [{
                "identifier": "road", "iid": "road", "worldX": 0, "worldY": 0, "pxWid": 640, "pxHei": 160,
                "fieldInstances": [{"__identifier": "activeArea", "__value": "road"}],
                "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "__gridSize": 16, "entityInstances": entities}],
            }],
        }))
        .expect("the map parses")
    }

    fn room(map: LdtkProject) -> RoomSpec {
        map.to_room_set_with_entry("road", &LdtkVocabulary::engine()).expect("the map converts").into_rooms().remove(0)
    }

    /// Two objects of one template give the room that the same parts placed by
    /// hand give, each with its own price and its own flag.
    #[test]
    fn an_object_is_the_same_room_as_its_parts_placed_by_hand() {
        let templates: ObjectTemplates = ObjectTemplates::from_ron(TEMPLATES).unwrap();
        let object = |id: &str, x: i32, params: &str| entity(&format!("{id}-iid"), "Object", [x, 32], [64, 96], serde_json::json!({
            "id": id, "template": "toll_gate", "params": params, "slots": [{"entityIid": "horse-1", "layerIid": "l"}],
        }));
        let by_hand = |id: &str, x: i32, price: i32| [
            entity(&format!("{id}/gate"), "LockWall", [x + 40, 32], [16, 96], serde_json::json!({"id": format!("{id}/gate"), "gated_by": format!("{id}.paid")})),
            entity(&format!("{id}/lever"), "Switch", [x, 96], [16, 32], serde_json::json!({
                "id": format!("{id}/lever"), "name": format!("Pay {price}"), "action": "Activate",
                "on_activate": format!("flag.set {id}.paid"), "requires": format!("wallet.coins >= {price}"),
            })),
            entity(&format!("{id}/rider"), "EnemySpawn", [x + 16, 80], [16, 32], serde_json::json!({
                "id": format!("{id}/rider"), "name": "Rider", "character_id": "rider", "mounted_on": {"entityIid": "horse-1"},
            })),
        ];
        let placed = room(map(vec![object("north", 64, "price=5"), object("south", 192, "")]).with_objects(&templates));
        let wanted = room(map([by_hand("north", 64, 5), by_hand("south", 192, 3)].concat()));
        assert_eq!(serde_json::to_value(&placed).unwrap(), serde_json::to_value(&wanted).unwrap());
        assert_eq!(placed.switch_commands.len(), 2, "each has its own switch");
        assert_eq!(placed.mount_links.len(), 2, "the slot names the horse");
    }

    #[test]
    fn an_object_that_cannot_be_placed_refuses_the_map_and_says_why() {
        let templates: ObjectTemplates = ObjectTemplates::from_ron(TEMPLATES).unwrap();
        let refused = |map: LdtkProject| map.to_room_set_with_entry("road", &LdtkVocabulary::engine()).unwrap_err().join("\n");
        let one = |fields| map(vec![entity("o", "Object", [64, 32], [64, 96], fields)]);
        let why = refused(one(serde_json::json!({"template": "tol_gate"})).with_objects(&templates));
        assert!(why.contains("level 'road' Object o") && why.contains("no template `tol_gate`; the game has toll_gate"), "{why}");
        let why = refused(one(serde_json::json!({"template": "toll_gate", "params": "price=free"})).with_objects(&templates));
        assert!(why.contains("`price` is `free`") && why.contains("the slot `horse` names nothing"), "{why}");
        let why = refused(one(serde_json::json!({"template": "toll_gate"})));
        assert!(why.contains("with_objects"), "a map read with no templates: {why}");
    }
}
