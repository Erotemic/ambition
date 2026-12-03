//! Per-observer presentation state for one local simulation view.
//!
//! View entities own observer-specific viewport, framing/reference-frame, and
//! snapshot/easing state. Display-wide presentation and diagnostic mirrors remain
//! separate resources.

use bevy::prelude::{Component, Entity};

/// Marks an entity as one local observer of the simulation.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalView;

/// Stable ordinal for diagnostics and saved layout; systems still address views
/// by querying their entities.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalViewId(pub u8);

impl LocalViewId {
    /// The view a single-view game has. A second view is `LocalViewId(1)`, and
    /// nothing about the first one changes when it appears.
    pub const FIRST: Self = Self(0);
}

/// Fractional placement of one view inside the resolved gameplay rectangle.
///
/// Layout policy writes this component; it stores only the resulting rectangle.
/// Absence/default means the full gameplay area.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ViewPlacement {
    /// Top-left corner, as a fraction of the gameplay rectangle.
    pub min: ambition_platformer2d_core::Vec2,
    /// Bottom-right corner, as a fraction of the gameplay rectangle.
    pub max: ambition_platformer2d_core::Vec2,
}

impl Default for ViewPlacement {
    fn default() -> Self {
        Self::FULL
    }
}

impl ViewPlacement {
    /// The whole gameplay rectangle — one view, no layout.
    pub const FULL: Self = Self {
        min: ambition_platformer2d_core::Vec2::ZERO,
        max: ambition_platformer2d_core::Vec2::ONE,
    };

    /// Vertical slice `index` of `of`, left to right. Degenerate counts return
    /// `FULL`; out-of-range indices clamp to the final column.
    pub fn column(index: usize, of: usize) -> Self {
        if of <= 1 {
            return Self::FULL;
        }
        let of = of as f32;
        let index = (index.min(usize::from(u8::MAX)) as f32).min(of - 1.0);
        Self {
            min: ambition_platformer2d_core::Vec2::new(index / of, 0.0),
            max: ambition_platformer2d_core::Vec2::new((index + 1.0) / of, 1.0),
        }
    }

    /// Resolve this fractional placement inside `(origin, size)` logical pixels.
    /// Output size is clamped to at least one pixel per axis.
    pub fn carve(
        self,
        origin: ambition_platformer2d_core::Vec2,
        size: ambition_platformer2d_core::Vec2,
    ) -> (
        ambition_platformer2d_core::Vec2,
        ambition_platformer2d_core::Vec2,
    ) {
        let min = self.min.min(self.max);
        let max = self.min.max(self.max);
        (
            origin + min * size,
            ((max - min) * size).max(ambition_platformer2d_core::Vec2::ONE),
        )
    }
}

/// Explicit body framed by a view. This is presentation policy, not control
/// authority, and may name an undriven or spectated body.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewSubject(pub Entity);

/// Seat followed by a view. Keep this type aligned with the identifier used there.
///
///  [`ViewSubject`] still wins where both are present, and still exists. Following one
/// named body is a real policy and not a mistake: spectator cameras, cutscenes, a portal's far
/// side.
///
///  presentation only, and it is NOT control authority. This says where a
/// camera looks; `DrivingParticipant` says who is driving. Collapsing the two
/// would make every spectator view a possession.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewParticipant(pub ambition_characters::control::PlayerSlot);

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartyLeaderFocus(ambition_characters::control::PlayerSlot);

/// THE BODY THIS VIEW IS LOOKING AT, resolved once per frame from whichever
/// way the view declared it.
///
///  the two ways a view can name a subject collapse into ONE fact here. A
/// view declares a body ([`ViewSubject`]) or a seat ([`ViewParticipant`]); which
/// of those it used, and where that seat's body currently is, are questions with
/// a single answer, and answering them is not camera geometry.
///
///  the camera resolve must not search control authority itself, and it
/// did. `resolve_camera_observation` carried a `DrivingParticipant` query
/// folded into another parameter's tuple, with a comment explaining that the
/// system sits at Bevy's 16-parameter ceiling. Packing satisfies the limit
/// without reducing what the system knows about: a 600-line easing resolver that
/// can also answer *who is driving* has two jobs, and the second one grows.
///
/// `None` means the view named nothing resolvable, and frames the session's
/// default subject.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResolvedViewSubject(pub Option<Entity>);

/// RESOLVE EVERY VIEW'S SUBJECT, before anything frames one.
///
///  an explicitly NAMED body wins over a seat. Both are legitimate and they
/// answer different questions — *watch this thing* and *watch whoever drives
/// this seat* — so a view carrying both is stating a deliberate override of its
/// own default, which is what [`ViewSubject`] is for.
///
///  who drives a seat is asked through `control::body_driving_seat`, not
/// answered here. Presentation is not the layer that decides what a second
/// holder of one slot means, and a private copy of that loop is how this system
/// came to take the first one silently while calling it an error in a comment.
pub fn resolve_view_subjects(
    mut views: bevy::prelude::Query<
        (
            &mut ResolvedViewSubject,
            Option<&ViewSubject>,
            Option<&ViewParticipant>,
        ),
        bevy::prelude::With<LocalView>,
    >,
    drivers: bevy::prelude::Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
) {
    use bevy::prelude::DetectChangesMut as _;
    for (mut resolved, subject, participant) in &mut views {
        let next = declared_subject(subject, participant, &drivers);
        //  `set_if_neq`, because a write every frame is a CHANGE every
        // frame. A view whose subject has not moved must not look to a reader
        // keyed on `is_changed()` as though it had.
        resolved.set_if_neq(ResolvedViewSubject(next));
    }
}

/// The body a view's own declaration names: the body it names
/// ([`ViewSubject`]), else the body that drives the seat it names
/// ([`ViewParticipant`]). `None` for a view that names neither, or a seat that
/// nothing drives.
///
/// The one rule behind [`ResolvedViewSubject`]. The live-room split asks it
/// too, for a view that was opened this frame and is not resolved yet, so the
/// two cannot disagree about which seat a view shows.
fn declared_subject(
    subject: Option<&ViewSubject>,
    participant: Option<&ViewParticipant>,
    drivers: &bevy::prelude::Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
) -> Option<Entity> {
    subject.map(|subject| subject.0).or_else(|| {
        participant.and_then(|participant| {
            ambition_characters::control::body_driving_seat(drivers, participant.0)
        })
    })
}

/// A view the live-room split opened for one seat. The split closes it when
/// the seats are in one live room again.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SplitForLiveRoom;

/// A view whose [`ViewPlacement`] the live-room split wrote, with the value it
/// wrote. The split owns a placement only while the view's placement IS this
/// value: it rewrites and removes that one, and no other.
///
/// A view with a placement and no mark was placed by its composition. A view
/// whose placement is not the marked value was written over by another
/// writer, and the placement is that writer's now: the split drops its mark
/// and leaves the placement.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct PlacedByLiveRoomSplit(pub ViewPlacement);

/// Who owns the placement of one view, for the live-room split.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg(feature = "simulation")]
enum PlacementOwner {
    /// The view has no placement: the split places it.
    Nobody,
    /// The split wrote the placement the view has.
    Split,
    /// Another writer placed the view. `marked`: a stale mark of the split
    /// is still on it.
    Other { marked: bool },
}

#[cfg(feature = "simulation")]
impl PlacementOwner {
    fn of(placement: Option<&ViewPlacement>, mark: Option<&PlacedByLiveRoomSplit>) -> Self {
        match (placement, mark) {
            (None, _) => Self::Nobody,
            (Some(placement), Some(mark)) if *placement == mark.0 => Self::Split,
            (Some(_), mark) => Self::Other { marked: mark.is_some() },
        }
    }

    /// The split lays this view out.
    fn split_places(self) -> bool {
        !matches!(self, Self::Other { .. })
    }
}

