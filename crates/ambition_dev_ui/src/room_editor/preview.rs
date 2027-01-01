//! Read a conversation in the game's own box, without the story.
//!
//! No Yarn runner is behind it. The author answers each condition, so every
//! branch can be read in any state of the save, and a command is named and not
//! run. The words are those of the panel, saved or not.
use super::content::{self, Document};
use super::*;
use ambition_platformer2d::sim_view::{DialogView, SlotDialogView};
use std::collections::VecDeque;

/// One line of a Yarn node. A number is the field of the document that has it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Row {
    Say(usize),
    Option(usize, Option<String>),
    If(String),
    ElseIf(String),
    Else,
    EndIf,
    Jump(usize),
    Stop,
    Command(String),
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Say(usize),
    Choices(Vec<(usize, Option<String>, Vec<Node>)>),
    /// Each condition and what follows it. `None` is the rest.
    If(Vec<(Option<String>, Vec<Node>)>),
    Jump(usize),
    Stop,
    Command(String),
}

/// What a line of the source that the panel does not edit means here.
pub(super) fn row_of(index: usize, text: &str) -> Row {
    let Some(inside) = text.strip_prefix("<<").and_then(|text| text.split(">>").next()) else { return Row::Say(index) };
    let inside = inside.trim();
    let (word, rest) = inside.split_once(char::is_whitespace).unwrap_or((inside, ""));
    match word {
        "if" => Row::If(rest.trim().to_owned()),
        "elseif" => Row::ElseIf(rest.trim().to_owned()),
        "else" => Row::Else,
        "endif" => Row::EndIf,
        "stop" => Row::Stop,
        _ => Row::Command(inside.to_owned()),
    }
}

/// The rows from `at` that stand at `indent` or deeper, up to the end of the branch.
fn block(rows: &[(usize, Row)], at: &mut usize, indent: usize) -> Vec<Node> {
    let mut out = Vec::new();
    while let Some((column, row)) = rows.get(*at).filter(|(column, _)| *column >= indent) {
        match row {
            Row::ElseIf(_) | Row::Else | Row::EndIf => break,
            Row::If(first) => {
                let mut branches = vec![];
                let mut condition = Some(first.clone());
                loop {
                    *at += 1;
                    branches.push((condition, block(rows, at, *column)));
                    condition = match rows.get(*at) {
                        Some((_, Row::ElseIf(next))) => Some(next.clone()),
                        Some((_, Row::Else)) => None,
                        Some((_, Row::EndIf)) => { *at += 1; break }
                        _ => break,
                    };
                }
                if branches.iter().all(|(condition, _)| condition.is_some()) { branches.push((None, Vec::new())); }
                out.push(Node::If(branches));
                continue;
            }
            Row::Option(..) => {
                let mut choices = vec![];
                while let Some((column, Row::Option(field, condition))) = rows.get(*at).filter(|(column, _)| *column >= indent) {
                    *at += 1;
                    choices.push((*field, condition.clone(), block(rows, at, column + 1)));
                }
                out.push(Node::Choices(choices));
                continue;
            }
            Row::Say(field) => out.push(Node::Say(*field)),
            Row::Jump(field) => out.push(Node::Jump(*field)),
            Row::Stop => out.push(Node::Stop),
            Row::Command(text) => out.push(Node::Command(text.clone())),
        }
        *at += 1;
    }
    out
}

#[derive(Default)]
pub(super) struct Preview {
    on: bool,
    left: VecDeque<Node>,
    line: Option<usize>,
    choices: Vec<(usize, Option<String>, Vec<Node>)>,
    branches: Vec<(Option<String>, Vec<Node>)>,
    /// The node that a jump goes to, until the panel has read it.
    waits: Option<String>,
    /// Commands that the game would run, and the preview does not.
    skipped: Vec<String>,
    speaker: String,
    clip: String,
}

impl Preview {
    fn begin(&mut self, doc: &Document) {
        let rows = doc.rows();
        let mut at = 0;
        let mut nodes = Vec::new();
        while at < rows.len() {
            nodes.extend(block(&rows, &mut at, 0));
            at += 1; // An `endif` with no `if` is not a reason to stop.
        }
        (self.on, self.waits, self.left) = (true, None, nodes.into());
        self.next(doc);
    }

