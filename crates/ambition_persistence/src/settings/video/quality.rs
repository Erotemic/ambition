//! Global visual quality profile and resolved runtime/device budgets.
//!
//! The profile enum is only interpreted here. Render/asset subsystems consume
//! the resolved budget fields so Low/Medium/High never becomes a local dialect.

use serde::{Deserialize, Serialize};

use super::{cycle_next, cycle_prev};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VisualQualityProfile {
    /// Absolute minimum, for the slowest hardware. No portal recursion or
    /// parallax, shaders off, near-zero particles, and textures shrunk to a
    /// per-sheet 8px floor (~1% of the authored size). The goal is that it
    /// runs, not that it looks good.
    Potato,
    Low,
    Medium,
    #[default]
    High,
    Ultra,
    Custom,
}

impl VisualQualityProfile {
    pub const ALL: [Self; 6] = [
        Self::Potato,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Ultra,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Potato => "potato",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
            Self::Custom => "custom",
        }
    }

    pub fn next(self) -> Self {
        // Fallback index = High (the desktop default) if `self` isn't found.
        cycle_next(&Self::ALL, self, 3)
    }

    pub fn prev(self) -> Self {
        cycle_prev(&Self::ALL, self, 3)
    }
}

impl VisualQualityProfile {
    /// Parse a profile by the label that [`label`](Self::label) prints.
    /// Case-insensitive and whitespace-tolerant, because it reads hand-edited
    /// files.
    ///
    /// `custom` is not parseable. It means "use the stored budget table", which
    /// a boot override cannot supply; it would silently boot High.
    pub fn from_label(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "potato" => Some(Self::Potato),
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "ultra" => Some(Self::Ultra),
            _ => None,
        }
    }
}

/// Per-process overrides for the two raster knobs, applied on top of the
/// active tier.
///
/// They are separate from the tier so that pixel count and sample count can
/// each change alone against an unchanged baseline. A tier change also moves
/// texture resolution, parallax, portal budget, and particles.
pub const MAX_SCALE_FACTOR_ENV: &str = "AMBITION_MAX_SCALE_FACTOR";
/// See [`MAX_SCALE_FACTOR_ENV`]. `1` turns MSAA off; 2, 4 and 8 are the counts
/// Bevy names.
pub const MSAA_ENV: &str = "AMBITION_MSAA";

impl RasterBudget {
    /// This budget with any per-process override applied.
    ///
    /// A value that cannot be parsed is ignored, not defaulted, so a typo does
    /// not look like a successful experiment.
    pub fn with_env_overrides(mut self) -> Self {
        if let Ok(raw) = std::env::var(MAX_SCALE_FACTOR_ENV) {
            match raw.trim().to_ascii_lowercase().as_str() {
                "" => {}
                // An explicit way to say "honour the compositor", so a config
                // can turn the cap OFF as well as on.
                "none" | "off" | "native" => self.max_scale_factor = None,
                other => {
                    if let Ok(value) = other.parse::<f32>() {
                        if value.is_finite() && value > 0.0 {
                            self.max_scale_factor = Some(value);
                        }
                    }
                }
            }
        }
        if let Ok(raw) = std::env::var(MSAA_ENV) {
            if let Ok(value) = raw.trim().parse::<u8>() {
                self.msaa_samples = value;
            }
        }
        self
    }
}

/// The environment variable that forces a visual quality profile at boot.
///
/// The launcher's TOML config drives it: `run_game.sh` reads the file and
/// exports this variable. It is not written back to saved settings, so a
/// forced profile lasts only for the process.
pub const QUALITY_PROFILE_ENV: &str = "AMBITION_QUALITY_PROFILE";

/// The forced profile for this process, if one was asked for and understood.
///
/// An unparseable value returns `None`, so a typo boots the user's own setting,
/// not a tier they did not choose. Callers must report it.
pub fn profile_override_from_env() -> Option<VisualQualityProfile> {
    let raw = std::env::var(QUALITY_PROFILE_ENV).ok()?;
    if raw.trim().is_empty() {
        return None;
    }
    VisualQualityProfile::from_label(&raw)
}

