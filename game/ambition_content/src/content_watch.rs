//! ⭐ THE RUNNING GAME PLAYS A CONTENT EDIT (fast-iteration I3 step 4: "file
//! watching calls the same request path").
//!
//! A native host watches each selected content directory, including an
//! external project in a host with embedded installed content. It looks
//! at `pack.ron`, selected native library sources, and publication selectors.
//! After a change, it updates the watched paths and compiles the pack with
//! the host's selected libraries. It asks
//! for a reload ([`crate::reload::request_reload`]). The reload road decides
//! the rest: it refuses a pack that does not compile, a change to a domain
//! that cannot reload yet, and a timeline another owner holds, and otherwise
//! re-prepares the route so the new generation is published at one boundary.
//!
//! The host's own watch ([`ContentSourceWatch::in_background`]) reads the
//! libraries and compiles on a thread: together they take seconds, and an art
//! publication while Jon played held the frame for four (2026-12-22). A pack
//! that waits for a route is kept, not compiled again.
//!
//! A change seen while no route can re-prepare (a menu, a reload already in
//! flight) is kept and asked for again at the next look, so an edit made on
//! the title screen reaches the game that starts after it.

use ambition_platformer2d::asset_manager::{
    content_library::{ContentLibraries, LibrarySnapshot},
    library_source::LibraryAssets,
};
use bevy::prelude::*;

/// A file and the modification time it was last seen at.
type Seen = (std::path::PathBuf, Option<std::time::SystemTime>);

/// The declared sources and the modification time each was last seen at.
#[derive(Resource)]
pub struct ContentSourceWatch {
    root: std::path::PathBuf,
    files: std::sync::Arc<Vec<Seen>>,
    frames_until_poll: u32,
    /// The look in progress of a background watch: it answers each file whose
    /// time is not the one seen. No frame waits for the disk.
    looking: Option<std::thread::JoinHandle<Vec<Seen>>>,
    /// When that look began: the next one begins [`LOOK_INTERVAL`] later.
    looked: Option<std::time::Duration>,
    /// A change was seen and no reload has answered for it yet.
    dirty: bool,
    /// The last answer that kept the change waiting, so it is reported once.
    waiting: Option<String>,
    /// Reloads this watch asked for. For tests and the inspector.
    pub requested: u32,
    /// The host looks at these sources together with the module files
    /// ([`look_at_content_sources`], [`request_from_sources`]), so a script
    /// and the content it uses are one candidate; [`watch_content_sources`]
    /// then stays out.
    pub paired: bool,
    /// Read and compile on a thread ([`Self::in_background`]).
    background: bool,
    /// The compile in progress.
    compiling: Option<std::thread::JoinHandle<Compiled>>,
    /// A source changed after `compiling` started: its pack is not the disk's.
    superseded: bool,
    /// The compiled pack that waits for a route.
    ready: Option<std::sync::Arc<ambition_content_pack::PreparedContentPack>>,
    /// Compiles started in the background. For tests.
    pub compiles: u32,
}

/// What a background compile read and made.
struct Compiled {
    /// The paths to watch, each with the time it had before the compile.
    files: Vec<Seen>,
    pack: Result<ambition_content_pack::PreparedContentPack, String>,
}

impl ContentSourceWatch {
    /// Watch the sources under `root` with the host library choices.
    pub fn new(root: std::path::PathBuf, world: &World) -> Self {
        let files = watched_files(&root, library_files(world, Files::Admitted))
            .into_iter()
            .map(|path| {
                let seen = modified(&root.join(&path));
                (path, seen)
            })
            .collect::<Vec<Seen>>();
        Self {
            root,
            files: files.into(),
            frames_until_poll: POLL_FRAMES,
            looking: None,
            looked: None,
            dirty: false,
            waiting: None,
            requested: 0,
            paired: false,
            background: false,
            compiling: None,
            superseded: false,
            ready: None,
            compiles: 0,
        }
    }

    /// Read and compile a change on a thread, so no frame waits for it. The
    /// reload is asked for on a later frame, when the pack is ready.
    pub fn in_background(mut self) -> Self {
        self.background = true;
        self
    }

    /// Look at the files now, at the next poll.
    pub fn poll_now(&mut self) {
        self.frames_until_poll = 0;
        self.looked = None;
    }

