//! Ambition's product-specific dialogue presentation.
//!
//! The engine publishes [`DialogView`] and shared input markers; this module
//! owns the actual game's visual language: a classic opaque top-of-screen
//! panel, speaker portrait/nameplate, readable body text, a bounded choice
//! viewport, and a contained input hint. Default portrait products are
//! referenced by stable character id through the assembled [`CharacterCatalog`].
//! [`AmbitionDialogPortraitCatalog`] remains a game-owned presentation override
//! layer; speakers without portrait art get a deterministic monogram placeholder.
//!
//! Long option lists are windowed around the single authoritative selected row.
//! Keyboard, physical gamepad, touch joystick/buttons, mouse wheel, touch drag,
//! and direct pointer presses therefore all move the same selection and the
//! presentation scrolls it into view; there is no second UI-only scroll cursor.

use std::collections::BTreeMap;
use std::ops::Range;

use ambition_characters::actor::character_catalog::CharacterCatalog;
use ambition_content_schemas::rules::DialogLook;
use ambition_content_schemas::text::lowered_ambition_text;
use ambition_platformer2d::content::{hole, ShownText};
use ambition_render::dialog_ui::{
    claim_dialog_presentation, dialog_owner_label, DialogBoxSource, DialogOverlayRoot, DialogPresentationSet,
    DialogViews,
};
use ambition_render::ui_surface::ParticipantSurface;
use ambition_render::ui_fonts::{UiFontWeight, UiFonts};
use ambition_sim_view::DialogView;
use ambition_sprite_sheet::{
    PortraitClipRecord, PortraitFrameRect, PortraitSheetRegistry,
};
use ambition_ui_nav::DialogChoiceSlot;
use bevy::prelude::*;

const PRESENTER_NAME: &str = "ambition_content::AmbitionDialogUiPlugin";

/// Optional game-owned portrait override for one stable character id.
///
/// The ordinary image comes from the character catalog's generated portrait
/// product. An override replaces it; `image_path = None` deliberately forces a
/// placeholder for this game's presentation.
#[derive(Clone, Debug)]
pub struct AmbitionDialogPortraitSpec {
    pub image_path: Option<String>,
    pub placeholder_text: Option<String>,
    pub accent: Color,
}

impl AmbitionDialogPortraitSpec {
    pub fn placeholder(accent: Color) -> Self {
        Self {
            image_path: None,
            placeholder_text: None,
            accent,
        }
    }

    pub fn image(path: impl Into<String>, accent: Color) -> Self {
        Self {
            image_path: Some(path.into()),
            placeholder_text: None,
            accent,
        }
    }

    pub fn with_placeholder_text(mut self, text: impl Into<String>) -> Self {
        self.placeholder_text = Some(text.into());
        self
    }
}

/// Ambition's portrait override registry, keyed by stable character id.
/// [`DialogView`] carries that id directly from the simulation; presentation
/// never reverse-matches a localized display label.
#[derive(Resource, Clone, Debug, Default)]
pub struct AmbitionDialogPortraitCatalog {
    entries: BTreeMap<String, AmbitionDialogPortraitSpec>,
}

impl AmbitionDialogPortraitCatalog {
    pub fn insert(
        &mut self,
        character_id: impl Into<String>,
        spec: AmbitionDialogPortraitSpec,
    ) -> Option<AmbitionDialogPortraitSpec> {
        self.entries.insert(character_id.into(), spec)
    }

    pub fn get(&self, character_id: &str) -> Option<&AmbitionDialogPortraitSpec> {
        self.entries.get(character_id)
    }
}

/// Ambition's concrete presenter. Other games should install the engine's
/// `DefaultDialogUiPlugin` or their own plugin claiming the same one-presenter
/// seam.
pub struct AmbitionDialogUiPlugin;

impl Plugin for AmbitionDialogUiPlugin {
    fn build(&self, app: &mut App) {
        // The hint's control pictures press with their controls.
        app.add_plugins(ambition_render::control_glyphs::GlyphPressPlugin);
        claim_dialog_presentation(app, PRESENTER_NAME);
        // The box's words and colours are the selected pack's
        // (`ambition_text.ron`, and `dialog_look` in `ambition_rules.ron`).
        crate::pack::select(app.world_mut());
        if !app.world().contains_resource::<crate::tuning::AmbitionTuning>() {
            crate::tuning::register(app);
        }
        app.add_plugins(ambition_platformer2d::sprite_sheet::SpriteContentPlugin)
            .init_resource::<AmbitionDialogPortraitCatalog>()
            .init_resource::<AmbitionDialogBoxes>()
            .init_resource::<AmbitionOverheardBox>()
            .add_systems(
                Update,
                (sync_ambition_dialog_ui, sync_ambition_overheard_ui, advance_ambition_dialog_portrait)
                    .chain()
                    .in_set(DialogPresentationSet)
                    .after(crate::overheard::show_overheard_line)
                    .run_if(ambition_render::dialog_ui::a_dialogue_is_shown_or_changed
                        .or_eager(|view: Option<Res<crate::overheard::OverheardView>>| {
                            view.is_some_and(|view| view.0.active || view.is_changed())
                        })),
            );
    }
}

/// Ambition-specific root marker layered beside the engine's generic
/// [`DialogOverlayRoot`].
#[derive(Component)]
pub struct AmbitionDialogOverlayRoot;

/// The root of the overheard line's box ([`crate::overheard::OverheardView`]).
/// Not a [`DialogOverlayRoot`]: no conversation runs behind it.
#[derive(Component)]
pub struct AmbitionOverheardRoot;

#[derive(Component)]
pub struct AmbitionDialogPanel;

#[derive(Component)]
pub struct AmbitionDialogPortraitFrame;

#[derive(Component)]
pub struct AmbitionDialogPortraitMonogram;

#[derive(Component)]
pub struct AmbitionDialogPortraitImage;

#[derive(Component)]
pub struct AmbitionDialogContinueHint;

/// A control's published picture in the input hint, drawn where the hint
/// names that control (the seat's own button, `DialogControls::confirm_glyph`).
#[derive(Component, Debug)]
pub struct AmbitionDialogHintGlyph {
    /// The picture's published path.
    pub path: String,
}

#[derive(Component)]
struct AmbitionDialogBody;

#[derive(Component)]
struct AmbitionDialogFooter;

/// The clipped/windowed options area. Rows carry absolute [`DialogChoiceSlot`]
/// indices even when only a subset is visible.
#[derive(Component)]
pub struct AmbitionDialogChoiceViewport;

#[derive(Component)]
pub struct AmbitionDialogScrollIndicator;

#[derive(Component)]
pub struct AmbitionDialogScrollTrack;

#[derive(Component)]
pub struct AmbitionDialogScrollThumb;

/// What each box keeps across its rebuilds: the main one's and each slot's
/// (SIMULATION-ISLANDS N3).
#[derive(Resource, Default)]
struct AmbitionDialogBoxes(std::collections::HashMap<DialogBoxSource, AmbitionDialogBox>);

/// The overheard line's box: drawn while a line is up and no conversation's
/// box is.
#[derive(Resource, Default)]
struct AmbitionOverheardBox {
    drawn: AmbitionDialogBox,
    shown: bool,
}

/// Which box a pass draws.
#[derive(Clone, Copy)]
enum BoxRole {
    /// A conversation's: it names its seat and the controls that advance it.
    Dialog(DialogBoxSource),
    Overheard { can_join: bool },
}

#[derive(Default)]
struct AmbitionDialogBox {
    /// The rect it was laid out for.
    viewport: Option<Rect>,
    /// Its portrait's animation cursor.
    playback: AmbitionDialogPortraitPlayback,
    /// Where its choice window is scrolled to.
    ///
    /// A PRESENTATION fact: it is a function of the selection AND of how many
    /// rows fit on this screen, and only this pass knows the second half.
    /// Nothing in the sim reads it, so it is not rollback state — a rewind that
    /// moves the selection re-derives it on the next rebuild through the same
    /// scroll rule.
    choice_window_start: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PortraitPlaybackKey {
    image_path: String,
    manifest_path: String,
    clip_name: String,
}

#[derive(Clone, Debug)]
struct ResolvedPortraitVisual {
    image_path: String,
    playback: Option<(PortraitPlaybackKey, PortraitClipRecord)>,
}

/// Persistent animation cursor for the currently presented portrait clip.
/// The UI tree is rebuilt while typewriter text changes; keeping playback
/// across rebuilds prevents them from restarting the portrait every frame.
#[derive(Default)]
struct AmbitionDialogPortraitPlayback {
    key: Option<PortraitPlaybackKey>,
    frames: Vec<Rect>,
    frame_duration_s: f32,
    looping: bool,
    frame_index: usize,
    elapsed_s: f32,
}

impl AmbitionDialogPortraitPlayback {
    fn clear(&mut self) {
        self.key = None;
        self.frames.clear();
        self.frame_duration_s = 0.0;
        self.looping = false;
        self.frame_index = 0;
        self.elapsed_s = 0.0;
    }

