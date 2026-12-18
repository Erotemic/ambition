//! Deterministic runtime brain-switching authority for catalog-backed NPCs.
//!
//! [`BrainCommand`] routes by live identity ([`LiveBodyId`]: the stable
//! [`SimId`] in its live room) and applies through one reducer,
//! which rebuilds the live [`Brain`] and updates [`BrainBinding`] atomically.
//! Rebuilds use authored home context. A body under mount CONTROL (the mount's
//! claim, not merely a ride) records the source only, because its live brain is
//! the mount's; a carried rider and a possessed body keep their own policy and
//! switch live. Provocation remains a separate disposition authority.

use ambition_characters::actor::character_catalog::{qualify_preset_like, BrainPresetId, CharacterCatalog};
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_characters::control::brain_binding::AuthoredBrainContext;
use ambition_characters::control::brain_binding::BrainBinding;
use ambition_characters::control::brain_binding::BrainBuildContext;
use ambition_characters::brain::Brain;
use ambition_combat::actor_tuning::ActorConfig;
use ambition_combat::components::{ActorAggression, ActorDisposition};
use ambition_platformer2d_shared_tangle::lifecycle::{
    live_room_of, InRoomInstance, LiveBodyId, LiveRoomInstance,
};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

/// A deterministic request to change an actor's selected autonomous brain, routed
/// by live identity. Cleared on snapshot restore (like every sim command
/// channel), so a command never double-applies across a rewind; replaying the
/// same inputs re-issues it. Applied by [`apply_brain_commands`].
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct BrainCommand {
    /// The actor whose brain changes: its stable id in its live room, so a
    /// second instance of its room is not changed with it.
    pub target: LiveBodyId,
    pub kind: BrainCommandKind,
}

/// What a [`BrainCommand`] does to the target's brain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrainCommandKind {
    /// Switch to an explicit preset: `selection = Override(preset)` and the live
    /// `Brain` is rebuilt fresh from that preset.
    UsePreset(BrainPresetId),
    /// Return to the character default: `selection = Default` and the live `Brain`
    /// is rebuilt fresh from the binding's `default_preset`. Always a FRESH default
    /// brain — no hidden suspended brain instance is resumed.
    RestoreDefault,
}

impl BrainCommand {
    pub fn use_preset(target: LiveBodyId, preset: impl Into<BrainPresetId>) -> Self {
        Self {
            target,
            kind: BrainCommandKind::UsePreset(preset.into()),
        }
    }

    pub fn restore_default(target: LiveBodyId) -> Self {
        Self {
            target,
            kind: BrainCommandKind::RestoreDefault,
        }
    }
}

/// A compound release from provocation — the "you are free" gameplay
/// operation (the inverse of a `<<challenge>>`). It invokes TWO distinct
/// authorities together but atomically from the operation's perspective:
///
/// 1. Disposition authority — pacify the actor (peaceful disposition, passive
///    aggression, grudge/target cleared) so it stops fighting and does not
///    re-aggro on sight.
/// 2. Source authority — restore the catalog-default autonomous source and its
///    complete peaceful config, by emitting a [`BrainCommand::restore_default`]
///    that [`apply_brain_commands`] (ordered after) applies through the one
///    brain-selection seam.
///
/// This keeps the two authorities distinct (a bare [`BrainCommandKind::RestoreDefault`]
/// never touches disposition), while giving "you are free" one deterministic,
/// rollback-safe command. Cleared on snapshot restore like every command channel.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct ReleaseProvocation {
    /// The actor being freed, by live identity.
    pub target: LiveBodyId,
}

impl ReleaseProvocation {
    pub fn new(target: LiveBodyId) -> Self {
        Self { target }
    }
}

