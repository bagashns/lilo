//! Records the microphone as 16 kHz mono, in memory.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SizedSample};

use crate::lang::say;
pub const RATE: u32 = 16_000;
/// Seconds.
const LONGEST: usize = 10 * 60;

pub fn microphones() -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    if let Ok(devices) = cpal::default_host().input_devices() {
        for name in devices.filter_map(|device| device.name().ok()) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

type Level = Arc<dyn Fn(f32) + Send + Sync>;

/// A recording in progress. It stays on the thread that started it.
pub struct Recording {
    stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    rate: u32,
}

impl Recording {
    /// `level` gets how loud it is, 0 to 1, for the bars on the island.
    pub fn start(microphone: &str, level: Level) -> Result<Self, String> {
        let host = cpal::default_host();
        let named = (!microphone.is_empty())
            .then(|| host.input_devices().ok()?.find(|d| d.name().is_ok_and(|name| name == microphone)))
            .flatten();
        let device = named
            .or_else(|| host.default_input_device())
            .ok_or_else(|| say!("Mic-nya nggak ketemu.", "No microphone was found."))?;
        let config = device.default_input_config().map_err(|e| format!("Mic: {e}"))?;
        let samples = Arc::new(Mutex::new(Vec::new()));
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => open::<f32>(&device, &config, samples.clone(), level),
            cpal::SampleFormat::I16 => open::<i16>(&device, &config, samples.clone(), level),
            cpal::SampleFormat::I32 => open::<i32>(&device, &config, samples.clone(), level),
            other => {
                return Err(say!(
                    "Format mic {other} belum didukung.",
                    "The microphone format {other} isn't supported."
                ))
            }
        }
        .map_err(|e| say!("Mic nggak bisa dibuka: {e}", "The microphone can't be opened: {e}"))?;
        stream.play().map_err(|e| say!("Mic nggak bisa dibuka: {e}", "The microphone can't be opened: {e}"))?;
        Ok(Self { stream, samples, rate: config.sample_rate().0 })
    }

    pub fn finish(self) -> Vec<f32> {
        drop(self.stream);
        let samples = std::mem::take(&mut *self.samples.lock().unwrap_or_else(|e| e.into_inner()));
        resample(&samples, self.rate)
    }
}

fn open<T: SizedSample>(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    samples: Arc<Mutex<Vec<f32>>>,
    level: Level,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels()).max(1);
    let most = LONGEST * config.sample_rate().0 as usize;
    device.build_input_stream(
        &config.config(),
        move |data: &[T], _: &_| {
            let mono: Vec<f32> = data
                .chunks(channels)
                .map(|frame| frame.iter().map(|&s| f32::from_sample(s)).sum::<f32>() / channels as f32)
                .collect();
            level(self::level(&mono));
            let mut all = samples.lock().unwrap_or_else(|e| e.into_inner());
            if all.len() < most {
                all.extend(mono);
            }
        },
        |e| log::error!("mic: {e}"),
        None,
    )
}

/// For the bars on the island, 0 to 1.
pub fn level(samples: &[f32]) -> f32 {
    (loudness(samples) * 12.0).min(1.0)
}

