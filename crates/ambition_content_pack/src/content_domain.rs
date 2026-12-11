//! A capability that reads authored content states what it reads.

use crate::{PreparedContentPack, SchemaRegistration};

/// A capability whose tuning or definitions are authored content.
///
/// It names the schemas it reads, so a composition that mounts it admits a
/// pack stating them. Before it installs, it takes what the admitted packs
/// prepared under those schemas. The game ships the files and mounts the
/// capability; registering the schema and handing the lowered value back are
/// the capability's.
pub trait ContentDomain {
    /// The schemas this capability reads.
    fn content_schemas() -> Vec<SchemaRegistration>;

    /// The composition's admitted packs, in declaration order, before the
    /// capability installs. A pack that states none of this capability's
    /// schemas contributes nothing.
    fn admit(&mut self, packs: &[PreparedContentPack]);
}
