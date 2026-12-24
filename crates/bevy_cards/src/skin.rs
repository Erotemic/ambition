//! The table's look: cards, chips, felt, rail, room, fonts and colours.
//!
//! A host supplies a [`TableSkin`]. Without one the plugin draws a plain skin
//! of its own ([`placeholder_skin`]), so a table works with no assets at all.

use bevy::prelude::*;
use bevy_poker_core::{Card, Chips, Suit};

/// How card faces are drawn.
#[derive(Clone, Debug)]
pub enum CardFaces {
    /// One image holding all 52 faces: `columns` 13 ranks (two to ace), `rows`
    /// four suits (clubs, diamonds, hearts, spades), each `cell` pixels.
    Atlas { image: Handle<Image>, cell: UVec2, gap: UVec2 },
    /// A blank face plus a pip per suit; the rank is drawn as text over it.
    Plain { blank: Handle<Image>, pips: [Handle<Image>; 4] },
}

/// A chip's look.
#[derive(Clone, Debug)]
pub struct ChipArt {
    /// A chip seen from above at the table's angle, drawn white with grey
    /// marks: tinted per denomination.
    pub image: Handle<Image>,
    /// Pre-coloured images per denomination, used instead of tinting when set.
    pub coloured: Vec<Handle<Image>>,
    /// Denominations, largest first, with their tint.
    pub denominations: Vec<(Chips, Color)>,
    /// A chip's drawn size in canvas units.
    pub size: Vec2,
    /// How far each chip in a stack rises above the one below it.
    pub rise: f32,
}

/// Colours for text and panels.
#[derive(Clone, Debug)]
pub struct Palette {
    pub plate: Color,
    pub plate_edge: Color,
    pub plate_text: Color,
    pub plate_dim: Color,
    pub accent: Color,
    pub gold: Color,
    pub felt_text: Color,
    pub button: Color,
    pub button_hover: Color,
    pub button_text: Color,
    pub button_disabled: Color,
    pub fold: Color,
    pub raise: Color,
    pub bubble: Color,
    pub bubble_text: Color,
    pub highlight: Color,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            plate: Color::srgba(0.12, 0.07, 0.04, 0.88),
            plate_edge: Color::srgb(0.78, 0.6, 0.32),
            plate_text: Color::srgb(0.98, 0.93, 0.82),
            plate_dim: Color::srgb(0.7, 0.62, 0.5),
            accent: Color::srgb(0.95, 0.75, 0.35),
            gold: Color::srgb(1.0, 0.84, 0.4),
            felt_text: Color::srgba(0.96, 0.92, 0.78, 0.92),
            button: Color::srgb(0.36, 0.2, 0.1),
            button_hover: Color::srgb(0.5, 0.3, 0.15),
            button_text: Color::srgb(0.99, 0.94, 0.82),
            button_disabled: Color::srgba(0.25, 0.18, 0.12, 0.6),
            fold: Color::srgb(0.45, 0.14, 0.11),
            raise: Color::srgb(0.2, 0.36, 0.2),
            bubble: Color::srgb(0.99, 0.96, 0.88),
            bubble_text: Color::srgb(0.18, 0.1, 0.06),
            highlight: Color::srgb(1.0, 0.86, 0.45),
        }
    }
}