/// The adaptive split of one live room (A2 in
/// `docs/planning/game/multiplayer.md`): a game that declares this splits the
/// screen when a seat's body leaves what the shared view shows, and merges it
/// again when the seats are together. Absent: only different live rooms split
/// the screen. The values are feel, not rules.
#[derive(bevy::prelude::Resource, Clone, Copy, Debug, PartialEq)]
pub struct AdaptiveSplit {
    /// The split opens when a seat's body is farther from seat zero's than
    /// this part of half the shared view's visible size, on either axis.
    pub split_beyond: f32,
    /// The split closes when every seat's body has been within this part of
    /// that half size for [`Self::merge_after`] seconds. Smaller than
    /// [`Self::split_beyond`], so the screen does not chatter at one distance.
    pub merge_within: f32,
    /// Seconds the seats stay together before the split closes.
    pub merge_after: f32,
}

impl Default for AdaptiveSplit {
    fn default() -> Self {
        Self {
            split_beyond: 0.9,
            merge_within: 0.5,
            merge_after: 1.0,
        }
    }
}

/// Whether the distance split is open, and the size it measures by.
/// Presentation state, not simulation: it decides only which views exist.
#[derive(Default)]
#[cfg(feature = "simulation")]
pub struct DistanceSplit {
    /// Half the shared view's visible size when the split opened. The views
    /// are narrower while it is open, so the merge measures by this one.
    open_at: Option<ambition_platformer2d_core::Vec2>,
    /// Seconds the seats have been together while the split is open.
    together_for: f32,
}

/// OPEN A VIEW FOR EACH SEAT WHILE THE SEATS ARE IN DIFFERENT LIVE ROOMS
/// (view half, cut V5), OR FAR APART IN ONE ([`AdaptiveSplit`], A2).
///
/// The presentation rule of `docs/planning/game/multiplayer.md`: if
/// participants are in different rooms, the split is mandatory. Live rooms
/// use one coordinate space and a camera draws only the live room its view
/// frames (V3), so one view cannot show two rooms.
///
/// While the driven bodies of the seats are in two or more live rooms, every
/// seat has a view: a seat that no view shows gets a new view
/// ([`SplitForLiveRoom`], [`ViewParticipant`]), and the views take one
/// column each, in id order.
///
/// A view shows a seat when the body it frames is the body that drives the
/// seat, whichever way the view named it ([`declared_subject`]: by body or by
/// seat). A view that names neither a body nor a seat shows seat zero, as the
/// camera resolve frames it.
///
/// THE SPLIT CHANGES ONLY WHAT IT OWNS. It owns the views it opened and the
/// placements it wrote ([`PlacedByLiveRoomSplit`]). A view that its
/// composition placed keeps its placement: the split does not write a column
/// over it and does not mark it. Such a view still counts as one column, so
/// the views the split does place stay clear of an ordinary column layout.
/// When the seats are in one live room again, the views the split opened
/// close and the placements it wrote are removed, and no other. A seat with
/// no driven body (a spectator) or a body whose room cannot be told has no
/// room, and does not open a split.
///
/// The adaptive split applies only where one view follows seat zero's body
/// and no composition placed it: a match that frames a declared cast shows
/// every seat already, and a composition that placed its own views keeps its
/// layout.
///
/// The rig that draws a new view is the presentation's
/// (`ambition_render`'s split rig); the view is the observation fact.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
#[cfg(feature = "simulation")]
pub fn split_views_by_live_room(
    mut commands: bevy::prelude::Commands,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    drivers: bevy::prelude::Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
    adaptive: Option<bevy::prelude::Res<AdaptiveSplit>>,
    settings: Option<bevy::prelude::Res<ambition_persistence::settings::UserSettings>>,
    cast: Option<bevy::prelude::Res<ambition_platformer2d_shared_tangle::markers::FramedCast>>,
    time: Option<bevy::prelude::Res<bevy::prelude::Time>>,
    bodies: bevy::prelude::Query<&ambition_platformer2d_core::BodyKinematics>,
    framed: bevy::prelude::Query<(
        &LocalViewId,
        &crate::camera_snapshot::ResolvedCameraSnapshot,
        Option<&crate::camera_snapshot::CameraViewport>,
        Option<&ViewPlacement>,
    )>,
    mut distance: bevy::prelude::Local<DistanceSplit>,
    parties: bevy::prelude::Query<&ambition_platformer2d_session::party_travel::PartyTravel,
        bevy::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::SessionRoot>>,
    views: bevy::prelude::Query<
        (
            Entity,
            &LocalViewId,
            Option<&ViewSubject>,
            Option<&ViewParticipant>,
            Option<&ViewPlacement>,
            bevy::prelude::Has<SplitForLiveRoom>,
            Option<&PlacedByLiveRoomSplit>,
            Option<&PartyLeaderFocus>,
        ),
        bevy::prelude::With<LocalView>,
    >,
) {
    use ambition_characters::control::PlayerSlot;
    let mut slots: Vec<PlayerSlot> = drivers.iter().map(|(_, driver)| driver.0).collect();
    slots.sort_unstable();
    slots.dedup();
    let seats: Vec<(PlayerSlot, ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance)> = slots
        .into_iter()
        .filter_map(|slot| {
            let body = ambition_characters::control::body_driving_seat(&drivers, slot)?;
            Some((slot, live.of(body)?))
        })
        .collect();
    let mut rooms: Vec<_> = seats.iter().map(|(_, room)| *room).collect();
    rooms.sort_unstable();
    rooms.dedup();

    let laid_out_here = views.iter().all(|(_, id, subject, participant, placement, opened, mark, focus)| {
        *id == LocalViewId::FIRST
            && subject.is_none()
            && (participant.is_none() || focus.is_some_and(|focus| participant == Some(&ViewParticipant(focus.0))))
            && PlacementOwner::of(placement, mark).split_places()
            || opened
    });
    let adaptive = adaptive
        .filter(|_| laid_out_here && cast.as_ref().is_none_or(|cast| cast.0.is_empty()))
        .map(|policy| *policy);
    use ambition_persistence::settings::video::LocalViewLayout;
    let layout = settings.as_deref().map_or_else(Default::default, |settings| settings.video.local_view_layout);
    let leader = parties.single().ok().filter(|party| party.rules().accept_preferences)
        .filter(|_| laid_out_here && cast.as_ref().is_none_or(|cast| cast.0.is_empty())
            && layout == LocalViewLayout::FollowLeader).map(|party| party.rules().leader);
    for (view, id, subject, participant, _, opened, _, focus) in &views {
        if opened || *id != LocalViewId::FIRST { continue; }
        let ours = focus.is_some_and(|focus| participant == Some(&ViewParticipant(focus.0)));
        if let Some(leader) = leader.filter(|_| subject.is_none() && (participant.is_none() || ours)) {
            if participant != Some(&ViewParticipant(leader)) {
                commands.entity(view).try_insert((ViewParticipant(leader), PartyLeaderFocus(leader)));
            }
        } else if focus.is_some() {
            commands.entity(view).try_remove::<PartyLeaderFocus>();
            if ours { commands.entity(view).try_remove::<ViewParticipant>(); }
        }
    }
    // Distance uses the shared viewport even when the current layout is split.
    let shown = adaptive.filter(|_| distance.open_at.is_none()).and_then(|_| {
        let (_, resolved, viewport, placement) = framed.iter().find(|(id, ..)| **id == LocalViewId::FIRST)?;
        let snapshot = &resolved.frame()?.snapshot;
        let Some(viewport) = viewport else { return Some(snapshot.visible_view * 0.5); };
        let placement = placement.copied().unwrap_or_default();
        let fraction = placement.max - placement.min;
        if fraction.x <= 0.0 || fraction.y <= 0.0 { return None; }
        let whole = ambition_platformer2d_core::Vec2::new(viewport.px.x / fraction.x, viewport.px.y / fraction.y);
        let aspect = settings.as_deref().map_or_else(Default::default, |settings| settings.video.camera_aspect);
        Some(crate::camera_snapshot::fit_camera_view(snapshot.requested_view, whole, aspect).0 * 0.5)
    });
    let apart = match adaptive {
        _ if leader.is_some() => { *distance = DistanceSplit::default(); false }
        Some(_) if layout == LocalViewLayout::AlwaysSplit => {
            if seats.len() > 1 {
                distance.open_at = distance.open_at.or(shown);
                distance.together_for = 0.0;
                true
            } else {
                *distance = DistanceSplit::default();
                false
            }
        }
        Some(policy) => {
            // Each other seat's body against seat zero's, in seat zero's room.
            let anchor = ambition_characters::control::body_driving_seat(&drivers, PlayerSlot::PRIMARY)
                .and_then(|body| bodies.get(body).ok().map(|kin| (body, kin.pos)));
            let offsets: Vec<ambition_platformer2d_core::Vec2> = anchor
                .map(|(anchor, at)| {
                    seats
                        .iter()
                        .filter(|(slot, room)| *slot != PlayerSlot::PRIMARY && Some(*room) == live.of(anchor))
                        .filter_map(|(slot, _)| {
                            let body = ambition_characters::control::body_driving_seat(&drivers, *slot)?;
                            Some((bodies.get(body).ok()?.pos - at).abs())
                        })
                        .collect()
                })
                .unwrap_or_default();
            let beyond = |half: ambition_platformer2d_core::Vec2, part: f32| {
                offsets.iter().any(|offset| offset.x > half.x * part || offset.y > half.y * part)
            };
            match distance.open_at {
                None => {
                    if let Some(half) = shown.filter(|half| beyond(*half, policy.split_beyond)) {
                        *distance = DistanceSplit {
                            open_at: Some(half),
                            together_for: 0.0,
                        };
                    }
                }
                Some(half) => {
                    if beyond(half, policy.merge_within) {
                        distance.together_for = 0.0;
                    } else {
                        distance.together_for += time.as_ref().map_or(0.0, |time| time.delta_secs());
                        if distance.together_for >= policy.merge_after {
                            *distance = DistanceSplit::default();
                        }
                    }
                }
            }
            distance.open_at.is_some()
        }
        None => {
            *distance = DistanceSplit::default();
            false
        }
    };

    if leader.is_some() || (rooms.len() < 2 && !apart) {
        for (view, _, _, _, placement, opened, mark, _) in &views {
            if opened {
                commands.entity(view).try_despawn();
                continue;
            }
            match PlacementOwner::of(placement, mark) {
                PlacementOwner::Split => {
                    commands
                        .entity(view)
                        .try_remove::<(ViewPlacement, PlacedByLiveRoomSplit)>();
                }
                // A mark with no placement, or on a placement another writer
                // set: the mark goes, and the placement is not the split's.
                _ if mark.is_some() => {
                    commands.entity(view).try_remove::<PlacedByLiveRoomSplit>();
                }
                _ => {}
            }
        }
        return;
    }

    // A view shows the seat whose body it frames. A view opened this frame
    // is not resolved yet, so the declaration is asked, by the rule the
    // resolve uses.
    let shows = |slot: PlayerSlot| {
        let body = ambition_characters::control::body_driving_seat(&drivers, slot);
        views.iter().any(|(_, _, subject, participant, _, _, _, focus)| {
            let participant = participant.filter(|participant| !(leader.is_none()
                && focus.is_some_and(|focus| **participant == ViewParticipant(focus.0))));
            if subject.is_none() && participant.is_none() {
                return slot == PlayerSlot::PRIMARY;
            }
            body.is_some() && declared_subject(subject, participant, &drivers) == body
        })
    };
    let unshown: Vec<PlayerSlot> = seats
        .iter()
        .map(|(slot, _)| *slot)
        .filter(|slot| !shows(*slot))
        .collect();
    let mut ids: Vec<(LocalViewId, Entity, Option<&ViewPlacement>, Option<&PlacedByLiveRoomSplit>)> = views
        .iter()
        .map(|(view, id, _, _, placement, _, mark, _)| (*id, view, placement, mark))
        .collect();
    ids.sort_by_key(|(id, view, ..)| (*id, *view));
    let columns = ids.len() + unshown.len();
    for (column, (_, view, placement, mark)) in ids.iter().enumerate() {
        match PlacementOwner::of(*placement, *mark) {
            PlacementOwner::Nobody | PlacementOwner::Split => {
                let wanted = ViewPlacement::column(column, columns);
                if placement.copied() != Some(wanted) {
                    commands.entity(*view).try_insert((wanted, PlacedByLiveRoomSplit(wanted)));
                }
            }
            PlacementOwner::Other { marked: true } => {
                commands.entity(*view).try_remove::<PlacedByLiveRoomSplit>();
            }
            PlacementOwner::Other { marked: false } => {}
        }
    }
    let mut next = ids.last().map_or(0, |(id, ..)| id.0.saturating_add(1));
    for (offset, slot) in unshown.into_iter().enumerate() {
        let column = ViewPlacement::column(ids.len() + offset, columns);
        commands.spawn((
            LocalView,
            LocalViewId(next),
            crate::camera_snapshot::local_view_facts(),
            ViewParticipant(slot),
            SplitForLiveRoom,
            column,
            PlacedByLiveRoomSplit(column),
        ));
        next = next.saturating_add(1);
    }
}

