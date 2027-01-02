//! A command that a module offers to dialogue, scenes, rooms and other scripts.
use ambition_extension_sdk::{
    Port, PortKey, PortRole, port_choices, port_record,
    script::{QueryPort, ScriptValue},
    script_port,
    structure::{put, read},
    wire::{WireError, WireReader},
};
port_choices! {
 pub enum ArgumentKind{
  Name=0=>"name",
  Number=1=>"number",
  Truth=2=>"truth",
  Individual=3=>"individual",
 }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Argument {
    pub name: String,
    pub kind: ArgumentKind,
}
port_record! {Argument{name:String,kind:ArgumentKind,}}
#[derive(Clone, Debug, PartialEq)]
pub struct CommandSpec {
    pub args: Vec<Argument>,
    pub doc: String,
}
port_record! {CommandSpec{args:Vec<Argument> = Vec::new(),doc:String = String::new(),}}
#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub args: ScriptValue,
}
port_record! {Command{args:ScriptValue,}}
pub struct CommandPort;
impl Port for CommandPort {
    const KEY: PortKey = PortKey::new("ambition.world.authored_command", 1);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = Command;
    fn encode(v: &Command, out: &mut Vec<u8>) {
        put(v, out)
    }
    fn decode(r: &mut WireReader<'_>) -> Result<Command, WireError> {
        read(r)
    }
}
script_port!(CommandPort);
impl QueryPort for CommandPort {
    type Settings = CommandSpec;
    fn check_settings(spec: &CommandSpec) -> Result<(), String> {
        for (i, arg) in spec.args.iter().enumerate() {
            if arg.name.is_empty() || spec.args[..i].iter().any(|a| a.name == arg.name) {
                return Err(format!(
                    "a command needs distinct argument names, got {:?}",
                    arg.name
                ));
            }
        }
        Ok(())
    }
}