    /// The changes of the look that is finished, and the next look begun.
    fn take_changes(&mut self, elapsed: Option<std::time::Duration>) -> Vec<std::path::PathBuf> {
        let changes = match self.looking.take_if(|looking| looking.is_finished()) {
            Some(looking) => looking.join().unwrap_or_default(),
            None => Vec::new(),
        };
        if !changes.is_empty() {
            let files = std::sync::Arc::make_mut(&mut self.files);
            for (path, now) in &changes {
                if let Some((_, seen)) = files.iter_mut().find(|(file, _)| file == path) {
                    *seen = *now;
                }
            }
        }
        if self.looking.is_none() && elapsed.zip(self.looked).is_none_or(|(now, began)| now.saturating_sub(began) >= LOOK_INTERVAL) {
            self.looked = elapsed;
            let (root, files) = (self.root.clone(), self.files.clone());
            let look = move || {
                files
                    .iter()
                    .map(|(path, seen)| (path, seen, modified(&root.join(path))))
                    .filter(|(_, seen, now)| now != *seen)
                    .map(|(path, _, now)| (path.clone(), now))
                    .collect()
            };
            // With no thread, the next poll tries again.
            self.looking = std::thread::Builder::new().name("content-look".into()).spawn(look).ok();
        }
        changes.into_iter().map(|(path, _)| path).collect()
    }
}

/// Frames between two looks: a stat per file is cheap, and a third of a
/// second is below a developer's switch from editor to game.
const POLL_FRAMES: u32 = 20;

/// Between two looks of a background watch. A look asks the disk for the time
/// of each file of the content, which are thousands: at the pace of the frames
/// it took a tenth of the CPU time of the game.
const LOOK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);

/// The library files a watch resolves sources against.
#[derive(Clone, Copy)]
enum Files {
    /// The snapshot this App's readers serve: what it runs, read without a walk.
    Admitted,
    /// The files on disk now, so a source published since boot is watched.
    OnDisk,
}

/// The host's library files, or those its readers serve when they cannot be
/// read.
fn library_files(world: &World, files: Files) -> LibrarySnapshot {
    let selected = match files {
        Files::Admitted => ambition_platformer2d::content::libraries::admitted(world),
        Files::OnDisk => ambition_platformer2d::content::libraries::snapshot(world),
    };
    selected.unwrap_or_else(|_| served_files(world))
}

/// The files this App's asset readers serve.
fn served_files(world: &World) -> LibrarySnapshot {
    world.get_resource::<LibraryAssets>().map(LibraryAssets::snapshot).unwrap_or_default()
}

/// Watch selected native sources and accepted publication selectors.
fn watched_files(root: &std::path::Path, mut selected: LibrarySnapshot) -> Vec<std::path::PathBuf> {
    let mut paths = vec![std::path::PathBuf::from("pack.ron")];
    let Ok(text) = std::fs::read_to_string(root.join("pack.ron")) else { return paths };
    let Ok(manifest) = ambition_content_pack::ContentPackManifest::from_ron(&text) else { return paths };
    for path in &manifest.libraries {
        let path = root.join(path);
        if let Ok(path) = std::path::absolute(&path) { paths.push(path); }
        let _ = selected.import_native(&path);
    }
    for source in &manifest.sources {
        match &source.library {
            None => paths.push(source.path.clone().into()),
            Some(id) => {
                let qualified = format!("content://{id}/{}", source.path);
                if let Some(path) = selected.files.get(&qualified).and_then(|file| file.native_path()) {
                    if let Ok(path) = std::path::absolute(path) { paths.push(path); }
                } else if let Some(library) = selected.libraries.get(id).filter(|library| !library.is_embedded()) {
                    for base in library.manifest.asset_roots.values() {
                        if let Ok(path) = std::path::absolute(library.root.join(base).join(&source.path)) {
                            paths.push(path);
                        }
                    }
                }
            }
        }
    }
    for library in selected.libraries.iter().filter(|library| !library.is_embedded()) {
        if let Some(store) = library.publication_root() {
            if let Ok(path) = std::path::absolute(store.join("published.json")) { paths.push(path); }
        }
    }
    paths.sort();
    paths.dedup();
    paths
}

