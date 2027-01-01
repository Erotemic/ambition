//! Show the effects of a room edit before the writer replaces any source.
use super::*;
use serde_json::{Value, json};

pub(super) struct Proposal {
    pub request: Value,
    pub report: Value,
}

impl RoomEditor {
    pub(super) fn propose(&mut self, body: Value) {
        if body["ops"].is_array() { self.submit(self.prepared(body)); }
    }

    /// The request, asked as a review first when the edit can move scenery.
    pub(super) fn prepared(&self, mut body: Value) -> Value {
        let Some(ops) = body["ops"].as_array_mut() else { return body };
        let layout = ops.iter().any(|op| match op["op"].as_str() {
            Some("paint" | "refit" | "backdrop") => true,
            Some("move_prop" | "remove_prop") => self.objects.iter().any(|o| {
                op["iid"] == o.id && matches!(o.art.as_str(), "OneWayPlatform" | "MovingPlatform")
            }),
            Some("add_prop") => op["entity"]["type"] == "OneWayPlatform",
            _ => false,
        });
        let cards = ops.iter().any(|op| {
            op["op"]
                .as_str()
                .is_some_and(|name| name.ends_with("_card"))
        });
        if layout || cards {
            if layout && !ops.iter().any(|o| o["op"] == "refit") {
                ops.push(json!({"op":"refit"}));
            }
            body["action"] = json!("review");
        }
        body
    }

    pub(super) fn reviewed(&mut self, request: Value, reply: Reply) {
        let report = serde_json::from_str::<Value>(&reply.text)
            .ok()
            .filter(|r| reply.ok && r["base"].is_string() && r["room"] == self.room);
        if let Some(report) = &report {
            if let Some(body) = without_a_question(&request, report) {
                self.submit(body);
                return;
            }
        }
        self.status = if report.is_some() {
            "Review the proposed save.".into()
        } else {
            format!("Preview failed. {}", reply.text)
        };
        self.proposal = Some(Proposal {
            request,
            report: report.unwrap_or(Value::Null),
        });
    }
}

/// Whether a change that the fit reports is the edit itself (`~ entity IID`,
/// `- card ID`): what the author moves or takes out is not scenery that
/// changes because of it.
fn is_the_edit(request: &Value, change: &str) -> bool {
    let named = |word: &str| change.split_once(word).and_then(|(_, rest)| rest.split(' ').next());
    let mut ops = request["ops"].as_array().into_iter().flatten();
    if let Some(iid) = named(" entity ") {
        return ops.any(|op| op["iid"].as_str().is_some_and(|own| own == iid));
    }
    // The ground shade that the fit puts under a card is of that card.
    let Some(card) = named(" card ").map(|card| card.split('~').next().unwrap_or(card)) else { return false };
    ops.any(|op| match (op["op"].as_str(), op["id"].as_str()) {
        (Some("move_local_card"), Some(own)) => own == card,
        // It hides each copy.
        (Some("hide_card"), Some(own)) => own == recipe_id(card),
        (Some("copy_card"), _) => op["new_id"] == recipe_id(card),
        (Some("add_card"), Some(own)) => own == card,
        _ => false,
    })
}

/// The save of an edit that changes no scenery but its own: there is nothing
/// for the author to judge. `None` when a review must be read.
///
/// An edit of the layout that moves no card leaves the cards as they are, so
/// drift that was there before the edit stays for its own review.
pub(super) fn without_a_question(request: &Value, report: &Value) -> Option<Value> {
    let mut body = request.clone();
    let ops = body["ops"].as_array_mut()?;
    // A refit on its own is a request to look.
    if ops.iter().all(|op| op["op"] == "refit") || report["files"].as_array().is_none_or(Vec::is_empty) {
        return None;
    }
    let fits: Vec<&Value> = report["fit"].as_object()?.values().collect();
    let count = |key: &str| {
        let changes = fits.iter().filter_map(|fit| fit[key].as_array()).flatten().filter_map(Value::as_str);
        changes.filter(|change| !is_the_edit(request, change)).count()
    };
    let named = |suffix: &str| ops.iter().filter(|op| op["op"].as_str().is_some_and(|name| name.ends_with(suffix))).count();
    let (cards, rows) = (named("_card"), ops.iter().filter(|op| op["op"] == "backdrop").count());
    if rows > 0 {
        return None;
    }
    if cards == 0 {
        if count("effect") > 0 {
            return None;
        }
        for op in ops.iter_mut().filter(|op| op["op"] == "refit") {
            op["pending"] = json!("unaffected");
        }
    } else {
        // Only cards that this room moves or hides by itself, or copies in a
        // recipe of its own: another recipe edit reaches other rooms.
        let local = ops.iter().filter(|op| op["op"] == "move_local_card" || op["op"] == "hide_card"
            || op["local"] == true || (op["op"] == "copy_card" && fits.len() == 1)).count();
        if local != cards || count("drift") > 0 || count("effect") > 0 {
            return None;
        }
    }
    body["base"] = report["base"].clone();
    body["action"] = json!("apply");
    Some(body)
}