    fn take(&mut self, body: Vec<Node>, doc: &Document) {
        for node in body.into_iter().rev() { self.left.push_front(node); }
        self.next(doc);
    }

    fn next(&mut self, doc: &Document) {
        self.line = None;
        self.choices.clear();
        self.branches.clear();
        while let Some(node) = self.left.pop_front() {
            match node {
                Node::Say(field) => {
                    self.line = Some(field);
                    if let Some(Node::Choices(_)) = self.left.front() {
                        let Some(Node::Choices(choices)) = self.left.pop_front() else { unreachable!() };
                        self.choices = choices;
                    }
                    return;
                }
                Node::Choices(choices) => { self.choices = choices; return }
                Node::If(branches) => { self.branches = branches; return }
                Node::Jump(field) => {
                    self.left.clear();
                    self.waits = Some(doc.draft(field).to_owned());
                    return;
                }
                Node::Stop => self.left.clear(),
                Node::Command(text) => {
                    let value = text.split('"').nth(1).unwrap_or_default().to_owned();
                    if text.starts_with("present_speaker") { (self.speaker, self.clip) = (value, String::new()); }
                    else if text.starts_with("portrait_clip") { self.clip = value; }
                    else { self.skipped.push(text); }
                }
            }
        }
    }

    fn view(&self, doc: &Document) -> DialogView {
        let (who, body) = self.line.map_or_else(Default::default, |field| doc.spoken(field));
        DialogView {
            active: true,
            input_owner: Some(ambition_platformer2d::input::InputOwner::Primary),
            dialogue_id: doc.source().1,
            speaker_character_id: self.speaker.clone(),
            portrait_clip: self.clip.clone(),
            conversation_label: who.clone(),
            speaker_label: who,
            body,
            option_labels: self.choices.iter().map(|(field, ..)| plain(doc.draft(*field))).collect(),
            ..default()
        }
    }
}

/// The words without Yarn's markup.
pub(super) fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find(']') else { break };
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out.trim().to_owned()
}

/// The button that starts a preview.
pub(super) fn start(ui: &mut egui::Ui, e: &mut RoomEditor) {
    let Some(doc) = e.content.as_ref().filter(|doc| doc.source().0 == "dialogue") else { return };
    if ui.button("Read it in the game").on_hover_text("Shows the lines in the dialogue box. Nothing of the story changes.").clicked() {
        e.preview = Preview {
            speaker: e.fields.as_ref().and_then(|view| view.rows.iter().find(|row| row.0 == "character_id")).map(|row| row.2.clone()).unwrap_or_default(),
            ..default()
        };
        e.preview.begin(doc);
    }
}

