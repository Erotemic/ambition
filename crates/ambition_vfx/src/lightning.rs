//! The vocabulary of procedural lightning: what a producer asks for, with no
//! renderer attached.
//!
//! Two shapes, both [`VfxMessage`](crate::VfxMessage) rows:
//!
//! * a BOLT between two ends (`VfxMessage::Lightning`): a strike from a
//!   ceiling, a lash from a neck, force lightning from a hand;
//! * an AURA on a body (`VfxMessage::LightningAura`): arcs that crawl over
//!   and jump off it, a powered-up body's crackle.
//!
//! Each is LEASED: a row names a `key`, and holds the effect for `hold`
//! seconds. A producer that writes the same key again before the hold runs
//! out renews it (and moves its ends), so a held channel is one bolt that
//! follows, not a stack of copies; one that stops writing lets it fade. A
//! rewind that rewrites the rows rebuilds the same effect. Presentation owns
//! the jagged path, its flicker and its forks; nothing reads them back.

use bevy::prelude::Entity;

use ambition_geometry as ae;

/// Where one end of a bolt is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightningEnd {
    /// A fixed world point (+y down).
    World(ae::Vec2),
    /// A point `offset` from where `owner` is drawn: it follows the body
    /// between ticks.
    Body { owner: Entity, offset: ae::Vec2 },
}

/// How a bolt or an aura looks. Widths are world units; colours are RGBA in
/// 0..1, drawn added to what is under them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightningLook {
    /// The halo round each strand.
    pub glow: [f32; 4],
    /// The white-hot middle of each strand.
    pub core: [f32; 4],
    /// The core's width.
    pub width: f32,
    /// The halo's width over the core's.
    pub glow_scale: f32,
    /// How far a bolt strays from its straight line, over its length.
    pub jag: f32,
    /// Side strands off a bolt; arcs alive at once on an aura.
    pub forks: u8,
    /// Seconds between new paths: the flicker.
    pub flicker_s: f32,
    /// Seconds a bolt takes to reach its far end. Zero: there at once.
    pub grow_s: f32,
    /// The radius of the light where a bolt lands (and at an aura's middle).
    /// Zero: none.
    pub contact_glow: f32,
    /// How loosely an aura goes round the drawn body: 0 wraps it, into every
    /// dip of the pose (an energy shield); 1 goes straight across them (power
    /// coming off it). Nothing on a bolt.
    pub loose: f32,
    /// A tint colours the middle too, not only the halo ([`Self::tinted`]):
    /// a look drawn in one colour, which its tint's alpha fades out whole.
    pub tint_core: bool,
    /// A ghostly line's slow motion in place of a bolt's jags and flicker:
    /// `None` for a bolt.
    pub ghost: Option<GhostMotion>,
}

/// How a ghostly line moves: a gentle sway that leaves its ends in place, a
/// breath, and bands of light drifting along it. Distances are world units,
/// rates are a second. Presentation reads it; nothing in the simulation does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GhostMotion {
    /// The sway across the line at its middle.
    pub sway: f32,
    /// The sway's wavelength along the line.
    pub wavelength: f32,
    /// How fast the sway travels along it, in waves.
    pub sway_hz: f32,
    /// Breaths, and how deep (0 to 1) a breath dims it.
    pub breath_hz: f32,
    pub breath_depth: f32,
    /// The drifting bands of light: their spacing, their speed in bands, and
    /// how deep (0 to 1) the dark between them is.
    pub flow_spacing: f32,
    pub flow_hz: f32,
    pub flow_depth: f32,
}

impl LightningLook {
    /// A bolt from the sky: one thick strand, few forks, a flash where it lands.
    pub const STRIKE: LightningLook = LightningLook {
        glow: [0.35, 0.55, 1.0, 0.55],
        core: [0.92, 0.97, 1.0, 1.0],
        width: 3.0,
        glow_scale: 5.0,
        jag: 0.09,
        forks: 3,
        flicker_s: 0.045,
        grow_s: 0.05,
        contact_glow: 46.0,
        loose: 0.0,
        tint_core: false,
        ghost: None,
    };

    /// A channel held from a hand or a node to a target: thinner, wilder,
    /// many forks, quick to re-path.
    pub const FORCE: LightningLook = LightningLook {
        glow: [0.5, 0.45, 1.0, 0.5],
        core: [0.95, 0.95, 1.0, 1.0],
        width: 1.8,
        glow_scale: 5.5,
        jag: 0.14,
        forks: 4,
        flicker_s: 0.035,
        grow_s: 0.08,
        contact_glow: 26.0,
        loose: 0.0,
        tint_core: false,
        ghost: None,
    };

