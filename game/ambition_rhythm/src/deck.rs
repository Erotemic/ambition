//! The deck: the song as a record that a hand can stop, turn back and let go.
//!
//! A [`Tape`] is the whole song in memory as two tracks, the player's part
//! and all the rest. One sound plays both from one [`Platter`], so the two
//! cannot drift apart, and a scratch is the song itself read at the
//! platter's position. The sound tells its position to the game, and the
//! highway shows that position.
//!
//! Without a device (a test, a capture) the game moves the platter.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

use bevy::prelude::*;
use bevy_kira_audio::kira::info::Info;
use bevy_kira_audio::kira::sound::{Sound, SoundData};
use bevy_kira_audio::kira::Frame;
use bevy_note_highway::core::Platter;

/// Frames in a second of a tape: the rate the music renderer writes.
pub const TAPE_RATE: u32 = 48_000;
/// Seconds before the song's first note, for the track to come in.
pub const LEAD_IN: f64 = 2.4;
/// Seconds for the player's part to stop or return.
const PART_FADE: f32 = 0.012;

type Pair = [i16; 2];

pub struct Tape {
    part: Vec<Pair>,
    backing: Vec<Pair>,
}

impl Tape {
    pub fn blank(seconds: f64) -> Self {
        let frames = (seconds * f64::from(TAPE_RATE)).ceil() as usize;
        Self { part: vec![[0; 2]; frames], backing: vec![[0; 2]; frames] }
    }

    /// Add a layer's sound from `at` seconds of the song.
    pub fn record(&mut self, is_part: bool, at: f64, gain: f32, frames: &[Frame]) {
        let from = (at * f64::from(TAPE_RATE)).round() as usize;
        let track = if is_part { &mut self.part } else { &mut self.backing };
        let sample = |value: f32| (value * gain * f32::from(i16::MAX)) as i16;
        for (to, frame) in track.iter_mut().skip(from).zip(frames) {
            to[0] = to[0].saturating_add(sample(frame.left));
            to[1] = to[1].saturating_add(sample(frame.right));
        }
    }

    fn at(&self, seconds: f64, part_gain: f32) -> Frame {
        let place = seconds * f64::from(TAPE_RATE);
        if place < 0.0 {
            return Frame::ZERO;
        }
        let index = place as usize;
        let Some((here, next)) = self.part.get(index..index + 2).zip(self.backing.get(index..index + 2)) else {
            return Frame::ZERO;
        };
        let t = (place - index as f64) as f32;
        let side = |s: usize| {
            let between = |track: &[Pair]| f32::from(track[0][s]) * (1.0 - t) + f32::from(track[1][s]) * t;
            (between(here) * part_gain + between(next)) / f32::from(i16::MAX)
        };
        Frame::new(side(0), side(1))
    }
}

/// What the game and the audio thread tell each other.
struct Wire {
    going: AtomicBool,
    ended: AtomicBool,
    part: AtomicBool,
    volume: AtomicU32,
    position: AtomicU64,
}

struct Record {
    tape: Arc<Tape>,
    wire: Arc<Wire>,
    platter: Platter,
    part_gain: f32,
    volume: f32,
}

impl Sound for Record {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        if self.wire.going.load(Relaxed) {
            self.platter.start();
        } else {
            self.platter.stop();
        }
        let part = f32::from(u8::from(self.wire.part.load(Relaxed)));
        let volume = f32::from_bits(self.wire.volume.load(Relaxed));
        let step = dt as f32 / PART_FADE;
        for frame in out {
            let before = self.platter.position();
            let now = self.platter.advance(dt);
            self.part_gain += (part - self.part_gain).clamp(-step, step);
            self.volume += (volume - self.volume).clamp(-step, step);
            // A record that does not turn is silent.
            *frame = if now == before { Frame::ZERO } else { self.tape.at(now, self.part_gain) * self.volume };
        }
        self.wire.position.store(self.platter.position().to_bits(), Relaxed);
    }

    fn finished(&self) -> bool {
        self.wire.ended.load(Relaxed)
    }
}

impl SoundData for Record {
    type Error = ();
    type Handle = ();

    fn into_sound(self) -> Result<(Box<dyn Sound>, ()), ()> {
        Ok((Box::new(self), ()))
    }
}

enum Output {
    Device(Arc<Wire>),
    Silent(Platter),
}

/// The deck that plays the open song.
#[derive(Resource)]
pub struct Deck {
    output: Output,
    going: bool,
    /// The position the game shows. The device tells its position once for
    /// each block of sound, so this goes on between them.
    shown: f64,
}