/// The view, for a caller that knows there is exactly one.
///
///  the name is the disclaimer: this asserts the single-view assumption out
/// loud instead of burying it in a `single()` call. Fixtures and diagnostics use
/// it; a system that presents a view must query, because the second view is the
/// whole point of this module existing.
///
/// Panics if there is not exactly one, which is what a caller making this
/// assumption wants — a silent `None` here would be a fixture quietly measuring
/// nothing.
pub fn the_only_view(world: &mut bevy::prelude::World) -> Entity {
    let mut views = world.query_filtered::<Entity, bevy::prelude::With<LocalView>>();
    let found: Vec<Entity> = views.iter(world).collect();
    match found.as_slice() {
        [one] => *one,
        other => panic!(
            "expected exactly one local view, found {}: this helper is only for \
             callers that know the session has a single view",
            other.len()
        ),
    }
}

/// Composition-time camera-to-view binding.
///
/// A camera that explicitly presents a local view carries this component; the binding
/// is authored when the camera is spawned rather than inferred each frame.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresentsView(pub Entity);

/// Local view that owns this view-dependent presentation projection.
///
/// Authoritative simulation/content entities remain singular; each view may own a
/// separate presentation entity with its own transform/layout. This component records
/// the semantic relationship only; renderer isolation is implemented elsewhere.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresentedForView(pub Entity);

/// Resolve unkeyed camera/projection ownership against the current local views.
///
/// An explicit view always wins. With exactly one view, an unkeyed camera or projection
/// belongs to that view. With several views, unkeyed ownership is refused; with no
/// views, there is nothing to resolve.
#[derive(Clone, Copy, Debug, Default)]
pub struct ViewsOnHand {
    first: Option<Entity>,
    several: bool,
}

impl ViewsOnHand {
    /// Survey the local views. Takes an iterator rather than a `Query` so the
    /// caller keeps its query free for the per-camera `get_mut` that follows.
    pub fn survey(views: impl IntoIterator<Item = Entity>) -> Self {
        let mut views = views.into_iter();
        let first = views.next();
        Self {
            first,
            several: views.next().is_some(),
        }
    }

    /// The view a camera with this link presents, or `None` — silently when
    /// there is no view at all, loudly when the link is missing and the answer
    /// would have to be a guess.
    pub fn presented_by(&self, link: Option<PresentsView>) -> Option<Entity> {
        match self.resolve(link.map(|PresentsView(view)| view)) {
            Ok(view) => view,
            Err(Ambiguous) => {
                bevy::log::error_once!(
                    "several local views exist and a camera names none of them; \
                     refusing to guess which one it presents. Bind `PresentsView` \
                     where the camera is spawned."
                );
                None
            }
        }
    }

