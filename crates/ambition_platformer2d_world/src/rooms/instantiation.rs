//! A template room instantiated at an address: the contract of
//! [`RoomSpec::instantiated_at`], and the diagnostics of a template that uses
//! a feature the contract does not keep.
//!
//! This file and `seed.rs` are the engine's part of a generated room: their
//! text is hashed into [`ENGINE_GENERATION_DIGEST`], which each room source
//! states in its identity.

use super::*;

/// The digest of the engine code a generated room depends on: seeding and
/// instantiation. A room source states it in its identity, with a digest of
/// its own code ([`implementation_digest`]).
pub const ENGINE_GENERATION_DIGEST: u64 =
    implementation_digest(&[include_bytes!("seed.rs"), include_bytes!("instantiation.rs")]);

/// A stable 64-bit FNV-1a digest of the text of the files that implement a
/// generator, for its identity: a change to them is a change to what it
/// makes. Give it the files `resolve` depends on, and no others.
pub const fn implementation_digest(files: &[&[u8]]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut file = 0;
    while file < files.len() {
        let bytes = files[file];
        let mut index = 0;
        while index < bytes.len() {
            hash ^= bytes[index] as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            index += 1;
        }
        // The length ends each file, so two files are not read as one.
        let mut length = bytes.len() as u64;
        let mut byte = 0;
        while byte < 8 {
            hash ^= length & 0xff;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            length >>= 8;
            byte += 1;
        }
        file += 1;
    }
    hash
}

impl RoomSpec {
    /// This room as a template instantiated at `address`: the same content,
    /// with the address as its id and each durable authored identity in the
    /// address's namespace (`<address>#<id>`), so two rooms made from one
    /// template keep separate saved state.
    ///
    /// Rewritten: placement, ground item, shrine, enemy, boss, encounter
    /// trigger, lock wall and switch ids, and the room-level references to
    /// them (mounts, boss successions, presence and wakes, cutscene
    /// encounters). A lock wall's `gated_by` is a condition, not an id. Render-only ids (props, lights, labels, paths)
    /// and loading zone ids, which are local to the room, are kept. A
    /// reference inside a placement's own schema, a switch command's line or
    /// a lock wall's `gated_by` is not rewritten: a template must not use one
    /// ([`Self::instantiation_problems`] names each).
    pub fn instantiated_at(&self, address: &str) -> RoomSpec {
        let named = |id: &str| format!("{address}#{id}");
        let mut room = self.clone();
        room.id = address.to_string();
        for record in &mut room.placements {
            record.id = ae::PlacementId::new(named(record.id.as_str()));
        }
        for item in &mut room.ground_items {
            item.id = named(&item.id);
        }
        for shrine in &mut room.shrines {
            shrine.id = named(&shrine.id);
        }
        for spawn in &mut room.enemy_spawns {
            spawn.id = named(&spawn.id);
        }
        for spawn in &mut room.boss_spawns {
            spawn.id = named(&spawn.id);
        }
        for trigger in &mut room.encounter_triggers {
            trigger.id = named(&trigger.id);
        }
        for wall in room.lock_walls.iter_mut().filter(|wall| !wall.id.is_empty()) {
            wall.id = named(&wall.id);
        }
        for command in &mut room.switch_commands {
            command.switch_id = named(&command.switch_id);
        }
        for trigger in &mut room.cutscene_triggers {
            if let Some(encounter) = &mut trigger.after_encounter {
                *encounter = named(encounter);
            }
        }
        for (rider, mount) in &mut room.mount_links {
            *rider = named(rider);
            *mount = named(mount);
        }
        for (successor, predecessor) in room.boss_successions.iter_mut().chain(room.boss_partners.iter_mut()) {
            *successor = named(successor);
            *predecessor = named(predecessor);
        }
        for (boss, _) in room.boss_presence.iter_mut().chain(room.boss_wakes.iter_mut()) {
            *boss = named(boss);
        }
        for boss in &mut room.bosses_arriving_behind {
            *boss = named(boss);
        }
        room
    }


