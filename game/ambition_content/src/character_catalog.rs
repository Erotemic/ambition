//! Ambition's character-catalog data and the cast it registers. This is
//! content, kept out of the engine core (R3.2).
//!
//! The catalog schema, parser, and App-local fragment registry live in
//! `ambition_characters::actor::character_catalog`. Runtime systems consume
//! the assembled `CharacterCatalog` resource. The RON stays in loose files
//! here so the Python tools can read them (`scripts/lib/content_tables.py`).

/// The name the cast's fragment registers under: the pack source with its
/// shared presets. The rows are in `data/characters/`, one file for each
/// character.
pub(crate) const CATALOG_SOURCE_PATH: &str = "data/character_catalog.ron";

/// The character catalog `pack` lowered, as an explicit immutable value.
///
/// Goes through the pack's compile, so a preset typo or a duplicate identity is
/// refused at composition, naming the character and field, not later as a
/// spawn-time fallback.
pub fn catalog_of(
    pack: &ambition_content_pack::PreparedContentPack,
) -> ambition_characters::actor::character_catalog::CharacterCatalog {
    let data = ambition_characters::actor::character_catalog::lowered_catalog(pack)
        .expect("the character schema lowers its catalog for every pack that compiles")
        .clone();
    ambition_characters::actor::character_catalog::CharacterCatalog::from_data(data)
}

/// The catalog of Ambition's SHIPPED pack: for a test or a tool whose subject
/// is the shipped roster. A composition reads [`catalog_of`] its own selection.
pub fn shipped_catalog() -> ambition_characters::actor::character_catalog::CharacterCatalog {
    catalog_of(crate::pack::shipped())
}

/// Register Ambition's immutable character fragment in one Bevy `App` and
/// rebuild the deterministic assembled catalog resource.
///
/// The fragment is lowered from the App's selected pack ([`crate::pack::select`]).
pub fn register(app: &mut bevy::prelude::App) {
    use ambition_characters::prepared::CharacterCatalogAppExt;

    let pack = crate::pack::select(app.world_mut());
    if crate::worlds::distribution().is_some() {
        app.add_systems(bevy::prelude::PostUpdate, report_missing_slice_art);
    }
    let catalog = catalog_of(&pack).data().clone();
    let rules = ambition_content_schemas::rules::lowered_ambition_rules(&pack).expect("Ambition has rules");
    validate_seats(&catalog, &rules.joining_characters).expect("each joining seat needs a character");
    app.register_character_catalog_fragment(
        catalog_fragment(catalog, &starting_character(&pack))
            .expect("the prepared catalog carries this provider's default character"),
    );
}

pub(crate) fn validate_seats(
    catalog: &ambition_characters::actor::character_catalog::CharacterCatalogData,
    ids: &[String],
) -> Result<(), String> {
    for (i, id) in ids.iter().enumerate() {
        if !catalog.characters.contains_key(id) {
            return Err(format!("joining_characters[{i}] names an unknown character `{id}`"));
        }
    }
    Ok(())
}

/// Check the looks that bodies use. The catalog also has rows outside the distribution.
fn report_missing_slice_art(
    forms: bevy::prelude::Query<(bevy::prelude::Entity, &ambition_characters::actor::CharacterForm), bevy::prelude::Changed<ambition_characters::actor::CharacterForm>>,
    catalog: bevy::prelude::Res<ambition_characters::actor::character_catalog::CharacterCatalog>,
    content: Option<bevy::prelude::Res<ambition_platformer2d::sprite_sheet::SpriteContent>>,
    mut reported: bevy::prelude::Local<std::collections::BTreeSet<String>>,
) {
    let Some(content) = content else { return };
    let registry = ambition_platformer2d::sprite_sheet::shared_baked_sheet_registry(&content);
    for (entity, form) in &forms {
        let Some(target) = catalog.get(form.id()).and_then(|row| row.manifest_target()) else { continue };
        if !target.ends_with(".png") && registry.get(target).is_none() && reported.insert(form.id().to_owned()) {
            bevy::log::warn!("slice: no sheet for {} (body {entity:?}, target {target})", form.id());
        }
    }
}

/// Ambition's character fragment from a lowered catalog: the App's selected
/// pack's at startup, a reload's candidate pack's at request time
/// (`crate::reload`).
pub fn catalog_fragment(
    catalog: ambition_characters::actor::character_catalog::CharacterCatalogData,
    starting_character: &str,
) -> Result<
    ambition_characters::actor::character_catalog::CharacterCatalogFragment,
    ambition_characters::actor::character_catalog::CharacterCatalogAssemblyError,
> {
    use ambition_characters::actor::character_catalog::CharacterCatalogFragment;
    Ok(CharacterCatalogFragment::from_prepared(
        CATALOG_SOURCE_PATH,
        crate::AMBITION_CONTENT_PROVIDER,
        Some(starting_character),
        catalog,
    )?
    // What an Ambition character that states no verbs can do as an actor.
    .with_actor_default_abilities(ambition_platformer2d_core::AbilitySet {
        double_jump: false,
        ..ambition_platformer2d_core::AbilitySet::classic_actor()
    })
    // Each of them swims, unless its file says that it drowns (Jon).
    .with_swimming_actors()
    // Ambition's actors keep the facing they jumped with, as Scout does (Jon,
    // 2026-10-30), so a back air strikes behind. A roll owes a recovery that a
    // person can punish. Scout's own roll owes none.
    .with_actor_footwork(ambition_platformer2d_core::ActorFootwork {
        holds_facing_in_air: true,
        dodge_roll_endlag: 0.2,
        evade_cancel_tail: 0.066_666_67,
        // A smash or a heavy finisher floors a fresh body. Every hit here
        // throws at twice its authored speed (`knockback_scale`): Scout's jab
        // and tilts are 110 to 243 px/s, his back air 250, his smashes 260 to
        // 300. A match floors at 250, on percent.
        tumble_speed: 255.0,
    })
    // How an Ambition character that names no provoked policy fights once
    // provoked. Without it, striking such a character provokes nothing.
    .with_default_provoked_profile("provoked_combatant"))
}

/// Register the whole cast this provider ships, as the plugin does.
///
/// Two registrations make one cast: the catalog fragment and the characters
/// built from its rows. A fixture that repeats them by hand can drop one and
/// still get a cast with no error, but that cast is not the shipped cast. A
/// cast with no characters stages no robot, so a reload that edits the robot's
/// move file is refused.
pub fn register_cast(app: &mut bevy::prelude::App) {
    register(app);
    register_characters(app);
}