    /// The view a DRAWN world-space presentation entity belongs to — the same
    /// rule, asked at the other end of the seam.
    pub fn drawn_for(&self, key: Option<PresentedForView>) -> Option<Entity> {
        match self.resolve(key.map(|PresentedForView(view)| view)) {
            Ok(view) => view,
            Err(Ambiguous) => {
                bevy::log::error_once!(
                    "several local views exist and a world-space presentation entity \
                     names none of them; refusing to draw it for an arbitrary one. \
                     Each view needs its own copy, keyed by `PresentedForView`."
                );
                None
            }
        }
    }

    /// The rule itself, with the complaint left to the caller so the two
    /// `error_once!` sites stay distinct — one shared site would silence
    /// whichever kind of ambiguity happened to occur second.
    fn resolve(&self, named: Option<Entity>) -> Result<Option<Entity>, Ambiguous> {
        if let Some(view) = named {
            return Ok(Some(view));
        }
        // No views at all is quiet, and it is checked BEFORE ambiguity: a
        // composition with nothing to present has nothing to be ambiguous about.
        let Some(only) = self.first else {
            return Ok(None);
        };
        if self.several {
            return Err(Ambiguous);
        }
        Ok(Some(only))
    }
}

/// Several views exist and nothing named one, so the rule has no answer that is
/// not a guess.
struct Ambiguous;

/// Spawn one local view, with the components a camera resolve needs.
///
///  and it carries no `Name`, deliberately. A `Name` would be a nice debug
/// label and it is REGISTERED FOR ROLLBACK (`entity.name`) — and the rollback
/// coverage contract derives its swept population from *"an entity carrying even
/// one type the rollback knows about is an entity the rollback participates
/// in"*. So labelling this presentation entity enlisted the whole view in the
/// sim sweep, and its ease state was immediately reported as an unrewound desync
/// risk. `LocalViewId` is the identity; the label is not worth the enlistment.
///
///  call this at plugin BUILD time, not from a startup system. Every
/// reader would otherwise have to tolerate a frame with no view, which in
/// practice means `single()` + `else { return }` — the shape that has produced
/// four production defects in this repository, because a system that silently
/// does nothing is indistinguishable from one that ran. A view that exists
/// before any schedule runs cannot produce that frame.
pub fn spawn_local_view(
    world: &mut bevy::prelude::World,
    id: LocalViewId,
    bundle: impl bevy::prelude::Bundle,
) -> Entity {
    world.spawn((LocalView, id, bundle)).id()
}

/// ONE VIEW AND THE CAMERA THAT PRESENTS IT, as
/// [`compose_local_views`] hands them back.
///
/// The `id` is repeated here on purpose: the caller asked for views BY id, and
/// making it read the id back off the entity to know which row is which would
/// reintroduce exactly the "whichever one the query yielded" pairing this seam
/// exists to delete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundLocalView {
    /// The identity the composition asked for.
    pub id: LocalViewId,
    /// The view entity — freshly spawned, or the one already carrying this id.
    pub view: Entity,
    /// The camera spawned for it, carrying [`PresentsView`] pointing at `view`.
    pub camera: Entity,
}

/// Ensure the requested local views exist and spawn one bound camera for each.
///
/// Existing views are adopted by id; missing views are spawned with the standard local
/// view facts. Ids are sorted/deduplicated for stable ordering. Camera bundles and
/// [`ViewPlacement`] remain composition policy supplied by the caller. Compose views at
/// plugin build time so startup readers see the complete view set.
pub fn compose_local_views<C, F>(
    world: &mut bevy::prelude::World,
    ids: impl IntoIterator<Item = LocalViewId>,
    mut camera_for: F,
) -> Vec<BoundLocalView>
where
    C: bevy::prelude::Bundle,
    F: FnMut(LocalViewId) -> C,
{
    //  ascending id, never query order. The returned order is what a
    // caller lays out left-to-right and what a log line names, so deriving it
    // from archetype iteration would make the LEFT pane a property of spawn
    // history. Deduped too: two rows for one id would spawn two cameras onto one
    // view, which is the "two cameras fight over one snapshot" case
    // `PresentsView` exists to make impossible.
    let mut wanted: Vec<LocalViewId> = ids.into_iter().collect();
    wanted.sort_unstable();
    let before = wanted.len();
    wanted.dedup();
    if wanted.len() != before {
        bevy::log::error_once!(
            "compose_local_views was asked for the same LocalViewId twice; each id \
             names ONE view, so the duplicates were dropped."
        );
    }

    let mut existing = existing_views_by_id(world);

    let mut bound = Vec::with_capacity(wanted.len());
    for id in wanted.iter().copied() {
        let view = match existing.binary_search_by_key(&id, |(existing_id, _)| *existing_id) {
            Ok(at) => existing[at].1,
            Err(_) => spawn_local_view(world, id, crate::camera_snapshot::local_view_facts()),
        };
        let camera = world.spawn((camera_for(id), PresentsView(view))).id();
        bound.push(BoundLocalView { id, view, camera });
    }

    // A view the composition did not ask for is still a view, and its presence
    // is what makes every unlinked camera in the app refuse. Saying so beats
    // despawning it — this helper does not own another plugin's view.
    existing.retain(|(existing_id, _)| wanted.binary_search(existing_id).is_err());
    if let Some((stray, _)) = existing.first() {
        bevy::log::error_once!(
            "compose_local_views left {} local view(s) it was not asked about (first: \
             {stray:?}); every camera that names no view now refuses to present one. \
             Ask for every view the composition has.",
            existing.len()
        );
    }

    bound
}

/// The live views as `(id, entity)`, sorted and therefore binary-searchable.
///
///  sorted by `(id, entity)` rather than by id alone so the result is a total
/// order even in the broken case where two views share an id — a tie broken by
/// archetype order would make this function's output depend on spawn history.
fn existing_views_by_id(world: &mut bevy::prelude::World) -> Vec<(LocalViewId, Entity)> {
    let mut views =
        world.query_filtered::<(Entity, &LocalViewId), bevy::prelude::With<LocalView>>();
    let mut rows: Vec<(LocalViewId, Entity)> = views
        .iter(world)
        .map(|(entity, id)| (*id, entity))
        .collect();
    rows.sort_unstable();
    rows
}

#[cfg(all(test, feature = "simulation"))]
mod tests {
    use super::*;
    use crate::camera_snapshot::{
        CameraObservationPlugin, CameraPresentationInputs, CameraReferenceFrame,
        CameraScreenFraming, CameraViewport, ResolvedCameraSnapshot,
    };
    use ambition_platformer2d_core as ae;
    use ambition_camera_presentation::CameraEaseState;
    use bevy::prelude::*;

    /// A LAYOUT THAT COVERS THE DISPLAY EXACTLY ONCE.
    ///
    ///  the columns must TILE, and both halves of that are checked: no gap (a strip of
    /// unpainted display between two panes) and no overlap (two observers drawing into the same
    /// pixels, which looks healthy in every single-view assertion).
    #[test]
    fn columns_tile_the_gameplay_rectangle_with_no_gap_and_no_overlap() {
        let origin = ae::Vec2::new(40.0, 10.0);
        let size = ae::Vec2::new(1920.0, 1080.0);
        let carved: Vec<(ae::Vec2, ae::Vec2)> = (0..3)
            .map(|column| ViewPlacement::column(column, 3).carve(origin, size))
            .collect();

        assert_eq!(carved[0].0, origin, "the first column starts at the origin");
        for pane in &carved {
            assert_eq!(pane.1.y, size.y, "a column is full height");
        }
        for pair in carved.windows(2) {
            assert_eq!(
                pair[0].0.x + pair[0].1.x,
                pair[1].0.x,
                "columns must meet exactly: {pair:?}",
            );
        }
        let last = carved.last().expect("three columns");
        assert_eq!(
            last.0.x + last.1.x,
            origin.x + size.x,
            "the last column must reach the right edge",
        );
    }