    /// A bolt that hurts all along a warned band: [`Self::STRIKE`] with its
    /// path held inside the band, so the light lands where the hit does.
    pub const TRUE_STRIKE: LightningLook = LightningLook { jag: 0.02, forks: 0, contact_glow: 34.0, ..Self::STRIKE };

    /// Short arcs between two close points (a pair of neck bolts).
    pub const SPARK_GAP: LightningLook = LightningLook {
        glow: [0.45, 0.7, 1.0, 0.6],
        core: [0.95, 0.98, 1.0, 1.0],
        width: 1.2,
        glow_scale: 4.0,
        jag: 0.22,
        forks: 1,
        flicker_s: 0.05,
        grow_s: 0.0,
        contact_glow: 10.0,
        loose: 0.0,
        tint_core: false,
        ghost: None,
    };

    /// A powered-up body's crackle (a Super Saiyan 2's): arcs that crawl the
    /// outline and leap off it, there and gone.
    pub const AURA: LightningLook = LightningLook {
        glow: [0.4, 0.62, 1.0, 0.65],
        core: [0.94, 0.98, 1.0, 1.0],
        width: 1.7,
        glow_scale: 4.5,
        jag: 0.2,
        forks: 8,
        flicker_s: 0.07,
        grow_s: 0.0,
        contact_glow: 0.0,
        loose: 0.4,
        tint_core: false,
        ghost: None,
    };

    /// A sight line: where a shot is about to go. Thin, dead straight and
    /// red, grown out from its source so the eye follows it to the end.
    pub const SIGHT: LightningLook = LightningLook {
        glow: [1.0, 0.18, 0.12, 0.4],
        core: [1.0, 0.72, 0.66, 0.9],
        width: 0.8,
        glow_scale: 3.0,
        jag: 0.0,
        forks: 0,
        flicker_s: 0.1,
        grow_s: 0.14,
        contact_glow: 8.0,
        loose: 0.0,
        tint_core: false,
        ghost: None,
    };

    /// A warning line: the edge of a place that is about to be hit. Steady,
    /// straight and one colour at every detail level (the halo is drawn only
    /// at the richer ones), so it is never taken for a bolt that hurts.
    pub const WARNING: LightningLook = LightningLook {
        glow: [1.0, 0.5, 0.1, 0.32],
        core: [1.0, 0.5, 0.1, 0.9],
        width: 1.6,
        glow_scale: 3.0,
        jag: 0.0,
        forks: 0,
        flicker_s: 3600.0,
        grow_s: 0.0,
        contact_glow: 0.0,
        loose: 0.0,
        tint_core: true,
        ghost: None,
    };

    /// A steady link between parts of a formation.
    pub const TETHER: LightningLook = LightningLook {
        glow: [0.45, 0.75, 1.0, 0.55],
        core: [0.76, 0.91, 1.0, 0.80],
        width: 1.25,
        glow_scale: 3.0,
        jag: 0.009,
        forks: 0,
        flicker_s: 0.11,
        grow_s: 0.0,
        contact_glow: 0.0,
        loose: 0.0,
        tint_core: false,
        ghost: None,
    };

    /// A ghostly line, not a bolt: a soft, wide glow about a faint thread
    /// that sways slowly, breathes, and carries light drifting along it. Its
    /// tint colours it whole, so its alpha fades all of it, at every detail
    /// level (the halo is drawn only at the richer ones).
    pub const GHOST: LightningLook = LightningLook {
        glow: [0.55, 0.80, 1.0, 0.20],
        core: [0.72, 0.90, 1.0, 0.45],
        width: 1.4,
        glow_scale: 5.0,
        jag: 0.0,
        forks: 0,
        flicker_s: 3600.0,
        grow_s: 0.0,
        contact_glow: 0.0,
        loose: 0.0,
        tint_core: true,
        ghost: Some(GhostMotion {
            sway: 2.5,
            wavelength: 160.0,
            sway_hz: 0.25,
            breath_hz: 0.35,
            breath_depth: 0.25,
            flow_spacing: 90.0,
            flow_hz: 0.4,
            flow_depth: 0.35,
        }),
    };

