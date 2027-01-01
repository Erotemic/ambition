//! Engine-side unified menu: the renderer-agnostic content model plus two
//! interchangeable presentations of it.
//!
//! This crate splits host-owned data from renderer-owned presentation. Hosts
//! build generic [`MenuPageModel`] / [`ItemsOnlyPageSpec`] values from their
//! own resources, then turn the [`MenuActionActivated`] messages this crate
//! emits into gameplay events. It never names `OwnedItems`, health, or player
//! components.
//!
//! Closing is a host action, not a separate channel: the host's own action
//! variant arrives on `MenuActionActivated` (for example
//! `game_shell/src/pause_menu.rs`'s `PauseEntry::Close`).
//!
//! This crate ships the flat tabbed [`render::bevy_ui`] renderer. The
//! bevy_lunex 3D OoT-style cube renderer is the optional
//! `ambition_menu_kaleidoscope` crate (E1e). Both consume the same page model.
//!
//! [`AmbitionInventoryUiPlugin`] installs only the renderer-agnostic
//! resources/messages, so a host can keep it even with no renderer enabled.

use bevy::prelude::{
    App, Component, Entity, IntoScheduleConfigs, Message, MessageWriter, On, Plugin, Query,
    Resource, SystemSet, Update, Vec2,
};

pub mod backend;
pub mod map;
pub mod render;

/// A normalized page-space rectangle.
///
/// Coordinates are percentages in the page's local 2D layout space. `(0, 0)` is
/// the top-left corner and `(100, 100)` is the bottom-right corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl MenuRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn inset(self, amount: f32) -> Self {
        Self {
            x: self.x + amount,
            y: self.y + amount,
            w: self.w - amount * 2.0,
            h: self.h - amount * 2.0,
        }
    }
}

/// Renderer-independent color token.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl MenuColor {
    pub const TRANSPARENT: Self = Self::rgba(0.0, 0.0, 0.0, 0.0);
    pub const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);
    pub const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);
    pub const BLUE_PANEL: Self = Self::rgba(0.03, 0.05, 0.16, 0.94);

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
}

/// A role of the theme ([`ui_theme::UiColors`]) as the colour of a page node.
impl From<ui_theme::Ink> for MenuColor {
    fn from([r, g, b, a]: ui_theme::Ink) -> Self {
        Self { r, g, b, a }
    }
}

/// The colours of menus by role, which each game can state.
pub use ambition_platformer2d_world::ui_theme;

/// Text alignment independent of the concrete renderer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuTextAlign {
    Left,
    Center,
    Right,
}

/// Broad semantic class for controls.
///
/// A renderer may style these differently, and a navigation policy may use this
/// to decide whether a control participates in focus, hover, or scroll.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuControlKind {
    Tab,
    Slot,
    Item,
    Action,
    PopupAction,
    OptionToggle,
    OptionChoice,
    MapMarker,
    Scrollbar,
    PopupPanel,
    Decoration,
}

/// A single page node.
///
/// `Action` is generic so games can use their own enum instead of string
/// callbacks. `Control::icon` is an optional asset path, relative to Bevy's
/// asset root.
///
/// `PartialEq` is a renderer contract: the kaleidoscope compares each node of a
/// new page with the node the live entity was drawn from and rewrites only the
/// nodes that differ. Equal values must draw the same thing.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuNode<Action> {
    Panel {
        rect: MenuRect,
        color: MenuColor,
        action: Option<Action>,
        layer: Option<f32>,
    },
    Text {
        x: f32,
        y: f32,
        /// Maximum font size as a percent of page height.
        /// Text size and node positions use the same page dimensions.
        size: f32,
        text: String,
        align: MenuTextAlign,
        color: MenuColor,
    },
    /// A text node whose string the host fills in place (tagged with
    /// [`MenuDynamicText`]). Spawned empty; the host rewrites it by `slot` on
    /// cursor change, so cursor-dependent text needs no face rebuild.
    DynamicText {
        slot: u32,
        x: f32,
        y: f32,
        /// Maximum size as in [`MenuNode::Text`].
        size: f32,
        align: MenuTextAlign,
        color: MenuColor,
    },
    /// A picture, stretched to `rect` (the caller keeps its aspect). Pure
    /// decoration: it takes no cursor and no click.
    Image {
        rect: MenuRect,
        image: MenuImage,
        /// The part of the picture to show. `None` shows all of it.
        part: Option<MenuImagePart>,
        /// Its place among the layered panels, as in [`MenuNode::Panel`].
        layer: Option<f32>,
    },
    Control {
        rect: MenuRect,
        kind: MenuControlKind,
        label: String,
        detail: Option<String>,
        icon: Option<String>,
        /// The part of the icon's image to draw, as x, y, width and height in
        /// pixels. `None` draws the whole image. The cube draws the whole image.
        icon_crop: Option<(u32, u32, u32, u32)>,
        selected: bool,
        important: bool,
        action: Option<Action>,
        /// Drawn as not available (greyed out), but it STILL TAKES THE
        /// CURSOR: a renderer draws the focus highlight and the selection
        /// corners on it, and its action, if any, is the host's to answer.
        /// Jon, 2026-10-30: "make sure that there is a cursor ... even if you
        /// can't equip the item / it is grayed out, just so the player can
        /// see where their cursor is." A control with NO action is the other
        /// kind of grey: it is not focusable at all.
        dimmed: bool,
        /// Scrollbar thumb geometry, as fractions `0..=1` of the track. Used
        /// only by a [`MenuControlKind::Scrollbar`] control; `None` draws no
        /// thumb. The host computes it; the renderer draws a dim track with a
        /// brighter thumb.
        thumb: Option<ScrollThumb>,
    },
}

