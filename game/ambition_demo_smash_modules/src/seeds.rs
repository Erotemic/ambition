//! Two seeds that begin side by side and part: sensitive dependence.
//!
//! When a move authors `smash.diverging_seeds`, its fighter puts two module
//! entities of the kind [`SEED`] at the move's offset. The stick at that
//! moment turns the start of both by a few degrees at most. For a short time
//! they fly as one. Then the angle of each from the line ahead grows in
//! proportion to itself, so a small tilt decides the end. The angle is a
//! function of the seed's own record, so a rewind gives the same way.

use ambition_combat_port::{
    Blast, BlastPort, CreditPort, Effect, EffectPort, EndModuleEntity, EndModuleEntityPort, MoveEffect, MoveEffectPort,
    ModuleEntitySpawn, ModuleEntityTick, ModuleEntityTickPort, MoveModuleEntity, MoveModuleEntityPort, Where,
    SpawnModuleEntityPort, SpawnerBody, SpawnerBodyPort, SpecialParam, ToucherCreditsPort, HELD_SHARE,
};
use ambition_extension_sdk::{native_module, 
    phases::{MODULE_ENTITY_TICK, TECHNIQUE_EXECUTION},
    record, EntryDescriptor, Fault, Invocation, Limits, ModuleDescriptor, Port, SchemaKey, TriggerBinding,
};

/// The effect key a move authors for the pair.
pub const DIVERGING_SEEDS: &str = "smash.diverging_seeds";
/// The kind of the module entity a seed in flight is.
pub const SEED: &str = "smash.diverging_seed";

const FACING: &str = "facing";
/// Which of the two it is: `-1.0` parts upward, `1.0` downward.
const SIDE: &str = "side";

record! {
    /// A seed in flight.
    pub struct Seed = SchemaKey::new(crate::PROVIDER, "seeds.flight", 1);
    1 launched: bool,
    2 age_s: f32,
    /// Its angle from the line ahead, in radians, downward when positive.
    3 angle: f32,
    4 trail_in_s: f32,
}

pub fn module() -> ModuleDescriptor {
    ModuleDescriptor {
        schemas: vec![Seed::schema()],
        entries: vec![
            EntryDescriptor {
                requests: vec![SpawnModuleEntityPort::KEY],
                limits: Limits { max_requests: 2 },
                ..EntryDescriptor::new(
                    DIVERGING_SEEDS,
                    TECHNIQUE_EXECUTION,
                    TriggerBinding { port: MoveEffectPort::KEY, selector: DIVERGING_SEEDS.into() },
                    fire,
                )
            },
            EntryDescriptor {
                reads: vec![SpawnerBodyPort::KEY, ToucherCreditsPort::KEY, CreditPort::KEY],
                writes: vec![Seed::KEY],
                requests: vec![MoveModuleEntityPort::KEY, EffectPort::KEY, BlastPort::KEY, EndModuleEntityPort::KEY],
                limits: Limits { max_requests: 2 },
                ..EntryDescriptor::new(
                    SEED,
                    MODULE_ENTITY_TICK,
                    TriggerBinding { port: ModuleEntityTickPort::KEY, selector: SEED.into() },
                    fly,
                )
            },
        ],
        ..native_module!(crate::PROVIDER, "seeds")
    }
}

fn seed_of(special: &MoveEffect, side: f32) -> Result<ModuleEntitySpawn, Fault> {
    let number = |path: &'static str| special.need(path);
    let radius = number("radius")?;
    let held = special.number(HELD_SHARE).unwrap_or(0.0);
    let more = |path: &str| held * special.number(path).unwrap_or(0.0);
    let radius = radius + more("held_radius");
    let mut params = special.params.clone();
    for (path, value) in &mut params {
        let SpecialParam::Number(value) = value else { continue };
        match path.as_str() {
            "damage" => *value = (*value + more("held_damage")).round(),
            "radius" => *value = radius,
            "parts_s" => *value += more("held_parts_s"),
            _ => {}
        }
    }
    params.push((FACING.into(), SpecialParam::Number(special.facing)));
    params.push((SIDE.into(), SpecialParam::Number(side)));
    Ok(ModuleEntitySpawn {
        kind: SEED.into(),
        at: [
            special.position[0] + number("offset[0]")? * special.facing,
            special.position[1] + number("offset[1]")? + 2.0 * side,
        ],
        lifetime_s: number("lifetime_s")?,
        half_extents: [radius, radius],
        params,
    })
}

/// What one tick of a seed does.
#[derive(Debug, PartialEq)]
pub enum Tick {
    Fly { to: [f32; 2], seed: Seed, mark: Option<Effect> },
    Hit(Blast),
}

