//! Show what the draft adds and the game has no object for yet: a resident, a
//! copy of a pot, and ground. The game's own drawing makes each picture.
use super::*;
use ambition_platformer2d::characters::load_demand::CharacterLoadDemand;
use ambition_platformer2d::platformer::lifecycle::{ActiveSessionScope, SessionSpawnScope};
use ambition_platformer2d::render::rendering::{character_render_basis, BoundSpriteQuality, spawn_added_block, FeatureVisual, PreparedSpriteFrame, RoomVisual, WorldSprite};
use ambition_platformer2d::sim_view::ActorRenderIndex;
use ambition_platformer2d::sprite_sheet::character::{build_character_presentation_with_render_size, CharacterSheetState};
use ambition_platformer2d::sprite_sheet::game_assets::GameAssets;
use bevy::sprite::Anchor;
use std::collections::{BTreeMap, HashMap};

/// A thing of the draft that is not in the game.
pub(super) struct Still {
    pub key: draft::Key,
    /// Render space, where the draft has it.
    pub rect: Rect,
    pub from: From,
}

pub(super) enum From {
    /// A new resident, by its character.
    Character(String),
    /// A copy of this object of the room.
    Copy(String),
}

/// Show the residents, and the copies of pots, pickups and the like.
pub(super) fn show_bodies(
    mut commands: Commands,
    editor: Res<RoomEditor>,
    primary: PrimaryLiveRoomSpec,
    actors: Option<Res<ActorRenderIndex>>,
    assets: Option<Res<GameAssets>>,
    mut demand: Option<ResMut<CharacterLoadDemand>>,
    pictures: Query<(&FeatureVisual, Option<&Sprite>, Option<&Anchor>, Option<&PreparedSpriteFrame>, &Transform)>,
    mut shown: Local<HashMap<draft::Key, (Entity, Rect)>>,
    mut places: Query<&mut Transform, Without<FeatureVisual>>,
) {
    let stills = editor.draft.stills();
    if stills.is_empty() && shown.is_empty() { return; }
    shown.retain(|key, (entity, _)| {
        let wanted = stills.iter().any(|still| still.key == *key) && places.contains(*entity);
        if !wanted { commands.entity(*entity).try_despawn(); }
        wanted
    });
    let Some(room) = primary.room() else { return };
    for still in stills {
        let at = still.rect.center();
        if let Some((entity, rect)) = shown.get_mut(&still.key) {
            if let Some(mut transform) = (*rect != still.rect).then(|| places.get_mut(*entity).ok()).flatten() {
                (transform.translation.x, transform.translation.y) = (at.x, at.y);
                *rect = still.rect;
            }
            continue;
        }
        let (character, size) = match &still.from {
            From::Character(id) => (Some(id.clone()), None),
            From::Copy(of) => {
                let row = pictures.iter().find(|(picture, ..)| editor.authored_id(&picture.id) == of)
                    .and_then(|(picture, ..)| actors.as_ref()?.get_in(&picture.id, Some(room)));
                (row.and_then(|row| row.sprite_character_id.clone()), row.and_then(|row| row.render_size))
            }
        };
        // A resident that is drawn from parts has its picture from its animator.
        let (frame, body, z) = if let Some(character) = character {
            let sheet = assets.as_ref().map(|assets| assets.characters.sheet_state(&character));
            let Some(CharacterSheetState::Ready(sheet)) = sheet else {
                // The outline stands for it until the sheet is here.
                if let Some(demand) = &mut demand { demand.request(character); }
                continue;
            };
            let (render, anchor) = character_render_basis(&sheet.spec, still.rect.size(), size.map(|size| Vec2::new(size.x, size.y)), None);
            let (raster, anchor, animator) = build_character_presentation_with_render_size(sheet, render, anchor);
            (PreparedSpriteFrame { raster, anchor }, Some((animator, BoundSpriteQuality::of(sheet))), ae::config::WORLD_Z_DUMMY)
        } else {
            let From::Copy(of) = &still.from else { continue };
            let Some((_, sprite, anchor, frame, transform)) = pictures.iter().find(|(picture, ..)| editor.authored_id(&picture.id) == of) else { continue };
            let plane = sprite.map(|sprite| PreparedSpriteFrame { raster: sprite.clone(), anchor: anchor.copied().unwrap_or_default() });
            let Some(frame) = frame.cloned().or(plane) else { continue };
            (frame, None, transform.translation.z)
        };
        let entity = commands.spawn((
            RoomVisual, WorldSprite, InRoomInstance(room), Name::new(format!("Draft: {}", still.key.1)),
            Transform::from_translation(at.extend(z)), frame.with_plane(),
        )).id();
        if let Some(body) = body { commands.entity(entity).insert(body); }
        shown.insert(still.key, (entity, still.rect));
    }
}