/// Where the pixels of a picture come from.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuImage {
    /// An asset path.
    Path(String),
    /// A picture that the game drew.
    Drawn(bevy::asset::Handle<bevy::image::Image>),
}

impl<T: Into<String>> From<T> for MenuImage {
    fn from(path: T) -> Self {
        Self::Path(path.into())
    }
}

impl MenuImage {
    pub fn load(&self, assets: &bevy::asset::AssetServer) -> bevy::asset::Handle<bevy::image::Image> {
        match self {
            Self::Path(path) => assets.load(path.clone()),
            Self::Drawn(image) => image.clone(),
        }
    }
}

/// A part of a picture, in pixels of the picture, and the size of all of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuImagePart {
    pub rect: bevy::math::Rect,
    pub of: bevy::math::Vec2,
}

impl MenuImagePart {
    /// Cell `index` of a strip of `count` square cells, each `width` pixels.
    pub fn column(index: u32, count: u32, width: u32) -> Self {
        let width = width as f32;
        let x = index as f32 * width;
        Self {
            rect: bevy::math::Rect::new(x, 0.0, x + width, width),
            of: bevy::math::Vec2::new(count as f32 * width, width),
        }
    }
}

/// Scrollbar thumb geometry as track fractions in `0..=1`: `start` is the
/// thumb top from the track top, `size` the thumb height (visible / total).
/// `size >= 1.0` means the list fits; the host emits a thumb only when the
/// list scrolls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollThumb {
    pub start: f32,
    pub size: f32,
}

/// Resolve a [`ScrollThumb`] into `(top_fraction, height_fraction)` in
/// `[0, 1]` for a vertical track. The height is at least 8% of the track so it
/// stays grabbable, and the thumb travels the remaining `1 - height`.
pub fn scrollbar_thumb_layout(thumb: ScrollThumb) -> (f32, f32) {
    let start = thumb.start.clamp(0.0, 1.0);
    let size = thumb.size.clamp(0.08, 1.0);
    let travel = (1.0 - size).max(0.0);
    (start * travel, size)
}

/// Map a pointer's position along a scrollbar track to a `0..=1` drag
/// fraction (0 = top, 1 = bottom). `None` if the track has no height yet.
pub fn scrollbar_fraction_from_rect(
    track_top_y: f32,
    track_height: f32,
    pointer_y: f32,
) -> Option<f32> {
    if track_height <= f32::EPSILON {
        return None;
    }
    Some(((pointer_y - track_top_y) / track_height).clamp(0.0, 1.0))
}

/// Backend-agnostic scroll-drag channel.
///
/// A renderer emits [`MenuScrollDragged`] with a fraction in `0..=1` (0 = top
/// of the track, 1 = bottom). The host maps it to its own scroll range. Both
/// the bevy_ui grid and the kaleidoscope cube publish this message.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct MenuScrollDragged {
    pub menu: Entity,
    /// Drag position along the track, `0.0` (top) .. `1.0` (bottom).
    pub fraction: f32,
}

/// A menu's drag state, kept across scrollbar widget rebuilds.
#[derive(Component, Default)]
pub struct ScrollbarDragState {
    pub pressed_by: Option<bevy::picking::pointer::PointerId>,
    /// Track screen rect (top edge and height, logical px), cached at press.
    /// The track does not move during a drag, and a respawned track reads as
    /// zero for a frame, so the tracker maps the pointer against this cache.
    pub track_top_y: f32,
    pub track_height: f32,
}

/// Geometry publishers run before the shared scroll-motion reader.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum MenuScrollGeometry {
    Layout,
    Projection,
}

/// Shared pointer release and motion for every menu renderer.
pub struct MenuScrollInteractionPlugin;

impl Plugin for MenuScrollInteractionPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            Update,
            (MenuScrollGeometry::Layout, MenuScrollGeometry::Projection).chain(),
        );
        app.add_message::<MenuScrollDragged>()
            .add_observer(release_menu_scroll_drag)
            .add_systems(
                Update,
                emit_menu_scroll_drag
                    .after(MenuScrollGeometry::Projection)
                    .in_set(render::bevy_ui::BevyUiMenuInteractionSet),
            );
    }
}

/// Install the shared drag reader once, even when both renderers are present.
pub fn install_menu_scroll_interactions(app: &mut App) {
    if !app.is_plugin_added::<MenuScrollInteractionPlugin>() {
        app.add_plugins(MenuScrollInteractionPlugin);
    }
}

fn release_menu_scroll_drag(
    release: On<bevy::picking::events::Pointer<bevy::picking::events::Release>>,
    mut states: Query<&mut ScrollbarDragState>,
) {
    for mut drag in &mut states {
        if drag.pressed_by == Some(release.pointer_id) {
            drag.pressed_by = None;
        }
    }
}

fn emit_menu_scroll_drag(
    pointers: Query<(
        &bevy::picking::pointer::PointerId,
        &bevy::picking::pointer::PointerLocation,
    )>,
    states: Query<(Entity, &ScrollbarDragState)>,
    mut out: MessageWriter<MenuScrollDragged>,
) {
    for (menu, drag) in &states {
        let Some(held) = drag.pressed_by else {
            continue;
        };
        let Some(loc) = pointers
            .iter()
            .find(|(id, _)| **id == held)
            .and_then(|(_, loc)| loc.location())
        else {
            continue;
        };
        if let Some(fraction) =
            scrollbar_fraction_from_rect(drag.track_top_y, drag.track_height, loc.position.y)
        {
            out.write(MenuScrollDragged { menu, fraction });
        }
    }
}