    fn configure(&mut self, key: PortraitPlaybackKey, clip: &PortraitClipRecord) {
        if self.key.as_ref() == Some(&key) {
            return;
        }
        self.key = Some(key);
        self.frames = clip.frames.iter().copied().map(frame_rect).collect();
        self.frame_duration_s = clip.duration_ms as f32 / 1000.0;
        self.looping = clip.looping;
        self.frame_index = 0;
        self.elapsed_s = 0.0;
    }

    fn current_rect(&self) -> Option<Rect> {
        self.frames.get(self.frame_index).cloned()
    }

    /// Advance animation time. Returns true only when the visible frame changed.
    fn tick(&mut self, delta_s: f32) -> bool {
        if self.frames.len() <= 1 || self.frame_duration_s <= 0.0 {
            return false;
        }
        if !self.looping && self.frame_index + 1 >= self.frames.len() {
            return false;
        }
        self.elapsed_s += delta_s.max(0.0);
        let mut changed = false;
        while self.elapsed_s >= self.frame_duration_s {
            self.elapsed_s -= self.frame_duration_s;
            if self.frame_index + 1 < self.frames.len() {
                self.frame_index += 1;
                changed = true;
            } else if self.looping {
                self.frame_index = 0;
                changed = true;
            } else {
                self.elapsed_s = 0.0;
                break;
            }
        }
        changed
    }
}

fn frame_rect(frame: PortraitFrameRect) -> Rect {
    Rect::from_corners(
        Vec2::new(frame.x as f32, frame.y as f32),
        Vec2::new((frame.x + frame.w) as f32, (frame.y + frame.h) as f32),
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DialogLayoutProfile {
    option_capacity: usize,
    panel_max_width: f32,
    panel_top_inset: f32,
    panel_padding: f32,
    panel_gap: f32,
    portrait_width: f32,
    portrait_height: f32,
    /// The frame's line and the gap inside it, a part of the width above.
    portrait_border: f32,
    portrait_padding: f32,
    speaker_font_size: f32,
    body_font_size: f32,
    choice_font_size: f32,
    hint_font_size: f32,
    choice_min_height: f32,
}

impl DialogLayoutProfile {
    fn for_viewport(viewport: Vec2) -> Self {
        if viewport.y < 480.0 {
            // Phone landscape / short embedded windows. The reading rect has
            // already left out the HUD band and the touch controls, so the box
            // starts at its top: at 640x360 every row of it is needed below.
            Self {
                option_capacity: 1,
                panel_max_width: 940.0,
                panel_top_inset: 4.0,
                panel_padding: 8.0,
                panel_gap: 4.0,
                portrait_width: 33.0,
                portrait_height: 40.0,
                portrait_border: 2.0,
                portrait_padding: 0.0,
                speaker_font_size: 20.0,
                body_font_size: 20.0,
                choice_font_size: 19.0,
                hint_font_size: 14.0,
                choice_min_height: 44.0,
            }
        } else if viewport.x < 720.0 {
            // Phone portrait / small tablet. Text never drops below the mobile
            // readability floor, and three choices fit without crowding.
            Self {
                option_capacity: 3,
                panel_max_width: 680.0,
                panel_top_inset: 64.0,
                panel_padding: 12.0,
                panel_gap: 9.0,
                portrait_width: 82.0,
                portrait_height: 94.0,
                portrait_border: 3.0,
                portrait_padding: 5.0,
                speaker_font_size: 27.0,
                body_font_size: 22.0,
                choice_font_size: 20.0,
                hint_font_size: 15.0,
                choice_min_height: 50.0,
            }
        } else {
            Self {
                option_capacity: 5,
                panel_max_width: 980.0,
                panel_top_inset: 24.0,
                panel_padding: 16.0,
                panel_gap: 10.0,
                portrait_width: 104.0,
                portrait_height: 120.0,
                portrait_border: 3.0,
                portrait_padding: 5.0,
                speaker_font_size: 29.0,
                body_font_size: 23.0,
                choice_font_size: 20.0,
                hint_font_size: 15.0,
                choice_min_height: 50.0,
            }
        }
    }
}

impl DialogLayoutProfile {
    /// The least size of body text that is still read on a phone (px).
    const LEAST_BODY_FONT: f32 = 15.0;

    /// The size of text at which a line of `letters` and a choice of `choice` letters
    /// show whole in a short `viewport`: the box clips at the edge of its room. A
    /// taller one has room.
    fn fitting(mut self, viewport: Vec2, letters: usize, choice: Option<usize>) -> Self {
        if viewport.y >= 480.0 {
            return self;
        }
        let width = (viewport.x - 20.0).min(self.panel_max_width) * 0.96 - 2.0 * (self.panel_padding + 4.0);
        let height = |letters: usize, font: f32, width: f32| {
            (letters as f32 * font * 0.5 / width.max(1.0)).ceil().max(1.0) * font * 1.2
        };
        // The rows that keep their size, and the gaps between them.
        let hint = if width < 320.0 { 48.0 } else { 24.0 };
        let rest = self.panel_top_inset * 2.0 + 2.0 * (self.panel_padding + 4.0) + self.portrait_height + hint + 2.0 * self.panel_gap + 8.0;
        let fits = |profile: &Self| {
            // The choice has its marker, its padding and the bar beside it.
            let choices = choice.map_or(0.0, |letters| {
                height(letters + 2, profile.choice_font_size, width - 44.0).max(profile.choice_min_height - 16.0)
                    + 16.0 + profile.hint_font_size * 1.2 + 5.0 + profile.panel_gap
            });
            height(letters, profile.body_font_size, width) + choices + rest <= viewport.y
        };
        while self.body_font_size > Self::LEAST_BODY_FONT && !fits(&self) {
            self.body_font_size -= 1.0;
            self.choice_font_size = self.choice_font_size.min(self.body_font_size);
        }
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DialogChoiceWindow {
    start: usize,
    end: usize,
    total: usize,
    capacity: usize,
}

impl DialogChoiceWindow {
    /// Centre the window on `selected`. Kept for callers with no scroll state
    /// to carry; the dialogue itself uses [`Self::at`] with a remembered start,
    /// because recentering moves a row out from under a finger.
    #[cfg(test)]
    fn new(selected: usize, total: usize, capacity: usize) -> Self {
        Self::at(
            ambition_ui_nav::visible_window_start(selected, total, capacity),
            total,
            capacity,
        )
    }

    /// The window at an explicit start, already resolved by the caller's scroll
    /// rule.
    fn at(start: usize, total: usize, capacity: usize) -> Self {
        let start = if total <= capacity {
            0
        } else {
            start.min(total - capacity)
        };
        Self {
            start,
            end: (start + capacity).min(total),
            total,
            capacity,
        }
    }

    fn range(self) -> Range<usize> {
        self.start..self.end
    }

    fn is_windowed(self) -> bool {
        self.capacity > 0 && self.total > self.capacity
    }

    fn has_before(self) -> bool {
        self.start > 0
    }

    fn has_after(self) -> bool {
        self.end < self.total
    }

    fn position_label(self, text: &ShownText) -> String {
        text.fill(
            "dialog.choices",
            &[hole("first", &(self.start + 1)), hole("last", &self.end), hole("total", &self.total)],
        )
    }

    fn scrollbar(self) -> Option<(f32, f32)> {
        if !self.is_windowed() {
            return None;
        }
        let thumb_height = (self.capacity as f32 / self.total as f32 * 100.0).clamp(18.0, 100.0);
        let max_start = self.total.saturating_sub(self.capacity);
        let top = if max_start == 0 {
            0.0
        } else {
            self.start as f32 / max_start as f32 * (100.0 - thumb_height)
        };
        Some((top, thumb_height))
    }
}

/// What every box reads to draw itself: its art, words, colours and fonts.
#[derive(bevy::ecs::system::SystemParam)]
struct BoxInputs<'w> {
    save: Option<Res<'w, ambition_persistence::save::AmbitionGameSave>>,
    gates: Option<Res<'w, ambition_platformer2d::world::rooms::GateNetworkCatalog>>,
    glyphs: Option<Res<'w, super::gate_terminal::GlyphIcons>>,
    sprite_content: Res<'w, ambition_platformer2d::sprite_sheet::SpriteContent>,
    ui_fonts: Option<Res<'w, UiFonts>>,
    character_catalog: Res<'w, CharacterCatalog>,
    portrait_catalog: Res<'w, AmbitionDialogPortraitCatalog>,
    // What providers REGISTERED, so a character that named a portrait TARGET in
    // Rust speaks with the face it asked for. `Option` because a composition
    // that registers nothing has no registry to read, not because the authority
    // is optional.
    declared_characters: ambition_platformer2d::characters::prepared::SessionCast<'w>,
    // The loader, and which button pictures are published here: a hint draws
    // a control's picture only when its file is there, and its name otherwise.
    asset_server: Option<Res<'w, AssetServer>>,
    asset_catalog: Option<Res<'w, ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog>>,
    // Which portrait product to load (Q84): the tier the sprite budget loads.
    quality: Option<Res<'w, ambition_persistence::settings::ResolvedVisualQuality>>,
    // The box's colours (`dialog_look` in `ambition_rules.ron`) and its words
    // (`ambition_text.ron`).
    tuning: Res<'w, crate::tuning::AmbitionTuning>,
    pack: Res<'w, crate::pack::SelectedContentPack>,
}

impl BoxInputs<'_> {
    /// Whether anything every box reads changed since the last pass.
    fn changed(&self) -> bool {
        self.ui_fonts.as_ref().is_some_and(|fonts| fonts.is_changed())
            || self.character_catalog.is_changed()
            || self.portrait_catalog.is_changed()
            || self.sprite_content.is_changed()
            || self.quality.as_ref().is_some_and(|quality| quality.is_changed())
            || self.tuning.is_changed()
            || self.pack.is_changed()
    }
}

fn sync_ambition_dialog_ui(
    mut commands: Commands,
    views: DialogViews,
    overlays: Query<(Entity, Option<&DialogBoxSource>), With<DialogOverlayRoot>>,
    surface: ParticipantSurface,
    mut boxes: ResMut<AmbitionDialogBoxes>,
    inputs: BoxInputs,
) {
    // A box whose view is gone goes with it.
    for (entity, source) in &overlays {
        if views.of(source.copied().unwrap_or_default()).is_none() {
            commands.entity(entity).despawn();
        }
    }
    boxes.0.retain(|source, _| views.of(*source).is_some());
    let shared_inputs_changed = inputs.changed();
    for (source, dialogue, view_changed) in views.iter() {
        let state = boxes.0.entry(source).or_default();
        let rect = surface.rect(dialogue.input_owner);
        let layout_changed = state.viewport != rect;
        if layout_changed {
            state.viewport = rect;
        }
        if !(view_changed || layout_changed || shared_inputs_changed) {
            continue;
        }
        for (entity, root) in &overlays {
            if root.copied().unwrap_or_default() == source {
                commands.entity(entity).despawn();
            }
        }
        match rect {
            Some(rect) if dialogue.active => {
                spawn_ambition_box(&mut commands, &inputs, &surface, BoxRole::Dialog(source), dialogue, rect, state);
            }
            _ => state.playback.clear(),
        }
    }
}

/// Draw the overheard line ([`crate::overheard::OverheardView`]) in the
/// dialogue box's panel, over the primary player's view, while no
/// conversation's box is up.
fn sync_ambition_overheard_ui(
    mut commands: Commands,
    overheard: Option<Res<crate::overheard::OverheardView>>,
    views: DialogViews,
    roots: Query<Entity, With<AmbitionOverheardRoot>>,
    surface: ParticipantSurface,
    mut state: ResMut<AmbitionOverheardBox>,
    inputs: BoxInputs,
) {
    let Some(overheard) = overheard else {
        return;
    };
    let shown = overheard.0.active && !views.iter().any(|(_, view, _)| view.active);
    let rect = surface.rect(Some(ambition_input::InputOwner::Primary));
    let layout_changed = state.drawn.viewport != rect;
    if layout_changed {
        state.drawn.viewport = rect;
    }
    if !(overheard.is_changed() || layout_changed || shown != state.shown || inputs.changed()) {
        return;
    }
    state.shown = shown;
    for entity in &roots {
        commands.entity(entity).despawn();
    }
    match rect {
        Some(rect) if shown => {
            spawn_ambition_box(&mut commands, &inputs, &surface, BoxRole::Overheard { can_join: overheard.1 }, &overheard.0, rect, &mut state.drawn);
        }
        _ => state.drawn.playback.clear(),
    }
}

/// Spawn one box: the panel, its portrait and name, the words, and for a
/// conversation its choices and input hint.
fn spawn_ambition_box(
    commands: &mut Commands,
    inputs: &BoxInputs,
    surface: &ParticipantSurface,
    role: BoxRole,
    dialogue: &DialogView,
    rect: Rect,
    state: &mut AmbitionDialogBox,
) {
    let BoxInputs {
        save, gates, glyphs,
        sprite_content,
        ui_fonts,
        character_catalog,
        portrait_catalog,
        declared_characters,
        asset_server,
        asset_catalog,
        quality,
        tuning,
        pack,
    } = inputs;
    let interactive = matches!(role, BoxRole::Dialog(_));
    let portrait_registry =
        ambition_platformer2d::sprite_sheet::baked_sheet_rons::current(sprite_content).portraits();
    let portrait_playback = &mut state.playback;
    let choice_window_start = &mut state.choice_window_start;

    let profile = DialogLayoutProfile::for_viewport(rect.size())
        .fitting(
            rect.size(),
            dialogue.body.chars().count(),
            dialogue.option_labels.iter().map(|label| label.chars().count()).max(),
        );
    let look = &tuning.0.dialog_look;
    let text = lowered_ambition_text(pack.get())
        .expect("Ambition's pack states its dialogue words (`data/ambition_text.ron`)");
    // the window used to RECENTER on every selection change, which on a phone is a moving
    // target: touching a row selects it, the list rebuilds around it, and the row you touched
    // is now somewhere else — so the second press Android's tap-mode needs lands on a
    // NEIGHBOUR.
    //
    // Scrolling only as far as it must keeps a row's screen position stable for
    // as long as the selection stays visible, which is what makes touching one
    // mean what it looked like it meant.
    *choice_window_start = ambition_ui_nav::scroll_into_view(
        *choice_window_start,
        dialogue.selected_option,
        dialogue.option_labels.len(),
        profile.option_capacity,
    );
    let choice_window = DialogChoiceWindow::at(
        *choice_window_start,
        dialogue.option_labels.len(),
        profile.option_capacity,
    );
    let unknown_speaker = text.line("dialog.unknown_speaker");
    let speaker_label = if dialogue.speaker_label.trim().is_empty() {
        unknown_speaker
    } else {
        dialogue.speaker_label.trim()
    };
    let character_id = (!dialogue.speaker_character_id.trim().is_empty())
        .then_some(dialogue.speaker_character_id.trim());
    let portrait_override = character_id.and_then(|id| portrait_catalog.get(id));
    let portrait_key = character_id.unwrap_or(speaker_label);
    let accent = portrait_override
        .map(|portrait| portrait.accent.clone())
        .unwrap_or_else(|| placeholder_accent(portrait_key, &look.placeholder_accents));
    let monogram = portrait_override
        .and_then(|portrait| portrait.placeholder_text.as_deref())
        .map(str::to_owned)
        .unwrap_or_else(|| placeholder_monogram(speaker_label));

    let sick = character_id.is_some_and(|id| super::gate_sickness::unwell(save.as_deref(), id));
    let requested = (!dialogue.portrait_clip.trim().is_empty()).then_some(dialogue.portrait_clip.trim());
    let resolved_portrait = resolve_portrait_visual(
        character_id,
        requested.or(sick.then_some("sick")),
        &character_catalog,
        &portrait_catalog,
        &portrait_registry,
        declared_characters.get(),
        quality.as_deref().map_or(
            ambition_persistence::settings::TextureResolutionScale::Full,
            |quality| quality.budget.sprites.effective_scale(),
        ),
    );
    let portrait_image_path = resolved_portrait
        .as_ref()
        .map(|visual| visual.image_path.clone());
    if let Some((key, clip)) = resolved_portrait
        .as_ref()
        .and_then(|visual| visual.playback.as_ref())
    {
        portrait_playback.configure(key.clone(), clip);
    } else {
        portrait_playback.clear();
    }
    let portrait_source_rect = portrait_playback.current_rect();
    let portrait_image = portrait_image_path
        .zip(asset_server.as_deref())
        .map(|(path, server)| {
            ambition_sprite_sheet::game_assets::load_sheet_image(
                Some(&sprite_content),
                server,
                "portrait",
                path,
            )
        });

    let selected_marker = ui_fonts
        .as_deref()
        .map(UiFonts::selected_marker)
        .unwrap_or(">");
    let dialog_font = |font_size: f32, weight: UiFontWeight| {
        ui_fonts
            .as_deref()
            .map(|fonts| fonts.text_font(font_size, weight))
            .unwrap_or(TextFont {
                font_size: FontSize::Px(font_size),
                ..default()
            })
    };

    let mut overlay = commands
        .spawn((
            {
                let mut node = Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    padding: UiRect {
                        left: Val::Px(10.0),
                        right: Val::Px(10.0),
                        top: Val::Px(profile.panel_top_inset),
                        // No deeper than the top: a short screen needs the rows.
                        bottom: Val::Px(profile.panel_top_inset.min(10.0)),
                    },
                    // The root is a column so the main axis is vertical:
                    // `FlexStart` anchors the panel near the top, while the cross-axis
                    // `Center` actually centers it horizontally. With Bevy's default
                    // row direction these same values left-align the panel and center
                    // it vertically.
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::FlexStart,
                    align_items: AlignItems::Center,
                    ..default()
                };
                surface.place(&mut node, rect);
                node
            },
            ZIndex(45),
            Name::new("Ambition Dialogue Overlay Root"),
        ));
    match role {
        BoxRole::Dialog(source) => overlay.insert((DialogOverlayRoot, AmbitionDialogOverlayRoot, source)),
        BoxRole::Overheard { .. } => overlay.insert(AmbitionOverheardRoot),
    };
    overlay
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Percent(96.0),
                    min_width: Val::Px(0.0),
                    max_width: Val::Px(profile.panel_max_width),
                    // The selected choice window bounds normal panel growth.
                    padding: UiRect::all(Val::Px(profile.panel_padding)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(profile.panel_gap),
                    align_items: AlignItems::Stretch,
                    border: UiRect::all(Val::Px(4.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                // Fully opaque by product policy: the world never competes with
                // dialogue text or controls for contrast.
                BackgroundColor(rgb(look.panel)),
                BorderColor::all(rgb(look.panel_edge)),
                AmbitionDialogPanel,
                Name::new("Ambition Dialogue Panel"),
            ))
            .with_children(|panel| {
                spawn_dialog_header(
                    panel,
                    portrait_image,
                    portrait_source_rect,
                    sick,
                    &monogram,
                    accent,
                    &match role {
                        BoxRole::Dialog(_) => format!(
                            "{} · {}",
                            speaker_label,
                            dialog_owner_label(dialogue.input_owner)
                        ),
                        BoxRole::Overheard { .. } => speaker_label.to_owned(),
                    },
                    &profile,
                    &dialog_font,
                    look,
                );

                // The text sits in a row of its own, as the hint does: a text
                // node that is itself an item of the panel's column is measured
                // at one line, and its later lines drew under the choices.
                panel
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            min_width: Val::Px(0.0),
                            min_height: Val::Px(48.0),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        AmbitionDialogBody,
                        Name::new("Dialogue Body"),
                    ))
                    .with_children(|body| {
                        body.spawn((
                            Text::new(dialogue.body.clone()),
                            dialog_font(profile.body_font_size, UiFontWeight::Regular),
                            TextColor(rgb(look.body_ink)),
                            TextLayout::new(Justify::Left, LineBreak::WordBoundary),
                            Node {
                                width: Val::Percent(100.0),
                                min_width: Val::Px(0.0),
                                max_width: Val::Percent(100.0),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            Name::new("Dialogue Body Text"),
                        ));
                    });

                // A quoted station name shows the marks on its dial in entry order.
                if let (Some(gates), Some(glyphs)) = (gates.as_deref(), glyphs.as_deref()) {
                    for ring in crate::gate_terminal::quoted_addresses(&dialogue.body, &gates) {
                        let name = &ring.name;
                        let size = (rect.width() * 0.8 / ring.address.len() as f32).min(36.0);
                        panel.spawn(Node { justify_content: JustifyContent::Center, ..default() }).with_children(|row| {
                            for (index, &key) in ring.address.iter().enumerate() {
                                row.spawn((
                                    glyphs.node(key, size, rgb(look.body_ink), 0.0),
                                    Name::new(format!("{name}, symbol {} of {}, dial key {}", index + 1, ring.address.len(), key + 1)),
                                ));
                            }
                        });
                    }
                }

                if !dialogue.option_labels.is_empty() {
                    spawn_choice_viewport(
                        panel,
                        &dialogue,
                        gates.as_deref().zip(glyphs.as_deref()),
                        choice_window,
                        selected_marker,
                        &profile,
                        &dialog_font,
                        look,
                        &text,
                    );
                }

                if interactive || matches!(role, BoxRole::Overheard { can_join: true }) {
                    let pieces = if interactive {
                        input_hint_pieces(&dialogue, &text)
                    } else {
                        vec![HintPiece::Words(text.line("dialog.join").to_owned())]
                    };
                    // Each control the seat presses, as its picture when one is
                    // published here.
                    let glyphs: Vec<Option<(Handle<Image>, String)>> = pieces
                        .iter()
                        .map(|piece| match piece {
                            HintPiece::Control { glyph: Some(path), .. } => asset_catalog
                                .as_deref()
                                .and_then(|catalog| catalog.try_image_path_for_load(path))
                                .zip(asset_server.as_deref())
                                .map(|(load, server)| {
                                    let image = ambition_sprite_sheet::game_assets::load_sheet_image(Some(&sprite_content), server, "input glyph", load);
                                    (image, path.clone())
                                }),
                            _ => None,
                        })
                        .collect();
                    let hint = hint_words(&pieces);
                    panel
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                min_height: Val::Px(24.0),
                                flex_shrink: 0.0,
                                justify_content: JustifyContent::FlexEnd,
                                align_items: AlignItems::Center,
                                flex_wrap: FlexWrap::Wrap,
                                ..default()
                            },
                            AmbitionDialogFooter,
                            Name::new("Dialogue Input Hint"),
                        ))
                        .with_children(|footer| {
                            if glyphs.iter().any(Option::is_some) {
                                // Words and pictures in a row: a text node cannot
                                // hold an image.
                                // A height only: a long key's cap is wider (Esc,
                                // Space), and the picture keeps its own shape.
                                let glyph_height = Val::Px((profile.hint_font_size * 1.6).round());
                                for (piece, glyph) in pieces.iter().zip(glyphs) {
                                    match (piece, glyph) {
                                        (piece, Some((image, path))) => {
                                            let mut glyph = footer.spawn((
                                                ImageNode::new(image),
                                                Node { height: glyph_height, margin: UiRect::horizontal(Val::Px(2.0)), flex_shrink: 0.0, ..default() },
                                                AmbitionDialogHintGlyph { path },
                                            ));
                                            if let HintPiece::Control { press: Some(press), .. } = piece {
                                                glyph.insert(*press);
                                            }
                                        }
                                        (piece, None) => {
                                            let words = piece.words();
                                            if !words.is_empty() {
                                                footer.spawn((
                                                    Text::new(words),
                                                    dialog_font(profile.hint_font_size, UiFontWeight::Regular),
                                                    TextColor(rgb(look.hint_ink)),
                                                    TextLayout::new(Justify::Right, LineBreak::NoWrap),
                                                ));
                                            }
                                        }
                                    }
                                }
                                return;
                            }
                            footer.spawn((
                                Text::new(hint),
                                dialog_font(profile.hint_font_size, UiFontWeight::Regular),
                                TextColor(rgb(look.hint_ink)),
                                TextLayout::new(Justify::Right, LineBreak::WordBoundary),
                                Node {
                                    width: Val::Percent(100.0),
                                    min_width: Val::Px(0.0),
                                    max_width: Val::Percent(100.0),
                                    flex_shrink: 0.0,
                                    ..default()
                                },
                                AmbitionDialogContinueHint,
                            ));
                        });
                }
            });
        });
}

