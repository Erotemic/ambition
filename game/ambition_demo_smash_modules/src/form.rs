//! A move that changes its fighter's form.
//!
//! When a move authors `smash.change_form`, the fighter it runs for wears the
//! look its params name (`into`), through `ambition.body.change_form`: its
//! kit, its body and its sheet become that look's, and the look's `transform`
//! row plays. The engine refuses a look of another character, so the move
//! changes a form and never who the fighter is.
//!
//! The look is the move's (`params` of its effect), and admission checked
//! that it names a character, so a missing one is a fault and not a change
//! into nothing.

use ambition_combat_port::{ChangeForm, ChangeFormPort, FighterSpecial, FighterSpecialPort};
use ambition_extension_sdk::{
    phases::TECHNIQUE_EXECUTION, CodeIdentity, EntryCode, EntryDescriptor, Fault, IdlePolicy, Invocation, Limits,
    ModuleDescriptor, ModuleKey, Port, TriggerBinding, API_VERSION,
};

/// The effect key a move authors for a change of form. The Smash crate
/// installs this module for its catalog's key (`install_module_technique`).
pub const CHANGE_FORM: &str = "smash.change_form";

pub fn module() -> ModuleDescriptor {
    ModuleDescriptor {
        key: ModuleKey::new(crate::PROVIDER, "form"),
        api: API_VERSION,
        code: CodeIdentity::StaticNative {
            build: None,
            crate_name: env!("CARGO_PKG_NAME").into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        schemas: Vec::new(),
        entries: vec![EntryDescriptor {
            replies: Vec::new(),
            key: CHANGE_FORM.into(),
            phase: TECHNIQUE_EXECUTION,
            trigger: TriggerBinding { port: FighterSpecialPort::KEY, selector: CHANGE_FORM.into() },
            reads: Vec::new(),
            writes: Vec::new(),
            requests: vec![ChangeFormPort::KEY],
            after: Vec::new(),
            limits: Limits { max_requests: 1 },
            on_idle: IdlePolicy::Invoke,
            run: EntryCode::Native(change),
        }],
    }
}

/// The change a move's params ask for.
pub fn change_of(special: &FighterSpecial) -> Result<ChangeForm, Fault> {
    let into = special.text("into").ok_or(Fault::Module("into".into()))?;
    Ok(ChangeForm { character: into.to_owned(), toggle_skin: special.flag("toggle_skin").unwrap_or(false) })
}

fn change(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let special = inv.trigger::<FighterSpecialPort>()?.clone();
    let change = change_of(&special)?;
    inv.submit::<ChangeFormPort>(change)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_combat_port::SpecialParam;

    /// The change is into the move's look; one that names none is a fault.
    #[test]
    fn the_change_is_into_the_look_the_move_names() {
        let special = |params: Vec<(String, SpecialParam)>| FighterSpecial { position: [0.0, 0.0], facing: 1.0, params };
        assert_eq!(
            change_of(&special(vec![("into".into(), SpecialParam::Text("npc_oiler_buff".into()))])).unwrap(),
            ChangeForm { character: "npc_oiler_buff".into(), toggle_skin: false }
        );
        assert_eq!(
            change_of(&special(vec![
                ("into".into(), SpecialParam::Text("npc_eve_camouflage".into())),
                ("toggle_skin".into(), SpecialParam::Flag(true)),
            ])).unwrap(),
            ChangeForm { character: "npc_eve_camouflage".into(), toggle_skin: true }
        );
        assert!(change_of(&special(Vec::new())).is_err(), "a change into nothing is a fault");
    }
}