impl<Action> MenuNode<Action> {
    pub fn action(&self) -> Option<&Action> {
        match self {
            Self::Panel { action, .. } | Self::Control { action, .. } => action.as_ref(),
            Self::Text { .. } | Self::DynamicText { .. } | Self::Image { .. } => None,
        }
    }

    pub fn action_mut(&mut self) -> Option<&mut Action> {
        match self {
            Self::Panel { action, .. } | Self::Control { action, .. } => action.as_mut(),
            Self::Text { .. } | Self::DynamicText { .. } | Self::Image { .. } => None,
        }
    }

    pub fn rect(&self) -> Option<MenuRect> {
        match self {
            Self::Panel { rect, .. } | Self::Control { rect, .. } | Self::Image { rect, .. } => Some(*rect),
            Self::Text { .. } | Self::DynamicText { .. } => None,
        }
    }

    pub fn is_actionable(&self) -> bool {
        self.action().is_some()
    }
}

/// Full data description for one visible page/face of the cube menu.
///
/// `PartialEq` has the same renderer contract as [`MenuNode`]'s: equal models
/// draw the same face, so a renderer may keep a live face.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuPageModel<PageId, Action> {
    pub id: PageId,
    pub title: String,
    pub background: MenuColor,
    pub nodes: Vec<MenuNode<Action>>,
    /// Where each cover starts in `nodes` ([`Self::cover`]).
    pub covers: Vec<usize>,
}

impl<PageId, Action> MenuPageModel<PageId, Action> {
    pub fn new(id: PageId, title: impl Into<String>, background: MenuColor) -> Self {
        Self {
            id,
            title: title.into(),
            background,
            nodes: Vec::new(),
            covers: Vec::new(),
        }
    }

    /// Draw each node that comes after this in front of each node that came
    /// before it, text and controls too. A popup starts with a cover.
    ///
    /// Inside one sheet a renderer orders nodes by their kind: panels by their
    /// layer, then controls, then text. That order cannot put a control over a
    /// label, so a thing that opens over the page needs a sheet of its own.
    pub fn cover(&mut self) {
        if self.covers.last() != Some(&self.nodes.len()) {
            self.covers.push(self.nodes.len());
        }
    }

    /// How many covers are under the node at `index`.
    pub fn sheet_of(&self, index: usize) -> usize {
        self.covers.partition_point(|&start| start <= index)
    }

    pub fn panel(&mut self, rect: MenuRect, color: MenuColor, action: Option<Action>) {
        self.nodes.push(MenuNode::Panel { rect, color, action, layer: None });
    }

    /// Draw an ordered panel. Larger values in the range 0 to 1 draw in front.
    pub fn layered_panel(&mut self, rect: MenuRect, color: MenuColor, action: Option<Action>, layer: f32) {
        self.nodes.push(MenuNode::Panel { rect, color, action, layer: Some(layer.clamp(0.0, 1.0)) });
    }

    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        text: impl Into<String>,
        align: MenuTextAlign,
        color: MenuColor,
    ) {
        self.nodes.push(MenuNode::Text {
            x,
            y,
            size,
            text: text.into(),
            align,
            color,
        });
    }

    /// A picture at `rect` (see [`MenuNode::Image`]).
    pub fn image(&mut self, rect: MenuRect, image: impl Into<MenuImage>) {
        self.nodes.push(MenuNode::Image {
            rect,
            image: image.into(),
            part: None,
            layer: None,
        });
    }

    /// A part of a picture among the layered panels (see [`Self::layered_panel`]).
    pub fn layered_image(&mut self, rect: MenuRect, image: MenuImage, part: Option<MenuImagePart>, layer: f32) {
        self.nodes.push(MenuNode::Image {
            rect,
            image,
            part,
            layer: Some(layer.clamp(0.0, 1.0)),
        });
    }

    /// A host-filled text line (see [`MenuNode::DynamicText`] /
    /// [`MenuDynamicText`]). Spawned empty; the host rewrites it by `slot`.
    pub fn dynamic_text(
        &mut self,
        slot: u32,
        x: f32,
        y: f32,
        size: f32,
        align: MenuTextAlign,
        color: MenuColor,
    ) {
        self.nodes.push(MenuNode::DynamicText {
            slot,
            x,
            y,
            size,
            align,
            color,
        });
    }

    pub fn control(
        &mut self,
        rect: MenuRect,
        kind: MenuControlKind,
        label: impl Into<String>,
        detail: Option<String>,
        selected: bool,
        important: bool,
        action: Option<Action>,
    ) {
        self.control_with_icon(
            rect,
            kind,
            label,
            detail,
            Option::<String>::None,
            selected,
            important,
            action,
        );
    }

    pub fn control_with_icon<I>(
        &mut self,
        rect: MenuRect,
        kind: MenuControlKind,
        label: impl Into<String>,
        detail: Option<String>,
        icon: Option<I>,
        selected: bool,
        important: bool,
        action: Option<Action>,
    ) where
        I: Into<String>,
    {
        self.nodes.push(MenuNode::Control {
            rect,
            kind,
            label: label.into(),
            detail,
            icon: icon.map(Into::into),
            icon_crop: None,
            selected,
            important,
            action,
            dimmed: false,
            thumb: None,
        });
    }

    /// A row with a picture at its left and its label beside the picture.
    /// `crop` is the picture's part of `image`, as in [`MenuNode::Control`].
    pub fn picture_row(
        &mut self,
        rect: MenuRect,
        label: impl Into<String>,
        image: Option<String>,
        crop: Option<(u32, u32, u32, u32)>,
        action: Option<Action>,
    ) {
        self.nodes.push(MenuNode::Control {
            rect,
            kind: MenuControlKind::Action,
            label: label.into(),
            detail: None,
            icon: image,
            icon_crop: crop,
            selected: false,
            important: false,
            action,
            dimmed: false,
            thumb: None,
        });
    }

    /// Emit a draggable [`MenuControlKind::Scrollbar`] control that covers
    /// `rect` (the full track). `thumb_start` / `thumb_size` are track
    /// fractions in `0..=1` (top / height), computed by the host. The renderer
    /// owns the visuals and the drag. No `action`: the drag is the interaction.
    pub fn scrollbar(&mut self, rect: MenuRect, thumb_start: f32, thumb_size: f32) {
        self.nodes.push(MenuNode::Control {
            rect,
            kind: MenuControlKind::Scrollbar,
            label: String::new(),
            detail: None,
            icon: None,
            icon_crop: None,
            selected: false,
            important: false,
            action: None,
            dimmed: false,
            thumb: Some(ScrollThumb {
                start: thumb_start,
                size: thumb_size,
            }),
        });
    }

    pub fn actionable_nodes(&self) -> impl Iterator<Item = &MenuNode<Action>> {
        self.nodes.iter().filter(|node| node.is_actionable())
    }
}

