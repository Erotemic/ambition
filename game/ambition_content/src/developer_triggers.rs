//! The active pack supplies the list. A game can omit it.
use ambition_content_schemas::developer_triggers::{lowered, Trigger};
use bevy::prelude::*;

#[derive(Resource)]
pub struct DeveloperLines(pub Vec<Trigger>);

pub(super) fn register(app: &mut App) {
    let pack = crate::pack::select(app.world_mut());
    publish(app.world_mut(), &pack);
}

pub(super) fn publish(world: &mut World, pack: &ambition_content_pack::PreparedContentPack) {
    world.insert_resource(DeveloperLines(lowered(pack).to_vec()));
}