    /// A COUNT OF ONE IS NOT A LAYOUT, and neither is a count of zero.
    ///
    ///  the zero case is the one that matters: `index / 0.0` is NaN, and a NaN
    /// viewport does not draw a wrong picture — it draws nothing, silently, which
    /// is this repository's most expensive failure shape.
    #[test]
    fn a_degenerate_column_count_keeps_the_whole_rectangle() {
        let origin = ae::Vec2::ZERO;
        let size = ae::Vec2::new(800.0, 600.0);
        for of in [0, 1] {
            assert_eq!(
                ViewPlacement::column(0, of).carve(origin, size),
                (origin, size),
                "a layout of {of} view(s) must leave the rectangle alone",
            );
        }
        // And an index past the end lands on the LAST column rather than off the
        // screen: a caller that has miscounted gets a legible wrong picture.
        assert_eq!(
            ViewPlacement::column(9, 2).carve(origin, size),
            ViewPlacement::column(1, 2).carve(origin, size),
        );
    }

    /// A REVERSED OR EMPTY PLACEMENT STILL PRODUCES A DRAWABLE RECTANGLE.
    ///
    ///  a zero-width viewport is a division by zero in every orthographic-scale
    /// consumer downstream. One pixel is visibly wrong; zero is invisible.
    #[test]
    fn a_reversed_placement_is_normalized_and_never_collapses_to_nothing() {
        let size = ae::Vec2::new(400.0, 400.0);
        let reversed = ViewPlacement {
            min: ae::Vec2::new(0.75, 1.0),
            max: ae::Vec2::new(0.25, 0.0),
        };
        assert_eq!(
            reversed.carve(ae::Vec2::ZERO, size),
            ViewPlacement {
                min: ae::Vec2::new(0.25, 0.0),
                max: ae::Vec2::new(0.75, 1.0),
            }
            .carve(ae::Vec2::ZERO, size),
        );

        let empty = ViewPlacement {
            min: ae::Vec2::splat(0.5),
            max: ae::Vec2::splat(0.5),
        };
        assert_eq!(empty.carve(ae::Vec2::ZERO, size).1, ae::Vec2::ONE);
    }

    ///  THE VIEW EXISTS BEFORE ANY SCHEDULE RUNS, CARRYING EVERYTHING THE
    /// RESOLVE REQUIRES.
    ///
    /// Both halves can only fail silently, which is why they are pinned:
    ///
    /// - spawned from a startup system instead of plugin build, there would be
    ///   one frame with no view, and every publisher and the resolve itself
    ///   would write to nobody — indistinguishable from having run;
    /// - missing ONE component, the view simply does not match the resolve's
    ///   query. Not a compile error, not a panic. An empty iterator, a camera
    ///   frozen at the origin, and nothing in the log.
    ///
    /// The assertion is made without running a single update, because that is
    /// the claim: `App::new()` plus the plugin is already enough.
    #[test]
    fn the_plugin_spawns_one_complete_view_at_build_time() {
        let mut app = App::new();
        app.add_plugins(CameraObservationPlugin);

        let view = the_only_view(app.world_mut());
        let view = app.world().entity(view);
        assert!(view.contains::<LocalViewId>(), "the view has no identity");
        // Every component the resolve's query requires. Adding one to that query
        // without adding it here is exactly the silent exclusion above.
        assert!(view.contains::<CameraViewport>(), "no viewport");
        assert!(view.contains::<CameraScreenFraming>(), "no screen framing");
        assert!(
            view.contains::<CameraPresentationInputs>(),
            "no presentation inputs"
        );
        assert!(
            view.contains::<CameraReferenceFrame>(),
            "no reference-frame policy — the view could not be told how to present"
        );
        assert!(view.contains::<CameraEaseState>(), "no ease state");
        // ⚠ PRESENCE, and only presence — which is the right assertion and is
        // now visibly narrower than it used to read. Since 2026-09-04 the
        // component carries `Option<ResolvedCameraFrame>`: it exists from spawn
        // so a reader never meets a view whose state is missing, and it says
        // `None` until the resolver frames it. "The place to publish exists" and
        // "a frame has been published" are different facts and this checks the
        // first.
        assert!(
            view.contains::<ResolvedCameraSnapshot>(),
            "nowhere to publish the resolved snapshot"
        );
        assert!(
            view.contains::<ResolvedViewSubject>(),
            "nowhere to publish who this view is watching — the camera resolve \
             requires it, so a view without one is silently excluded and reads \
             as a camera frozen at the origin"
        );
    }

    /// The component set an entity actually has, sorted — the exhaustive form of
    /// "the same facts", so a fact added to `local_view_facts` cannot reach one
    /// spawn path and miss the other without this failing.
    fn component_set(world: &World, entity: Entity) -> Vec<bevy::ecs::component::ComponentId> {
        let mut ids: Vec<_> = world.entity(entity).archetype().components().to_vec();
        ids.sort_unstable();
        ids
    }

    /// TWO VIEWS COME UP, EACH BOUND TO ITS OWN CAMERA.
    ///
    /// This is the claim the whole helper exists for, and every part of it can
    /// fail silently: two cameras both naming view 0 draws one view twice and
    /// looks like a working split until you read a nameplate; one camera left
    /// unlinked draws nothing and logs a refusal nobody watches; two views
    /// sharing a `LocalViewId` makes the render side's ordinal ambiguous.
    ///
    ///  and view 0 must be the PLUGIN'S view, not a third one. The plugin
    /// spawned `LocalViewId::FIRST` at build time; a helper that spawned its own
    /// id-0 view would leave three views in a two-view composition, and the
    /// extra one would silently make every unlinked camera in the app refuse.
    #[test]
    fn two_views_come_up_each_bound_to_its_own_camera() {
        let mut app = App::new();
        app.add_plugins(CameraObservationPlugin);
        let plugins_view = the_only_view(app.world_mut());

        let bound = compose_local_views(
            app.world_mut(),
            [LocalViewId(1), LocalViewId::FIRST],
            |_id| (ambition_platformer2d_shared_tangle::camera_layers::MainCamera,),
        );

        // Asked for out of order on purpose: the result is ascending by id, not
        // in call order and not in archetype order.
        assert_eq!(
            bound.iter().map(|row| row.id).collect::<Vec<_>>(),
            vec![LocalViewId::FIRST, LocalViewId(1)],
            "the composition's views must come back in ascending LocalViewId order"
        );
        assert_eq!(
            bound[0].view, plugins_view,
            "id 0 must ADOPT the view the plugin already spawned, not duplicate it"
        );
        assert_ne!(
            bound[0].view, bound[1].view,
            "two views that are one entity are one view"
        );
        assert_ne!(
            bound[0].camera, bound[1].camera,
            "each view needs its OWN camera; one camera cannot hold two transforms"
        );

        let views: Vec<Entity> = {
            let mut q = app.world_mut().query_filtered::<Entity, With<LocalView>>();
            q.iter(app.world()).collect()
        };
        assert_eq!(
            views.len(),
            2,
            "a two-view composition must end with exactly two views"
        );

        for row in &bound {
            assert_eq!(
                app.world().entity(row.camera).get::<PresentsView>(),
                Some(&PresentsView(row.view)),
                "camera for {:?} does not name its own view",
                row.id
            );
            assert_eq!(
                *app.world().entity(row.view).get::<LocalViewId>().unwrap(),
                row.id,
                "the view carries an id the caller did not ask for"
            );
        }

        //  the "N times what the single-view path produces" claim, asked
        // exhaustively rather than by re-listing the components by hand.
        assert_eq!(
            component_set(app.world(), bound[0].view),
            component_set(app.world(), bound[1].view),
            "the second view does not carry the same facts as the engine's own \
             single view — a fact present on one and missing on the other is not a \
             compile error, it is a view that silently drops out of the resolve"
        );

        // And the refusal rule is untouched: with two views, a camera naming
        // none still gets no answer.
        let on_hand = ViewsOnHand::survey(views.iter().copied());
        assert_eq!(
            on_hand.presented_by(None),
            None,
            "with several views an unlinked camera must still be refused"
        );
    }