/// Host-facing lifecycle/effect hook.
///
/// The UI layer queues these events; an Ambition integration can drain the
/// queue to play SFX, pause gameplay, or muffle music.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuShellEffect {
    Opening,
    Opened,
    Closing,
    Closed,
    PageChanged,
    Navigate,
    Activate,
    Cancel,
}

/// Queue of shell effects generated by the menu module.
///
/// Audio and music behavior is left to the host.
#[derive(Resource, Default, Clone, Debug)]
pub struct MenuShellEffects {
    pub pending: Vec<MenuShellEffect>,
}

impl MenuShellEffects {
    pub fn push(&mut self, effect: MenuShellEffect) {
        self.pending.push(effect);
    }

    pub fn drain(&mut self) -> impl Iterator<Item = MenuShellEffect> + '_ {
        self.pending.drain(..)
    }
}

/// Coarse lifecycle phase derived from a shell's openness and target state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuShellPhase {
    Closed,
    Opening,
    Open,
    Closing,
}

/// Configurable touch policy for game-friendly menus.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TouchActivationPolicy {
    ActivateOnFirstTap,
    SelectThenTap,
}

/// Pointer/touch gesture affordances supported by the menu shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MenuGesturePolicy {
    pub swipe_pages: bool,
    pub drag_off_cancels: bool,
    pub drag_scroll_panes: bool,
}

impl Default for MenuGesturePolicy {
    fn default() -> Self {
        Self {
            swipe_pages: true,
            drag_off_cancels: true,
            drag_scroll_panes: true,
        }
    }
}

/// Optional plugin marker for host games that want a single import point.
///
/// The Lunex renderer is optional. This plugin installs only the
/// renderer-agnostic resources and messages, so it is safe with no renderer.
pub struct AmbitionInventoryUiPlugin;

impl Plugin for AmbitionInventoryUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MenuShellEffects>();
    }
}

/// High-level shell animation style.
///
/// Keep the nostalgic OoT-inspired page fold opt-in at the reusable API level.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MenuOpenCloseStyle {
    #[default]
    SmoothScale,
    OotPageFold,
}

/// Reusable selection rendering hint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuSelectionEffect {
    Fill,
    Outline,
    CornerBrackets {
        corner_len_pct: f32,
        thickness_pct: f32,
    },
}

impl Default for MenuSelectionEffect {
    fn default() -> Self {
        Self::CornerBrackets {
            corner_len_pct: 24.0,
            thickness_pct: 4.0,
        }
    }
}

/// Cube/page geometry shared by renderers that want an OoT-like four-page room.
///
/// `page_width = 2 * page_radius` is the important source-derived relationship:
/// adjacent faces meet at visible cube edges instead of floating apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuCubeGeometry {
    pub page_radius: f32,
    pub page_width: f32,
    pub page_height: f32,
    pub camera_distance: f32,
    pub camera_y: f32,
    pub look_y: f32,
}

impl MenuCubeGeometry {
    /// The cube camera's VERTICAL field of view (radians).
    pub const CAMERA_FOV_RADIANS: f32 = core::f32::consts::FRAC_PI_4; // 45°

    /// Fraction of the half-screen height that the active face's top edge
    /// reaches; the rest is margin. `0.80` gives about 20% margin. The camera
    /// distance is derived from this, so the margin holds when the face aspect
    /// or page size changes.
    pub const TARGET_FACE_FILL: f32 = 0.80;

    pub fn oot_like(page_radius: f32) -> Self {
        let page_width = page_radius * 2.0;
        let page_height = page_width * (160.0 / 240.0);
        let face_half_height = page_height * 0.5;
        // The active face is at z = +page_radius and the camera at
        // z = −camera_distance, so the distance is their sum. For a
        // vertical-FOV perspective camera the face top reaches
        //     fill = face_half_height / (distance · tan(fov/2))
        // of the half-screen height. Solve for the distance that gives
        // `TARGET_FACE_FILL`, then derive the camera offset.
        let distance =
            face_half_height / (Self::TARGET_FACE_FILL * (Self::CAMERA_FOV_RADIANS * 0.5).tan());
        Self {
            page_radius,
            page_width,
            page_height,
            camera_distance: distance - page_radius,
            camera_y: 0.0,
            look_y: 0.0,
        }
    }
}