/// A package with no full pages uses the same limit at startup and after a settings change.
const REDUCED_TEXTURES: bool = cfg!(target_os = "android")
    || (cfg!(target_arch = "wasm32") && option_env!("AMBITION_REDUCED_TEXTURES").is_some());

pub fn default_visual_quality_profile() -> VisualQualityProfile {
    if REDUCED_TEXTURES {
        VisualQualityProfile::Medium
    } else {
        VisualQualityProfile::High
    }
}

/// What KIND of adapter the renderer came up on, as a fact this crate can hold
/// without depending on `wgpu`.
///
/// It mirrors `wgpu::DeviceType`. The mapping from `wgpu` belongs at the render
/// seam, which already depends on it. The policy (which tier a hardware class
/// starts on) belongs here with the tiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DetectedGpuClass {
    /// A discrete card on its own bus.
    Discrete,
    /// An IGP sharing system memory — an Intel HD 630, say.
    Integrated,
    /// A paravirtualised adapter inside a guest.
    Virtual,
    /// No GPU: a software rasteriser (llvmpipe / lavapipe / SwiftShader).
    Cpu,
    /// The adapter answered something this build does not recognise.
    Other,
}

/// The tier a machine should START on, given what it renders with.
///
/// This is a first-run seed only. Callers must apply it only where no stored
/// profile exists; otherwise it undoes the player's choice in the settings menu
/// on every boot.
///
/// It is needed because [`default_visual_quality_profile`] decides by target
/// OS, so every desktop boots `High`, including integrated GPUs such as an
/// Intel HD 630, which runs much faster with a matched raster budget.
///
/// A software renderer starts on Low. Select Potato explicitly to use it.
pub fn seed_profile_for_gpu(class: DetectedGpuClass) -> VisualQualityProfile {
    match class {
        DetectedGpuClass::Discrete => VisualQualityProfile::High,
        DetectedGpuClass::Integrated | DetectedGpuClass::Virtual => VisualQualityProfile::Medium,
        DetectedGpuClass::Cpu => VisualQualityProfile::Low,
        // An unknown adapter keeps the existing default. Do not guess
        // downward: "GPU not recognised" must not look like "GPU is weak".
        DetectedGpuClass::Other => default_visual_quality_profile(),
    }
}

/// `Ord` is declaration order, which is ascending PIXEL BUDGET (Potato <
/// Quarter < Half < Full).
///
/// This is a request ordering. Nothing compares on it today, but it is
/// valid to order requests (for example `cap.min(ceiling)`).
///
/// Do not order resolved tiers. A realization is current when it answers the
/// requested tier: `character_sprite_tier` stamps the request so the check is
/// an equality (`stale_realizations` uses `requested_tier != active`). A
/// fallback gives a permanent, correct disagreement (see `resident_tiers`):
/// a character with no Quarter variant resolves Full in a Quarter room, and
/// ranking the two would rebuild it every frame.
///
/// Order the requests; compare the answers only for equality.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum TextureResolutionScale {
    /// Bare-minimum "potato" textures. The generator shrinks each sheet toward
    /// ~1% of its authored size but floors every frame at 8px so atlases stay
    /// loadable; the exact per-sheet factor is baked into the variant manifest.
    Potato,
    Quarter,
    Half,
    #[default]
    Full,
}

impl TextureResolutionScale {
    pub const ALL: [Self; 4] = [Self::Potato, Self::Quarter, Self::Half, Self::Full];

    /// The scales that are generated as variants (everything below `Full`).
    /// The single source for the manifest-registration loops, so a new tier
    /// cannot be wired into only some asset families.
    pub const MANIFEST_VARIANTS: [Self; 3] = [Self::Half, Self::Quarter, Self::Potato];