fn modified(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Look at the files; on a change, compile the pack from disk and request a
/// reload.
pub fn watch_content_sources(world: &mut World) {
    {
        let Some(mut watch) = world.get_resource_mut::<ContentSourceWatch>() else {
            return;
        };
        if watch.paired {
            return;
        }
        if watch.frames_until_poll > 0 {
            watch.frames_until_poll -= 1;
            return;
        }
        watch.frames_until_poll = POLL_FRAMES;
        if watch.background {
            compile_in_the_background(world);
            return;
        }
    }
    if let Some(root) = look_at_content_sources(world) {
        request_from_sources(world, &root);
    }
}

/// One look of a watch that compiles on a thread: note each change, take a
/// finished compile, ask for its reload, and start the next compile.
fn compile_in_the_background(world: &mut World) {
    // The editor can change a file while the game is paused.
    let elapsed = world.get_resource::<Time<Real>>().map(Time::elapsed);
    let mut watch = world.resource_mut::<ContentSourceWatch>();
    let watch = &mut *watch;
    let changed = watch.take_changes(elapsed);
    if !changed.is_empty() {
        info!("content sources changed: {changed:?}");
        watch.dirty = true;
        watch.waiting = None;
        watch.ready = None;
        watch.superseded = watch.compiling.is_some();
    }
    if let Some(compiling) = watch.compiling.take_if(|compiling| compiling.is_finished()) {
        let superseded = std::mem::take(&mut watch.superseded);
        match compiling.join() {
            Ok(Compiled { files, pack }) => {
                let old = std::mem::take(&mut watch.files);
                watch.files = files
                    .into_iter()
                    .map(|(path, read)| {
                        let seen = old.iter().find(|(was, _)| *was == path).map_or(read, |(_, seen)| *seen);
                        (path, seen)
                    })
                    .collect::<Vec<Seen>>()
                    .into();
                match pack {
                    _ if superseded => {}
                    Ok(pack) => watch.ready = Some(std::sync::Arc::new(pack)),
                    Err(diagnostic) => {
                        error!("content sources changed and do not compile; the running content stays:\n{diagnostic}");
                        watch.dirty = false;
                    }
                }
            }
            Err(_) => {
                error!("the compile of the changed content sources panicked; the running content stays");
                watch.dirty = superseded;
            }
        }
    }
    if let Some(pack) = watch.ready.clone() {
        if request(world, pack) != SourcesAnswer::Waiting {
            world.resource_mut::<ContentSourceWatch>().ready = None;
        }
        return;
    }
    if !watch.dirty || watch.compiling.is_some() {
        return;
    }
    let root = watch.root.clone();
    let selected = world.get_resource::<ContentLibraries>().cloned().unwrap_or_default();
    let served = served_files(world);
    let spawned = std::thread::Builder::new().name("content-compile".into()).spawn(move || {
        let libraries = selected.snapshot();
        let files = watched_files(&root, libraries.clone().unwrap_or(served))
            .into_iter()
            .map(|path| {
                let read = modified(&root.join(&path));
                (path, read)
            })
            .collect();
        let pack = libraries.and_then(|libraries| crate::pack::compile_pack_from_with_libraries(&root, libraries));
        Compiled { files, pack }
    });
    let mut watch = world.resource_mut::<ContentSourceWatch>();
    match spawned {
        Ok(compiling) => {
            watch.compiling = Some(compiling);
            watch.compiles += 1;
        }
        Err(error) => {
            error!("no thread to compile the changed content sources: {error}");
            watch.dirty = false;
        }
    }
}

/// The host looks at these sources with the module files from now on
/// ([`ContentSourceWatch::paired`]).
pub fn pair_with_modules(world: &mut World) {
    if let Some(mut watch) = world.get_resource_mut::<ContentSourceWatch>() {
        watch.paired = true;
    }
}

/// The directory the watch reads, for a host that asks for its content again.
pub fn watched_root(world: &World) -> std::path::PathBuf {
    world.resource::<ContentSourceWatch>().root.clone()
}

/// How [`request_from_sources`] was answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourcesAnswer {
    /// A reload of the changed content is in flight.
    Requested,
    /// The compiled content is what runs: nothing to publish.
    Unchanged,
    /// No route can re-prepare now; the change is asked for again at the
    /// next look.
    Waiting,
    /// The change does not compile or was refused; the running content stays.
    Refused,
}