pub fn advance(tick: &ModuleEntityTick, seed: &Seed, dt: f32, caster: SpawnerBody, touchers: &[u64], own_credit: u64) -> Result<Tick, Fault> {
    let number = |path: &'static str| tick.need(path);
    let mut seed = seed.clone();
    let side = number(SIDE)?;
    if !seed.launched {
        let degrees = side * number("spread_deg")? + caster.stick[1].clamp(-1.0, 1.0) * number("tilt_deg")?;
        seed = Seed { launched: true, age_s: 0.0, angle: degrees.to_radians(), trail_in_s: 0.0 };
    }
    let is_caster = |credit: u64| caster.credit != 0 && credit == caster.credit;
    if touchers.iter().any(|&credit| !is_caster(credit)) {
        let radius = number("radius")?;
        return Ok(Tick::Hit(Blast {
            center: tick.position,
            half_extent: [radius, radius],
            damage: number("damage")? as i32,
            knockback: number("knockback")?,
            lifetime_s: number("hit_s")?,
            credit: if caster.credit != 0 { caster.credit } else { own_credit },
        }));
    }
    seed.age_s += dt;
    if seed.age_s > number("parts_s")? {
        let most = number("turn_rate_deg")?.to_radians() * dt;
        seed.angle += (seed.angle * number("growth")? * dt).clamp(-most, most);
    }
    let facing = number(FACING)?.signum();
    let speed = number("speed")? * dt;
    let way = [seed.angle.cos() * facing, seed.angle.sin()];
    let to = [tick.position[0] + way[0] * speed, tick.position[1] + way[1] * speed];
    seed.trail_in_s -= dt;
    let mark = if seed.trail_in_s <= 0.0 {
        seed.trail_in_s = number("trail_every_s")?;
        let row = tick.text("trail_vfx").ok_or(Fault::Module("trail_vfx".into()))?;
        let fx = format!("{row}_{}", if side < 0.0 { "first" } else { "second" });
        Some(Effect { at: Where::World(to), fx, scale: 1.0, angle: way[1].atan2(way[0]) })
    } else {
        None
    };
    Ok(Tick::Fly { to, seed, mark })
}

fn fire(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let special = inv.trigger::<MoveEffectPort>()?.clone();
    for side in [-1.0, 1.0] {
        inv.submit::<SpawnModuleEntityPort>(seed_of(&special, side)?)?;
    }
    Ok(())
}

fn fly(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let tick = inv.trigger::<ModuleEntityTickPort>()?.clone();
    let caster = *inv.observe::<SpawnerBodyPort>()?;
    let touchers = inv.observe::<ToucherCreditsPort>()?.clone();
    let own_credit = *inv.observe::<CreditPort>()?;
    let seed = Seed::load(inv)?;
    match advance(&tick, &seed, inv.dt(), caster, &touchers, own_credit)? {
        Tick::Fly { to, seed, mark } => {
            seed.store(inv)?;
            inv.submit::<MoveModuleEntityPort>(MoveModuleEntity { to })?;
            match mark {
                Some(mark) => inv.submit::<EffectPort>(mark),
                None => Ok(()),
            }
        }
        Tick::Hit(blast) => {
            inv.submit::<BlastPort>(blast)?;
            inv.submit::<EndModuleEntityPort>(EndModuleEntity)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Where a seed is after `ticks`, for a stick that points `stick` up or down.
    fn end(side: f32, stick: f32, ticks: usize) -> [f32; 2] {
        let params: Vec<_> = [
            ("speed", 420.0), ("lifetime_s", 1.1), ("parts_s", 0.25), ("growth", 5.0), ("spread_deg", 1.5), ("tilt_deg", 3.0),
            ("turn_rate_deg", 400.0), ("trail_every_s", 0.03), ("damage", 4.0), ("radius", 12.0), ("knockback", 1.0), ("hit_s", 0.06),
            (FACING, 1.0), (SIDE, side),
        ]
        .into_iter()
        .map(|(path, n)| (path.to_string(), SpecialParam::Number(n)))
        .chain(std::iter::once(("trail_vfx".to_string(), SpecialParam::Text("seed".into()))))
        .collect();
        let (mut at, mut seed) = ([0.0, 0.0], Seed::default());
        for _ in 0..ticks {
            let tick = ModuleEntityTick { position: at, remaining_s: 1.0, nearest_enemy: None, params: params.clone(), touchers: Vec::new() };
            let Tick::Fly { to, seed: next, .. } = advance(&tick, &seed, DT, SpawnerBody { credit: 7, stick: [0.0, stick] }, &[], 9).unwrap() else {
                panic!("it hit nobody and ended");
            };
            (at, seed) = (to, next);
        }
        at
    }

    #[test]
    fn a_hold_makes_them_larger_and_stronger_and_later_to_part() {
        let seed = |held: Option<f32>| {
            let numbers = [("radius", 13.0), ("damage", 4.0), ("parts_s", 0.25), ("lifetime_s", 1.1), ("offset[0]", 0.0), ("offset[1]", 0.0),
                ("held_damage", 3.0), ("held_radius", 5.0), ("held_parts_s", 0.15)];
            let params = numbers.into_iter().chain(held.map(|share| (HELD_SHARE, share)))
                .map(|(path, n)| (path.to_string(), SpecialParam::Number(n))).collect();
            let spawn = seed_of(&MoveEffect { facing: 1.0, params, ..Default::default() }, 1.0).unwrap();
            let number = |path: &str| ambition_combat_port::special::number_at(&spawn.params, path).unwrap();
            (number("damage"), number("radius"), number("parts_s"), spawn.half_extents[0])
        };
        assert_eq!(seed(None), (4.0, 13.0, 0.25, 13.0));
        assert_eq!(seed(Some(1.0)), (7.0, 18.0, 0.4, 18.0));
    }

    #[test]
    fn they_fly_as_one_and_then_part() {
        let apart = |ticks| end(1.0, 0.0, ticks)[1] - end(-1.0, 0.0, ticks)[1];
        assert!(apart(15) < 8.0, "they part at once: {}", apart(15));
        assert!(apart(48) > 60.0, "they never part: {}", apart(48));
        assert!((end(1.0, 0.0, 48)[1] + end(-1.0, 0.0, 48)[1]).abs() < 1e-3, "one is not the mirror of the other");
    }

    #[test]
    fn a_tilt_of_one_degree_decides_the_end() {
        let (level, tilted) = (end(1.0, 0.0, 48), end(1.0, 1.0 / 3.0, 48));
        assert!(tilted[1] - level[1] > 20.0, "{level:?} and {tilted:?} end at one place");
        assert_eq!(end(1.0, 1.0 / 3.0, 48), tilted, "one input has one end");
    }
}
