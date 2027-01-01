//! Canonical registry of schemas owned by the engine.
//!
//! Both runtime composition and lightweight tooling consume this registry so the
//! schema set has one owner without requiring tools to link the public game facade.

pub use ambition_content_pack::SchemaRegistry;

mod looks;
pub use looks::{look_shader_schema, looks_schema, shader_problem};

/// Return the engine-owned schema set. Consumers may add capability-specific
/// schemas without knowing the internal crates that own the built-in entries.
/// Registration order has no semantic meaning; duplicate IDs are refused.
pub fn engine_schemas() -> SchemaRegistry {
    engine_schemas_without(&[])
}

/// The engine-owned schema set without the schemas of the content
/// capabilities in `omitted`: what a composition that does not install those
/// capabilities can admit. A pack that requires one of them is refused with
/// `MissingCapability` (A9, Q100). An engine profile names its omissions with
/// `EngineProfile::omitted_content_capabilities`.
pub fn engine_schemas_without(omitted: &[&str]) -> SchemaRegistry {
    let mut registry = SchemaRegistry::new();
    for schema in [
        ambition_characters::actor::character_catalog::character_catalog_schema(),
        // Schema ownership follows the capability, not the crate containing its types.
        ambition_characters::smash_fighter::content_schema::smash_fighter_schema(),
        // Move tables belong with the character capability whose catalog they reference.
        ambition_characters::moveset_content_schema::moveset_schema(),
        // An item in the hand is a part of what a character can do.
        ambition_characters::held_items::content_schema::held_items_schema(),
        ambition_combat::brain::fighter::content_schema::fighter_brain_ladder_schema(),
        ambition_combat::room_rules::room_rules_schema(),
        // The rules a match plays under belong with the match capability.
        ambition_match::match_rules::match_rules_schema(),
        // A projectile's look belongs with the projectile capability.
        ambition_projectiles::content_schema::projectile_visuals_schema(),
        ambition_projectiles::content_schema::motion_techniques_schema(),
        // A prop's sheet belongs with the sprite capability.
        ambition_sprite_sheet::prop_sheets::prop_sheets_schema(),
        ambition_sprite_sheet::grid::sprite_grids_schema(),
        ambition_sprite_sheet::prop_sheets::platform_looks_schema(),
        rooflines_schema(),
        // A gate portal belongs with the world's rooms. The world IR does not
        // link the content pack, so its rows are registered here.
        gate_portals_schema(),
        game_look_schema(),
        ui_theme_schema(),
        area_cards_schema(),
        portal_rules_schema(),
        looks_schema(),
        look_shader_schema(),
        hud_schema(),
        panels_schema(),
        door_locks_schema(),
        world_manifest_schema(),
        object_templates_schema(),
        actor_creation_rules_schema(),
        breakable_creation_rules_schema(),
        fracture_materials_schema(),
        ignition_looks_schema(),
        particle_looks_schema(),
        action_delivery_rules_schema(),
        object_behavior_rules_schema(),
        script_tables_schema(),
        // Capability schemas remain owned by the capability that can interpret them.
        ambition_items::content_schema::item_catalog_schema(),
        ambition_items::content_schema::dye_schema(),
        ambition_items::content_schema::held_item_art::held_item_art_schema(),
        ambition_items::content_schema::item_wells::item_wells_schema(),
        ambition_items::content_schema::wielded_item_art::wielded_item_art_schema(),
        ambition_items::content_schema::world_item_art::world_item_art_schema(),
        ambition_items::content_schema::worn_gear::worn_gear_schema(),
        ambition_encounter::content_schema::encounter_waves_schema(),
        // Boss schemas stay with the boss capability.
        ambition_boss_encounter::pattern::content_schema::boss_seed_library_schema(),
        ambition_boss_encounter::pattern::content_schema::boss_validator_bands_schema(),
        ambition_boss_encounter::pattern::content_schema::boss_profiles_schema(),
        ambition_boss_encounter::pattern::content_schema::boss_art_keys_schema(),
        ambition_boss_encounter::pattern::content_schema::boss_sheets_schema(),
        ambition_boss_encounter::pattern::content_schema::boss_encounter_schema(),
        ambition_audio::content_schema::music_registry_schema(),
        ambition_audio::content_schema::sfx_registry_schema(),
        ambition_audio::content_schema::music_cue_catalog_schema(),
        ambition_audio::content_schema::dialogue_voiceprints_schema(),
        // Quests belong with the quest capability that registers them.
        ambition_persistence::quest::content_schema::quest_book_schema(),
        ambition_persistence::story::milestones_schema(),
        ambition_cutscene::content_schema::cutscene_library_schema(),
        ambition_cutscene::content_schema::cutscene_settings_schema(),
        ambition_dialog::dialogue_settings_schema(),
    ] {
        if omitted.contains(&schema.capability.0.as_str()) {
            continue;
        }
        registry
            .register(schema)
            .expect("the engine's own schemas are registered once");
    }
    registry
}

