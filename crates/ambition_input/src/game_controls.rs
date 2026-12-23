//! The controls of one game: the verbs it speaks, and the rows it places
//! itself.
//!
//! The installed catalog ([`BindingDefaults`]) offers a row for each verb the
//! engine can carry. It is an offer, not a default: a game names the verbs it
//! has, and a verb it does not name is not a word of that game. It has no
//! key, no pad button, no touch button, no prompt and no remap row there
//! (Jon, 2026-12-22: "special" is not part of Ambition's vocabulary).
//!
//! A game declares its controls once, by experience
//! ([`DeclareGameControls::declare_game_controls`]). The shell says which
//! game speaks ([`GameControlsCatalog::speak_for`]).

use std::collections::BTreeMap;

use bevy::prelude::{DetectChangesMut, Query, Res, ResMut, Resource};
use crate::{AxisBinding, Binding, BindingDefaults, BindingRecipe, InputAction, InputParticipant, ParticipantId};
use crate::touch_state::MobileTouchState;

/// One game's controls.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct GameControls {
    /// The verbs the game speaks. `None` for an app that is one game with its
    /// own catalog: the catalog is then the declaration.
    verbs: Option<Vec<InputAction>>,
    /// Rows the game places itself, over the catalog's.
    pub changes: Vec<Binding>,
    /// `None` keeps the catalog's axes; `Some` replaces them all.
    pub axes: Option<Vec<AxisBinding>>,
}

impl GameControls {
    /// A game that speaks `verbs`, on the catalog's rows for them. An action
    /// that is no game's verb (movement, the pause and menu buttons) is not
    /// named here.
    pub fn speaking(verbs: impl IntoIterator<Item = InputAction>) -> Self {
        Self { verbs: Some(verbs.into_iter().collect()), ..Self::default() }
    }

    /// The whole catalog with `changes` over it.
    pub fn whole_catalog(changes: impl IntoIterator<Item = Binding>) -> Self {
        Self { changes: changes.into_iter().collect(), ..Self::default() }
    }

    pub fn with_changes(mut self, changes: impl IntoIterator<Item = Binding>) -> Self {
        self.changes.extend(changes);
        self
    }

    pub fn with_axes(mut self, axes: impl IntoIterator<Item = AxisBinding>) -> Self {
        self.axes = Some(axes.into_iter().collect());
        self
    }

    /// Whether `action` is a word of this game.
    pub fn speaks(&self, action: InputAction) -> bool {
        !action.is_game_verb() || self.verbs.as_ref().is_none_or(|verbs| verbs.contains(&action))
    }

    /// The verbs the game names. Empty where the catalog is the declaration.
    pub fn verbs(&self) -> impl Iterator<Item = InputAction> + '_ { self.verbs.iter().flatten().copied() }

    /// The changes that bind a verb the game does not speak.
    fn unspoken_changes(&self) -> impl Iterator<Item = InputAction> + '_ {
        self.changes.iter().filter_map(|row| row.action).filter(|action| !self.speaks(*action))
    }
}

/// Each declared game's controls, by experience id.
#[derive(Resource, Clone, Debug, Default)]
pub struct GameControlsCatalog(BTreeMap<String, GameControls>);

impl GameControlsCatalog {
    pub fn get(&self, experience: &str) -> Option<&GameControls> { self.0.get(experience) }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &GameControls)> {
        self.0.iter().map(|(experience, controls)| (experience.as_str(), controls))
    }

    /// The controls while `experience` is on. An experience that declares none
    /// (a title, a launcher, an app that is one game) has the whole catalog.
    pub fn speak_for(&self, experience: Option<&str>) -> GameControls {
        experience.and_then(|experience| self.get(experience)).cloned().unwrap_or_default()
    }
}

/// Declare a game's controls where its experience is registered.
pub trait DeclareGameControls {
    /// Panics on a second declaration for `experience`, and on a change that
    /// binds a verb the game does not speak, and on two verbs with one button:
    /// each is a composition mistake.
    fn declare_game_controls(&mut self, experience: &str, controls: GameControls) -> &mut Self;
}

