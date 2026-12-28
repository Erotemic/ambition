//! `ControlPrompt` — the read-model of "what does each on-screen control do
//! right now, and what is it called," for whatever currently owns input.
//!
//! This is the observation boundary the touch overlay (and any future prompt
//! surface) reads instead of reaching into the sim heart. It is rebuilt once
//! per tick in the sim tail by resolving the controlled subject's live
//! authorities (`AbilitySet` + moveset + `ActionSet` + techniques) through the
//! SHARED `derive_action_scheme` — the very same resolver the gameplay persona
//! gate calls to gate/route behavior. Both re-derive from the body's current
//! authorities every tick, so possessing a different body swaps the labels and
//! the prompt can never advertise an action the body won't perform — not even
//! for one frame across a kit swap (no lagged cache sits on this path).
//!
//! Menu / dialogue contexts publish an explicit context with no gameplay
//! entries; the specific command label (Equip / Use / Play / Continue) comes
//! from the owning surface's published [`UiCue`] (`ambition_input::cues`).
//! Ownership of THIS resource follows the resolved input context: while a
//! frontend context (startup cards, launcher) owns the participant's actions,
//! [`publish_frontend_context_prompt`] writes the prompt and the sim-side
//! rebuild yields; while gameplay owns them, [`rebuild_control_prompt`] is
//! the sole writer. Per-slot glyphs (the physical binding) land with the
//! `ActiveBindings` source in P1/P5; the touch overlay keeps its own glyph
//! subtitle in the meantime, so this model is label-first.

use ambition_characters::action_scheme::{ActorTechniques, derive_action_scheme};
use ambition_characters::brain::action_set::ActionSet;
use ambition_combat::moveset::ActorMoveset;
use ambition_entity_catalog::action_scheme::{ActionId, ControlSlot, VisualId};
use ambition_input::{ActiveUiCues, GAMEPLAY_CONTEXT, SeatInputContexts, UiCue};
use ambition_platformer2d_core::BodyAbilities;
use ambition_platformer2d_shared_tangle::markers::{
    ControlledSubject, PlayerEntity, PrimaryPlayer,
};
use ambition_platformer2d_shared_tangle::schedule::GameMode;
use bevy::prelude::*;

/// Who currently owns input — the source of the prompt's entries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlContextKind {
    /// A controlled character in gameplay; entries are its action scheme.
    Gameplay,
    /// A menu owns input; entries are the menu's commands (filled in P4).
    Menu,
    /// Dialogue owns input; entries are advance / choose / close (filled in P4).
    Dialogue,
    /// No controllable subject / nothing to prompt.
    #[default]
    Empty,
}

/// Does a gameplay prompt name the BUTTON, or the MOVE currently on it?
///
/// plain. E.g. \"Attack\" \"Special\" \"Jump\" \"Grab\", no context sensitive naming
/// of the move in smash, at least not yet."*
///
/// `ByMove` stays the DEFAULT, so every experience that did not ask keeps
/// exactly the prompt it had. This is a knob, not a policy change — "at least
/// not yet" is a decision that may come back, and the move-naming machinery is
/// worth keeping working while it is switched off.
///
/// A game states it for the rooms it governs, with `declare_rules`. A room no
/// game states it for names the move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PromptNaming {
    /// The move on the slot right now — "Spin Dash", "Shoulder Check". Reads
    /// well for a platformer with a handful of signature techniques.
    #[default]
    ByMove,
    /// The button itself. In a fighting game a slot hosts a dozen moves chosen
    /// by stick direction and posture, so naming it after whichever one is
    /// currently resolvable tells the player something that changes as they
    /// walk — and never the thing they need, which is which button to press.
    ByButton,
}

/// The plain, player-facing name of a button.
///
/// this lives in the PRESENTATION layer on purpose, not on `ControlSlot`.
/// A slot is an engine identity — `Burst` is the right internal name for the
/// channel dodge and dash share — and the player-facing word is a different
/// question the engine should not get to answer. It is also why this is not
/// `title_case_id` over the variant name: `"Projectile"` is what the engine
/// calls it and `"Shot"` is what the button says.
///
/// exhaustive on purpose. A new `ControlSlot` variant must choose its word
/// here rather than inherit a wrong one from a catch-all arm.
fn button_label(slot: ControlSlot) -> &'static str {
    match slot {
        ControlSlot::Jump => "Jump",
        ControlSlot::Attack => "Attack",
        ControlSlot::Special => "Special",
        ControlSlot::Projectile => "Shot",
        // the one GENRE-DEPENDENT word here, flagged rather than settled.
        // The slot is `Burst` because dodge and dash are one press; "Dodge" is
        // what a platform fighter's player calls that button and "Dash" is what
        // a platformer's does. `ByButton` has exactly one adopter today (smash),
        // so this is true for every current reader — but the second experience
        // to opt in may need the other word, and at that point the label belongs
        // on the experience rather than here.
        ControlSlot::Burst => "Dodge",
        ControlSlot::Blink => "Blink",
        ControlSlot::Interact => "Interact",
        ControlSlot::Utility => "Utility",
        ControlSlot::Shield => "Shield",
        ControlSlot::Grab => "Grab",
        ControlSlot::Modifier => "Modifier",
        ControlSlot::Taunt => "Taunt",
    }
}

/// One control's current meaning: the slot it sits on, its player-facing
/// label, and an optional visual. Ordered within [`ControlPrompt::entries`] by
/// the scheme's canonical slot order.
#[derive(Clone, Debug, PartialEq)]
pub struct PromptEntry {
    /// The action on the slot (`ActionSpec::id`). A sign names a control by
    /// this id (see [`ControlPrompt::fill_legend`]), so it follows the action
    /// to whichever slot the scheme puts it on.
    pub action: ActionId,
    pub slot: ControlSlot,
    pub label: String,
    pub visual: Option<VisualId>,
    /// The physical control this slot is bound to for the local primary seat,
    /// as the seat's device shows it: its word ("Z", "A", "Cross"), its
    /// published picture, and the control. `None` when nothing bound it (or
    /// when no projection is installed, as in a headless sim).
    ///
    /// Read from `SeatBindings`, never written by hand. The verb and the
    /// control are two different facts with two different owners: the verb is
    /// what this slot DOES (the action scheme's answer) and the control is what
    /// presses it (the input map's). A prompt that hardcoded the second would
    /// go stale on the first rebind, and the player would be told to press a
    /// key that does nothing. The picture is a name, not a promise that the
    /// file was drawn: a surface asks its asset catalog and writes the word
    /// when it is not there.
    pub control: Option<ambition_input::NamedControl>,
    /// Can this slot's action FIRE right now? `true` for every slot that has no
    /// cooldown, which is all of them but the ranged one today.
    ///
    /// ⭐⭐ A BOOL, NOT A FRACTION, and the difference is what it costs to keep
    /// true. A fill fraction changes EVERY FRAME while a weapon recharges, and
    /// this view is rebuilt behind a change-detection cache whose whole purpose
    /// is to skip quiet frames — so a fraction here would re-derive the scheme
    /// sixty times a second for a number nothing had asked for. A bool flips
    /// twice per shot. ⇒ the ruling this answers asks that *"an unavailable shot
    /// is legible"*, not that it is metered; a meter can have its own fact the
    /// day a design wants one.
    ///
    /// ⛔ WRITTEN AFTER THE DERIVE, NOT INSIDE IT — see
    /// [`project_prompt_readiness`]. The scheme answers what a slot DOES and
    /// caches on the authorities that decide it; whether it is ready right now is
    /// a per-tick body fact, and folding it into the cache key would defeat the
    /// cache for every recharging weapon on the stage.
    pub ready: bool,
}

/// The published prompt the on-screen buttons render. A plain-data snapshot
/// (no `Entity` borrows), rebuilt each tick like every other `SimView` fact.
#[derive(Resource, Clone, Debug, Default)]
pub struct ControlPrompt {
    pub context: ControlContextKind,
    pub entries: Vec<PromptEntry>,
    /// In a `Menu` / `Dialogue` context, the label the confirm-functional
    /// controls (touch Jump / Interact fold into menu-select) should show —
    /// "Select" / "Advance" today, and the active menu's item verb (Equip /
    /// Use) once P4b wires the app-side provider. `None` in gameplay.
    pub menu_confirm: Option<String>,
}

/// Opens a control name in a sign's text: `{action:jump}` is the control
/// that fires the action `jump`. See [`ControlPrompt::fill_legend`].
pub const LEGEND_ACTION_OPEN: &str = "{action:";

/// One piece of a filled legend ([`ControlPrompt::legend_pieces`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LegendPiece {
    /// Authored words, as written.
    Text(String),
    /// A control, or `None` when nothing binds it (written `?`).
    Control(Option<ambition_input::NamedControl>),
}

impl ControlPrompt {
    /// Write a sign's text from `template`, where `{action:ID}` becomes the
    /// control the local primary seat presses to fire the action `ID`.
    ///
    /// The control is read from this prompt, so it follows the driven body's
    /// scheme and the seat's live bindings. An action the prompt does not
    /// carry, or one that nothing binds, is written `?`: a sign must not name
    /// a key that does nothing.
    pub fn fill_legend(&self, template: &str) -> String {
        self.legend_pieces(template)
            .iter()
            .map(|piece| match piece {
                LegendPiece::Text(text) => text.as_str(),
                LegendPiece::Control(control) => control.as_ref().map_or("?", |control| control.label.as_str()),
            })
            .collect()
    }

    /// [`Self::fill_legend`] as pieces, so a surface can draw each control's
    /// picture (`PromptEntry::control`) in place of its name.
    pub fn legend_pieces(&self, template: &str) -> Vec<LegendPiece> {
        let mut pieces = Vec::new();
        let mut rest = template;
        while let Some(open) = rest.find(LEGEND_ACTION_OPEN) {
            let after = &rest[open + LEGEND_ACTION_OPEN.len()..];
            let Some(close) = after.find('}') else { break };
            if open > 0 {
                pieces.push(LegendPiece::Text(rest[..open].to_owned()));
            }
            let id = &after[..close];
            let control = self
                .entries
                .iter()
                .find(|entry| entry.action.as_str() == id)
                .and_then(|entry| entry.control.clone());
            pieces.push(LegendPiece::Control(control));
            rest = &after[close + 1..];
        }
        if !rest.is_empty() {
            pieces.push(LegendPiece::Text(rest.to_owned()));
        }
        pieces
    }

    /// The label currently on a given slot, if the prompt claims it.
    pub fn label_for(&self, slot: ControlSlot) -> Option<&str> {
        self.entries
            .iter()
            .find(|e| e.slot == slot)
            .map(|e| e.label.as_str())
    }