/// Surface responses for breakage and generic fracture effects.
pub fn fracture_materials_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_vfx::fracture_material::{FractureMaterials, SCHEMA, problems};
    ambition_content_pack::rules_schema::<FractureMaterials>(
        SCHEMA,
        1,
        "vfx",
        "Material responses, sound cues, and default profiles for prop looks.",
        problems,
    )
}

/// Rows that a game's own modules read (`this.tables`).
pub fn script_tables_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_extension_host::tables::{AuthoredTables, SCRIPT_TABLES_SCHEMA};
    ambition_content_pack::rules_schema::<AuthoredTables>(
        SCRIPT_TABLES_SCHEMA,
        1,
        ambition_platformer2d_world::rooms::WORLD_CAPABILITY,
        "Tables that the game's scripts read: a shape in the kinds of script state, and rows by name.",
        AuthoredTables::problems,
    )
}

/// Where rain lands on the drawn houses of a game.
pub fn rooflines_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_sprite_sheet::rooflines::{problems, Rooflines, SCHEMA};
    ambition_content_pack::rules_schema::<Rooflines>(
        SCHEMA,
        1,
        ambition_sprite_sheet::prop_sheets::SPRITES_CAPABILITY,
        "Where rain lands on a prop's picture, by kind. `scripts/regen/rooflines.py` measures the lines.",
        problems,
    )
}

/// What the particles of each meaning look like in this game's rooms.
pub fn particle_looks_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_vfx::cue::{problems, ParticleLooks, SCHEMA};
    ambition_content_pack::rules_schema::<ParticleLooks>(
        SCHEMA,
        1,
        "vfx",
        "Particle looks by meaning (`foot_land`, `item_collect`). A row replaces the shared look in this game's rooms; an empty row has no particles.",
        problems,
    )
}

/// Palettes, direction, and timing for ignition presentation.
pub fn ignition_looks_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_content_pack::{CapabilityId, RuntimeDisposition, SchemaId, SchemaRegistration, SchemaVersion};
    use ambition_vfx::ignition::SCHEMA;
    SchemaRegistration {
        id: SchemaId::new(SCHEMA),
        version: SchemaVersion(1),
        capability: CapabilityId::new("vfx"),
        disposition: RuntimeDisposition::Runtime,
        doc: "Named fire looks and bindings for characters and props. Colors use linear RGB. Easing uses presentation seconds.",
        handler: std::sync::Arc::new(IgnitionSchema),
    }
}

struct IgnitionSchema;

impl ambition_content_pack::ContentSchemaHandler for IgnitionSchema {
    fn check(&self, facet: &ambition_content_pack::FacetSource<'_>, out: &mut ambition_content_pack::FacetOutcome) {
        use ambition_characters::actor::character_catalog::CHARACTER_SCHEMA;
        use ambition_content_pack::{DiagnosticCode, PendingRef, SchemaId};
        use ambition_sprite_sheet::prop_sheets::PROP_SHEET_ROW_SCHEMA;
        use ambition_vfx::ignition::{IgnitionLooks, SCHEMA, problems};
        let looks = match facet.parse::<IgnitionLooks>() {
            Ok(looks) => looks,
            Err(diagnostic) => {
                out.report(diagnostic);
                return;
            }
        };
        let id = facet.content_id_in(SCHEMA, "rules");
        for problem in problems(&looks) {
            out.report(facet.diagnostic(DiagnosticCode::MalformedSource, problem).about(id.clone()));
        }
        if out.failed() {
            return;
        }
        out.define(id.clone(), format!("{looks:?}"));
        for character in looks.characters.keys() {
            out.refer(PendingRef::new(SchemaId::new(CHARACTER_SCHEMA), character, "character", id.clone(), "characters"));
        }
        for prop in looks.props.keys() {
            out.refer(PendingRef::new(SchemaId::new(PROP_SHEET_ROW_SCHEMA), prop, "prop sheet", id.clone(), "props"));
        }
        out.lower(looks);
    }
}

