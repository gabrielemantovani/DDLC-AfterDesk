//! UI sound effects: DDLC's own menu sounds, from `assets/gui/sfx`.
//!
//! The sounds are decoded once at startup and mixed into the audio output (see
//! [`open_output`]). If there is no audio device, or a sound file is missing, the app just
//! stays silent.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use crate::games::KNOCK;
use rodio::buffer::SamplesBuffer;
use rodio::mixer::Mixer;
use rodio::{ChannelCount, Decoder, DeviceSinkBuilder, MixerDeviceSink, SampleRate, Source};

/// Opens the default audio device, which UI sounds and music share. Playback stops when
/// the returned handle is dropped.
pub fn open_output() -> Option<MixerDeviceSink> {
    match DeviceSinkBuilder::open_default_sink() {
        Ok(mut sink) => {
            sink.log_on_drop(false);
            Some(sink)
        }
        Err(e) => {
            log::warn!("No audio output, sounds and music are off: {e}");
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sfx {
    /// The pointer moved onto something clickable.
    Hover,
    /// Something was clicked.
    Select,
}

impl Sfx {
    fn file_name(self) -> &'static str {
        match self {
            Sfx::Hover => "hover.ogg",
            Sfx::Select => "select.ogg",
        }
    }
}

pub struct SoundPlayer {
    mixer: Option<Mixer>,
    hover: Option<SamplesBuffer>,
    select: Option<SamplesBuffer>,
}

impl SoundPlayer {
    /// Loads the sounds from `sfx_dir`, to play on `mixer`.
    pub fn new(mixer: Option<Mixer>, sfx_dir: &Path) -> Self {
        let load = |sfx: Sfx| {
            let path = sfx_dir.join(sfx.file_name());
            match decode(&path) {
                Ok(buffer) => Some(buffer),
                Err(e) => {
                    log::warn!("Failed to load sound {}: {e}", path.display());
                    None
                }
            }
        };
        Self {
            hover: load(Sfx::Hover),
            select: load(Sfx::Select),
            mixer,
        }
    }

    /// Plays `sfx` at `volume` (0–100). Sounds can overlap.
    pub fn play(&self, sfx: Sfx, volume: u32) {
        let Some(mixer) = &self.mixer else { return };
        let buffer = match sfx {
            Sfx::Hover => &self.hover,
            Sfx::Select => &self.select,
        };
        let Some(buffer) = buffer else { return };
        if volume == 0 {
            return;
        }
        mixer.add(buffer.clone().amplify(volume.min(100) as f32 / 100.0));
    }
}

impl SoundPlayer {
    /// Plays a piano note, given as a MIDI number.
    pub fn play_note(&self, note: u8, volume: u32) {
        if let Some(mixer) = &self.mixer
            && volume > 0
        {
            let tone = SamplesBuffer::new(ChannelCount::MIN, NOTE_RATE, if note == KNOCK { knock() } else { piano_tone(note) });
            mixer.add(tone.amplify(volume.min(100) as f32 / 100.0));
        }
    }
}

const NOTE_RATE: SampleRate = SampleRate::new(44_100).unwrap();

/// Wood on wood: two low tones that die away at once.
fn knock() -> Vec<f32> {
    let rate = NOTE_RATE.get() as f32;
    (0..(0.12 * rate) as usize)
        .map(|i| {
            let t = i as f32 / rate;
            let wave = |pitch: f32| (std::f32::consts::TAU * pitch * t).sin();
            (0.6 * wave(210.0) * (-t * 45.0).exp() + 0.35 * wave(830.0) * (-t * 90.0).exp())
                * (t / 0.001).min(1.0)
        })
        .collect()
}

/// A struck string: a few overtones, the higher ones dying away sooner.
fn piano_tone(note: u8) -> Vec<f32> {
    const SECONDS: f32 = 1.8;
    const OVERTONES: [f32; 5] = [0.5, 0.25, 0.12, 0.07, 0.04];
    let rate = NOTE_RATE.get() as f32;
    let pitch = 440.0 * 2f32.powf((f32::from(note) - 69.0) / 12.0);
    let total = (SECONDS * rate) as usize;
    (0..total)
        .map(|i| {
            let t = i as f32 / rate;
            // No click at either end.
            let edge = (t / 0.004).min(1.0) * ((SECONDS - t) / 0.05).min(1.0);
            let sum: f32 = OVERTONES
                .iter()
                .zip(1u8..)
                .map(|(loud, n)| {
                    let n = f32::from(n);
                    loud * (std::f32::consts::TAU * pitch * n * t).sin() * (-t * (1.5 + n)).exp()
                })
                .sum();
            // Several notes sound at once.
            sum * edge * 0.6
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_fade_and_never_clip() {
        for note in [60, 76] {
            let tone = piano_tone(note);
            assert!(tone.iter().all(|s| s.abs() <= 1.0));
            assert!(tone[2_000..4_000].iter().any(|s| s.abs() > 0.2));
            assert!(tone[tone.len() - 1].abs() < 0.01);
        }
    }
}

/// Decodes a whole sound file into memory, so playing it later costs nothing.
fn decode(path: &Path) -> anyhow::Result<SamplesBuffer> {
    let decoder = Decoder::new(BufReader::new(File::open(path)?))?;
    let (channels, rate) = (decoder.channels(), decoder.sample_rate());
    let samples: Vec<_> = decoder.collect();
    Ok(SamplesBuffer::new(channels, rate, samples))
}