impl DeclareGameControls for bevy::app::App {
    fn declare_game_controls(&mut self, experience: &str, controls: GameControls) -> &mut Self {
        let unspoken: Vec<_> = controls.unspoken_changes().collect();
        assert!(unspoken.is_empty(), "`{experience}` binds {unspoken:?}, which are not among its verbs");
        let mut taken = BTreeMap::new();
        for verb in controls.verbs() {
            let Some(other) = verb.button().and_then(|button| taken.insert(button, verb)) else { continue };
            assert!(other == verb, "`{experience}` puts {other} and {verb} on one button");
        }
        let mut catalog = self.world_mut().get_resource_or_init::<GameControlsCatalog>();
        let replaced = catalog.0.insert(experience.to_owned(), controls);
        assert!(replaced.is_none(), "`{experience}` declares its controls twice");
        self
    }
}

/// What a participant presses, for a game that reads its verbs itself and has
/// no body to send a `ControlFrame` to (a rhythm game's lanes).
///
/// It reads each press in every context. A game with a menu over its play says
/// itself which of the two has the press; the menu reads
/// [`crate::MenuControlFrame`].
#[derive(bevy::ecs::system::SystemParam)]
pub struct VerbReader<'w, 's> {
    actions: Query<'w, 's, (&'static InputParticipant, &'static leafwing_input_manager::prelude::ActionState<InputAction>)>,
    bindings: Option<Res<'w, crate::SeatBindings>>,
    devices: Option<Res<'w, crate::SeatActiveDevices>>,
}

impl VerbReader<'_, '_> {
    fn of(&self, who: ParticipantId) -> Option<&leafwing_input_manager::prelude::ActionState<InputAction>> {
        self.actions.iter().find(|(participant, _)| participant.id == who).map(|(_, actions)| actions)
    }

    pub fn pressed(&self, who: ParticipantId, action: InputAction) -> bool {
        self.of(who).is_some_and(|actions| actions.pressed(&action))
    }

    pub fn just_pressed(&self, who: ParticipantId, action: InputAction) -> bool {
        self.of(who).is_some_and(|actions| actions.just_pressed(&action))
    }

    /// The name of the control that `action` is on, for the device in the
    /// participant's hands. Empty when nothing binds it.
    pub fn name(&self, who: ParticipantId, action: InputAction) -> String {
        let device = self.devices.as_ref().map_or_else(Default::default, |devices| devices.for_seat(who.slot()));
        self.bindings.as_ref()
            .and_then(|seats| seats.for_profile(who.slot(), crate::InputProfile::Gameplay).label_for(&action, device))
            .unwrap_or_default()
    }
}

/// Publish the controls of `experience` as the ones in force.
pub fn speak_the_controls_of(
    experience: Option<&str>,
    catalog: &GameControlsCatalog,
    active: &mut ResMut<GameControls>,
) {
    active.set_if_neq(catalog.speak_for(experience));
}