    /// A COMPOSITION THAT ASKS FOR ONE VIEW GETS TODAY'S RESULT.
    ///
    /// The refusal rule is deliberately unchanged, so the thing that must not
    /// move is what an UNLINKED camera resolves to — that is what both shipped
    /// camera-spawn sites do, and it is the only observable difference a
    /// single-view host could suffer from this helper existing.
    #[test]
    fn asking_for_one_view_leaves_the_single_view_composition_alone() {
        let mut app = App::new();
        app.add_plugins(CameraObservationPlugin);
        let plugins_view = the_only_view(app.world_mut());
        let before = component_set(app.world(), plugins_view);

        let bound = compose_local_views(app.world_mut(), [LocalViewId::FIRST], |_id| {
            (ambition_platformer2d_shared_tangle::camera_layers::MainCamera,)
        });

        assert_eq!(bound.len(), 1);
        assert_eq!(
            bound[0].view, plugins_view,
            "asking for one view must adopt the only view, not add a second"
        );
        assert_eq!(
            the_only_view(app.world_mut()),
            plugins_view,
            "the composition still has exactly one view"
        );
        assert_eq!(
            component_set(app.world(), plugins_view),
            before,
            "adopting a view must not add to or remove from it"
        );

        // The single-view fallback — what `spawn_main_camera` and the app's
        // `scene_setup` rely on to bind at all.
        let on_hand = ViewsOnHand::survey([plugins_view]);
        assert_eq!(
            on_hand.presented_by(None),
            Some(plugins_view),
            "a camera naming no view must still take the only view"
        );
    }

    /// The frame policy is per-view state that a game can select.
    ///
    /// This is that policy having a home: writing the component is the selection.
    ///
    ///  the Gameplay-menu option now drives it too (`camera_reference_frame`
    /// → [`crate::camera_snapshot::CameraObservationPlugin`]), and this test is
    /// still the one that matters: the setting writes this COMPONENT, so the
    /// direct-write path stays the contract and nothing here has to be removed
    /// when views become indexed. See
    /// `the_gameplay_setting_selects_the_views_reference_frame` for the wiring.
    #[test]
    fn a_views_reference_frame_is_a_component_a_game_can_write() {
        let mut app = App::new();
        app.add_plugins(CameraObservationPlugin);
        let view = the_only_view(app.world_mut());

        assert_eq!(
            *app.world()
                .entity(view)
                .get::<CameraReferenceFrame>()
                .unwrap(),
            CameraReferenceFrame::WorldFixed,
            "a view that states nothing must present the way every room does today"
        );

        *app.world_mut()
            .entity_mut(view)
            .get_mut::<CameraReferenceFrame>()
            .unwrap() = CameraReferenceFrame::SubjectFrame;
        assert_eq!(
            *app.world()
                .entity(view)
                .get::<CameraReferenceFrame>()
                .unwrap(),
            CameraReferenceFrame::SubjectFrame
        );
    }

    /// The player's setting reaches the view — through the real plugin, not a
    /// hand-run system.
    ///
    ///  the component stays the selection (the test above pins that a game can
    /// still write it directly); this pins that the shipped Gameplay-menu option
    /// is wired to it, which is the half a "capability with zero adopters" would
    /// silently fail. Absent the settings resource nothing is forced, so the
    /// direct-write path keeps working.
    #[test]
    fn the_gameplay_setting_selects_the_views_reference_frame() {
        let mut app = App::new();
        app.add_plugins(CameraObservationPlugin);
        let view = the_only_view(app.world_mut());

        let mut settings = ambition_persistence::settings::UserSettings::default();
        settings.gameplay.camera_reference_frame = CameraReferenceFrame::SubjectFrame;
        app.insert_resource(settings);
        app.update();

        assert_eq!(
            *app.world()
                .entity(view)
                .get::<CameraReferenceFrame>()
                .unwrap(),
            CameraReferenceFrame::SubjectFrame,
            "choosing player-relative in the Gameplay menu did not reach the view"
        );

        app.world_mut()
            .resource_mut::<ambition_persistence::settings::UserSettings>()
            .gameplay
            .camera_reference_frame = CameraReferenceFrame::WorldFixed;
        app.update();
        assert_eq!(
            *app.world()
                .entity(view)
                .get::<CameraReferenceFrame>()
                .unwrap(),
            CameraReferenceFrame::WorldFixed,
            "switching back must return the view to world-fixed"
        );
    }

    ///  the write is conditional, and that is load-bearing. `is_changed()`
    /// ticks do not rewind, so a system that wrote the component every frame
    /// would report a fresh change on every replayed rollback tick.
    #[test]
    fn a_settled_reference_frame_is_not_rewritten_every_frame() {
        let mut app = App::new();
        app.add_plugins(CameraObservationPlugin);
        let view = the_only_view(app.world_mut());
        app.insert_resource(ambition_persistence::settings::UserSettings::default());

        app.update();
        let settled = app
            .world()
            .entity(view)
            .get_ref::<CameraReferenceFrame>()
            .unwrap()
            .last_changed();
        app.update();
        let after = app
            .world()
            .entity(view)
            .get_ref::<CameraReferenceFrame>()
            .unwrap()
            .last_changed();

        assert_eq!(
            settled, after,
            "the reference frame was rewritten on a frame where the setting did not \
             change, so every rollback resimulation would see it as freshly changed"
        );
    }

    /// View half, cut V5: while the seats' bodies are in two live rooms, each
    /// seat has a view, one column each; when they are in one room again the
    /// view the split opened closes and the host view is full again. The
    /// control: two seats in one live room share the one view.
    #[test]
    fn each_seat_has_a_view_while_the_seats_are_in_two_live_rooms() {
        use ambition_characters::control::{DrivingParticipant, PlayerSlot};
        use ambition_platformer2d_shared_tangle::lifecycle::{
            InRoomInstance, LiveRoomInstance, RoomInstanceRoot,
        };
        use bevy::ecs::system::RunSystemOnce as _;
        type Row = (u8, Option<u8>, Option<ViewPlacement>, bool);
        fn rows(world: &mut World) -> Vec<Row> {
            let mut rows: Vec<Row> = world
                .query_filtered::<(
                    &LocalViewId,
                    Option<&ViewParticipant>,
                    Option<&ViewPlacement>,
                    Has<SplitForLiveRoom>,
                ), With<LocalView>>()
                .iter(world)
                .map(|(id, seat, placement, opened)| (id.0, seat.map(|seat| seat.0 .0), placement.copied(), opened))
                .collect();
            rows.sort_by_key(|row| row.0);
            rows
        }
        let first = LiveRoomInstance::ACTIVATION;
        let second = first.next();
        let mut world = World::new();
        world.spawn((RoomInstanceRoot, first));
        world.spawn((LocalView, LocalViewId::FIRST));
        let alice = world
            .spawn((DrivingParticipant(PlayerSlot::PRIMARY), InRoomInstance(first)))
            .id();
        world.spawn((DrivingParticipant(PlayerSlot(1)), InRoomInstance(first)));
        let alone = vec![(0, None, None, false)];

        world.run_system_once(split_views_by_live_room).expect("the pass runs");
        assert_eq!(rows(&mut world), alone, "control: one live room shares one view");

        world.spawn((RoomInstanceRoot, second));
        world.entity_mut(alice).insert(InRoomInstance(second));
        let split = vec![
            (0, None, Some(ViewPlacement::column(0, 2)), false),
            (1, Some(1), Some(ViewPlacement::column(1, 2)), true),
        ];
        world.run_system_once(split_views_by_live_room).expect("the pass runs");
        world.run_system_once(split_views_by_live_room).expect("the pass runs");
        assert_eq!(rows(&mut world), split, "two live rooms: a view per seat, one column each");

        world.entity_mut(alice).insert(InRoomInstance(first));
        world.run_system_once(split_views_by_live_room).expect("the pass runs");
        assert_eq!(rows(&mut world), alone, "one live room again: the split closed");
    }
    /// The split pass over a world with two room roots: Bob (seat one) in the
    /// first live room, Alice (seat zero) in `alice_room`.
    mod ownership {
        use super::*;
        use ambition_characters::control::{DrivingParticipant, PlayerSlot};
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
        use bevy::ecs::system::RunSystemOnce as _;

