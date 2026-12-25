//! Overfit volley: during the telegraph the boss memorises where its target
//! is, once at the start and then every interval of gameplay time; on the
//! first strike tick it fires one bolt at each memorised point. Migrated
//! from the native system (fast-iteration I4/I7).

use ambition_boss_special_port::{BossCaster, BossSpecialCast};
use ambition_combat_port::AttackMarkPort;
use ambition_extension_sdk::{
    phases::TECHNIQUE_EXECUTION, record, CodeIdentity, EntryCode, EntryDescriptor, Fault, IdlePolicy,
    Invocation, Limits, ModuleDescriptor, ModuleKey, Port, SchemaKey, TriggerBinding, API_VERSION,
};
use ambition_projectile_spec::{ProjectileSpawn, ProjectileSpawnPort};
use bevy_math::Vec2;

use crate::danger;

/// The special-action key in `boss_profiles.ron`.
pub const KEY: &str = "overfit_volley";

const SAMPLE_INTERVAL_S: f32 = 0.30;
const SAMPLE_COUNT: u32 = 5;
const SHOT_SPEED: f32 = 360.0;
const SHOT_DAMAGE: i32 = 1;
const BOLT_HALF_EXTENT: Vec2 = Vec2::new(8.0, 8.0);
const BOLT_LIFETIME: f32 = 2.4;

record! {
    /// What the volley remembers between ticks.
    pub struct Volley = SchemaKey::new(crate::PROVIDER, "overfit_volley.volley", 1);
    /// The memorised target points, in the order taken.
    1 samples: Vec<[f32; 2]> [max SAMPLE_COUNT],
    /// Gameplay seconds since the last sample.
    2 sample_accum: f32,
    3 fired_this_strike: bool,
    /// True when this telegraph took its first sample.
    4 had_seed_sample: bool,
}

pub fn module() -> ModuleDescriptor {
    ModuleDescriptor {
        key: ModuleKey::new(crate::PROVIDER, "overfit_volley"),
        api: API_VERSION,
        code: CodeIdentity::StaticNative {
            build: None,
            crate_name: env!("CARGO_PKG_NAME").into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        schemas: vec![Volley::schema()],
        entries: vec![EntryDescriptor {
            replies: Vec::new(),
            key: "volley".into(),
            phase: TECHNIQUE_EXECUTION,
            trigger: TriggerBinding {
                port: BossSpecialCast::KEY,
                selector: KEY.into(),
            },
            reads: Vec::new(),
            writes: vec![Volley::KEY],
            requests: vec![ProjectileSpawnPort::KEY, AttackMarkPort::KEY],
            after: Vec::new(),
            limits: Limits {
                max_requests: SAMPLE_COUNT,
            },
            // An idle tick (no press, no telegraph) forgets the samples and
            // ends any strike: the same result as the call, without it.
            on_idle: IdlePolicy::ResetState,
            run: EntryCode::Native(volley),
        }],
    }
}

fn volley(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let caster: BossCaster = inv.trigger::<BossSpecialCast>()?.clone();
    let dt = inv.dt();
    let mut s = Volley::load(inv)?;
    let mut fire = Vec::new();
    if !caster.alive {
        s = Volley::default();
    } else if caster.telegraphing {
        if !s.had_seed_sample {
            s.samples.extend(caster.target);
            s.had_seed_sample = true;
            s.sample_accum = 0.0;
        }
        s.sample_accum += dt;
        while s.sample_accum >= SAMPLE_INTERVAL_S {
            s.sample_accum -= SAMPLE_INTERVAL_S;
            if s.samples.len() < SAMPLE_COUNT as usize {
                s.samples.extend(caster.target);
            }
        }
        s.fired_this_strike = false;
    } else if caster.pressed {
        if !s.fired_this_strike {
            fire = std::mem::take(&mut s.samples);
            s.fired_this_strike = true;
            s.had_seed_sample = false;
        }
    } else {
        s = Volley::default();
    }

    // Each place it has learned, where a shot will go.
    if caster.alive && caster.telegraphing {
        for (slot, at) in s.samples.iter().enumerate() {
            let spot = (Vec2::from(*at), Vec2::splat(30.0));
            inv.submit::<AttackMarkPort>(danger::technique(slot as u32, spot, caster.telegraph_progress, "round", false))?;
        }
    }

    s.store(inv)?;

    let origin = Vec2::from(caster.position) + Vec2::from(caster.projectile_offset);
    for point in fire {
        let dir = (Vec2::from(point) - origin).normalize_or_zero();
        if dir.length_squared() < 1e-4 {
            continue;
        }
        inv.submit::<ProjectileSpawnPort>(ProjectileSpawn {
            reply: None,
            properties: Default::default(),
            guard: Default::default(),
            origin,
            dir,
            speed: SHOT_SPEED,
            damage: SHOT_DAMAGE,
            max_lifetime: BOLT_LIFETIME,
            half_extent: BOLT_HALF_EXTENT,
            gravity: 0.0,
            visual_id: String::new(),
            bounces: 0,
            bounce_on_world_contact: false,
            splash_half_extent: 0.0,
            boomerang_return_s: None,
        })?;
    }
    Ok(())
}