/// Register every character this provider can build from the App's selected
/// pack (see [`buildable_ids`]).
///
/// Each definition names only what the row cannot say: the body built on the
/// row's sheet at its `posed_body` scale, the hurtbox inset from that body, and
/// the pack's move table. Everything else is the row, folded at preparation.
pub fn register_characters(app: &mut bevy::prelude::App) {
    let pack = crate::pack::select(app.world_mut());
    app.init_resource::<ambition_platformer2d::sprite_sheet::SpriteContent>();
    let sprite_content = app.world().resource::<ambition_platformer2d::sprite_sheet::SpriteContent>().clone();
    use ambition_platformer2d_assets::materialization::CharacterDefinitionAppExt;

    // ⭐ THE APP'S PACK, READ ONCE. Selecting here rather than per character is
    // what makes "which pack did this cast come from" one fact: a selection that
    // changed mid-loop would register half a roster from each. The rows and the
    // facets both come from it.
    let catalog = catalog_of(&pack);
    // The articulated-rig trial switch: read once, because it decides the cast.
    // The shipped game does not admit rigs (see `BodyRigAdmission`).
    let rigs_admitted =
        ambition_characters::actor::BodyRigAdmission::of(app.world()).admit;
    // One vocabulary for the whole cast: it is a function of the sheets, not
    // of the character, and building it per registration cost as much as the
    // preparation itself.
    let bindings = ambition_platformer2d_assets::materialization::definition::with_engine_vocabularies(
        &sprite_content,
        ambition_characters::prepared::CharacterBindings::default(),
    );
    for definition in buildable_definitions(&sprite_content, &catalog, &pack, rigs_admitted) {
        // A refusal stops the composition. A stable id authored by two
        // providers, or a display name shared by two characters, is two
        // authorities for one character; skipping the second registration would
        // let the first provider's definition take this row's facts.
        if let Err(error) = app.try_register_character(definition, bindings.clone()) {
            panic!("{error}");
        }
    }
}

/// Every character this provider builds, defined from `catalog`'s rows and
/// `pack`'s facets: the boot registration's and a reload's one road.
pub fn buildable_definitions(sprite_content: &ambition_platformer2d::sprite_sheet::SpriteContent,
    catalog: &ambition_characters::actor::character_catalog::CharacterCatalog,
    pack: &ambition_content_pack::PreparedContentPack,
    rigs_admitted: bool,
) -> Vec<ambition_platformer2d::character::CharacterDefinition> {
    use ambition_platformer2d::character::CharacterDefinition;
    let mut out = Vec::new();
    // Only the rows that state a body. A bare registration for an exploration
    // NPC would incorrectly replace its archetype-authored body.
    for id in rows_with_a_body_in(catalog.data()) {
        let Some(row) = catalog.get(id) else {
            continue;
        };
        // No derivable sheet target means nothing to wear. The load ledger
        // already reports that class; a registration that could not draw would
        // be a second reporter of one fact.
        let Some(sheet) = row.manifest_target() else {
            continue;
        };
        let mut definition =
            CharacterDefinition::new(id, row.display_name.clone(), crate::AMBITION_CONTENT_PROVIDER);
        // Keep the body and its catalog row. Report an omitted look only if a body wears it.
        if crate::worlds::distribution().is_none()
            || sheet.ends_with(".png")
            || ambition_platformer2d::sprite_sheet::shared_baked_sheet_registry(sprite_content).get(sheet).is_some()
        {
            definition = definition.with_sheet(sheet);
        }
        out.push(ambition_platformer2d::content::defined_from_the_sheets(
            sprite_content,
            pack,
            catalog.data(),
            id,
            definition,
            rigs_admitted,
        ));
    }
    out
}

/// The character this provider starts the player as: `starting_character` in
/// the pack's `ambition_rules.ron`.
///
/// A composition fact, not a row fact: which row a provider treats as its
/// default is the provider's choice (see `CharacterCatalogFragment::from_prepared`).
pub fn starting_character(pack: &ambition_content_pack::PreparedContentPack) -> String {
    ambition_content_schemas::rules::lowered_ambition_rules(pack)
        .expect("Ambition's pack states its tuning (`data/ambition_rules.ron`)")
        .starting_character
        .clone()
}

/// The character the SHIPPED pack starts the player as (test-only: a
/// composition reads its own selected pack).
#[cfg(test)]
pub fn shipped_starting_character() -> String {
    starting_character(crate::pack::shipped())
}

/// The rows of the SHIPPED pack's catalog that state how their body moves.
fn shipped_rows_with_a_body() -> impl Iterator<Item = &'static str> {
    rows_with_a_body_in(
        ambition_characters::actor::character_catalog::lowered_catalog(crate::pack::shipped())
            .expect("the character schema lowers its catalog for every pack that compiles"),
    )
}

/// The ids of every character `catalog` builds. A reload compares these: a
/// catalog edit that adds or removes a buildable character changes the cast's
/// membership, which a revision cannot do.
pub fn buildable_ids(
    catalog: &ambition_characters::actor::character_catalog::CharacterCatalog,
) -> std::collections::BTreeSet<String> {
    rows_with_a_body_in(catalog.data()).map(str::to_string).collect()
}

/// The rows of `catalog` that state how their body moves.
fn rows_with_a_body_in(
    catalog: &ambition_characters::actor::character_catalog::CharacterCatalogData,
) -> impl Iterator<Item = &str> {
    catalog
        .characters
        .iter()
        .filter(|(_, row)| row.locomotion.is_some() || row.locomotion_preset.is_some())
        .map(|(id, _)| id.as_str())
}

