use super::*;
use super::super::actors::{character_render_basis, rigged::CoveredTracks};
use ambition_platformer2d_world::game_look::CrowdLook;
use ambition_sprite_sheet::character::CharacterSpriteAsset;

#[derive(Component)]
pub struct PresentedCrowd;

// Each color occurs once per round. For a given color, the odd step
// visits each mask once before it repeats, for any number of low bits.
fn choice(seed: u32, ordinal: u32, colors: u32) -> (usize, u32) {
    let color = (ordinal % colors + seed % colors) % colors;
    let mask = (ordinal / colors).wrapping_mul(seed | 1)
        .wrapping_add(color.wrapping_mul(0x9e37_79b9)) ^ seed.rotate_right(4);
    (color as usize, mask)
}

pub(super) fn spawn(
    commands: &mut Commands,
    scope: SessionSpawnScope,
    world: &ae::World,
    crowd: &CrowdLook,
    sheet: &CharacterSpriteAsset,
) {
    commands.spawn_session_scoped(scope, (RoomVisual, PresentedCrowd));
    let mut ordinal = 0;
    for &(x, y, count, step) in &crowd.rows {
        for i in 0..count {
            let (color, mask) = choice(crowd.seed, ordinal, crowd.colors.len() as u32);
            let hidden = crowd.optional.iter().enumerate()
                .filter(|(bit, _)| mask & (1 << bit) != 0)
                .flat_map(|(_, names)| names.iter().cloned()).collect();
            let variation = (ordinal ^ crowd.seed).wrapping_mul(0x9e37_79b9);
            let phase = variation as f32 / u32::MAX as f32;
            let height = crowd.height * (0.91 + phase * 0.18);
            let size = BVec2::new(height * 0.5, height);
            let (render, anchor) = character_render_basis(&sheet.spec, size, None, None);
            let (mut sprite, mut anchor, mut animator) =
                build_character_presentation_with_render_size(sheet, render, anchor);
            sprite.flip_x = variation & 0x100 != 0;
            if sprite.flip_x {
                anchor.0.x *= -1.0;
            }
            animator.elapsed = phase;
            let at = ae::Vec2::new(x + step * f32::from(i), y - height * 0.5);
            commands.spawn_session_scoped(scope, (
                RoomVisual, WorldSprite, sprite, anchor, animator, CoveredTracks(hidden),
                super::super::actors::BoundSpriteQuality::of(sheet),
                ambition_characters::actor::PartDye { parts: crowd.dye_tracks.clone(), color: crowd.colors[color] },
                Transform::from_translation(world_to_bevy(world, at, SCENERY_Z_FRONT + 0.03)),
            ));
            ordinal += 1;
        }
    }
}

#[test]
fn each_outfit_appears_once_before_the_cycle_repeats() {
    let outfit = |i| {
        let (color, mask) = choice(1703, i, 6);
        (color, mask & 7)
    };
    assert_eq!((0..48).map(outfit).collect::<std::collections::HashSet<_>>().len(), 48);
    assert_eq!(outfit(0), outfit(48));
}