/// Look at the files now. `Some(root)` while a change waits for an answer: a
/// change seen now, or one an earlier look kept ([`SourcesAnswer::Waiting`]).
pub fn look_at_content_sources(world: &mut World) -> Option<std::path::PathBuf> {
    let mut watch = world.get_resource_mut::<ContentSourceWatch>()?;
    let root = watch.root.clone();
    let mut changed = Vec::new();
    for (path, seen) in std::sync::Arc::make_mut(&mut watch.files) {
        let now = modified(&root.join(&*path));
        if now != *seen {
            *seen = now;
            changed.push(path.clone());
        }
    }
    if !changed.is_empty() {
        drop(watch);
        let paths = watched_files(&root, library_files(world, Files::OnDisk));
        let mut watch = world.resource_mut::<ContentSourceWatch>();
        let old = std::mem::take(&mut watch.files);
        watch.files = paths
            .into_iter()
            .map(|path| match old.iter().find(|(was, _)| *was == path) {
                Some((_, seen)) => (path, *seen),
                None => {
                    let seen = modified(&root.join(&path));
                    changed.push(path.clone());
                    (path, seen)
                }
            })
            .collect::<Vec<Seen>>()
            .into();
    }
    let mut watch = world.resource_mut::<ContentSourceWatch>();
    if !changed.is_empty() {
        info!("content sources changed: {changed:?}");
        watch.dirty = true;
        watch.waiting = None;
    }
    watch.dirty.then_some(root)
}

/// Compile the pack under `root` from disk and request a reload of it.
pub fn request_from_sources(world: &mut World, root: &std::path::Path) -> SourcesAnswer {
    let pack = match ambition_platformer2d::content::libraries::snapshot(world)
        .and_then(|libraries| crate::pack::compile_pack_from_with_libraries(root, libraries)) {
        Ok(pack) => pack,
        Err(diagnostic) => {
            error!("content sources changed and do not compile; the running content stays:\n{diagnostic}");
            world.resource_mut::<ContentSourceWatch>().dirty = false;
            return SourcesAnswer::Refused;
        }
    };
    request(world, std::sync::Arc::new(pack))
}

/// Ask for a reload of a compiled pack, and record the answer.
fn request(world: &mut World, pack: std::sync::Arc<ambition_content_pack::PreparedContentPack>) -> SourcesAnswer {
    let candidate = ambition_content_pack::CandidateGeneration::prepared_against(pack, None);
    let answer = crate::reload::request_reload(world, candidate);
    let mut watch = world.resource_mut::<ContentSourceWatch>();
    use crate::reload::ReloadRequest;
    match &answer {
        ReloadRequest::Requested { route, superseded, .. } => {
            match superseded {
                Some(older) => info!(
                    "content reload requested for route `{route}`; it supersedes the one in flight ({older:?})"
                ),
                None => info!("content reload requested for route `{route}`"),
            }
            watch.requested += 1;
            watch.dirty = false;
            SourcesAnswer::Requested
        }
        ReloadRequest::CancelledInFlight { cancelled } => {
            info!("content sources changed back to what is running; the reload in flight ({cancelled:?}) was cancelled");
            watch.dirty = false;
            SourcesAnswer::Unchanged
        }
        ReloadRequest::Unchanged => {
            info!("content sources changed and the compiled content did not");
            watch.dirty = false;
            SourcesAnswer::Unchanged
        }
        ReloadRequest::PackRefused(diagnostic) => {
            error!("content reload refused; the running content stays:\n{diagnostic}");
            watch.dirty = false;
            SourcesAnswer::Refused
        }
        ReloadRequest::Refused(reason) => {
            warn!("content reload refused; the running content stays: {reason:?}");
            watch.dirty = false;
            SourcesAnswer::Refused
        }
        // Kept: asked for again at the next look.
        ReloadRequest::NoActiveRoute
        | ReloadRequest::RouteHasNoPreparation(_) => {
            let said = format!("{answer:?}");
            if watch.waiting.as_ref() != Some(&said) {
                info!("content sources changed; the reload waits: {said}");
                watch.waiting = Some(said);
            }
            SourcesAnswer::Waiting
        }
    }
}

/// Stop asking for a change a paired refusal answered: the running content
/// stays, and the next save is a new change.
pub fn forget_source_change(world: &mut World) {
    if let Some(mut watch) = world.get_resource_mut::<ContentSourceWatch>() {
        watch.dirty = false;
        watch.waiting = None;
    }
}

/// ⭐ THE RUNNING GAME PLAYS A SAVED DIALOGUE EDIT. The Yarn files are not in
/// the pack: they are the running `YarnProject`'s assets. A saved file is
/// compiled with every other file of the project first, so an edit that does
/// not compile changes nothing; then its asset takes the new text, and
/// bevy_yarnspinner recompiles the project and restarts a running dialogue at
/// its current node.
#[cfg(feature = "ui")]
mod yarn {
    use bevy::prelude::*;
    use bevy_yarnspinner::prelude::{YarnFile, YarnProject};

    use super::{modified, POLL_FRAMES};

