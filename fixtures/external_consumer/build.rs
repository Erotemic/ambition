//! Generate the art this crate claims to own.
//!
//! U1 let a consumer address and describe its own character sheet. The half
//! left open was that nothing here decodes a PNG, because this repo does not
//! commit binary or generated art — so the fixture authored a sheet describing
//! a file that did not exist, and "a consumer's character renders from consumer
//! art" stayed a claim about plumbing.
//!
//! A build script closes it without committing a byte. The image is emitted
//! into this crate's own asset tree, which is exactly the tree
//! the consumer's `game://` source reads, so the generated file
//! travels the same path a third party's real art would.
//!
//! ## Why a PNG encoder lives in a fixture
//!
//! Because the fixture's dependency rule is `ambition_platformer2d` + `bevy`, and here
//! the function that embeds a pack — that rule is the evidence it exists to produce, and reaching for
//! `image` to draw a rectangle would spend it. A build script may use `std`
//! alone, and a PNG of one uncompressed block is about eighty lines: signature,
//! IHDR, an IDAT holding a zlib stream of STORED deflate blocks, IEND, each
//! with its CRC. No filtering, no compression, no cleverness — the smallest
//! thing that is genuinely a PNG rather than a file named `.png`.

use std::path::Path;

const WIDTH: u32 = 32;
const HEIGHT: u32 = 48;

fn main() {
    ambition_content_pack::embed::embed_pack("content", &[], &[]);
    println!("cargo:rerun-if-changed=build.rs");
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sprites/outlander_spritesheet.png");
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).expect("the consumer's own sprite folder");
    }
    std::fs::write(&out, encode_png(WIDTH, &outlander_pixels())).expect("write the generated sprite");
    let tiles = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/worlds/cave_tiles.png");
    std::fs::write(&tiles, encode_png(TILES_WIDE * TILE, &cave_tiles())).expect("write the generated tiles");
    let jump = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sfx/jump.wav");
    std::fs::create_dir_all(jump.parent().expect("a folder")).expect("the consumer's own sound folder");
    std::fs::write(&jump, jump_wav()).expect("write the generated sound");
}

/// A tenth of a second of a rising tone, as a mono 16-bit WAV file.
fn jump_wav() -> Vec<u8> {
    const RATE: u32 = 22_050;
    let samples = (0..RATE / 10).flat_map(|n| {
        let seconds = n as f32 / RATE as f32;
        let tone = (std::f32::consts::TAU * (660.0 + 1_650.0 * seconds) * seconds).sin();
        ((tone * (1.0 - seconds * 10.0) * 9_000.0) as i16).to_le_bytes()
    });
    let samples: Vec<u8> = samples.collect();
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + samples.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    for word in [1u16, 1] {
        wav.extend_from_slice(&word.to_le_bytes());
    }
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 2).to_le_bytes());
    for word in [2u16, 16] {
        wav.extend_from_slice(&word.to_le_bytes());
    }
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    wav.extend_from_slice(&samples);
    wav
}

const TILE: u32 = 16;
const TILES_WIDE: u32 = 8;
const TILES_HIGH: u32 = 10;

/// The picture that `cave.ldtk` paints with. Its places are those of the map
/// that `ambition_ldtk_tools world starter` writes: 0 to 46 are earth, by which
/// neighbours are earth too, and 48 to 51 are a plank with its ends.
fn cave_tiles() -> Vec<u8> {
    const INK: [u8; 4] = [43, 33, 52, 255];
    const EARTH: [u8; 4] = [86, 96, 140, 255];
    const MOSS: [u8; 4] = [96, 196, 160, 255];
    const WOOD: [u8; 4] = [206, 156, 92, 255];
    let (north, east, south, west) = (1u32, 4, 16, 64);
    // A corner counts only when the two sides beside it are earth.
    let corners = [(2, north | east), (8, south | east), (32, south | west), (128, north | west)];
    let forms: std::collections::BTreeSet<u32> = (0..256u32)
        .map(|near| {
            let sides = near & (north | east | south | west);
            corners.iter().filter(|(corner, both)| near & corner != 0 && near & both == *both).fold(sides, |form, (corner, _)| form | corner)
        })
        .collect();
    let (wide, last) = (TILES_WIDE * TILE, TILE - 1);
    let mut rgba = vec![0u8; (wide * TILES_HIGH * TILE * 4) as usize];
    let mut dot = |tile: u32, x: u32, y: u32, colour: [u8; 4]| {
        let at = ((tile / TILES_WIDE * TILE + y) * wide + tile % TILES_WIDE * TILE + x) as usize * 4;
        rgba[at..at + 4].copy_from_slice(&colour);
    };
    for (y, x) in (0..TILE).flat_map(|y| (0..TILE).map(move |x| (y, x))) {
        for (tile, form) in forms.iter().enumerate() {
            let ends = |side| form & side == 0;
            let line = (ends(north) && y == 0) || (ends(south) && y == last) || (ends(west) && x == 0) || (ends(east) && x == last);
            dot(tile as u32, x, y, if line { INK } else if ends(north) && y < 5 { MOSS } else { EARTH });
        }
        for (tile, left_end, right_end) in [(48, true, true), (49, true, false), (50, false, false), (51, false, true)] {
            if y < 7 {
                let line = y == 0 || y == 6 || (left_end && x == 0) || (right_end && x == last);
                dot(tile, x, y, if line { INK } else { WOOD });
            }
        }
    }
    rgba
}

/// A recognisable little figure: a lighter head band over a darker body, on
/// transparent background. Deliberately not art — it is a silhouette whose
/// EXTENT is checkable, so a test can assert the sheet's 32×48 frame matches
/// what was drawn rather than trusting the number in two places.
fn outlander_pixels() -> Vec<u8> {
    let mut rgba = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            // A 2px transparent margin at the top and at the sides. The feet are
            // on the bottom edge of the cell: that edge stands on the floor.
            let inside = x >= 2 && x < WIDTH - 2 && y >= 2;
            if !inside {
                continue;
            }
            let head = y < HEIGHT / 3;
            let (r, g, b) = if head {
                (0xE8, 0xC8, 0x90)
            } else {
                (0x3C, 0x6E, 0xA8)
            };
            let i = ((y * WIDTH + x) * 4) as usize;
            rgba[i] = r;
            rgba[i + 1] = g;
            rgba[i + 2] = b;
            rgba[i + 3] = 0xFF;
        }
    }
    rgba
}

/// A PNG of RGBA pixels, `width` in a row.
fn encode_png(width: u32, rgba: &[u8]) -> Vec<u8> {
    let height = rgba.len() as u32 / (width * 4);
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit, RGBA, no interlace
    write_chunk(&mut png, b"IHDR", &ihdr);

    // Scanlines, each prefixed with filter type 0 ("None").
    let mut raw = Vec::with_capacity(rgba.len() + height as usize);
    for row in rgba.chunks_exact((width * 4) as usize) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    write_chunk(&mut png, b"IDAT", &zlib_stored(&raw));
    write_chunk(&mut png, b"IEND", &[]);
    png
}

/// A zlib stream whose deflate blocks are all STORED — valid, and the only
/// shape that needs no compressor.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01]; // deflate, 32K window, no preset dict
    let mut chunks = data.chunks(0xFFFF).peekable();
    while let Some(chunk) = chunks.next() {
        let final_block = u8::from(chunks.peek().is_none());
        out.push(final_block); // BFINAL, BTYPE = 00 (stored)
        let len = chunk.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