/// Show painted ground and new ledges as the room draws its own.
pub(super) fn show_ground(
    mut commands: Commands,
    editor: Res<RoomEditor>,
    primary: PrimaryLiveRoomSpec,
    session: Option<Res<ActiveSessionScope>>,
    assets: Option<Res<GameAssets>>,
    blocks: Query<()>,
    mut shown: Local<(Vec<ae::Block>, Vec<Entity>)>,
) {
    let want = if editor.draft.is_empty() || editor.draft.before { Vec::new() } else { editor.new_ground() };
    // A reload takes the pictures with the room.
    let there = shown.1.iter().all(|entity| blocks.contains(*entity));
    if there && same(&want, &shown.0) { return; }
    for entity in shown.1.drain(..) { commands.entity(entity).try_despawn(); }
    shown.0.clear();
    let (Some(room), Some(spec)) = (primary.room(), primary.spec()) else { return };
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else { return };
    for block in &want {
        let entity = spawn_added_block(&mut commands, scope, spec, block, assets.as_deref());
        commands.entity(entity).insert(InRoomInstance(room));
        shown.1.push(entity);
    }
    shown.0 = want;
}

fn same(a: &[ae::Block], b: &[ae::Block]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.kind == b.kind && a.aabb.min == b.aabb.min && a.aabb.max == b.aabb.max)
}

impl RoomEditor {
    /// The blocks that the draft adds to the room.
    fn new_ground(&self) -> Vec<ae::Block> {
        let mut blocks: Vec<ae::Block> = ground(&self.draft.strokes(), self.layers.grid() as i64).into_iter()
            .filter_map(|(value, [x, y, w, h])| block_of(value, ae::Vec2::new(x as f32, y as f32), ae::Vec2::new(w as f32, h as f32))).collect();
        blocks.extend(self.draft.ledges().into_iter().map(|rect| {
            let min = self.room_point(Vec2::new(rect.min.x, rect.max.y));
            ae::Block::one_way("draft", ae::Vec2::new(min.x, min.y), ae::Vec2::new(rect.width(), rect.height()))
        }));
        blocks
    }
}

/// The values of the Collision layer.
fn block_of(value: i64, min: ae::Vec2, size: ae::Vec2) -> Option<ae::Block> {
    Some(match value {
        1 => ae::Block::solid("draft", min, size),
        2 => ae::Block::one_way("draft", min, size),
        3 => ae::Block::blink_wall("draft", min, size, ae::BlinkWallTier::Soft),
        4 => ae::Block::blink_wall("draft", min, size, ae::BlinkWallTier::Hard),
        5 => ae::Block::hazard("draft", min, size),
        _ => return None,
    })
}

/// What the strokes leave on the Collision layer, as rectangles of one value.
/// A later stroke goes over an earlier one.
fn ground(strokes: &[layers::Stroke], grid: i64) -> Vec<(i64, [i64; 4])> {
    let mut cells: BTreeMap<(i64, i64), i64> = BTreeMap::new();
    for stroke in strokes.iter().filter(|stroke| stroke.layer == "Collision") {
        let [x, y, w, h] = stroke.rect;
        for row in (y..y + h).step_by(grid.max(1) as usize) {
            for column in (x..x + w).step_by(grid.max(1) as usize) {
                if stroke.value == 0 { cells.remove(&(row, column)); } else { cells.insert((row, column), stroke.value); }
            }
        }
    }
    let mut out: Vec<(i64, [i64; 4])> = Vec::new();
    for ((y, x), value) in cells {
        match out.last_mut() {
            Some((of, [left, top, w, _])) if *of == value && *top == y && *left + *w == x => *w += grid,
            _ => out.push((value, [x, y, grid, grid])),
        }
    }
    // Rows that are equal and touch are one rectangle.
    let mut whole: Vec<(i64, [i64; 4])> = Vec::new();
    for (value, [x, y, w, h]) in out {
        match whole.iter_mut().find(|(of, [left, top, wide, high])| *of == value && *left == x && *wide == w && *top + *high == y) {
            Some((_, [.., high])) => *high += h,
            None => whole.push((value, [x, y, w, h])),
        }
    }
    whole
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strokes_become_the_rectangles_that_are_left() {
        let stroke = |value, rect| layers::Stroke { layer: "Collision".into(), iid: String::new(), value, rect };
        let painted = [stroke(1, [0, 0, 64, 32]), stroke(0, [16, 0, 16, 32])];
        assert_eq!(ground(&painted, 16), [(1, [0, 0, 16, 32]), (1, [32, 0, 32, 32])]);
    }
}
