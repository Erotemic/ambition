//! Portable room story observations and action requests.

use ambition_extension_sdk::wire::{WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

/// One `actor_think` invocation for each live instance of the selected room
/// definition. Its scope is the room root. No invocation runs while its
/// room clock is held. The trigger contains simulation facts only.
pub struct StoryTickPort;

/// Created props in the room of the observing body.
pub struct RoomPropsPort;
/// One `actor_think` invocation when a live instance of the selected room
/// definition first runs: its setup, once per visit. A room entered again is
/// a new instance and begins again; a rewind across the first tick runs it
/// again with the state it rewound. The trigger is the room's `story_tick`
/// facts on that tick.
pub struct StoryBeganPort;
/// Submit an authored command in the invocation's room. Lowering prepares
/// the line against `CommandCatalog`. A bad line or absent room is refused
/// and logged. The command owner applies the effect through its usual path.
pub struct StoryCommandPort;
/// Queue a cutscene in the invocation's room: a known one by its id, or one
/// the script composed (`scene`, RON text with `beats` and optional `roles`
/// and `seen_flag`). A composed scene is read and its lines are prepared when
/// it is asked for; one that does not read or names a line the catalogs
/// refuse is refused (`scene_refused`). Playback owns the queue, skip policy
/// and cursor. With a reply, the request is answered `queued`,
/// then `started` when playback begins, then terminal `cutscene_ended` when it
/// ends (played out or skipped); an unknown id, a caller with no live room or
/// a cutscene already seen is refused.
pub struct PlayCutscenePort;

#[derive(Clone, Debug, PartialEq)]
pub struct StoryTick {
    pub busy: bool,
    pub flags: Vec<String>,
    pub bodies: Vec<StoryBody>,
    pub props: Vec<StoryProp>,
    pub marks: Vec<StoryMark>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoryProp {
    pub hung: bool,
    pub key: String,
    pub object: ambition_extension_sdk::ObjectRef,
    pub position: [f32; 2],
    pub size: [f32; 2],
    pub alive: bool,
    pub on_ground: bool,
    pub struck_recently: bool,
}

ambition_extension_sdk::port_record! {
    StoryProp {
        hung: bool,
        key: String,
        object: ambition_extension_sdk::ObjectRef,
        position: [f32; 2],
        size: [f32; 2],
        alive: bool,
        on_ground: bool,
        struck_recently: bool,
    }
}

pub struct ObjectPushPort;

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectPush {
    pub object: ambition_extension_sdk::ObjectRef,
    pub velocity: [f32; 2],
}
ambition_extension_sdk::port_record! {
    ObjectPush {
        object: ambition_extension_sdk::ObjectRef,
        velocity: [f32; 2],
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoryBody {
    pub id: String,
    pub form: String,
    pub position: [f32; 2],
    pub size: [f32; 2],
    pub on_ground: bool,
    pub alive: bool,
    pub driven: bool,
    pub struck_recently: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoryCommand {
    pub line: String,
    pub reply: Option<ambition_extension_sdk::action::ReplyTo>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayCutscene {
    pub id: String,
    pub reply: Option<ambition_extension_sdk::action::ReplyTo>,
    pub scene: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoryMark {
    pub name: String,
    pub position: [f32; 2],
}

ambition_extension_sdk::port_record! {
    StoryTick {
        /// A conversation or cutscene currently holds this room.
        busy: bool,
        /// The save flags that are true, sorted by name.
        flags: Vec<String>,
        /// This room's bodies, sorted by simulation identity.
        bodies: Vec<StoryBody>,
        /// Created props in this room, in order of object identity.
        props: Vec<StoryProp>,
        /// Named LDtk labels and their points, in room pixels.
        marks: Vec<StoryMark>,
    }
}
ambition_extension_sdk::port_record! {
    StoryMark {
        /// The authored label name.
        name: String,
        /// The label's point in room pixels.
        position: [f32; 2],
    }
}
ambition_extension_sdk::port_record! {
    StoryBody {
        /// The body's simulation identity.
        id: String,
        /// The character id.
        form: String,
        /// The body's centre, in room pixels with +Y down.
        position: [f32; 2],
        /// The body's width and height.
        size: [f32; 2],
        /// The shared movement system reports ground contact.
        on_ground: bool,
        /// The body is alive.
        alive: bool,
        /// A participant drives this body.
        driven: bool,
        /// The shared hit resolver reports a recent strike on this body.
        struck_recently: bool,
    }
}
ambition_extension_sdk::port_record! {
    StoryCommand {
        /// A command line from the authored command catalog. It runs in this room.
        line: String,
        /// Optional correlated replies from the command owner.
        reply: Option<ambition_extension_sdk::action::ReplyTo> = None,
    }
}
ambition_extension_sdk::port_record! {
    PlayCutscene {
        /// A script id from the cutscene library, or the id of the composed `scene`. It plays in this room.
        id: String,
        /// Optional correlated replies from cutscene playback.
        reply: Option<ambition_extension_sdk::action::ReplyTo> = None,
        /// A scene the script composed: RON text with `beats` and optional `roles` and `seen_flag`.
        scene: Option<String> = None,
    }
}

macro_rules! story_port {
    ($port:ty, $key:literal, $role:ident, $value:ty, $version:literal $(, $action:item)?) => {
        impl Port for $port {
            const KEY: PortKey = PortKey::new($key, $version);
            const ROLE: PortRole = PortRole::$role;
            type Value = $value;
            $($action)?
            fn encode(value: &Self::Value, out: &mut Vec<u8>) {
                ambition_extension_sdk::structure::put(value, out)
            }
            fn decode(reader: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
                ambition_extension_sdk::structure::read(reader)
            }
        }
        ambition_extension_sdk::script_port!($port);
    };
}
story_port!(ObjectPushPort, "ambition.world.object_push", Request, ObjectPush, 1);
story_port!(StoryTickPort, "ambition.story.tick", Trigger, StoryTick, 3);
story_port!(StoryBeganPort, "ambition.story.began", Trigger, StoryTick, 3);
story_port!(
    StoryCommandPort,
    "ambition.story.command",
    Request,
    StoryCommand,
    2,
    fn action(value: &Self::Value) -> Option<ambition_extension_sdk::action::ActionSubmission<'_>> {
        Some(ambition_extension_sdk::action::ActionSubmission::encoded::<Self>(
            value, "authored.command", value.reply.as_ref()?))
    }
);
story_port!(
    PlayCutscenePort,
    "ambition.story.play_cutscene",
    Request,
    PlayCutscene,
    3,
    fn action(value: &Self::Value) -> Option<ambition_extension_sdk::action::ActionSubmission<'_>> {
        Some(ambition_extension_sdk::action::ActionSubmission::encoded::<Self>(
            value, "story.play_cutscene", value.reply.as_ref()?))
    }
);

story_port!(RoomPropsPort, "ambition.world.room_props", Observation, Vec<StoryProp>, 1);
