//! Dev checks of `crate::an_enemy_notices_then_telegraphs`: run when you change the notice or windup rows of the pirate crew or the duelists.

#![allow(unused_imports)]

use ambition_app::AmbitionSim;
use ambition_app::{AgentAction, Platformer2dSimHarness, TimestepMode};
use ambition_platformer2d::combat::components::FeatureId;
use ambition_platformer2d::combat::moveset::MeleeSwingQuery;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::sprite_sheet::character::PinnedRow;
use bevy::prelude::World;
use crate::an_enemy_notices_then_telegraphs::*;

/// The crew and the dojo's blades (ENEMY-NOTICE) each stand a beat in their
/// `notice` row on first sight, with their cue, before they wind up: the
/// skirmishers (the raider, Iron Mary, the lookout and the navigator) to
/// fire, the melee crew (the quartermaster, the cutlass viper, Broadside Bess
/// and Salt Annet), the duelists (the Shadow Duelist and the Blue Scarf) and
/// the dojo's heavies (the Ninja Heavy, the Bruiser and the Wrestler) to cut
/// or club. The pirates hail (their heavies bellow); the duelists' alert is
/// the shadow oni's; the dojo heavies grunt. A melee body is placed nearer,
/// inside its sight.
#[test]
#[ignore = "dev check: change the notice or windup rows of the pirate crew or the duelists"]
fn the_crew_and_the_duelists_are_seen_and_heard_noticing_before_they_wind_up() {
    use ambition_platformer2d::sfx::{OwnedSfxMessage, SfxId, SfxMessage};
    use bevy::ecs::message::Messages;
    for (character, cue, apart) in [
        ("npc_pirate_raider", "enemy.pirate.notice", 200.0),
        ("npc_pirate_heavy_iron_mary", "enemy.pirate_heavy.notice", 200.0),
        ("npc_pirate_lookout", "enemy.pirate.notice", 200.0),
        ("npc_pirate_navigator", "enemy.pirate.notice", 200.0),
        ("npc_pirate_quartermaster", "enemy.pirate.notice", 150.0),
        ("npc_pirate_cutlass_viper", "enemy.pirate.notice", 150.0),
        ("npc_pirate_heavy_broadside_bess", "enemy.pirate_heavy.notice", 150.0),
        ("npc_pirate_heavy_salt_annet", "enemy.pirate_heavy.notice", 150.0),
        ("npc_ninja_shadow_duelist", "enemy.shadow_oni.alert", 150.0),
        ("npc_ninja_shadow_duelist_blue_scarf", "enemy.shadow_oni.alert", 150.0),
        ("npc_ninja_heavy", "enemy.ninja_heavy.notice", 150.0),
        ("npc_ninja_heavy_eye_band", "enemy.ninja_heavy.notice", 150.0),
        ("npc_ninja_heavy_bare_arms", "enemy.ninja_heavy.notice", 150.0),
    ] {
        let id = format!("noticing_{character}");
        let notice_cue = SfxId::new(cue);
        let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz())).expect("sandbox sim builds");
        let p = player_pos(sim.world_mut());
        sim.spawn_enemy_character_at(&id, character, (p.x + apart, p.y), (16.0, 32.0), CharacterBrain::Custom(character.to_string()), character);
        let mut cursor = sim.world().resource::<Messages<OwnedSfxMessage>>().get_cursor();
        let (mut seen, mut heard, mut aimed) = (None, None, None);
        for tick in 0..900 {
            sim.step(AgentAction::default());
            let messages = sim.world().resource::<Messages<OwnedSfxMessage>>();
            for message in cursor.read(messages) {
                if matches!(&message.request, SfxMessage::Play { id, .. } if *id == notice_cue) {
                    heard.get_or_insert(tick);
                }
            }
            let world = sim.world_mut();
            let mut q = world.query::<(&FeatureId, Option<&PinnedRow>)>();
            let row = q
                .iter(world)
                .find(|(feature, _)| feature.as_str() == id)
                .and_then(|(_, pin)| pin.filter(|pin| pin.is_pinned()).and_then(|pin| pin.rows.first().cloned()));
            match row.as_deref() {
                Some("notice") => {
                    seen.get_or_insert(tick);
                }
                // The brain's own tell pins `brain_windup` first, falling
                // back to `windup` on a sheet without it: either is the
                // telegraph.
                Some("windup" | "brain_windup") => {
                    aimed.get_or_insert(tick);
                    break;
                }
                _ => {}
            }
        }
        let seen = seen.unwrap_or_else(|| panic!("{character} never stood in its notice row"));
        let heard = heard.unwrap_or_else(|| panic!("{character}'s notice cue `{cue}` never played"));
        let aimed = aimed.unwrap_or_else(|| panic!("{character} never held its windup row"));
        println!("[notice] {character}: seen at {seen}, heard at {heard}, aimed at {aimed}");
        assert!(seen < aimed && heard < aimed, "{character} is seen ({seen}) and heard ({heard}) noticing before it aims ({aimed})");
    }
}
