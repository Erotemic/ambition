//! World declarations for the installed Ambition profile.
//!
//! [`select`] installs one manifest per App. A project can supply it before
//! composition. Runtime preparation, catalogs, and reload read that value.
//! [`world_manifest`] describes the shipped worlds for offline inspection.

use std::path::Path;

use ambition_platformer2d_world::object_templates::{ObjectTemplates, OBJECT_TEMPLATES_SCHEMA};
use ambition_platformer2d_world::world_manifest::{AuthoredWorldManifest, WorldManifest, WorldRoots, WORLD_MANIFEST_SCHEMA};

/// `(file, text)` of each world file `data/worlds.ron` lists, embedded by
/// `build.rs` under `static_map` (web / Android / bundled builds).
#[cfg(any(feature = "static_map", ambition_slice))]
const EMBEDDED_WORLDS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/worlds_embedded.rs"));
#[cfg(not(any(feature = "static_map", ambition_slice)))]
const EMBEDDED_WORLDS: &[(&str, &str)] = &[];

/// The embedded text of the world file `file`, when this build carries one.
fn embedded_world(file: &str) -> Option<&'static str> {
    EMBEDDED_WORLDS.iter().find(|(name, _)| *name == file).map(|(_, text)| *text)
}

/// The intro world's embedded text, when `static_map` baked one in.
///
/// Exposed for the guard that every intro `NpcSpawn` names a character the
/// catalog knows — read from the SAME table the manifest ships, so the test
/// cannot pass against a different copy of the world than the game loads.
#[cfg(test)]
pub(crate) fn intro_ldtk_text() -> Option<&'static str> {
    embedded_world("fantasy.ldtk")
}

/// The shipped world's declaration for offline tools and tests.
/// App composition uses [`select`] to read the App's selected pack.
pub fn world_manifest() -> WorldManifest {
    host_manifest(crate::pack::shipped())
}

/// Resolve the world's authored declaration against its source roots.
/// A project supplies its own roots and has no embedded fallback.
pub fn manifest_from_pack(
    pack: &ambition_content_pack::PreparedContentPack,
    roots: &WorldRoots<'_>,
) -> Result<WorldManifest, String> {
    let authored = ambition_content_pack::lowered_rules::<AuthoredWorldManifest>(pack, WORLD_MANIFEST_SCHEMA)
        .ok_or("the selected pack has no world_manifest source")?;
    let object_templates = ambition_content_pack::lowered_rules::<ObjectTemplates>(pack, OBJECT_TEMPLATES_SCHEMA).cloned().unwrap_or_default();
    Ok(WorldManifest { object_templates, ..authored.manifest(roots) })
}

/// The distribution selected for this executable.
pub fn distribution() -> Option<&'static ambition_content_schemas::slice::Distribution> {
    #[cfg(ambition_slice)]
    {
        static SELECTED: std::sync::OnceLock<ambition_content_schemas::slice::Distribution> = std::sync::OnceLock::new();
        Some(SELECTED.get_or_init(|| ron::from_str(include_str!(concat!(env!("OUT_DIR"), "/slice/selection.ron"))).expect("built slice")))
    }
    #[cfg(not(ambition_slice))]
    None
}

fn host_manifest(pack: &ambition_content_pack::PreparedContentPack) -> WorldManifest {
    let worlds_dir = crate::pack::source_root().join("worlds");
    let mut manifest = manifest_from_pack(pack, &WorldRoots {
        loose_dir: &worlds_dir,
        asset_prefix: "game://worlds/",
        embedded_prefix: "ambition_content/worlds/",
        embedded_text: &embedded_world,
    }).expect("the selected pack states its worlds");
    if let Some(selection) = distribution() {
        manifest.entry_room.clone_from(&selection.spec.entry_room);
        manifest.worlds.retain(|source| source.embedded_text.is_some());
        for source in &mut manifest.worlds {
            let file = source.asset_path.rsplit('/').next().unwrap();
            source.required = file == selection.primary;
            // A desktop catalog reads its loose copy before the embedded one.
            source.loose_path = Some(Path::new(env!("OUT_DIR")).join("slice").join(file));
        }
        manifest.worlds.sort_by_key(|source| !source.required);
    }
    manifest
}