/// Every id the SHIPPED pack registers as a buildable character: every row that
/// states how its body moves. A composition's own cast is [`buildable_ids`] of
/// its selected catalog. A character is in the cast because its row says
/// what it is, not because a list names it.
pub fn shipped_buildable_cast() -> impl Iterator<Item = &'static str> {
    shipped_rows_with_a_body()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shipped cast, prepared: each character's definition folded with its
    /// row, which is the one authority on what the character is.
    pub(super) fn prepared_cast_app() -> bevy::prelude::App {
        let mut app = bevy::prelude::App::new();
        crate::character_catalog::register_cast(&mut app);
        ambition_characters::prepared::close_preparation_barrier_without_admission(app.world_mut());
        ambition_platformer2d_shared_tangle::app_finalization::finalize(&mut app);
        app
    }

    /// Every boss is an instance of a prepared character. Marshal Gallus had a
    /// fight and art and no character, so the Hall and the art export did not
    /// know him.
    #[test]
    fn every_boss_is_an_instance_of_a_prepared_character() {
        let app = prepared_cast_app();
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();
        let profiles = ambition_boss_encounter::pattern::content_schema::lowered_boss_profiles(
            crate::pack::shipped(),
        )
        .expect("the pack authors bosses");
        let unprepared: Vec<(&str, &str)> = profiles
            .values()
            .filter(|profile| prepared.get(&profile.character).is_none())
            .map(|profile| (profile.id.as_str(), profile.character.as_str()))
            .collect();
        assert!(unprepared.is_empty(), "these bosses name no prepared character: {unprepared:?}");
        assert_eq!(
            prepared.get("npc_marshal_gallus").map(|gallus| gallus.display_name.as_str()),
            Some("Marshal Gallus"),
        );
    }

    /// A row that states how its body moves is a character this game builds,
    /// with the body, policy, death, action set and traits its row states.
    ///
    /// Twenty-four characters were a Rust file each that stated only what the
    /// row can now say. The row is their one authority. Being BUILT is what brings a character its
    /// move table from the pack, so the move table is what this checks for
    /// buildability, beside the row's own facts.
    #[test]
    fn a_row_that_states_its_body_is_built_with_that_body() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let app = prepared_cast_app();
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();
        let catalog = shipped_catalog();
        let movesets =
            ambition_characters::moveset_content_schema::lowered_movesets(crate::pack::shipped())
                .expect("the pack authors move tables");

        let mut bodies = 0;
        let mut stated = 0;
        for (id, row) in catalog.iter() {
            // The facts a row can state whether or not it states a body. A row
            // that is not prepared is checked by the body rows below.
            if let Some(character) = prepared.get(id) {
                if row.mass.is_some() {
                    assert_eq!(character.vitals.mass, row.mass, "`{id}` weighs what its row says");
                    stated += 1;
                }
                if row.mount.is_some() {
                    assert_eq!(character.mount, row.mount, "`{id}` rides as its row says");
                    stated += 1;
                }
                if row.dream_seed.is_some() {
                    assert_eq!(character.dream_seed, row.dream_seed, "{id}");
                    stated += 1;
                }
                if row.held_item.is_some() {
                    assert_eq!(character.held_item, row.held_item, "{id}");
                    stated += 1;
                }
                if row.ranged_vfx.is_some() {
                    assert_eq!(character.ranged_vfx, row.ranged_vfx, "`{id}`'s shots look as its row says");
                    stated += 1;
                }
                if row.abilities.is_some() {
                    assert_eq!(character.abilities, catalog.ability_set(id), "{id}");
                    stated += 1;
                }
                if row.contact_damage.is_some() {
                    assert_eq!(character.contact_damage, row.contact_damage, "{id}");
                    stated += 1;
                }
                if let Some(name) = row.provoked_profile.as_deref() {
                    assert_eq!(
                        character.provoked_profile.as_ref(),
                        catalog.autonomous_profile(name),
                        "`{id}` is provoked into the policy its row names"
                    );
                    stated += 1;
                }
                if row.posed_body.is_some() {
                    let scale = ambition_platformer2d::character_sprites::posed_body_world_per_pixel(&sprite_content,
                        catalog.data(),
                        id,
                    )
                    .map(|world_per_pixel| {
                        ambition_characters::actor::definition::BodySource::SpriteAuthored {
                            world_per_pixel,
                        }
                    });
                    assert_eq!(character.body, scale, "`{id}` is built at its row's scale");
                    stated += 1;
                }
            }
            if row.locomotion.is_none() && row.locomotion_preset.is_none() {
                continue;
            }
            bodies += 1;
            let character = prepared
                .get(id)
                .unwrap_or_else(|| panic!("`{id}` states a body and is not prepared"));
            // Preparation resolves an unstated free-flight baseline, so the
            // gait is what is compared.
            let gait = |walk: Option<ambition_characters::actor::CharacterLocomotion>| {
                walk.map(|walk| (walk.run_speed, walk.move_style, walk.surface_walker))
            };
            assert_eq!(gait(character.locomotion), gait(catalog.locomotion(id)), "{id}");
            if let Some(health) = row.max_health {
                assert_eq!(character.vitals.max_health, Some(health), "{id}");
            }
            if row.death_traits.is_some() {
                assert_eq!(character.death_traits, row.death_traits, "{id}");
            }
            let policy = row.autonomous_profile.as_ref().or_else(|| {
                catalog.autonomous_profile(row.named_autonomous_profile.as_deref()?)
            });
            if policy.is_some() {
                assert_eq!(character.autonomous_profile.as_ref(), policy, "{id}");
            }
            // The preset the row names, lowered as preparation lowers it.
            let named = catalog
                .data()
                .action_set_presets
                .get(&row.default_action_set)
                .map(ambition_characters::prepared::action_presets::action_set_from_preset);
            assert_eq!(
                character.kit.action_set(),
                named.as_ref(),
                "`{id}` fights with a different action set from the one its row names"
            );
            if movesets.contains_key(id.as_str()) {
                assert!(
                    character.authored_moveset.is_some(),
                    "`{id}` states a body and the pack authors its moves, but it was \
                     not built, so it fights with no moves"
                );
            }
        }
        assert!(bodies >= 29, "only {bodies} rows state a body");
        assert!(stated >= 34, "only {stated} row facts were compared");

        let get = |id: &str| prepared.get(id).unwrap_or_else(|| panic!("`{id}`"));
        assert_eq!(
            get("npc_alice").locomotion.map(|walk| walk.run_speed),
            Some(210.0),
            "the hall walk"
        );
        assert!(get("sandbag").practice_target, "the sandbag exists to be hit");
        // Rows that used to name a preset their Rust file overruled, so the
        // preset they name now is the one that must hold their real numbers.
        let lookout_shot = get("npc_pirate_lookout").kit.action_set().and_then(|set| set.ranged.clone());
        assert_eq!(
            lookout_shot.map(|shot| (shot.style, shot.speed, shot.damage)),
            Some((ambition_characters::brain::action_set::RangedStyle::Pistol, 500.0, 1)),
            "the ranger fires the flintlock its crew file states, not the old arrow preset"
        );
        for id in ["npc_goblin_brute", "npc_raid_brute"] {
            let kit = get(id).authored_moveset.as_ref().expect("the brute has a maul kit");
            assert_eq!(kit.verbs.get("attack").map(String::as_str), Some("goblin_maul_drop"));
        }
        // The giant's fists are drawn at the giant's scale: the fist row names
        // the giant's, it does not restate the number.
        assert_eq!(
            get("npc_giant_gnu_hands").body,
            Some(ambition_characters::actor::definition::BodySource::SpriteAuthored {
                world_per_pixel: 1.3
            }),
            "a fist is drawn the size of the hand that throws it"
        );
        let slug = get("npc_puppy_slug").abilities.expect("the slug states its verbs");
        assert!(
            slug.move_horizontal && !slug.jump && !slug.attack,
            "the slug crawls, and that is all it does: {slug:?}"
        );
        // The four capabilities a player who possesses the automaton inherits,
        // and nothing specific to a platform fighter.
        let pca = get("perfect_cellular_automaton").abilities.expect("the automaton states its verbs");
        assert!(
            pca.blink && pca.fly && pca.fly_toggle && pca.shield && pca.dash && pca.attack,
            "the automaton lost a capability its row grants: {pca:?}"
        );
        assert!(
            !pca.double_jump && !pca.fast_fall && !pca.dodge && !pca.ledge_grab,
            "the automaton gained a platform fighter's verb: {pca:?}"
        );
        assert_eq!(
            get("npc_pirate_heavy_iron_mary")
                .provoked_profile_id
                .as_ref()
                .map(|profile| profile.as_str().to_string()),
            Some("ambition::pirate_boarder_heavy".to_string()),
            "a heavy pirate is provoked into the heavy boarder"
        );
        assert!(
            get("npc_emmy_noether").preserves_mirror_symmetry,
            "two CPU Emmys must think on one stream"
        );
        assert!(
            !get("npc_pirate_admiral").preserves_mirror_symmetry,
            "an ordinary fighter does not share a cognitive stream"
        );
    }

    /// The kernel guide has its own `CharacterDefinition`, and no abilities (D56).
    ///
    /// It authors identity (its walk, its four health) and nothing about its body
    /// or abilities. It has two attacks for when it is provoked (its action set,
    /// `kernel_guide_slate`: Jon, 2026-10-10), and an action set is not an ability. `register_characters` excludes exploration NPCs because a
    /// bare registration would replace the archetype-authored body, so the
    /// archetype road must stay in charge of both.
    ///
    /// Compared with a peer (Alice, a hub NPC that made the same migration) and a
    /// control (the vault keeper, which has not), so the change is one
    /// character's, not a sweep of the hall.
    #[test]
    fn the_kernel_guide_authors_an_identity_and_no_abilities() {
        let mut app = bevy::prelude::App::new();
        crate::character_catalog::register_cast(&mut app);
        // A content question, not an admission one. This fixture installs no
        // technique handlers, so real admission would withhold characters that name a
        // native effect. The raw road is named explicitly.
        ambition_characters::prepared::close_preparation_barrier_without_admission(app.world_mut());
        ambition_platformer2d_shared_tangle::app_finalization::finalize(&mut app);
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();

        let guide = prepared
            .get("npc_kernel_guide")
            .expect("the Kernel Guide has a CharacterDefinition of its own");
        assert!(
            guide.sheet.is_some(),
            "the guide prepared without a sheet, so its identity cannot draw"
        );
        assert_eq!(
            guide.vitals.max_health,
            Some(4),
            "the guide has no health of its own, which is the fallback the \
             authored road exists to remove"
        );
        assert!(
            guide.locomotion.is_some(),
            "the guide states no walk, so its body still takes one from an \
             archetype it no longer needs to ask"
        );

        // The absences are the content.
        assert!(
            guide.abilities.is_none(),
            "a capability set was invented for a tutorial NPC to fill out its \
             definition, which is the one thing Jon's ruling forbade"
        );
        assert!(
            guide.body.is_none(),
            "the registration brought a body and therefore REPLACED the \
             archetype-authored one — the exact failure `register_characters` \
             excludes exploration NPCs to avoid"
        );

        // The peer that made this migration, and the one that has not.
        let alice = prepared.get("npc_alice").expect("Alice is prepared");
        assert_eq!(
            (guide.abilities.is_some(), guide.body.is_some()),
            (alice.abilities.is_some(), alice.body.is_some()),
            "the guide prepared differently from the hub NPC it was modelled on"
        );
        // Every catalog row is prepared (AP30), so the control is what the
        // vault keeper AUTHORS: nothing beyond its row.
        let keeper = prepared
            .get("npc_vault_keeper")
            .expect("every catalog row is a prepared character");
        assert!(
            keeper.locomotion.is_none() && keeper.body.is_none(),
            "another hub NPC gained authored body facts too, so this was a rule \
             that swept the hall rather than one character taking its own identity"
        );
    }

    /// Practice-target characters may own attack actions, but their autonomous
    /// policy must neither notice nor reach opponents. The count assertion keeps
    /// the invariant non-vacuous if the cast changes.
    #[test]
    fn practice_target_characters_do_not_strike_back() {
        let mut app = bevy::prelude::App::new();
        crate::character_catalog::register_cast(&mut app);
        // A content question, not an admission one. This fixture installs no
        // technique handlers, so real admission would withhold characters that name a
        // native effect. The raw road is named explicitly.
        ambition_characters::prepared::close_preparation_barrier_without_admission(app.world_mut());
        ambition_platformer2d_shared_tangle::app_finalization::finalize(&mut app);
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();

        let mut targets = 0;
        for id in prepared.ids() {
            let character = prepared
                .get(id)
                .unwrap_or_else(|| panic!("`{id}` is in the registry's own id list"));
            if !character.practice_target {
                continue;
            }
            targets += 1;
            let policy = character
                .autonomous_profile
                .unwrap_or_else(|| panic!("`{id}` is a practice target that states no policy, so what it does when hit is whatever a default happens to say"));
            assert_eq!(
                (policy.aggro_radius, policy.attack_range),
                (0.0, 0.0),
                "`{id}` is authored as a practice target and its policy notices \
                 targets at {}px and reaches them at {}px — a dummy that \
                 counter-attacks is not a dummy. ⚠ its KIT is not the thing to \
                 fix: both sandbags carry `sandbag_punch` on purpose, and the \
                 policy is what keeps the fist unused",
                policy.aggro_radius,
                policy.attack_range
            );
        }
        assert!(
            targets >= 2,
            "this cast holds {targets} practice targets and Ambition ships two \
             (`sandbag`, `sandbag_infinite`), so the guard above checked nothing \
             — which is exactly how its roster-side ancestor went quietly vacuous"
        );
    }
    use ambition_platformer2d_session::initial_body::StartingCharacter;

    /// What the mounts and their riders ARE, through preparation: the admiral
    /// and the raiders board a shark and are not ridden, the shark and the giant
    /// are ridden and board nothing, and a fist is neither. Their rows state it;
    /// every road that builds them inherits it (`prepared_match` unions
    /// `pilotable_classes` into `CanPilot`), so the admiral's summoned shark can
    /// be boarded from the character-select grid too.
    #[test]
    fn the_mounts_and_their_riders_are_what_their_rows_say() {
        let app = prepared_cast_app();
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();
        let get = |id: &str| prepared.get(id).unwrap_or_else(|| panic!("`{id}` is not prepared"));
        for rider in ["npc_pirate_admiral", "npc_pirate_raider", "npc_pirate_heavy_iron_mary"] {
            let mount = get(rider).mount.clone().unwrap_or_default();
            assert_eq!(mount.pilotable_classes, vec!["shark".to_string()], "`{rider}` boards a shark");
            assert!(mount.class.is_none(), "`{rider}` became something you can ride");
        }
        for (ridden, class) in [("npc_burning_flying_shark", "shark"), ("npc_giant_gnu", "giant")] {
            let mount = get(ridden).mount.clone().unwrap_or_default();
            assert_eq!(mount.class.as_deref(), Some(class), "`{ridden}` is a mount");
            assert!(mount.pilotable_classes.is_empty(), "`{ridden}` rides nothing");
        }
        assert!(get("npc_giant_gnu_hands").mount.is_none(), "a hand is neither ridden nor rides");
        // The giant is far heavier than the scholar on it, so the pair's centre of
        // gravity is on the giant.
        assert!(get("npc_giant_gnu").vitals.mass > get("npc_giant_gnu_hands").vitals.mass);
        for id in ["npc_giant_gnu", "npc_giant_gnu_hands", "npc_pirate_raider", "npc_pirate_heavy_iron_mary"] {
            assert!(get(id).contact_damage.is_none(), "touching `{id}` must not hurt");
        }
        assert_eq!(get("npc_pirate_raider").held_item.as_deref(), Some("gun_sword"));
        assert_eq!(get("npc_pirate_heavy_iron_mary").held_item.as_deref(), Some("gun_sword_heavy"));
        assert_eq!(
            get("npc_puppy_slug").dream_seed,
            Some(0.271828),
            "the slug's own psychedelic pass"
        );
    }

    /// The weapons leave the body where they are drawn, and look like
    /// themselves. Asked of the prepared kit, the form a body fires.
    ///
    /// The pistol barrel scales with the fighter. Check both forms.
    ///
    /// The Projectile Polygon fires from a head-mounted cannon: the muzzle is
    /// forward of and above the body origin (up is negative, as `BodyOrigin`'s
    /// own -8.0 is), as a FRACTION of body height, not pixels (a pixel value is
    /// scaled by the height and lands a body away). The numbers are tuned
    /// against a sprite and may move; the signs and the model may not.
    #[test]
    fn the_weapons_leave_the_body_where_they_are_drawn() {
        use ambition_characters::brain::action_set::{Muzzle, PISTOL_ROUND_VISUAL};
        let app = prepared_cast_app();
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();
        let ranged = |id: &str| {
            prepared
                .get(id)
                .and_then(|character| character.kit.action_set())
                .and_then(|set| set.ranged.clone())
                .unwrap_or_else(|| panic!("`{id}` states a ranged action"))
        };

        for form in ["officer", "officer_buff"] {
            let pistol = ranged(form);
            let muzzle = pistol.discharge.expect("sidearm discharge").muzzle;
            let Muzzle::Offset { x, y } = muzzle else {
                panic!("{form} needs a barrel offset in body units, got {muzzle:?}");
            };
            assert!(x > 0.0 && x <= 1.0 && y < 0.0 && y >= -1.0, "{form} barrel at ({x}, {y})");
            assert_eq!(pistol.visual.as_deref(), Some(PISTOL_ROUND_VISUAL));
        }

        let cannon = ranged("projectile_polygon");
        assert!(cannon.charge.is_some(), "the charge shot is the character");
        let muzzle = cannon.discharge.expect("the cannon states where it fires from").muzzle;
        let Muzzle::Offset { x, y } = muzzle else {
            panic!("the cannon fires from {muzzle:?}, so the beast launches from its midriff");
        };
        assert!(y < 0.0, "the cannon is at or below the body origin (y = {y})");
        assert!(x > 0.0, "the cannon is not forward of the body (x = {x})");
        assert!(
            x.abs() <= 1.0 && y.abs() <= 1.0,
            "the muzzle ({x}, {y}) is not a fraction of body height"
        );
    }

    /// Every pirate is provoked into the boarder policy its row names, through
    /// preparation (the form the runtime uses), and registration visits it.
    /// The heavies take the heavy boarder. A character that is not a pirate
    /// keeps its provider's default, so the rows are not a blanket rule.
    #[test]
    fn every_pirate_is_provoked_into_the_boarder_its_row_names() {
        let app = prepared_cast_app();
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();
        let provoked = |id: &str| {
            prepared
                .get(id)
                .unwrap_or_else(|| panic!("`{id}` is not prepared"))
                .provoked_profile_id
                .as_ref()
                .map(|profile| profile.as_str().to_string())
        };
        let registered: std::collections::BTreeSet<&str> = shipped_buildable_cast().collect();
        let catalog = shipped_catalog();
        let mut pirates = 0;
        for id in catalog.data().characters.keys().filter(|id| id.starts_with("npc_pirate_")) {
            pirates += 1;
            let expected = if id.contains("pirate_heavy") {
                "ambition::pirate_boarder_heavy"
            } else {
                "ambition::pirate_boarder"
            };
            assert_eq!(provoked(id).as_deref(), Some(expected), "`{id}` when struck");
            assert!(registered.contains(id.as_str()), "`{id}` is never registered");
        }
        assert!(pirates >= 9, "only {pirates} pirate rows");
        let alice = provoked("npc_alice");
        assert!(
            !alice.as_deref().is_some_and(|profile| profile.contains("pirate_boarder")),
            "a character that is not a pirate became a boarder: {alice:?}"
        );
    }

    /// The parrot's pins, beside the definition that states them.
    ///
    /// `is_aerial` stays a catalog answer (`body_kind: Floating`). `mass` was not
    /// carried over: it had no effect on a creature that is neither a mount nor a
    /// rider.
    #[test]
    fn the_parrot_authors_the_body_its_archetype_row_used_to() {
        use ambition_characters::brain::{CharacterBrainTemplate, MoveStyleSpec};

        let app = prepared_cast_app();
        let definition = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>()
            .get("stochastic_parrot")
            .expect("the parrot is prepared");
        assert_eq!(definition.vitals.max_health, Some(3));
        let locomotion = definition.locomotion.expect("it states how it flies");
        assert_eq!(locomotion.run_speed, 240.0);
        assert!(matches!(locomotion.move_style, MoveStyleSpec::Float));
        let profile = definition.autonomous_profile.expect("the dive-bomber policy");
        assert_eq!(profile.template, CharacterBrainTemplate::Aerial);
        assert_eq!(profile.aggro_radius, 620.0);
        assert!(
            definition
                .kit
                .action_set()
                .is_some_and(|set| set.melee.is_some()),
            "the peck is what makes a dive a threat"
        );

        // Control: the catalog still owns gravity-freedom.
        assert!(
            matches!(
                shipped_catalog().body_kind("stochastic_parrot"),
                Some(ambition_characters::actor::character_catalog::CharacterBodyKind::Floating)
            ),
            "the parrot stopped being Floating in the catalog, which is where its \
             gravity-freedom lives now that the archetype row is gone"
        );
    }

    /// Every character this game builds states its own body: a gait from its
    /// row or its file. No buildable character borrows one from an archetype.
    ///
    /// This was a floor that only grew (19 on 2026-08-12) with a control that
    /// said the migration was not finished. The migration finished with AP67,
    /// so the floor is now the whole cast, and the control is a character that
    /// states no body.
    #[test]
    fn every_buildable_character_states_its_body() {
        // Asked of the prepared character: a gait from its row or its file.
        let app = prepared_cast_app();
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();
        let incomplete: Vec<&str> = crate::character_catalog::shipped_buildable_cast()
            .filter(|id| {
                !prepared
                    .get(id)
                    .is_some_and(|character| character.locomotion.is_some())
            })
            .collect();
        assert!(
            incomplete.is_empty(),
            "{incomplete:?} are built and state no gait, so their bodies come from \
             somewhere other than the character"
        );
        // Only a registered character gets its authored moves.
        let registered: std::collections::BTreeSet<&str> = shipped_buildable_cast().collect();
        let catalog = shipped_catalog();
        let unused: Vec<&String> = ambition_characters::moveset_content_schema::lowered_movesets(crate::pack::shipped())
            .expect("the shipped pack carries a move section")
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| catalog.knows(id) && !registered.contains(id.as_str()))
            .collect();
        assert!(unused.is_empty(), "these have authored moves and no `locomotion`, so nobody uses the moves: {unused:?}");
        let total = crate::character_catalog::shipped_buildable_cast().count();
        assert!(total >= 44, "only {total} buildable characters");

        // Control: a hub NPC whose row states no body reads as incomplete, so the
        // signal distinguishes.
        assert!(
            prepared
                .get("npc_vault_keeper")
                .is_some_and(|keeper| keeper.locomotion.is_none()),
            "the vault keeper states no body and still reads as complete, so this \
             check cannot tell the two apart"
        );
    }

    /// How many characters state their own verbs (P3.25).
    ///
    /// `effective_abilities` reads `(authored ∪ granted) ∩ permitted`. By default
    /// a character that authors nothing gets whatever the mode permits; P3.25
    /// removes that default when this count reaches the cast.
    ///
    /// A floor, with the same control: it must not yet be everybody. When it is,
    /// replace this ratchet with a refusal.
    #[test]
    fn the_cast_that_states_its_own_verbs_only_grows() {
        let app = prepared_cast_app();
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();
        let authored: Vec<&str> = crate::character_catalog::shipped_buildable_cast()
            .filter(|id| prepared.get(id).is_some_and(|character| character.abilities.is_some()))
            .collect();
        assert!(
            !authored.is_empty(),
            "no character in the cast states its own verbs, so `effective_abilities` \
             is a pure GRANT everywhere and the mask half is untested by content: \
             {authored:?}"
        );
        let total = crate::character_catalog::shipped_buildable_cast().count();
        assert!(
            authored.len() < total,
            "every character now states its own verbs ({total} of {total}) — the \
             `(None, mode) => mode` GRANT arm has no adopters left, so delete it \
             and this ratchet with it. Authored: {authored:?}"
        );
    }

    /// Prepared characters must exercise authored move timelines, while peaceful characters
    /// may still rely on the floor their experience's roster preparation grants them.
    #[test]
    fn the_cast_that_states_its_own_moves_only_grows() {
        let mut app = bevy::prelude::App::new();
        crate::character_catalog::register_cast(&mut app);
        // A content question, not an admission one. This fixture installs no
        // technique handlers, so real admission would withhold characters that name a
        // native effect. The raw road is named explicitly.
        ambition_characters::prepared::close_preparation_barrier_without_admission(app.world_mut());
        ambition_platformer2d_shared_tangle::app_finalization::finalize(&mut app);
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();

        let authored: Vec<&str> = prepared
            .iter()
            .filter(|(_, definition)| definition.authored_moveset.is_some())
            .map(|(id, _)| id)
            .collect();
        assert!(
            !authored.is_empty(),
            "no character in the prepared cast states its own move timelines, so every \
             seated fighter is made of whatever floor its experience grants, and the \
             authored road is exercised by no content at all"
        );
        let total = prepared.ids().count();
        assert!(
            authored.len() < total,
            "every one of the {total} prepared characters states its own moves. \
             ⛔ that is not automatically the end of the floor: most of this cast \
             authors `default_action_set: \"peaceful\"` on purpose, so reaching \
             the whole cast means they were re-authored as fighters. \
             An experience's own seating floor is what lets a peaceful \
             character be seated at all. Authored: {authored:?}"
        );
    }

    /// The practice target says it is one. `practice_target` has four consumers:
    /// the save sync, the path assignment and two sprite reads.
    ///
    /// It authors no contact damage.
    #[test]
    fn the_sandbag_authors_the_dummy_its_archetype_row_used_to() {
        use ambition_characters::brain::CharacterBrainTemplate;

        let app = prepared_cast_app();
        let definition = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>()
            .get("sandbag")
            .expect("the sandbag is prepared");
        assert!(definition.practice_target, "it exists to be hit");
        assert_eq!(definition.vitals.max_health, Some(6));
        assert!(
            definition.contact_damage.is_none(),
            "walking into a dummy does not hurt, whatever the old row's comment said"
        );
        let profile = definition.autonomous_profile.expect("its policy");
        assert_eq!(profile.template, CharacterBrainTemplate::StandStill);
        assert_eq!(profile.aggro_radius, 0.0, "it notices nobody");
    }

    /// The goblin names its policy instead of carrying one.
    ///
    /// Its controller comes from a shared `autonomous_profiles` entry
    /// (`medium_striker`), while it keeps its own health, reach and pace.
    ///
    /// The reference is provider-namespaced, because assembly namespaces every
    /// preset map: a bare "medium_striker" resolves to nothing.
    #[test]
    fn the_goblin_names_the_shared_striker_policy() {
        use ambition_characters::brain::MoveStyleSpec;

        let app = prepared_cast_app();
        let definition = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>()
            .get("goblin")
            .expect("the goblin is prepared");
        assert_eq!(definition.vitals.max_health, Some(5));
        let locomotion = definition.locomotion.expect("its own body");
        assert_eq!(locomotion.run_speed, 170.0);
        assert!(matches!(locomotion.move_style, MoveStyleSpec::Walk));
        let row = shipped_catalog();
        let row = row.get("goblin").expect("the goblin's row");
        assert_eq!(
            row.named_autonomous_profile.as_deref(),
            Some("medium_striker"),
            "it NAMES the shared policy, provider-relative; carrying one inline \
             would make it unshareable, which is the whole point"
        );
        // A row states one policy or the other. Check which: a switch to inline
        // would stop the policy being shared.
        assert!(
            row.autonomous_profile.is_none(),
            "the goblin carries an INLINE policy, so the shared `medium_striker` \
             entry is not what decides how it fights"
        );
        assert_eq!(
            definition.autonomous_profile.as_ref(),
            shipped_catalog().autonomous_profile("medium_striker"),
            "the goblin is prepared with the shared policy it names"
        );
    }

    /// The shared policy exists in the shipped catalog and holds only
    /// controller facts. A body fact here would give the policy a second
    /// authority over the body.
    #[test]
    fn the_shipped_catalog_authors_a_shared_striker_policy() {
        // The shipped bytes, parsed as the game parses them. Keys are namespaced at
        // assembly, which `load_catalog` does not do, so this reads the local name.
        let catalog = shipped_catalog();
        let profile = catalog
            .autonomous_profile("medium_striker")
            .expect("the shipped catalog authors the shared striker policy");
        assert_eq!(profile.aggro_radius, 460.0);
        assert_eq!(profile.attack_range, 150.0);
        assert_eq!(profile.patrol_effort, 0.6176);
        assert!(profile.smash_sprint_to_close);
    }

    /// Every authored brain preset has at least one user: a character whose
    /// default brain it is, a placement in a shipped world that names it
    /// (`brain_override`, as the Math town's wandering townsfolk do), or a
    /// line that sends an actor with it (`actor.walk_to` and
    /// `actor.leave_through` take the preset as their last word, in a
    /// cutscene's `Command` beat or a Yarn `<<command>>`).
    ///
    /// A key whose last user migrates to a `BrainProfile` fails here in the same
    /// change, so no unused row is left behind.
    #[test]
    fn no_authored_brain_preset_is_reachable_by_nobody() {
        let catalog = shipped_catalog();
        let data = catalog.data();
        let mut adopted: std::collections::BTreeSet<String> = data
            .characters
            .values()
            .map(|entry| entry.default_brain.clone())
            .collect();
        for world in crate::worlds::world_manifest().worlds {
            let Some(path) = world.loose_path else { continue };
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let json: serde_json::Value = serde_json::from_str(&text).expect("a shipped world is JSON");
            let mut stack = vec![&json];
            while let Some(node) = stack.pop() {
                match node {
                    serde_json::Value::Object(map) => {
                        if map.get("__identifier").and_then(|v| v.as_str()) == Some("brain_override") {
                            if let Some(name) = map.get("__value").and_then(|v| v.as_str()) {
                                adopted.insert(name.to_string());
                            }
                        }
                        stack.extend(map.values());
                    }
                    serde_json::Value::Array(items) => stack.extend(items),
                    _ => {}
                }
            }
        }
        let mut lines: Vec<String> = crate::dialogue::cutscene_defaults::cutscene_scripts_of(crate::pack::shipped())
            .into_iter()
            .flat_map(|script| script.beats)
            .filter_map(|beat| match beat {
                ambition_cutscene::CutsceneBeat::Command { line } => Some(line),
                _ => None,
            })
            .collect();
        let mut dirs = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/dialogue")];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).expect("the dialogue folder reads").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|ext| ext == "yarn") {
                    let text = std::fs::read_to_string(&path).expect("a yarn file reads");
                    lines.extend(text.lines().filter_map(|line| {
                        let rest = line.trim().strip_prefix("<<command ")?;
                        Some(rest.trim_end_matches(">>").to_string())
                    }));
                }
            }
        }
        for line in &lines {
            let words: Vec<&str> = line.split_whitespace().map(|word| word.trim_matches('"')).collect();
            if let ["actor.walk_to" | "actor.leave_through", _, _, preset] = words.as_slice() {
                adopted.insert(preset.rsplit(':').next().unwrap_or(preset).to_string());
            }
            // `actor.travel_to WHO ROOM MARKER PRESET [ON_ARRIVAL]`: the policy
            // a body walks to another room under.
            if let ["actor.travel_to", _, _, _, preset, ..] = words.as_slice() {
                adopted.insert(preset.rsplit(':').next().unwrap_or(preset).to_string());
            }
        }
        let orphans: Vec<&str> = data
            .brain_presets
            .keys()
            .map(String::as_str)
            .filter(|key| !adopted.contains(*key))
            .collect();
        assert!(
            orphans.is_empty(),
            "brain presets nobody names: {orphans:?}. An unreachable policy is \
             a row a future retirement pass has to decide about for no reason — \
             delete it, or give it the character it was written for"
        );
        assert!(
            !data.brain_presets.is_empty(),
            "no presets at all, so the sweep above proved nothing"
        );
    }

    /// The runtime's cast is the compiler's output, not a separate reading that
    /// the compiler also checks.
    #[test]
    fn the_shipped_cast_is_what_the_compiler_prepared() {
        let pack = crate::pack::shipped();
        assert_eq!(pack.namespace.0, "ambition");
        assert!(
            pack.ids_of(&ambition_content_pack::SchemaId::new("character"))
                .len()
                > 100,
            "the whole cast came through the compiler, not a subset"
        );

        // The catalog the game uses is the lowered artifact, entry for entry.
        let catalog = shipped_catalog();
        for id in shipped_buildable_cast() {
            let prepared = pack.get(&ambition_content_pack::SchemaId::new("character"), id);
            assert!(
                prepared.is_some(),
                "buildable `{id}` is a prepared identity, so a tool and the game name it the \
                 same way"
            );
            assert!(catalog.display_name(id).is_some());
        }
    }

    /// Production registration and the compiler are one authority.
    ///
    /// The app-local fragment must be the compiler's lowered artifact, entry for
    /// entry, not a second parse of the same file. Two readers let content pass
    /// validation while the game loads something else.
    #[test]
    fn the_registered_app_catalog_is_the_compilers_artifact() {
        let pack = crate::pack::shipped();
        let lowered =
            ambition_characters::actor::character_catalog::lowered_catalog(pack).expect("lowered");

        let mut app = bevy::prelude::App::new();
        register(&mut app);
        let assembled = app
            .world()
            .resource::<ambition_characters::actor::character_catalog::CharacterCatalog>();

        for (id, entry) in &lowered.characters {
            assert_eq!(
                assembled.display_name(id),
                Some(entry.display_name.as_str()),
                "`{id}` reached the App through the compiler, not a re-parse"
            );
        }
    }

    /// The mites' death and health reach the prepared character. A registered
    /// character that authors nothing does not fall back to an archetype; it
    /// has no death behaviour, for example.
    #[test]
    fn the_migrated_mites_author_their_own_death_and_health() {
        let app = prepared_cast_app();
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();
        for (id, explodes, divides_into, health) in [
            ("npc_exploding_mite", true, None, 2),
            ("npc_dividing_mite", false, Some("npc_dividing_mite_half"), 4),
            ("npc_dividing_mite_half", false, None, 2),
        ] {
            let authored = prepared
                .get(id)
                .unwrap_or_else(|| panic!("{id} is prepared"));
            let traits = authored
                .death_traits
                .as_ref()
                .unwrap_or_else(|| panic!("{id} is registered, so it must author its own death"));
            assert_eq!(traits.explodes_on_death, explodes, "{id}");
            assert_eq!(traits.divides_into.as_deref(), divides_into, "{id}");
            assert_eq!(
                authored.vitals.max_health,
                Some(health),
                "{id} must carry the pool its archetype row used to give it"
            );
        }
    }

    /// Every character this game builds authors a body or a policy.
    ///
    /// A definition with no vitals means "this character authors none", and
    /// preparation retracts the archetype body; registering such an id is how
    /// a character silently loses its body.
    #[test]
    fn every_buildable_character_authors_a_body_or_a_policy() {
        // Asked of the PREPARED character: its row and its registered
        // definition together are what it authors.
        let app = prepared_cast_app();
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();
        // Every offender at once, so one edit fixes them all.
        let mut bare = Vec::new();
        for id in shipped_buildable_cast() {
            let authored = prepared
                .get(id)
                .unwrap_or_else(|| panic!("`{id}` is buildable and not prepared"));
            let authors_a_body =
                authored.death_traits.is_some() || authored.vitals.max_health.is_some();
            // A character that states only a controller policy has no body to
            // retract. `an_incomplete_character_uses_peaceful_npc_defaults` checks
            // that an incomplete definition does not leak partial body facts into
            // the peaceful-NPC path. A moveset does not satisfy this rule.
            let authors_only_policy = !authors_a_body && authored.autonomous_profile.is_some();
            if !(authors_a_body || authors_only_policy) {
                bare.push(id);
            }
        }
        assert!(
            bare.is_empty(),
            "registered as buildable and authoring NOTHING — not a body and not a \
             policy: {bare:?}. A bare registration means it has no body, not that \
             its archetype keeps it."
        );
    }

    /// The other direction: a character the pack authors a move table for, and
    /// that is in neither list, is never registered, so its moves reach no body
    /// and nothing fails.
    ///
    /// Pass a bare definition for every character in the assembled catalog and
    /// see if the pack's facet fold (`pack_facets::fold_character_facets`)
    /// gives it a move table.
    #[test]
    fn every_character_with_a_pack_move_table_is_registered_as_buildable() {
        // An unregistered body is never built, so nothing fails at runtime.
        const KNOWN_UNREGISTERED: &[(&str, &str)] = &[];

        let catalog = shipped_catalog();
        let registered: std::collections::BTreeSet<&str> = shipped_buildable_cast().collect();
        let mut unregistered = Vec::new();
        for id in catalog.data().characters.keys() {
            let bare = ambition_platformer2d::character::CharacterDefinition::new(
                id.as_str(),
                "unused",
                crate::AMBITION_CONTENT_PROVIDER,
            );
            if ambition_characters::pack_facets::fold_character_facets(crate::pack::shipped(), bare)
                .moveset
                .is_some()
                && !registered.contains(id.as_str())
            {
                unregistered.push(id.clone());
            }
        }
        let unexpected: Vec<_> = unregistered
            .iter()
            .filter(|id| !KNOWN_UNREGISTERED.iter().any(|(known, _)| known == id))
            .collect();
        assert!(
            unexpected.is_empty(),
            "the pack authors a move table for these characters and they are \
             not in `shipped_buildable_cast()`, so their moves reach no body: {unexpected:?}. State the character's body in \
             its row, which makes it buildable, or, if it genuinely cannot be \
             registered yet, add it to `KNOWN_UNREGISTERED` with the reason and \
             what unblocks it."
        );

        // The exemption list cannot rot: an entry that got fixed must be removed.
        let stale: Vec<_> = KNOWN_UNREGISTERED
            .iter()
            .filter(|(id, _)| !unregistered.iter().any(|found| found == id))
            .collect();
        assert!(
            stale.is_empty(),
            "these are exempted as unregistered and are no longer unregistered — \
             remove them from `KNOWN_UNREGISTERED`: {stale:?}"
        );

        // Control: if the fold became the identity for every id, the loop above
        // would find nothing and pass.
        let authors_someone = catalog.data().characters.keys().any(|id| {
            let bare = ambition_platformer2d::character::CharacterDefinition::new(
                id.as_str(),
                "unused",
                crate::AMBITION_CONTENT_PROVIDER,
            );
            ambition_characters::pack_facets::fold_character_facets(crate::pack::shipped(), bare)
                .moveset
                .is_some()
        });
        assert!(
            authors_someone,
            "the pack authors no move table for any character in the catalog, so \
             the check above is passing over an empty set"
        );
    }

    /// Each buildable id is one catalog row, registered once: a character
    /// registered twice keeps whichever registration ran last, which is not a
    /// decision anybody made.
    #[test]
    fn the_buildable_cast_names_each_row_once() {
        let catalog = shipped_catalog();
        let mut seen = std::collections::BTreeSet::new();
        for id in shipped_buildable_cast() {
            assert!(
                catalog.display_name(id).is_some(),
                "buildable `{id}` has no row in data/characters/",
            );
            assert!(seen.insert(id), "`{id}` is in the buildable cast twice");
        }
    }

    /// The character the provider starts the player as is the pack's
    /// `starting_character`: a pack that names another row publishes it.
    #[test]
    fn the_provider_starts_the_player_as_the_packs_starting_character() {
        const STARTING: &str = r#"starting_character: "player_robot_v3","#;
        let edited = crate::pack::compile_pack_with(|path, text| {
            if path != "data/ambition_rules.ron" {
                return text;
            }
            assert_eq!(text.matches(STARTING).count(), 1, "the probe edits the starting character");
            text.replace(STARTING, r#"starting_character: "player_robot_v2","#)
        })
        .unwrap_or_else(|failure| panic!("{}", failure.render()));
        let mut app = bevy::prelude::App::new();
        crate::pack::select_pack(&mut app, std::sync::Arc::new(edited)).expect("the first selection is admitted");
        register(&mut app);
        assert_eq!(
            app.world()
                .resource::<ambition_characters::actor::character_catalog::CharacterCatalogDefaults>()
                .for_provider(crate::AMBITION_CONTENT_PROVIDER),
            Some("player_robot_v2"),
            "the provider does not start the player as the pack's `starting_character`"
        );
    }

    #[test]
    fn the_provider_starts_the_player_as_the_current_robot() {
        // There is no generic `player`; each incarnation is its own character
        // (see `player_robot_lineage`).
        let mut app = bevy::prelude::App::new();
        register(&mut app);
        assert_eq!(
            app.world()
                .resource::<ambition_characters::actor::character_catalog::CharacterCatalogDefaults>()
                .for_provider(crate::AMBITION_CONTENT_PROVIDER),
            Some("player_robot_v3"),
            "the App-local fragment publishes the provider default"
        );
        let starting = shipped_starting_character();
        assert_eq!(StartingCharacter::default().effective_id(&starting), starting);
    }
}

