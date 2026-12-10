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
        for (successor, predecessor) in &mut room.boss_successions {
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
    /// does not keep correct: a reference to an id it renames from a place it
    /// does not rewrite (a placement's schema or presence condition, a switch
    /// command's line, a lock wall's `gated_by`). Empty: the template is safe
    /// to instantiate. Each problem names the feature and the id.
    pub fn instantiation_problems(&self) -> Vec<String> {
        let mut renamed: Vec<&str> = Vec::new();
        renamed.extend(self.placements.iter().map(|record| record.id.as_str()));
        renamed.extend(self.ground_items.iter().map(|item| item.id.as_str()));
        renamed.extend(self.shrines.iter().map(|shrine| shrine.id.as_str()));
        renamed.extend(self.enemy_spawns.iter().map(|spawn| spawn.id.as_str()));
        renamed.extend(self.boss_spawns.iter().map(|spawn| spawn.id.as_str()));
        renamed.extend(self.encounter_triggers.iter().map(|trigger| trigger.id.as_str()));
        renamed.extend(self.lock_walls.iter().filter(|wall| !wall.id.is_empty()).map(|wall| wall.id.as_str()));
        renamed.extend(self.switch_commands.iter().map(|command| command.switch_id.as_str()));
        renamed.retain(|id| !id.is_empty());
        renamed.sort_unstable();
        renamed.dedup();
        let mut problems = Vec::new();
        let mut named_in = |place: String, text: &str, tokens: &dyn Fn(&str) -> Vec<String>| {
            let found = tokens(text);
            for id in &renamed {
                if found.iter().any(|token| token == id) {
                    problems.push(format!(
                        "{place} names `{id}`, which instantiation renames to `<address>#{id}`; the reference would not follow"
                    ));
                }
            }
        };
        // Quoted strings of a serialized value.
        let quoted = |text: &str| text.split('"').skip(1).step_by(2).map(str::to_string).collect::<Vec<_>>();
        // The words of a command line.
        let words = |text: &str| {
            text.split(|c: char| c.is_whitespace() || "(),;'\"".contains(c))
                .filter(|word| !word.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        for record in &self.placements {
            let own = record.id.as_str();
            let schema = ron::ser::to_string(&record.schema).unwrap_or_default();
            // A schema that repeats its own record id names itself: that
            // id is renamed with the record, and is not a reference.
            let others = |text: &str| quoted(text).into_iter().filter(|token| token != own).collect::<Vec<_>>();
            named_in(format!("the placement `{own}`'s schema"), &schema, &others);
            if let Some(condition) = &record.present_when {
                let condition = ron::ser::to_string(condition).unwrap_or_default();
                named_in(format!("the placement `{own}`'s presence condition"), &condition, &quoted);
            }
        }
        for command in &self.switch_commands {
            named_in(format!("the switch `{}`'s command `{}`", command.switch_id, command.line), &command.line, &words);
        }
        for wall in &self.lock_walls {
            if let Some(gate) = &wall.gated_by {
                named_in(format!("the lock wall `{}`'s gate", wall.id), gate, &words);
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
    fn a_command_that_names_a_renamed_id_is_a_problem() {
        let world = ae::World::new("template", ae::Vec2::new(400.0, 300.0), ae::Vec2::new(16.0, 16.0), Vec::new());
        let mut room = RoomSpec::new("template", world);
        room.switch_commands.push(SwitchCommandSpec { switch_id: "lever".to_string(), line: "open_wall gate".to_string() });
        room.lock_walls.push(EncounterLockWallSpec {
            id: "gate".to_string(),
            gated_by: None,
            look: None,
            min: ae::Vec2::ZERO,
            size: ae::Vec2::new(16.0, 64.0),
        });
        let problems = room.instantiation_problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("`gate`") && problems[0].contains("lever"), "{problems:?}");
        room.switch_commands[0].line = "say hello".to_string();
        assert!(room.instantiation_problems().is_empty());
    }
}