    /// Can this slot fire right now? `true` for a slot the prompt does not carry,
    /// because a button drawn for an action the body does not have is not
    /// "recharging" — it is not there, and `label_for` is what says so.
    pub fn ready_for(&self, slot: ControlSlot) -> bool {
        self.entries
            .iter()
            .find(|e| e.slot == slot)
            .is_none_or(|e| e.ready)
    }
}

/// The frontend half of the prompt: while a non-gameplay input context owns
/// the participant's actions (startup cards, the launcher), publish the
/// owning surface's cue as a Menu-context prompt so the touch overlay (and
/// any prompt surface) shows a labeled confirm control with no session and
/// no gameplay actor.
///
/// Runs on the frame clock between cue publication (`InputSet::PublishCues`)
/// and the consumers; [`rebuild_control_prompt`] yields on exactly the frames
/// this system writes, so the resource has one writer per frame by
/// construction. Absent resources (headless sims without a host input stack)
/// make it a no-op.
pub fn publish_frontend_context_prompt(
    active_context: Option<Res<SeatInputContexts>>,
    cues: Option<Res<ActiveUiCues>>,
    mut prompt: ResMut<ControlPrompt>,
) {
    // The on-screen prompt describes ONE seat — the local primary, the one
    // whose body the camera follows. Other seats resolve their own contexts and
    // route their own input; they do not compete to write this HUD.
    let Some(owner) = active_context
        .as_deref()
        .and_then(|seats| seats.primary().owner())
    else {
        return;
    };
    if owner == GAMEPLAY_CONTEXT {
        return;
    }
    // A resolved non-gameplay owner IS the proof that a surface owns input, so
    // this exit carries a fallback verb and never resolves `Empty`.
    let (context, confirm) = surface_prompt(
        ControlContextKind::Menu,
        cues.as_deref().and_then(|cues| cues.for_context(owner)),
        Some("Select"),
    );
    set_prompt(&mut prompt, context, Vec::new(), confirm);
}

/// The set [`rebuild_control_prompt`] runs in — the prompt view is rebuilt.
///
/// Anything contributing a cue for this frame's prompt must land before it, and
/// three call sites say so: two inside this crate and one in the app's menu.
///
/// ONE member, nested inside the `FeatureViewSync` phase, which holds every
/// other view rebuild. A contributor needs to beat THIS rebuild, not every view.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ControlPromptRebuilt;

/// Rebuild [`ControlPrompt`] from the controlled subject's action scheme.
///
/// The scheme is resolved HERE from the subject's live authorities via the shared
/// [`derive_action_scheme`] — the SAME function, on the SAME immediate
/// authorities that the body control gate uses. The cached prompt is refreshed
/// when its subject, declarations, capabilities, bindings, or context changes.
///
/// `ControlledSubject` selects the observed body, with the primary home body
/// as a fallback. Driven techniques require that body's `DrivingParticipant`.
pub fn rebuild_control_prompt(
    mode: Res<State<GameMode>>,
    active_context: Option<Res<SeatInputContexts>>,
    // The physical bindings, projected from the live `InputMap`. Optional
    // because a headless sim installs no input stack; absent, entries carry no
    // glyph rather than a stale one.
    bindings: Option<Res<ambition_input::SeatBindings>>,
    // Which pad the seat is holding, so a binding is SPELLED in that pad's
    // vocabulary: "Cross" on a DualSense where an Xbox pad says "A". Absent, the
    // labels take the documented Xbox-style default rather than guessing.
    devices: Option<Res<ambition_input::SeatActiveDevices>>,
    controlled: Option<Res<ControlledSubject>>,
    primary: Query<Entity, (With<PlayerEntity>, With<PrimaryPlayer>)>,
    authorities: Query<(
        Ref<BodyAbilities>,
        Option<Ref<ActorMoveset>>,
        Option<Ref<ActionSet>>,
        Option<Ref<ActorTechniques>>,
        // A worn row can put a technique on a slot (`EquipmentGrant::Technique`).
        Option<Ref<ambition_characters::equipment::WornEquipment>>,
        // ⭐ AN AUTHORITY LIKE THE OTHERS, and it belongs in this tuple for the
        // same reason they do: it changes which verbs the body HAS. A saddle
        // does not open a menu — a rider is still driving a body through the
        // gameplay context — so this is not a fifth `ControlContextKind`.
        bevy::prelude::Has<ambition_platformer2d_core::PoseOwnedExternally>,
        bevy::prelude::Has<ambition_characters::control::DrivingParticipant>,
    )>,
    cues: Option<Res<ActiveUiCues>>,
    // Whether the subject's room's game wants the BUTTON named or the MOVE on
    // it. Undeclared (the ordinary case) is `ByMove` — the behaviour every
    // experience had before the knob existed. The subject's OWN room (OW1):
    // with two rooms live, THE live room's rules were the rules of no room.
    naming: ambition_platformer2d_world::governing_rules::RulesOf<
        PromptNaming>,
    // The techniques the subject's room's rules give the driven body, which
    // the gate also reads.
    driven: ambition_platformer2d_world::governing_rules::RulesOf<
        ambition_characters::action_scheme::DrivenTechniques,
    >,
    // A body inside a vehicle has the vehicle's controls, as at the gate.
    cabins: ambition_mount::Cabins,
    // The driven techniques and the vehicle of the last rebuild.
    mut last_rules: Local<(
        Option<ambition_characters::action_scheme::DrivenTechniques>,
        Option<ambition_characters::action_scheme::VehicleControls>,
    )>,
    // The words of the game on screen: a slot whose verb the game does not
    // speak is not a control there, whatever the driven body could do with it.
    controls: Option<Res<ambition_input::GameControls>>,
    mut prompt: ResMut<ControlPrompt>,
    // (last subject, authority-presence bits, resource-presence bits) from the
    // previous rebuild. `None` = never rebuilt, so the first frame always
    // derives. The RESOURCE presence bits are part of the key because
    // `is_changed()` on an `Option<Res<T>>` can only speak while the resource
    // is `Some`: a removal contributes nothing to `inputs_changed`, so without
    // the bits a quiet-frame removal of `SeatInputContexts` / `ActiveUiCues` /
    // `ControlledSubject` / `SeatBindings` / `SeatActiveDevices` would be
    // skipped and the prompt would keep describing a context that no longer
    // exists.
    mut last: Local<Option<(Option<Entity>, [bool; 6], [bool; 6])>>,
) {
    // A frontend context (startup cards, launcher) owns the participant's
    // actions: its provider (`publish_frontend_context_prompt`) writes the
    // prompt, and the sim-side rebuild yields — one writer per frame, decided
    // by the SAME resolved context that routes the input itself. (Absent
    // resource = headless sim without a host input stack; proceed as the
    // sole writer.)
    if active_context
        .as_deref()
        .and_then(|seats| seats.primary().owner())
        .is_some_and(|owner| owner != GAMEPLAY_CONTEXT)
    {
        // While someone else writes the prompt, OUR cache key describes a
        // prompt that no longer exists. Drop it, so the frame that hands
        // ownership back (including by REMOVING the context resource, which no
        // change detection reports) always re-derives.
        *last = None;
        return;
    }

    // Change-detection gate: the derive below reads only these resources and
    // the subject's authority components, and Bevy change detection fires the
    // SAME frame as the mutation — so skipping quiet frames cannot lag a kit
    // swap even one tick (the doc contract above). This was ~1.4% of frame
    // CPU re-deriving an identical scheme.
    // The subject is read here, before the rules, because the rules are its
    // room's.
    let subject = controlled
        .as_deref()
        .and_then(|s| s.0)
        .or_else(|| primary.single().ok());
    let subject_authorities = subject.and_then(|entity| authorities.get(entity).ok());
    let is_driven = subject_authorities.as_ref().is_some_and(|(_, _, _, _, _, _, driven)| *driven);
    let naming = naming.of_subject(subject).copied().unwrap_or_default();
    // A room change can change the driven techniques without touching any body.
    let driven = if is_driven { subject.and_then(|entity| driven.of(entity)) } else { None };
    let cabin = subject.and_then(|entity| cabins.controls_of(entity));
    let driven_changed = last_rules.0.as_ref() != driven || last_rules.1.as_ref() != cabin;
    if driven_changed {
        *last_rules = (driven.cloned(), cabin.cloned());
    }
    let inputs_changed = driven_changed
        || mode.is_changed()
        || active_context.as_ref().is_some_and(|r| r.is_changed())
        || controlled.as_ref().is_some_and(|r| r.is_changed())
        || cues.as_ref().is_some_and(|r| r.is_changed())
        || controls.as_ref().is_some_and(|r| r.is_changed())
        // A REBIND MUST INVALIDATE THE PROMPT. Without this line the entries
        // keep the glyph they were built with and the player is told to press
        // the old key — which is the precise staleness the binding projection
        // exists to make impossible, reintroduced one layer up by a cache.
        || bindings.as_ref().is_some_and(|r| r.is_changed())
        // AND PICKING UP A DIFFERENT PAD MUST TOO. The binding did not move, so `SeatBindings`
        // is quiet — only the SPELLING changed, and a cache keyed on the binding alone would
        // keep telling a DualSense player to press A.
        || devices.as_ref().is_some_and(|r| r.is_changed());
    // Presence is tracked separately from change: an `Option<Res<T>>` that went
    // `Some -> None` reports no change at all (see `last`'s doc).
    let resources = [
        active_context.is_some(),
        controlled.is_some(),
        cues.is_some(),
        bindings.is_some(),
        devices.is_some(),
        // AND FLIPPING THE NAMING MUST TOO. It changes every label without
        // touching a binding, an authority or a subject, so a cache keyed on
        // those alone would keep publishing the old vocabulary forever. The
        // value is in the key, so a room change that flips it re-derives.
        naming == PromptNaming::ByButton,
    ];

    // Menu / dialogue own input: no gameplay scheme. Publish an explicit context
    // + a confirm verb so the overlay relabels the select-functional buttons and
    // hides the rest. The SPECIFIC verb ("Equip" / "Use") comes from the owning
    // surface's published cue; absent that (no menu open, or a non-item focus),
    // fall back to the generic context verb.
    if !mode.get().allows_gameplay() {
        if matches!(*last, Some((_, _, seen)) if seen == resources) && !inputs_changed {
            return;
        }
        *last = Some((None, [false; 6], resources));
        let (kind, fallback) = match mode.get() {
            GameMode::Dialogue => (ControlContextKind::Dialogue, "Advance"),
            _ => (ControlContextKind::Menu, "Select"),
        };
        // The mode itself is the proof here: gameplay input cannot route, so
        // something else owns the screen even if it published no cue.
        let (context, confirm) = surface_prompt(
            kind,
            cues.as_deref().and_then(ActiveUiCues::top),
            Some(fallback),
        );
        set_prompt(&mut prompt, context, Vec::new(), confirm);
        return;
    }

    let Some((abilities, moveset, action_set, techniques, worn, pose_is_held, is_driven)) =
        subject_authorities
    else {
        // Cold start (no player yet) or a controlled body without authorities —
        // and NO independent proof that anything owns the screen, because
        // gameplay is allowed to route and no other context resolved. So this
        // exit passes no fallback: a published cue is the only thing that can
        // make it a Menu, and with none it stays `Empty`.
        let (context, confirm) = surface_prompt(
            ControlContextKind::Menu,
            cues.as_deref().and_then(ActiveUiCues::top),
            None,
        );
        set_prompt(&mut prompt, context, Vec::new(), confirm);
        *last = Some((subject, [false; 6], resources));
        return;
    };

    // Boarding and dismounting ADD and REMOVE a marker rather than mutating one,
    // and a component that is absent reports no change — the same hole this
    // system's resource-presence bits already exist to close.
    let presence = [
        moveset.is_some(),
        action_set.is_some(),
        techniques.is_some(),
        worn.is_some(),
        pose_is_held,
        is_driven,
    ];
    let authorities_changed = abilities.is_changed()
        || moveset.as_ref().is_some_and(|r| r.is_changed())
        || action_set.as_ref().is_some_and(|r| r.is_changed())
        || techniques.as_ref().is_some_and(|r| r.is_changed())
        || worn.as_ref().is_some_and(|r| r.is_changed());
    if *last == Some((subject, presence, resources)) && !inputs_changed && !authorities_changed {
        return;
    }
    *last = Some((subject, presence, resources));

    // While something else owns the pose, the locomotion verbs are cleared before
    // the kernel ever sees them (`PoseOwnedExternally`). Deriving from the
    // unmasked set drew a rider four buttons that were already being thrown away.
    let available = if pose_is_held {
        abilities.abilities.while_pose_is_held()
    } else {
        abilities.abilities
    };
    let techniques = ambition_characters::action_scheme::techniques_of(
        techniques.as_deref(),
        driven,
        worn.as_deref(),
    );
    let scheme = match cabin {
        Some(controls) => controls.scheme(),
        None => derive_action_scheme(
            &available,
            moveset.as_deref().map(|m| &m.0),
            action_set.as_deref(),
            &techniques,
        ),
    };
    let speaks = |slot| {
        ambition_input::action_for_slot(slot)
            .is_none_or(|action| controls.as_deref().is_none_or(|controls| controls.speaks(action)))
    };
    let entries = scheme
        .iter()
        .filter(|action| speaks(action.slot))
        .map(|action| PromptEntry {
            // Every slot is drawn ready here; `project_prompt_readiness` is the
            // one writer that says otherwise.
            ready: true,
            action: action.id.clone(),
            slot: action.slot,
            label: match naming {
                PromptNaming::ByButton => button_label(action.slot).to_owned(),
                PromptNaming::ByMove => action.display(),
            },
            visual: action.visual.clone(),
            control: bindings.as_deref().and_then(|seats| {
                seats.named_for_slot(
                    ambition_input::ParticipantId::PRIMARY.slot(),
                    action.slot,
                    devices.as_deref(),
                )
            }),
        })
        .collect();
    set_prompt(&mut prompt, ControlContextKind::Gameplay, entries, None);
}

