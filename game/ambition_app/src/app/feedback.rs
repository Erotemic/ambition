use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use ambition_platformer2d::combat::GameplayBanner;
/// Read-only progression-state bundle for the HUD and pause menu.
///
/// Group the progression inputs to keep the HUD within the 16-parameter limit.
#[derive(SystemParam)]
pub struct ProgressionResources<'w> {
    pub quests: Res<'w, ambition_content::quest::QuestRegistry>,
    pub cutscene: Res<'w, ambition_platformer2d::cutscene::ActiveCutscene>,
    pub map: Res<'w, ambition_platformer2d::menu::map::MapMenuState>,
    pub banner: Res<'w, GameplayBanner>,
}
