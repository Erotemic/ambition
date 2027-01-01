//! Save what is not saved in the rooms that the author left.
use super::*;
use serde_json::{json, Value};

/// A save of several rooms that is on its way.
#[derive(Default)]
pub(super) struct Round {
    left: Vec<String>,
    saved: usize,
    /// Why a room was not saved.
    kept: Vec<String>,
}

impl Round {
    fn is_on(&self) -> bool {
        !self.left.is_empty() || self.saved > 0 || !self.kept.is_empty()
    }
}

impl RoomEditor {
    /// Prepare the save while the editor still has the objects of this room.
    pub(super) fn request(&self) -> Result<Value, &'static str> {
        if self.new_room_field.0.trim().is_empty() && !self.new_room_field.1.is_empty() {
            return Err("Name the new room field before saving.");
        }
        let ops = self.changed();
        if ops.is_empty() {
            return Err("There are no changes to write.");
        }
        Ok(self.prepared(json!({"action": "apply", "room": self.room, "ops": ops, "reload": false})))
    }

    pub(super) fn save(&mut self) {
        if self.pending.is_some() { return; }
        if let Some(body) = self.failed.take() {
            self.submit(body);
        } else {
            match self.request() {
                Ok(request) => self.submit(request),
                Err(why) if self.round.is_on() => {
                    self.round.kept.push(format!("{} is not saved. {why}", self.room));
                    self.next_room();
                }
                Err(why) => self.status = why.into(),
            }
        }
    }

    /// Save this room, and then each other room.
    pub(super) fn save_rooms(&mut self) {
        if self.pending.is_some() { return; }
        self.round = Round { left: self.shelf.keys().cloned().collect(), ..default() };
        if self.dirty() { self.save(); } else { self.next_room(); }
    }

    /// Send the next room. Returns whether the round is at its end.
    pub(super) fn next_room(&mut self) -> bool {
        while let Some(room) = self.round.left.pop() {
            let Some(left) = self.shelf.get(&room) else { continue };
            match left.request.clone() {
                Ok(request) => {
                    self.submit(request);
                    self.status = format!("Saving {room}…");
                    return false;
                }
                Err(why) => self.round.kept.push(format!("{room} is not saved. {why}")),
            }
        }
        if !self.round.is_on() { return false; }
        let Round { saved, kept, .. } = std::mem::take(&mut self.round);
        self.status = [vec![format!("Saved {saved} other room{}.", if saved == 1 { "" } else { "s" })], kept].concat().join(" ");
        // The map has another revision now. The draft of this room stays.
        self.palette_room.clear();
        saved > 0
    }

    /// The answer about a room that is not on the screen. Returns whether the
    /// game must load the map again.
    pub(super) fn answered(&mut self, sent: Value, reply: Reply) -> bool {
        let room = sent["room"].as_str().unwrap_or_default().to_owned();
        if sent["action"] == "review" && reply.ok {
            let report: Value = serde_json::from_str(&reply.text).unwrap_or_default();
            if let Some(body) = review::without_a_question(&sent, &report) {
                self.submit(body);
                return false;
            }
            self.round.kept.push(format!("{room} is not saved: it changes other scenery. Go there to review it."));
        } else if reply.ok {
            self.shelf.remove(&room);
            self.round.saved += 1;
        } else {
            self.round.kept.push(format!("{room} is not saved. {}", reply.text));
        }
        self.next_room()
    }
}