/// Derive each armed body's [`ambition_combat::BodyWeaponReadiness`] for this
/// tick (`Q33`): one read model per body, of the weapon its ranged press
/// reaches. Every reader of "can this weapon fire" reads this, so the
/// prompt, a meter and a cue cannot disagree.
///
/// ⭐ ONE PRESS, ONE OWNER, AND THE READ MODEL ASKS THE SAME QUESTION
/// ([`ambition_combat::action_emission::charge_stream_owns_the_press`]). A
/// charge body's press reaches its fireball (`PlayerProjectileState`'s
/// spawner: a cooldown and a meter); every other press reaches the
/// fire-rate floor (`RangedRefire`, which keeps the length it was armed
/// with), the authored action's live-shot limit and the shots in flight.
///
/// A charge body need not carry `RangedRefire`, and so need not carry the
/// read model either: it is inserted on the first tick.
#[allow(clippy::type_complexity)]
pub fn derive_weapon_readiness(
    mut commands: Commands,
    mut bodies: Query<
        (
            Entity,
            Option<&ambition_combat::components::RangedRefire>,
            Option<&ActionSet>,
            Option<&ambition_projectiles::PlayerProjectileState>,
            Has<ambition_characters::brain::ChargesProjectiles>,
            Option<&ActorMoveset>,
            Option<&mut ambition_combat::BodyWeaponReadiness>,
            Has<ambition_combat::held_items::HeldItem>,
        ),
        Or<(
            With<ambition_combat::components::RangedRefire>,
            With<ambition_projectiles::PlayerProjectileState>,
        )>,
    >,
    shots: Query<&ambition_projectiles::ProjectileOwner, With<ambition_projectiles::WeaponShot>>,
    mut shot_counts: Local<bevy::platform::collections::HashMap<Entity, usize>>,
) {
    shot_counts.clear();
    for owner in &shots {
        *shot_counts.entry(owner.0).or_default() += 1;
    }
    for (body, refire, actions, fireball, charges, moveset, view, holding) in &mut bodies {
        let fireball = fireball.filter(|_| {
            ambition_combat::action_emission::charge_stream_owns_the_press(charges, holding, moveset)
        });
        let readiness = match (fireball, refire) {
            (Some(fireball), _) => ambition_combat::WeaponReadiness::of_spawner(
                &fireball.spawner,
                ambition_projectiles::ProjectileKind::Fireball,
            ),
            (None, Some(refire)) => {
                let live = shot_counts.get(&body).copied().unwrap_or(0);
                let spec = actions.and_then(|actions| actions.ranged.as_ref());
                ambition_combat::WeaponReadiness::of(refire, spec, live)
            }
            // A state with no charge and no floor: this body has no ranged press.
            (None, None) => continue,
        };
        match view {
            Some(mut view) => {
                if view.0 != readiness {
                    view.0 = readiness;
                }
            }
            None => {
                commands
                    .entity(body)
                    .insert(ambition_combat::BodyWeaponReadiness(readiness));
            }
        }
    }
}

/// Say which prompt slots cannot fire right now.
///
/// ⭐⭐ THE FACT IS THE BODY'S, and it is read rather than modelled:
/// [`ambition_combat::RangedRefire`] is the fire-rate floor the body itself enforces
/// (*"a spam controller and a human produce the same weapon rate"*), so a prompt
/// derived from it cannot disagree with what a press actually does. A second
/// timer in presentation would be a second answer to a question the sim answers.
///
/// ⛔ A SEPARATE SYSTEM FROM THE REBUILD ABOVE, and that is the whole design.
/// The scheme derive caches on the authorities that decide what a slot DOES and
/// skips quiet frames; the refire floor decays EVERY tick, so reading it inside
/// that derive would re-run the whole thing sixty times a second while any weapon
/// recharges. This writes one bool in place instead.
///
/// ⚠ It runs on the SAME subject the rebuild followed, so a swap of the driven
/// body cannot leave one fighter's readiness on another's prompt.
pub fn project_prompt_readiness(
    controlled: Option<Res<ControlledSubject>>,
    primary: Query<Entity, (With<PlayerEntity>, With<PrimaryPlayer>)>,
    bodies: Query<&ambition_combat::BodyWeaponReadiness>,
    mut prompt: ResMut<ControlPrompt>,
) {
    let subject = controlled
        .as_deref()
        .and_then(|controlled| controlled.0)
        .or_else(|| primary.single().ok());
    let recharging = subject
        .and_then(|body| bodies.get(body).ok())
        .is_some_and(|view| !view.0.ready());
    // `ResMut`'s DerefMut marks the resource changed whether or not anything is
    // written; borrow past it and mark only a real change.
    let mut changed = false;
    for entry in &mut prompt.bypass_change_detection().entries {
        // ⛔ ONLY the slot the cooldown governs. The refire floor is documented
        // as orthogonal to melee (invariant I3), so dimming anything else here
        // would report a restriction the body does not impose.
        let ready = entry.slot != ControlSlot::Projectile || !recharging;
        if entry.ready != ready {
            entry.ready = ready;
            changed = true;
        }
    }
    if changed {
        prompt.set_changed();
    }
}

/// Name the Interact control after what a press would do: "Talk", "Open",
/// "Ride Shark", "Dismount".
///
/// The answer is [`crate::affordances::NearestInteractable`]'s, the same rule
/// the press itself follows (it is what claims the press from the mount owner),
/// so the button cannot promise a ride the press would not give. Nothing in
/// reach leaves the scheme's own word.
///
/// Outside the cached derive for the same reason as readiness: the nearest
/// interactable changes as the body walks, not when its authorities do.
///
/// A game that names buttons rather than moves ([`PromptNaming::ByButton`])
/// keeps "Interact".
pub fn project_interact_verb(
    controlled: Option<Res<ControlledSubject>>,
    primary: Query<Entity, (With<PlayerEntity>, With<PrimaryPlayer>)>,
    nearest: Option<Res<crate::affordances::NearestInteractable>>,
    naming: ambition_platformer2d_world::governing_rules::RulesOf<PromptNaming>,
    mut prompt: ResMut<ControlPrompt>,
) {
    use crate::affordances::InteractVariant;
    use ambition_entity_catalog::action_scheme::{ids, title_case_id};
    if prompt.context != ControlContextKind::Gameplay {
        return;
    }
    let subject = controlled
        .as_deref()
        .and_then(|controlled| controlled.0)
        .or_else(|| primary.single().ok());
    if naming.of_subject(subject).copied().unwrap_or_default() == PromptNaming::ByButton {
        return;
    }
    let variant = match (subject, nearest.as_deref()) {
        (Some(body), Some(nearest)) => nearest.for_body(body),
        _ => InteractVariant::None,
    };
    let label = match variant {
        InteractVariant::None => title_case_id(ids::INTERACT),
        other => other.display().into_owned(),
    };
    let Some(entry) = prompt
        .bypass_change_detection()
        .entries
        .iter_mut()
        .find(|entry| entry.action.as_str() == ids::INTERACT)
    else {
        return;
    };
    if entry.label != label {
        entry.label = label;
        prompt.set_changed();
    }
}