    /// Each feature of this room, as a template, that [`Self::instantiated_at`]
    /// does not keep correct. Empty: the template is safe to instantiate.
    ///
    /// The supported contract is explicit, not a general reference rewriter:
    ///
    /// - Refused outright, as features a template does not have: a switch
    ///   command (its line names ids in a command grammar instantiation does
    ///   not parse), a lock wall's `gated_by`, and a loading zone with a door
    ///   lock (`locked_zone`: a lock and its state are keyed by the zone id,
    ///   which every instance shares).
    /// - Checked, as a backstop and not a proof: a placement's schema or
    ///   presence condition that names, as a quoted string, an id
    ///   instantiation renames. A value that does not serialize is itself a
    ///   problem: it cannot be checked.
    pub fn instantiation_problems(&self, locked_zone: &dyn Fn(&str) -> bool) -> Vec<String> {
        let mut problems = Vec::new();
        for command in &self.switch_commands {
            problems.push(format!(
                "the switch `{}` has a command (`{}`): a template has no switch commands",
                command.switch_id, command.line
            ));
        }
        for wall in self.lock_walls.iter().filter(|wall| wall.gated_by.is_some()) {
            problems.push(format!("the lock wall `{}` is gated: a template has no gated lock walls", wall.id));
        }
        for zone in self.loading_zones.iter().filter(|zone| locked_zone(&zone.id)) {
            problems.push(format!(
                "the zone `{}` has a door lock, keyed by its id in every instance: a template has no locked doors",
                zone.id
            ));
        }
        let mut renamed: Vec<&str> = Vec::new();
        renamed.extend(self.placements.iter().map(|record| record.id.as_str()));
        renamed.extend(self.ground_items.iter().map(|item| item.id.as_str()));
        renamed.extend(self.shrines.iter().map(|shrine| shrine.id.as_str()));
        renamed.extend(self.enemy_spawns.iter().map(|spawn| spawn.id.as_str()));
        renamed.extend(self.boss_spawns.iter().map(|spawn| spawn.id.as_str()));
        renamed.extend(self.encounter_triggers.iter().map(|trigger| trigger.id.as_str()));
        renamed.extend(self.lock_walls.iter().filter(|wall| !wall.id.is_empty()).map(|wall| wall.id.as_str()));
        renamed.retain(|id| !id.is_empty());
        renamed.sort_unstable();
        renamed.dedup();
        let quoted = |text: &str| text.split('"').skip(1).step_by(2).map(str::to_string).collect::<Vec<_>>();
        for record in &self.placements {
            let own = record.id.as_str();
            let mut check = |what: &str, text: Result<String, ron::Error>| match text {
                Err(error) => problems.push(format!("the placement `{own}`'s {what} does not serialize, so it cannot be checked: {error}")),
                Ok(text) => {
                    // A schema that repeats its own record id names itself:
                    // that id is renamed with the record.
                    let found: Vec<String> = quoted(&text).into_iter().filter(|token| token != own).collect();
                    for id in &renamed {
                        if found.iter().any(|token| token == id) {
                            problems.push(format!(
                                "the placement `{own}`'s {what} names `{id}`, which instantiation renames to `<address>#{id}`; the reference would not follow"
                            ));
                        }
                    }
                }
            };
            check("schema", ron::ser::to_string(&record.schema));
            if let Some(condition) = &record.present_when {
                check("presence condition", ron::ser::to_string(condition));
            }
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_digest_changes_with_any_file_and_with_where_files_split() {
        let base = implementation_digest(&[b"fn a() {}", b"fn b() {}"]);
        assert_eq!(base, implementation_digest(&[b"fn a() {}", b"fn b() {}"]));
        assert_ne!(base, implementation_digest(&[b"fn a() {}", b"fn b() { }"]));
        assert_ne!(base, implementation_digest(&[b"fn a() {}fn b() {}"]));
        assert_ne!(ENGINE_GENERATION_DIGEST, 0);
    }

    #[test]
    fn unsupported_template_features_are_problems() {
        let world = ae::World::new("template", ae::Vec2::new(400.0, 300.0), ae::Vec2::new(16.0, 16.0), Vec::new());
        let mut room = RoomSpec::new("template", world);
        let unlocked = |_: &str| false;
        assert!(room.instantiation_problems(&unlocked).is_empty());
        room.switch_commands.push(SwitchCommandSpec { switch_id: "lever".to_string(), line: "open_wall gate".to_string(), requires: None, otherwise: None });
        room.lock_walls.push(EncounterLockWallSpec {
            id: "gate".to_string(),
            gated_by: None,
            look: None,
            min: ae::Vec2::ZERO,
            size: ae::Vec2::new(16.0, 64.0),
            locks: Default::default(),
        });
        let problems = room.instantiation_problems(&unlocked);
        assert_eq!(problems.len(), 1, "a switch command: {problems:?}");
        assert!(problems[0].contains("lever"), "{problems:?}");
        room.switch_commands.clear();
        room.lock_walls[0].gated_by = Some("open".to_string());
        assert_eq!(room.instantiation_problems(&unlocked).len(), 1, "a gated wall");
        room.lock_walls[0].gated_by = None;
        room.loading_zones.push(LoadingZone {
            id: "door".to_string(),
            name: "door".to_string(),
            activation: LoadingZoneActivation::Door,
            aabb: ae::Aabb::new(ae::Vec2::new(40.0, 40.0), ae::Vec2::new(10.0, 20.0)),
            presentation: Default::default(),
        });
        let locked = |zone: &str| zone == "door";
        assert_eq!(room.instantiation_problems(&locked).len(), 1, "a locked door");
        assert!(room.instantiation_problems(&unlocked).is_empty());
    }
}
