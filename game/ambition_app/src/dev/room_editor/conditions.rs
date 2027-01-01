//! The condition of an entity (`present_when`, `gated_by`) as rows: a question,
//! what it asks about, and whether the game says yes at this moment.
use super::*;
use ambition_platformer2d::authored_logic::{AuthoredAsk, ConditionCatalog, ConditionOutcome};
use std::collections::BTreeMap;

const FLAG: &str = "world.flag_set";

/// The questions that the game can answer, and the answers that the panel needs.
#[derive(Default)]
pub(super) struct Conditions {
    /// The id, what it asks, and the names of its arguments.
    questions: Vec<(String, String, String)>,
    /// Each term that a field of the selection has, without its `not`.
    answers: BTreeMap<String, Result<bool, String>>,
    /// The flags that the content names.
    pub(super) flags: Vec<String>,
    pub(super) asked: bool,
    wait: f32,
}

/// One question of a line.
#[derive(Clone, Debug, Default, PartialEq)]
struct Term {
    denied: bool,
    question: String,
    about: String,
}

/// Whether a field holds a condition line.
pub(super) fn is_line(name: &str) -> bool {
    name.ends_with("_when") || matches!(name, "gated_by" | "requires")
}

/// A room plan reads these, and it knows only two questions. The others are
/// read by the condition catalog, which joins a line with one word only.
fn of_a_room(name: &str) -> bool {
    matches!(name, "present_when" | "wakes_when" | "prompt_when")
}

/// The `or` of its clauses, each the `and` of its terms.
fn parse(line: &str) -> Vec<Vec<Term>> {
    line.split(" or ").map(|clause| clause.split(" and ").map(|term| {
        let term = term.trim();
        let (denied, rest) = term.strip_prefix("not ").map_or((false, term), |rest| (true, rest.trim()));
        // `gated_by` can name a flag alone.
        match rest.split_once(' ') {
            Some((question, about)) => Term { denied, question: question.into(), about: about.trim().into() },
            None if rest.contains('.') => Term { denied, question: rest.into(), about: String::new() },
            None => Term { denied, question: FLAG.into(), about: rest.into() },
        }
    }).collect()).collect()
}

impl Term {
    fn asked(&self) -> String {
        format!("{} {}", self.question, self.about).trim().to_owned()
    }
    fn line(&self) -> String {
        format!("{}{}", if self.denied { "not " } else { "" }, self.asked())
    }
}

fn line(clauses: &[Vec<Term>]) -> String {
    clauses.iter().map(|clause| clause.iter().map(Term::line).collect::<Vec<_>>().join(" and ")).collect::<Vec<_>>().join(" or ")
}

/// Ask the game each question of the selection, some times in a second.
pub(super) fn answer(world: &mut World) {
    let now = world.resource::<Time<Real>>().elapsed_secs();
    let mut editor = world.resource_mut::<RoomEditor>();
    if now < editor.conditions.wait { return; }
    let terms: Vec<String> = editor.fields.iter().flat_map(|view| &view.rows)
        .filter(|(name, _, text)| is_line(name) && text != "null" && !text.trim().is_empty())
        .flat_map(|(_, _, text)| parse(text).into_iter().flatten().map(|term| term.asked())).collect();
    if terms.is_empty() { return; }
    editor.conditions.wait = now + 0.25;
    let here = world.run_system_cached(|primary: PrimaryLiveRoomSpec| primary.room()).ok().flatten();
    let Some(catalog) = world.get_resource::<ConditionCatalog>() else { return };
    let ask = AuthoredAsk::new("room editor", "fields");
    let answers = terms.into_iter().map(|term| {
        let said = catalog.prepare_line(&term).map_err(|error| error.reason().to_string()).and_then(|prepared| match catalog.ask(world, &prepared, here, &ask) {
            ConditionOutcome::Satisfied => Ok(true),
            ConditionOutcome::NotSatisfied(_) => Ok(false),
            ConditionOutcome::Unanswerable(why) => Err(why),
        });
        (term, said)
    }).collect();
    let questions = if world.resource::<RoomEditor>().conditions.questions.is_empty() {
        catalog.describe_all().map(|row| {
            (row.id.as_str().to_owned(), row.summary.to_owned(), row.params.iter().map(|param| param.name).collect::<Vec<_>>().join(", "))
        }).collect()
    } else { Vec::new() };
    let conditions = &mut world.resource_mut::<RoomEditor>().conditions;
    conditions.answers = answers;
    if !questions.is_empty() { conditions.questions = questions; }
}

impl Conditions {
    /// Whether the line holds now. `None`: a term of it has no answer.
    fn holds(&self, clauses: &[Vec<Term>]) -> Option<bool> {
        let said = |term: &Term| self.answers.get(&term.asked()).and_then(|said| said.as_ref().ok()).map(|yes| *yes != term.denied);
        let mut any = false;
        for clause in clauses {
            let mut all = true;
            for term in clause { all &= said(term)?; }
            any |= all;
        }
        Some(any)
    }
}

