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
        // The analog trigger is the burst verb's other half.
        let action = if action == InputAction::BurstAnalog { InputAction::Burst } else { action };
        !action.is_game_verb() || self.verbs.as_ref().is_none_or(|verbs| verbs.contains(&action))
    }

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
    /// binds a verb the game does not speak: both are composition mistakes.
    fn declare_game_controls(&mut self, experience: &str, controls: GameControls) -> &mut Self;
}

impl DeclareGameControls for bevy::app::App {
    fn declare_game_controls(&mut self, experience: &str, controls: GameControls) -> &mut Self {
        let unspoken: Vec<_> = controls.unspoken_changes().collect();
        assert!(unspoken.is_empty(), "`{experience}` binds {unspoken:?}, which are not among its verbs");
        let mut catalog = self.world_mut().get_resource_or_init::<GameControlsCatalog>();
        let replaced = catalog.0.insert(experience.to_owned(), controls);
        assert!(replaced.is_none(), "`{experience}` declares its controls twice");
        self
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
        let quiet = recipe.clone().with_controls(GameControls::speaking([Action::Jump, Action::Attack]));
        let (map, table) = quiet.resolve();
        assert!(table.rows().iter().all(|row| row.action != Action::Special), "a row binds a word the game has not");
        assert!(map.get_buttonlike(&Action::Special).is_none_or(|controls| controls.is_empty()));
        for control in [PhysicalControl::Key(Key::KeyG), PhysicalControl::Key(Key::F13), PhysicalControl::Touch(Touch::Special)] {
            assert_eq!(table.action_for(InputProfile::Gameplay, &control), None, "{control:?}");
        }
        assert_eq!(table.action_for(InputProfile::Gameplay, &PhysicalControl::Key(Key::F14)), Some(Action::Jump));
        assert_eq!(table.action_for(InputProfile::Gameplay, &PhysicalControl::Key(Key::Enter)), Some(Action::Start), "pause is no game's verb");

        let west = OverrideControl::Button(Pad::West);
        let fighter = recipe.with_controls(
            GameControls::speaking([Action::Jump, Action::Attack, Action::Special])
                .with_changes([bind(InputProfile::Gameplay, west, Action::Special)]),
        );
        let (_, table) = fighter.resolve();
        assert_eq!(table.action_for(InputProfile::Gameplay, &PhysicalControl::Key(Key::F13)), Some(Action::Special));
        assert_eq!(table.action_for(InputProfile::Gameplay, &PhysicalControl::Button(Pad::West)), Some(Action::Special));
        assert_eq!(table.action_for(InputProfile::Gameplay, &PhysicalControl::Touch(Touch::Special)), Some(Action::Special));
    }

    #[test]
    fn an_undeclared_experience_has_the_whole_catalog() {
        let mut app = App::new();
        app.declare_game_controls("quiet", GameControls::speaking([Action::Jump]));
        let catalog = app.world().resource::<GameControlsCatalog>();
        assert!(!catalog.speak_for(Some("quiet")).speaks(Action::Special));
        assert!(catalog.speak_for(Some("other")).speaks(Action::Special));
        assert!(catalog.speak_for(None).speaks(Action::Special));
    }

    #[test]
    #[should_panic(expected = "not among its verbs")]
    fn a_change_that_binds_an_unspoken_verb_is_refused() {
        App::new().declare_game_controls("odd", GameControls::speaking([Action::Jump])
            .with_changes([bind(InputProfile::Gameplay, OverrideControl::Key(Key::KeyG), Action::Special)]));
    }
}