/// A piece of the box's input hint: words, or a control the seat presses.
#[derive(Clone, Debug, PartialEq)]
enum HintPiece {
    Words(String),
    /// The control's name (or the action's, when the seat names none) and
    /// its published picture's path.
    Control {
        label: String,
        glyph: Option<String>,
        /// What presses the drawn picture.
        press: Option<ambition_render::control_glyphs::GlyphPress>,
    },
}

impl HintPiece {
    fn words(&self) -> &str {
        match self {
            Self::Words(words) => words,
            Self::Control { label, .. } => label,
        }
    }
}

/// The hint as words alone.
fn hint_words(pieces: &[HintPiece]) -> String {
    pieces.iter().map(HintPiece::words).collect()
}

/// Marks a control's place in the filled hint text (a private-use character
/// no authored line contains).
const CONTROL_MARK: char = '\u{E000}';

/// The box's input hint, naming the answering seat's own controls: the hint
/// line of `ambition_text.ron` with each control a piece of its own, so the
/// box can draw its picture in its place.
fn input_hint_pieces(dialogue: &DialogView, text: &ShownText) -> Vec<HintPiece> {
    let controls = &dialogue.controls;
    let named = |control: &Option<ambition_input::NamedControl>, action: &str| match control {
        None => HintPiece::Control { label: text.line(action).to_owned(), glyph: None, press: None },
        Some(control) => HintPiece::Control {
            label: control.label.clone(),
            glyph: control.glyph.clone(),
            press: ambition_render::control_glyphs::GlyphPress::of(&control.control),
        },
    };
    let controls_named = [named(&controls.confirm, "dialog.confirm"), named(&controls.back, "dialog.back")];
    let mark = |index: usize| format!("{CONTROL_MARK}{index}{CONTROL_MARK}");
    let (confirm, back) = (mark(0), mark(1));
    let key = if dialogue.controls.hold_to_skip {
        "dialog.cutscene_hint"
    } else {
        use ambition_dialog::DialogConfirmAction;
        match dialogue.confirm_action {
            DialogConfirmAction::Wait => "dialog.wait_hint",
            DialogConfirmAction::Reveal => "dialog.reveal_hint",
            DialogConfirmAction::Advance => "dialog.continue_hint",
            DialogConfirmAction::Select => "dialog.choice_hint",
            DialogConfirmAction::Close => "dialog.close_hint",
        }
    };
    let close = if dialogue.can_close { text.fill("dialog.close_action", &[hole("back", &back)]) } else { String::new() };
    let filled = text.fill(key, &[hole("confirm", &confirm), hole("back", &back), hole("close", &close)]);
    // Split on the marks: every second part is a control's index.
    filled
        .split(CONTROL_MARK)
        .enumerate()
        .filter(|(_, part)| !part.is_empty())
        .map(|(i, part)| match (i % 2, part.parse::<usize>().ok().and_then(|n| controls_named.get(n))) {
            (1, Some(control)) => control.clone(),
            _ => HintPiece::Words(part.to_owned()),
        })
        .collect()
}

