//! Authored death and mortality semantics for a character template.
//!
//! Construction lowers these facts into runtime combat capabilities. Keeping
//! authoring vocabulary here avoids coupling character definitions to runtime
//! ECS types; the authored and runtime schemas may evolve independently.

/// The authored on-death behaviour of a character template.
///
/// Every field defaults to "nothing special", so a character that says nothing
/// about dying gets the ordinary death — which is what almost every character
/// wants and why the whole struct is `Option` on a definition.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CharacterDeathTraits {
    /// Detonates at the corpse when its death row ends, so a point-blank kill
    /// is punished. The death row is the fuse.
    pub explodes_on_death: bool,
    /// Character id spawned as two offspring when its death row ends, one
    /// where each half of the body is; `None` means no split. The death row is
    /// the division.
    pub divides_into: Option<String>,
    /// A fast charge stopped dead by a wall destroys this body.
    pub charge_crash_explodes: bool,
    /// Whether a hit kills this body: the `mortality` tree
    /// ([`crate::actor::mortality`]). `None`: any lethal hit kills.
    pub mortality: Option<crate::actor::mortality::MortalityNode>,
    /// Which death the body plays: the `death` tree, over the styles in
    /// [`Self::deaths`]. `None`, or a tree that gives no answer: the plain
    /// `death` row.
    pub death: Option<crate::actor::mortality::DeathNode>,
    /// The named deaths the `death` tree chooses among.
    pub deaths: std::collections::BTreeMap<String, crate::actor::mortality::DeathStyle>,
    /// Whether the body drops its live held item on death.
    pub drops_held_item: bool,
    /// The cue this body plays when it dies, as an SFX bank id. `None` plays
    /// the death cue of the game that owns the body.
    pub death_sound: Option<String>,
    /// What this body leaves when its death row has played. `None` leaves
    /// what the game of its room states (`DeclaredRules<Corpse>`). A body that
    /// becomes something else at the end of its death row (it explodes, it
    /// splits) states `Gone`; it still plays its whole death row first.
    pub corpse: Option<Corpse>,
    /// Shots it bursts into when it dies ([`DeathBurst`]): a spirit's fire
    /// that runs the floor out of it. `None` bursts into nothing.
    pub bursts_into: Option<DeathBurst>,
    /// The ground takes this body, and it digs itself out again, each time it
    /// falls ([`DigsOut`]). `None` stays where it fell.
    pub digs_out: Option<DigsOut>,
}

/// How a dead body comes back out of the ground: it lies `lies_s` after its
/// death row, sinks (its sheet's `bury` row), is under for `under_s`
/// (`buried`), and climbs out (`dig_out`). Then it is alive where it fell. A
/// body whose sheet lacks a row stays down.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DigsOut {
    pub lies_s: f32,
    pub under_s: f32,
}

/// The shots a body bursts into when it dies: `count` of them out of the
/// corpse along the floor, each way in turn, the later ones slower, so they
/// come at you one after another (the spectral wolf's wisps, Jon 2026-10-22:
/// it "bursts into wisps"). They are the dead body's: hostile to whom it was.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathBurst {
    /// The projectile visual (`projectile_visuals.ron`).
    pub visual: String,
    pub count: u32,
    /// The speed of the first pair (px/s); each later pair is `slowing` of it.
    pub speed: f32,
    #[serde(default = "DeathBurst::default_slowing")]
    pub slowing: f32,
    pub damage: i32,
    /// Half its box (px).
    pub half_extent: [f32; 2],
    pub life_s: f32,
}

impl DeathBurst {
    fn default_slowing() -> f32 {
        0.7
    }
}

/// What a dead body leaves once its death row has played.
///
/// Health reaches zero on the tick of the kill, so combat, rewards and
/// progression see the death at once. The body is drawn while its death row
/// plays in every case; this only says what comes after.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Corpse {
    /// The body stays where it fell, drawn on the last frame of its death row,
    /// until its room goes. Ambition's rule (Jon, 2026-10-18: "bodies persist
    /// by default unless they explicitly don't").
    Stay,
    /// The body holds its last frame for a moment, blinks out, and is drawn no
    /// more. The engine's answer in a room whose game states no rule.
    #[default]
    Vanish,
    /// The body is drawn no more from the end of its death row. For a body
    /// whose death row leads into what it becomes (its blast, its two
    /// halves): what comes after the row is that, not the body.
    Gone,
    /// Hold the final frame briefly and fade it out.
    Fade,
}