    /// [`Self::GHOST`] roused: wider, quicker to sway, pulsing and streaming
    /// with light. It emerges, growing out from its middle as it fades in
    /// over `grow_s`, rather than popping in.
    pub const GHOST_SURGE: LightningLook = LightningLook {
        glow: [0.55, 0.85, 1.0, 0.30],
        core: [0.80, 0.94, 1.0, 0.75],
        width: 2.2,
        glow_scale: 6.0,
        jag: 0.0,
        forks: 0,
        flicker_s: 3600.0,
        grow_s: 0.9,
        contact_glow: 0.0,
        loose: 0.0,
        tint_core: true,
        ghost: Some(GhostMotion {
            sway: 3.5,
            wavelength: 120.0,
            sway_hz: 0.6,
            breath_hz: 1.6,
            breath_depth: 0.45,
            flow_spacing: 60.0,
            flow_hz: 1.4,
            flow_depth: 0.55,
        }),
    };

    /// The look a module names on the lightning ports, or `None`.
    pub fn named(name: &str) -> Option<LightningLook> {
        Some(match name {
            "strike" => Self::STRIKE,
            "true_strike" => Self::TRUE_STRIKE,
            "force" => Self::FORCE,
            "spark_gap" => Self::SPARK_GAP,
            "aura" => Self::AURA,
            "sight" => Self::SIGHT,
            "warning" => Self::WARNING,
            "tether" => Self::TETHER,
            "ghost" => Self::GHOST,
            "ghost_surge" => Self::GHOST_SURGE,
            _ => return None,
        })
    }

    /// This look in another hue: `glow`'s colour, the core kept white-hot;
    /// for a look that [`tint_core`](Self::tint_core)s, the core is `glow`
    /// itself and the halo a fainter `glow`.
    pub fn tinted(self, glow: [f32; 4]) -> LightningLook {
        if self.tint_core {
            let [r, g, b, a] = glow;
            return LightningLook { glow: [r, g, b, a * 0.45], core: glow, ..self };
        }
        LightningLook { glow, ..self }
    }
}

/// Which lease a row renews: the producer's own number for the effect. Two
/// producers keep apart by scoping their keys (the module ports mix in the
/// body that asked).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LightningKey(pub u64);

impl LightningKey {
    /// A key for `name`, asked for by `scope`: stable for the same pair.
    pub fn scoped(scope: Option<Entity>, name: &str) -> LightningKey {
        // FNV-1a: stable across runs and platforms, which `DefaultHasher` is
        // not promised to be.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |b: u8| {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        };
        for b in scope.map_or(u64::MAX, Entity::to_bits).to_le_bytes() {
            eat(b);
        }
        for b in name.bytes() {
            eat(b);
        }
        LightningKey(h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_stable_for_its_pair_and_apart_for_another() {
        let a = Entity::from_raw_u32(7).unwrap();
        let b = Entity::from_raw_u32(8).unwrap();
        assert_eq!(LightningKey::scoped(Some(a), "lash"), LightningKey::scoped(Some(a), "lash"));
        assert_ne!(LightningKey::scoped(Some(a), "lash"), LightningKey::scoped(Some(b), "lash"));
        assert_ne!(LightningKey::scoped(Some(a), "lash"), LightningKey::scoped(Some(a), "bolts"));
        assert_ne!(LightningKey::scoped(None, "lash"), LightningKey::scoped(Some(a), "lash"));
    }

    #[test]
    fn a_ghost_is_tinted_whole_and_a_bolt_keeps_its_white_middle() {
        let gold = [1.0, 0.8, 0.3, 0.6];
        let ghost = LightningLook::GHOST.tinted(gold);
        assert_eq!(ghost.core, gold, "a ghost's middle is its tint");
        assert_eq!(ghost.glow, [1.0, 0.8, 0.3, 0.6 * 0.45]);
        let gone = LightningLook::GHOST_SURGE.tinted([1.0, 0.8, 0.3, 0.0]);
        assert_eq!((gone.core[3], gone.glow[3]), (0.0, 0.0), "a ghost fades out whole with its tint");
        let bolt = LightningLook::TETHER.tinted(gold);
        assert_eq!((bolt.glow, bolt.core), (gold, LightningLook::TETHER.core), "a bolt's middle stays white-hot");
    }

    #[test]
    fn every_named_look_is_found_and_an_unknown_one_is_not() {
        for name in ["strike", "true_strike", "force", "spark_gap", "aura", "sight", "warning", "tether", "ghost", "ghost_surge"] {
            assert!(LightningLook::named(name).is_some(), "{name}");
        }
        assert_eq!(LightningLook::named("plasma"), None);
    }
}