impl Default for MenuCubeGeometry {
    fn default() -> Self {
        Self::oot_like(2.85)
    }
}

/// Marker for the root entity that owns a menu shell / menu room.
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AmbitionMenuRoot;

/// The stable menu entity that owns a rendered node.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuSurface(pub Entity);

/// Pointer state for one menu, independent of its current widgets.
#[derive(Component)]
#[require(ScrollbarDragState, MenuTabInteraction)]
pub struct MenuInteraction<Action> {
    pub(crate) arm: ambition_ui_nav::PressArm<MenuFocusKey>,
    pub(crate) armed: Option<Action>,
    /// The control that waits for its second tap, with its action: a list that
    /// scrolls puts another action in the same place.
    pub(crate) confirm_armed: Option<(MenuFocusKey, Action)>,
    pub(crate) preview: Option<Action>,
    pub(crate) bounds: Option<PointerTapBounds>,
    pointer: Option<bevy::picking::pointer::PointerId>,
    suppressed: Vec<bevy::picking::pointer::PointerId>,
}

impl<Action> Default for MenuInteraction<Action> {
    fn default() -> Self {
        Self {
            arm: Default::default(),
            armed: None,
            confirm_armed: None,
            preview: None,
            bounds: None,
            pointer: None,
            suppressed: Vec::new(),
        }
    }
}

impl<Action> MenuInteraction<Action> {
    /// Start a gesture from one rendered control.
    pub fn press_pointer(
        &mut self,
        pointer: bevy::picking::pointer::PointerId,
        focus: MenuFocusKey,
        action: Action,
        position: Vec2,
    ) -> bool
    where
        Action: PartialEq,
    {
        if self.suppressed.contains(&pointer) {
            return false;
        }
        if self.confirm_armed.as_ref().is_some_and(|(at, waits)| *at != focus || *waits != action) {
            self.confirm_armed = None;
        }
        self.bounds = None;
        self.pointer = Some(pointer);
        self.arm.press(focus, Some(position));
        self.armed = Some(action);
        true
    }

    /// Give this press to a gesture. The pointer can tap again after release.
    pub fn suppress_pointer(&mut self, pointer: bevy::picking::pointer::PointerId) {
        self.cancel_pointer(pointer);
        self.suppressed.push(pointer);
    }

    /// End suppression after the input source reports a release or cancel.
    pub fn clear_pointer_suppression(&mut self, pointer: bevy::picking::pointer::PointerId) {
        self.suppressed.retain(|id| *id != pointer);
    }

    /// Motion from another pointer cannot cancel this gesture.
    pub fn move_pointer(&mut self, pointer: bevy::picking::pointer::PointerId, position: Vec2) {
        if self.pointer == Some(pointer) {
            self.arm.moved(Some(position));
        }
    }

    /// Whether a pointer that is down still waits for its release.
    pub(crate) fn holds_a_pointer(&self) -> bool {
        self.pointer.is_some() || !self.suppressed.is_empty()
    }

    /// Finish the matching gesture, including a release after a widget rebuild.
    pub fn release_pointer(
        &mut self,
        pointer: bevy::picking::pointer::PointerId,
    ) -> Option<Action> {
        self.clear_pointer_suppression(pointer);
        if self.pointer != Some(pointer) {
            return None;
        }
        self.pointer = None;
        self.bounds = None;
        let released = self.arm.release_anywhere();
        let armed = self.armed.take();
        released.and(armed)
    }

    /// Cancel only the gesture that belongs to this pointer.
    pub(crate) fn cancel_pointer(&mut self, pointer: bevy::picking::pointer::PointerId) {
        self.clear_pointer_suppression(pointer);
        if self.pointer == Some(pointer) {
            self.pointer = None;
            self.bounds = None;
            self.arm.clear();
            self.armed = None;
        }
    }
}

#[derive(Component, Default)]
pub(crate) struct MenuTabInteraction {
    pub(crate) arm: ambition_ui_nav::RowPress,
    pub(crate) pointer: Option<bevy::picking::pointer::PointerId>,
    pub(crate) bounds: Option<PointerTapBounds>,
}

/// The pressed control's display bounds, independent of its entity lifetime.
#[derive(Clone)]
pub(crate) struct PointerTapBounds {
    pub rect: bevy::math::Rect,
    pub target: bevy::camera::NormalizedRenderTarget,
}

impl PointerTapBounds {
    pub(crate) fn contains(&self, location: &bevy::picking::pointer::Location) -> bool {
        self.target == location.target && self.rect.contains(location.position)
    }
}

/// ECS component attached to a rendered menu page/face.
#[derive(Component, Clone, Debug, Eq, PartialEq)]
pub struct AmbitionMenuPage<PageId> {
    pub id: PageId,
    pub active: bool,
}

/// Stable navigation identity for focusable controls.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct MenuFocusKey {
    pub row: i32,
    pub col: i32,
    pub order: i32,
}

impl MenuFocusKey {
    /// The key of the control at `rect`. Each renderer and each host makes its
    /// keys here, so a cursor key addresses the same control in all of them.
    ///
    /// A step zone (`OptionChoice`) can lie on the left edge of its row. Its
    /// own `order` keeps the two apart.
    pub fn of(kind: MenuControlKind, rect: MenuRect) -> Self {
        Self {
            row: (rect.y * 10.0).round() as i32,
            col: (rect.x * 10.0).round() as i32,
            order: (rect.y * 100.0 + rect.x).round() as i32 + i32::from(kind == MenuControlKind::OptionChoice),
        }
    }
}