/// Is the player working a SURFACE rather than driving a body — and what does
/// its confirm control say?
///
/// `Empty` is what the touch overlay reads to hide the move stick and the confirm buttons, and a
/// hidden node takes no drags, so such a surface drew perfectly and could not be touched. Every
/// exit calls THIS now; the answer cannot depend on which branch arrived at it.
///
/// `fallback` is the caller's INDEPENDENT proof that a surface owns input — a
/// non-gameplay `GameMode`, or a resolved non-gameplay context. An exit holding
/// no such proof passes `None` and must earn its context from a cue alone. With
/// neither, the honest answer is `Empty` and no verb: nothing has claimed the
/// screen, which is the cold start `Empty` exists for.
///
/// a cue is the right evidence because the menu lane is UNGATED —
/// `populate_seat_menu_frames` folds every participant's `MenuStick` into the
/// per-seat frames whatever owns the context, and arbitration happens at the
/// CONSUMER. So a published cue means some surface is reading those frames, and
/// the stick genuinely steers it.
fn surface_prompt(
    kind: ControlContextKind,
    cue: Option<&UiCue>,
    fallback: Option<&str>,
) -> (ControlContextKind, Option<String>) {
    match cue
        .map(|cue| cue.submit_label.clone())
        .or_else(|| fallback.map(str::to_owned))
    {
        Some(confirm) => (kind, Some(confirm)),
        None => (ControlContextKind::Empty, None),
    }
}

