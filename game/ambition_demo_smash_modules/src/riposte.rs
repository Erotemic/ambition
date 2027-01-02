//! The answering cut: a parry's response that hits back.
//!
//! When a fighter answers a parry (`smash.riposte_strike`), it cuts in front of
//! itself at the reach its move authors. The cut is the fighter's own strike
//! (`ambition.combat.strike`): it follows the fighter for its lifetime,
//! the fighter is not hit, and the fighter's side decides whom it hurts.
//!
//! Each number is the move's (`params` of its `smash.riposte_strike` effect), and
//! admission checked them (`check_riposte_strike_params`), so a missing one is
//! a fault and not a cut that does nothing.

use ambition_combat_port::{Strike, StrikePort, Where, Knockback, Shape, Launch};
use ambition_combat_port::{MoveEffect, MoveEffectPort};
use ambition_extension_sdk::{native_module, 
    phases::TECHNIQUE_EXECUTION, EntryDescriptor, Fault, Invocation, Limits,
    ModuleDescriptor, Port, TriggerBinding,
};

/// The effect key a move authors for the cut. The Smash crate installs this
/// module for its catalog's key, and that install panics at build time when
/// the module answers another (`install_module_technique`).
pub const RIPOSTE_STRIKE: &str = "smash.riposte_strike";

pub fn module() -> ModuleDescriptor {
    ModuleDescriptor {
        entries: vec![EntryDescriptor {
            requests: vec![StrikePort::KEY],
            limits: Limits { max_requests: 1 },
            ..EntryDescriptor::new(
                RIPOSTE_STRIKE,
                TECHNIQUE_EXECUTION,
                TriggerBinding { port: MoveEffectPort::KEY, selector: RIPOSTE_STRIKE.into() },
                cut,
            )
        }],
        ..native_module!(crate::PROVIDER, "riposte")
    }
}

/// The cut a riposte's params ask for.
pub fn cut_of(special: &MoveEffect) -> Result<Strike, Fault> {
    let number = |path: &'static str| special.need(path);
    Ok(Strike {
        knockback: Knockback::Feel(number("knockback")?),
        launch: special.number("launch_dir[0]").zip(special.number("launch_dir[1]")).map(<[f32; 2]>::from).map(Launch::Ahead).unwrap_or_default(),
        sound: special.text("hit_sfx").map(str::to_owned),
        seconds: number("lifetime_s")?,
        ..Strike::new(Where::Ahead([number("reach")?, 0.0]), Shape::from_half_extent([number("half_extents[0]")?, number("half_extents[1]")?]), number("damage")? as i32)
    })
}

fn cut(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let special = inv.trigger::<MoveEffectPort>()?.clone();
    let strike = cut_of(&special)?;
    inv.submit::<StrikePort>(strike)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_combat_port::SpecialParam;

    fn special(params: &[(&str, SpecialParam)]) -> MoveEffect {
        MoveEffect {
            position: [0.0, 0.0],
            facing: 1.0,
            params: params.iter().map(|(path, value)| (path.to_string(), value.clone())).collect(),
            ..Default::default()
        }
    }

    /// The cut is the move's: its reach ahead, its box, damage, knockback,
    /// lifetime and sound; and a move that states no sound leaves the hit
    /// to the victim's own.
    #[test]
    fn the_cut_is_what_the_move_authors() {
        use SpecialParam::{Number, Text};
        let mut params = vec![
            ("damage", Number(9.0)),
            ("half_extents[0]", Number(18.0)),
            ("half_extents[1]", Number(12.0)),
            ("knockback", Number(1.4)),
            ("lifetime_s", Number(0.15)),
            ("reach", Number(30.0)),
            ("hit_sfx", Text("player.slash".to_string())),
        ];
        let behind = [params.clone(), vec![("launch_dir[0]", Number(-1.0)), ("launch_dir[1]", Number(-0.4))]].concat();
        assert_eq!(cut_of(&special(&behind)).unwrap().launch, Launch::Ahead([-1.0, -0.4]));
        assert_eq!(
            cut_of(&special(&params)).unwrap(),
            Strike {
                knockback: Knockback::Feel(1.4),
                sound: Some("player.slash".to_string()),
                seconds: 0.15,
                ..Strike::new(Where::Ahead([30.0, 0.0]), Shape::from_half_extent([18.0, 12.0]), 9)
            }
        );
        params.pop();
        assert_eq!(cut_of(&special(&params)).unwrap().sound, None);
        params.retain(|(path, _)| *path != "reach");
        assert!(cut_of(&special(&params)).is_err(), "a cut with no reach is a fault");
    }
}