/// The App's world declaration. A manifest supplied before composition wins.
/// Otherwise the selected pack names worlds in the installed host's directory.
pub fn select(world: &mut bevy::prelude::World) -> WorldManifest {
    if let Some(manifest) = world.get_resource::<WorldManifest>() {
        return manifest.clone();
    }
    let pack = crate::pack::select(world);
    let manifest = host_manifest(&pack);
    world.insert_resource(manifest.clone());
    manifest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The world declaration is the pack's `data/worlds.ron`: each row the
    /// file states is a manifest row in its order, an added world is a row of
    /// the edited pack, and a declaration the loader cannot use is refused
    /// at admission with its file and field named.
    #[test]
    fn the_worlds_are_the_packs_world_manifest() {
        let manifest = world_manifest();
        let authored = ambition_content_pack::lowered_rules::<AuthoredWorldManifest>(crate::pack::shipped(), WORLD_MANIFEST_SCHEMA)
            .expect("the pack states its worlds");
        assert_eq!(manifest.entry_room, authored.entry_room);
        let rows: Vec<(String, String, bool)> = manifest
            .worlds
            .iter()
            .map(|source| (source.id.as_str().to_string(), source.asset_path.clone(), source.required))
            .collect();
        let stated: Vec<(String, String, bool)> = authored
            .worlds
            .iter()
            .map(|world| (world.id.clone(), format!("game://worlds/{}", world.file), world.required))
            .collect();
        assert_eq!(rows, stated, "the manifest is the file's rows, in order");
        for source in &manifest.worlds {
            let path = source.loose_path.as_ref().expect("a loose path");
            let on_disk = std::fs::read_to_string(path).unwrap_or_else(|_| panic!("`{}` is on disk", source.id.as_str()));
            // A build that embeds the worlds carries each listed file's text.
            if cfg!(feature = "static_map") {
                assert!(source.embedded_text == Some(on_disk.as_str()), "`{}` is embedded as it is on disk", source.id.as_str());
            } else {
                assert!(source.embedded_text.is_none(), "`{}`: no build embeds without `static_map`", source.id.as_str());
            }
        }

        let last = r#"(id: "world.automaton_ldtk", file: "automaton.ldtk", map_art: Some("sprites/full/map/automaton")),"#;
        let with = |replacement: &'static str| {
            crate::pack::compile_pack_with(move |path, text| {
                if path != "data/worlds.ron" {
                    return text;
                }
                assert_eq!(text.matches(last).count(), 1, "the probe edits the last world");
                text.replace(last, replacement)
            })
        };
        let edited = with(r#"(id: "world.automaton_ldtk", file: "automaton.ldtk"), (id: "world.next", file: "next.ldtk"),"#)
            .expect("an added world compiles");
        let next = ambition_content_pack::lowered_rules::<AuthoredWorldManifest>(&edited, WORLD_MANIFEST_SCHEMA).unwrap();
        assert_eq!(next.worlds.last().map(|world| world.file.as_str()), Some("next.ldtk"));
        let refused = format!("{:?}", with(r#"(id: "world.automaton_ldtk", file: "maps/automaton.json"),"#).expect_err("not a world file"));
        let index = authored.worlds.len() - 1;
        assert!(
            refused.contains(&format!("`worlds[{index}].file` is `maps/automaton.json`")) && refused.contains("data/worlds.ron"),
            "{refused}"
        );
    }

    /// EVERY SHIPPED `EnemySpawn` CAN BE BUILT — the invariant that stands between the
    /// refusal and a panic in a room nobody tests.
    ///
    /// Three things can resolve one — a COMPLETE character (one whose prepared definition yields a
    /// body blueprint), an archetype ROW under the placement's brain key, or the provider's own
    /// `with_open_casting_decision` waiver. A placement with none of the three panics at spawn.
    ///
    /// and that is not covered by the lowering tests beside this one.
    /// `the_pirate_sky_riders_lower_into_authored_mount_links` proves
    /// `pirate_sky_lookout` LOWERS; nothing built its bodies. The two are
    /// different failures — lowering reads the LDtk file, construction asks the
    /// cast — and a room can pass the first and panic on the second.
    ///
    /// asked of every world this provider ships, so a new room is covered the
    /// day it is authored rather than the day somebody remembers to list it.
    #[test]
    fn every_shipped_enemy_and_npc_has_a_cast_entry() {
        use ambition_platformer2d_ldtk::{LdtkProject, LdtkVocabulary};

        let mut app = bevy::prelude::App::new();
        crate::character_catalog::register_cast(&mut app);
        // ⛔ A LOW-LEVEL CONTENT QUESTION, NOT AN ADMISSION ONE. This fixture
        // installs no technique handlers, so real admission would correctly
        // withhold every character naming a native effect — the right answer to a
        // question this test is not asking. The raw road is named explicitly so
        // it cannot be reached by accident; see its doc for why the implicit
        // escape was removed.
        ambition_characters::prepared::close_preparation_barrier_without_admission(
            app.world_mut(),
        );
        ambition_platformer2d_shared_tangle::app_finalization::finalize(&mut app);
        let prepared = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>()
            .clone();

        // ONE manifest, every world: `world_manifest()` declares the sandbox
        // plus the story side-worlds, so this covers a new room the day it is
        // authored rather than the day somebody remembers to list it here.
        let manifest = world_manifest();
        let project =
            LdtkProject::load_default_for_dev(&manifest).expect("the shipped worlds load");
        let room_set = project
            .to_room_set(&manifest, &LdtkVocabulary::engine())
            .expect("the shipped worlds compose");
        let mut unbuildable: Vec<String> = Vec::new();
        {
            for room in room_set.rooms().iter() {
                use ambition_entity_catalog::placements::{InteractionKindSpec, PlacementSchema};
                for placement in &room.placements {
                    let PlacementSchema::Interactable(spec) = &placement.schema else { continue };
                    if let InteractionKindSpec::Npc { character_id, .. } = &spec.kind {
                        if character_id.as_deref().and_then(|id| prepared.get(id)).is_none() {
                            unbuildable.push(format!("{} has an NPC outside the cast: {character_id:?}", room.id));
                        }
                    }
                }
                for enemy in &room.enemy_spawns {
                    let complete = prepared
                        .get(enemy.payload.character_id.as_str())
                        .is_some_and(|character| character.body_blueprint().is_ok());
                    if complete {
                        continue;
                    }
                    // there is no second road left to check (AC6). This
                    // then asked whether the brain key named an archetype ROW or
                    // this provider's declared casting waiver, because either
                    // would have built the body. Both are deleted: a placement
                    // that names no complete character is refused.
                    //
                    // a brain that names no identifier at all states a POLICY,
                    // and construction builds it a plain body — nothing to get
                    // wrong.
                    if !matches!(
                        &enemy.payload.brain,
                        ambition_entity_catalog::placements::CharacterBrain::Custom(_)
                    ) {
                        continue;
                    }
                    unbuildable.push(format!(
                        "{}/{} names character {:?} and brain {:?}",
                        room.id, enemy.id, enemy.payload.character_id, enemy.payload.brain
                    ));
                }
            }
        }
        assert!(
            unbuildable.is_empty(),
            "shipped `EnemySpawn` placements that construction would REFUSE — \
             each names no character that can build a body, and there is no \
             second road:\n  {}",
            unbuildable.join("\n  ")
        );
    }

    // The old archetype roster and its placement-resolution census are gone;
    // shipped placements resolve through character definitions instead.

    // When the type makes the absence unrepresentable, delete this test with the fallback."*
    //
    // A census of a state the type cannot hold measures nothing, and the refusal it was watching
    // for is pinned where it now happens — `convert_enemy_spawn`, in `conversion::mod`'s tests.

    /// the boss side of this chain was already pinned and the ENEMY side
    /// was not. `bosses::gnu_ton::tests::arena_spawns_the_adr0020_linked_pair`
    /// covers `convert_boss_spawn`; `convert_enemy_spawn` carries its own copy
    /// of the same four lines (`entity_converters.rs`) and nothing exercised it
    /// against a real world file. This does, off the shipped worlds (the
    /// lookout is in the PvN dimension's `pirates_and_ninjas.ldtk`).
    ///
    /// scoped to the one level, exactly as the GNU-ton test is: composing the
    /// whole sandbox pulls in portal entities whose feature is off in this test
    /// build. `pirate_sky_lookout` authors none.
    #[test]
    fn the_pirate_sky_riders_lower_into_authored_mount_links() {
        use ambition_entity_catalog::placements::CharacterBrain;
        use ambition_platformer2d_core::AabbExt;
        use ambition_platformer2d_ldtk::{LdtkProject, LdtkVocabulary};

        const LOOKOUT: &str = "pirate_sky_lookout";

        let manifest = world_manifest();
        let mut project =
            LdtkProject::load_default_for_dev(&manifest).expect("sandbox LDtk should load");
        project.levels.retain(|level| level.identifier == LOOKOUT);
        let room_set = project
            .to_room_set(&manifest, &LdtkVocabulary::engine())
            .expect("pirate_sky_lookout composes");
        let lookout = room_set
            .rooms()
            .iter()
            .find(|room| room.id == LOOKOUT)
            .expect("pirate_sky_lookout room exists");

        // Every rider in the room reaches a mount — asserted against the room's
        // OWN rider census rather than a typed-in four, so a fifth pirate is
        // covered the day it is authored and a deleted one cannot quietly lower
        // the bar.
        let riders: Vec<&str> = lookout
            .enemy_spawns
            .iter()
            .filter(|spawn| {
                matches!(&spawn.payload.brain, CharacterBrain::Custom(id) if id.ends_with("_shark_rider"))
            })
            .map(|spawn| spawn.id.as_str())
            .collect();
        assert!(
            !riders.is_empty(),
            "no shark rider is authored in {LOOKOUT}, so this test checks nothing"
        );
        let mounted: Vec<&str> = lookout
            .mount_links
            .iter()
            .map(|(rider, _)| rider.as_str())
            .collect();
        for rider in &riders {
            assert!(
                mounted.contains(rider),
                "{rider} is a shark rider with no authored mount link; the room \
                 lowered {:?}",
                lookout.mount_links,
            );
        }

        // And each link's far end is a shark the rider is standing on. A ref
        // that resolves to the wrong body spawns a pirate riding thin air just
        // as convincingly as no ref at all.
        for (rider_id, mount_id) in &lookout.mount_links {
            let mount = lookout
                .enemy_spawns
                .iter()
                .find(|spawn| &spawn.id == mount_id)
                .unwrap_or_else(|| panic!("mount link {rider_id} -> {mount_id} dangles"));
            assert!(
                matches!(&mount.payload.brain, CharacterBrain::Custom(id) if id == "burning_flying_shark"),
                "{rider_id} rides {mount_id}, which is {:?} and not a shark",
                mount.payload.brain,
            );
            let rider = lookout
                .enemy_spawns
                .iter()
                .find(|spawn| &spawn.id == rider_id)
                .unwrap_or_else(|| panic!("mount link source {rider_id} is not a spawn"));
            assert!(
                rider.aabb.strict_intersects(mount.aabb),
                "{rider_id} at {:?} does not touch the {mount_id} it rides at {:?}",
                rider.aabb,
                mount.aabb,
            );
        }
    }

    /// NO TWO ROOMS ANYWHERE IN THE SHIPPED WORLDS AUTHOR ONE ID — checked on
    /// the MERGED room set, which the per-file validator cannot see.
    ///
    /// `SimId::placement(id)` is a GLOBAL namespace, and
    /// `validate.placement_id_collision` checks uniqueness per file. The merged
    /// set is the artifact where the cross-world question is answerable.
    ///
    /// What a collision would cost: `OccurrenceContinuity` keys dispositions on
    /// `SimId`, so one id claimed by two rooms means one row speaking for two
    /// things. Carry either out of its room and the ledger suppresses BOTH on
    /// rebuild — the object in your hands and a stranger two worlds away.
    ///
    /// `LoadingZone` ids are excluded, matching the validator's own exemption: a
    /// zone's `target_zone` resolves within its `target_room`, so `return_door`
    /// naming a zone in seven rooms is correct rather than a collision.
    #[test]
    fn no_two_rooms_in_the_merged_world_author_the_same_id() {
        use ambition_platformer2d_ldtk::{LdtkProject, LdtkVocabulary};
        use std::collections::BTreeMap;

        let manifest = world_manifest();
        let project = LdtkProject::load_default_for_dev(&manifest).expect("the shipped worlds load");
        let set = project
            .to_room_set(&manifest, &LdtkVocabulary::engine())
            .expect("the shipped worlds compose");
        let mut owners: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for room in set.rooms().iter() {
            assert!(room.paint.layers.is_empty(), "`{}` is painted, and no room of Ambition is", room.id);
            let ids = room
                .placements
                .iter()
                .map(|placement| placement.id.0.clone())
                .chain(room.enemy_spawns.iter().map(|enemy| enemy.id.clone()))
                .chain(room.boss_spawns.iter().map(|boss| boss.id.clone()))
                .chain(room.ground_items.iter().map(|item| item.id.clone()))
                .chain(room.gravity_zones.iter().map(|zone| zone.id.clone()))
                .chain(room.shrines.iter().map(|shrine| shrine.id.clone()));
            for id in ids {
                owners.entry(id).or_default().push(room.id.clone());
            }
        }

        // The zero floor, in BOTH dimensions: a set that loaded one world, or
        // ids that stopped being readable, would report "no collisions" over
        // almost nothing.
        assert!(
            set.rooms().len() >= 50,
            "only {} rooms were merged — the secondary worlds did not load, so this \
             is not a CROSS-WORLD check at all",
            set.rooms().len()
        );
        assert!(
            owners.len() >= 300,
            "only {} authored ids were read across {} rooms; the collection above has \
             stopped seeing a kind that carries an id",
            owners.len(),
            set.rooms().len()
        );
        let collisions: Vec<String> = owners
            .iter()
            .filter(|(_, claimants)| claimants.len() > 1)
            .map(|(id, claimants)| format!("`{id}` in {claimants:?}"))
            .collect();
        assert!(
            collisions.is_empty(),
            "two rooms author one id, and `SimId::placement(..)` is a GLOBAL namespace — \
             so one occurrence row speaks for both, and carrying either out of its room \
             suppresses the other on rebuild: {collisions:?}"
        );
    }
}