/// Everything the table draws with.
#[derive(Resource, Clone, Debug)]
pub struct TableSkin {
    pub faces: CardFaces,
    pub back: Handle<Image>,
    pub chips: ChipArt,
    /// The table top: felt and rail in one image, drawn at `table_size`.
    pub table: Handle<Image>,
    pub table_size: Vec2,
    /// The near half of the rail, drawn again in front of the cards and chips
    /// on the felt and of the seated characters' lower bodies.
    pub rail_front: Option<Handle<Image>>,
    /// The room behind the table, drawn at `backdrop_size` (larger than the
    /// canvas so that any window shape is covered).
    pub backdrop: Option<Handle<Image>>,
    pub backdrop_size: Vec2,
    pub backdrop_color: Color,
    pub dealer_button: Handle<Image>,
    pub dealer_button_size: Vec2,
    /// Text drawn over the dealer button, for art that has none of its own.
    pub dealer_button_label: Option<String>,
    /// A soft round light, for glows and the turn marker.
    pub glow: Handle<Image>,
    /// A rounded panel drawn white (tinted), sliced at `panel_border`: name
    /// plates, labels and speech bubbles.
    pub panel: Handle<Image>,
    pub panel_border: f32,
    pub font: bevy::text::FontSource,
    /// For names, numbers on the felt and headings.
    pub display_font: bevy::text::FontSource,
    pub palette: Palette,
}

/// The part of a sheet of faces that shows `card` ([`CardFaces::Atlas`]).
pub fn face_rect(card: Card, cell: UVec2, gap: UVec2) -> Rect {
    let place = UVec2::new(u32::from(card.rank.value() - 2), u32::from(card.suit.index()));
    let min = (place * (cell + gap)).as_vec2();
    Rect::from_corners(min, min + cell.as_vec2())
}

impl TableSkin {
    /// The sprite of a card face.
    pub fn face_sprite(&self, card: Card) -> Sprite {
        match &self.faces {
            CardFaces::Atlas { image, cell, gap } => {
                Sprite {
                    image: image.clone(),
                    rect: Some(face_rect(card, *cell, *gap)),
                    custom_size: Some(crate::layout::CARD_SIZE),
                    ..default()
                }
            }
            CardFaces::Plain { blank, .. } => Sprite {
                image: blank.clone(),
                custom_size: Some(crate::layout::CARD_SIZE),
                ..default()
            },
        }
    }

    pub fn back_sprite(&self) -> Sprite {
        Sprite { image: self.back.clone(), custom_size: Some(crate::layout::CARD_SIZE), ..default() }
    }

    /// Split an amount into chips, largest first, as a dealer would stack
    /// it: in a denomination there are at least four of, so a stack reads as
    /// towers rather than one big chip, and in no more than 60 chips.
    pub fn chips_for(&self, amount: Chips) -> Vec<usize> {
        let denominations = &self.chips.denominations;
        let mut start = denominations.iter().position(|(value, _)| *value > 0 && amount / value >= 4).unwrap_or(denominations.len().saturating_sub(1));
        loop {
            let mut chips = Self::greedy(denominations, start, amount);
            if chips.len() <= 60 || start == 0 {
                Self::vary(denominations, &mut chips);
                return chips;
            }
            start -= 1;
        }
    }

    /// A pile of one colour reads as a block: break two of its chips into
    /// the next smaller chip, when that makes a short column.
    fn vary(denominations: &[(Chips, Color)], chips: &mut Vec<usize>) {
        let Some(&top) = chips.first() else { return };
        if chips.len() < 4 || chips.iter().any(|&d| d != top) {
            return;
        }
        let Some((value, _)) = denominations.get(top) else { return };
        let Some((smaller, _)) = denominations.get(top + 1).filter(|(v, _)| *v > 0) else { return };
        let each = 2 * value / smaller;
        if 2 * value % smaller != 0 || each > 10 {
            return;
        }
        chips.truncate(chips.len() - 2);
        chips.extend(std::iter::repeat_n(top + 1, each as usize));
    }

    fn greedy(denominations: &[(Chips, Color)], start: usize, amount: Chips) -> Vec<usize> {
        let mut left = amount;
        let mut out = Vec::new();
        for (i, (value, _)) in denominations.iter().enumerate().skip(start) {
            while left >= *value && *value > 0 {
                out.push(i);
                left -= value;
            }
        }
        out
    }

