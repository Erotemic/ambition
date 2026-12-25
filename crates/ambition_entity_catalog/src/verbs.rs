//! The verb ids of a moveset, and how an aim direction picks one of them.

use serde::{Deserialize, Serialize};

/// A discrete attack aim direction, reduced from the body-local input axis by
/// the caller (the engine-coordinate threshold stays in the runtime, where the
/// gravity/input frames live). Drives directional move selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackDir {
    /// No directional aim — the plain neutral attack / jab.
    Neutral,
    /// Aimed in the body's facing direction (Smash forward tilt / forward air).
    Forward,
    Up,
    Down,
    /// Aimed away from facing (Smash "back air"). +x is facing, so the runtime
    /// maps `axis.x < 0` here.
    Back,
}

pub(crate) const DASH_SUFFIX: &str = "_dash";

/// The running-stance verb for an attack base. This is the only place the
/// suffix is spelled. Named for the "dash attack", keyed off the body's gait
/// and not off `AbilitySet::dash`.
pub fn dash_stance_verb(base: &str) -> String {
    format!("{base}{DASH_SUFFIX}")
}

/// Verb-id fallback chain for a directional attack, most-specific first. A
/// moveset that authors only `base` still answers every direction; directional
/// and aerial verbs are additive entries in the same vocabulary.
///
/// Examples (`base = "attack"`):
/// - aerial, `Forward`: `attack_air_forward` → `attack_forward` → `attack_air` → `attack`
/// - grounded, `Forward`: `attack_forward` → `attack`
/// - aerial, `Down`:   `attack_air_down` → `attack_down` → `attack_air` → `attack`
/// - grounded, `Down`: `attack_down` → `attack`
/// - grounded, `Neutral`: `attack`
pub fn directional_verb_chain(base: &str, dir: AttackDir, grounded: bool) -> Vec<String> {
    directional_suffixes(base, dir, grounded)
        .map(|suffix| format!("{base}{suffix}"))
        .collect()
}

/// The suffixes of [`directional_verb_chain`], in its order: the chain without
/// the base, so a lookup can compose each id without allocating.
pub(crate) fn directional_suffixes(base: &str, dir: AttackDir, grounded: bool) -> impl Iterator<Item = &'static str> {
    let (dir_suffix, air_dir_suffix) = match dir {
        AttackDir::Neutral => (None, None),
        AttackDir::Forward => (Some("_forward"), Some("_air_forward")),
        AttackDir::Up => (Some("_up"), Some("_air_up")),
        AttackDir::Down => (Some("_down"), Some("_air_down")),
        AttackDir::Back => (Some("_back"), Some("_air_back")),
    };
    // A turn can put the stick behind the fighter on the press tick.
    // Prefer an explicit back special, then use the shared side special.
    let side_special = base == SPECIAL_VERB && dir == AttackDir::Back;
    let airborne = !grounded;
    [
        air_dir_suffix.filter(|_| airborne),
        dir_suffix,
        (side_special && airborne).then_some("_air_forward"),
        side_special.then_some("_forward"),
        airborne.then_some("_air"),
        Some(""),
    ]
    .into_iter()
    .flatten()
}

/// `f` of `base` + `suffix`, composed on the stack. The brains resolve a
/// dozen composed verbs per body per tick, and a `String` each was the
/// largest allocator in `tick_actor_brains`.
pub(crate) fn with_composed_verb<R>(base: &str, suffix: &str, f: impl FnOnce(&str) -> R) -> R {
    let mut buf = [0u8; 64];
    let len = base.len() + suffix.len();
    if len > buf.len() {
        return f(&format!("{base}{suffix}"));
    }
    buf[..base.len()].copy_from_slice(base.as_bytes());
    buf[base.len()..len].copy_from_slice(suffix.as_bytes());
    f(std::str::from_utf8(&buf[..len]).expect("two joined `str`s are UTF-8"))
}

/// The base verb a composed verb id was built from: the inverse of
/// [`directional_verb_chain`] and [`dash_stance_verb`].
///
/// It lives beside the composers because it inverts the same suffix table. Do
/// not split on the first underscore; a base verb may contain one.
///
/// `attack_air_forward` → `attack`, `smash_dash` → `smash`, `special` →
/// `special`. An id with no known suffix is its own base.
pub fn base_verb_of(verb: &str) -> &str {
    // Longest first: `attack_air_forward` must not reduce to `attack_air` by
    // matching `_forward`.
    const SUFFIXES: [&str; 11] = [
        "_air_forward",
        "_air_back",
        "_air_up",
        "_air_down",
        "_air",
        "_dash",
        "_swim",
        "_forward",
        "_back",
        "_up",
        "_down",
    ];
    SUFFIXES
        .iter()
        .find_map(|suffix| verb.strip_suffix(suffix))
        .unwrap_or(verb)
}