/// Resolve a command's target catalog preset from the binding, or `None` (with a
/// warning) when it cannot be resolved. `RestoreDefault` needs a catalog default
/// preset — a source with none (a boss binding) rejects the command rather than
/// falling back to anything.
fn resolve_command_preset(
    sim_id: &SimId,
    binding: &BrainBinding,
    kind: &BrainCommandKind,
    // The provider of the body's character, for a binding whose default is
    // not a preset (the character's own policy) and so names no namespace.
    provider: Option<&str>,
) -> Option<BrainPresetId> {
    match kind {
        // Qualify a (possibly raw) command preset into the actor's namespace — the
        // same one its default preset lives in, else its character's provider —
        // so authoring can use raw local names while the assembled catalog keys
        // presets by `provider::name`.
        BrainCommandKind::UsePreset(preset) => Some(BrainPresetId::new(match binding.default_preset.preset() {
            Some(default) => qualify_preset_like(default.as_str(), preset.as_str()),
            None => ambition_characters::actor::character_catalog::declarations::qualify_in_provider(
                provider.unwrap_or_default(),
                preset.as_str(),
            ),
        })),
        BrainCommandKind::RestoreDefault => match &binding.default_preset {
            ambition_characters::control::brain_binding::AutonomousDefault::Preset(default) => {
                Some(default.clone())
            }
            // NOT A PRESET AND NOT A FAILURE. A character whose default is
            // its own authored `BrainProfile` is restored by the profile road in
            // `apply_brain_selection`, which has the body this lowering needs;
            // this function only answers the preset question, so it says *not
            // mine* rather than warning about a preset nobody named.
            ambition_characters::control::brain_binding::AutonomousDefault::CharacterProfile => {
                None
            }
            ambition_characters::control::brain_binding::AutonomousDefault::None => {
                warn!(
                    target: "crate::body::brain_command",
                    "BrainCommand RestoreDefault for {}: binding has no autonomous default \
                     (not a catalog-backed actor); command rejected",
                    sim_id.as_str(),
                );
                None
            }
        },
    }
}

/// The single authoritative catalog-brain selection: rebuild the live `Brain`
/// from the resolved preset and update the binding so the two agree. Returns
/// `false` (leaving both unchanged) when the preset is unknown — never a silent
/// fall back to the default or StandStill.
///
/// Both `UsePreset` and `RestoreDefault` rebuild using the actor's AUTHORED build
/// context, so a refreshed/restored patrol brain recenters on its authored home.
/// This is the shared helper the command reducer and (in spirit) any other
/// autonomous-selection site route through, so a preset resolves identically
/// wherever it is applied.
#[allow(clippy::too_many_arguments)]
fn apply_brain_selection(
    catalog: &CharacterCatalog,
    sim_id: &SimId,
    brain: &mut Brain,
    binding: &mut BrainBinding,
    ctx: &BrainBuildContext,
    kind: &BrainCommandKind,
    // The body, for a default that is the character's own `BrainProfile`:
    // §4.7 pairs a policy's normalized effort with the body's own top speed, so
    // the lowering cannot happen without one.
    profile_body: Option<(&ActorConfig, &ambition_combat::components::ActorIdentity)>,
    // The character's own policy, resolved by IDENTITY — see
    // `character_autonomous_profile`. `None` only
    // where no cast can answer, and then the body's current policy stands in.
    character_profile: Option<ambition_characters::brain::BrainProfile>,
    abilities: ambition_platformer2d_core::AbilitySet,
    provider: Option<&str>,
) -> bool {
    // RESTORING A CHARACTER'S OWN POLICY IS NOT A PRESET LOOKUP.
    //
    // The lowering is the same one the spawn road and the rewind road use, and
    // it lowers against the body's own config, so all three agree by
    // construction rather than by three matching implementations.
    if matches!(kind, BrainCommandKind::RestoreDefault)
        && matches!(
            binding.default_preset,
            ambition_characters::control::brain_binding::AutonomousDefault::CharacterProfile
        )
    {
        let Some((config, identity)) = profile_body else {
            warn!(
                target: "crate::body::brain_command",
                "BrainCommand RestoreDefault for {}: its character's own policy is the                  default, but the body carries no ActorConfig to lower it against;                  command rejected",
                sim_id.as_str(),
            );
            return false;
        };
        // THE POLICY COMES FROM THE CHARACTER, NOT FROM THE BODY'S CURRENT
        // ONE. This lowered the body's `ActorPolicy` directly, and provocation
        // WRITES that — so "you are free" rebuilt the provoked mind and
        // then labelled the binding `CharacterProfile`. The body kept hunting
        // you while every piece of state agreed it had been released.
        //
        // Reject, loudly, like every other unresolvable command.
        let Some(profile) = character_profile else {
            warn!(
                target: "crate::body::brain_command",
                "BrainCommand RestoreDefault for {}: its binding says the CHARACTER \
                 owns the default policy, and the character could not be resolved \
                 (no CharacterForm, or no prepared cast containing it, or it \
                 authors no autonomous_profile); command rejected",
                sim_id.as_str(),
            );
            return false;
        };
        *brain =
            brain_from_profile(config, identity, profile, abilities);
        binding.restore_default();
        return true;
    }
    let Some(resolved_preset) = resolve_command_preset(sim_id, binding, kind, provider) else {
        return false;
    };
    let Some(new_brain) = ambition_platformer2d_actor_spawn::brain_builders::catalog::build_brain_from_preset(&(catalog), resolved_preset.as_str(), ctx) else {
        warn!(
            target: "crate::body::brain_command",
            "BrainCommand for {}: unknown brain preset `{}` (not in brain_presets); command rejected",
            sim_id.as_str(),
            resolved_preset,
        );
        return false;
    };
    *brain = new_brain;
    match kind {
        // Store the QUALIFIED name so a later snapshot/reconcile resolves it.
        BrainCommandKind::UsePreset(_) => binding.use_preset(resolved_preset),
        BrainCommandKind::RestoreDefault => binding.restore_default(),
    }
    true
}