    pub fn chip_sprite(&self, denomination: usize) -> Sprite {
        match self.chips.coloured.get(denomination) {
            Some(image) => Sprite { image: image.clone(), custom_size: Some(self.chips.size), ..default() },
            None => Sprite {
                image: self.chips.image.clone(),
                color: self.chips.denominations.get(denomination).map_or(Color::WHITE, |d| d.1),
                custom_size: Some(self.chips.size),
                ..default()
            },
        }
    }
}

/// A small anti-aliased rasteriser for the plain skin.
pub mod raster {
    use bevy::prelude::*;

    pub struct Canvas {
        pub w: u32,
        pub h: u32,
        pub px: Vec<[f32; 4]>,
    }

    impl Canvas {
        pub fn new(w: u32, h: u32) -> Self {
            Self { w, h, px: vec![[0.0; 4]; (w * h) as usize] }
        }

        /// Paint `color` where `coverage(x, y)` (0..1, pixel centres) is positive.
        pub fn paint(&mut self, color: [f32; 4], coverage: impl Fn(f32, f32) -> f32) {
            for y in 0..self.h {
                for x in 0..self.w {
                    let c = coverage(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0) * color[3];
                    if c <= 0.0 {
                        continue;
                    }
                    let p = &mut self.px[(y * self.w + x) as usize];
                    let a = c + p[3] * (1.0 - c);
                    for i in 0..3 {
                        p[i] = if a > 0.0 { (color[i] * c + p[i] * p[3] * (1.0 - c)) / a } else { 0.0 };
                    }
                    p[3] = a;
                }
            }
        }

        pub fn into_image(self) -> Image {
            let data: Vec<u8> = self
                .px
                .iter()
                .flat_map(|p| [p[0], p[1], p[2], p[3]].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
                .collect();
            Image::new(
                bevy::render::render_resource::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 },
                bevy::render::render_resource::TextureDimension::D2,
                data,
                bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
                bevy::asset::RenderAssetUsages::RENDER_WORLD,
            )
        }
    }

    /// Coverage from a signed distance (negative inside), one pixel of blur.
    pub fn aa(d: f32) -> f32 {
        (0.5 - d).clamp(0.0, 1.0)
    }

    pub fn rounded_rect(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
        let qx = (x - cx).abs() - (hw - r);
        let qy = (y - cy).abs() - (hh - r);
        let outside = Vec2::new(qx.max(0.0), qy.max(0.0)).length();
        outside + qx.max(qy).min(0.0) - r
    }

    pub fn ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
        // An approximate distance, good enough at these sizes.
        let k = (((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2)).sqrt();
        (k - 1.0) * rx.min(ry)
    }

    pub fn circle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
        Vec2::new(x - cx, y - cy).length() - r
    }

    pub fn hex(rgb: u32, a: f32) -> [f32; 4] {
        [((rgb >> 16) & 255) as f32 / 255.0, ((rgb >> 8) & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0, a]
    }
}

fn suit_pip(suit: Suit, size: u32) -> Image {
    use raster::*;
    let mut c = Canvas::new(size, size);
    let s = size as f32;
    let color = if suit.is_red() { hex(0xb3261e, 1.0) } else { hex(0x1d1b1a, 1.0) };
    let (m, r) = (s * 0.5, s * 0.22);
    match suit {
        Suit::Hearts => c.paint(color, |x, y| {
            let lobes = circle(x, y, m - r * 0.95, s * 0.36, r).min(circle(x, y, m + r * 0.95, s * 0.36, r));
            // A downward point: the region below the lobes inside a V.
            let v = ((x - m).abs() * 1.05 + (y - s * 0.88)).max(s * 0.36 - y);
            aa(lobes.min(v))
        }),
        Suit::Diamonds => c.paint(color, |x, y| aa(((x - m).abs() / (s * 0.36) + (y - m).abs() / (s * 0.46) - 1.0) * s * 0.3)),
        Suit::Spades => c.paint(color, |x, y| {
            let lobes = circle(x, y, m - r * 0.95, s * 0.6, r).min(circle(x, y, m + r * 0.95, s * 0.6, r));
            let v = ((x - m).abs() * 1.05 - (y - s * 0.1)).max(y - s * 0.6);
            let stem = ((x - m).abs() - s * 0.05 - (y - s * 0.62) * 0.25).max((y - s * 0.92).abs() - s * 0.3).max(s * 0.62 - y);
            aa(lobes.min(v).min(stem))
        }),
        Suit::Clubs => c.paint(color, |x, y| {
            let r = s * 0.2;
            let leaves = circle(x, y, m, s * 0.3, r)
                .min(circle(x, y, m - r * 1.05, s * 0.56, r))
                .min(circle(x, y, m + r * 1.05, s * 0.56, r));
            let stem = ((x - m).abs() - s * 0.05 - (y - s * 0.55) * 0.3).max((y - s * 0.75).abs() - s * 0.2);
            aa(leaves.min(stem))
        }),
    }
    c.into_image()
}