fn advance_ambition_dialog_portrait(
    time: Option<Res<Time>>,
    views: DialogViews,
    mut boxes: ResMut<AmbitionDialogBoxes>,
    mut overheard: ResMut<AmbitionOverheardBox>,
    mut images: Query<(Entity, &mut ImageNode), With<AmbitionDialogPortraitImage>>,
    parents: Query<&ChildOf>,
    roots: Query<&DialogBoxSource, With<DialogOverlayRoot>>,
    overheard_roots: Query<(), With<AmbitionOverheardRoot>>,
) {
    let Some(time) = time else {
        return;
    };
    let mut moved = Vec::new();
    for (source, state) in &mut boxes.0 {
        if !views.of(*source).is_some_and(|view| view.active) {
            state.playback.clear();
        } else if state.playback.tick(time.delta_secs()) {
            moved.push((Some(*source), state.playback.current_rect()));
        }
    }
    if overheard.shown && overheard.drawn.playback.tick(time.delta_secs()) {
        moved.push((None, overheard.drawn.playback.current_rect()));
    }
    if moved.is_empty() {
        return;
    }
    // Each portrait follows its own box's clip: a conversation's by its
    // source, the overheard line's as `None`.
    for (image_entity, mut image) in &mut images {
        let mut owner = None;
        for ancestor in parents.iter_ancestors(image_entity) {
            if let Ok(source) = roots.get(ancestor) {
                owner = Some(Some(*source));
                break;
            }
            if overheard_roots.contains(ancestor) {
                owner = Some(None);
                break;
            }
        }
        let Some(owner) = owner else {
            continue;
        };
        if let Some((_, rect)) = moved.iter().find(|(moved, _)| *moved == owner) {
            image.rect = *rect;
        }
    }
}