/// Drain [`BrainCommand`]s and apply them to catalog-backed NPCs. The single
/// authoritative writer of a runtime autonomous-brain switch.
///
/// Deterministic: commands are grouped by target in a `BTreeMap` (canonical
/// order) and applied in arrival order; each command mutates exactly the one
/// entity whose live identity matches (its `SimId` in its live room), so ECS
/// iteration order is irrelevant, and a second instance of one room is not
/// reached through the first. A MOUNTED
/// actor is skipped — the mount displaced its policy, so its live brain is not
/// its autonomous selection and overwriting it would corrupt control. A POSSESSED
/// actor is NOT skipped: nothing displaced its policy.
pub fn apply_brain_commands(
    catalog: Res<CharacterCatalog>,
    // The cast, for a body whose autonomous default is its own character's
    // policy: that policy is recovered by identity, never from the mutable
    // `ActorPolicy` a provocation has overwritten. `Option`
    // because compositions that register no cast are ordinary.
    prepared: ambition_characters::prepared::SessionCast,
    mut commands_in: ReplayMessageReader<BrainCommand>,
    mut actors: Query<(
        Entity,
        &SimId,
        (Option<&InRoomInstance>, Option<&LiveRoomInstance>),
        &mut Brain,
        &mut BrainBinding,
        Option<&AuthoredBrainContext>,
        Option<&ActorConfig>,
        // The policy a switch replaces; see `apply_catalog_mode`.
        Option<&mut ambition_combat::actor_tuning::ActorPolicy>,
        Option<&ambition_combat::components::ActorIdentity>,
        // Who is MASKING this body's own policy, if anyone — see the arm below.
        Option<&ambition_platformer2d_shared_tangle::temporary_control::ControlClaims>,
        // The body's own verbs, for a default that is the character's
        // authored policy — the lowering asks what this body can actually do.
        Option<&ambition_platformer2d_core::BodyAbilities>,
        // Which character this body IS — the gameplay identity its durable
        // autonomous policy is recovered through.
        Option<&ambition_characters::actor::CharacterForm>,
    )>,
) {
    let mut by_id: BTreeMap<&LiveBodyId, Vec<&BrainCommandKind>> = BTreeMap::new();
    for cmd in commands_in.read() {
        by_id.entry(&cmd.target).or_default().push(&cmd.kind);
    }
    if by_id.is_empty() {
        return;
    }
    for (
        _entity,
        sim_id,
        (stamp, root),
        mut brain,
        mut binding,
        authored,
        config,
        policy,
        identity,
        claims,
        body_abilities,
        worn,
    ) in &mut actors
    {
        let Some(kinds) = by_id
            .iter()
            .find(|(target, _)| target.is(sim_id, stamp, root))
            .map(|(_, kinds)| kinds)
        else {
            continue;
        };
        let abilities = body_abilities
            .map(|abilities| abilities.abilities)
            .unwrap_or_default();
        // The durable answer to "what does this character normally do", resolved
        // once per body. `None` where no cast can answer; the lowering then
        // falls back to the body's current policy, which is the fixture road.
        let character_profile = prepared.get().zip(worn).and_then(|(registry, worn)| {
            character_autonomous_profile(registry, worn)
        });
        let provider = prepared
            .get()
            .zip(worn)
            .and_then(|(registry, worn)| registry.get(worn.id()))
            .map(|definition| definition.provider.as_str());

        // Under MOUNT CONTROL the live `Brain` is the mount's swapped-in one, not
        // the autonomous selection — so a switch updates only the SOURCE, and is
        // never silently lost.
        //
        // ⛔ MOUNT CONTROL IS THE MOUNT'S CLAIM, NOT THE `Mounted` MARKER. The
        // mount files its claim only when it swapped a brain in (a
        // `MountedBrainCache`); a CARRIED rider keeps driving itself from the
        // saddle, so its live brain IS its autonomous selection. Keyed on
        // `Mounted`, a command to a carried rider moved the binding and left the
        // live mind and `brain_profile` on the old policy — two answers to "what
        // does this body do" — and a dismount never reconciles them.
        // ⚠ Nothing resumes the recorded source when a mount-controlled ride
        // ends (a mount death rebuilds a solo brain from config); no production
        // road constructs a `MountedBrainCache` yet. Mount control stays a
        // planned capability (Q76), so the arm is kept for that composition;
        // the resume on dismount is queue row MOUNT-RIDER-CUSTOMER.
        //
        // A possessed body keeps its own brain now: the switch applies LIVE below, the human's
        // input still drives the body through its seat, and the release resumes the switched policy
        // because it was never displaced. The `restore_brain` re-derivation that made a provoke →
        // possess → release-provocation → release sequence resume the PROVOKED mind cannot exist,
        // because there is no cached mind.
        if claims.is_some_and(|claims| {
            claims.holds(ambition_platformer2d_shared_tangle::temporary_control::ControlClaimant::Mount)
        }) {
            let mut changed = false;
            for kind in kinds {
                changed |= update_source_only(&catalog, sim_id, &mut binding, kind, provider);
            }
            // the return value is the "did anything actually change" signal the
            // resume-brain refresh consumed; nothing consumes it on this arm.
            let _ = changed;
            continue;
        }

        // Rebuild around the AUTHORED home. The binding and this context are
        // built as one pair (`resolve_npc_brain`), so a body carrying the
        // binding alone is a broken composition — and rebuilding around
        // wherever it happens to stand would silently move its home.
        let Some(authored) = authored else {
            warn!(
                target: "crate::body::brain_command",
                "BrainCommand for {}: the body has a brain binding but no authored \
                 home to rebuild around; command rejected",
                sim_id.as_str(),
            );
            continue;
        };
        let ctx = authored.build_context();

        let mut changed = false;
        for kind in kinds {
            changed |= apply_brain_selection(
                &catalog,
                sim_id,
                &mut brain,
                &mut binding,
                &ctx,
                kind,
                config.zip(identity),
                character_profile,
                abilities,
                provider,
            );
        }
        if changed {
            apply_catalog_mode(policy, character_profile);
        }
    }
}