fn loudness(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

fn resample(samples: &[f32], rate: u32) -> Vec<f32> {
    if rate == RATE || samples.is_empty() {
        return samples.to_vec();
    }
    let step = f64::from(rate) / f64::from(RATE);
    // Averaging over the step keeps high notes from turning into noise.
    (0..(samples.len() as f64 / step) as usize)
        .map(|i| {
            let from = (i as f64 * step) as usize;
            let to = (((i + 1) as f64 * step).ceil() as usize).clamp(from + 1, samples.len());
            samples[from..to].iter().sum::<f32>() / (to - from) as f32
        })
        .collect()
}

/// Nothing but silence; the model makes things up when it is given that.
pub fn is_quiet(samples: &[f32]) -> bool {
    samples.len() < RATE as usize / 4 || samples.chunks_exact(320).filter(|part| loudness(part) > 0.006).count() < 6
}

/// Plays nothing for as long as it is kept. The echo canceller gives no sound at
/// all while the speakers are off.
pub fn silence() -> Option<cpal::Stream> {
    let device = cpal::default_host().default_output_device()?;
    let config = device.default_output_config().ok()?.config();
    let fill = |data: &mut [f32], _: &cpal::OutputCallbackInfo| data.fill(0.0);
    let stream = device.build_output_stream(&config, fill, |e| log::error!("speaker: {e}"), None).ok()?;
    stream.play().ok()?;
    Some(stream)
}

#[derive(Debug, PartialEq)]
pub enum Cut {
    /// Someone is really talking: not a cough, nor a video from the speakers.
    Began,
    /// One sentence.
    Ended(Vec<f32>),
}

/// Cuts a sound that never stops into sentences, at the pauses.
#[derive(Default)]
pub struct Sentences {
    rest: Vec<f32>,
    /// The last moment before someone speaks, so the first word is whole.
    before: std::collections::VecDeque<(Vec<f32>, bool)>,
    sentence: Vec<f32>,
    /// There may be someone talking.
    open: bool,
    /// There is.
    began: bool,
    loud: usize,
    near: usize,
    quiet: usize,
    /// How loud the room is by itself.
    floor: f32,
}

impl Sentences {
    /// 20 ms.
    const FRAME: usize = RATE as usize / 50;
    const BEFORE: usize = 40;
    const PAUSE: usize = 45;
    const LONGEST: usize = 50 * 30;
    /// Loud frames that make it a sentence.
    const SENTENCE: usize = 14;
    /// And how many of them have to be as loud as someone near the microphone.
    /// What the echo canceller leaves of a video stays around 0.006, a voice
    /// goes over 0.024.
    const NEAR: usize = 5;

    pub fn push(&mut self, sound: &[f32]) -> Vec<Cut> {
        self.rest.extend_from_slice(sound);
        let mut cuts = Vec::new();
        let mut at = 0;
        while at + Self::FRAME <= self.rest.len() {
            let frame = self.rest[at..at + Self::FRAME].to_vec();
            at += Self::FRAME;
            cuts.extend(self.frame(frame));
        }
        self.rest.drain(..at);
        cuts
    }

    fn frame(&mut self, frame: Vec<f32>) -> Option<Cut> {
        let level = loudness(&frame);
        let loud = level > (self.floor * 3.0).clamp(0.006, 0.03);
        let near = level > (self.floor * 4.0).clamp(0.015, 0.03);
        if self.open {
            self.sentence.extend(frame);
            self.loud += usize::from(loud);
            self.near += usize::from(near);
            self.quiet = if loud { 0 } else { self.quiet + 1 };
            if self.quiet < Self::PAUSE && self.sentence.len() < Self::LONGEST * Self::FRAME {
                if self.began || self.loud < Self::SENTENCE || self.near < Self::NEAR {
                    return None;
                }
                self.began = true;
                return Some(Cut::Began);
            }
            self.open = false;
            let sentence = std::mem::take(&mut self.sentence);
            return std::mem::take(&mut self.began).then_some(Cut::Ended(sentence));
        }
        self.floor += (level - self.floor) * if loud { 0.002 } else { 0.05 };
        self.before.push_back((frame, loud));
        if self.before.len() > Self::BEFORE {
            self.before.pop_front();
        }
        let count = self.before.iter().filter(|frame| frame.1).count();
        // A faint sound alone opens nothing, or a long video would fill the
        // sentence before the user says a word.
        if count < 6 || !near {
            return None;
        }
        (self.open, self.loud, self.near, self.quiet) = (true, count, 1, 0);
        self.sentence = self.before.drain(..).flat_map(|frame| frame.0).collect();
        None
    }
}

/// A 16-bit WAV. A little silence at both ends keeps the first and last words
/// from getting lost.
pub fn wav(samples: &[f32]) -> Vec<u8> {
    let edge = RATE as usize * 2 / 5;
    let count = samples.len() + edge * 2;
    let size = (count * 2) as u32;
    let mut file = Vec::with_capacity(44 + count * 2);
    file.extend(b"RIFF");
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend([1u16, 1].iter().flat_map(|v| v.to_le_bytes()));
    file.extend([RATE, RATE * 2].iter().flat_map(|v| v.to_le_bytes()));
    file.extend([2u16, 16].iter().flat_map(|v| v.to_le_bytes()));
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    file.resize(44 + edge * 2, 0);
    for sample in samples {
        file.extend(((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    file.resize(44 + count * 2, 0);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "opens the microphone"]
    fn the_microphone_opens() {
        let recording = Recording::start("", Arc::new(|_| {})).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let heard = recording.finish();
        assert!((12_000..20_000).contains(&heard.len()), "{} samples", heard.len());
    }

    /// Joins the recordings in `LILO_WAV` with pauses and hears them as one.
    #[test]
    #[ignore = "needs the voice model and recordings"]
    fn a_whole_conversation_is_cut_and_heard() {
        crate::store::change("settings.json", |s: &mut crate::store::Settings| {
            s.engine_folder = std::env::var("LILO_ENGINE").unwrap();
        });
        let (ears, mut sentences) = (crate::voice::ears::Ears::default(), Sentences::default());
        for file in std::env::var("LILO_WAV").unwrap().split(';') {
            let bytes = std::fs::read(file).unwrap();
            let sound = bytes[44..].chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0);
            let sound: Vec<f32> = sound.chain(std::iter::repeat_n(0.0005, RATE as usize)).collect();
            for cut in sentences.push(&sound) {
                if let Cut::Ended(sentence) = cut {
                    println!("  > {}", ears.hear(&wav(&sentence), "id", "Lilo").unwrap());
                }
            }
        }
        ears.close();
    }

    /// Plays the recordings in `LILO_FOLDER` as they are, and as faint as what is
    /// left of a video from the speakers.
    #[test]
    #[ignore = "needs recordings"]
    fn a_voice_is_noticed_and_a_video_is_not() {
        let files: Vec<_> = std::fs::read_dir(std::env::var("LILO_FOLDER").unwrap()).unwrap().flatten().collect();
        for peak in [None, Some(0.006), Some(0.009), Some(0.012)] {
            let mut noticed = 0;
            for file in &files {
                let bytes = std::fs::read(file.path()).unwrap();
                let sound = bytes[44..].chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0);
                let mut sound: Vec<f32> = sound.collect();
                if let Some(peak) = peak {
                    let mut levels: Vec<f32> = sound.chunks_exact(320).map(loudness).collect();
                    levels.sort_by(f32::total_cmp);
                    let by = peak / levels[levels.len() * 98 / 100];
                    sound.iter_mut().for_each(|s| *s *= by);
                }
                sound.extend([0.0; RATE as usize]);
                noticed += usize::from(Sentences::default().push(&sound).contains(&Cut::Began));
            }
            println!("puncak {peak:?}: {noticed} dari {}", files.len());
        }
    }

    #[test]
    fn sentences_end_at_a_pause() {
        let tone = |seconds: f32, level: f32| -> Vec<f32> {
            (0..(seconds * RATE as f32) as usize).map(|i| (i as f32 / 5.0).sin() * level).collect()
        };
        let sound = [
            tone(1.0, 0.002),
            tone(1.0, 0.1),
            tone(0.4, 0.002), // a breath, not the end
            tone(1.0, 0.1),
            tone(1.5, 0.002),
            tone(0.15, 0.1), // a click
            tone(1.5, 0.002),
            tone(3.0, 0.014), // a video from the speakers
            tone(1.5, 0.002),
        ]
        .concat();
        let mut sentences = Sentences::default();
        let cuts: Vec<Cut> = sound.chunks(700).flat_map(|part| sentences.push(part)).collect();
        assert!(matches!(&cuts[..], [Cut::Began, Cut::Ended(_)]), "{}", cuts.len());
        let Cut::Ended(first) = &cuts[1] else { panic!() };
        let seconds = first.len() as f32 / RATE as f32;
        assert!((3.7..4.2).contains(&seconds), "{seconds}");
    }

    #[test]
    fn silence_is_skipped_and_speech_is_kept() {
        assert!(is_quiet(&vec![0.0; 32_000]));
        let tone: Vec<f32> = (0..48_000).map(|i| (i as f32 / 20.0).sin() * 0.2).collect();
        let heard = resample(&tone, 48_000);
        assert_eq!(heard.len(), 16_000);
        assert!(!is_quiet(&heard));
        assert_eq!(wav(&heard).len(), 44 + (16_000 + 12_800) * 2);
    }
}