pub(super) fn panel(
    ui: &mut egui::Ui,
    e: &mut RoomEditor,
    actions: &mut MessageWriter<DeveloperAction>,
) {
    let Some(proposal) = &e.proposal else { return };
    let report = &proposal.report;
    ui.strong(&e.status);
    let mut send = None;
    let mut cancel = false;
    if let Some(base) = report["base"].as_str() {
        let ops = proposal.request["ops"].as_array().unwrap();
        let pending = ops.len() > 1
            && ops.iter().any(|o| o["op"] == "refit")
            && !ops.iter().any(|o| {
                o["op"]
                    .as_str()
                    .is_some_and(|name| name.ends_with("_card") || name == "backdrop")
            });
        for line in report["edits"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if !line.contains("the edit is recorded as an override") {
                ui.label(line);
            }
        }
        for line in report["concerns"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            ui.colored_label(ui.visuals().warn_fg_color, line);
        }
        // What this edit does comes first. What was there before it is not the
        // author's doing, and is said once.
        let lines = |key: &str| -> Vec<String> {
            let rooms = report["fit"].as_object().into_iter().flatten();
            let several = report["fit"].as_object().is_some_and(|rooms| rooms.len() > 1);
            rooms.flat_map(|(room, fit)| {
                let changes = fit[key].as_array().into_iter().flatten().filter_map(Value::as_str);
                changes.map(move |change| if several { format!("{room} · {change}") } else { change.to_owned() }).collect::<Vec<_>>()
            }).collect()
        };
        let list = |ui: &mut egui::Ui, title: String, open: bool, lines: &[String]| {
            egui::CollapsingHeader::new(title).default_open(open).show(ui, |ui| {
                for line in lines {
                    ui.label(line);
                }
            });
        };
        let (mut effect, drift) = (lines("effect"), lines("drift"));
        effect.retain(|change| !is_the_edit(&proposal.request, change));
        list(ui, format!("Scenery that this edit changes ({})", effect.len()), true, &effect);
        if !drift.is_empty() {
            list(ui, format!("Scenery that was out of date before ({})", drift.len()), false, &drift);
            ui.weak("A save with the scenery also brings that up to date.");
        }
        let files: Vec<String> = report["files"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        list(ui, format!("Files ({})", files.len()), false, &files);
        ui.weak("Pan and zoom to look at the place before you save.");
        let apply = ui
            .add_enabled(
                !report["files"].as_array().is_none_or(Vec::is_empty),
                egui::Button::new("Save with the scenery"),
            )
            .clicked();
        let defer = pending
            && ui
                .button("Save and leave the scenery")
                .clicked();
        if apply || defer {
            let mut body = proposal.request.clone();
            body["base"] = json!(base);
            body["action"] = json!("apply");
            if defer {
                for op in body["ops"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .filter(|o| o["op"] == "refit")
                {
                    op["pending"] = json!(true);
                }
            }
            send = Some(body);
        }
    }
    ui.horizontal(|ui| {
        if ui.button("Refresh preview").clicked() {
            send = Some(proposal.request.clone());
        }
        cancel = ui.button("Cancel").clicked();
    });
    if cancel {
        e.proposal = None;
        e.round = Default::default();
        if e.draft.is_empty() {
            e.status = "Proposal cancelled.".into();
            actions.write(DeveloperAction::ApplyLdtkReload);
        } else {
            // What was moved stays on the screen, to be changed further.
            e.tell_draft();
        }
    } else if let Some(body) = send {
        e.proposal = None;
        e.submit(body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(ops: Value, fit: Value) -> Option<Value> {
        let report = json!({"base": "b", "files": ["w.ldtk"], "fit": {"room": fit}});
        without_a_question(&json!({"action": "review", "room": "room", "ops": ops}), &report)
    }

    #[test]
    fn only_an_edit_that_moves_other_scenery_asks_for_a_review() {
        let paint = json!([{"op": "paint"}, {"op": "refit"}]);
        // Old drift is not an effect of the stroke, and the stroke leaves it.
        let saved = asked(paint.clone(), json!({"drift": ["~ card a"], "effect": []})).unwrap();
        assert_eq!(saved["ops"][1]["pending"], "unaffected");
        assert!(asked(paint, json!({"drift": [], "effect": ["~ card a"]})).is_none());
        let shelf = json!([{"op": "move_prop", "iid": "Prop-1"}, {"op": "paint"}, {"op": "refit"}]);
        assert!(asked(shelf.clone(), json!({"drift": [], "effect": ["~ entity Prop-1"]})).is_some());
        assert!(asked(shelf, json!({"drift": [], "effect": ["~ entity Prop-2"]})).is_none());
        let card = json!([{"op": "move_local_card", "id": "a"}]);
        assert!(asked(card.clone(), json!({"drift": [], "effect": ["~ card a"]})).is_some());
        assert!(asked(card.clone(), json!({"drift": [], "effect": ["~ card a", "~ card b"]})).is_none());
        assert!(asked(card, json!({"drift": ["~ card b"], "effect": ["~ card a"]})).is_none());
        let copied = json!([{"op": "copy_card", "id": "a", "new_id": "b"}]);
        assert!(asked(copied, json!({"drift": [], "effect": ["+ card b", "+ card b~ground"]})).is_some());
        let added = |local: bool| json!([{"op": "add_card", "id": "fir-1", "local": local}, {"op": "paint"}, {"op": "refit"}]);
        let fir = json!({"drift": [], "effect": ["+ card fir-1"]});
        assert!(asked(added(true), fir.clone()).is_some() && asked(added(false), fir).is_none());
        let hidden = json!([{"op": "hide_card", "id": "a"}]);
        assert!(asked(hidden, json!({"drift": [], "effect": ["- card a", "- card a@1"]})).is_some());
        assert!(asked(json!([{"op": "refit"}]), json!({"drift": [], "effect": []})).is_none());
    }
}