/// Restore the peaceful MIND after a live autonomous switch (`UsePreset` /
/// `RestoreDefault`): the policy value a provocation replaced. Nothing else: provocation changes who is deciding and
/// no body fact, so tuning and capabilities are exactly as construction built
/// them and a re-derivation here could only overwrite them (it did — see
/// [`peaceful_config`](crate::body::autonomous_reconcile::peaceful_config)).
fn apply_catalog_mode(
    policy: Option<Mut<ambition_combat::actor_tuning::ActorPolicy>>,
    // See the `Some` arm below: a character that states its own policy is
    // restored to THAT policy, not to the generic peaceful one.
    character_profile: Option<ambition_characters::brain::BrainProfile>,
) {
    let Some(mut policy) = policy else {
        return;
    };
    if let Some(profile) = character_profile {
        policy.0 = profile;
        return;
    }
    let peaceful = crate::body::autonomous_reconcile::peaceful_config();
    policy.0 = peaceful.brain_profile;
    // THE REPERTOIRE IS NOT RESTORED HERE, because nothing took it away. What a
    // body can do is the projection of its identity, its worn equipment and its
    // hand, and neither a provocation nor a catalog switch moves any of them.
    // This used to write the identity baseline over the live set, which dropped
    // a granted verb and whatever the body was holding.
}