        pub(super) struct Couch {
            pub world: World,
            pub alice: Entity,
            pub bob: Entity,
        }

        impl Couch {
            /// Two live rooms, the two seats together in the first.
            pub fn together() -> Self {
                let first = LiveRoomInstance::ACTIVATION;
                let mut world = World::new();
                world.spawn((RoomInstanceRoot, first));
                world.spawn((RoomInstanceRoot, first.next()));
                let alice = world
                    .spawn((DrivingParticipant(PlayerSlot::PRIMARY), InRoomInstance(first)))
                    .id();
                let bob = world
                    .spawn((DrivingParticipant(PlayerSlot(1)), InRoomInstance(first)))
                    .id();
                Self { world, alice, bob }
            }

            /// Alice goes to the second live room (`true`) or comes back.
            pub fn alice_leaves(&mut self, leaves: bool) {
                let first = LiveRoomInstance::ACTIVATION;
                let room = if leaves { first.next() } else { first };
                self.world.entity_mut(self.alice).insert(InRoomInstance(room));
            }

            /// Two passes: the second sees what the first one's commands made.
            pub fn pass(&mut self) {
                for _ in 0..2 {
                    self.world.run_system_once(split_views_by_live_room).expect("the pass runs");
                }
            }

            pub fn view_count(&mut self) -> usize {
                self.world.query_filtered::<(), With<LocalView>>().iter(&self.world).count()
            }

            /// The views the split opened, as the seats they follow.
            pub fn opened_for(&mut self) -> Vec<u8> {
                let mut seats: Vec<u8> = self
                    .world
                    .query_filtered::<&ViewParticipant, (With<LocalView>, With<SplitForLiveRoom>)>()
                    .iter(&self.world)
                    .map(|seat| seat.0 .0)
                    .collect();
                seats.sort_unstable();
                seats
            }
        }
    }

    /// THE SPLIT DOES NOT TAKE A PLACEMENT IT DID NOT WRITE.
    ///
    /// A composition placed its view: the top half, which is no column. While
    /// the seats are in two live rooms the split opens a view for the seat
    /// that has none, and it leaves the composition's placement as it is: not
    /// overwritten, and not marked as the split's. When the seats are in one
    /// room again the placement is still there. The split that wrote a column
    /// over it, marked it and then removed it at the merge left that view
    /// with no placement at all (review 2026-10-06, P2).
    #[test]
    fn the_split_leaves_a_placement_it_did_not_write() {
        let mut couch = ownership::Couch::together();
        let mut settings = ambition_persistence::settings::UserSettings::default();
        settings.video.local_view_layout = ambition_persistence::settings::video::LocalViewLayout::AlwaysSplit;
        couch.world.insert_resource(settings);
        couch.world.insert_resource(AdaptiveSplit::default());
        let top_half = ViewPlacement {
            min: ae::Vec2::ZERO,
            max: ae::Vec2::new(1.0, 0.5),
        };
        let host = couch.world.spawn((LocalView, LocalViewId::FIRST, top_half)).id();
        let host_row = |couch: &mut ownership::Couch| {
            (
                couch.world.get::<ViewPlacement>(host).copied(),
                couch.world.get::<PlacedByLiveRoomSplit>(host).is_some(),
            )
        };

        couch.alice_leaves(true);
        couch.pass();
        assert_eq!(couch.opened_for(), vec![1], "premise: the split is open, with a view for seat one");
        assert_eq!(
            host_row(&mut couch),
            (Some(top_half), false),
            "open: (the placement of the composition's view, whether the split marks it as its own)"
        );

        couch.alice_leaves(false);
        couch.pass();
        assert_eq!(couch.opened_for(), Vec::<u8>::new(), "premise: the split closed");
        assert_eq!(
            host_row(&mut couch),
            (Some(top_half), false),
            "closed: the composition's placement did not survive a split and a merge"
        );
    }

    #[test]
    fn fixed_split_returns_to_adaptive_distance_in_the_shared_view() {
        use ambition_persistence::settings::{video::LocalViewLayout, UserSettings};
        use crate::camera_snapshot::{CameraSnapshot2d, CameraViewport, ResolvedCameraFrame, ResolvedCameraSnapshot};
        let mut couch = ownership::Couch::together();
        let first = ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION;
        couch.world.entity_mut(couch.alice).insert(ae::BodyKinematics::default());
        couch.world.entity_mut(couch.bob).insert(ae::BodyKinematics {
            pos: ae::Vec2::new(0.0, 400.0), ..Default::default()
        });
        let view = couch.world.spawn((LocalView, LocalViewId::FIRST, ResolvedCameraSnapshot::default())).id();
        let mut settings = UserSettings::default();
        settings.video.local_view_layout = LocalViewLayout::AlwaysSplit;
        couch.world.insert_resource(settings);
        couch.world.insert_resource(AdaptiveSplit { merge_after: 0.0, ..Default::default() });
        let split = couch.world.register_system(split_views_by_live_room);
        couch.world.run_system(split).unwrap();
        assert_eq!(couch.view_count(), 2, "fixed split opens before any camera snapshot exists");

        couch.world.entity_mut(view).insert((
            CameraViewport { px: ae::Vec2::new(200.0, 600.0), origin_px: ae::Vec2::ZERO },
            ResolvedCameraSnapshot(Some(ResolvedCameraFrame {
                snapshot: CameraSnapshot2d {
                    requested_view: ae::Vec2::new(400.0, 200.0),
                    visible_view: ae::Vec2::new(400.0, 1200.0),
                    ..Default::default()
                },
                follow_world: ae::Vec2::ZERO,
                room: first,
            })),
        ));
        couch.world.run_system(split).unwrap();
        couch.world.resource_mut::<UserSettings>().video.local_view_layout = LocalViewLayout::Adaptive;
        couch.world.run_system(split).unwrap();
        assert_eq!(couch.view_count(), 2, "a split viewport must not enlarge the adaptive distance threshold");

        couch.world.entity_mut(couch.bob).insert(ae::BodyKinematics::default());
        couch.world.run_system(split).unwrap();
        assert_eq!(couch.view_count(), 1, "adaptive merges when the bodies are together");
        couch.world.resource_mut::<UserSettings>().video.local_view_layout = LocalViewLayout::AlwaysSplit;
        couch.world.run_system(split).unwrap();
        assert_eq!(couch.view_count(), 2, "fixed split stays open for nearby bodies");
        couch.world.despawn(couch.bob);
        couch.world.run_system(split).unwrap();
        assert_eq!(couch.view_count(), 1, "one participant returns to one view");
    }

    /// A VIEW THAT NAMES THE BODY OF A SEAT SHOWS THAT SEAT.
    ///
    /// A composition gave Bob's body its own view by name (`ViewSubject`).
    /// While the seats are in two live rooms, seat one has a view: that one.
    /// The split opens no second view of Bob. The control: a view that names
    /// a body that no seat drives shows no seat, and the split opens Bob's.
    #[test]
    fn a_view_that_names_the_body_of_a_seat_is_the_view_of_that_seat() {
        let mut couch = ownership::Couch::together();
        couch.world.spawn((LocalView, LocalViewId::FIRST));
        let bob = couch.bob;
        couch.world.spawn((LocalView, LocalViewId(1), ViewSubject(bob)));
        couch.alice_leaves(true);
        couch.pass();
        assert_eq!(
            (couch.view_count(), couch.opened_for()),
            (2, vec![]),
            "(views, seats the split opened a view for): Bob's body has a view by name, and the split opened another"
        );

        let mut couch = ownership::Couch::together();
        couch.world.spawn((LocalView, LocalViewId::FIRST));
        let prop = couch.world.spawn_empty().id();
        couch.world.spawn((LocalView, LocalViewId(1), ViewSubject(prop)));
        couch.alice_leaves(true);
        couch.pass();
        assert_eq!(
            (couch.view_count(), couch.opened_for()),
            (3, vec![1]),
            "control: a view of a body that no seat drives is not the view of seat one"
        );
    }