#[cfg(test)]
mod assembled_provider_tests {
    /// The Hall's `brain_override` once resolved bare, which suggested the NPC
    /// road saw unassembled entries. This asks the assembled catalog directly.
    #[test]
    fn an_assembled_entry_states_the_provider_that_registered_it() {
        let mut app = bevy::prelude::App::new();
        super::register(&mut app);
        let catalog = app
            .world()
            .get_resource::<ambition_characters::actor::character_catalog::CharacterCatalog>()
            .expect("registering the content publishes an assembled catalog");
        let parrot = catalog
            .get("stochastic_parrot")
            .expect("the parrot is in the shipped cast");
        assert_eq!(
            parrot.provider,
            crate::AMBITION_CONTENT_PROVIDER,
            "an assembled entry must state the provider that registered it — \
             without it the namespace has to be inferred from a neighbouring \
             preset key, which is the coupling D81 removed"
        );
        assert!(
            parrot.default_brain.is_empty(),
            "the parrot names no preset — it is the character this whole thread \
             was about, and if it starts naming one again the provider field \
             below is no longer being exercised by a migrated row: `{}`",
            parrot.default_brain
        );

        // The subject has to be a row that still holds the property.
        let still_named = catalog
            .data()
            .characters
            .values()
            .find(|entry| !entry.default_brain.is_empty())
            .expect("some character still names a brain preset");
        assert!(
            still_named.default_brain.contains("::"),
            "assembly namespaces a named preset: `{}`",
            still_named.default_brain
        );
    }