/// Drain [`ReleaseProvocation`]s ("you are free"): pacify each target (the
/// disposition authority) and emit a [`BrainCommand::restore_default`] so
/// [`apply_brain_commands`] restores its catalog-default source + peaceful mind
/// (the source authority). Ordered BEFORE `apply_brain_commands` so the
/// emitted command applies the same frame.
///
/// Pacifying resets the aggression to fully passive (no grudge, no target, no
/// accumulated strikes) and the disposition to peaceful, so a freed actor stops
/// fighting immediately and does not re-aggro on sight — the deliberate "you are
/// free" semantic, distinct from the target-liveness stand-down (which keeps the
/// aggression mode so a duelist re-engages when a foe reappears).
pub fn apply_release_provocations(
    mut releases: ReplayMessageReader<ReleaseProvocation>,
    mut brain_commands: MessageWriter<BrainCommand>,
    mut provocations: MessageWriter<ambition_persistence::npc_provocation::NpcProvocationChanged>,
    mut actors: Query<(
        &SimId,
        (Option<&InRoomInstance>, Option<&LiveRoomInstance>),
        &mut ActorDisposition,
        &mut ActorAggression,
        Option<&ambition_combat::components::ActorIdentity>,
        Option<&ambition_combat::components::ActorInteraction>,
    )>,
) {
    let targets: BTreeSet<LiveBodyId> = releases.read().map(|r| r.target.clone()).collect();
    if targets.is_empty() {
        return;
    }
    for (sim_id, (stamp, root), mut disposition, mut aggression, identity, interaction) in &mut actors {
        let target = LiveBodyId::new(sim_id.clone(), live_room_of(stamp, root));
        if !targets.contains(&target) {
            continue;
        }
        // Durable authority: a freed person stays freed across a room replay,
        // which rebuilds them from the save's provocation fact.
        if let (Some(identity), Some(_)) = (identity, interaction) {
            provocations.write(ambition_persistence::npc_provocation::NpcProvocationChanged {
                id: identity.id.clone(),
                provoked: false,
                room: live_room_of(stamp, root).map(|room| room.ordinal()),
            });
        }
        // Disposition authority: pacify.
        *aggression = ActorAggression::passive();
        *disposition = ActorDisposition::Peaceful;
        // Source authority: restore the catalog-default autonomous mode.
        brain_commands.write(BrainCommand::restore_default(target));
    }
}