/// ECS component attached to rendered controls.
///
/// Controls in the world carry their semantic action and kind as components,
/// so hover, focus, accessibility, and other input can be ECS systems.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(AnyMenuControl)]
pub struct AmbitionMenuControl<Action> {
    pub kind: MenuControlKind,
    pub action: Option<Action>,
    pub focus: MenuFocusKey,
}

/// On every [`AmbitionMenuControl`], whatever its action type: a system can ask
/// whether any menu control exists without naming the host's action.
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AnyMenuControl;

/// Runtime visual state for a control.
///
/// Changes often (hover, focus, touch, gamepad), while page data stays stable.
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MenuVisualState {
    pub hovered: bool,
    pub focused: bool,
    pub selected: bool,
    pub pressed: bool,
    pub disabled: bool,
    /// Greyed out but focusable (`MenuNode::Control::dimmed`): drawn dim
    /// while the cursor is elsewhere, and highlighted when it is here.
    pub dimmed: bool,
    /// The control's authored emphasis. Not runtime state, but kept here so
    /// this component holds everything `control_bg` needs and a restyle does
    /// not read page data.
    pub important: bool,
}

/// Marks a text node whose content the host fills in place, not baked into
/// page data. The page model stays cursor-independent, so a mouse move does
/// not respawn controls and drop a `Pointer<Click>`. The host rewrites the
/// focused item's description by `slot`.
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MenuDynamicText {
    /// Stable identifier the host uses to address this text line in place.
    pub slot: u32,
}

/// The live string for a [`MenuDynamicText`] line. The host writes a plain
/// `String`; each renderer copies it into its text component on change.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuDynamicTextContent(pub String);

/// ECS metadata for a scrollable viewport.
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MenuScrollPane {
    pub first_visible: usize,
    pub visible_rows: usize,
    pub total_rows: usize,
}

/// Renderer-independent active page set.
///
/// Attach this component to the menu entity. The host publishes page data;
/// renderers read it without changing the model.
#[derive(Component, Clone, Debug)]
#[require(MenuInteraction<Action>)]
pub struct ActiveMenuPages<PageId, Action: Send + Sync + 'static> {
    pub pages: Vec<MenuPageModel<PageId, Action>>,
    pub active: Option<PageId>,
    pub visible: bool,
    pub version: u64,
}

impl<PageId, Action: Send + Sync + 'static> Default for ActiveMenuPages<PageId, Action> {
    fn default() -> Self {
        Self {
            pages: Vec::new(),
            active: None,
            visible: false,
            version: 0,
        }
    }
}

impl<PageId, Action: Send + Sync + 'static> ActiveMenuPages<PageId, Action> {
    pub fn replace_pages(&mut self, pages: Vec<MenuPageModel<PageId, Action>>, active: PageId) {
        self.pages = pages;
        self.active = Some(active);
        self.version = self.version.wrapping_add(1);
    }
}

/// A host-defined action was activated by the menu.
///
/// The host maps this back to its item/use/equip effects. This crate does not
/// know about `OwnedItems`, health, mana, or player components.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct MenuActionActivated<Action> {
    pub menu: Entity,
    pub action: Action,
}

/// Which of a menu's actions are destructive enough to want a confirm tap.
///
/// `MenuTapMode::SingleTapWithDestructiveGuard` (the default) asks for a
/// second tap only on these rows. Destructiveness belongs to the action, not
/// the drawn rect, so it is one registration per menu. When absent, nothing is
/// guarded.
#[derive(Resource)]
pub struct MenuDestructiveActions<Action> {
    pub is_destructive: fn(&Action) -> bool,
}

impl<Action> MenuDestructiveActions<Action> {
    pub fn new(is_destructive: fn(&Action) -> bool) -> Self {
        Self { is_destructive }
    }
}

/// A tab in the flat Bevy-UI renderer was activated by pointer or touch.
///
/// Tabs are renderer structure, not host actions, so this message is not
/// generic. The host decides what switching to `index` means.
#[derive(Message, Clone, Copy, Debug, Eq, PartialEq)]
pub struct MenuTabActivated {
    pub menu: Entity,
    pub index: usize,
}

/// A host-defined action is currently hovered or focused.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct MenuActionPreviewed<Action> {
    pub menu: Entity,
    pub action: Action,
}

/// Stable slot identity for an items-only inventory page.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct InventorySlotId(pub usize);

/// Host-provided description of one inventory slot.
///
/// The action is generic and optional. An unowned or `disabled` cell is drawn
/// greyed out (`MenuNode::Control::dimmed`) and KEEPS its action, so the
/// cursor can land on it and is drawn there: the player always sees where the
/// cursor is. The host answers that action (for an unowned item: "not
/// found", and nothing changes).
#[derive(Clone, Debug, PartialEq)]
pub struct InventoryItemNode<Action> {
    pub slot: InventorySlotId,
    pub label: String,
    pub detail: Option<String>,
    /// The state of a thing the player keeps, such as ON or LOCKED. It is the
    /// cell's whole detail line.
    pub state: Option<String>,
    pub icon: Option<String>,
    pub count: Option<u32>,
    /// Host-facing verb shown in detail text, e.g. "Use", "Equip", or "Unequip".
    pub action_label: Option<String>,
    /// Human-readable equipment slot name, e.g. "held item" or "body".
    ///
    /// Display-only. The host is the authority for conflicts, capacity, and
    /// side effects.
    pub equip_slot_label: Option<String>,
    /// Optional host-computed note such as "will replace Axe".
    pub equip_conflict: Option<String>,
    pub owned: bool,
    pub equipped: bool,
    pub selected: bool,
    pub disabled: bool,
    pub important: bool,
    pub action: Option<Action>,
}