/// The cancel namespace a move answers to when it is reached by `base`.
///
/// This is the only place the list lives. A `Cancelable` window names verbs
/// and classes as well as move ids; the trigger road and any cancel-graph
/// exporter both read this.
///
/// A running attack answers to the attack family whatever gesture asked for
/// it: the namespace follows the move that ran, not the button.
///
/// The empty answer means "its own full name only". Grabs, captures, taunts
/// and `ranged` each pass exactly one name on the trigger road. Putting them
/// in the attack family would let `any_attack` cancel into a throw.
pub fn cancel_names_for(base: &str, running_attack: bool) -> &'static [&'static str] {
    match base {
        SPECIAL_VERB => &[SPECIAL_VERB],
        SMASH_VERB if !running_attack => &[SMASH_VERB, ATTACK_VERB, "any_attack"],
        ATTACK_VERB | SMASH_VERB => &[ATTACK_VERB, "any_attack"],
        // Each of these passes exactly one name on its own arm of the trigger
        // road. `grab_dash` reduces to `grab`, which is correct (the grab road
        // takes a running stance). A capture verb does not reduce, so it falls
        // to the empty answer below.
        GRAB_VERB => &[GRAB_VERB],
        RANGED_VERB => &[RANGED_VERB],
        TAUNT_VERB => &[TAUNT_VERB],
        // Empty means "its own full name", not "the attack family". The
        // capture road passes `capture_throw_forward` verbatim, and
        // `base_verb_of` would reduce that to `capture_throw`, which names
        // nothing.
        _ => &[],
    }
}

/// The canonical verb id a body's basic melee swing binds to in its moveset.
///
/// The verb ids live beside the moveset contract they key into, not in the
/// runtime that plays moves, so a `CharacterDefinition` can name its verbs
/// without depending on the runtime crate. Re-exported from
/// `ambition_platformer2d::combat::moveset`.

pub const ATTACK_VERB: &str = "attack";
pub const ATTACK_SWIM_VERB: &str = "attack_swim";
/// The verb a body's floor-game getup attack binds to: the move a body starts
/// when its movement step stood it up on the attack press (the step's
/// `GetupAttack`, ACT3). The kernel owns the stand and its invulnerability;
/// combat admits this move like any other. A moveset that binds no getup
/// attack answers the same press with its ordinary attack, so the press
/// starts one move either way.
pub const ATTACK_GETUP_VERB: &str = "attack_getup";
/// The verb a body's ledge attack binds to: the move a body starts when its
/// movement step took the attack press on a ledge hang as the way up (the
/// step's `LedgeGetupAttack`, ACT3). The kernel owns the lift and its
/// intangibility; combat admits this move like any other. A moveset that binds
/// no ledge attack answers the same press with its ordinary attack.
pub const ATTACK_LEDGE_VERB: &str = "attack_ledge";
/// Strong directional attacks use the same authored verb machinery under the
/// distinct `smash` base. A moveset that authors no smash verb falls back to its
/// ordinary attack repertoire.
pub const SMASH_VERB: &str = "smash";
/// The canonical verb id a body's ranged shot binds to in its moveset.
pub const RANGED_VERB: &str = "ranged";

/// The melee verb family: the attack and smash bases and every variant of them
/// (directional, aerial, dash).
pub fn is_melee_verb(verb: &str) -> bool {
    verb == ATTACK_VERB
        || verb.starts_with("attack_")
        || verb == SMASH_VERB
        || verb.starts_with("smash_")
}

/// The ranged verb family: the base and any variant of it.
pub fn is_ranged_verb(verb: &str) -> bool {
    verb == RANGED_VERB || verb.starts_with("ranged_")
}

/// The verb families: the base each verb starts with (`smash_forward` is a
/// `smash`). A hit from a move carries the family of each verb that binds the
/// move, and a death condition can ask for it (`verb.smash`).
pub const VERB_FAMILIES: &[&str] = &["attack", "smash", "special", "ranged", "taunt", "grab", "capture"];

/// The family of `verb`, or `None` when its base is not a verb family.
pub fn verb_family(verb: &str) -> Option<&'static str> {
    let base = verb.split('_').next().unwrap_or(verb);
    VERB_FAMILIES.iter().copied().find(|family| *family == base)
}
/// The canonical verb id a body's signature special binds to in its moveset.
/// `special_pressed` resolves the facing-relative directional `special` chain;
/// a body only has a real special when its moveset authors a matching
/// directional verb or the base verb.
pub const SPECIAL_VERB: &str = "special";
/// The canonical verb id a body's taunt binds to, and the base of its
/// directional chain. Unlike the verbs above, it is not a threat, so a body
/// needs no permission to carry it.
pub const TAUNT_VERB: &str = "taunt";
/// The capture verbs. The grab that establishes a hold, and the moves a
/// captor selects while one exists.
///
/// This crate holds the verb names a press can resolve to; content holds what
/// each one does. When a Smash capability owns its own schema (a
/// character-owned `smash.fighter` facet), these move with it. Until then,
/// one definition here is better than strings copied into a selector and an
/// authoring module.
pub const GRAB_VERB: &str = "grab";
/// The running grab: the standing reach-out performed from a run. Unlike the
/// dash attack (a separate move each fighter authors), it is derived from the
/// fighter's own standing grab. Spelled here because
/// [`MovesetContract::move_for_flat_verb`](crate::MovesetContract::move_for_flat_verb) needs a `&'static str`;
/// `a_running_grabs_verb_is_the_dash_stance_of_the_grab` pins it to
/// [`dash_stance_verb`].
pub const GRAB_DASH_VERB: &str = "grab_dash";
/// Neutral Attack inside a capture. Repeatable; the hold survives it.
pub const CAPTURE_PUMMEL_VERB: &str = "capture_pummel";
/// Forward Attack inside a capture. Ends the hold at its authored release.
pub const CAPTURE_THROW_FORWARD_VERB: &str = "capture_throw_forward";
/// Back Attack inside a capture.
pub const CAPTURE_THROW_BACK_VERB: &str = "capture_throw_back";
/// Up Attack inside a capture.
pub const CAPTURE_THROW_UP_VERB: &str = "capture_throw_up";
/// Down Attack inside a capture.
pub const CAPTURE_THROW_DOWN_VERB: &str = "capture_throw_down";
