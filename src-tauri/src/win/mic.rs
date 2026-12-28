//! A microphone that doesn't hear the laptop's own speakers.
//!
//! Windows has an echo canceller for calling apps. It listens to what is being
//! played as well, and takes that out of what the microphone hears.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows::core::Interface;
use windows::core::{implement, GUID};
use windows::Win32::Foundation::{E_POINTER, PROPERTYKEY};
use windows::Win32::Media::Audio::WAVEFORMATEX;
use windows::Win32::Media::DxMediaObjects::{
    IMediaBuffer, IMediaBuffer_Impl, IMediaObject, DMO_MEDIA_TYPE, DMO_OUTPUT_DATA_BUFFER,
    DMO_OUTPUT_DATA_BUFFERF_INCOMPLETE,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

use crate::voice::audio::RATE;

const ECHO_CANCELLER: GUID = GUID::from_u128(0x745057c7_f353_4f2d_a7ee_58434477730e);
const SETTINGS: GUID = GUID::from_u128(0x6f52c567_0360_4bd2_9617_ccbf1421c939);
/// One microphone, with its echo removed.
const SYSTEM_MODE: PROPERTYKEY = PROPERTYKEY { fmtid: SETTINGS, pid: 2 };
const AUDIO: GUID = GUID::from_u128(0x73647561_0000_0010_8000_00aa00389b71);
const PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
const WAVE_FORMAT: GUID = GUID::from_u128(0x05589f81_c356_11ce_bf01_00aa0055595a);

/// Memory the canceller writes into.
#[implement(IMediaBuffer)]
struct Buffer(RefCell<(Vec<u8>, u32)>);

impl IMediaBuffer_Impl for Buffer_Impl {
    fn SetLength(&self, length: u32) -> windows::core::Result<()> {
        self.0.borrow_mut().1 = length;
        Ok(())
    }
    fn GetMaxLength(&self) -> windows::core::Result<u32> {
        Ok(self.0.borrow().0.len() as u32)
    }
    fn GetBufferAndLength(&self, buffer: *mut *mut u8, length: *mut u32) -> windows::core::Result<()> {
        let mut inner = self.0.borrow_mut();
        // SAFETY: Windows passes valid places to write to, or null for either.
        unsafe {
            if buffer.is_null() && length.is_null() {
                return Err(E_POINTER.into());
            }
            if !buffer.is_null() {
                *buffer = inner.0.as_mut_ptr();
            }
            if !length.is_null() {
                *length = inner.1;
            }
        }
        Ok(())
    }
}

/// Gives 16 kHz mono sound to `each` until `stop` is set.
pub fn listen(stop: &AtomicBool, mut each: impl FnMut(&[f32])) -> windows::core::Result<()> {
    let mut format = WAVEFORMATEX {
        wFormatTag: 1,
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let _awake = crate::voice::audio::silence();
    // SAFETY: plain COM calls on live objects. The format and the buffer outlive
    // every call that uses them.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let canceller: IMediaObject = CoCreateInstance(&ECHO_CANCELLER, None, CLSCTX_INPROC_SERVER)?;
        canceller.cast::<IPropertyStore>()?.SetValue(&SYSTEM_MODE, &PROPVARIANT::from(0i32))?;
        let kind = DMO_MEDIA_TYPE {
            majortype: AUDIO,
            subtype: PCM,
            bFixedSizeSamples: true.into(),
            formattype: WAVE_FORMAT,
            cbFormat: size_of::<WAVEFORMATEX>() as u32,
            pbFormat: (&raw mut format).cast(),
            ..Default::default()
        };
        canceller.SetOutputType(0, Some(&kind), 0)?;
        canceller.AllocateStreamingResources()?;
        let memory = windows::core::ComObject::new(Buffer(RefCell::new((vec![0; RATE as usize * 2], 0))));
        let buffer: IMediaBuffer = memory.to_interface();
        let mut output =
            [DMO_OUTPUT_DATA_BUFFER { pBuffer: std::mem::ManuallyDrop::new(Some(buffer)), ..Default::default() }];
        let result = loop {
            if stop.load(Ordering::SeqCst) {
                break Ok(());
            }
            loop {
                memory.0.borrow_mut().1 = 0;
                output[0].dwStatus = 0;
                let mut status = 0;
                if let Err(e) = canceller.ProcessOutput(0, &mut output, &mut status) {
                    let _ = std::mem::ManuallyDrop::take(&mut output[0].pBuffer);
                    return Err(e);
                }
                let part: Vec<f32> = {
                    let inner = memory.0.borrow();
                    let bytes = &inner.0[..inner.1 as usize];
                    bytes.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect()
                };
                if !part.is_empty() {
                    each(&part);
                }
                if output[0].dwStatus & DMO_OUTPUT_DATA_BUFFERF_INCOMPLETE.0 as u32 == 0 {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let _ = std::mem::ManuallyDrop::take(&mut output[0].pBuffer);
        let _ = canceller.FreeStreamingResources();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records with and without the canceller while `LILO_PLAY` sounds from the
    /// speakers, and prints how much of it is left.
    #[test]
    #[ignore = "plays a sound and opens the microphone"]
    fn the_speakers_are_removed() {
        let clip = std::env::var("LILO_PLAY").unwrap();
        crate::store::change("settings.json", |s: &mut crate::store::Settings| {
            s.engine_folder = std::env::var("LILO_ENGINE").unwrap();
        });
        let play = || {
            let script = format!("(New-Object Media.SoundPlayer '{clip}').PlaySync()");
            let _ = crate::quiet_command("powershell").args(["-NoProfile", "-Command", &script]).status();
        };
        let ears = crate::voice::ears::Ears::default();
        let loud = |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32).sqrt();
        let tell = |name: &str, heard: Vec<f32>| {
            let text = ears.hear(&crate::voice::audio::wav(&heard), "id", "").unwrap();
            let half = loud(&heard[heard.len() / 2..]);
            let seconds = heard.len() as f32 / RATE as f32;
            let cuts = crate::voice::audio::Sentences::default().push(&heard);
            let kept = cuts.iter().filter(|cut| matches!(cut, crate::voice::audio::Cut::Ended(_))).count();
            let mut levels: Vec<f32> = heard.chunks_exact(320).map(loud).collect();
            levels.sort_by(f32::total_cmp);
            let at = |part: f32| levels[(levels.len() as f32 * part) as usize];
            println!("{name}: {seconds:.1} dtk, keras {:.4}, paruh akhir {half:.4}, p50 {:.4} p90 {:.4} p98 {:.4}, mulai/kalimat {}/{kept}: {text}",
                loud(&heard), at(0.5), at(0.9), at(0.98), cuts.iter().filter(|cut| **cut == crate::voice::audio::Cut::Began).count());
        };
        let plain = crate::voice::audio::Recording::start("", std::sync::Arc::new(|_| {})).unwrap();
        play();
        tell("mic biasa", plain.finish());
        for (name, sound) in [("peredam, sepi", false), ("peredam, ada suara", true)] {
            let stop = AtomicBool::new(false);
            let mut heard = Vec::new();
            std::thread::scope(|scope| {
                let stop = &stop;
                scope.spawn(move || {
                    if sound {
                        play()
                    } else {
                        std::thread::sleep(Duration::from_secs(3))
                    }
                    stop.store(true, Ordering::SeqCst);
                });
                if let Err(e) = listen(stop, |part| heard.extend_from_slice(part)) {
                    println!("{name}: {e}");
                }
            });
            if !heard.is_empty() {
                tell(name, heard);
            }
        }
        ears.close();
    }
}
