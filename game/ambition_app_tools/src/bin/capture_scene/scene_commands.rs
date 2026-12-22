//! `--command "LINE@TICK"`: ask for one authored command in each live room, as
//! a room script does, so a film shows what a scene can do.

use ambition_platformer2d::platformer::authored_logic::{AuthoredAsk, CommandCatalog, RunAuthoredCommand};
use ambition_platformer2d::world::rooms::LiveRoomSpecs;
use bevy::prelude::*;

#[derive(Clone, Debug)]
pub(super) struct SceneCommand {
    line: String,
    tick: u64,
}

impl SceneCommand {
    pub(super) fn parse(value: &str) -> Result<Self, String> {
        let (line, tick) = value.rsplit_once('@').ok_or("--command needs \"COMMAND LINE@TICK\"")?;
        let tick = tick.parse().map_err(|_| format!("--command {value:?} has no tick after its @"))?;
        Ok(Self { line: line.trim().into(), tick })
    }
}

pub(super) fn ask_for_scene_commands(
    config: Res<super::SceneCaptureConfig>,
    tick: Res<ambition_platformer2d::time::SimTick>,
    catalog: Option<Res<CommandCatalog>>,
    rooms: Option<LiveRoomSpecs>,
    mut asks: MessageWriter<RunAuthoredCommand>,
) {
    let (Some(catalog), Some(rooms)) = (catalog, rooms) else { return };
    for command in config.commands.iter().filter(|command| command.tick == tick.0) {
        match catalog.prepare_line(&command.line) {
            Ok(call) => {
                for (room, _) in rooms.live_specs() {
                    asks.write(RunAuthoredCommand::prepared(&call, AuthoredAsk::new("capture", "--command")).in_room(Some(room)));
                }
            }
            Err(error) => error!("capture.scene: --command {:?}: {error}", command.line),
        }
    }
}