/// The plugin's own plain skin: drawn in code, no files.
pub fn placeholder_skin(images: &mut Assets<Image>) -> TableSkin {
    use raster::*;
    let mut card = |back: bool| {
        let (w, h) = (250u32, 350u32);
        let mut c = Canvas::new(w, h);
        let (cx, cy, hw, hh) = (w as f32 / 2.0, h as f32 / 2.0, w as f32 / 2.0 - 2.0, h as f32 / 2.0 - 2.0);
        c.paint(hex(0x6b5a45, 1.0), |x, y| aa(rounded_rect(x, y, cx, cy, hw, hh, 18.0)));
        c.paint(hex(0xfbf6ea, 1.0), |x, y| aa(rounded_rect(x, y, cx, cy, hw - 3.0, hh - 3.0, 16.0)));
        if back {
            c.paint(hex(0x7d1f1a, 1.0), |x, y| aa(rounded_rect(x, y, cx, cy, hw - 14.0, hh - 14.0, 10.0)));
            c.paint(hex(0xd9a441, 0.9), |x, y| {
                let d = rounded_rect(x, y, cx, cy, hw - 24.0, hh - 24.0, 6.0);
                aa(d.abs() - 1.5)
            });
            c.paint(hex(0x9c2d24, 1.0), |x, y| {
                let inside = rounded_rect(x, y, cx, cy, hw - 30.0, hh - 30.0, 4.0) < 0.0;
                let u = ((x + y) / 22.0).fract();
                let v = ((x - y) / 22.0).fract();
                if inside && (u < 0.18 || v < 0.18) { 1.0 } else { 0.0 }
            });
        }
        images.add(c.into_image())
    };
    let blank = card(false);
    let back = card(true);
    let pips = [Suit::Clubs, Suit::Diamonds, Suit::Hearts, Suit::Spades].map(|s| images.add(suit_pip(s, 96)));

    // A chip seen from above at an angle: an ellipse with edge marks.
    let chip = {
        let (w, h) = (96u32, 72u32);
        let mut c = Canvas::new(w, h);
        let (cx, cy, rx, ry) = (48.0, 32.0, 44.0, 28.0);
        // The chip's edge below its top face.
        c.paint(hex(0x9a9a9a, 1.0), |x, y| aa(ellipse(x, y, cx, cy + 7.0, rx, ry)).max(if (y - cy).abs() < 7.0 && (x - cx).abs() < rx { 1.0 } else { 0.0 }) * if y > cy { 1.0 } else { 0.0 });
        c.paint(hex(0xffffff, 1.0), |x, y| aa(ellipse(x, y, cx, cy, rx, ry)));
        c.paint(hex(0xe8e8e8, 1.0), |x, y| {
            let a = (y - cy).atan2((x - cx) * ry / rx);
            let stripe = ((a / std::f32::consts::TAU * 8.0).fract() < 0.22) as u8 as f32;
            let ring = ellipse(x, y, cx, cy, rx, ry) > -8.0;
            if ring { stripe } else { 0.0 }
        });
        c.paint(hex(0xd0d0d0, 1.0), |x, y| aa(ellipse(x, y, cx, cy, rx * 0.55, ry * 0.55).abs() - 1.2));
        images.add(c.into_image())
    };

    let table = {
        let (w, h) = (1760u32, 760u32);
        let mut c = Canvas::new(w, h);
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        c.paint(hex(0x3b2112, 1.0), |x, y| aa(ellipse(x, y, cx, cy, 876.0, 376.0)));
        c.paint(hex(0x5a3219, 1.0), |x, y| aa(ellipse(x, y, cx, cy - 6.0, 866.0, 362.0)));
        c.paint(hex(0x1f5a34, 1.0), |x, y| aa(ellipse(x, y, cx, cy, 820.0, 330.0)));
        // A soft lamp-lit middle.
        c.paint(hex(0x2f7a49, 1.0), |x, y| {
            let k = (((x - cx) / 820.0).powi(2) + ((y - cy) / 330.0).powi(2)).sqrt();
            (1.0 - k).clamp(0.0, 1.0).powf(1.4) * 0.9
        });
        c.paint(hex(0xe0c48a, 0.35), |x, y| aa(ellipse(x, y, cx, cy, 700.0, 270.0).abs() - 1.2));
        images.add(c.into_image())
    };

    let dealer_button = {
        let mut c = Canvas::new(80, 64);
        c.paint(hex(0xbdb3a0, 1.0), |x, y| aa(ellipse(x, y, 40.0, 36.0, 36.0, 24.0)));
        c.paint(hex(0xfbf6ea, 1.0), |x, y| aa(ellipse(x, y, 40.0, 30.0, 36.0, 24.0)));
        c.paint(hex(0x1d1b1a, 1.0), |x, y| aa(ellipse(x, y, 40.0, 30.0, 30.0, 19.0).abs() - 1.0));
        images.add(c.into_image())
    };

    let glow = {
        let mut c = Canvas::new(128, 128);
        c.paint([1.0, 1.0, 1.0, 1.0], |x, y| {
            let d = Vec2::new(x - 64.0, y - 64.0).length() / 64.0;
            (1.0 - d).clamp(0.0, 1.0).powi(2)
        });
        images.add(c.into_image())
    };

    let panel = {
        let mut c = Canvas::new(64, 64);
        c.paint([1.0, 1.0, 1.0, 1.0], |x, y| aa(rounded_rect(x, y, 32.0, 32.0, 31.0, 31.0, 14.0)));
        images.add(c.into_image())
    };

    TableSkin {
        faces: CardFaces::Plain { blank, pips },
        panel,
        panel_border: 16.0,
        back,
        chips: ChipArt {
            image: chip,
            coloured: Vec::new(),
            denominations: vec![
                (1000, Color::srgb(0.95, 0.75, 0.25)),
                (500, Color::srgb(0.55, 0.3, 0.7)),
                (100, Color::srgb(0.18, 0.18, 0.2)),
                (25, Color::srgb(0.2, 0.55, 0.3)),
                (5, Color::srgb(0.78, 0.18, 0.15)),
                (1, Color::srgb(0.95, 0.95, 0.92)),
            ],
            size: Vec2::new(44.0, 33.0),
            rise: 4.0,
        },
        table,
        table_size: Vec2::new(1760.0, 760.0),
        rail_front: None,
        backdrop: None,
        backdrop_size: Vec2::new(2400.0, 1400.0),
        backdrop_color: Color::srgb(0.16, 0.09, 0.05),
        dealer_button,
        dealer_button_size: Vec2::new(64.0, 52.0),
        dealer_button_label: Some("D".into()),
        glow,
        font: default(),
        display_font: default(),
        palette: Palette::default(),
    }
}
