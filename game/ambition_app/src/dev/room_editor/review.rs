//! Show the effects of a room edit before the writer replaces any source.
use super::*;
use serde_json::{Value, json};

pub(super) struct Proposal {
    pub request: Value,
    pub report: Value,
}

impl RoomEditor {
    pub(super) fn propose(&mut self, mut body: Value) {
        let Some(ops) = body["ops"].as_array_mut() else {
            return;
        };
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
        self.submit(body);
    }

    pub(super) fn reviewed(&mut self, request: Value, reply: Reply) {
        let report = serde_json::from_str::<Value>(&reply.text)
            .ok()
            .filter(|r| reply.ok && r["base"].is_string() && r["room"] == self.room);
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
        for key in ["edits", "files"] {
            if let Some(items) = report[key].as_array() {
                for item in items.iter().filter_map(Value::as_str) {
                    ui.label(item);
                }
            }
        }
        if let Some(rooms) = report["fit"].as_object() {
            for (room, fit) in rooms {
                ui.strong(room);
                for (label, key) in [
                    ("Existing drift", "drift"),
                    ("Effect of this edit", "effect"),
                    ("Changes on disk", "write"),
                ] {
                    if let Some(items) = fit[key].as_array() {
                        ui.push_id((room, key), |ui| {
                            ui.collapsing(format!("{label} ({})", items.len()), |ui| {
                                for change in items.iter().filter_map(Value::as_str) {
                                    ui.label(change);
                                }
                            })
                        });
                    }
                }
            }
        }
        ui.weak(
            "Inspect coverage and missing art in the game. This preview compares source values.",
        );
        let apply = ui
            .add_enabled(
                !report["files"].as_array().is_none_or(Vec::is_empty),
                egui::Button::new("Save reviewed changes"),
            )
            .clicked();
        let defer = pending
            && ui
                .button("Save layout only · leave scenery pending")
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
        e.confirm_close = false;
        e.status = "Proposal cancelled.".into();
        actions.write(DeveloperAction::ApplyLdtkReload);
    } else if let Some(body) = send {
        e.proposal = None;
        e.submit(body);
    }
}