impl<Action> InventoryItemNode<Action> {
    pub fn new(slot: usize, label: impl Into<String>) -> Self {
        Self {
            slot: InventorySlotId(slot),
            label: label.into(),
            detail: None,
            state: None,
            icon: None,
            count: None,
            action_label: None,
            equip_slot_label: None,
            equip_conflict: None,
            owned: true,
            equipped: false,
            selected: false,
            disabled: false,
            important: false,
            action: None,
        }
    }

    pub fn unowned(slot: usize, label: impl Into<String>) -> Self {
        Self {
            owned: false,
            disabled: true,
            ..Self::new(slot, label)
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn count(mut self, count: u32) -> Self {
        self.count = Some(count);
        self
    }

    pub fn action_label(mut self, label: impl Into<String>) -> Self {
        self.action_label = Some(label.into());
        self
    }

    pub fn equip_slot_label(mut self, label: impl Into<String>) -> Self {
        self.equip_slot_label = Some(label.into());
        self
    }

    pub fn equip_conflict(mut self, note: impl Into<String>) -> Self {
        self.equip_conflict = Some(note.into());
        self
    }

    /// Show `state` as the cell's detail line: in the accent when it is `on`,
    /// and greyed out when it is not.
    pub fn state(mut self, state: impl Into<String>, on: bool) -> Self {
        self.state = Some(state.into());
        self.important |= on;
        self.disabled |= !on;
        self
    }

    pub fn equipped(mut self, equipped: bool) -> Self {
        self.equipped = equipped;
        self.important |= equipped;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn action(mut self, action: Action) -> Self {
        self.action = Some(action);
        self
    }
}

/// Configuration for building an items-only inventory page.
///
/// Uses normalized rects and host-defined actions, so it can feed the Lunex
/// cube, a Bevy UI fallback, or a test renderer without changing Ambition's
/// item resources.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemsOnlyPageSpec<PageId, Action> {
    pub page_id: PageId,
    pub title: String,
    pub rows: usize,
    pub cols: usize,
    pub grid_rect: MenuRect,
    pub slot_gap_pct: f32,
    pub background: MenuColor,
    pub panel: MenuColor,
    pub selected_slot: Option<InventorySlotId>,
    pub cells: Vec<InventoryItemNode<Action>>,
}

impl<PageId, Action> ItemsOnlyPageSpec<PageId, Action> {
    pub fn new(page_id: PageId, title: impl Into<String>) -> Self {
        Self {
            page_id,
            title: title.into(),
            rows: 4,
            cols: 6,
            grid_rect: MenuRect::new(7.5, 18.0, 85.0, 68.0),
            slot_gap_pct: 1.2,
            background: MenuColor::rgba(0.015, 0.020, 0.055, 0.98),
            panel: MenuColor::BLUE_PANEL,
            selected_slot: None,
            cells: Vec::new(),
        }
    }

    pub fn with_grid(mut self, rows: usize, cols: usize) -> Self {
        self.rows = rows.max(1);
        self.cols = cols.max(1);
        self
    }

    pub fn with_grid_rect(mut self, rect: MenuRect) -> Self {
        self.grid_rect = rect;
        self
    }

    pub fn with_slot_gap(mut self, gap_pct: f32) -> Self {
        self.slot_gap_pct = gap_pct.max(0.0);
        self
    }

    pub fn with_background(mut self, color: MenuColor) -> Self {
        self.background = color;
        self
    }

    pub fn with_panel(mut self, color: MenuColor) -> Self {
        self.panel = color;
        self
    }

    pub fn selected_slot(mut self, slot: Option<InventorySlotId>) -> Self {
        self.selected_slot = slot;
        self
    }

    pub fn push_cell(&mut self, cell: InventoryItemNode<Action>) {
        self.cells.push(cell);
    }

    pub fn with_cell(mut self, cell: InventoryItemNode<Action>) -> Self {
        self.push_cell(cell);
        self
    }

    pub fn into_page_model(self) -> MenuPageModel<PageId, Action> {
        let mut page = MenuPageModel::new(self.page_id, self.title, self.background);
        let title = page.title.clone();
        page.text(
            50.0,
            8.0,
            5.2,
            title,
            MenuTextAlign::Center,
            MenuColor::WHITE,
        );
        page.panel(self.grid_rect, self.panel, None);

        let rows = self.rows.max(1);
        let cols = self.cols.max(1);
        let gap = self.slot_gap_pct.max(0.0);
        let slot_w = (self.grid_rect.w - gap * (cols.saturating_sub(1) as f32)) / cols as f32;
        let slot_h = (self.grid_rect.h - gap * (rows.saturating_sub(1) as f32)) / rows as f32;
        let capacity = rows * cols;

        for cell in self.cells.into_iter() {
            let index = cell.slot.0;
            if index >= capacity {
                continue;
            }
            let row = index / cols;
            let col = index % cols;
            let rect = MenuRect::new(
                self.grid_rect.x + col as f32 * (slot_w + gap),
                self.grid_rect.y + row as f32 * (slot_h + gap),
                slot_w,
                slot_h,
            );

            let selected = cell.selected || self.selected_slot == Some(cell.slot);
            let detail = item_detail(&cell);
            let dimmed = !cell.owned || cell.disabled;
            let action = cell.action;
            let important = cell.important || cell.equipped;
            // An unowned cell keeps its plain name: it is greyed out and its
            // detail says "not owned". A " - ???" suffix made a long name
            // run out of its cell ("Axe Stance - ???").
            let label = cell.label;

            page.nodes.push(MenuNode::Control {
                rect,
                kind: MenuControlKind::Item,
                label,
                detail,
                icon: cell.icon,
                icon_crop: None,
                selected,
                important,
                action,
                dimmed,
                thumb: None,
            });
        }

        page
    }
}

impl<PageId: Clone, Action: Clone> ItemsOnlyPageSpec<PageId, Action> {
    pub fn to_page_model(&self) -> MenuPageModel<PageId, Action> {
        self.clone().into_page_model()
    }
}

fn item_detail<Action>(cell: &InventoryItemNode<Action>) -> Option<String> {
    if let Some(state) = &cell.state {
        return Some(state.clone());
    }
    let mut parts = Vec::new();
    if let Some(detail) = &cell.detail {
        parts.push(detail.clone());
    }
    if let Some(count) = cell.count {
        parts.push(format!("x{count}"));
    }
    if let Some(action_label) = &cell.action_label {
        parts.push(action_label.clone());
    }
    if let Some(slot) = &cell.equip_slot_label {
        parts.push(format!("slot: {slot}"));
    }
    if let Some(conflict) = &cell.equip_conflict {
        parts.push(conflict.clone());
    }
    if cell.equipped {
        parts.push("equipped".to_string());
    }
    if !cell.owned {
        parts.push("not owned".to_string());
    } else if cell.disabled {
        parts.push("disabled".to_string());
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" | "))
    }
}