/// The rows of one line, under its text.
pub(super) fn rows(ui: &mut egui::Ui, name: &str, text: &mut String, conditions: &Conditions) {
    let empty = text == "null" || text.trim().is_empty();
    let mut clauses = if empty { Vec::new() } else { parse(text) };
    let was = clauses.clone();
    if empty {
        ui.horizontal(|ui| {
            ui.weak(if name.starts_with("present") { "always" } else { "no condition" });
            if ui.small_button("+ condition").clicked() {
                clauses.push(vec![Term { question: FLAG.into(), ..Default::default() }]);
            }
        });
    } else {
        match conditions.holds(&clauses) {
            Some(true) => ui.colored_label(egui::Color32::from_rgb(120, 200, 120), "true now"),
            Some(false) => ui.colored_label(ui.visuals().warn_fg_color, "not true now"),
            None => ui.weak("no answer yet"),
        };
    }
    let single = clauses.iter().map(Vec::len).sum::<usize>() == 1;
    let mut out = None;
    for (c, clause) in clauses.iter_mut().enumerate() {
        for (t, term) in clause.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                if c + t > 0 { ui.weak(if t == 0 { "or" } else { "and" }); }
                ui.checkbox(&mut term.denied, "not");
                let of = conditions.questions.iter().find(|(id, ..)| *id == term.question);
                egui::ComboBox::from_id_salt(("room_editor_question", name, c, t)).width(110.0).selected_text(short_question(&term.question)).show_ui(ui, |ui| {
                    for (id, what, _) in &conditions.questions {
                        if of_a_room(name) && !matches!(id.as_str(), FLAG | "party.has") { continue; }
                        ui.selectable_value(&mut term.question, id.clone(), id).on_hover_text(what);
                    }
                }).response.on_hover_text(of.map_or("", |(_, what, _)| what));
                if !(single && empty) && ui.small_button("x").on_hover_text("Take this question out").clicked() { out = Some((c, t)); }
            });
            ui.horizontal(|ui| {
                let params = conditions.questions.iter().find(|(id, ..)| *id == term.question).map_or("", |(_, _, params)| params);
                let field = ui.add(egui::TextEdit::singleline(&mut term.about).hint_text(params).desired_width(170.0));
                match conditions.answers.get(&term.asked()) {
                    Some(Ok(yes)) => { ui.weak(if *yes { "yes" } else { "no" }); }
                    Some(Err(why)) => { ui.colored_label(ui.visuals().error_fg_color, "?").on_hover_text(why); }
                    None => {}
                }
                if term.question == FLAG { complete(ui, &field, &mut term.about, &conditions.flags); }
            });
            if term.question == FLAG && !term.about.is_empty() && !conditions.flags.is_empty() && conditions.flags.binary_search(&term.about).is_err()
                // The game names the flag of a switch that was used.
                && !(term.about.starts_with("switch_") && term.about.ends_with("_used"))
            {
                ui.colored_label(ui.visuals().warn_fg_color, "The content has no flag of this name.");
            }
        }
    }
    if !clauses.is_empty() {
        ui.horizontal(|ui| {
            let several = clauses.iter().any(|clause| clause.len() > 1);
            let new = Term { question: FLAG.into(), ..Default::default() };
            if (of_a_room(name) || clauses.len() == 1) && ui.small_button("+ and").clicked() {
                if let Some(last) = clauses.last_mut() { last.push(new.clone()); }
            }
            if (of_a_room(name) || !several) && ui.small_button("+ or").clicked() { clauses.push(vec![new]); }
        });
    }
    if let Some((c, t)) = out {
        clauses[c].remove(t);
        clauses.retain(|clause| !clause.is_empty());
    }
    if clauses != was {
        *text = if clauses.is_empty() { "null".into() } else { line(&clauses) };
    }
}

fn short_question(id: &str) -> &str {
    if id == FLAG { "flag is set" } else { id }
}

/// The flags that have what is typed in their name.
fn complete(ui: &mut egui::Ui, field: &egui::Response, text: &mut String, flags: &[String]) {
    let popup = egui::Popup::from_response(field).id(field.id.with("flags")).close_behavior(egui::PopupCloseBehavior::IgnoreClicks);
    let near: Vec<&String> = flags.iter().filter(|flag| flag.contains(text.as_str()) && *flag != text).take(8).collect();
    let keep = ui.data(|data| data.get_temp::<bool>(field.id)).unwrap_or(false);
    popup.open((field.has_focus() || keep) && !near.is_empty()).show(|ui| {
        for flag in near {
            if ui.selectable_label(false, flag).clicked() {
                text.clone_from(flag);
                ui.data_mut(|data| data.insert_temp(field.id, false));
            }
        }
        // The click that picks one takes the focus first.
        let over = ui.ui_contains_pointer();
        ui.data_mut(|data| data.insert_temp(field.id, over));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_reads_back_as_it_was_written() {
        for text in ["world.flag_set a and not world.flag_set b or party.has player_jem", "not world.switch_on crane"] {
            assert_eq!(line(&parse(text)), text);
        }
        assert_eq!(line(&parse("not noodly_key")), "not world.flag_set noodly_key");
    }
}