impl Deck {
    pub fn silent(from: f64) -> Self {
        Self { output: Output::Silent(Platter::playing_from(from)), going: true, shown: from }
    }

    /// Play `tape` on the game's audio device.
    pub fn play(tape: Arc<Tape>, from: f64, volume: f32, device: &mut bevy_kira_audio::AudioOutput) -> Option<Self> {
        let wire = Arc::new(Wire {
            going: AtomicBool::new(true),
            ended: AtomicBool::new(false),
            part: AtomicBool::new(true),
            volume: AtomicU32::new(volume.to_bits()),
            position: AtomicU64::new(from.to_bits()),
        });
        let record = Record { tape, wire: wire.clone(), platter: Platter::playing_from(from), part_gain: 1.0, volume };
        device.manager()?.play(record).ok()?;
        Some(Self { output: Output::Device(wire), going: true, shown: from })
    }

    /// Scratch the record to a stop, or let it go again.
    pub fn set_going(&mut self, going: bool) {
        self.going = going;
        match &mut self.output {
            Output::Device(wire) => wire.going.store(going, Relaxed),
            Output::Silent(platter) if going => platter.start(),
            Output::Silent(platter) => platter.stop(),
        }
    }

    pub fn is_going(&self) -> bool {
        self.going
    }

    /// Let the player's part be heard, or not.
    pub fn set_part(&self, heard: bool) {
        if let Output::Device(wire) = &self.output {
            wire.part.store(heard, Relaxed);
        }
    }

    pub fn set_volume(&self, volume: f32) {
        if let Output::Device(wire) = &self.output {
            wire.volume.store(volume.to_bits(), Relaxed);
        }
    }

    /// Let a frame of `seconds` pass, and give the song time to show.
    pub fn advance(&mut self, seconds: f64) -> f64 {
        self.shown = match &mut self.output {
            Output::Silent(platter) => platter.advance(seconds),
            Output::Device(wire) => {
                let told = f64::from_bits(wire.position.load(Relaxed));
                let guess = self.shown + if self.going { seconds } else { 0.0 };
                follow(guess, told, seconds)
            }
        };
        self.shown
    }
}

impl Drop for Deck {
    fn drop(&mut self) {
        if let Output::Device(wire) = &self.output {
            wire.ended.store(true, Relaxed);
        }
    }
}

/// Go smoothly toward the device's position. The guess is right to within a
/// block of sound while the song plays; in a scratch the device is right.
fn follow(guess: f64, told: f64, seconds: f64) -> f64 {
    const BLOCK: f64 = 0.06;
    let off = told - guess;
    if off.abs() > BLOCK {
        told
    } else {
        guess + off * (1.0 - (-seconds * 6.0).exp())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tape whose sample at each moment says when that moment is.
    fn ramp(seconds: f64) -> Tape {
        let mut tape = Tape::blank(seconds);
        let frames: Vec<_> = (0..(seconds * f64::from(TAPE_RATE)) as usize)
            .map(|i| Frame::from_mono(i as f32 / TAPE_RATE as f32 / seconds as f32))
            .collect();
        tape.record(true, 0.0, 0.5, &frames);
        tape.record(false, 0.0, 0.25, &frames);
        tape
    }

    #[test]
    fn a_layer_is_recorded_at_its_time_and_the_part_can_stop() {
        let tape = ramp(2.0);
        assert!((tape.at(1.0, 1.0).left - 0.375).abs() < 1e-3);
        assert!((tape.at(1.0, 0.0).left - 0.125).abs() < 1e-3);
        assert_eq!(tape.at(-0.5, 1.0), Frame::ZERO);
        assert_eq!(tape.at(9.0, 1.0), Frame::ZERO);
        let mut late = Tape::blank(1.0);
        late.record(false, 0.5, 1.0, &[Frame::from_mono(0.5); 100]);
        assert_eq!(late.at(0.49, 1.0), Frame::ZERO);
        assert!(late.at(0.5005, 1.0).left > 0.4);
    }

    /// The shown time follows a device that tells its time in blocks, with no
    /// step backward and no lag that grows.
    #[test]
    fn the_shown_time_is_smooth_between_blocks_of_sound() {
        let (mut shown, dt) = (0.0, 1.0 / 144.0);
        for frame in 1..2000 {
            let real = f64::from(frame) * dt;
            let told = (real / 0.021).floor() * 0.021;
            let next = follow(shown + dt, told, dt);
            assert!(next > shown, "frame {frame}");
            shown = next;
            assert!((real - shown).abs() < 0.03, "frame {frame}: {shown} for {real}");
        }
    }
}