fn spawn_dialog_header(
    parent: &mut ChildSpawnerCommands,
    image: Option<Handle<Image>>,
    source_rect: Option<Rect>,
    sick: bool,
    monogram: &str,
    accent: Color,
    speaker_label: &str,
    profile: &DialogLayoutProfile,
    dialog_font: &impl Fn(f32, UiFontWeight) -> TextFont,
    look: &DialogLook,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                min_width: Val::Px(0.0),
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(14.0),
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..default()
            },
            Name::new("Ambition Dialogue Header"),
        ))
        .with_children(|header| {
            spawn_portrait(
                header,
                image,
                source_rect,
                sick,
                monogram,
                accent,
                profile,
                dialog_font,
                look,
            );
            header.spawn((
                Text::new(speaker_label.to_string()),
                dialog_font(profile.speaker_font_size, UiFontWeight::Semibold),
                TextColor(rgb(look.speaker_ink)),
                TextLayout::new(Justify::Left, LineBreak::WordOrCharacter),
                Node {
                    min_width: Val::Px(0.0),
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    ..default()
                },
                Name::new("Dialogue Speaker Name"),
            ));
        });
}

fn spawn_portrait(
    parent: &mut ChildSpawnerCommands,
    image: Option<Handle<Image>>,
    source_rect: Option<Rect>,
    sick: bool,
    monogram: &str,
    accent: Color,
    profile: &DialogLayoutProfile,
    dialog_font: &impl Fn(f32, UiFontWeight) -> TextFont,
    look: &DialogLook,
) {
    parent
        .spawn((
            Node {
                width: Val::Px(profile.portrait_width),
                min_width: Val::Px(profile.portrait_width),
                height: Val::Px(profile.portrait_height),
                padding: UiRect::all(Val::Px(profile.portrait_padding)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(profile.portrait_border)),
                border_radius: BorderRadius::all(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(accent),
            BorderColor::all(rgb(look.portrait_edge)),
            AmbitionDialogPortraitFrame,
            Name::new("Dialogue Speaker Portrait"),
        ))
        .with_children(|portrait| {
            if let Some(handle) = image {
                let mut image_node = ImageNode::new(handle);
                image_node.rect = source_rect;
                if sick { image_node.color = super::gate_sickness::pallor(Color::WHITE); }
                portrait.spawn((
                    image_node,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    AmbitionDialogPortraitImage,
                    Name::new("Dialogue Portrait Image"),
                ));
            } else {
                portrait.spawn((
                    Text::new(monogram.to_string()),
                    dialog_font(profile.speaker_font_size + 12.0, UiFontWeight::Semibold),
                    TextColor(rgb(look.monogram_ink)),
                    TextLayout::justify(Justify::Center),
                    AmbitionDialogPortraitMonogram,
                    Name::new("Dialogue Portrait Placeholder"),
                ));
            }
        });
}

fn spawn_choice_viewport(
    parent: &mut ChildSpawnerCommands,
    dialogue: &DialogView,
    marks: Option<(&ambition_platformer2d::world::rooms::GateNetworkCatalog, &super::gate_terminal::GlyphIcons)>,
    window: DialogChoiceWindow,
    selected_marker: &str,
    profile: &DialogLayoutProfile,
    dialog_font: &impl Fn(f32, UiFontWeight) -> TextFont,
    look: &DialogLook,
    text: &ShownText,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                min_width: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                flex_shrink: 0.0,
                overflow: Overflow::clip(),
                ..default()
            },
            AmbitionDialogChoiceViewport,
            Name::new("Dialogue Choice Viewport"),
        ))
        .with_children(|viewport| {
            if window.is_windowed() {
                let before = if window.has_before() { text.line("dialog.more_before") } else { "" };
                let after = if window.has_after() { text.line("dialog.more_after") } else { "" };
                viewport.spawn((
                    Text::new(format!("{before:<8}{}   {after}", window.position_label(text))),
                    dialog_font(profile.hint_font_size, UiFontWeight::Regular),
                    TextColor(rgb(look.scroll_ink)),
                    TextLayout::new(Justify::Center, LineBreak::WordBoundary),
                    Node {
                        width: Val::Percent(100.0),
                        min_width: Val::Px(0.0),
                        ..default()
                    },
                    AmbitionDialogScrollIndicator,
                    Name::new("Dialogue Choice Window Indicator"),
                ));
            }

            viewport
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        min_width: Val::Px(0.0),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(8.0),
                        align_items: AlignItems::Stretch,
                        ..default()
                    },
                    Name::new("Dialogue Choice Rows And Scrollbar"),
                ))
                .with_children(|row_area| {
                    row_area
                        .spawn((
                            Node {
                                min_width: Val::Px(0.0),
                                flex_grow: 1.0,
                                flex_shrink: 0.0,
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(6.0),
                                ..default()
                            },
                            Name::new("Dialogue Choice Rows"),
                        ))
                        .with_children(|rows| {
                            for index in window.range() {
                                let label = &dialogue.option_labels[index];
                                spawn_choice_row(
                                    rows,
                                    index,
                                    label,
                                    marks,
                                    index == dialogue.selected_option,
                                    selected_marker,
                                    profile,
                                    dialog_font,
                                    look,
                                );
                            }
                        });

                    if let Some((thumb_top, thumb_height)) = window.scrollbar() {
                        row_area
                            .spawn((
                                Node {
                                    width: Val::Px(10.0),
                                    min_width: Val::Px(10.0),
                                    height: Val::Percent(100.0),
                                    border_radius: BorderRadius::all(Val::Px(5.0)),
                                    ..default()
                                },
                                BackgroundColor(rgb(look.scroll_track)),
                                AmbitionDialogScrollTrack,
                                Name::new("Dialogue Choice Scroll Track"),
                            ))
                            .with_children(|track| {
                                track.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: Val::Px(1.0),
                                        right: Val::Px(1.0),
                                        top: Val::Percent(thumb_top),
                                        height: Val::Percent(thumb_height),
                                        border_radius: BorderRadius::all(Val::Px(4.0)),
                                        ..default()
                                    },
                                    BackgroundColor(rgb(look.scroll_thumb)),
                                    AmbitionDialogScrollThumb,
                                    Name::new("Dialogue Choice Scroll Thumb"),
                                ));
                            });
                    }
                });
        });
}