/// The `gate_portals` schema: a game's gate portals, by the loading zone each
/// one holds (`ambition_platformer2d_world::rooms::GatePortalRows`).
pub fn gate_portals_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_world::rooms::{gate_portal_problems, GatePortalRows, GATE_PORTALS_SCHEMA, WORLD_CAPABILITY};
    ambition_content_pack::rules_schema::<GatePortalRows>(
        GATE_PORTALS_SCHEMA,
        1,
        WORLD_CAPABILITY,
        "The gate portals a game's rooms hold, by loading zone: the switch \
         that boots each portal, and the names of its portal and ring props.",
        gate_portal_problems,
    )
}

/// The `game_look` schema: how a game looks and feels, each field optional
/// (`ambition_platformer2d_world::game_look::GameLook`).
pub fn game_look_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_world::game_look::{game_look_problems, GameLook, GAME_LOOK_SCHEMA};
    use ambition_platformer2d_world::rooms::WORLD_CAPABILITY;
    ambition_content_pack::rules_schema::<GameLook>(
        GAME_LOOK_SCHEMA,
        1,
        WORLD_CAPABILITY,
        "How a game looks and feels in its own rooms. A field that is absent \
         is the engine's default.",
        game_look_problems,
    )
}

/// The `hud` schema: the readouts of a game
/// (`ambition_platformer2d_shared_tangle::gameplay_presentation::HudFile`).
pub fn hud_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_shared_tangle::gameplay_presentation::{HudFile, HUD_SCHEMA};
    use ambition_platformer2d_world::rooms::WORLD_CAPABILITY;
    ambition_content_pack::rules_schema::<HudFile>(
        HUD_SCHEMA,
        1,
        WORLD_CAPABILITY,
        "The readouts of a game: what each one shows, where it stands and when \
         it is up. With no slot, the game has no HUD.",
        HudFile::problems,
    )
}

/// The `panels` schema: the shops, lists and questions of a game
/// (`ambition_platformer2d_world::panels::PanelFile`).
pub fn panels_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_world::panels::{PanelFile, PANELS_SCHEMA};
    use ambition_platformer2d_world::rooms::WORLD_CAPABILITY;
    ambition_content_pack::rules_schema::<PanelFile>(
        PANELS_SCHEMA,
        1,
        WORLD_CAPABILITY,
        "Panels that a game opens over play: a shop, a list, a question. Each \
         row says what it shows, what it exchanges and what it runs.",
        PanelFile::problems,
    )
}

/// The `area_cards` schema: the card shown on entering each area of a game
/// (`ambition_platformer2d_world::area_cards`).
pub fn area_cards_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_world::area_cards::{area_card_problems, AreaCardRow, AREA_CARDS_SCHEMA};
    use ambition_platformer2d_world::rooms::WORLD_CAPABILITY;
    ambition_content_pack::rules_schema::<Vec<AreaCardRow>>(
        AREA_CARDS_SCHEMA,
        1,
        WORLD_CAPABILITY,
        "A game's areas: the card shown on entering each, and the rooms it holds.",
        area_card_problems,
    )
}

/// The `portal_rules` schema: how a game's portals throw a body
/// (`ambition_platformer2d_world::portal_rules`).
pub fn portal_rules_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_world::portal_rules::{PortalRules, PORTAL_RULES_SCHEMA};
    use ambition_platformer2d_world::rooms::WORLD_CAPABILITY;
    ambition_content_pack::rules_schema::<PortalRules>(
        PORTAL_RULES_SCHEMA,
        1,
        WORLD_CAPABILITY,
        "How the portals of a game throw a body: the least speed out, the wait before the same pair again, and the guard of the input at an exit.",
        PortalRules::problems,
    )
}

/// The `ui_theme` schema: the colours of a game's menus, boxes and readouts
/// (`ambition_platformer2d_world::ui_theme::UiTheme`).
pub fn ui_theme_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_world::rooms::WORLD_CAPABILITY;
    use ambition_platformer2d_world::ui_theme::{AuthoredUiTheme, UI_THEME_SCHEMA};
    ambition_content_pack::rules_schema::<AuthoredUiTheme>(
        UI_THEME_SCHEMA,
        1,
        WORLD_CAPABILITY,
        "The colours of a game's menus, boxes and readouts, by role. A role \
         that is absent has the colour of the engine theme that `like` names.",
        AuthoredUiTheme::problems,
    )
}