    pub fn scale_factor(self) -> f32 {
        match self {
            // Nominal only: `Potato` is floored per sheet in the generator.
            // Nothing reads this at runtime.
            Self::Potato => 0.1,
            Self::Quarter => 0.25,
            Self::Half => 0.5,
            Self::Full => 1.0,
        }
    }

    pub const fn tier_name(self) -> &'static str {
        match self {
            Self::Potato => "potato",
            Self::Quarter => "quarter",
            Self::Half => "half",
            Self::Full => "full",
        }
    }

    pub fn asset_id_suffix(self) -> Option<&'static str> {
        match self {
            Self::Potato => Some("potato"),
            Self::Quarter => Some("0_25x"),
            Self::Half => Some("0_5x"),
            Self::Full => None,
        }
    }

    pub fn asset_subdir(self, base: &str) -> String {
        format!("{base}/{}", self.tier_name())
    }

    pub fn parallax_subdir(self) -> &'static str {
        match self {
            Self::Potato => "backgrounds/parallax_layers/potato",
            Self::Quarter => "backgrounds/parallax_layers/quarter",
            Self::Half => "backgrounds/parallax_layers/half",
            Self::Full => "backgrounds/parallax_layers/full",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
/// How many portal windows a tier captures at once. A tier does not change
/// what a window shows, nor how old it is: an open window is captured every
/// frame (`PortalCaptureQualityBudget`). A settings file that still names the
/// parses: unknown fields are ignored.
pub struct PortalCaptureBudget {
    pub max_active_captures: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpriteTextureBudget {
    pub resolution_scale: TextureResolutionScale,
    pub prefer_scaled_variants: bool,
}

impl SpriteTextureBudget {
    /// The tier a sprite sheet actually loads at under this budget.
    ///
    /// The two fields are not independent: a budget that does not
    /// `prefer_scaled_variants` loads the authored PNG whatever
    /// `resolution_scale` says. Compare this, not `resolution_scale` alone.
    ///
    /// It also makes "did the tier change?" decidable: `Low` and `Medium` are
    /// different profiles with the same sheet pixels, so a reload keyed on the
    /// profile reloads for nothing.
    pub fn effective_scale(&self) -> TextureResolutionScale {
        if self.prefer_scaled_variants {
            self.resolution_scale
        } else {
            TextureResolutionScale::Full
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BackgroundTextureBudget {
    pub resolution_scale: TextureResolutionScale,
    pub max_texture_resolution: u32,
    pub prefer_scaled_variants: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParallaxBudget {
    pub enabled: bool,
    pub max_layers: Option<usize>,
    pub resolution_scale: TextureResolutionScale,
    /// How far behind the play plane a room's spatial scenery card is drawn,
    /// in room units; `None` draws every card. The deepest cards are the
    /// largest and the most hazed: a weak device leaves them to the sky.
    /// `serde(default)`: absent from an older saved budget (see
    /// [`VisualQualityBudget::raster`]), which then draws every card.
    #[serde(default)]
    pub scenery_depth: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShaderBudget {
    pub screen_shader_scale: f32,
    pub allow_expensive_materials: bool,
    /// Materials only the top tier pays for: polish over art that already
    /// stands on its own (the gate's wormhole, a body dissolving into a
    /// gate). Ultra only. Absent from an older saved budget: off.
    #[serde(default)]
    pub allow_showcase_materials: bool,
}

impl ShaderBudget {
    /// Whether this device draws a shader that fills the screen: a screen
    /// filter, or the look of a room. A reader that has a road for each
    /// answer asks this, and does not compare the scale again.
    pub fn draws_screen_shaders(&self) -> bool {
        self.screen_shader_scale > 0.0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParticleBudget {
    pub max_particles: u32,
    pub spawn_rate_scale: f32,
    /// Absent from an older saved budget: flat, as it was then.
    #[serde(default)]
    pub detail: ParticleDetail,
}

/// How a procedural particle is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParticleDetail {
    /// A plain coloured square.
    #[default]
    Flat,
    /// Lit smoke that curls and tears, glowing sparks, tumbling chips.
    Drawn,
    /// [`Self::Drawn`], with fuller smoke and a wider glow.
    Rich,
}

/// How many pixels the frame is rasterised into, and how many samples each one
/// takes. These two knobs scale with screen area, not scene content.
///
/// `max_scale_factor` is not a resolution. It caps the DPI scale from the
/// compositor; the window keeps its logical size and layout. On a 1x display it
/// changes nothing. On a 2x display it halves each axis of the raster (for
/// example 3200x1800 to 1600x900). Integrated GPUs and handhelds pay this cost
/// in full.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RasterBudget {
    /// Upper bound on the window's DPI scale factor. `None` honours the
    /// compositor.
    pub max_scale_factor: Option<f32>,
    /// MSAA samples per pixel: 1 (off), 2, 4, or 8.
    ///
    /// MSAA antialiases geometry edges. 2D sprites are axis-aligned quads, so
    /// it helps only gizmos, lines, and shapes. It is a tier knob so tiers that
    /// can afford it keep it.
    ///
    /// Above 1 it also adds a full-frame `msaa_writeback` pass, so its cost
    /// compounds with `max_scale_factor`.
    ///
    /// This field is `pub(crate)` because it is the request, not the rendered
    /// value. `AMBITION_MSAA` accepts any `u8`, and
    /// [`Self::sanitized_msaa_samples`] rounds it down to a count Bevy supports
    /// (3 -> 2, 16 -> 8). Consumers outside this crate must use the accessor.
    pub(crate) msaa_samples: u8,
}

impl Default for RasterBudget {
    /// The default is the engine behaviour from before this field existed:
    /// honour the compositor's scale, and Bevy's default 4x MSAA. An older
    /// settings file therefore keeps its behaviour.
    fn default() -> Self {
        Self {
            max_scale_factor: None,
            msaa_samples: 4,
        }
    }
}

impl RasterBudget {
    /// Bevy wants a power-of-two sample count it recognises; anything else is
    /// a typo in a config file and must not reach the renderer.
    pub fn sanitized_msaa_samples(&self) -> u8 {
        match self.msaa_samples {
            0 | 1 => 1,
            2 => 2,
            4 => 4,
            8 => 8,
            // Round DOWN to the nearest supported tier. A machine that asked
            // for more than it can name should not be handed more work.
            other if other > 8 => 8,
            other if other > 4 => 4,
            _ => 2,
        }
    }

    /// The scale factor to actually use, given what the compositor reported.
    /// `None` means "do not override".
    pub fn effective_scale_factor(&self, reported: f32) -> Option<f32> {
        let cap = self.max_scale_factor?;
        // Only ever a CAP. A display reporting less than the cap keeps its own
        // value; raising it would be inventing pixels nobody asked for.
        (reported > cap).then_some(cap)
    }
}

/// Water on the outlines of characters and small props.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RainOnBodies {
    #[default]
    Off,
    Drawn,
}

/// How a glowing body's light is drawn ([`GlowBudget`]).
///
/// The light is a wide, faint gradient (the player's highlight is 1.6 body
/// heights across at 1.8% opacity). The world draws into an 8-bit target, so
/// a gradient that faint lands on two or three stored levels and reads as
/// hard rings; only a dithered shader draws it smooth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActorGlowQuality {
    /// No glow.
    Off,
    /// One tinted sprite of a soft round mask: no shader. It can band. The
    /// default, for a saved budget from before the field: what it drew then.
    #[default]
    Mask,
    /// A small shader: the falloff computed per pixel and dithered on the
    /// screen, so it has no rings. One quad, like the mask.
    Smooth,
    /// Light: the falloff of a lamp (a bright core, a long soft tail) added
    /// to what is behind it rather than painted over it, dithered.
    Light,
}

/// How a dark room's darkness is drawn ([`GlowBudget`]): the room's level
/// fields `darkness` and `ambient` say how dark it is. Every tier can play
/// every room, so the cheapest tier draws it flat and caps it at half.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DarknessQuality {
    /// One flat veil, at most half dark: nothing that must be seen is hidden.
    Flat,
    /// The veil with a soft hole of light round each player. The default,
    /// for a saved budget from before the field.
    #[default]
    AroundThePlayer,
    /// A light map over the view: the player's light and every lamp of the
    /// room (`LightSource`) take the darkness away where they reach.
    ///
    /// The alias is a tier that a saved budget can name: it had shadows.
    #[serde(alias = "ShadowedLightMap")]
    LightMap,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlowBudget {
    pub actor_glow: ActorGlowQuality,
    /// `serde(default)`: a budget saved before the field parses.
    #[serde(default)]
    pub darkness: DarknessQuality,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VisualQualityBudget {
    pub portal: PortalCaptureBudget,
    pub sprites: SpriteTextureBudget,
    pub backgrounds: BackgroundTextureBudget,
    pub parallax: ParallaxBudget,
    pub shaders: ShaderBudget,
    pub particles: ParticleBudget,
    /// `serde(default)` is required. `VisualQualitySettings.custom` is saved in
    /// `settings.ron`, so a field added later is missing from older files.
    /// Without a default, the whole `settings.ron` parse fails and the user
    /// loses all settings:
    ///
    /// ```text
    /// WARN could not parse settings file .../settings.ron:
    ///      Unexpected missing field named `raster` in `VisualQualityBudget`;
    ///      using defaults
    /// ```
    ///
    /// Every new field on a saved settings struct needs this. Guarded by
    /// `settings_ron_without_raster_still_parses`.
    #[serde(default)]
    pub raster: RasterBudget,
    /// The light about a glowing body. `serde(default)` for the reason above.
    #[serde(default)]
    pub glow: GlowBudget,
    #[serde(default)]
    pub rain_on_bodies: RainOnBodies,
}

impl VisualQualityBudget {
    /// The tier a sprite sheet loads at on this device. `None` is a host with
    /// no resolved quality.
    pub fn sheet_tier(quality: Option<&Self>) -> TextureResolutionScale {
        quality
            .map(|q| q.sprites.effective_scale())
            // The Android package has no full-size page of a sheet with smaller tiers
            // (`package_asset_guard.py`, `android_replaced_images`).
            .unwrap_or(if REDUCED_TEXTURES { TextureResolutionScale::Half } else { TextureResolutionScale::Full })
    }

    /// Apply the installed texture limit without changing the saved profile.
    /// A sheet with no scaled art can still use its original pages.
    fn limit_texture_scale(&mut self, limit: TextureResolutionScale) {
        self.sprites.resolution_scale = self.sprites.effective_scale().min(limit);
        self.sprites.prefer_scaled_variants = true;
        self.backgrounds.resolution_scale = if self.backgrounds.prefer_scaled_variants {
            self.backgrounds.resolution_scale.min(limit)
        } else {
            limit
        };
        self.backgrounds.prefer_scaled_variants = true;
        self.parallax.resolution_scale = self.parallax.resolution_scale.min(limit);
    }

    pub fn for_profile(profile: VisualQualityProfile) -> Self {
        match profile {
            // Potato: strip everything. One portal window at a time; no
            // parallax, no shaders; almost no
            // particles; `Potato` texture tier (per-sheet 8px floor).
            VisualQualityProfile::Potato => Self {
                portal: PortalCaptureBudget {
                    max_active_captures: 1,
                },
                sprites: SpriteTextureBudget {
                    resolution_scale: TextureResolutionScale::Potato,
                    prefer_scaled_variants: true,
                },
                backgrounds: BackgroundTextureBudget {
                    resolution_scale: TextureResolutionScale::Potato,
                    max_texture_resolution: 256,
                    prefer_scaled_variants: true,
                },
                parallax: ParallaxBudget {
                    enabled: false,
                    max_layers: Some(0),
                    resolution_scale: TextureResolutionScale::Potato,
                    scenery_depth: Some(1200.0),
                },
                shaders: ShaderBudget {
                    screen_shader_scale: 0.0,
                    allow_expensive_materials: false,
                    allow_showcase_materials: false,
                },
                particles: ParticleBudget {
                    max_particles: 16,
                    spawn_rate_scale: 0.1,
                    detail: ParticleDetail::Flat,
                },
                rain_on_bodies: RainOnBodies::Off,
                glow: GlowBudget { actor_glow: ActorGlowQuality::Off, darkness: DarknessQuality::Flat },
                raster: RasterBudget {
                    max_scale_factor: Some(1.0),
                    msaa_samples: 1,
                },
            },
            VisualQualityProfile::Low => Self {
                portal: PortalCaptureBudget {
                    max_active_captures: 1,
                },
                sprites: SpriteTextureBudget {
                    resolution_scale: TextureResolutionScale::Half,
                    prefer_scaled_variants: true,
                },
                backgrounds: BackgroundTextureBudget {
                    resolution_scale: TextureResolutionScale::Half,
                    max_texture_resolution: 1024,
                    prefer_scaled_variants: true,
                },
                parallax: ParallaxBudget {
                    enabled: true,
                    max_layers: Some(2),
                    resolution_scale: TextureResolutionScale::Half,
                    scenery_depth: Some(2500.0),
                },
                shaders: ShaderBudget {
                    screen_shader_scale: 0.5,
                    allow_expensive_materials: false,
                    allow_showcase_materials: false,
                },
                particles: ParticleBudget {
                    max_particles: 128,
                    spawn_rate_scale: 0.5,
                    detail: ParticleDetail::Flat,
                },
                rain_on_bodies: RainOnBodies::Off,
                glow: GlowBudget { actor_glow: ActorGlowQuality::Mask, darkness: DarknessQuality::AroundThePlayer },
                raster: RasterBudget {
                    max_scale_factor: Some(1.0),
                    msaa_samples: 1,
                },
            },
            VisualQualityProfile::Medium => Self {
                portal: PortalCaptureBudget {
                    max_active_captures: 1,
                },
                sprites: SpriteTextureBudget {
                    resolution_scale: TextureResolutionScale::Half,
                    prefer_scaled_variants: true,
                },
                backgrounds: BackgroundTextureBudget {
                    resolution_scale: TextureResolutionScale::Half,
                    max_texture_resolution: 1536,
                    prefer_scaled_variants: true,
                },
                parallax: ParallaxBudget {
                    enabled: true,
                    max_layers: Some(3),
                    resolution_scale: TextureResolutionScale::Half,
                    scenery_depth: None,
                },
                shaders: ShaderBudget {
                    screen_shader_scale: 0.75,
                    allow_expensive_materials: true,
                    allow_showcase_materials: false,
                },
                particles: ParticleBudget {
                    max_particles: 256,
                    spawn_rate_scale: 0.75,
                    detail: ParticleDetail::Drawn,
                },
                rain_on_bodies: RainOnBodies::Off,
                glow: GlowBudget { actor_glow: ActorGlowQuality::Mask, darkness: DarknessQuality::AroundThePlayer },
                raster: RasterBudget {
                    max_scale_factor: Some(1.0),
                    msaa_samples: 1,
                },
            },
            VisualQualityProfile::High | VisualQualityProfile::Custom => Self {
                portal: PortalCaptureBudget {
                    max_active_captures: 2,
                },
                sprites: SpriteTextureBudget {
                    resolution_scale: TextureResolutionScale::Full,
                    prefer_scaled_variants: false,
                },
                backgrounds: BackgroundTextureBudget {
                    resolution_scale: TextureResolutionScale::Full,
                    max_texture_resolution: 2048,
                    prefer_scaled_variants: false,
                },
                parallax: ParallaxBudget {
                    enabled: true,
                    max_layers: None,
                    resolution_scale: TextureResolutionScale::Full,
                    scenery_depth: None,
                },
                shaders: ShaderBudget {
                    screen_shader_scale: 1.0,
                    allow_expensive_materials: true,
                    allow_showcase_materials: false,
                },
                particles: ParticleBudget {
                    max_particles: 512,
                    spawn_rate_scale: 1.0,
                    detail: ParticleDetail::Rich,
                },
                rain_on_bodies: RainOnBodies::Off,
                glow: GlowBudget { actor_glow: ActorGlowQuality::Smooth, darkness: DarknessQuality::LightMap },
                raster: RasterBudget {
                    max_scale_factor: None,
                    msaa_samples: 1,
                },
            },
            VisualQualityProfile::Ultra => Self {
                portal: PortalCaptureBudget {
                    max_active_captures: 4,
                },
                sprites: SpriteTextureBudget {
                    resolution_scale: TextureResolutionScale::Full,
                    prefer_scaled_variants: false,
                },
                backgrounds: BackgroundTextureBudget {
                    resolution_scale: TextureResolutionScale::Full,
                    max_texture_resolution: 4096,
                    prefer_scaled_variants: false,
                },
                parallax: ParallaxBudget {
                    enabled: true,
                    max_layers: None,
                    resolution_scale: TextureResolutionScale::Full,
                    scenery_depth: None,
                },
                shaders: ShaderBudget {
                    screen_shader_scale: 1.0,
                    allow_expensive_materials: true,
                    allow_showcase_materials: true,
                },
                particles: ParticleBudget {
                    max_particles: 1024,
                    spawn_rate_scale: 1.0,
                    detail: ParticleDetail::Rich,
                },
                rain_on_bodies: RainOnBodies::Drawn,
                glow: GlowBudget { actor_glow: ActorGlowQuality::Light, darkness: DarknessQuality::LightMap },
                raster: RasterBudget {
                    max_scale_factor: None,
                    msaa_samples: 4,
                },
            },
        }
    }

    pub fn clamp_all(&mut self) {
        self.portal.max_active_captures = self.portal.max_active_captures.clamp(1, 16);
        self.backgrounds.max_texture_resolution =
            self.backgrounds.max_texture_resolution.clamp(256, 8192);
        if let Some(max_layers) = &mut self.parallax.max_layers {
            *max_layers = (*max_layers).min(16);
        }
        self.shaders.screen_shader_scale = self.shaders.screen_shader_scale.clamp(0.0, 1.0);
        self.particles.max_particles = self.particles.max_particles.clamp(1, 100_000);
        self.particles.spawn_rate_scale = self.particles.spawn_rate_scale.clamp(0.0, 1.0);
    }
}

impl Default for VisualQualityBudget {
    fn default() -> Self {
        Self::for_profile(default_visual_quality_profile())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VisualQualitySettings {
    #[serde(default = "default_visual_quality_profile")]
    pub profile: VisualQualityProfile,
    #[serde(default)]
    pub custom: VisualQualityBudget,
    /// Whether this profile has already been seeded from the detected adapter.
    ///
    /// The seed must happen once: [`seed_profile_for_gpu`] is a first-run seed,
    /// and re-deciding every launch would undo the settings menu. It is `false`
    /// in older files, which is correct because those installs are not seeded.
    ///
    /// Seeding also requires the profile to still be the default, so a player
    /// who chose a tier keeps it. The one false positive (a choice equal to the
    /// OS default) costs one tier change, once.
    #[serde(default)]
    pub hardware_seeded: bool,
}

impl VisualQualitySettings {
    /// Apply the one-time hardware seed, returning the tier if it changed.
    ///
    /// The decision is here, not at the render seam, so unit tests can run it
    /// without a GPU. The render layer only names the adapter class.
    ///
    /// Returns `None` when nothing changed: already seeded, or the player has
    /// moved the tier off its default.
    pub fn seed_from_hardware(&mut self, class: DetectedGpuClass) -> Option<VisualQualityProfile> {
        if self.hardware_seeded {
            return None;
        }
        // Record the attempt even when nothing moves, or a player who chose
        // their tier earlier is re-examined on every launch.
        self.hardware_seeded = true;
        if self.profile != default_visual_quality_profile() {
            return None;
        }
        let seeded = seed_profile_for_gpu(class);
        if seeded == self.profile {
            return None;
        }
        self.profile = seeded;
        Some(seeded)
    }

    pub fn resolved_budget(&self) -> VisualQualityBudget {
        if self.profile == VisualQualityProfile::Custom {
            self.custom.clone()
        } else {
            VisualQualityBudget::for_profile(self.profile)
        }
    }

    pub fn clamp_all(&mut self) {
        self.custom.clamp_all();
    }
}

impl Default for VisualQualitySettings {
    fn default() -> Self {
        let profile = default_visual_quality_profile();
        Self {
            profile,
            custom: VisualQualityBudget::for_profile(profile),
            // A fresh settings block is not seeded yet.
            hardware_seeded: false,
        }
    }
}

/// The visual quality a running process has RESOLVED: the boot override if one
/// is in force, else the persisted setting, with the raster environment
/// overrides folded in.
///
/// This is the one authority, below every consumer. The render side publishes
/// it as a resource and keeps it current. Character residency (room-transition
/// ration, global materializer, quality convergence) reads it, or derives it
/// through the same [`Self::from_settings`] when no publisher exists. Do not
/// call `UserSettings::resolved_budget()` directly: a forced profile would
/// then disagree with the persisted one.
///
/// The boot override wins and is not written back. `AMBITION_QUALITY_PROFILE`
/// (set by `run_game.sh` from the launcher config) forces the tier for the
/// process. It uses the tier's own budget table, not the stored `custom` one.
/// While an override is active, the settings menu cannot change quality.
#[derive(bevy::prelude::Resource, Clone, Debug, PartialEq)]
pub struct ResolvedVisualQuality {
    pub profile: VisualQualityProfile,
    pub budget: VisualQualityBudget,
}

impl Default for ResolvedVisualQuality {
    fn default() -> Self {
        Self::resolve(&VisualQualitySettings::default())
    }
}

impl ResolvedVisualQuality {
    /// Resolve from the persisted settings, the override winning.
    pub fn from_settings(settings: &crate::settings::UserSettings) -> Self {
        Self::resolve(&settings.video.quality)
    }

    fn resolve(settings: &VisualQualitySettings) -> Self {
        let (profile, mut budget) = match profile_override_from_env() {
            Some(forced) => (forced, VisualQualityBudget::for_profile(forced)),
            None => (settings.profile, settings.resolved_budget()),
        };
        if REDUCED_TEXTURES {
            budget.limit_texture_scale(TextureResolutionScale::Half);
        }
        budget.raster = budget.raster.with_env_overrides();
        Self { profile, budget }
    }

    /// The published resource when a publisher is installed, else the same
    /// resolution derived from the settings -- so a composition without the
    /// render plugin still agrees with one that has it.
    pub fn current<'a>(
        published: Option<&'a Self>,
        settings: Option<&crate::settings::UserSettings>,
    ) -> std::borrow::Cow<'a, Self> {
        match (published, settings) {
            (Some(live), _) => std::borrow::Cow::Borrowed(live),
            (None, Some(settings)) => std::borrow::Cow::Owned(Self::from_settings(settings)),
            (None, None) => std::borrow::Cow::Owned(Self::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_textures_keep_smaller_tiers_and_limit_custom_full_requests() {
        let mut budget = VisualQualityBudget::for_profile(VisualQualityProfile::Potato);
        budget.sprites.prefer_scaled_variants = false;
        budget.limit_texture_scale(TextureResolutionScale::Half);
        assert_eq!(budget.sprites.effective_scale(), TextureResolutionScale::Half);
        assert_eq!(budget.backgrounds.resolution_scale, TextureResolutionScale::Potato);
        assert_eq!(budget.parallax.resolution_scale, TextureResolutionScale::Potato);
    }
}