fn spawn_choice_row(
    parent: &mut ChildSpawnerCommands,
    index: usize,
    label: &str,
    marks: Option<(&ambition_platformer2d::world::rooms::GateNetworkCatalog, &super::gate_terminal::GlyphIcons)>,
    selected: bool,
    selected_marker: &str,
    profile: &DialogLayoutProfile,
    dialog_font: &impl Fn(f32, UiFontWeight) -> TextFont,
    look: &DialogLook,
) {
    let row = if selected { look.selected_choice } else { look.choice };
    let (background, foreground, border) = (rgb(row.fill), rgb(row.ink), rgb(row.edge));
    let marker = if selected { selected_marker } else { " " };
    parent
        .spawn((
            Button,
            Node {
                width: Val::Percent(100.0),
                min_height: Val::Px(profile.choice_min_height),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(background),
            BorderColor::all(border),
            DialogChoiceSlot { index },
            Name::new(format!("Ambition dialogue choice {index}: {label}")),
        ))
        .with_children(|choice| {
            choice.spawn((
                Text::new(format!("{marker} {label}")),
                dialog_font(profile.choice_font_size, UiFontWeight::Regular),
                TextColor(foreground),
                TextLayout::new(Justify::Left, LineBreak::WordBoundary),
                Node {
                    width: Val::Percent(100.0),
                    min_width: Val::Px(0.0),
                    flex_shrink: 1.0,
                    ..default()
                },
            ));
            if let Some((gates, glyphs)) = marks {
                for ring in crate::gate_terminal::quoted_addresses(label, gates) {
                    for &key in &ring.address {
                        choice.spawn(glyphs.node(key, profile.choice_font_size, foreground, 0.0));
                    }
                }
            }
        });
}

fn resolve_portrait_visual(
    character_id: Option<&str>,
    requested_clip: Option<&str>,
    character_catalog: &CharacterCatalog,
    portrait_catalog: &AmbitionDialogPortraitCatalog,
    portrait_registry: &PortraitSheetRegistry,
    declared_characters: Option<&ambition_platformer2d::character::PreparedCharacterRegistry>,
    scale: ambition_persistence::settings::TextureResolutionScale,
) -> Option<ResolvedPortraitVisual> {
    let character_id = character_id?;
    if let Some(override_spec) = portrait_catalog.get(character_id) {
        return override_spec
            .image_path
            .clone()
            .map(|image_path| ResolvedPortraitVisual {
                image_path,
                playback: None,
            });
    }

    // through the engine's resolver rather than straight to the catalog.
    // The precedence above and below is untouched — Ambition's own per-character
    // override still wins, and the placeholder monogram still catches a miss —
    // and in between, a character that REGISTERED a portrait target now gets it.
    // With no target the resolver returns exactly what `portrait_ref` did, which
    // is what keeps every existing portrait resolving unchanged.
    let registered_target = declared_characters
        .and_then(|registry| registry.get(character_id))
        .and_then(|prepared| prepared.portrait.as_deref());
    let portrait = ambition_platformer2d::character::portrait_for_declared_character(
        Some(portrait_registry),
        character_catalog,
        registered_target,
        character_id,
    )?;
    // The quality tier's product, when it published one; its clips are the
    // same clips in its own smaller rects.
    let (manifest_path, image_path) = portrait_registry
        .tier_portrait(&portrait.manifest, &portrait.image, scale)
        .unwrap_or((portrait.manifest, portrait.image));
    // ANIMATED, said out loud. A dialogue box plays a clip; the still road next
    // door draws one frame. The sheet can answer either, so the caller picks.
    let (clip_name, clip) = portrait_registry.resolve_animated(
        &manifest_path,
        requested_clip,
        Some(&portrait.default_clip),
    )?;
    Some(ResolvedPortraitVisual {
        image_path: image_path.clone(),
        playback: Some((
            PortraitPlaybackKey {
                image_path,
                manifest_path,
                clip_name: clip_name.to_string(),
            },
            clip.clone(),
        )),
    })
}

fn placeholder_monogram(label: &str) -> String {
    let mut words = label.split_whitespace().filter_map(|word| {
        word.chars()
            .find(|ch| ch.is_alphanumeric())
            .map(|ch| ch.to_uppercase().collect::<String>())
    });
    let first = words.next().unwrap_or_else(|| "?".to_string());
    match words.next() {
        Some(second) => format!("{first}{second}"),
        None => first,
    }
}

/// One of `accents`, chosen by `key`, so a speaker keeps its colour.
fn placeholder_accent(key: &str, accents: &[[f32; 3]]) -> Color {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in key.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    rgb(accents[(hash as usize) % accents.len()])
}

fn rgb([r, g, b]: [f32; 3]) -> Color {
    Color::srgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn active_view() -> DialogView {
        DialogView {
            can_close: true,
            active: true,
            dialogue_id: "hall_ada".to_string(),
            speaker_character_id: "npc_ada".to_string(),
            speaker_label: "Ada Lovelace".to_string(),
            conversation_label: "Ada Lovelace".to_string(),
            body: "The engine should expose facts, not dictate presentation.".to_string(),
            ..default()
        }
    }

    /// Each control the hint names is a piece of its own carrying its
    /// picture, and the pieces read as the words the box says without them.
    #[test]
    fn the_hint_names_each_control_as_a_piece_with_its_picture() {
        let text = lowered_ambition_text(crate::pack::shipped()).unwrap();
        let mut view = active_view();
        let named = |label: &str, glyph: &str, button| Some(ambition_input::NamedControl {
            label: label.into(),
            glyph: Some(glyph.into()),
            control: ambition_input::PhysicalControl::Button(button),
        });
        view.controls = ambition_sim_view::DialogControls {
            confirm: named("A", "sprites/full/input_glyphs/input_glyph_xbox_south.png", GamepadButton::South),
            back: named("B", "sprites/full/input_glyphs/input_glyph_xbox_east.png", GamepadButton::East),
            hold_to_skip: false,
        };
        let pieces = input_hint_pieces(&view, &text);
        let controls: Vec<_> = pieces.iter().filter_map(|piece| match piece {
            HintPiece::Control { label, glyph, .. } => Some((label.as_str(), glyph.as_deref())),
            HintPiece::Words(_) => None,
        }).collect();
        assert_eq!(controls, [
            ("A", Some("sprites/full/input_glyphs/input_glyph_xbox_south.png")),
            ("B", Some("sprites/full/input_glyphs/input_glyph_xbox_east.png")),
        ]);
        let words = text.fill(
            "dialog.continue_hint",
            &[hole("confirm", &"A"), hole("close", &text.fill("dialog.close_action", &[hole("back", &"B")]))],
        );
        assert_eq!(hint_words(&pieces), words);
    }

    #[test]
    fn placeholder_monograms_follow_the_current_speaker() {
        assert_eq!(placeholder_monogram("Ada Lovelace"), "AL");
        assert_eq!(placeholder_monogram("Oiler"), "O");
        assert_eq!(placeholder_monogram(""), "?");
    }

    const FULL_ALICE_PORTRAITS: &str = r#"(
                target: "alice",
                image: "alice_portraits.png",
                frame_width: 256,
                frame_height: 320,
                default_clip: "default",
                clips: {
                    "default": (
                        frames: [(x: 0, y: 0, w: 256, h: 320)],
                    ),
                    "speaking": (
                        duration_ms: 100,
                        looping: true,
                        frames: [
                            (x: 256, y: 0, w: 256, h: 320),
                            (x: 512, y: 0, w: 256, h: 320),
                        ],
                    ),
                },
            )"#;

    fn portrait_registry_fixture() -> PortraitSheetRegistry {
        PortraitSheetRegistry::from_baked_table(&[("sprites/full/alice_portraits.ron", FULL_ALICE_PORTRAITS)])
    }

    fn portrait_catalog_fixture() -> CharacterCatalog {
        let data = ambition_characters::actor::character_catalog::parse_catalog(
            r#"(
                brain_presets: { "idle": StandStill },
                action_set_presets: { "peaceful": (move_style: Walk) },
                characters: {
                    "npc_alice": (
                        display_name: "Alice",
                        manifest: "sprites/full/alice_spritesheet.ron",
                        portrait: Some((
                            image: "sprites/full/alice_portraits.png",
                            manifest: "sprites/full/alice_portraits.ron",
                            default_clip: "default",
                        )),
                        tier: MainHall,
                        body_kind: Standard,
                        composition: None,
                        default_brain: "idle",
                        default_action_set: "peaceful",
                        tags: [],
                    ),
                },
            )"#,
        );
        CharacterCatalog::from_data(data)
    }

    #[test]
    fn stable_character_id_resolves_catalog_portrait_and_named_clip() {
        let catalog = portrait_catalog_fixture();
        let registry = portrait_registry_fixture();
        let overrides = AmbitionDialogPortraitCatalog::default();
        let visual = resolve_portrait_visual(
            Some("npc_alice"),
            Some("speaking"),
            &catalog,
            &overrides,
            &registry,
            None,
            ambition_persistence::settings::TextureResolutionScale::Full,
        )
        .expect("stable id resolves portrait product");
        assert_eq!(visual.image_path, "sprites/full/alice_portraits.png");
        let (key, clip) = visual.playback.expect("generated portraits have a clip");
        assert_eq!(key.clip_name, "speaking");
        assert_eq!(clip.frames.len(), 2);
    }

    /// Q84: a quality tier draws its own portrait product, in its own rects,
    /// and a tier that published none draws the full one.
    #[test]
    fn each_quality_tier_draws_the_portrait_it_published() {
        use ambition_persistence::settings::TextureResolutionScale as Scale;
        let catalog = portrait_catalog_fixture();
        let potato_ron = r#"(
            target: "alice",
            image: "alice_portraits.png",
            frame_width: 104,
            frame_height: 130,
            default_clip: "default",
            clips: {
                "default": (frames: [(x: 0, y: 0, w: 104, h: 130)]),
                "speaking": (
                    duration_ms: 100,
                    looping: true,
                    frames: [(x: 104, y: 0, w: 104, h: 130), (x: 208, y: 0, w: 104, h: 130)],
                ),
            },
        )"#;
        let registry = PortraitSheetRegistry::from_baked_table(&[
            ("sprites/full/alice_portraits.ron", FULL_ALICE_PORTRAITS),
            ("sprites/potato/alice_portraits.ron", potato_ron),
        ]);
        let overrides = AmbitionDialogPortraitCatalog::default();
        let at = |scale| {
            let visual = resolve_portrait_visual(Some("npc_alice"), Some("speaking"), &catalog, &overrides, &registry, None, scale)
                .expect("alice has a portrait");
            let (key, clip) = visual.playback.expect("a clip");
            (visual.image_path, key.manifest_path, clip.frames[0])
        };
        let (image, manifest, frame) = at(Scale::Potato);
        assert_eq!((image.as_str(), manifest.as_str()), ("sprites/potato/alice_portraits.png", "sprites/potato/alice_portraits.ron"));
        assert_eq!((frame.x, frame.w, frame.h), (104, 104, 130), "the tier's own rects");
        // Controls: the full tier, and a tier that published no portrait.
        for scale in [Scale::Full, Scale::Half] {
            let (image, _, frame) = at(scale);
            assert_eq!((image.as_str(), frame.w), ("sprites/full/alice_portraits.png", 256), "{scale:?}");
        }
        // The tier is not a second claim on the target.
        assert_eq!(registry.manifest_for_target("alice").map(|(path, _)| path), Some("sprites/full/alice_portraits.ron"));
    }

    #[test]
    fn missing_named_clip_falls_back_to_catalog_default() {
        let catalog = portrait_catalog_fixture();
        let registry = portrait_registry_fixture();
        let overrides = AmbitionDialogPortraitCatalog::default();
        let visual = resolve_portrait_visual(
            Some("npc_alice"),
            Some("not-authored"),
            &catalog,
            &overrides,
            &registry,
            None,
            ambition_persistence::settings::TextureResolutionScale::Full,
        )
        .expect("missing expression falls back");
        let (key, _) = visual.playback.expect("default clip resolves");
        assert_eq!(key.clip_name, "default");
    }

    #[test]
    fn game_override_can_deliberately_force_a_placeholder() {
        let catalog = portrait_catalog_fixture();
        let registry = portrait_registry_fixture();
        let mut overrides = AmbitionDialogPortraitCatalog::default();
        overrides.insert(
            "npc_alice",
            AmbitionDialogPortraitSpec::placeholder(Color::srgb(0.0, 0.0, 0.0)),
        );
        assert!(resolve_portrait_visual(
            Some("npc_alice"),
            None,
            &catalog,
            &overrides,
            &registry,
            None,
            ambition_persistence::settings::TextureResolutionScale::Full,
        )
        .is_none());
    }

    #[test]
    fn portrait_playback_loops_or_holds_as_authored() {
        let key = PortraitPlaybackKey {
            image_path: "sprites/full/alice_portraits.png".to_string(),
            manifest_path: "sprites/full/alice_portraits.ron".to_string(),
            clip_name: "speaking".to_string(),
        };
        let frames = vec![
            PortraitFrameRect {
                x: 0,
                y: 0,
                w: 8,
                h: 8,
            },
            PortraitFrameRect {
                x: 8,
                y: 0,
                w: 8,
                h: 8,
            },
        ];
        let mut playback = AmbitionDialogPortraitPlayback::default();
        playback.configure(
            key.clone(),
            &PortraitClipRecord {
                duration_ms: 100,
                looping: true,
                frames: frames.clone(),
            },
        );
        assert_eq!(playback.current_rect(), Some(frame_rect(frames[0])));
        assert!(playback.tick(0.1));
        assert_eq!(playback.current_rect(), Some(frame_rect(frames[1])));
        assert!(playback.tick(0.1));
        assert_eq!(playback.current_rect(), Some(frame_rect(frames[0])));

        playback.configure(
            PortraitPlaybackKey {
                clip_name: "one-shot".to_string(),
                ..key
            },
            &PortraitClipRecord {
                duration_ms: 100,
                looping: false,
                frames: frames.clone(),
            },
        );
        assert!(playback.tick(0.2));
        assert_eq!(playback.current_rect(), Some(frame_rect(frames[1])));
        assert!(!playback.tick(1.0));
        assert_eq!(playback.current_rect(), Some(frame_rect(frames[1])));
    }

    #[test]
    fn a_long_line_is_drawn_smaller_on_a_short_screen_only() {
        let body = |viewport, letters| DialogLayoutProfile::for_viewport(viewport).fitting(viewport, letters, Some(8)).body_font_size;
        let phone = Vec2::new(300.0, 262.0);
        assert_eq!(body(phone, 30), 20.0);
        assert!(body(phone, 100) < 20.0 && body(phone, 4000) == DialogLayoutProfile::LEAST_BODY_FONT);
        let window = Vec2::new(900.0, 600.0);
        assert_eq!(body(window, 4000), DialogLayoutProfile::for_viewport(window).body_font_size);
    }

    #[test]
    fn mobile_layout_preserves_readable_text_and_limits_visible_choices() {
        let portrait = DialogLayoutProfile::for_viewport(Vec2::new(390.0, 844.0));
        assert!(portrait.body_font_size >= 22.0);
        assert!(portrait.choice_font_size >= 20.0);
        assert_eq!(portrait.option_capacity, 3);
        assert_eq!(portrait.panel_top_inset, 64.0);

        let landscape = DialogLayoutProfile::for_viewport(Vec2::new(844.0, 390.0));
        assert!(landscape.body_font_size >= 20.0);
        assert_eq!(landscape.option_capacity, 1);
        assert_eq!(landscape.panel_top_inset, 4.0);
    }

    #[test]
    fn choice_window_keeps_selection_visible_and_reports_scroll_position() {
        let window = DialogChoiceWindow::new(7, 9, 4);
        assert_eq!(window.range(), 5..9);
        assert!(window.has_before());
        assert!(!window.has_after());
        let text = lowered_ambition_text(crate::pack::shipped()).unwrap();
        assert_eq!(
            window.position_label(&text),
            text.fill("dialog.choices", &[hole("first", &6), hole("last", &9), hole("total", &9)])
        );
        let (top, height) = window.scrollbar().expect("long list has a thumb");
        assert!((top - (100.0 - height)).abs() < 0.001);
    }

    #[test]
    fn ambition_dialog_is_horizontally_centered_in_the_upper_safe_band() {
        let mut app = App::new();
        app.insert_resource(active_view());
        app.insert_resource(portrait_catalog_fixture());
        app.add_plugins(AmbitionDialogUiPlugin);
        app.update();

        let mut roots = app
            .world_mut()
            .query_filtered::<&Node, With<AmbitionDialogOverlayRoot>>();
        let root = roots.single(app.world()).expect("one dialog root");
        assert_eq!(root.flex_direction, FlexDirection::Column);
        assert_eq!(root.justify_content, JustifyContent::FlexStart);
        assert_eq!(root.align_items, AlignItems::Center);
        assert_eq!(root.padding.top, Val::Px(24.0));
        assert_eq!(root.top, Val::Px(0.0));
        assert_eq!(root.bottom, Val::Auto);

        let mut panels = app
            .world_mut()
            .query_filtered::<(&BackgroundColor, &Node), With<AmbitionDialogPanel>>();
        let (background, panel) = panels.single(app.world()).expect("one dialog panel");
        assert_eq!(background.0, rgb(crate::tuning::shipped().dialog_look.panel), "the panel is the rules file's");
        assert_eq!(panel.width, Val::Percent(96.0));
        assert_eq!(panel.flex_direction, FlexDirection::Column);

        let mut bodies = app
            .world_mut()
            .query_filtered::<&Node, With<AmbitionDialogBody>>();
        let body = bodies.single(app.world()).expect("one dialogue body");
        assert_eq!(body.flex_shrink, 0.0);

        let mut footers = app
            .world_mut()
            .query_filtered::<&Node, With<AmbitionDialogFooter>>();
        let footer = footers.single(app.world()).expect("one dialogue footer");
        assert_eq!(footer.flex_shrink, 0.0);

        let mut choice_viewports = app
            .world_mut()
            .query_filtered::<Entity, With<AmbitionDialogChoiceViewport>>();
        assert_eq!(
            choice_viewports.iter(app.world()).count(),
            0,
            "non-branching dialogue does not create an empty choice viewport",
        );

        let mut hints = app
            .world_mut()
            .query_filtered::<(&Node, &TextLayout), With<AmbitionDialogContinueHint>>();
        let (hint, layout) = hints.single(app.world()).expect("one bounded hint");
        assert_eq!(hint.width, Val::Percent(100.0));
        assert_eq!(hint.max_width, Val::Percent(100.0));
        assert_eq!(layout.linebreak, LineBreak::WordBoundary);
    }

    /// The box says the words of `ambition_text.ron` and wears the colours of
    /// `dialog_look`, and a change to the colours is drawn at once.
    #[test]
    fn the_box_says_and_wears_what_its_files_state() {
        let mut app = App::new();
        app.insert_resource(active_view());
        app.insert_resource(portrait_catalog_fixture());
        app.add_plugins(AmbitionDialogUiPlugin);
        app.update();
        let text = lowered_ambition_text(crate::pack::shipped()).unwrap();
        let mut hints = app.world_mut().query_filtered::<&Text, With<AmbitionDialogContinueHint>>();
        // The fixture's view names no controls, so the hint names the actions.
        let words = text.fill(
            "dialog.continue_hint",
            &[hole("confirm", &text.line("dialog.confirm")), hole("close", &text.fill("dialog.close_action", &[hole("back", &text.line("dialog.back"))]))],
        );
        assert_eq!(hints.single(app.world()).unwrap().0, words);

        let grey = [0.5, 0.25, 0.75];
        app.world_mut().resource_mut::<crate::tuning::AmbitionTuning>().0.dialog_look.panel = grey;
        app.update();
        let mut panels = app.world_mut().query_filtered::<&BackgroundColor, With<AmbitionDialogPanel>>();
        assert_eq!(panels.single(app.world()).unwrap().0, rgb(grey), "the panel after its colour changed");
    }

    #[test]
    fn ambition_dialog_uses_placeholder_portraits_until_art_is_registered() {
        let mut app = App::new();
        app.insert_resource(active_view());
        app.insert_resource(portrait_catalog_fixture());
        app.add_plugins(AmbitionDialogUiPlugin);
        app.update();

        let mut monograms = app
            .world_mut()
            .query_filtered::<&Text, With<AmbitionDialogPortraitMonogram>>();
        let monogram = monograms.single(app.world()).expect("one monogram");
        assert_eq!(monogram.0, "AL");
    }

    /// An overheard line is the dialogue box itself (panel, portrait, name,
    /// words) without its controls, and gives way to a conversation's box.
    #[test]
    fn an_overheard_line_is_the_dialogue_box_without_its_controls() {
        let mut app = App::new();
        app.insert_resource(DialogView::default());
        app.insert_resource(portrait_catalog_fixture());
        app.insert_resource(crate::overheard::OverheardView(DialogView { can_close: false, ..active_view() }, false));
        app.add_plugins(AmbitionDialogUiPlugin);
        app.update();

        let count = |app: &mut App, f: fn(&mut World) -> usize| f(app.world_mut());
        let overheard = |world: &mut World| world.query_filtered::<(), With<AmbitionOverheardRoot>>().iter(world).count();
        let conversation = |world: &mut World| world.query_filtered::<(), With<DialogOverlayRoot>>().iter(world).count();
        let panels = |world: &mut World| world.query_filtered::<(), With<AmbitionDialogPanel>>().iter(world).count();
        let footers = |world: &mut World| world.query_filtered::<(), With<AmbitionDialogFooter>>().iter(world).count();
        assert_eq!(count(&mut app, overheard), 1);
        assert_eq!(count(&mut app, conversation), 0, "no conversation runs behind an overheard line");
        assert_eq!(count(&mut app, panels), 1, "it is the dialogue box's panel");
        assert_eq!(count(&mut app, footers), 0, "it asks nothing of the player");
        let mut monograms = app.world_mut().query_filtered::<&Text, With<AmbitionDialogPortraitMonogram>>();
        assert_eq!(monograms.single(app.world()).expect("one portrait").0, "AL");

        app.insert_resource(crate::overheard::OverheardView(DialogView { can_close: false, ..active_view() }, true));
        app.update();
        let mut hints = app.world_mut().query_filtered::<&Text, With<AmbitionDialogContinueHint>>();
        assert_eq!(hints.single(app.world()).unwrap().0, "Interact to join");

        // A conversation opens: its box takes the place.
        app.insert_resource(active_view());
        app.update();
        assert_eq!(count(&mut app, overheard), 0);
        assert_eq!(count(&mut app, conversation), 1);
        assert_eq!(count(&mut app, panels), 1);
    }

    #[test]
    fn long_choice_lists_render_only_the_selected_window_with_absolute_slots() {
        let mut app = App::new();
        let mut view = active_view();
        view.option_labels = (0..9).map(|index| format!("Option {index}")).collect();
        view.selected_option = 7;
        app.insert_resource(view);
        app.insert_resource(portrait_catalog_fixture());
        app.add_plugins(AmbitionDialogUiPlugin);
        app.update();

        let mut choice_viewports = app
            .world_mut()
            .query_filtered::<&Node, With<AmbitionDialogChoiceViewport>>();
        let choice_viewport = choice_viewports
            .single(app.world())
            .expect("one choice viewport");
        assert_eq!(
            choice_viewport.flex_shrink, 0.0,
            "the bounded options region retains its measured height",
        );

        let mut choices = app.world_mut().query::<(&DialogChoiceSlot, &Node)>();
        let mut slots = choices
            .iter(app.world())
            .map(|(slot, node)| {
                assert_eq!(node.flex_shrink, 0.0, "choice rows keep their text height");
                slot.index
            })
            .collect::<Vec<_>>();
        slots.sort_unstable();
        // What moved is where the window sits.
        //
        // Selecting option 7 from a fresh window scrolls it to the NEAR EDGE
        // (start 3) instead of recentering on the selection (start 4), because
        // recentering moves a row out from under a finger between the two taps
        // Android's tap-mode needs. See `scroll_into_view`.
        assert_eq!(slots, vec![3, 4, 5, 6, 7]);

        let mut indicators = app
            .world_mut()
            .query_filtered::<&Text, With<AmbitionDialogScrollIndicator>>();
        let indicator = indicators
            .single(app.world())
            .expect("one scroll indicator");
        assert!(indicator.0.contains("Choices 4–8 of 9"));

        let mut thumbs = app
            .world_mut()
            .query_filtered::<Entity, With<AmbitionDialogScrollThumb>>();
        assert_eq!(thumbs.iter(app.world()).count(), 1);
    }

    #[test]
    fn short_choice_lists_keep_every_shared_pointer_slot() {
        let mut app = App::new();
        let mut view = active_view();
        view.option_labels = vec!["Continue".to_string(), "Leave".to_string()];
        view.selected_option = 1;
        app.insert_resource(view);
        app.insert_resource(portrait_catalog_fixture());
        app.add_plugins(AmbitionDialogUiPlugin);
        app.update();

        let mut choices = app.world_mut().query::<&DialogChoiceSlot>();
        let mut slots = choices
            .iter(app.world())
            .map(|slot| slot.index)
            .collect::<Vec<_>>();
        slots.sort_unstable();
        assert_eq!(slots, vec![0, 1]);
    }
}