    /// Every character has exactly one autonomous-policy authority, and it is
    /// reachable: the resolver answers, or refuses in the one way that has an
    /// answer waiting.
    #[test]
    fn every_migrated_character_has_an_autonomous_default_something_can_reach() {
        use ambition_characters::control::brain_binding::BrainBuildError;

        let mut app = bevy::prelude::App::new();
        super::register(&mut app);
        let catalog = app
            .world()
            .get_resource::<ambition_characters::actor::character_catalog::CharacterCatalog>()
            .expect("registering the content publishes an assembled catalog")
            .clone();
        let ctx = ambition_characters::control::brain_binding::BrainBuildContext {
            spawn_world_x: 0.0,
            patrol_radius: None,
        };

        let mut redirected = Vec::new();
        let mut answered = 0usize;
        // A generation row is a skin its lineage's body wears; it is never
        // spawned with a mind of its own.
        for (id, _) in catalog.data().characters.iter().filter(|(_, row)| row.generation.is_none()) {
            match ambition_platformer2d_actor_spawn::brain_builders::catalog::resolve_initial_brain(
                &catalog, id, None, &ctx,
            ) {
                Ok(_) => answered += 1,
                Err(BrainBuildError::NoAutonomousDefault { .. }) => redirected.push(id.clone()),
                // Any other error is a real content defect (a named preset that does not
                // exist).
                Err(other) => panic!("`{id}`: {other}"),
            }
        }

        // The redirect must lead somewhere: every character the resolver refuses
        // must author the profile the NPC road asks for. Otherwise its body stands
        // still.
        // Asked of the prepared character, whose policy is its registered
        // definition's or else its row's.
        let prepared_app = super::tests::prepared_cast_app();
        let prepared = prepared_app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>();
        let authors_a_profile = |id: &str| {
            prepared
                .get(id)
                .is_some_and(|character| character.autonomous_profile.is_some())
        };
        let stranded: Vec<_> = redirected
            .iter()
            .filter(|id| !authors_a_profile(id.as_str()))
            .collect();
        assert!(
            stranded.is_empty(),
            "these characters name no brain preset AND author no autonomous \
             profile, so nothing decides what they do when nobody drives them — \
             every one of them spawns stand-still and restores to nothing: \
             {stranded:?}"
        );

        // Both halves must be non-empty: some characters still resolve a preset,
        // and some have migrated to a profile.
        assert!(
            answered > 0,
            "no character resolves a preset any more — the preset road is dead \
             and this test should be rewritten rather than left passing"
        );
        assert!(
            !redirected.is_empty(),
            "no character redirects — the migration this test guards has not \
             happened, or the resolver stopped refusing"
        );
    }

    /// A stable id that another provider already registered stops Ambition's
    /// composition. The other provider states only a definition, with no
    /// catalog row, so the catalogs assemble with no conflict. If the second
    /// registration were skipped, preparation would fold Ambition's row into
    /// the other provider's definition of the same id.
    #[test]
    #[should_panic(
        expected = "character `player_robot_v3` is authored by both `foreign_provider` and `ambition`"
    )]
    fn a_character_id_another_provider_registered_stops_the_composition() {
        use ambition_platformer2d_assets::materialization::CharacterDefinitionAppExt;
        let mut app = bevy::prelude::App::new();
        app.register_character(ambition_platformer2d::character::CharacterDefinition::new(
            crate::character_catalog::shipped_starting_character(),
            "Somebody Else",
            "foreign_provider",
        ));
        crate::character_catalog::register_cast(&mut app);
    }
}