/// Give each participant the game's controls. The user's remaps are applied
/// over them.
pub fn apply_game_controls_to_recipes(
    active: Option<Res<GameControls>>,
    defaults: Option<Res<BindingDefaults>>,
    touch: Option<Res<MobileTouchState>>,
    mut recipes: Query<(&InputParticipant, &mut BindingRecipe)>,
) {
    let wanted = active.as_deref().cloned().unwrap_or_default();
    for (participant, mut recipe) in &mut recipes {
        let touch_enabled = touch.is_some() && participant.id == ParticipantId::PRIMARY;
        if recipe.touch != touch_enabled { recipe.touch = touch_enabled; }
        if recipe.controls != wanted { recipe.controls = wanted.clone(); }
        if let Some(defaults) = defaults.as_deref() {
            if recipe.defaults != *defaults { recipe.defaults = defaults.clone(); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DeclareGameControls as _, GameControls, GameControlsCatalog};
    use crate::{bind, BindingOverride, InputAction as Action, InputProfile, OverrideControl, PhysicalControl, PresetId};
    use crate::touch_state::TouchActionButton as Touch;
    use bevy::prelude::{App, GamepadButton as Pad, KeyCode as Key};

    /// A verb a game does not name has no control of any device there, and a
    /// remap the player made in another game does not bring it back.
    #[test]
    fn a_verb_a_game_does_not_speak_has_no_control_there() {
        let recipe = crate::fixture_catalog::recipe(PresetId::ArrowsZxc)
            .with_touch(true)
            .with_overrides(vec![BindingOverride::key("Special", Key::F13), BindingOverride::key("Jump", Key::F14)]);
        let quiet = recipe.clone().with_controls(GameControls::speaking([crate::verbs::JUMP, crate::verbs::ATTACK]));
        let (map, table) = quiet.resolve();
        assert!(table.rows().iter().all(|row| row.action != crate::verbs::SPECIAL), "a row binds a word the game has not");
        assert!(map.get_buttonlike(&crate::verbs::SPECIAL).is_none_or(|controls| controls.is_empty()));
        for control in [PhysicalControl::Key(Key::KeyG), PhysicalControl::Key(Key::F13), PhysicalControl::Touch(Touch::Special)] {
            assert_eq!(table.action_for(InputProfile::Gameplay, &control), None, "{control:?}");
        }
        assert_eq!(table.action_for(InputProfile::Gameplay, &PhysicalControl::Key(Key::F14)), Some(crate::verbs::JUMP));
        assert_eq!(table.action_for(InputProfile::Gameplay, &PhysicalControl::Key(Key::Enter)), Some(Action::Start), "pause is no game's verb");

        let west = OverrideControl::Button(Pad::West);
        let fighter = recipe.with_controls(
            GameControls::speaking([crate::verbs::JUMP, crate::verbs::ATTACK, crate::verbs::SPECIAL])
                .with_changes([bind(InputProfile::Gameplay, west, crate::verbs::SPECIAL)]),
        );
        let (_, table) = fighter.resolve();
        assert_eq!(table.action_for(InputProfile::Gameplay, &PhysicalControl::Key(Key::F13)), Some(crate::verbs::SPECIAL));
        assert_eq!(table.action_for(InputProfile::Gameplay, &PhysicalControl::Button(Pad::West)), Some(crate::verbs::SPECIAL));
        assert_eq!(table.action_for(InputProfile::Gameplay, &PhysicalControl::Touch(Touch::Special)), Some(crate::verbs::SPECIAL));
    }

    /// A verb the engine has never heard of is bound, remapped by its name and
    /// refused elsewhere, on the same terms as Jump.
    #[test]
    fn a_game_mints_a_verb_of_its_own() {
        const STRUM: Action = Action::verb("Strum", crate::ControlButton::game(0));
        let recipe = crate::fixture_catalog::recipe(PresetId::ArrowsZxc);
        let game = GameControls::speaking([STRUM])
            .with_changes([bind(InputProfile::Gameplay, OverrideControl::Key(Key::KeyG), STRUM)]);
        let row = |recipe: crate::BindingRecipe, key| {
            recipe.resolve().1.action_for(InputProfile::Gameplay, &PhysicalControl::Key(key))
        };
        assert_eq!(row(recipe.clone().with_controls(game.clone()), Key::KeyG), Some(STRUM));
        let remapped = recipe.with_overrides(vec![BindingOverride::key("Strum", Key::F13)]);
        assert_eq!(row(remapped.clone().with_controls(game), Key::F13), Some(STRUM));
        assert_eq!(row(remapped, Key::F13), None, "a game without the verb took its remap");
    }

    #[test]
    fn an_undeclared_experience_has_the_whole_catalog() {
        let mut app = App::new();
        app.declare_game_controls("quiet", GameControls::speaking([crate::verbs::JUMP]));
        let catalog = app.world().resource::<GameControlsCatalog>();
        assert!(!catalog.speak_for(Some("quiet")).speaks(crate::verbs::SPECIAL));
        assert!(catalog.speak_for(Some("other")).speaks(crate::verbs::SPECIAL));
        assert!(catalog.speak_for(None).speaks(crate::verbs::SPECIAL));
    }

    #[test]
    #[should_panic(expected = "on one button")]
    fn two_verbs_on_one_button_are_refused() {
        let clash = Action::verb("Strum", crate::ControlButton::JUMP);
        App::new().declare_game_controls("odd", GameControls::speaking([Action::Start, crate::verbs::JUMP, clash]));
    }

    #[test]
    #[should_panic(expected = "not among its verbs")]
    fn a_change_that_binds_an_unspoken_verb_is_refused() {
        App::new().declare_game_controls("odd", GameControls::speaking([crate::verbs::JUMP])
            .with_changes([bind(InputProfile::Gameplay, OverrideControl::Key(Key::KeyG), crate::verbs::SPECIAL)]));
    }
}
