//! The boss catalog a system reads: the running session's frozen catalog, or
//! the published one when no session runs.
//!
//! A content reload publishes a new [`BossCatalog`] into the App before the
//! session that runs it is activated. A simulation system that reads the
//! published catalog in that window picks rows and samples its session was not
//! prepared against, and a rollback resimulation of an earlier frame reads
//! them too. This is the cast's rule (`ambition_characters::session_cast`),
//! for bosses.
//!
//! ⭐ ONE OWNER FOR THE FROZEN CATALOG. [`ActiveSessionBosses`] is the
//! activated generation's catalog, installed beside `SessionMechanics` and
//! removed with the session. It is in this crate so that every crate that
//! reads a boss catalog can name it.
//!
//! ⭐ NO SESSION MEANS THE PUBLISHED CATALOG. [`SessionBosses::get`] answers
//! with the frozen catalog while a session runs and with the App's otherwise.

use bevy::ecs::system::SystemParam;
use bevy::prelude::{Res, Resource};

use crate::BossCatalog;

/// The boss catalog the running session was prepared against. Present exactly
/// while a session runs in a composition that has the boss domain.
#[derive(Resource, Clone, Debug, Default)]
pub struct ActiveSessionBosses(pub BossCatalog);

/// The boss catalog a system reads: see the module doc.
#[derive(SystemParam)]
pub struct SessionBosses<'w> {
    active: Option<Res<'w, ActiveSessionBosses>>,
    published: Option<Res<'w, BossCatalog>>,
}

impl SessionBosses<'_> {
    /// The running session's catalog, or the published catalog when no
    /// session runs. `None`: no session runs and the App publishes none.
    pub fn get(&self) -> Option<&BossCatalog> {
        match &self.active {
            Some(active) => Some(&active.0),
            None => self.published.as_deref(),
        }
    }
}