/// Small trait for host-side adapters that build the items page from gameplay
/// resources.
///
/// Ambition can implement this over an adapter that borrows `OwnedItems` and
/// `GridMenuState`; this crate does not depend on those types.
pub trait ItemsOnlyMenuAdapter {
    type PageId;
    type Action;

    fn items_page_spec(&self) -> ItemsOnlyPageSpec<Self::PageId, Self::Action>;

    fn items_page_model(&self) -> MenuPageModel<Self::PageId, Self::Action> {
        self.items_page_spec().into_page_model()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The active face must hit `TARGET_FACE_FILL` (about 20% margin) for any
    /// `page_radius`. Recomputes the fill from the derived camera distance and
    /// the shared FOV.
    #[test]
    fn cube_face_vertical_fill_matches_target_margin() {
        for radius in [1.0_f32, 2.85, 7.5] {
            let geo = MenuCubeGeometry::oot_like(radius);
            // The face plane sits at +page_radius; the camera at −camera_distance.
            let distance = geo.page_radius + geo.camera_distance;
            let face_half_height = geo.page_height * 0.5;
            let fill =
                face_half_height / (distance * (MenuCubeGeometry::CAMERA_FOV_RADIANS * 0.5).tan());
            assert!(
                (fill - MenuCubeGeometry::TARGET_FACE_FILL).abs() < 1.0e-4,
                "radius {radius}: face fills {fill} of the half-screen, want {} \
                 (~{:.0}% top/bottom margin)",
                MenuCubeGeometry::TARGET_FACE_FILL,
                (1.0 - MenuCubeGeometry::TARGET_FACE_FILL) * 100.0,
            );
        }
        // 0.80 fill gives a 20% margin of the half height.
        assert!((MenuCubeGeometry::TARGET_FACE_FILL - 0.80).abs() < 1.0e-6);
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Page {
        Items,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Action {
        UseHealth,
        EquipAxe,
    }

    #[test]
    fn items_page_builds_actionable_owned_cells() {
        let page = ItemsOnlyPageSpec::new(Page::Items, "Items")
            .with_cell(InventoryItemNode::new(0, "Health Cell").action(Action::UseHealth))
            .with_cell(
                InventoryItemNode::new(1, "Axe")
                    .equipped(true)
                    .action(Action::EquipAxe),
            )
            .into_page_model();

        let actions: Vec<_> = page
            .actionable_nodes()
            .filter_map(MenuNode::action)
            .copied()
            .collect();
        assert_eq!(actions, vec![Action::UseHealth, Action::EquipAxe]);
    }

    /// An unowned cell is drawn greyed out and KEEPS its action, so the
    /// cursor can land on it and be drawn there; the host answers the action.
    #[test]
    fn unowned_cells_are_greyed_out_and_still_take_the_cursor() {
        let page = ItemsOnlyPageSpec::new(Page::Items, "Items")
            .with_cell(InventoryItemNode::unowned(0, "Bow").action(Action::UseHealth))
            .with_cell(InventoryItemNode::new(1, "Cup").action(Action::UseHealth))
            .into_page_model();

        assert_eq!(page.actionable_nodes().count(), 2, "the cursor reaches both cells");
        let dimmed: Vec<bool> = page
            .nodes
            .iter()
            .filter_map(|node| match node {
                MenuNode::Control { dimmed, .. } => Some(*dimmed),
                _ => None,
            })
            .collect();
        assert_eq!(dimmed, [true, false], "the unowned cell is greyed out, the owned one is not");
        match &page.nodes[2] {
            MenuNode::Control { detail, .. } => {
                assert!(detail
                    .as_ref()
                    .is_some_and(|text| text.contains("not owned")));
            }
            node => panic!("expected item control, got {node:?}"),
        }
    }
}