/// Update only the autonomous SOURCE of a binding (no live-`Brain` rebuild), for a
/// command that arrives while the body is under temporary control. Returns whether
/// the preset resolved (an unknown preset is rejected, never silently applied).
fn update_source_only(
    catalog: &CharacterCatalog,
    sim_id: &SimId,
    binding: &mut BrainBinding,
    kind: &BrainCommandKind,
    provider: Option<&str>,
) -> bool {
    // A CHARACTER-FIRST DEFAULT HAS NO PRESET TO VALIDATE, AND THAT IS NOT
    // A REJECTION.
    //
    // `resolve_command_preset` answers *not mine* for `CharacterProfile`, and
    // this read that `None` as *unresolvable* and left the binding untouched. So
    // a `RestoreDefault` arriving while the body was possessed or mounted was
    // silently dropped: provoke → possess → release-provocation → release
    // possession resumed the PROVOKED policy, because the release never reached
    // the source it was supposed to change. The lowering needs a body this
    // function does not have — but recording the source does not, and recording
    // the source is this function's entire job.
    if matches!(kind, BrainCommandKind::RestoreDefault)
        && matches!(
            binding.default_preset,
            ambition_characters::control::brain_binding::AutonomousDefault::CharacterProfile
        )
    {
        binding.restore_default();
        return true;
    }
    let Some(resolved) = resolve_command_preset(sim_id, binding, kind, provider) else {
        return false;
    };
    // Validate the preset resolves before recording it, so control never resumes
    // into an unknown brain.
    if ambition_platformer2d_actor_spawn::brain_builders::catalog::build_brain_from_preset(&(catalog), resolved.as_str(), &BrainBuildContext::at(0.0))
        .is_none()
    {
        warn!(
            target: "crate::body::brain_command",
            "BrainCommand for {} (under temporary control): unknown preset `{}`; source unchanged",
            sim_id.as_str(),
            resolved,
        );
        return false;
    }
    match kind {
        BrainCommandKind::UsePreset(_) => binding.use_preset(resolved),
        BrainCommandKind::RestoreDefault => binding.restore_default(),
    }
    true
}

/// Registers the [`BrainCommand`] + [`ReleaseProvocation`] channels and their
/// reducers. Runs in the gameplay effects window of the sim schedule.
pub struct BrainCommandPlugin;

impl Plugin for BrainCommandPlugin {
    fn build(&self, app: &mut App) {
        use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
        use bevy::prelude::IntoScheduleConfigs;

        app.add_message::<BrainCommand>();
        app.add_message::<ReleaseProvocation>();

        let sim = app.sim_schedule();
        app.add_systems(
            sim,
            (
                // Release runs first so the `BrainCommand` it emits is applied by
                // `apply_brain_commands` in the same frame.
                apply_release_provocations
                    .run_if(ambition_platformer2d_core::a_message_waits::<ReleaseProvocation>)
                    .before(apply_brain_commands),
                // A rally's end restores the authored mind through the same
                // command, applied the same frame.
                crate::body::rally_allies_to_the_fight
                    .after(crate::body::apply_actor_stimuli)
                    .before(apply_brain_commands),
                crate::body::social::observe_harm
                    .after(crate::body::apply_actor_stimuli)
                    .before(crate::body::rally_allies_to_the_fight),
                apply_brain_commands,
            )
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::GameplayEffects),
        );
    }
}

/// The character-authored autonomous policy, if the prepared cast provides one.
///
/// Character defaults come from the prepared character a body wears.
/// `ActorPolicy` is mutable live policy, so it must not restore a character
/// default after a temporary override such as provocation. A missing
/// character and one with no autonomous profile both leave policy to the
/// caller's fallback.
fn character_autonomous_profile(
    registry: &ambition_characters::prepared::PreparedCharacterRegistry,
    worn: &ambition_characters::actor::CharacterForm,
) -> Option<ambition_characters::brain::BrainProfile> {
    registry.get(worn.id())?.autonomous_profile
}

/// Lower a brain profile against this body's movement and ability configuration.
pub(crate) fn brain_from_profile(
    config: &ActorConfig,
    identity: &ambition_combat::components::ActorIdentity,
    profile: ambition_characters::brain::BrainProfile,
    abilities: ambition_platformer2d_core::AbilitySet,
) -> Brain {
    ambition_platformer2d_actor_spawn::brain_builders::enemy_default_brain(config, &profile, identity, abilities)
}

#[cfg(test)]
mod tests;