/// Write only when the prompt actually changed, so `Changed<ControlPrompt>`
/// stays honest for the presentation systems that filter on it.
fn set_prompt(
    prompt: &mut ResMut<ControlPrompt>,
    context: ControlContextKind,
    entries: Vec<PromptEntry>,
    menu_confirm: Option<String>,
) {
    if prompt.context != context || prompt.entries != entries || prompt.menu_confirm != menu_confirm
    {
        prompt.context = context;
        prompt.entries = entries;
        prompt.menu_confirm = menu_confirm;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_entity_catalog::{ClipBinding, MoveSpec, MovesetContract};
    use ambition_input::UiCue;
    use ambition_platformer2d_core::AbilitySet;
    use std::collections::BTreeMap;

    /// A body's LIVE authorities: `jump` + optionally an attack MOVE (id
    /// `attack_move`, so its label comes from the move, not the verb). The prompt
    /// derives its scheme from these — the SAME authorities gameplay gates on —
    /// so the test exercises the real resolver, not a pre-baked scheme component.
    fn authorities(jump: bool, attack_move: Option<&str>) -> (BodyAbilities, ActorMoveset) {
        let mut a = AbilitySet::default();
        a.jump = jump;
        a.dash = false;
        a.dodge = false;
        a.blink = false;
        a.fly = false;
        a.shield = false;
        // a move table is WHAT the attack is; the ability is WHETHER this body may attack at
        // all. So a fixture that hands a body an attack MOVE has to say the body may attack,
        // or the scheme resolves no Attack slot and every label here reads `None`.
        a.attack = attack_move.is_some();
        let mut m = MovesetContract::default();
        if let Some(move_id) = attack_move {
            m.verbs = BTreeMap::from([("attack".to_string(), move_id.to_string())]);
            m.moves = vec![MoveSpec {
                display_name: None,
                landing_lag_s: None,
                autocancel_after_s: None,
                sprite_spin_hz: None,
                equips: None,
                shot_damage: None, beats: None,
                id: move_id.to_string(),
                clip: ClipBinding {
                    clip: move_id.to_string(),
                    fallbacks: vec![],
                },
                duration_s: 0.3,
                windows: vec![],
                events: vec![],
                gates: Default::default(),
                start_impulse: None,
                charge_mult: 1.0,
                move_charge: None,
                charge_gesture: ambition_entity_catalog::ChargeGesture::default(),
                repeat: None,
                flow: None,
                source_motion: None,
            }];
        }
        (BodyAbilities::new(a), ActorMoveset(m))
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin);
        app.init_state::<GameMode>();
        app.init_resource::<ControlPrompt>();
        app.insert_resource(ControlledSubject(None));
        app.add_systems(Update, rebuild_control_prompt);
        app
    }

    /// ⭐ Q33: EACH ARMED BODY CARRIES ITS WEAPON'S READINESS. The read model
    /// says what the floor and the shot limit decide: recharging with its
    /// progress, then no room while its one shot flies, then ready. The
    /// floor's armed length gives the progress a duration.
    #[test]
    fn an_armed_body_carries_its_weapons_readiness_with_progress() {
        use ambition_combat::{BodyWeaponReadiness, RangedRefire, WeaponReadiness};

        let mut app = App::new();
        app.add_systems(Update, derive_weapon_readiness);
        let mut actions = ActionSet::default();
        actions.ranged = Some(
            ambition_characters::brain::RangedActionSpec::rock(300.0, 1)
                .with_refire(1.0)
                .with_max_live(1),
        );
        let body = app
            .world_mut()
            .spawn((actions, RangedRefire { remaining: 0.25, armed: 1.0,
                },
            ))
            .id();
        let readiness = |app: &App| {
            app.world().get::<BodyWeaponReadiness>(body).map(|view| view.0)
        };

        app.update();
        assert_eq!(
            readiness(&app),
            Some(WeaponReadiness::Recharging { progress: Some(0.75) }),
            "a quarter of a one-second floor left"
        );

        app.world_mut().get_mut::<RangedRefire>(body).unwrap().remaining = 0.0;
        let shot = app
            .world_mut()
            .spawn((ambition_projectiles::ProjectileOwner(body), ambition_projectiles::WeaponShot,
            ))
            .id();
        app.update();
        assert_eq!(readiness(&app), Some(WeaponReadiness::NoRoom), "its one shot is in flight");

        app.world_mut().despawn(shot);
        app.update();
        assert_eq!(readiness(&app), Some(WeaponReadiness::Ready), "control: the floor is spent and the shot is gone");
    }

    /// ⭐ Q33: A CHARGE BODY'S READINESS IS ITS FIREBALL'S. Its press reaches
    /// the spawner (a cooldown, then a meter), so the read model says what
    /// the spawner decides, and the body gets the read model although it
    /// carries no fire-rate floor. The control is a body with the same
    /// spawner and a hot floor that does not charge: its press reaches the
    /// floor, and so does its readiness.
    #[test]
    fn a_charge_body_carries_its_fireballs_readiness() {
        use ambition_combat::{BodyWeaponReadiness, RangedRefire, WeaponReadiness};
        use ambition_projectiles::{PlayerProjectileState, ProjectileKind};

        let mut app = App::new();
        app.add_systems(Update, derive_weapon_readiness);
        let mut hot = PlayerProjectileState::default();
        hot.spawner
            .try_spawn(ProjectileKind::Fireball, Default::default(), Default::default(), 1.0,
            )
            .unwrap();
        hot.spawner.tick(ProjectileKind::Fireball.cooldown() / 4.0);
        let charger = app
            .world_mut()
            .spawn((hot.clone(), ambition_characters::brain::ChargesProjectiles))
            .id();
        let other = app
            .world_mut()
            .spawn((PlayerProjectileState::default(), RangedRefire { remaining: 0.5, armed: 1.0,
                },
            ))
            .id();
        let readiness =
            |app: &App, body| {
            app.world().get::<BodyWeaponReadiness>(body).map(|view| view.0)
        };

        app.update();
        let Some(WeaponReadiness::Recharging { progress: Some(progress),
        }) = readiness(&app, charger)
        else {
            panic!("the fireball is in its cooldown: {:?}", readiness(&app, charger));
        };
        assert!((progress - 0.25).abs() < 1e-4, "a quarter of the cooldown: {progress}");
        assert_eq!(
            readiness(&app, other),
            Some(WeaponReadiness::Recharging { progress: Some(0.5) }),
            "control: a body that does not charge reads its floor"
        );

        {
            let mut state = app.world_mut().get_mut::<PlayerProjectileState>(charger).unwrap();
            state.spawner.cooldown_remaining = 0.0;
            state.spawner.meter.current = 0.0;
        }
        app.update();
        assert_eq!(
            readiness(&app, charger),
            Some(WeaponReadiness::NoAmmunition),
            "the cooldown is spent and the meter is empty"
        );
    }

    /// A RECHARGING SHOT SAYS SO, AND ONLY THAT SHOT DOES.
    ///
    /// ⭐⭐ THE RULING THIS ANSWERS is *"give recharge enough presentation that an
    /// unavailable shot is legible"* — owed since D241 and drawn by nothing.
    /// `RangedRefire` is the body's OWN fire-rate floor, so a prompt
    /// derived from it cannot tell the player a press will work when the body will
    /// refuse it.
    ///
    /// ⛔ THE SECOND ARM IS THE ONE THAT MATTERS. The refire floor is documented
    /// as orthogonal to melee (invariant I3), so a readiness projection that dimmed
    /// the whole prompt would report a restriction the body does not impose — and
    /// "the ranged button went grey" and "every button went grey" look identical
    /// from a single assertion about the ranged one.
    #[test]
    fn a_recharging_ranged_slot_is_the_only_one_that_stops_reading_ready() {
        use ambition_combat::components::RangedRefire;

        let mut app = app();
        app.add_systems(
            Update,
            (derive_weapon_readiness, project_prompt_readiness)
                .chain()
                .after(rebuild_control_prompt),
        );
        let mut abilities = AbilitySet::default();
        abilities.jump = true;
        abilities.attack = true;
        // ⛔ THE MOVESET NEEDS A `ranged` VERB, or the prompt draws no Projectile
        // slot and `ready_for` answers `true` for an action that is not there —
        // which is the honest answer and would have passed this test for the
        // wrong reason. Caught by the floor below.
        let (_, mut moveset) = authorities(true, Some("swat"));
        let shot = moveset.0.moves[0].clone();
        moveset
            .0
            .verbs
            .insert("ranged".to_string(), shot.id.clone());
        let body = app
            .world_mut()
            .spawn((
                PlayerEntity,
                PrimaryPlayer,
                BodyAbilities::new(abilities),
                moveset,
                RangedRefire::default(),
            ))
            .id();
        app.world_mut().resource_mut::<ControlledSubject>().0 = Some(body);
        app.update();

        // ⛔ THE FLOOR: the slot is drawn at all. A readiness assertion about a
        // prompt with no ranged entry passes for the wrong reason.
        let ranged_drawn = |app: &App| {
            app.world()
                .resource::<ControlPrompt>()
                .entries
                .iter()
                .any(|e| e.slot == ControlSlot::Projectile)
        };
        assert!(
            ranged_drawn(&app),
            "the fixture draws no Projectile slot, so every readiness claim below \
             is about an action this body does not have"
        );
        assert!(
            app.world()
                .resource::<ControlPrompt>()
                .entries
                .iter()
                .all(|e| e.ready),
            "a body that has fired nothing has no slot to dim"
        );

        // Fire: the body arms its own floor.
        app.world_mut()
            .get_mut::<RangedRefire>(body)
            .expect("the fixture has melee state")
            .remaining = 0.4;
        app.update();

        let prompt = app.world().resource::<ControlPrompt>();
        assert!(
            !prompt.ready_for(ControlSlot::Projectile),
            "the ranged slot is recharging and the prompt still reads it as ready"
        );
        for slot in [ControlSlot::Jump, ControlSlot::Attack] {
            assert!(
                prompt.ready_for(slot),
                "{slot:?} went unready on a RANGED cooldown, which is orthogonal to it"
            );
        }

        // And it comes back on its own clock, without a second writer.
        app.world_mut()
            .get_mut::<RangedRefire>(body)
            .expect("the fixture has melee state")
            .remaining = 0.0;
        app.update();
        assert!(
            app.world()
                .resource::<ControlPrompt>()
                .ready_for(ControlSlot::Projectile),
            "the shot recharged and the prompt is still dim"
        );
    }

    /// The Interact button says what the press would do, and a quiet frame
    /// leaves the prompt unchanged.
    #[test]
    fn the_interact_control_is_named_after_what_the_press_would_do() {
        use crate::affordances::{InteractVariant, NearestInteractable};

        #[derive(Resource, Default)]
        struct PromptChanges(u32);
        fn count(prompt: Res<ControlPrompt>, mut changes: ResMut<PromptChanges>) {
            if prompt.is_changed() {
                changes.0 += 1;
            }
        }

        let mut app = app();
        app.init_resource::<NearestInteractable>()
            .init_resource::<PromptChanges>()
            .add_systems(
                Update,
                (project_prompt_readiness, project_interact_verb, count)
                    .chain()
                    .after(rebuild_control_prompt),
            );
        let mut abilities = AbilitySet::default();
        abilities.jump = true;
        abilities.interact = true;
        let body = app
            .world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, BodyAbilities::new(abilities)))
            .id();
        app.world_mut().resource_mut::<ControlPrompt>().set_changed();
        app.world_mut().resource_mut::<ControlledSubject>().0 = Some(body);
        let interact = |app: &mut App, near: InteractVariant| {
            let mut nearest = app.world_mut().resource_mut::<NearestInteractable>();
            nearest.1.insert(body, near);
            app.update();
            app.world()
                .resource::<ControlPrompt>()
                .label_for(ControlSlot::Interact)
                .map(str::to_owned)
        };

        assert_eq!(interact(&mut app, InteractVariant::None).as_deref(), Some("Interact"));
        assert_eq!(interact(&mut app, InteractVariant::Ride("Shark".into())).as_deref(), Some("Ride Shark"));
        assert_eq!(interact(&mut app, InteractVariant::Dismount).as_deref(), Some("Dismount"));
        assert_eq!(interact(&mut app, InteractVariant::Talk).as_deref(), Some("Talk"));

        let before = app.world().resource::<PromptChanges>().0;
        assert_eq!(interact(&mut app, InteractVariant::Talk).as_deref(), Some("Talk"));
        assert_eq!(
            app.world().resource::<PromptChanges>().0,
            before,
            "nothing moved, and the prompt still reported a change"
        );
        assert_eq!(interact(&mut app, InteractVariant::None).as_deref(), Some("Interact"));
    }

    #[test]
    fn a_rider_is_not_offered_the_locomotion_it_is_already_being_refused() {
        // A saddled body has its stick zeroed and every `MovementAction` cleared
        // in `body_step` before the kernel runs, and the kernel refuses the
        // buffered burst on top of that. The prompt derives from the body's live
        // abilities, so the pirate on his shark was drawn Jump / Burst / Blink /
        // Fly — four buttons already being thrown away — while Attack, the one
        // that works from the saddle, sat beside them looking identical.
        let mut app = app();
        let mut a = AbilitySet::default();
        a.jump = true;
        a.dash = true;
        a.blink = true;
        a.fly = true;
        a.fly_toggle = true;
        a.shield = true;
        a.attack = true;
        // A move table is WHAT the attack is (see `authorities`), so the saddle's
        // surviving verb needs one or the slot resolves to nothing and the test
        // would pass for the wrong reason.
        let (_, moveset) = authorities(true, Some("swat"));
        let body = app
            .world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, BodyAbilities::new(a), moveset))
            .id();
        app.world_mut().resource_mut::<ControlledSubject>().0 = Some(body);
        app.update();

        for slot in [
            ControlSlot::Jump,
            ControlSlot::Burst,
            ControlSlot::Blink,
            ControlSlot::Utility,
        ] {
            assert!(
                app.world()
                    .resource::<ControlPrompt>()
                    .label_for(slot)
                    .is_some(),
                "on its own feet the body is offered {slot:?}"
            );
        }

        // Board.
        app.world_mut()
            .entity_mut(body)
            .insert(ambition_platformer2d_core::PoseOwnedExternally::only(ambition_platformer2d_core::PoseHold::Ride,
            ),
        );
        app.update();

        let prompt = app.world().resource::<ControlPrompt>();
        assert_eq!(
            prompt.context,
            ControlContextKind::Gameplay,
            "a rider is still driving a body, so this is not a fifth context"
        );
        for slot in [
            ControlSlot::Jump,
            ControlSlot::Burst,
            ControlSlot::Blink,
            ControlSlot::Utility,
        ] {
            assert_eq!(
                prompt.label_for(slot),
                None,
                "{slot:?} is cleared before the kernel sees it; offering it is a lie"
            );
        }
        assert!(
            prompt.label_for(ControlSlot::Attack).is_some(),
            "and the half that separates a held body from a dead one still shows: \
             a rider swings from the saddle"
        );
        assert!(
            prompt.label_for(ControlSlot::Shield).is_some(),
            "raising a shield spends nothing, so it survives being held"
        );

        // Dismount. Boarding REMOVES nothing and dismounting mutates nothing, so
        // a cache keyed only on change detection would keep the rider's prompt
        // forever — the same hole the resource-presence bits already close.
        app.world_mut()
            .entity_mut(body)
            .remove::<ambition_platformer2d_core::PoseOwnedExternally>();
        app.update();
        assert!(
            app.world()
                .resource::<ControlPrompt>()
                .label_for(ControlSlot::Jump)
                .is_some(),
            "off the saddle the verbs come back"
        );
    }

    #[test]
    fn publishes_controlled_subjects_scheme_labels() {
        let mut app = app();
        let body = app
            .world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, authorities(true, Some("swat"))))
            .id();
        app.world_mut().resource_mut::<ControlledSubject>().0 = Some(body);
        app.update();

        let prompt = app.world().resource::<ControlPrompt>();
        assert_eq!(prompt.context, ControlContextKind::Gameplay);
        assert_eq!(prompt.label_for(ControlSlot::Jump), Some("Jump"));
        // The attack label comes from the bound move id (title-cased).
        assert_eq!(prompt.label_for(ControlSlot::Attack), Some("Swat"));
        assert_eq!(prompt.label_for(ControlSlot::Special), None);
    }

    /// A game that asks for button names gets them in its own rooms, and a room
    /// of any other game names the move again.
    ///
    /// The naming was a global resource that Smash inserted when a battle
    /// started and nothing gave back, so every prompt after a Smash match named
    /// buttons. Declared per room, the vocabulary follows the active room, and
    /// the cache key holds the resolved value, so the room change re-derives.
    #[test]
    fn a_room_that_asks_for_button_names_gets_them_and_no_other_room_does() {
        use ambition_platformer2d_world::scoped_rules::{DeclareRulesExt as _, RulesScope};

        fn stand_in(app: &mut App, mode: Option<&str>) {
            let mut room = ambition_platformer2d_world::rooms::RoomSpec::new(
                "room",
                ambition_platformer2d_core::World::new(
                    "room",
                    ambition_platformer2d_core::Vec2::splat(1000.0),
                    ambition_platformer2d_core::Vec2::ZERO,
                    Vec::new(),
                ),
            );
            room.metadata.mode = mode.map(str::to_owned);
            ambition_platformer2d_world::rooms::insert_room_set(
                app.world_mut(),
                ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
                    "room",
                    vec![room],
                    Vec::new(),
                ),
            );
            app.update();
        }
        let attack_label = |app: &App| {
            app.world()
                .resource::<ControlPrompt>()
                .label_for(ControlSlot::Attack)
                .map(str::to_owned)
        };

        let mut app = app();
        app.declare_rules(RulesScope::Mode("fight"), PromptNaming::ByButton);
        let body = app
            .world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, authorities(true, Some("swat"))))
            .id();
        app.world_mut().resource_mut::<ControlledSubject>().0 = Some(body);

        stand_in(&mut app, None);
        assert_eq!(
            attack_label(&app).as_deref(),
            Some("Swat"),
            "a room no game asked about names the move"
        );
        stand_in(&mut app, Some("fight"));
        assert_eq!(
            attack_label(&app).as_deref(),
            Some("Attack"),
            "the game that asked for button names does not get them in its own room"
        );
        stand_in(&mut app, Some("platformer"));
        assert_eq!(
            attack_label(&app).as_deref(),
            Some("Swat"),
            "the button names followed the player into a room of another game"
        );
    }

    /// The prompt shows the key, and the key is the one the router reads.
    ///
    /// The verb and the binding are two facts with two owners — what the slot
    /// DOES (the action scheme) and which control presses it (the input map).
    /// This asserts the second is read rather than written, and that a REBIND
    /// moves it: a prompt cached past a remap tells the player to press a key
    /// that does nothing, which is exactly the staleness the projection exists
    /// to prevent, reintroduced one layer up by a cache.
    #[test]
    fn the_prompt_carries_the_binding_and_a_rebind_moves_it() {
        use ambition_input::SeatBindings;
        use leafwing_input_manager::prelude::InputMap;

        let mut app = app();
        app.init_resource::<SeatBindings>();
        app.add_systems(
            Update,
            ambition_input::publish_seat_bindings.before(rebuild_control_prompt),
        );
        // Drive the REAL projection the way the host does — spawn the participant holding the
        // map — rather than hand-writing a `SeatBindings`.
        let arrows = crate::fixture_catalog::recipe(ambition_input::PresetId::ArrowsZxc);
        app.world_mut().spawn((
            ambition_input::InputParticipant::primary(),
            arrows.build(),
        ));
        let body = app
            .world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, authorities(true, Some("swat"))))
            .id();
        app.world_mut().resource_mut::<ControlledSubject>().0 = Some(body);
        app.update();

        let binding_for = |app: &App, slot: ControlSlot| -> Option<String> {
            app.world()
                .resource::<ControlPrompt>()
                .entries
                .iter()
                .find(|entry| entry.slot == slot)
                .and_then(|entry| entry.control.as_ref().map(|control| control.label.clone()))
        };
        assert_eq!(
            binding_for(&app, ControlSlot::Jump).as_deref(),
            Some("Z"),
            "Arrows+ZXC puts Jump on Z, and the prompt says so without a table of its own"
        );
        let glyph_for = |app: &App, slot: ControlSlot| -> Option<String> {
            app.world()
                .resource::<ControlPrompt>()
                .entries
                .iter()
                .find(|entry| entry.slot == slot)
                .and_then(|entry| entry.control.as_ref().and_then(|control| control.glyph.clone()))
        };
        assert_eq!(
            glyph_for(&app, ControlSlot::Jump).as_deref(),
            Some("sprites/full/input_glyphs/input_glyph_key_z.png"),
            "the picture is the Z keycap's, by the renderer's naming rule"
        );
        assert_eq!(
            app.world()
                .resource::<ControlPrompt>()
                .label_for(ControlSlot::Jump),
            Some("Jump"),
            "the VERB is unchanged — the binding is a second field, not a replacement"
        );

        // Rebind, the way a remap screen would.
        {
            let world = app.world_mut();
            let mut maps =
                world.query::<&mut InputMap<ambition_input::InputAction>>();
            for mut map in maps.iter_mut(world) {
                map.clear_action(&ambition_input::verbs::JUMP);
                map.insert(
                    ambition_input::verbs::JUMP,
                    KeyCode::F13,
                );
            }
        }
        app.update();
        assert_eq!(
            binding_for(&app, ControlSlot::Jump).as_deref(),
            Some("F13"),
            "the prompt followed the rebind — a cache that skipped this would tell the player \
             to press a key that does nothing"
        );
        assert_eq!(
            glyph_for(&app, ControlSlot::Jump).as_deref(),
            Some("sprites/full/input_glyphs/input_glyph_key_f13.png"),
            "the picture followed the rebind with the name (no F13 cap was drawn, so a \
             surface writes the name)"
        );
    }

    /// The prompt spells the button the way the seat's own pad does.
    ///
    /// and picking up a different pad has to reach it. The BINDING does not move when a player
    /// swaps a DualSense for an Xbox pad, so the projection stays quiet and a cache keyed on it
    /// alone keeps saying "Cross" to somebody holding a pad with an A on it.
    #[test]
    fn the_prompt_spells_a_button_in_the_seats_own_vocabulary() {
        use ambition_input::{ActiveDevice, GamepadStyle, SeatActiveDevices, SeatBindings};

        let mut app = app();
        app.init_resource::<SeatBindings>();
        app.init_resource::<SeatActiveDevices>();
        app.add_systems(
            Update,
            ambition_input::publish_seat_bindings.before(rebuild_control_prompt),
        );
        // A gamepad-only seat, so the FIRST binding for Jump — the one a prompt
        // prints — is a pad button rather than a key.
        app.world_mut().spawn((
            ambition_input::InputParticipant::primary(),
            crate::fixture_catalog::gamepad_only().build(),
        ));
        let body = app
            .world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, authorities(true, Some("swat"))))
            .id();
        app.world_mut().resource_mut::<ControlledSubject>().0 = Some(body);

        let binding_for = |app: &App, slot: ControlSlot| -> Option<String> {
            app.world()
                .resource::<ControlPrompt>()
                .entries
                .iter()
                .find(|entry| entry.slot == slot)
                .and_then(|entry| entry.control.as_ref().map(|control| control.label.clone()))
        };

        app.world_mut()
            .resource_mut::<SeatActiveDevices>()
            .mark_primary(ActiveDevice::Gamepad(GamepadStyle::XboxLike));
        app.update();
        assert_eq!(
            binding_for(&app, ControlSlot::Jump).as_deref(),
            Some("A"),
            "an Xbox pad jumps with A"
        );
        let glyph_for = |app: &App, slot: ControlSlot| -> Option<String> {
            app.world()
                .resource::<ControlPrompt>()
                .entries
                .iter()
                .find(|entry| entry.slot == slot)
                .and_then(|entry| entry.control.as_ref().and_then(|control| control.glyph.clone()))
        };
        assert_eq!(
            glyph_for(&app, ControlSlot::Jump).as_deref(),
            Some("sprites/full/input_glyphs/input_glyph_xbox_south.png"),
            "an Xbox pad draws its own A"
        );

        app.world_mut()
            .resource_mut::<SeatActiveDevices>()
            .mark_primary(ActiveDevice::Gamepad(GamepadStyle::PlayStation));
        app.update();
        assert_eq!(
            binding_for(&app, ControlSlot::Jump).as_deref(),
            Some("Cross"),
            "the same binding, spelled by the pad now in the player's hands"
        );
        assert_eq!(
            glyph_for(&app, ControlSlot::Jump).as_deref(),
            Some("sprites/full/input_glyphs/input_glyph_playstation_south.png"),
            "and drawn by it"
        );
    }

    #[test]
    fn menu_context_falls_back_to_the_generic_verb_with_no_provider() {
        let mut app = app();
        app.world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, authorities(true, Some("swat"))));
        // Enter a paused (menu) mode and let the transition apply.
        app.world_mut()
            .resource_mut::<NextState<GameMode>>()
            .set(GameMode::Paused);
        app.update();

        let prompt = app.world().resource::<ControlPrompt>();
        assert_eq!(prompt.context, ControlContextKind::Menu);
        // No cue published -> the generic fallback verb.
        assert_eq!(prompt.menu_confirm.as_deref(), Some("Select"));
        // The gameplay scheme is NOT published while a menu owns input.
        assert!(prompt.entries.is_empty());
        assert_eq!(prompt.label_for(ControlSlot::Jump), None);
    }

    /// Gate 6: the SPECIFIC menu verb comes from a published
    /// cue, not a hardcoded string. When the app menu provider publishes the
    /// focused item's verb as a `UiCue`, the prompt shows it ("Equip") instead
    /// of the generic "Select". (The full app-menu-model -> provider path is
    /// exercised end-to-end in the ambition_app menu tests; this pins the
    /// sim_view read half.)
    #[test]
    fn a_published_menu_cue_overrides_the_generic_verb() {
        use ambition_input::InputContextId;
        let mut app = app();
        app.init_resource::<ActiveUiCues>();
        app.world_mut()
            .resource_mut::<ActiveUiCues>()
            .declare(UiCue {
                context: InputContextId("app.inventory"),
                priority: 150,
                submit_label: "Equip".to_owned(),
            });
        app.world_mut()
            .resource_mut::<NextState<GameMode>>()
            .set(GameMode::Paused);
        app.update();

        let prompt = app.world().resource::<ControlPrompt>();
        assert_eq!(prompt.context, ControlContextKind::Menu);
        assert_eq!(
            prompt.menu_confirm.as_deref(),
            Some("Equip"),
            "the focused item's real verb overrides the generic Select"
        );
    }

    /// A surface that published a cue owns input even with no body to drive.
    ///
    /// The no-subject exit answered `Empty` unconditionally, twenty lines below
    /// an exit that already folded the cue in — so a cue published by a surface
    /// running under gameplay's own `GameMode`, with nothing seated yet, was
    /// dropped on the floor. `Empty` is what the touch overlay reads to hide the
    /// move stick AND the confirm buttons, and a hidden node takes no drags, so
    /// the menu was dead rather than merely unlabelled.
    #[test]
    fn a_published_cue_gives_a_bodiless_surface_a_usable_menu_prompt() {
        use ambition_input::InputContextId;
        let mut app = app();
        app.init_resource::<ActiveUiCues>();
        app.world_mut()
            .resource_mut::<ActiveUiCues>()
            .declare(UiCue {
                context: InputContextId("test.surface"),
                priority: 130,
                submit_label: "Choose".to_owned(),
            });
        // `GameMode` stays `Playing` and no body exists: the no-subject exit.
        app.update();

        let prompt = app.world().resource::<ControlPrompt>();
        assert_eq!(
            prompt.context,
            ControlContextKind::Menu,
            "a cue is a surface saying it owns input; `Empty` hides the stick \
             the surface is steered with"
        );
        assert_eq!(
            prompt.menu_confirm.as_deref(),
            Some("Choose"),
            "and the confirm control wears that surface's own verb"
        );
    }

    /// The poison: no body AND no cue is still `Empty`.
    ///
    /// This is the case the original comment defends and the reason `Empty`
    /// exists at all — a genuine cold start, where nothing has claimed the
    /// screen and a control nobody can use must not be drawn. Widening the exit
    /// above to answer `Menu` unconditionally would delete the state and put a
    /// dead stick back on screen at boot.
    #[test]
    fn a_cold_start_with_no_cue_at_all_is_still_empty() {
        let mut app = app();
        // The resource EXISTS and is empty — the honest cold start, not the
        // absent-resource case a headless sim produces.
        app.init_resource::<ActiveUiCues>();
        app.update();

        let prompt = app.world().resource::<ControlPrompt>();
        assert_eq!(
            prompt.context,
            ControlContextKind::Empty,
            "no body and nothing claiming the screen: there is nothing to prompt"
        );
        assert_eq!(prompt.menu_confirm, None, "and no verb to invent");
    }

    /// While a frontend context owns input (the launcher, with no session and
    /// no gameplay actor), the frontend provider writes the prompt from the
    /// owning surface's cue and the sim-side rebuild yields — the touch
    /// overlay gets a labeled confirm control at the title screen.
    #[test]
    fn a_frontend_context_owns_the_prompt_with_its_own_cue() {
        use ambition_input::participant::{ContextClaim, context_priority};
        use ambition_input::{
            InputParticipant, LAUNCHER_CONTEXT, ParticipantContexts, SeatInputContexts,
            resolve_active_input_context,
        };

        let mut app = app();
        app.init_resource::<SeatInputContexts>();
        app.init_resource::<ActiveUiCues>();
        // Run the REAL pair the host schedules: resolver, frontend provider,
        // then the sim rebuild — proving the yield, not just the write.
        app.add_systems(
            Update,
            (
                resolve_active_input_context,
                publish_frontend_context_prompt,
            )
                .chain()
                .before(rebuild_control_prompt),
        );
        let mut contexts = ParticipantContexts::default();
        contexts.declare(ContextClaim::capturing(
            LAUNCHER_CONTEXT,
            context_priority::LAUNCHER,
        ));
        app.world_mut()
            .spawn((InputParticipant::primary(), contexts));
        app.world_mut()
            .resource_mut::<ActiveUiCues>()
            .declare(UiCue {
                context: LAUNCHER_CONTEXT,
                priority: context_priority::LAUNCHER,
                submit_label: "Play".to_owned(),
            });
        app.update();

        let prompt = app.world().resource::<ControlPrompt>();
        assert_eq!(
            prompt.context,
            ControlContextKind::Menu,
            "the launcher presents as a menu context to prompt surfaces"
        );
        assert_eq!(
            prompt.menu_confirm.as_deref(),
            Some("Play"),
            "the confirm control wears the launcher's verb"
        );
        assert!(prompt.entries.is_empty());
    }

    #[test]
    fn prompt_follows_the_controlled_subject_on_possession() {
        let mut app = app();
        let home = app
            .world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, authorities(true, None)))
            .id();
        // A possessable body with a richer scheme (has an attack).
        let other = app
            .world_mut()
            .spawn(authorities(true, Some("cleave")))
            .id();

        app.world_mut().resource_mut::<ControlledSubject>().0 = Some(home);
        app.update();
        assert_eq!(
            app.world()
                .resource::<ControlPrompt>()
                .label_for(ControlSlot::Attack),
            None,
            "home avatar has no attack"
        );

        // Possess the other body — the prompt must swap to ITS scheme.
        app.world_mut().resource_mut::<ControlledSubject>().0 = Some(other);
        app.update();
        assert_eq!(
            app.world()
                .resource::<ControlPrompt>()
                .label_for(ControlSlot::Attack),
            Some("Cleave"),
            "possessed body's attack now labels the slot"
        );
    }

    /// The prompt names the rules' technique on the driven body only, and a
    /// change of the rule alone (as a room change makes) re-derives the label.
    #[test]
    fn the_driven_body_wears_the_rules_techniques_in_its_prompt() {
        use ambition_characters::action_scheme::DrivenTechniques;
        use ambition_platformer2d_world::scoped_rules::{DeclareRulesExt, DeclaredRules, RulesScope};
        use ambition_entity_catalog::action_scheme::{ActionGate, ActionId, ActionSpec};

        fn dash(label: &str) -> DrivenTechniques {
            DrivenTechniques(vec![ActionSpec {
                id: ActionId::new("spin_dash"),
                slot: ControlSlot::Attack,
                display_name: Some(label.to_owned()),
                visual: None,
                gate: ActionGate::Technique("spin_dash".to_owned()),
            }])
        }
        let attack = |app: &App| {
            app.world()
                .resource::<ControlPrompt>()
                .label_for(ControlSlot::Attack)
                .map(str::to_owned)
        };

        let mut app = app();
        app.declare_rules(RulesScope::EveryRoom, dash("Spin Dash"));
        let home = app
            .world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, authorities(true, None)))
            .id();
        let other = app.world_mut().spawn(authorities(true, None)).id();

        app.world_mut().entity_mut(home).insert(ambition_characters::control::DrivingParticipant(ambition_characters::control::PlayerSlot::PRIMARY));
        app.world_mut().resource_mut::<ControlledSubject>().0 = Some(home);
        app.update();
        assert_eq!(attack(&app).as_deref(), Some("Spin Dash"));

        app.world_mut()
            .resource_mut::<DeclaredRules<DrivenTechniques>>()
            .amend(RulesScope::EveryRoom, |rule| *rule = dash("Roll"));
        app.update();
        assert_eq!(
            attack(&app).as_deref(),
            Some("Roll"),
            "the rule changed and no body did, and the prompt kept the old label"
        );

        app.world_mut().entity_mut(home).remove::<ambition_characters::control::DrivingParticipant>();
        app.world_mut().entity_mut(other).insert(ambition_characters::control::DrivingParticipant(ambition_characters::control::PlayerSlot::PRIMARY));
        app.world_mut().resource_mut::<ControlledSubject>().0 = Some(other);
        app.update();
        assert_eq!(attack(&app).as_deref(), Some("Roll"));
        app.world_mut().entity_mut(other).remove::<ambition_characters::control::DrivingParticipant>();
        app.update();
        assert_eq!(attack(&app), None, "an observation projection cannot grant a driven technique");
        app.world_mut().resource_mut::<ControlledSubject>().0 = None;
        app.update();
        assert_eq!(
            attack(&app),
            None,
            "the primary player is shown but not driven, so the rule does not apply"
        );
    }

    /// A session in `app` with two live rooms: `hall` (#0, no mode) and
    /// `stage` (#1, mode `fight`). The two live rooms are returned.
    fn hall_and_fight_stage(app: &mut App,
    ) -> [ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance; 2] {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            LiveRoomInstance, RoomInstanceRoot, SessionRoot,
            SessionScopeId,
            session_world_component, sole_live_room_component,
        };
        use ambition_platformer2d_world::rooms::{RoomSet, RoomSpec, seat_sole_live_room_by_id};
        let room = |id: &str, mode: Option<&str>| {
            let mut room = RoomSpec::new(
                id,
                ambition_platformer2d_core::World::new(
                    id,
                    ambition_platformer2d_core::Vec2::splat(1000.0),
                    ambition_platformer2d_core::Vec2::ZERO,
                    Vec::new(),
                ),
            );
            room.metadata.mode = mode.map(str::to_owned);
            room
        };
        app.world_mut().spawn((
            SessionRoot(SessionScopeId(1)),
            RoomSet::from_parts_or_panic("hall", vec![room("hall", None), room("stage", Some("fight"))], Vec::new(),
            ),
        ));
        seat_sole_live_room_by_id(app.world_mut(), "hall").expect("the set holds the hall");
        let hall = *sole_live_room_component::<LiveRoomInstance>(app.world()).expect("the hall is live");
        let stage = session_world_component::<RoomSet>(app.world())
            .and_then(|rooms| rooms.definition_by_id("stage"))
            .expect("the set holds the stage");
        app.world_mut().spawn((RoomInstanceRoot, hall.next(), stage));
        [hall, hall.next()]
    }

    /// OW1: the prompt names controls and wears driven techniques by the
    /// rules of the controlled subject's OWN live room. The `fight` game asks
    /// for button names and drives a Spin Dash on the Special slot, in its own
    /// rooms only. With the hall (#0) and the fight stage (#1) live, a subject
    /// on the stage is told the buttons ("Attack", and "Special" for the
    /// driven technique, named by its button too); the same subject in the
    /// hall is told the move ("Swat") and has no Special slot. Before, the
    /// prompt read THE live room, which with two rooms live is no room.
    #[test]
    fn the_prompt_follows_the_rules_of_the_subjects_own_live_room() {
        use ambition_characters::action_scheme::DrivenTechniques;
        use ambition_platformer2d_world::scoped_rules::{DeclareRulesExt as _, RulesScope};
        use ambition_entity_catalog::action_scheme::{ActionGate, ActionId, ActionSpec};
        use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;

        let labels = |room: usize| {
            let mut app = app();
            app.declare_rules(RulesScope::Mode("fight"), PromptNaming::ByButton);
            app.declare_rules(
                RulesScope::Mode("fight"),
                DrivenTechniques(vec![ActionSpec {
                    id: ActionId::new("spin_dash"),
                    slot: ControlSlot::Special,
                    display_name: Some("Spin Dash".to_owned()),
                    visual: None,
                    gate: ActionGate::Technique("spin_dash".to_owned()),
                }]),
            );
            let live = hall_and_fight_stage(&mut app);
            let body = app
                .world_mut()
                .spawn((PlayerEntity, PrimaryPlayer, authorities(true, Some("swat")), InRoomInstance(live[room]), ambition_characters::control::DrivingParticipant(ambition_characters::control::PlayerSlot::PRIMARY),
                ))
                .id();
            app.world_mut().resource_mut::<ControlledSubject>().0 = Some(body);
            app.update();
            let prompt = app.world().resource::<ControlPrompt>();
            (
                prompt.label_for(ControlSlot::Attack).map(str::to_owned),
                prompt.label_for(ControlSlot::Special).map(str::to_owned),
            )
        };
        assert_eq!(
            labels(1),
            (Some("Attack".to_owned()), Some("Special".to_owned())),
            "(attack, special) on the fight stage, #1: not by the fight game's rules"
        );
        assert_eq!(labels(0), (Some("Swat".to_owned()), None), "(attack, special) in the hall, #0: by the fight game's rules");
    }

    /// A sign names controls by action. The text gets the key the prompt
    /// binds to that action, and `?` for an action the prompt lacks or that
    /// nothing binds.
    #[test]
    fn a_legend_names_each_action_by_the_control_bound_to_it() {
        let entry = |action: &str, slot: ControlSlot, binding: Option<&str>| PromptEntry {
            action: ActionId::new(action),
            slot,
            label: action.to_owned(),
            visual: None,
            control: binding.map(|label| ambition_input::NamedControl {
                label: label.to_owned(),
                glyph: None,
                control: ambition_input::PhysicalControl::Other(label.to_owned()),
            }),
            ready: true,
        };
        let prompt = ControlPrompt {
            context: ControlContextKind::Gameplay,
            entries: vec![
                entry("jump", ControlSlot::Jump, Some("Z")),
                entry("transform", ControlSlot::Utility, Some("D")),
                entry("spin_dash", ControlSlot::Attack, None),
            ],
            menu_confirm: None,
        };
        assert_eq!(
            prompt.fill_legend(
                "START {action:jump}: JUMP  {action:transform}: SUPER  \
                 {action:spin_dash}: REV  {action:fly}: FLY  {not an action}"
            ),
            "START Z: JUMP  D: SUPER  ?: REV  ?: FLY  {not an action}",
        );
    }

    /// A worn row's technique names its slot, and a change of the worn set
    /// alone (no action-set change) re-derives the label, including the first
    /// row, which adds the component.
    #[test]
    fn a_worn_technique_names_its_slot_in_the_prompt() {
        use ambition_characters::equipment::{EquipmentGrant, EquipmentRow, WornEquipment};
        use ambition_entity_catalog::action_scheme::{ActionGate, ActionId, ActionSpec};

        fn relabel(label: &str) -> EquipmentRow {
            EquipmentRow {
                id: label.to_owned(),
                grants: vec![EquipmentGrant::Technique(ActionSpec {
                    id: ActionId::new("run"),
                    slot: ControlSlot::Modifier,
                    display_name: Some(label.to_owned()),
                    visual: None,
                    gate: ActionGate::Technique("run".to_owned()),
                })],
                ..Default::default()
            }
        }
        let modifier = |app: &App| {
            app.world()
                .resource::<ControlPrompt>()
                .label_for(ControlSlot::Modifier)
                .map(str::to_owned)
        };

        let mut app = app();
        let body = app
            .world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, authorities(true, None)))
            .id();
        app.update();
        assert_eq!(modifier(&app), None);

        app.world_mut()
            .entity_mut(body)
            .insert(WornEquipment::new(vec![relabel("Run")]));
        app.update();
        assert_eq!(
            modifier(&app).as_deref(),
            Some("Run"),
            "the first worn row added the component, and the prompt did not see it"
        );

        app.world_mut()
            .get_mut::<WornEquipment>(body)
            .unwrap()
            .equip(relabel("Run / Spark"));
        app.update();
        assert_eq!(
            modifier(&app).as_deref(),
            Some("Run / Spark"),
            "the worn set changed and nothing else did, and the prompt kept the old label"
        );

        app.world_mut().entity_mut(body).remove::<WornEquipment>();
        app.update();
        assert_eq!(
            modifier(&app),
            None,
            "a removal reports no change, and the prompt kept the worn label"
        );
    }

    /// Gate 4: the VISIBLE slot and the EXECUTABLE behavior
    /// cannot disagree for one frame across a kit swap. The real gameplay gate
    /// (`gate_body_control`) and the real prompt (`rebuild_control_prompt`)
    /// both re-derive from the body's IMMEDIATE `ActionSet` each tick via the
    /// shared `derive_action_scheme`, so on the very tick the kit changes, the
    /// button's presence and whether the verb fires flip TOGETHER — there is no
    /// one-tick-lagged cache between them.
    #[test]
    fn a_same_tick_kit_swap_cannot_drift_the_prompt_from_the_gate() {
        use ambition_characters::action_scheme::ResolvedTechniqueEdges;
        use ambition_characters::actor::CharacterForm;
        use ambition_characters::actor::character_catalog::CharacterCatalog;
        use ambition_characters::actor::control::ActorControlFrame;
        use ambition_characters::brain::{MeleeActionSpec, SwipeSpec};
        use ambition_characters::control::ActorControl;

        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin);
        app.init_state::<GameMode>();
        app.init_resource::<ControlPrompt>();
        app.insert_resource(CharacterCatalog::empty());
        // Run the REAL gate and the REAL prompt in one tick, gate first (the
        // order gameplay uses); both read the same immediate ActionSet.
        app.add_systems(
            Update,
            (
                ambition_platformer2d_actor::control::gate_body_control,
                rebuild_control_prompt,
            )
                .chain(),
        );

        // Kit A: a striker (has melee). Pressing melee. A kit is the ActionSet AND
        // the moveset built from it — the Attack slot is the moveset's `attack`
        // verb, which `build_actor_moveset` folds from the melee spec.
        let mut kit_a = ActionSet::default();
        kit_a.melee = Some(MeleeActionSpec::Swipe(SwipeSpec::STRIKER_DEFAULT));
        let kit_a_moves = ActorMoveset(
            ambition_characters::moveset_prefabs::build_actor_moveset(
                None,
                kit_a.melee.as_ref(),
                None,
                None,
            )
            .expect("a melee kit builds a moveset"),
        );
        let mut frame = ActorControlFrame::neutral();
        frame.set_melee_pressed(true);
        let body = app
            .world_mut()
            .spawn((
                PlayerEntity,
                PrimaryPlayer,
                CharacterForm::new("hero"),
                BodyAbilities::new(AbilitySet::sandbox_all()),
                kit_a,
                kit_a_moves,
                ResolvedTechniqueEdges::default(),
                ActorControl(frame),
            ))
            .id();
        app.insert_resource(ControlledSubject(Some(body)));
        app.update();

        // Same tick, kit A: the button SHOWS Attack AND the gate KEPT melee.
        let shows_attack = |app: &App| {
            app.world()
                .resource::<ControlPrompt>()
                .label_for(ControlSlot::Attack)
                .is_some()
        };
        let fires_melee = |app: &App| {
            app.world()
                .get::<ActorControl>(body)
                .unwrap()
                .0
                .melee_pressed()
        };
        assert!(shows_attack(&app), "striker kit advertises Attack");
        assert!(fires_melee(&app), "striker kit keeps the melee verb");
        assert_eq!(
            shows_attack(&app),
            fires_melee(&app),
            "kit A: prompt and gate agree"
        );

        // SWAP to a peaceful kit in-place (what apply_worn_character_gameplay does
        // on a kit change), and re-press melee for the new tick.
        {
            let mut set = app.world_mut().get_mut::<ActionSet>(body).unwrap();
            *set = ActionSet::peaceful();
        }
        // A peaceful kit builds no moveset at all.
        app.world_mut().entity_mut(body).remove::<ActorMoveset>();
        app.world_mut()
            .get_mut::<ActorControl>(body)
            .unwrap()
            .0
            .set_melee_pressed(true);
        app.update();

        // The SAME tick as the swap: the button DROPS Attack AND the gate STRIPS
        // melee — they flipped together, no one-frame disagreement.
        assert!(!shows_attack(&app), "peaceful kit hides Attack");
        assert!(!fires_melee(&app), "peaceful kit strips the melee verb");
        assert_eq!(
            shows_attack(&app),
            fires_melee(&app),
            "kit B (same tick as swap): prompt and gate still agree — no drift"
        );
    }

    /// A removed cue resource must refresh the verb on an otherwise-quiet
    /// frame. `is_changed()` on an `Option<Res<T>>` says nothing at all about
    /// a `Some -> None` transition, so before the presence bits joined the
    /// cache key this frame was skipped and the prompt kept the dead cue's
    /// verb.
    #[test]
    fn a_removed_cue_resource_refreshes_the_menu_verb() {
        use ambition_input::InputContextId;
        let mut app = app();
        app.init_resource::<ActiveUiCues>();
        app.world_mut()
            .resource_mut::<ActiveUiCues>()
            .declare(UiCue {
                context: InputContextId("app.inventory"),
                priority: 150,
                submit_label: "Equip".to_owned(),
            });
        app.world_mut()
            .resource_mut::<NextState<GameMode>>()
            .set(GameMode::Paused);
        app.update();
        // A settle frame, so the mode transition's own change signal is spent.
        app.update();
        assert_eq!(
            app.world()
                .resource::<ControlPrompt>()
                .menu_confirm
                .as_deref(),
            Some("Equip")
        );

        // The ONLY event: the cue resource disappears. No mode change, no
        // subject, no authority edit.
        app.world_mut().remove_resource::<ActiveUiCues>();
        app.update();
        assert_eq!(
            app.world()
                .resource::<ControlPrompt>()
                .menu_confirm
                .as_deref(),
            Some("Select"),
            "the dead cue's verb is not served from the cache"
        );
    }

    /// The inverse transition: a cue resource INSERTED on a quiet menu frame
    /// takes effect immediately.
    #[test]
    fn an_inserted_cue_resource_updates_the_menu_verb() {
        use ambition_input::InputContextId;
        let mut app = app();
        app.world_mut()
            .resource_mut::<NextState<GameMode>>()
            .set(GameMode::Paused);
        app.update();
        app.update();
        assert_eq!(
            app.world()
                .resource::<ControlPrompt>()
                .menu_confirm
                .as_deref(),
            Some("Select"),
            "no cue resource -> the generic verb"
        );

        app.init_resource::<ActiveUiCues>();
        app.world_mut()
            .resource_mut::<ActiveUiCues>()
            .declare(UiCue {
                context: InputContextId("app.inventory"),
                priority: 150,
                submit_label: "Equip".to_owned(),
            });
        app.update();
        assert_eq!(
            app.world()
                .resource::<ControlPrompt>()
                .menu_confirm
                .as_deref(),
            Some("Equip"),
            "the fresh cue is picked up the frame it appears"
        );
    }

    /// Removing `SeatInputContexts` hands the prompt back to the sim. While
    /// a frontend context owns the prompt the rebuild yields; when the resource
    /// is REMOVED (host teardown — a transition no change detection reports),
    /// the next frame must re-derive the gameplay scheme rather than serve the
    /// pre-yield cache key.
    #[test]
    fn a_removed_input_context_hands_the_prompt_back_to_the_sim() {
        use ambition_input::participant::{ContextClaim, context_priority};
        use ambition_input::{
            InputParticipant, LAUNCHER_CONTEXT, ParticipantContexts, SeatInputContexts,
            resolve_active_input_context,
        };
        use bevy::ecs::system::RunSystemOnce;

        let mut app = app();
        let body = app
            .world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, authorities(true, Some("swat"))))
            .id();
        app.world_mut().resource_mut::<ControlledSubject>().0 = Some(body);
        app.update();
        assert_eq!(
            app.world().resource::<ControlPrompt>().context,
            ControlContextKind::Gameplay,
            "baseline: the sim owns the prompt"
        );

        // A launcher context takes ownership; the frontend provider (simulated
        // by a direct write) puts its own prompt up, and the sim-side rebuild
        // yields on these frames.
        app.init_resource::<SeatInputContexts>();
        let mut contexts = ParticipantContexts::default();
        contexts.declare(ContextClaim::capturing(
            LAUNCHER_CONTEXT,
            context_priority::LAUNCHER,
        ));
        app.world_mut()
            .spawn((InputParticipant::primary(), contexts));
        app.world_mut()
            .run_system_once(resolve_active_input_context)
            .expect("the resolver runs");
        {
            let mut prompt = app.world_mut().resource_mut::<ControlPrompt>();
            prompt.context = ControlContextKind::Menu;
            prompt.entries = Vec::new();
            prompt.menu_confirm = Some("Play".to_owned());
        }
        app.update();
        assert_eq!(
            app.world()
                .resource::<ControlPrompt>()
                .menu_confirm
                .as_deref(),
            Some("Play"),
            "the frontend's prompt survives while it owns input"
        );

        // The ONLY event: the context resource disappears. Subject and
        // authorities untouched since the baseline frame.
        app.world_mut().remove_resource::<SeatInputContexts>();
        app.update();
        let prompt = app.world().resource::<ControlPrompt>();
        assert_eq!(
            prompt.context,
            ControlContextKind::Gameplay,
            "the sim re-derives the frame ownership returns"
        );
        assert_eq!(prompt.label_for(ControlSlot::Attack), Some("Swat"));
    }
}