/// While a conversation is read, this bar under the box is all of the editor.
/// Returns whether it is.
pub(super) fn bar(context: &egui::Context, e: &mut RoomEditor) -> bool {
    if !e.preview.on { return false; }
    let key = e.content.as_ref().filter(|doc| doc.source().0 == "dialogue").map(|doc| doc.source().1);
    let Some(key) = key else {
        // The next node is on its way, or the document was closed.
        if e.reading.is_none() { e.preview = default(); }
        return e.preview.on;
    };
    let mut follow = None;
    egui::Window::new("Preview").id(egui::Id::new("room_editor_preview")).collapsible(false).resizable(false)
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -12.0]).default_width(620.0).order(egui::Order::Foreground)
        .show(context, |ui| {
            let Some(doc) = e.content.as_mut() else { return };
            let preview = &mut e.preview;
            if preview.waits.as_ref() == Some(&key) { preview.begin(doc); }
            ui.horizontal(|ui| {
                ui.strong(&key);
                if ui.button("Start again").clicked() { preview.skipped.clear(); preview.begin(doc); }
                content::open_button(ui, doc, &mut e.status);
                if ui.button("Back to the editor").clicked() { *preview = default(); }
            });
            if !preview.on { return; }
            // The author saved the file in another program: read this node again from its start.
            if doc.is_old() && doc.op().is_none() {
                preview.skipped.clear();
                preview.waits = Some(key.clone());
                follow = Some(key.clone());
                return;
            }
            let mut taken = None;
            if !preview.branches.is_empty() {
                ui.label("The story decides here. Which is true?");
                for (n, (condition, _)) in preview.branches.iter().enumerate() {
                    let words = condition.clone().unwrap_or_else(|| "none of these".into());
                    if ui.add(egui::Button::new(words).wrap()).clicked() { taken = Some(n); }
                }
                if let Some(n) = taken { let body = preview.branches.swap_remove(n).1; preview.take(body, doc); }
            } else if let Some(node) = preview.waits.clone() {
                if doc.op().is_some() {
                    ui.label(format!("It goes on in {node}. Go back and save or discard your words to read on."));
                } else {
                    follow = Some(node);
                }
            } else if preview.line.is_some() || !preview.choices.is_empty() {
                if let Some(words) = preview.line.and_then(|line| doc.words(line)) {
                    ui.add(egui::TextEdit::multiline(words).desired_rows(2).desired_width(f32::INFINITY));
                }
                if preview.choices.is_empty() {
                    if ui.button("Next").clicked() { preview.next(doc); }
                } else {
                    for (n, (field, condition, _)) in preview.choices.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui.button(format!("Choose {}", n + 1)).clicked() { taken = Some(n); }
                            match doc.words(*field) {
                                Some(words) => { ui.add(egui::TextEdit::singleline(words).desired_width(380.0)); }
                                None => { ui.label(doc.draft(*field)); }
                            }
                            if let Some(condition) = condition { ui.weak("only if…").on_hover_text(condition); }
                        });
                    }
                }
                if let Some(n) = taken { let body = preview.choices.swap_remove(n).2; preview.take(body, doc); }
            } else {
                ui.label("The conversation ends here.");
            }
            if !preview.skipped.is_empty() {
                ui.weak(format!("The game would also run: {}", preview.skipped.join(" · ")));
            }
        });
    if let Some(node) = follow.filter(|node| e.reading.as_ref() != Some(node)) {
        e.reading = Some(node.clone());
        content::read(e, "dialogue", &node);
    }
    true
}

/// Give the words to the game's dialogue box: a slot with no conversation behind it.
pub(super) fn show(
    mut commands: Commands,
    editor: Res<RoomEditor>,
    tools: Res<DeveloperTools>,
    mut views: Query<&mut SlotDialogView>,
    mut slot: Local<Option<Entity>>,
) {
    let wanted = editor.content.as_ref()
        .filter(|_| tools.room_editor_visible && editor.preview.on && (editor.preview.line.is_some() || !editor.preview.choices.is_empty()))
        .map(|doc| editor.preview.view(doc));
    match slot.and_then(|slot| views.get_mut(slot).ok()) {
        // It stays when it is idle: the presenter takes its box down for a view that changes, not for one that is gone.
        Some(mut view) => { view.set_if_neq(SlotDialogView(wanted.unwrap_or_default())); }
        None => if let Some(wanted) = wanted { *slot = Some(commands.spawn(SlotDialogView(wanted)).id()); },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_has_what_is_indented_under_it_and_a_branch_ends_at_its_endif() {
        let rows = [
            (0, row_of(0, "<<if flag>>")), (4, Row::Say(1)), (4, Row::Option(2, None)), (8, Row::Say(3)), (4, Row::Option(4, None)),
            (0, row_of(5, "<<else>>")), (4, row_of(6, "<<stop>>")), (0, row_of(7, "<<endif>>")), (0, Row::Jump(8)),
        ];
        let nodes = block(&rows, &mut 0, 0);
        assert_eq!(nodes, [
            Node::If(vec![
                (Some("flag".into()), vec![Node::Say(1), Node::Choices(vec![(2, None, vec![Node::Say(3)]), (4, None, vec![])])]),
                (None, vec![Node::Stop]),
            ]),
            Node::Jump(8),
        ]);
        assert_eq!(plain("[wave]Well[/wave], hello"), "Well, hello");
    }
}