    /// A PLACEMENT THAT SOMEBODY ELSE WROTE OVER THE SPLIT'S IS THEIRS.
    ///
    /// The split wrote a column on the host view. A composition then wrote
    /// its own placement there. The split does not write its column back,
    /// and does not remove that placement when it closes.
    #[test]
    fn the_split_releases_a_placement_that_was_written_over() {
        let mut couch = ownership::Couch::together();
        let host = couch.world.spawn((LocalView, LocalViewId::FIRST)).id();
        couch.alice_leaves(true);
        couch.pass();
        assert_eq!(
            couch.world.get::<ViewPlacement>(host).copied(),
            Some(ViewPlacement::column(0, 2)),
            "premise: the split wrote the host view's column"
        );
        assert!(couch.world.get::<PlacedByLiveRoomSplit>(host).is_some(), "premise: and marked it");

        let theirs = ViewPlacement {
            min: ae::Vec2::new(0.25, 0.25),
            max: ae::Vec2::new(0.75, 0.75),
        };
        couch.world.entity_mut(host).insert(theirs);
        couch.pass();
        assert_eq!(
            (couch.world.get::<ViewPlacement>(host).copied(), couch.world.get::<PlacedByLiveRoomSplit>(host).is_some()),
            (Some(theirs), false),
            "open: the split wrote over, or still claims, a placement another writer set"
        );
        couch.alice_leaves(false);
        couch.pass();
        assert_eq!(
            couch.world.get::<ViewPlacement>(host).copied(),
            Some(theirs),
            "closed: the split removed a placement it did not write"
        );
    }
    #[test]
    fn a_leader_view_uses_the_declared_leader_across_rooms_and_releases_its_focus() {
        use bevy::ecs::system::RunSystemOnce as _;
        use ambition_platformer2d_session::party_travel::{PartyTravel, PartyTravelRules};
        use ambition_platformer2d_shared_tangle::lifecycle::SessionRoot;
        use ambition_persistence::settings::{UserSettings, video::LocalViewLayout};
        use ambition_characters::control::PlayerSlot;
        let mut couch = ownership::Couch::together();
        let mut party = PartyTravel::default();
        party.configure(PartyTravelRules { accept_preferences: true, leader: PlayerSlot(1), ..Default::default() }).unwrap();
        couch.world.spawn((SessionRoot(ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId(1)), party));
        let mut settings = UserSettings::default(); settings.video.local_view_layout = LocalViewLayout::FollowLeader;
        couch.world.insert_resource(settings);
        let view = couch.world.spawn((LocalView, LocalViewId::FIRST, ResolvedViewSubject::default())).id();
        couch.alice_leaves(true); couch.pass();
        assert_eq!(couch.view_count(), 1);
        assert_eq!(couch.world.get::<ViewParticipant>(view), Some(&ViewParticipant(PlayerSlot(1))));
        assert!(couch.world.get::<ViewPlacement>(view).is_none());
        couch.world.run_system_once(resolve_view_subjects).unwrap();
        assert_eq!(couch.world.get::<ResolvedViewSubject>(view).unwrap().0, Some(couch.bob));
        couch.world.resource_mut::<UserSettings>().video.local_view_layout = LocalViewLayout::Adaptive;
        couch.pass();
        assert_eq!(couch.view_count(), 2);
        assert!(couch.world.get::<PartyLeaderFocus>(view).is_none());
        assert!(couch.world.get::<ViewParticipant>(view).is_none());
    }

    #[test]
    fn a_leader_view_keeps_the_followers_hud_and_names_their_return_binding() {
        use bevy::ecs::system::RunSystemOnce as _;
        use ambition_characters::{actor::{BodyHealth, BodyWallet, Health}, control::{DrivingParticipant, PlayerSlot}};
        use ambition_platformer2d_session::{party_travel::{PartyTravel, PartyTravelRules}, participants::SessionParticipants};
        use ambition_platformer2d_shared_tangle::lifecycle::{SessionRoot, InRoomInstance, LiveRoomInstance};
        use crate::facts::{rebuild_view_hud_facts, rebuild_party_return_prompts, ViewHudFacts, ViewHudSeat, SharedViewHudFacts, PartyReturnPrompts};
        use crate::camera_snapshot::{ResolvedCameraFrame, CameraSnapshot2d};
        let mut app = App::new();
        app.init_resource::<ambition_input::SeatBindings>().init_resource::<PartyReturnPrompts>();
        let mut party = PartyTravel::default();
        party.configure(PartyTravelRules { return_to_leader: true, ..Default::default() }).unwrap();
        let mut admitted = SessionParticipants::default(); admitted.admit(PlayerSlot(0)); admitted.admit(PlayerSlot(1));
        app.world_mut().spawn((SessionRoot(ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId(1)), party, admitted));
        app.world_mut().spawn((ambition_input::InputParticipant::with_id(ambition_input::ParticipantId(1)),
            crate::fixture_catalog::recipe(ambition_input::PresetId::ArrowsZxc).build()));
        let room = LiveRoomInstance::ACTIVATION;
        let leader = app.world_mut().spawn((DrivingParticipant(PlayerSlot(0)), InRoomInstance(room),
            BodyWallet { balance: 7 }, BodyHealth::new(Health::new(5)),
            ae::BodyKinematics { material: Default::default(), pos: ae::Vec2::ZERO, vel: ae::Vec2::ZERO, canonical_size: ae::Vec2::splat(20.0), facing: 1.0 })).id();
        let follower = app.world_mut().spawn((DrivingParticipant(PlayerSlot(1)), InRoomInstance(room.next()),
            BodyWallet { balance: 9 }, BodyHealth::new(Health::new(5)),
            ae::BodyKinematics { material: Default::default(), pos: ae::Vec2::ZERO, vel: ae::Vec2::ZERO, canonical_size: ae::Vec2::splat(20.0), facing: 1.0 })).id();
        let view = app.world_mut().spawn((LocalView, LocalViewId::FIRST, PartyLeaderFocus(PlayerSlot(0)),
            ViewParticipant(PlayerSlot(0)), ResolvedViewSubject(Some(leader)), ViewHudFacts::default(), ViewHudSeat::default(),
            SharedViewHudFacts::default(), ResolvedCameraSnapshot(Some(ResolvedCameraFrame {
                snapshot: CameraSnapshot2d::default(), follow_world: ae::Vec2::ZERO, room,
            })))).id();
        app.world_mut().run_system_once(ambition_input::publish_seat_bindings).unwrap();
        app.world_mut().run_system_once(rebuild_view_hud_facts).unwrap();
        assert_eq!(app.world().get::<SharedViewHudFacts>(view).unwrap().0.iter().map(|(slot, facts)| (*slot, facts.balance)).collect::<Vec<_>>(),
            vec![(PlayerSlot(1), 9)]);
        app.world_mut().run_system_once(rebuild_party_return_prompts).unwrap();
        let expected = app.world().resource::<ambition_input::SeatBindings>().label(1, &ambition_input::InputAction::Reset).unwrap();
        assert_eq!(app.world().resource::<PartyReturnPrompts>().0.get(&PlayerSlot(1)), Some(&format!("{expected}: Return to leader")));
        app.world_mut().entity_mut(follower).insert(InRoomInstance(room));
        app.world_mut().run_system_once(rebuild_party_return_prompts).unwrap();
        assert!(app.world().resource::<PartyReturnPrompts>().0.is_empty());
    }

}
