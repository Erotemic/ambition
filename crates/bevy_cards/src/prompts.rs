//! Button prompts: the key or pad button beside a control's name.
//!
//! Alone, the plugin names its own [`TableBindings`] in words ("F · pad B").
//! A host that knows a player's device puts [`ControlPrompts`] on that
//! player's viewer instead: for each control, the name and the picture of
//! its key or button on that device ("Circle" and its picture on a
//! DualSense). A control that the host leaves out has no hint: on a touch
//! screen the button is its own prompt.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::input::TableBindings;
use crate::ui::{Control, KeyHint};
use crate::viewer::InView;

/// A control's key or button, as the host names it for the player's device.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prompt {
    /// Its name: shown when there is no picture, and while the picture loads.
    pub label: String,
    /// Its picture, shown in place of the name.
    pub image: Option<Handle<Image>>,
    /// It acts when held, and the hint says so.
    pub hold: bool,
}

/// The host's prompts for one viewer, by control (on the viewer's entity).
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct ControlPrompts(pub HashMap<Control, Prompt>);

/// The control a hint names.
#[derive(Component, Clone, Copy)]
pub(crate) struct HintFor(Control);

#[derive(Component)]
pub(crate) struct HintWords;

/// The picture in a hint. A host can add its own components to it, such as
/// a press animation.
#[derive(Component, Clone, Copy, Debug)]
pub struct HintPicture(pub Control);

/// A hint for `control` on `viewer`'s controls: its words, styled as
/// `words`, and a picture the height of a line of them.
pub(crate) fn hint(control: Control, viewer: InView, words: impl Bundle, size: f32) -> impl Bundle {
    (
        KeyHint,
        HintFor(control),
        viewer,
        Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(size * 0.3), ..default() },
        children![
            (HintWords, words),
            (HintPicture(control), ImageNode::default(), Node { height: Val::Px(size * 1.8), display: Display::None, ..default() }),
        ],
    )
}

/// The plugin's own hint: the first key and the first pad button that press
/// `control` ("F · pad B", "A · hold X").
pub fn default_words(control: Control, bindings: &TableBindings) -> String {
    let named = |pad: bool| {
        bindings.first(control, pad).map(|b| match (b.hold, pad) {
            (true, _) => format!("hold {}", b.press.words()),
            (false, true) => format!("pad {}", b.press.words()),
            (false, false) => b.press.words(),
        })
    };
    [named(false), named(true)].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// What a hint shows: its words, and its picture once it has loaded.
fn shown(control: Control, prompts: Option<&ControlPrompts>, bindings: &TableBindings, ready: impl Fn(&Handle<Image>) -> bool) -> (String, Option<Handle<Image>>) {
    let Some(prompts) = prompts else { return (default_words(control, bindings), None) };
    let Some(prompt) = prompts.0.get(&control) else { return (String::new(), None) };
    let picture = prompt.image.clone().filter(|image| ready(image));
    let words = match (prompt.hold, picture.is_some()) {
        (true, true) => "hold".to_owned(),
        (true, false) => format!("hold {}", prompt.label),
        (false, true) => String::new(),
        (false, false) => prompt.label.clone(),
    };
    (words, picture)
}

/// Fill each hint from its viewer's prompts, or from the bindings.
#[allow(clippy::type_complexity)]
pub(crate) fn draw_hints(
    viewers: Query<Option<&ControlPrompts>, With<crate::viewer::TableViewer>>,
    bindings: Res<TableBindings>,
    server: Option<Res<AssetServer>>,
    hints: Query<(&HintFor, &Children, &InView)>,
    mut words: Query<(&mut Text, &mut Node), (With<HintWords>, Without<HintPicture>)>,
    mut pictures: Query<(&mut ImageNode, &mut Node), (With<HintPicture>, Without<HintWords>)>,
) {
    // The renderer can release a loaded image's pixels, so ask the server.
    let ready = |image: &Handle<Image>| server.as_ref().is_some_and(|s| s.is_loaded_with_dependencies(image.id()));
    for (hint, children, in_view) in &hints {
        let Ok(prompts) = viewers.get(in_view.0) else { continue };
        let (want_words, want_picture) = shown(hint.0, prompts, &bindings, ready);
        for child in children {
            if let Ok((mut text, mut node)) = words.get_mut(*child) {
                let display = if want_words.is_empty() { Display::None } else { Display::Flex };
                if node.display != display {
                    node.display = display;
                }
                if text.0 != want_words {
                    text.0.clone_from(&want_words);
                }
            } else if let Ok((mut image, mut node)) = pictures.get_mut(*child) {
                let display = if want_picture.is_some() { Display::Flex } else { Display::None };
                if node.display != display {
                    node.display = display;
                }
                let handle = want_picture.clone().unwrap_or_default();
                if image.image != handle {
                    image.image = handle;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Alone, the plugin's hints name its bindings as they always read.
    #[test]
    fn the_plugin_names_its_own_bindings() {
        let bindings = TableBindings::default();
        let words = |c| default_words(c, &bindings);
        assert_eq!(words(Control::Fold), "F · pad B");
        assert_eq!(words(Control::CheckCall), "C · pad A");
        assert_eq!(words(Control::Raise), "R · pad Y");
        assert_eq!(words(Control::AllIn), "A · hold X");
        assert_eq!(words(Control::Face), "V · pad RT");
        assert_eq!(words(Control::Close), "Enter · pad A");
    }
}