/// The `door_locks` schema: a game's door locks, by the loading zone each
/// one holds (`ambition_platformer2d_world::rooms::DoorLockRows`).
pub fn door_locks_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_world::rooms::{door_lock_problems, DoorLockRows, DOOR_LOCKS_SCHEMA, WORLD_CAPABILITY};
    ambition_content_pack::rules_schema::<DoorLockRows>(
        DOOR_LOCKS_SCHEMA,
        1,
        WORLD_CAPABILITY,
        "The locks on a game's doors, by loading zone: bars that rise when a \
         condition holds, or a chained padlock a held key opens.",
        door_lock_problems,
    )
}

/// The `world_manifest` schema: a game's world declaration (where play
/// starts, and each world file), as
/// `ambition_platformer2d_world::world_manifest::AuthoredWorldManifest`.
pub fn world_manifest_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_world::rooms::WORLD_CAPABILITY;
    use ambition_platformer2d_world::world_manifest::{world_manifest_problems, AuthoredWorldManifest, WORLD_MANIFEST_SCHEMA};
    ambition_content_pack::rules_schema::<AuthoredWorldManifest>(
        WORLD_MANIFEST_SCHEMA,
        1,
        WORLD_CAPABILITY,
        "A game's world declaration: the room a fresh session starts in, and \
         each world file by its id, the first one required.",
        world_manifest_problems,
    )
}

/// Named groups of placed things that an `Object` of a map places.
pub fn object_templates_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_world::object_templates::{object_template_problems, ObjectTemplates, OBJECT_TEMPLATES_SCHEMA};
    ambition_content_pack::rules_schema::<ObjectTemplates>(
        OBJECT_TEMPLATES_SCHEMA,
        1,
        ambition_platformer2d_world::rooms::WORLD_CAPABILITY,
        "Groups of placed things by name: parameters, slots and parts. An \
         `Object` in a map places one, and each part is an ordinary thing of \
         the room.",
        object_template_problems,
    )
}

/// Room-scoped bounds for native character composition.
pub fn actor_creation_rules_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_world::creation::{ActorCreationLimits, ACTOR_CREATION_RULES_SCHEMA};
    ambition_content_pack::rules_schema::<ActorCreationLimits>(
        ACTOR_CREATION_RULES_SCHEMA, 1, ambition_platformer2d_world::rooms::WORLD_CAPABILITY,
        "Bounds for actor batches, complete clusters, room population and initial behavior state. Zero disables that allowance.",
        |_| Vec::new(),
    )
}


/// Room-scoped bounds for native destructible creation.
pub fn breakable_creation_rules_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_world::creation::{BreakableCreationLimits, BREAKABLE_CREATION_RULES_SCHEMA};
    ambition_content_pack::rules_schema::<BreakableCreationLimits>(BREAKABLE_CREATION_RULES_SCHEMA, 1,
        ambition_platformer2d_world::rooms::WORLD_CAPABILITY,
        "Bounds for breakable batches, room population and display labels. Zero disables that allowance.",
        |_| Vec::new())
}

/// Room rules for callback work and retries.
pub fn action_delivery_rules_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_shared_tangle::action_results::{ActionDeliveryPolicy, ACTION_DELIVERY_RULES_SCHEMA};
    ambition_content_pack::rules_schema::<ActionDeliveryPolicy>(ACTION_DELIVERY_RULES_SCHEMA, 1,
        ambition_platformer2d_world::rooms::WORLD_CAPABILITY,
        "Positive callback attempt and per-tick budgets.",
        |_| Vec::new())
}

/// Room rules for reusable object behaviors and directed calls.
pub fn object_behavior_rules_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_platformer2d_world::creation::{ObjectBehaviorLimits, OBJECT_BEHAVIOR_RULES_SCHEMA};
    ambition_content_pack::rules_schema::<ObjectBehaviorLimits>(OBJECT_BEHAVIOR_RULES_SCHEMA, 1,
        ambition_platformer2d_world::rooms::WORLD_CAPABILITY,
        "Bounds for behavior instances, state, parameters, pending calls and active wait ticks.",
        |_| Vec::new())
}