    /// The Yarn files the running project was built from, by name, and the
    /// modification time each was last seen at.
    #[derive(Resource)]
    pub struct YarnSourceWatch {
        root: std::path::PathBuf,
        files: Vec<(String, Option<std::time::SystemTime>)>,
        frames_until_poll: u32,
        /// Saved edits the running project took. For tests and the inspector.
        pub reloaded: u32,
    }

    impl YarnSourceWatch {
        /// Watch the files named (each read at `root`/name), as they are now.
        pub fn new(root: std::path::PathBuf, names: impl IntoIterator<Item = String>) -> Self {
            let files = names
                .into_iter()
                .map(|name| {
                    let seen = modified(&root.join(&name));
                    (name, seen)
                })
                .collect();
            Self { root, files, frames_until_poll: POLL_FRAMES, reloaded: 0 }
        }

        /// Look at the files now, at the next poll.
        pub fn poll_now(&mut self) {
            self.frames_until_poll = 0;
        }
    }

    /// Look at the files; give the running project each saved one that
    /// compiles with the rest.
    pub fn watch_yarn_sources(world: &mut World) {
        let edits = {
            let Some(mut watch) = world.get_resource_mut::<YarnSourceWatch>() else {
                return;
            };
            if watch.frames_until_poll > 0 {
                watch.frames_until_poll -= 1;
                return;
            }
            watch.frames_until_poll = POLL_FRAMES;
            let root = watch.root.clone();
            let mut edits = Vec::new();
            for (name, seen) in &mut watch.files {
                let path = root.join(name.as_str());
                let now = modified(&path);
                if now == *seen {
                    continue;
                }
                *seen = now;
                match std::fs::read_to_string(&path) {
                    Ok(text) => edits.push((name.clone(), text)),
                    Err(error) => error!("Yarn file {} changed and cannot be read: {error}", path.display()),
                }
            }
            edits
        };
        if edits.is_empty() {
            return;
        }
        let names: Vec<String> = edits.iter().map(|(name, _)| name.clone()).collect();
        match replace_yarn_sources(world, edits) {
            Ok(()) => {
                info!("dialogue reloaded from {names:?}");
                world.resource_mut::<YarnSourceWatch>().reloaded += 1;
            }
            Err(reason) => error!("dialogue edit in {names:?} refused; the running dialogue stays:\n{reason}"),
        }
    }

    /// Give the running project new text for some of its files. The whole
    /// project is compiled with the new text first; `Err` changes nothing.
    pub fn replace_yarn_sources(world: &mut World, edits: Vec<(String, String)>) -> Result<(), String> {
        let project = world
            .get_resource::<YarnProject>()
            .ok_or("no Yarn project is loaded")?;
        let assets = world.resource::<Assets<YarnFile>>();
        let mut compiler = yarnspinner::compiler::Compiler::new();
        let mut targets = Vec::new();
        for handle in project.yarn_files() {
            let file = assets.get(handle).ok_or("a project file is not loaded")?;
            let edited = edits.iter().find(|(name, _)| name == file.file_name());
            let source = edited.map_or_else(|| file.content().to_string(), |(_, text)| text.clone());
            if edited.is_some() {
                targets.push((handle.id(), source.clone()));
            }
            compiler.add_file(yarnspinner::compiler::File {
                file_name: file.file_name().to_string(),
                source,
            });
        }
        if targets.len() != edits.len() {
            return Err(format!(
                "{} of the edited files are not in the running project",
                edits.len() - targets.len()
            ));
        }
        compiler.compile().map_err(|error| error.to_string())?;
        // Each new file is built on a copy: `YarnFile::set_content` writes the
        // text BEFORE it compiles the file's strings, so a refusal there on the
        // live asset would leave text the program was not compiled from. The
        // whole-project compile above refuses every source the strings pass
        // refuses (probed: an unclosed block fails both, a type error only the
        // compile), so this is the order of the writes, not a second check.
        let mut built = Vec::new();
        for (id, source) in targets {
            let mut file = assets.get(id).ok_or("a project file is not loaded")?.clone();
            file.set_content(source).map_err(|error| error.to_string())?;
            built.push((id, file));
        }
        let mut assets = world.resource_mut::<Assets<YarnFile>>();
        for (id, file) in built {
            if let Some(mut live) = assets.get_mut(id) {
                *live = file;
            }
        }
        Ok(())
    }
}

#[cfg(feature = "ui")]
pub use yarn::{replace_yarn_sources, watch_yarn_sources, YarnSourceWatch};
